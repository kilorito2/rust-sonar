//! Motor principal: detecta aplicaciones, las enruta, captura cada canal, mezcla y saca el
//! resultado por los auriculares.
//!
//! Hay dos formas de alimentar un canal (se elige por canal en Ajustes → Dispositivos virtuales):
//!
//! ```text
//!  Modo dispositivo virtual (como Sonar):
//!   app ──(Windows la enruta)──► "Rust Sonar - Juego" (cable virtual) ──loopback──► Fifo ─► bus Juego
//!
//!  Modo sin drivers:
//!   app ──process loopback──► Fifo ─► bus del canal de la app
//!
//!  bus Juego ─► EQ ─► vol·ChatMix ─┐
//!  bus Chat  ─► EQ ─► vol·ChatMix ─┼─► master ─► limitador ─► auriculares
//!  bus Media ─► EQ ─► vol ─────────┤
//!  bus Aux   ─► EQ ─► vol ─────────┘
//! ```
//!
//! En modo streamer, cada bus (ya ecualizado) se suma además con su propio volumen a una segunda
//! mezcla, la de retransmisión, junto con el micro. Esa mezcla pasa por una cola (`Shared::stream_out`)
//! al hilo `stream_loop`, que la saca por su dispositivo (p. ej. un cable virtual que captura OBS).
//! Así el público oye su propia mezcla y tú la tuya.
//!
//! Un canal con salida propia funciona igual: su bus va por una cola (`Shared::channel_out`) a su
//! `channel_loop`. Qué dispositivo le toca a cada salida lo decide `priority`.

use super::echo::{self, EchoGuard};
use super::fifo::Fifo;
use super::notify;
use super::routing;
use super::wasapi::{self, CaptureStream, ComGuard, EndpointVolume, RenderStream, SessionProcess};
use crate::config::{Channel, PriorityList, SAMPLE_RATE, Settings};
use crate::dsp::compressor::{Compressor, CompressorParams};
use crate::dsp::surround::Surround;
use crate::dsp::{SmoothedGain, db_to_lin, ducker::Ducker, eq::Equalizer, peak, soft_clip};
use crate::priority::{self, Cooling, Home, Wish};
use crate::state::{AppInfo, DeviceInfo, Devices, Shared};
use crate::virtual_devices as vdev;
use parking_lot::{Mutex, RwLock};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::thread;
use std::time::{Duration, Instant};
use windows::Win32::Media::Audio::{EDataFlow, eCapture, eCommunications, eConsole, eMultimedia, eRender};

/// Colchón por fuente: 20 ms (ver `Fifo`).
const SOURCE_LATENCY_FRAMES: usize = SAMPLE_RATE as usize * 20 / 1000;
/// Cuánto sigue capturando un canal después de que su última app deje de sonar (cola del sonido y
/// apps que paran y arrancan seguido).
const CAPTURE_HANG: Duration = Duration::from_secs(3);

/// Algo que estamos capturando: una aplicación concreta o un dispositivo virtual entero.
pub struct Source {
    pub pid: u32,
    /// Some(id) si es la captura de un dispositivo virtual de canal.
    pub device: Option<String>,
    pub name: String,
    channel: AtomicU8,
    fifo: Fifo,
    stop: AtomicBool,
    peak: crate::state::AtomicF32,
    error: Mutex<Option<String>>,
}

impl Source {
    fn new(pid: u32, device: Option<String>, name: String, channel: Channel) -> Arc<Self> {
        Arc::new(Source {
            pid,
            device,
            name,
            channel: AtomicU8::new(channel.index() as u8),
            fifo: Fifo::new(2, SOURCE_LATENCY_FRAMES),
            stop: AtomicBool::new(false),
            peak: Default::default(),
            error: Mutex::new(None),
        })
    }

    fn channel(&self) -> Channel {
        Channel::from_index(self.channel.load(Ordering::Relaxed) as usize)
    }
}

type SourceList = Arc<RwLock<Vec<Arc<Source>>>>;

/// Devuelve el hilo de sesiones: hay que esperarlo al cerrar para que restaure el enrutado.
pub fn spawn(shared: Arc<Shared>) -> thread::JoinHandle<()> {
    let sources: SourceList = Arc::new(RwLock::new(Vec::new()));

    let (s, list) = (shared.clone(), sources.clone());
    let sessions = thread::Builder::new().name("sesiones".into()).spawn(move || session_manager(s, list)).unwrap();

    let s = shared.clone();
    thread::Builder::new().name("volumen".into()).spawn(move || volume_sync(s)).unwrap();
    let s = shared.clone();
    thread::Builder::new().name("retransmision".into()).spawn(move || stream_loop(s)).unwrap();
    for ch in Channel::ALL {
        let s = shared.clone();
        thread::Builder::new().name(format!("salida-{}", ch.label())).spawn(move || channel_loop(s, ch)).unwrap();
    }
    thread::Builder::new().name("mezclador".into()).spawn(move || output_loop(shared, sources)).unwrap();
    sessions
}

// ---------------------------------------------------------------------------------------------
// Detección y enrutado de aplicaciones
// ---------------------------------------------------------------------------------------------

/// Predeterminados de Windows que hemos puesto nosotros (para no repetir la llamada en cada vuelta).
#[derive(Default, PartialEq, Clone)]
struct Defaults {
    render: Option<String>,
    communications: Option<String>,
    capture: Option<String>,
}

/// Qué predeterminados queremos: el canal para apps nuevas (Juego de fábrica) para todo, Chat para
/// comunicaciones y el micro virtual como micrófono. Solo dispositivos que existan ahora mismo.
///
/// El predeterminado importa más de lo que parece: lo que Windows no deja enrutar suena ahí. Es el
/// caso del vídeo con DRM (`mfpmp`, el reproductor protegido: no guarda salida por app ni se mueve
/// al pedírsela) y de cualquier app que empiece a sonar antes de que la enrutemos.
fn wanted_defaults(s: &Settings, devices: &Devices) -> Defaults {
    let exists = |id: &Option<String>| id.clone().filter(|id| devices.outputs.iter().any(|d| &d.id == id));
    // Sin dispositivo en ese canal, el de Juego; sin ninguno, la salida silenciosa (modo sin
    // dispositivos virtuales).
    let render = exists(&s.channel(s.default_channel).device)
        .or_else(|| exists(&s.channel(Channel::Game).device))
        .or_else(|| exists(&s.sink_device));
    let communications = exists(&s.channel(Channel::Chat).device).or_else(|| render.clone());
    let capture = if s.mic.enabled { vdev::virtual_mic_input(s, &devices.outputs, &devices.inputs) } else { None };
    Defaults { render, communications, capture }
}

/// Pone en Windows los predeterminados que queremos. Normalmente solo cuando cambia lo que queremos;
/// con `verify` (Windows ha avisado de un cambio de dispositivos) mira además cómo están de verdad,
/// porque Windows los cambia por su cuenta (al enchufar unos auriculares USB, p. ej.) y entonces las
/// apps sonarían fuera del mezclador, o Discord cogería el micro sin procesar.
/// Devuelve true si ha tenido que corregir alguno que Windows había cambiado.
fn apply_defaults(want: &Defaults, applied: &mut Defaults, verify: bool) -> bool {
    let drifted = |id: &Option<String>, flow, role| verify && id.is_some() && wasapi::default_device_id(flow, role) != *id;
    let mut corrected = false;
    let render_drift = drifted(&want.render, eRender, eConsole) || drifted(&want.render, eRender, eMultimedia);
    if want.render != applied.render || render_drift {
        if let Some(id) = &want.render {
            let _ = routing::set_default_device(id, &[eConsole, eMultimedia]);
        }
        corrected |= want.render == applied.render;
        applied.render = want.render.clone();
    }
    let comm_drift = drifted(&want.communications, eRender, eCommunications);
    if want.communications != applied.communications || comm_drift {
        if let Some(id) = &want.communications {
            let _ = routing::set_default_device(id, &[eCommunications]);
        }
        corrected |= want.communications == applied.communications;
        applied.communications = want.communications.clone();
    }
    let capture_drift = routing::ALL_ROLES.iter().any(|&role| drifted(&want.capture, eCapture, role));
    if want.capture != applied.capture || capture_drift {
        if let Some(id) = &want.capture {
            let _ = routing::set_default_device(id, &routing::ALL_ROLES);
        }
        corrected |= want.capture == applied.capture;
        applied.capture = want.capture.clone();
    }
    corrected
}

/// Con el micro virtual apagado nadie escribe en su cable: si Windows lo sigue teniendo como
/// micrófono (de una sesión anterior o de cuando estaba encendido), Discord y compañía graban
/// silencio. Se devuelve al micro real.
fn release_silent_mic(s: &Settings, devices: &Devices) {
    if s.mic.enabled {
        return;
    }
    let Some(virt) = vdev::virtual_mic_input(s, &devices.outputs, &devices.inputs) else { return };
    let Some(real) = vdev::pick_listed(&devices.inputs, &[], &s.priority(PriorityList::Mic)) else { return };
    for role in routing::ALL_ROLES {
        if wasapi::default_device_id(eCapture, role).as_deref() == Some(virt.as_str()) {
            let _ = routing::set_default_device(&real, &[role]);
        }
    }
}

/// Devuelve los predeterminados de Windows a los dispositivos reales: si al cerrar se quedara un
/// dispositivo virtual como predeterminado, no se oiría nada (ya nadie lo captura).
fn restore_defaults(shared: &Shared, settings: &Settings, devices: &Devices) {
    let virtual_ids = settings.virtual_device_ids();
    let real_out = shared
        .active_output
        .read()
        .clone()
        .filter(|id| devices.outputs.iter().any(|d| &d.id == id)) // puede haberse desenchufado
        .or_else(|| vdev::pick_listed(&devices.outputs, &virtual_ids, &settings.priority(PriorityList::Output)));
    if let Some(real) = real_out {
        for role in routing::ALL_ROLES {
            if wasapi::default_device_id(eRender, role).is_some_and(|id| virtual_ids.contains(&id)) {
                let _ = routing::set_default_device(&real, &[role]);
            }
        }
    }
    let virtual_in = vdev::virtual_mic_input(settings, &devices.outputs, &devices.inputs);
    let real_in = shared
        .active_mic
        .read()
        .clone()
        .filter(|id| devices.inputs.iter().any(|d| &d.id == id))
        .or_else(|| vdev::pick_listed(&devices.inputs, &[], &settings.priority(PriorityList::Mic)));
    if let (Some(virt), Some(real)) = (virtual_in, real_in) {
        for role in routing::ALL_ROLES {
            if wasapi::default_device_id(eCapture, role).as_deref() == Some(virt.as_str()) {
                let _ = routing::set_default_device(&real, &[role]);
            }
        }
    }
}

fn list_all_devices() -> Devices {
    Devices {
        outputs: wasapi::list_devices(eRender).unwrap_or_default(),
        inputs: wasapi::list_devices(eCapture).unwrap_or_default(),
    }
}

/// Por dónde pasa nuestro audio, para que Discord no lo devuelva a la llamada al compartir pantalla.
/// `playing_on`: las salidas reales en uso.
fn echo_scene(s: &Settings, channel_device: &[Option<String>], playing_on: impl Iterator<Item = String>, procs: &[SessionProcess]) -> echo::Scene {
    if !s.discord_no_echo {
        return echo::Scene::default();
    }
    // Una app de un canal sin dispositivo que suena directamente en los auriculares solo le llega a
    // Discord desde ahí: silenciarlo quitaría el eco, pero también el juego.
    let only_there = |out: &String| {
        procs.iter().any(|p| {
            !echo::is_discord(&p.name) && !s.is_ignored(&p.name) && channel_device[s.route_for(&p.name).index()].is_none() && p.devices.contains(out)
        })
    };
    let stream = s.streamer.device.clone().filter(|_| s.stream_active());
    echo::Scene {
        inputs: channel_device.iter().flatten().chain(&s.sink_device).cloned().collect(),
        outputs: playing_on.chain(stream).filter(|out| !only_there(out)).collect(),
        mic: s.mic.output_device.clone().filter(|_| s.mic.enabled),
    }
}

fn session_manager(shared: Arc<Shared>, sources: SourceList) {
    let _com = ComGuard::init();
    // Avisos de Windows: el hilo duerme hasta que pasa algo (o como mucho unos segundos).
    let waker = shared.wake.clone();
    let devices_dirty = Arc::new(AtomicBool::new(true));
    let _device_watch = notify::DeviceWatcher::new(waker.clone(), devices_dirty.clone()).ok();
    let mut watchers: HashMap<String, notify::SessionWatcher> = HashMap::new();
    // Última vez que el dispositivo de cada canal tuvo alguna app sonando.
    let mut last_active: HashMap<Channel, Instant> = HashMap::new();
    let mut last_devices: Option<Instant> = None;
    let mut last_scan: Option<Instant> = None;
    let mut last_conflict: Option<(Instant, Option<String>)> = None;
    let mut had_apps = false;
    let mut timeout = Duration::ZERO;
    let mut procs_active: HashMap<u32, Arc<Source>> = HashMap::new();
    let mut device_sources: HashMap<Channel, Arc<Source>> = HashMap::new();
    // Último dispositivo que le pedimos a Windows para cada pid (None = predeterminado).
    let mut applied: HashMap<u32, Option<String>> = HashMap::new();
    let mut routing_errors: HashMap<u32, String> = HashMap::new();
    // true en cuanto cambiamos la salida de alguna app: al cerrar hay que deshacerlo.
    let mut routed_any = false;
    let mut defaults = Defaults::default();
    let mut managing = false;
    // (inicio de la ventana de un minuto, predeterminados corregidos en ella).
    let mut corrections = (Instant::now(), 0u32);
    let mut echo_guard = EchoGuard::new(Some(Settings::path().with_file_name("discord-silenciado.txt")));
    // Salidas en las que Discord abriría una sesión al compartir pantalla, mientras está sonando.
    let mut echo_watched: Vec<String> = Vec::new();

    while !shared.quit.load(Ordering::Relaxed) {
        let woke = waker.wait(timeout);
        if shared.quit.load(Ordering::Relaxed) {
            break;
        }
        let now = Instant::now();
        // La lista de dispositivos solo se rehace cuando Windows avisa de un cambio (o cada minuto por si acaso).
        // Un aviso de dispositivos (también cuando cambia un predeterminado) hace además comprobar
        // que los predeterminados de Windows siguen siendo los nuestros.
        let devices_changed = devices_dirty.swap(false, Ordering::Relaxed);
        if devices_changed || last_devices.is_none_or(|t| now.duration_since(t) > Duration::from_secs(60)) {
            *shared.devices.write() = list_all_devices();
            last_devices = Some(now);
        }
        if devices_changed {
            // Puede haberse ido la salida que suena, o haber vuelto la preferida.
            shared.devices_version.fetch_add(1, Ordering::Release);
            shared.wake_outputs();
        }

        let settings = shared.snapshot();
        let devices = shared.devices.read().clone();
        if settings.known_names(&devices) != settings.device_names {
            shared.update(|s| s.device_names = s.known_names(&devices));
        }
        if settings.connections_moved(&devices) {
            shared.update(|s| s.note_connections(&devices));
        }
        // Un dispositivo configurado que ya no existe (driver desinstalado, programa que lo creaba
        // cerrado…) cuenta como "sin dispositivo": el canal pasa a capturar cada app por separado.
        let channel_device: Vec<Option<String>> = settings
            .channels
            .iter()
            .map(|c| c.device.clone().filter(|id| devices.outputs.iter().any(|d| &d.id == id)))
            .collect();
        let mut changed = false;
        for (flag, dev) in shared.device_ok.iter().zip(&channel_device) {
            changed |= flag.swap(dev.is_some(), Ordering::Relaxed) != dev.is_some();
        }
        if changed {
            shared.version.fetch_add(1, Ordering::Release); // el mezclador recalcula ganancias
        }

        // Otro mezclador usando los mismos dispositivos virtuales = audio doble y enrutado loco.
        // Vale también sin configurar: con GG abierto, las apps ya suenan a través de él.
        let uses_steelseries = devices.outputs.iter().any(|d| vdev::is_steelseries(&d.name));
        // Recorrer los procesos cuesta: como mucho cada 3 s.
        let conflict = match &last_conflict {
            Some((t, c)) if now.duration_since(*t) < Duration::from_secs(3) => c.clone(),
            _ => {
                let c = (uses_steelseries && wasapi::process_running(&vdev::STEELSERIES_PROCESSES)).then(|| {
                    tr!("SteelSeries GG está abierto y usa los mismos dispositivos virtuales. Rust Sonar está en pausa para no duplicar el audio: cierra GG para empezar.", "SteelSeries GG is open and uses the same virtual devices. Rust Sonar is paused so audio isn't doubled: close GG to start.")
                        .to_string()
                });
                last_conflict = Some((now, c.clone()));
                c
            }
        };
        if shared.status.read().conflict != conflict {
            shared.status.write().conflict = conflict;
        }

        // En pausa no se toca nada: ni capturas, ni enrutado, ni predeterminados. El otro programa
        // sigue mandando y aquí no suena nada hasta que se cierre.
        let paused = shared.status.read().conflict.is_some();
        shared.paused.store(paused, Ordering::Relaxed);
        if paused {
            for src in device_sources.values().chain(procs_active.values()) {
                src.stop.store(true, Ordering::Relaxed);
            }
            device_sources.clear();
            procs_active.clear();
            applied.clear();
            // Los predeterminados y el enrutado pasan a ser cosa del otro programa.
            defaults = Defaults::default();
            managing = false;
            routed_any = false;
            sources.write().clear();
            shared.apps.write().clear();
            watchers.clear();
            echo_guard.release();
            echo_watched.clear();
            shared.mic_wanted.store(false, Ordering::Relaxed);
            shared.out_wake.wake();
            timeout = Duration::from_secs(1);
            continue;
        }

        // 0) Predeterminados de Windows. Solo cuando la mezcla ya sale por unos auriculares reales:
        //    si no, mandar todo el sonido a un dispositivo virtual dejaría el PC mudo.
        let output_ok = shared.active_output.read().is_some();
        if settings.manage_defaults && output_ok {
            // Si otro programa se empeña en cambiarlos, no nos peleamos sin fin: como mucho 6
            // correcciones por minuto.
            if corrections.0.elapsed() > Duration::from_secs(60) {
                corrections = (Instant::now(), 0);
            }
            let verify = devices_changed && corrections.1 < 6;
            if apply_defaults(&wanted_defaults(&settings, &devices), &mut defaults, verify) {
                corrections.1 += 1;
            }
            release_silent_mic(&settings, &devices);
            // Solo "gestionamos" si de verdad hemos puesto algún predeterminado: si no, al salir
            // no hay nada nuestro que deshacer.
            managing = defaults != Defaults::default();
        } else if managing && !settings.manage_defaults {
            restore_defaults(&shared, &settings, &devices);
            defaults = Defaults::default();
            managing = false;
        }

        // ¿Quién suena (o graba) en nuestros dispositivos? Lo dicen los avisos de sesión de Windows.
        let mic_input = if settings.mic.enabled { vdev::virtual_mic_input(&settings, &devices.outputs, &devices.inputs) } else { None };
        let mut watched: Vec<(String, EDataFlow)> = channel_device.iter().flatten().map(|id| (id.clone(), eRender)).collect();
        if let Some(id) = &mic_input {
            watched.push((id.clone(), eCapture));
        }
        watched.extend(echo_watched.iter().map(|id| (id.clone(), eRender)));
        watchers.retain(|id, _| watched.iter().any(|(w, _)| w == id));
        for (id, flow) in &watched {
            if !watchers.contains_key(id) {
                if let Ok(w) = notify::SessionWatcher::new(id, *flow, waker.clone()) {
                    watchers.insert(id.clone(), w);
                }
            }
        }
        let active: HashMap<String, bool> = watchers.iter_mut().map(|(id, w)| (id.clone(), w.refresh())).collect();
        // Sin vigilante (Windows no dejó suscribirse) se captura siempre, como antes.
        let is_active = |id: &String| active.get(id).copied().unwrap_or(true);

        // 1) Captura de cada dispositivo virtual de canal, solo mientras alguna app suena en él (y
        //    unos segundos más). Sin capturas abiertas, Windows no procesa nada para Rust Sonar.
        for ch in Channel::ALL {
            match &channel_device[ch.index()] {
                Some(id) if is_active(id) => {
                    last_active.insert(ch, now);
                }
                Some(_) => {}
                None => {
                    last_active.remove(&ch);
                }
            }
        }
        let wanted = |ch: Channel| last_active.get(&ch).is_some_and(|t| now.duration_since(*t) < CAPTURE_HANG);
        let hanging = Channel::ALL.iter().any(|&ch| wanted(ch) && channel_device[ch.index()].as_ref().is_some_and(|id| !is_active(id)));
        device_sources.retain(|ch, src| {
            let keep = channel_device[ch.index()].as_ref() == src.device.as_ref() && wanted(*ch);
            if !keep {
                src.stop.store(true, Ordering::Relaxed);
            }
            keep
        });
        for ch in Channel::ALL {
            if let Some(id) = &channel_device[ch.index()] {
                if wanted(ch) && !device_sources.contains_key(&ch) {
                    let src = Source::new(0, Some(id.clone()), trf!("dispositivo {}", "device {}", ch.label()), ch);
                    let (s2, sh) = (src.clone(), shared.clone());
                    thread::Builder::new()
                        .name(format!("disp-{}", ch.label()))
                        .spawn(move || device_capture_thread(s2, sh))
                        .unwrap();
                    device_sources.insert(ch, src);
                }
            }
        }

        // 2) Aplicaciones que suenan: al recibir un aviso o cada pocos segundos.
        if woke || last_scan.is_none_or(|t| now.duration_since(t) >= Duration::from_secs(3)) {
        last_scan = Some(now);
        let mut procs = wasapi::list_session_processes().unwrap_or_default();

        let playing_on: Vec<String> = shared.active_output.read().iter().chain(shared.channel_output.read().iter().flatten()).cloned().collect();
        let scene = echo_scene(&settings, &channel_device, playing_on.into_iter(), &procs);
        echo_guard.update(&procs, &scene);
        let in_call = procs.iter().any(|p| echo::is_discord(&p.name) && !p.devices.is_empty());
        echo_watched = if in_call { scene.outputs.into_iter().chain(scene.mic).collect() } else { Vec::new() };
        for p in procs.iter_mut().filter(|p| echo::is_discord(&p.name)) {
            p.devices.retain(|d| !echo_guard.mutes(d)); // ahí captura, no suena
        }

        procs.retain(|p| !settings.is_ignored(&p.name));

        // La primera vez que vemos una app adivinamos su canal y lo guardamos.
        for p in &procs {
            let key = p.name.to_ascii_lowercase();
            if !settings.app_routes.contains_key(&key) {
                if let Some(ch) = Channel::guess_for_app(&p.name) {
                    shared.update(|s| {
                        s.app_routes.entry(key).or_insert(ch);
                    });
                }
            }
        }
        let settings = shared.snapshot();

        // Enrutado por adelantado: cada programa con canal asignado se enruta en cuanto arranca,
        // aunque aún no suene. Windows no mueve un audio que ya está sonando (lo deja en el
        // predeterminado hasta que la app lo reabre), así que hay que llegar antes de que reproduzca
        // (p. ej. Michi/WebView2 abriéndose después de reiniciar Rust Sonar, que borra las salidas
        // por app al cerrarse).
        let routed_names: HashSet<String> = settings
            .app_routes
            .iter()
            .filter(|(name, ch)| channel_device[ch.index()].is_some() && !settings.is_ignored(name))
            .map(|(name, _)| name.clone())
            .collect();
        let (early, alive) = wasapi::running_processes(&routed_names);
        for (pid, name) in early {
            if applied.contains_key(&pid) {
                continue;
            }
            let target = channel_device[settings.route_for(&name).index()].clone();
            if routing::set_app_output(pid, target.as_deref()).is_ok() {
                routed_any = true;
            }
            applied.insert(pid, target);
        }

        let active_output = shared.active_output.read().clone();
        let own_output = shared.channel_output.read().clone();
        let mut infos = Vec::new();
        for p in &procs {
            let ch = settings.route_for(&p.name);
            let target = channel_device[ch.index()].clone();

            // Enrutado real en Windows. Si nunca hemos tocado la app y su canal no tiene
            // dispositivo, no cambiamos nada (respetamos lo que el usuario tuviera puesto).
            let needs_change = match (&target, applied.get(&p.pid)) {
                (None, None) => false,
                (t, Some(prev)) => t != prev,
                (Some(_), None) => true,
            };
            if needs_change {
                match routing::set_app_output(p.pid, target.as_deref()) {
                    Ok(()) => {
                        routed_any = true;
                        routing_errors.remove(&p.pid);
                    }
                    Err(e) => {
                        routing_errors.insert(p.pid, format!("{e:#}"));
                    }
                }
                applied.insert(p.pid, target.clone());
            }

            // Captura por proceso solo si el canal no tiene dispositivo virtual (si lo tiene, el
            // audio ya llega por la captura del dispositivo) y la app no suena ya directamente en
            // nuestra salida (capturarla la haría sonar dos veces).
            // Un proceso anidado ya entra en la captura de su antepasado.
            // En «solo micrófono» no se captura nada: lo que suene por otra salida (unos altavoces) se
            // oiría además en los auriculares.
            let direct = target.is_none() && active_output.iter().chain(&own_output[ch.index()]).any(|out| p.devices.contains(out));
            if target.is_none() && !direct && !p.nested && !settings.mic_only() {
                let src = procs_active.entry(p.pid).or_insert_with(|| {
                    let src = Source::new(p.pid, None, p.name.clone(), ch);
                    let s2 = src.clone();
                    thread::Builder::new()
                        .name(format!("captura-{}", p.pid))
                        .spawn(move || capture_thread(s2))
                        .unwrap();
                    src
                });
                src.channel.store(ch.index() as u8, Ordering::Relaxed);
            } else if let Some(src) = procs_active.remove(&p.pid) {
                src.stop.store(true, Ordering::Relaxed);
            }

            let src = procs_active.get(&p.pid);
            infos.push(AppInfo {
                pid: p.pid,
                name: p.name.clone(),
                channel: ch,
                peak: src.map(|s| s.peak.load()).unwrap_or(p.peak),
                error: routing_errors.get(&p.pid).cloned().or_else(|| src.and_then(|s| s.error.lock().clone())),
                via_device: target.is_some(),
                direct,
                // Suena en un dispositivo que no es el de su canal: Windows no lo moverá hasta que
                // la app vuelva a abrir el audio.
                stuck: target.as_ref().is_some_and(|t| !p.devices.is_empty() && !p.devices.contains(t)),
            });
        }
        // Un proceso anidado con el mismo nombre que otra app (el `mfpmp` de un navegador) se muestra
        // dentro de ella, no como una app más.
        let (nested, mut infos): (Vec<AppInfo>, Vec<AppInfo>) =
            infos.into_iter().partition(|i| procs.iter().any(|p| p.pid == i.pid && p.nested));
        for kid in nested {
            match infos.iter_mut().find(|i| i.name.eq_ignore_ascii_case(&kid.name)) {
                Some(host) => {
                    host.peak = host.peak.max(kid.peak);
                    host.error = host.error.take().or(kid.error);
                    host.stuck |= kid.stuck;
                }
                None => infos.push(kid),
            }
        }

        // Apps que ya no suenan: paramos su captura y olvidamos su estado.
        procs_active.retain(|pid, src| {
            let alive = procs.iter().any(|p| p.pid == *pid);
            if !alive {
                src.stop.store(true, Ordering::Relaxed);
            }
            alive
        });
        applied.retain(|pid, _| alive.contains(pid) || procs.iter().any(|p| p.pid == *pid));
        routing_errors.retain(|pid, _| procs.iter().any(|p| p.pid == *pid));

        infos.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()).then(a.pid.cmp(&b.pid)));
        had_apps = !infos.is_empty();
        *shared.apps.write() = infos;
        }

        // 3) El micro solo se procesa si alguien lo usa: una app grabando del micro virtual, la
        //    ventana abierta (vúmetros), «Escucharme» o la retransmisión. Así tampoco sale el aviso
        //    de micro en uso.
        let ui_wants = shared.ui_mic_until.load(Ordering::Relaxed) > crate::state::unix_ms();
        let recording = mic_input.as_ref().is_some_and(|id| is_active(id));
        let streaming = settings.stream_mic_gain() > 0.0;
        let mic_wanted = settings.mic.enabled && (recording || ui_wants || settings.mic.monitor || streaming);
        if shared.mic_wanted.swap(mic_wanted, Ordering::Relaxed) != mic_wanted {
            shared.mic_wake.wake();
        }

        let mut list: Vec<Arc<Source>> = procs_active.values().cloned().collect();
        list.extend(device_sources.values().cloned());
        let changed = {
            let current = sources.read();
            current.len() != list.len() || current.iter().zip(&list).any(|(a, b)| !Arc::ptr_eq(a, b))
        };
        if changed {
            *sources.write() = list;
            shared.out_wake.wake(); // el mezclador abre o suelta la salida
        }

        // Hasta el próximo repaso (los avisos de Windows lo adelantan).
        timeout = if hanging || ui_wants {
            Duration::from_millis(500)
        } else if had_apps || !device_sources.is_empty() || !procs_active.is_empty() {
            Duration::from_secs(3)
        } else {
            Duration::from_secs(10)
        };
    }

    // Al salir hay que dejar Windows usable sin Rust Sonar:
    // - Las salidas por aplicación vuelven al predeterminado. Windows las recuerda por programa, así
    //   que no basta con restaurar las apps abiertas: una que se cerró antes volvería a sonar en un
    //   dispositivo virtual que ya nadie escucha.
    // - Los predeterminados vuelven a los auriculares y al micro reales.
    let settings = shared.snapshot();
    if routed_any {
        let _ = routing::clear_all_app_outputs();
    }
    // En pausa manda el otro mezclador: sus predeterminados no se tocan.
    if managing && !shared.paused.load(Ordering::Relaxed) {
        restore_defaults(&shared, &settings, &list_all_devices());
    }
    echo_guard.finish();
    shared.cleanup_done.store(true, Ordering::Release);
}

/// Mantiene iguales el volumen/silencio de cada canal y el de su dispositivo virtual en Windows.
///
/// La captura en loopback llega ya atenuada por el volumen del dispositivo, así que ese volumen ES
/// el volumen del canal: las teclas de volumen del teclado (que mueven el dispositivo predeterminado,
/// Juego) y el mezclador de Windows controlan el canal, y el fader de Rust Sonar mueve el de Windows.
///
/// En modo streamer no puede ser así: la retransmisión necesita el canal entero aunque tú lo tengas
/// bajo o silenciado. Los dispositivos de canal se quedan al 100 % (si algo los mueve en Windows, se
/// devuelven) y los dos volúmenes del canal los pone el mezclador.
fn volume_sync(shared: Arc<Shared>) {
    let _com = ComGuard::init();
    // Ranuras 0-3: canales con dispositivo virtual. Ranura 4: Master ↔ salida silenciosa (en el modo
    // sin dispositivos virtuales es la predeterminada, así que las teclas de volumen mueven el Master).
    // Cada una: (id del dispositivo, interfaz, último valor sincronizado).
    let mut state: [Option<(String, EndpointVolume, (f32, bool))>; 5] = Default::default();
    // Windows avisa de cada cambio de volumen; los cambios propios se ven por la versión de la configuración.
    let waker = Arc::new(notify::Waker::default());
    let mut seen_version = 0u64;
    let mut retry_at: Option<Instant> = None;

    while !shared.quit.load(Ordering::Relaxed) {
        let woke = waker.wait(Duration::from_millis(250));
        if shared.paused.load(Ordering::Relaxed) {
            state = Default::default();
            continue;
        }
        let v = shared.version();
        let retry = retry_at.is_some_and(|t| Instant::now() >= t);
        if !woke && v == seen_version && !retry {
            continue; // nada ha cambiado: ni una llamada a Windows
        }
        seen_version = v;
        retry_at = None;
        for i in 0..5 {
            let (device, ours, pinned) = {
                let s = shared.settings.read();
                let pinned = s.stream_active();
                match Channel::ALL.get(i) {
                    Some(&ch) if pinned => (s.channel(ch).device.clone(), (1.0, false), true),
                    Some(&ch) => (s.channel(ch).device.clone(), (s.channel(ch).volume, s.channel(ch).muted), false),
                    None if s.channel(Channel::Game).device.is_none() => (s.sink_device.clone(), (s.master_volume, s.master_muted), false),
                    None => (None, (0.0, false), false),
                }
            };
            let Some(device) = device else {
                state[i] = None;
                set_hw_volume(&shared, i, false);
                continue;
            };
            if state[i].as_ref().map(|(id, ..)| id != &device).unwrap_or(true) {
                // Dispositivo nuevo: adoptamos el volumen que tenga en Windows.
                state[i] = EndpointVolume::open_watched(&device, waker.clone()).ok().and_then(|ep| {
                    let now = ep.get().ok()?;
                    Some((device.clone(), ep, (f32::NAN, now.1)))
                });
                set_hw_volume(&shared, i, state[i].as_ref().is_some_and(|(_, ep, _)| ep.hardware_volume()));
            }
            let Some((_, ep, last)) = state[i].as_mut() else {
                retry_at = Some(Instant::now() + Duration::from_secs(5));
                continue;
            };
            let Ok(theirs) = ep.get() else {
                state[i] = None; // el dispositivo desapareció; se reintenta
                retry_at = Some(Instant::now() + Duration::from_secs(5));
                continue;
            };
            let differs = |a: (f32, bool), b: (f32, bool)| (a.0 - b.0).abs() > 0.004 || a.1 != b.1;
            if last.0.is_nan() || differs(theirs, *last) {
                // Cambió en Windows (teclas de volumen, mezclador): manda Windows, salvo en modo
                // streamer, donde el dispositivo vuelve al 100 %.
                *last = theirs;
                if differs(theirs, ours) && pinned {
                    if ep.set(ours.0, ours.1).is_ok() {
                        *last = ours;
                    }
                } else if differs(theirs, ours) {
                    shared.update(|s| match Channel::ALL.get(i) {
                        Some(&ch) => {
                            let c = s.channel_mut(ch);
                            c.volume = theirs.0;
                            c.muted = theirs.1;
                        }
                        None => {
                            s.master_volume = theirs.0;
                            s.master_muted = theirs.1;
                        }
                    });
                }
            } else if differs(ours, *last) {
                // Cambió en Rust Sonar (fader, API): lo llevamos a Windows.
                if ep.set(ours.0, ours.1).is_ok() {
                    *last = ours;
                }
            }
        }
    }
}

/// Anota si el dispositivo del canal `i` aplica el volumen en el driver (ver `channel_gain`).
fn set_hw_volume(shared: &Shared, i: usize, hw: bool) {
    if let Some(flag) = shared.device_hw_volume.get(i) {
        if flag.swap(hw, Ordering::Relaxed) != hw {
            shared.version.fetch_add(1, Ordering::Release); // el mezclador recalcula ganancias
        }
    }
}

fn capture_thread(src: Arc<Source>) {
    let _com = ComGuard::init();
    wasapi::boost_thread_priority();
    let mut stream = match CaptureStream::process_loopback(src.pid) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("[captura] {} ({}): {e:#}", src.name, src.pid);
            *src.error.lock() = Some(format!("{e:#}"));
            return;
        }
    };
    let mut scratch = Vec::new();
    while !src.stop.load(Ordering::Relaxed) {
        if let Err(e) = stream.read(100, &mut scratch, |samples| src.fifo.push(samples)) {
            *src.error.lock() = Some(format!("{e:#}"));
            break;
        }
    }
}

/// Captura (loopback) de todo lo que suena en un dispositivo virtual de canal, con sus canales
/// nativos (normalmente 7.1), y lo lleva a estéreo: mezcla simple o audio espacial.
/// Si el dispositivo desaparece (p. ej. se desinstala el driver), reintenta cada 2 s.
fn device_capture_thread(src: Arc<Source>, shared: Arc<Shared>) {
    let _com = ComGuard::init();
    wasapi::boost_thread_priority();
    let id = src.device.clone().unwrap_or_default();
    let channel = src.channel();
    let mut scratch = Vec::new();
    let mut stereo = Vec::new();
    while !src.stop.load(Ordering::Relaxed) {
        let opened = wasapi::get_device(Some(&id), eRender).and_then(|(dev, _, _)| CaptureStream::loopback(&dev));
        let mut stream = match opened {
            Ok(s) => s,
            Err(e) => {
                *src.error.lock() = Some(format!("{e:#}"));
                thread::sleep(Duration::from_secs(2));
                continue;
            }
        };
        *src.error.lock() = None;
        let mut surround = Surround::new(stream.speakers(), SAMPLE_RATE as f32);
        let mut version = 0; // captura nueva: hay que volver a aplicarle los ajustes
        while !src.stop.load(Ordering::Relaxed) {
            let v = shared.version();
            if v != version {
                if let Some(s) = shared.settings.try_read() {
                    surround.configure(&s.channel(channel).surround);
                    version = v;
                }
            }
            let result = stream.read(100, &mut scratch, |samples| {
                surround.process(samples, &mut stereo);
                src.fifo.push(&stereo);
            });
            if let Err(e) = result {
                *src.error.lock() = Some(format!("{e:#}"));
                break;
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Mezcla y salida
// ---------------------------------------------------------------------------------------------

/// Estado del mezclador que vive solo en el hilo de audio (sin locks en el camino crítico).
struct Mixer {
    version: u64,
    eqs: Vec<Equalizer>,
    gains: Vec<SmoothedGain>,
    compressors: Vec<Compressor>,
    smart: [bool; 4],
    smart_params: [CompressorParams; 4],
    /// Audio espacial de los canales sin dispositivo virtual (sobre el estéreo de las apps). Con
    /// dispositivo lo hace el hilo de captura, que tiene los canales 5.1/7.1 por separado.
    surrounds: Vec<Surround>,
    stereo: Vec<f32>,
    device_ok: [bool; 4],
    /// Por canal: Windows ya atenúa su captura con el volumen del dispositivo.
    windows_volume: [bool; 4],
    master_gain: SmoothedGain,
    /// Volumen general de los canales con salida propia, que no pasan por la mezcla.
    own_master: Vec<SmoothedGain>,
    monitor_gain: SmoothedGain,
    ducker: Ducker,
    ducking: crate::config::DuckingSettings,
    /// Compensa que Windows ya haya atenuado la voz con el volumen de Chat.
    duck_sensitivity: f32,
    targets: [f32; 4],
    master_target: f32,
    monitor_target: f32,
    monitor_on: bool,
    buses: Vec<Vec<f32>>,
    tmp: Vec<f32>,
    mono: Vec<f32>,
    /// Mezcla de retransmisión (modo streamer).
    stream_on: bool,
    stream_gains: Vec<SmoothedGain>,
    stream_targets: [f32; 4],
    stream_master: SmoothedGain,
    stream_master_target: f32,
    stream_mic: SmoothedGain,
    stream_mic_target: f32,
    stream_buf: Vec<f32>,
    send: Vec<f32>,
}

impl Mixer {
    fn new() -> Self {
        let fs = SAMPLE_RATE as f32;
        Self {
            version: 0,
            eqs: (0..4).map(|_| Equalizer::new(2)).collect(),
            gains: (0..4).map(|_| SmoothedGain::new(fs, 0.015)).collect(),
            compressors: (0..4).map(|_| Compressor::new(fs)).collect(),
            smart: [false; 4],
            smart_params: [CompressorParams::SMART_VOLUME; 4],
            surrounds: (0..4)
                .map(|_| Surround::new(&[crate::dsp::surround::SPEAKER_FRONT_LEFT, crate::dsp::surround::SPEAKER_FRONT_RIGHT], fs))
                .collect(),
            stereo: Vec::new(),
            device_ok: [false; 4],
            windows_volume: [false; 4],
            master_gain: SmoothedGain::new(fs, 0.015),
            own_master: (0..4).map(|_| SmoothedGain::new(fs, 0.015)).collect(),
            monitor_gain: SmoothedGain::new(fs, 0.015),
            ducker: Ducker::new(fs),
            ducking: Default::default(),
            duck_sensitivity: 1.0,
            targets: [0.0; 4],
            master_target: 0.0,
            monitor_target: 0.0,
            monitor_on: false,
            buses: vec![Vec::new(); 4],
            tmp: Vec::new(),
            mono: Vec::new(),
            stream_on: false,
            stream_gains: (0..4).map(|_| SmoothedGain::new(fs, 0.015)).collect(),
            stream_targets: [0.0; 4],
            stream_master: SmoothedGain::new(fs, 0.015),
            stream_master_target: 0.0,
            stream_mic: SmoothedGain::new(fs, 0.015),
            stream_mic_target: 0.0,
            stream_buf: Vec::new(),
            send: Vec::new(),
        }
    }

    fn apply_settings(&mut self, s: &Settings, shared: &Shared) {
        for (i, (mine, flag)) in self.device_ok.iter_mut().zip(&shared.device_ok).enumerate() {
            *mine = flag.load(Ordering::Relaxed);
            self.windows_volume[i] = *mine && !shared.device_hw_volume[i].load(Ordering::Relaxed);
        }
        for ch in Channel::ALL {
            let cs = s.channel(ch);
            self.eqs[ch.index()].configure(&cs.eq);
            self.smart[ch.index()] = cs.smart_volume;
            self.smart_params[ch.index()] = CompressorParams::smart(cs.smart_loudness, cs.smart_level);
            self.surrounds[ch.index()].configure(&cs.surround);
            self.targets[ch.index()] = channel_gain(s, ch, self.windows_volume[ch.index()]);
            self.stream_targets[ch.index()] = s.stream_gain(ch);
        }
        self.ducking = s.ducking.clone();
        // Si no oyes el chat (silenciado o a cero), nadie «habla».
        let chat = Channel::Chat.index();
        let chat_volume = s.channel(Channel::Chat).volume;
        self.ducking.enabled &= self.targets[chat] > 0.0 && chat_volume > 0.0;
        self.duck_sensitivity = if self.windows_volume[chat] && !s.stream_active() { 1.0 / chat_volume.max(0.05) } else { 1.0 };
        self.master_target = if s.master_muted { 0.0 } else { s.master_volume };
        self.monitor_on = s.mic.enabled && s.mic.monitor;
        self.monitor_target = if self.monitor_on { s.mic.monitor_volume } else { 0.0 };
        self.stream_on = s.stream_active();
        self.stream_master_target = s.stream_master_gain();
        self.stream_mic_target = s.stream_mic_gain();
    }

    fn render(&mut self, out: &mut [f32], shared: &Shared, sources: &[Arc<Source>]) {
        // Solo recalculamos si la configuración cambió, y con try_read para no bloquear nunca el audio.
        let v = shared.version();
        if v != self.version {
            if let Some(s) = shared.settings.try_read() {
                self.apply_settings(&s, shared);
                self.version = v;
            }
        }

        let n = out.len();
        for bus in &mut self.buses {
            bus.clear();
            bus.resize(n, 0.0);
        }
        self.tmp.resize(n, 0.0);

        for src in sources {
            src.fifo.pop_into(&mut self.tmp);
            src.peak.store(peak(&self.tmp));
            let bus = &mut self.buses[src.channel().index()];
            for (b, x) in bus.iter_mut().zip(&self.tmp) {
                *b += *x;
            }
        }

        // La voz se escucha tal como llega, antes del volumen de Chat.
        self.ducker.listen(&self.buses[Channel::Chat.index()], self.duck_sensitivity, self.ducking.amount_db, self.ducking.enabled);

        // Canales que ahora mismo salen por su propio dispositivo.
        let own = shared.channel_output.read().each_ref().map(Option::is_some);
        let mut own_peak = 0.0f32;
        out.fill(0.0);
        if self.stream_on {
            self.stream_buf.clear();
            self.stream_buf.resize(n, 0.0);
            self.send.resize(n, 0.0);
        }
        for i in 0..4 {
            let bus = &mut self.buses[i];
            if !self.device_ok[i] {
                self.surrounds[i].process(bus, &mut self.stereo);
                bus.copy_from_slice(&self.stereo);
            }
            self.eqs[i].process(bus);
            self.compressors[i].process(bus, 2, &self.smart_params[i], self.smart[i]);
            // Envío a la retransmisión: el canal ya ecualizado, antes de su volumen personal.
            if self.stream_on {
                self.send.copy_from_slice(bus);
                self.stream_gains[i].apply(&mut self.send, 2, self.stream_targets[i]);
                shared.meters.stream_channels[i].store(peak(&self.send));
                for (o, x) in self.stream_buf.iter_mut().zip(&self.send) {
                    *o += *x;
                }
            }
            self.gains[i].apply(bus, 2, self.targets[i]);
            // Solo en la mezcla personal: la retransmisión lleva sus propios volúmenes.
            if i == Channel::Game.index() || (self.ducking.media && i == Channel::Media.index()) {
                self.ducker.apply(bus);
            }
            shared.meters.channels[i].store(peak(bus));
            if own[i] {
                self.own_master[i].apply(bus, 2, self.master_target);
                for x in bus.iter_mut() {
                    *x = soft_clip(*x);
                }
                own_peak = own_peak.max(peak(bus));
                shared.channel_out[i].push(bus);
                continue;
            }
            for (o, x) in out.iter_mut().zip(bus.iter()) {
                *o += *x;
            }
        }
        self.master_gain.apply(out, 2, self.master_target);

        // Escucha del propio micro: va después del master para que su volumen sea independiente.
        if self.monitor_on {
            self.mono.resize(n / 2, 0.0);
            shared.monitor.pop_into(&mut self.mono);
            self.tmp.clear();
            self.tmp.extend(self.mono.iter().flat_map(|x| [*x, *x]));
            self.monitor_gain.apply(&mut self.tmp, 2, self.monitor_target);
            for (o, x) in out.iter_mut().zip(&self.tmp) {
                *o += *x;
            }
        }

        for x in out.iter_mut() {
            *x = soft_clip(*x);
        }
        shared.meters.master.store(peak(out).max(own_peak));

        if self.stream_on {
            self.stream_master.apply(&mut self.stream_buf, 2, self.stream_master_target);
            // El micro va después del volumen general de la retransmisión, como la escucha en la
            // personal: bajar la mezcla no baja tu voz.
            self.mono.resize(n / 2, 0.0);
            shared.stream_mic.pop_into(&mut self.mono);
            self.tmp.clear();
            self.tmp.extend(self.mono.iter().flat_map(|x| [*x, *x]));
            self.stream_mic.apply(&mut self.tmp, 2, self.stream_mic_target);
            for (o, x) in self.stream_buf.iter_mut().zip(&self.tmp) {
                *o = soft_clip(*o + *x);
            }
            shared.meters.stream.store(peak(&self.stream_buf));
            shared.stream_out.push(&self.stream_buf);
        } else if self.stream_buf.len() > 0 {
            // Recién apagada: los vúmetros a cero una vez.
            self.stream_buf.clear();
            shared.meters.stream.store(0.0);
            for m in &shared.meters.stream_channels {
                m.store(0.0);
            }
        }
    }
}

/// Ganancia que aplica el mezclador a un canal en la mezcla personal.
///
/// `windows_volume`: el canal tiene dispositivo virtual y su captura llega ya atenuada por el
/// volumen que `volume_sync` le pone en Windows, así que aquí solo quedan el ChatMix y el refuerzo.
/// No pasa si el dispositivo aplica el volumen en el driver (los cables de VB-Audio): la captura
/// llega entera y el volumen se aplica aquí, igual que en modo streamer (dispositivo al 100 %).
fn channel_gain(s: &Settings, ch: Channel, windows_volume: bool) -> f32 {
    let cs = s.channel(ch);
    if cs.muted {
        return 0.0;
    }
    let volume = if windows_volume && !s.stream_active() { 1.0 } else { cs.volume };
    volume * s.chatmix_gain(ch) * db_to_lin(cs.boost_db.clamp(-12.0, 12.0))
}

/// Sigue una lista de prioridad: sabe qué dispositivo toca ahora y solo lo recalcula si algo cambia
/// (la configuración, los dispositivos conectados o el plazo de uno que no se pudo abrir).
pub(super) struct Picker {
    flow: EDataFlow,
    list: PriorityList,
    wish: Option<Wish>,
    target: Option<DeviceInfo>,
    cooling: Cooling,
    home: Home,
    settings_seen: u64,
    devices_seen: u64,
    /// La lista de `Shared` puede ir por detrás de lo que acaba de pasar: se le pregunta a Windows.
    fresh: bool,
}

impl Picker {
    pub(super) fn new(flow: EDataFlow, list: PriorityList) -> Self {
        Self { flow, list, wish: None, target: None, cooling: Cooling::default(), home: Home::default(), settings_seen: 0, devices_seen: 0, fresh: true }
    }

    pub(super) fn target(&self) -> Option<&DeviceInfo> {
        self.target.as_ref()
    }

    fn failed_lately(&self, id: &str) -> bool {
        self.cooling.contains(id)
    }

    /// No se pudo abrir: toca probar con el siguiente.
    pub(super) fn failed(&mut self, id: &str) {
        self.cooling.add(id);
        self.fresh = true;
    }

    /// Se ha perdido el que estaba en marcha (desenchufado, o Windows le ha cambiado el formato).
    pub(super) fn lost(&mut self) {
        self.fresh = true;
    }

    /// Recalcula si hace falta. `forbidden` dice qué dispositivos no valen con esta configuración.
    pub(super) fn update(&mut self, shared: &Shared, forbidden: impl Fn(&Settings, &Devices) -> Vec<String>) {
        let (sv, dv) = (shared.version(), shared.devices_version.load(Ordering::Acquire));
        let expired = self.cooling.expire();
        let devices_moved = self.fresh || dv != self.devices_seen;
        if !devices_moved && !expired && sv == self.settings_seen {
            return;
        }
        let known = shared.devices.read().clone();
        let wish = {
            let s = shared.settings.read();
            s.wish(self.list, forbidden(&s, &known))
        };
        self.settings_seen = sv;
        // Mover un fader también cambia la versión: sin nada nuevo que elegir, no se molesta a Windows.
        if !devices_moved && !expired && self.wish.as_ref() == Some(&wish) {
            return;
        }
        let mut now = if self.flow == eRender { known.outputs } else { known.inputs };
        if self.fresh || now.is_empty() {
            now = wasapi::list_devices(self.flow).unwrap_or(now);
        }
        // Uno que se desenchufa deja de estar castigado: al volver se usa enseguida.
        self.cooling.keep_connected(&now);
        let default = if wish.auto || wish.spare { wasapi::default_device_id(self.flow, eConsole) } else { None };
        self.target = self.home.pick(&wish, &now, default.as_deref(), self.target.as_ref(), &self.cooling);
        self.wish = Some(wish);
        (self.devices_seen, self.fresh) = (dv, false);
    }

    /// «Altavoces», o «Altavoces (de reserva)» si no es la primera opción.
    pub(super) fn describe(&self) -> String {
        let Some(t) = &self.target else { return String::new() };
        let spare = self.wish.as_ref().is_some_and(|w| {
            !w.auto && w.order.first().is_some_and(|first| priority::find(first, std::slice::from_ref(t), &w.order, &w.names).is_none())
        });
        if spare { trf!("{} (de reserva)", "{} (fallback)", t.name) } else { t.name.clone() }
    }

    /// Por qué no hay ninguno.
    pub(super) fn why_none(&self) -> String {
        match &self.wish {
            Some(w) if !w.auto && !w.order.is_empty() && w.order.iter().all(|id| w.forbidden.contains(id)) => {
                tr!("lo elegido es un dispositivo virtual; elige uno real", "the selected device is virtual; pick a real one").into()
            }
            Some(w) if w.auto => tr!("no hay ningún dispositivo real conectado", "no real device connected").into(),
            Some(w) if w.order.len() > 1 => tr!("ninguno de los de tu lista está conectado; esperando…", "none of the devices on your list is connected; waiting…").into(),
            _ => tr!("el dispositivo elegido no está conectado; esperando…", "the selected device isn't connected; waiting…").into(),
        }
    }
}

/// Una salida abierta que sigue a su lista de prioridad.
struct Sink {
    picker: Picker,
    stream: Option<(String, RenderStream)>,
    error: Option<String>,
    retry_at: Instant,
}

impl Sink {
    fn new(list: PriorityList) -> Self {
        Self { picker: Picker::new(eRender, list), stream: None, error: None, retry_at: Instant::now() }
    }

    /// Deja abierta la salida que toca. Al cambiar a otra, la nueva se abre antes de soltar la que
    /// suena: si no se puede abrir, no se nota. Devuelve true si ha estrenado una.
    fn ensure(&mut self, shared: &Shared) -> bool {
        for _ in 0..8 {
            let Some(target) = self.picker.target().cloned() else {
                self.stream = None;
                return false;
            };
            if self.stream.as_ref().is_some_and(|(id, _)| *id == target.id) {
                return false;
            }
            if self.picker.failed_lately(&target.id) {
                // Han fallado todos: se insiste, pero con calma.
                self.stream = None;
                if Instant::now() < self.retry_at {
                    return false;
                }
            }
            match wasapi::get_device(Some(&target.id), eRender).and_then(|(dev, _, _)| RenderStream::open(&dev, 2)) {
                Ok(s) => {
                    self.stream = Some((target.id, s));
                    self.error = None;
                    return true;
                }
                Err(e) => {
                    self.error = Some(format!("{}: {e:#}", target.name));
                    self.retry_at = Instant::now() + Duration::from_millis(500);
                    self.picker.failed(&target.id);
                    self.picker.update(shared, output_forbidden);
                }
            }
        }
        false
    }

    fn lost(&mut self, e: anyhow::Error) {
        self.stream = None;
        self.error = Some(format!("{e:#}"));
        self.picker.lost();
        // Al cambiarle el formato en Windows, el dispositivo tarda un momento en volver a dejarse
        // abrir: sin esta pausa se saltaría a la reserva sin motivo.
        thread::sleep(Duration::from_millis(300));
    }
}

/// Una salida nunca puede ser un dispositivo que Rust Sonar captura: se oiría a sí mismo en bucle.
fn output_forbidden(s: &Settings, _: &Devices) -> Vec<String> {
    s.virtual_device_ids()
}

fn output_loop(shared: Arc<Shared>, sources: SourceList) {
    let _com = ComGuard::init();
    wasapi::boost_thread_priority();
    let mut mixer = Mixer::new();
    let mut sink = Sink::new(PriorityList::Output);
    // Reloj propio para mezclar sin salida general (ver más abajo).
    let mut next_block = Instant::now();
    let mut scratch = [0.0f32; 960];
    let mut said = String::new();

    while !shared.quit.load(Ordering::Relaxed) {
        sink.picker.update(&shared, output_forbidden);
        let list = sources.read().clone();
        // El micro también hace sonar algo sin apps: en la escucha o en la retransmisión.
        let mic_only = shared.mic_wanted.load(Ordering::Relaxed) && {
            let s = shared.settings.read();
            s.mic.enabled && (s.mic.monitor || s.stream_mic_gain() > 0.0)
        };
        // La salida solo se abre cuando hay algo que mezclar. Sin fuentes se suelta: Windows deja de
        // procesar audio para Rust Sonar y este hilo duerme hasta que el de sesiones lo despierte.
        let idle = list.is_empty() && !mic_only;
        if idle {
            if sink.stream.take().is_some() {
                shared.meters.master.store(0.0);
                for m in shared.meters.channels.iter().chain(&shared.meters.stream_channels) {
                    m.store(0.0);
                }
            }
            sink.error = None;
        } else if sink.ensure(&shared) {
            // Lo que hubiera en las colas de antes ya no vale.
            for src in list.iter() {
                src.fifo.clear();
            }
        }

        // Lo que ven los demás: por dónde sale (o saldrá, en reposo) y el texto de estado.
        let active = if idle { sink.picker.target().map(|d| d.id.clone()) } else { sink.stream.as_ref().map(|(id, _)| id.clone()) };
        let status = match (&active, &sink.error) {
            (Some(_), _) => trf!("Sonando en: {}", "Playing on: {}", sink.picker.describe()),
            (None, Some(e)) => trf!("No se pudo abrir la salida ({e}); reintentando…", "Couldn't open the output ({e}); retrying…"),
            (None, None) => trf!("Sin salida: {}", "No output: {}", sink.picker.why_none()),
        };
        if *shared.active_output.read() != active {
            *shared.active_output.write() = active;
            // Un canal cuya salida propia sea esta misma vuelve a la mezcla (o sale de ella).
            shared.channel_wake.iter().for_each(|w| w.wake());
        }
        if status != said {
            shared.status.write().output = status.clone();
            said = status;
        }
        set_idle(&shared, idle);
        if idle {
            shared.out_wake.wait(Duration::from_secs(2));
            continue;
        }

        if let Some((_, out)) = sink.stream.as_mut() {
            if let Err(e) = out.write(50, |buf| mixer.render(buf, &shared, &list)) {
                // Típico: AUDCLNT_E_DEVICE_INVALIDATED al desconectar los auriculares.
                sink.lost(e);
            }
            next_block = Instant::now();
            continue;
        }

        // Sin salida general (nada de la lista conectado), la retransmisión y los canales con salida
        // propia tienen que seguir sonando: el ritmo que marcaban los auriculares lo pone el reloj.
        let others = shared.settings.read().stream_active() || shared.channel_output.read().iter().any(Option::is_some);
        if !others {
            shared.meters.master.store(0.0);
            shared.out_wake.wait(Duration::from_millis(500));
            next_block = Instant::now();
            continue;
        }
        let now = Instant::now();
        if now.duration_since(next_block) > Duration::from_millis(200) {
            next_block = now; // el equipo estuvo suspendido: no se recupera lo atrasado de golpe
        }
        while next_block <= now {
            mixer.render(&mut scratch, &shared, &list);
            next_block += Duration::from_millis(10);
        }
        thread::sleep(next_block.saturating_duration_since(Instant::now()));
    }
}

/// Saca un canal por su propia salida (p. ej. la música por los altavoces mientras el juego sigue en
/// los auriculares). El mezclador deja el canal ya procesado en una cola, igual que la
/// retransmisión; si ninguna de sus salidas está conectada, el canal vuelve a la mezcla general.
fn channel_loop(shared: Arc<Shared>, ch: Channel) {
    let _com = ComGuard::init();
    wasapi::boost_thread_priority();
    let i = ch.index();
    let mut sink = Sink::new(PriorityList::Channel(ch));
    let publish = |id: Option<String>| {
        if shared.channel_output.read()[i] != id {
            if id.is_some() {
                shared.channel_out[i].clear();
            }
            shared.channel_output.write()[i] = id;
            shared.out_wake.wake();
        }
    };
    while !shared.quit.load(Ordering::Relaxed) {
        sink.picker.update(&shared, output_forbidden);
        let resting = shared.paused.load(Ordering::Relaxed) || shared.idle.load(Ordering::Relaxed);
        // Si le toca la misma salida que a la mezcla general, va por ella: mejor sincronizado.
        let same = sink.picker.target().is_none_or(|t| shared.active_output.read().as_ref() == Some(&t.id));
        if resting || same {
            sink.stream = None;
            publish(None);
            shared.channel_wake[i].wait(Duration::from_secs(10));
            continue;
        }
        sink.ensure(&shared);
        let id = sink.stream.as_ref().map(|(id, _)| id.clone());
        // Tras un fallo puede haberle tocado la salida general: se mira en la vuelta siguiente.
        if id.is_some() && *shared.active_output.read() == id {
            continue;
        }
        publish(id);
        match sink.stream.as_mut() {
            Some((_, out)) => {
                let r = out.write(50, |buf| {
                    shared.channel_out[i].pop_into(buf);
                });
                if let Err(e) = r {
                    // Antes de la pausa: mientras tanto el canal se oye en la mezcla general.
                    publish(None);
                    sink.lost(e);
                }
            }
            None => {
                shared.channel_wake[i].wait(Duration::from_millis(500));
            }
        }
    }
}

/// Marca si el mezclador está en reposo y, si cambia, avisa a la retransmisión (que va a su ritmo).
fn set_idle(shared: &Shared, idle: bool) {
    if shared.idle.swap(idle, Ordering::Relaxed) != idle {
        shared.stream_wake.wake();
        shared.channel_wake.iter().for_each(|w| w.wake());
    }
}

/// Saca la mezcla de retransmisión por su dispositivo. El ritmo lo marcan los auriculares (el
/// mezclador); este hilo lo lee de la cola, que absorbe la diferencia entre los dos relojes.
/// Solo tiene la salida abierta mientras el mezclador trabaja: en reposo no gasta nada.
fn stream_loop(shared: Arc<Shared>) {
    let _com = ComGuard::init();
    wasapi::boost_thread_priority();
    let set_status = |text: String| {
        if shared.status.read().stream != text {
            shared.status.write().stream = text;
        }
    };
    let sleep = |text: String, secs: u64| {
        set_status(text);
        shared.stream_out.clear();
        shared.meters.stream.store(0.0);
        shared.stream_wake.wait(Duration::from_secs(secs));
    };
    while !shared.quit.load(Ordering::Relaxed) {
        let wanted = {
            let s = shared.settings.read();
            s.streamer.device.clone().filter(|_| s.stream_active())
        };
        let Some(id) = wanted else {
            sleep(String::new(), 10);
            continue;
        };
        if shared.paused.load(Ordering::Relaxed) || shared.idle.load(Ordering::Relaxed) {
            sleep(tr!("En reposo: se activa en cuanto haya algo que retransmitir", "Idle: wakes up as soon as there's something to stream").into(), 10);
            continue;
        }
        let opened = wasapi::get_device(Some(&id), eRender).and_then(|(dev, name, _)| Ok((RenderStream::open(&dev, 2)?, name)));
        let (mut out, name) = match opened {
            Ok(x) => x,
            Err(e) => {
                sleep(trf!("No se pudo abrir la salida de retransmisión ({e:#}); reintentando…", "Couldn't open the stream output ({e:#}); retrying…"), 2);
                continue;
            }
        };
        set_status(trf!("Retransmitiendo en: {name}", "Streaming to: {name}"));
        shared.stream_out.clear();
        let mut version = shared.version();
        while !shared.quit.load(Ordering::Relaxed) && !shared.paused.load(Ordering::Relaxed) && !shared.idle.load(Ordering::Relaxed) {
            let v = shared.version();
            if v != version {
                version = v;
                let s = shared.settings.read();
                if !s.stream_active() || s.streamer.device.as_deref() != Some(id.as_str()) {
                    break;
                }
            }
            if let Err(e) = out.write(50, |buf| {
                shared.stream_out.pop_into(buf);
            }) {
                set_status(trf!("Salida de retransmisión perdida ({e:#}); reintentando…", "Stream output lost ({e:#}); retrying…"));
                thread::sleep(Duration::from_millis(500));
                break;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Mezcla un segundo y medio con el mismo tono en cada canal pedido; devuelve los vúmetros
    /// finales [juego, chat, media, aux] y los de la retransmisión.
    fn mix(edit: impl FnOnce(&mut Settings), playing: &[Channel]) -> ([f32; 4], [f32; 4]) {
        let mut s = Settings::default();
        edit(&mut s);
        let shared = Shared::new(s);
        let sources: Vec<Arc<Source>> = playing.iter().map(|&ch| Source::new(0, None, "prueba".into(), ch)).collect();
        let mut mixer = Mixer::new();
        let mut out = vec![0.0; 960];
        let tone: Vec<f32> = (0..480).flat_map(|i| [0.2 * (i as f32 * std::f32::consts::TAU / 48.0).sin(); 2]).collect();
        for _ in 0..150 {
            for src in &sources {
                src.fifo.push(&tone);
            }
            mixer.render(&mut out, &shared, &sources);
        }
        (shared.meters.channels.each_ref().map(|m| m.load()), shared.meters.stream_channels.each_ref().map(|m| m.load()))
    }

    /// Desenchufar y volver a enchufar, tal como lo vive el motor: avisa `devices_version` y el
    /// `Picker` decide. Con dispositivos inventados: el predeterminado real del equipo no está entre ellos.
    #[test]
    fn picker_leaves_an_unplugged_device_and_comes_back() {
        let dev = |id: &str, name: &str| DeviceInfo { id: id.into(), name: name.into() };
        for (flow, list) in [(eRender, PriorityList::Output), (eCapture, PriorityList::Mic)] {
            let all = [dev("hs", "Auriculares (Arctis 7)"), dev("a", "Uno (Realtek)"), dev("b", "Otro (LG)")];
            // (preferido, elegido a mano mientras falta, cambio automático, por dónde va al faltar)
            for (first, by_hand, auto, meanwhile) in [
                (Some("hs"), None, true, Some("a")),
                (Some("hs"), Some("b"), true, Some("b")),
                (None, None, true, Some("a")),
                (None, None, false, Some("a")),
                (Some("hs"), None, false, None),
            ] {
                let mut s = Settings { auto_switch: auto, ..Default::default() };
                s.set_priority(list, vec![first.map(String::from)]);
                let shared = Shared::new(s);
                let mut picker = Picker::new(flow, list);
                picker.fresh = false;
                let mut plug = |devices: &[DeviceInfo], choose: Option<&str>| {
                    *shared.devices.write() = Devices { outputs: devices.to_vec(), inputs: devices.to_vec() };
                    shared.devices_version.fetch_add(1, Ordering::Release);
                    picker.update(&shared, |_, _| Vec::new());
                    if let Some(id) = choose {
                        shared.update(|s| s.choose(list, Some(id.into()), devices));
                        picker.update(&shared, |_, _| Vec::new());
                    }
                    picker.target().map(|d| d.id.clone())
                };
                let case = format!("{} {first:?} {by_hand:?} {auto}", list.key());
                assert_eq!(plug(&all, None).as_deref(), Some("hs"), "{case}");
                assert_eq!(plug(&all[1..], by_hand).as_deref(), meanwhile, "{case}: desenchufado");
                assert_eq!(plug(&all, None).as_deref(), Some("hs"), "{case}: de vuelta");
            }
        }
    }

    #[test]
    fn discord_echo_scene_follows_where_the_mix_plays() {
        let app = |name: &str, device: &str| SessionProcess { pid: 1, name: name.into(), peak: 0.0, devices: vec![device.into()], nested: false };
        let scene = |s: &Settings, procs: &[SessionProcess]| {
            let devices: Vec<_> = s.channels.iter().map(|c| c.device.clone()).collect();
            echo_scene(s, &devices, ["cascos".to_string()].into_iter(), procs)
        };
        let mut s = Settings::default();
        s.channel_mut(Channel::Chat).device = Some("chat".into());
        s.mic.output_device = Some("cable".into());
        s.mic.enabled = true;
        s.streamer.device = Some("directo".into());
        let found = scene(&s, &[app("discord", "cascos")]);
        assert_eq!((found.inputs, found.outputs, found.mic), (vec!["chat".into()], vec!["cascos".into()], Some("cable".into())));

        // Juego sin dispositivo: el juego solo se oye en los auriculares, así que ahí no se silencia.
        assert!(scene(&s, &[app("juego", "cascos")]).outputs.is_empty());
        s.channel_mut(Channel::Game).device = Some("juego".into());
        assert_eq!(scene(&s, &[app("juego", "cascos")]).outputs, ["cascos"]);

        s.streamer.enabled = true;
        s.mic.enabled = false;
        let found = scene(&s, &[]);
        assert_eq!((found.outputs, found.mic), (vec!["cascos".into(), "directo".into()], None));
        s.discord_no_echo = false;
        assert_eq!(scene(&s, &[]), echo::Scene::default());
    }

    #[test]
    fn ducking_lowers_the_game_only_while_chat_sounds() {
        use Channel::*;
        let on = |s: &mut Settings| (s.ducking.enabled, s.ducking.amount_db) = (true, 12.0);
        let low = 0.2 * db_to_lin(-12.0);
        let near = |a: f32, b: f32| (a - b).abs() < 0.015;

        let (m, _) = mix(on, &[Game, Media]);
        assert!(near(m[0], 0.2), "sin voz no baja: {m:?}");
        let (m, _) = mix(on, &[Game, Chat, Media, Aux]);
        assert!(near(m[0], low) && near(m[1], 0.2) && near(m[2], 0.2) && near(m[3], 0.2), "{m:?}");
        let (m, _) = mix(|s| { on(s); s.ducking.media = true }, &[Game, Chat, Media]);
        assert!(near(m[0], low) && near(m[2], low), "{m:?}");
        let (m, _) = mix(|_| {}, &[Game, Chat]);
        assert!(near(m[0], 0.2), "apagado de fábrica: {m:?}");
        let (m, _) = mix(|s| { on(s); s.channel_mut(Chat).muted = true }, &[Game, Chat]);
        assert!(near(m[0], 0.2), "con el chat silenciado no baja: {m:?}");
    }

    #[test]
    fn ducking_does_not_touch_the_stream_mix() {
        let (m, stream) = mix(
            |s| {
                s.ducking.enabled = true;
                s.streamer.enabled = true;
                s.streamer.device = Some("obs".into());
            },
            &[Channel::Game, Channel::Chat],
        );
        assert!(m[0] < 0.1 && (stream[0] - 0.2).abs() < 0.015, "{m:?} {stream:?}");
    }

    /// Un canal con salida propia sale por su cola con todo aplicado y deja la mezcla general.
    #[test]
    fn a_channel_with_its_own_output_leaves_the_main_mix() {
        let mut s = Settings::default();
        s.channel_mut(Channel::Media).volume = 0.5;
        s.master_volume = 0.5;
        s.streamer.enabled = true;
        s.streamer.device = Some("obs".into());
        let shared = Shared::new(s);
        shared.channel_output.write()[Channel::Media.index()] = Some("altavoces".into());
        let src = [Channel::Game, Channel::Media].map(|ch| Source::new(0, None, "prueba".into(), ch));
        let mut mixer = Mixer::new();
        let (mut out, mut own) = (vec![0.0; 960], vec![0.0; 960]);
        let tone: Vec<f32> = (0..480).flat_map(|i| [0.4 * (i as f32 * std::f32::consts::TAU / 48.0).sin(); 2]).collect();
        let run = |mixer: &mut Mixer, out: &mut [f32], own: &mut [f32], playing: &[Arc<Source>]| {
            for _ in 0..100 {
                playing.iter().for_each(|s| s.fifo.push(&tone));
                mixer.render(out, &shared, playing);
                shared.channel_out[Channel::Media.index()].pop_into(own);
            }
        };
        run(&mut mixer, &mut out, &mut own, &src[1..]);
        assert!(peak(&out) < 1e-4, "Media ya no está en la mezcla");
        assert!((peak(&own) - 0.4 * 0.5 * 0.5).abs() < 0.01, "volumen del canal y general: {}", peak(&own));
        assert!((shared.meters.master.load() - peak(&own)).abs() < 0.01, "el vúmetro general la cuenta");
        assert!((shared.meters.stream_channels[Channel::Media.index()].load() - 0.4).abs() < 0.02, "la retransmisión no cambia");
        // Se desconecta su salida: vuelve a la mezcla.
        shared.channel_output.write()[Channel::Media.index()] = None;
        run(&mut mixer, &mut out, &mut own, &src[1..]);
        assert!((peak(&out) - 0.1).abs() < 0.01, "{}", peak(&out));
    }

    #[test]
    fn device_channels_leave_volume_to_windows() {
        let mut s = Settings::default();
        s.channel_mut(Channel::Media).volume = 0.25;
        assert_eq!(channel_gain(&s, Channel::Media, false), 0.25);
        // Con dispositivo virtual presente, el 25 % ya lo aplica Windows: aquí ganancia unidad.
        assert_eq!(channel_gain(&s, Channel::Media, true), 1.0);
        s.channel_mut(Channel::Media).boost_db = 6.0;
        assert!((channel_gain(&s, Channel::Media, true) - 1.9953).abs() < 1e-3);
        s.channel_mut(Channel::Media).muted = true;
        assert_eq!(channel_gain(&s, Channel::Media, true), 0.0);
    }

    /// Los cables de VB-Audio aplican el volumen en el driver: su loopback llega entero, así que el
    /// mezclador tiene que poner el volumen del canal (antes los faders no hacían nada).
    #[test]
    fn hardware_volume_devices_get_volume_in_the_mixer() {
        let mut s = Settings::default();
        s.channel_mut(Channel::Media).volume = 0.25;
        // windows_volume = dispositivo presente y sin volumen por hardware.
        assert_eq!(channel_gain(&s, Channel::Media, false), 0.25);
        s.channel_mut(Channel::Media).boost_db = 6.0;
        assert!((channel_gain(&s, Channel::Media, false) - 0.25 * 1.9953).abs() < 1e-3);
    }

    #[test]
    fn streamer_mode_applies_personal_volume_in_the_mixer() {
        let mut s = Settings::default();
        s.channel_mut(Channel::Media).volume = 0.25;
        s.streamer.enabled = true;
        s.streamer.device = Some("obs".into());
        // El dispositivo está al 100 % en Windows: el volumen personal lo pone el mezclador.
        assert_eq!(channel_gain(&s, Channel::Media, true), 0.25);
        // Silenciar el canal para ti no lo quita de la retransmisión.
        s.channel_mut(Channel::Media).muted = true;
        assert_eq!(channel_gain(&s, Channel::Media, true), 0.0);
        assert_eq!(s.stream_gain(Channel::Media), 1.0);
    }

    /// Mide lo que suena en una salida (captura en loopback) durante 3 s. Sirve para comprobar que la
    /// mezcla de retransmisión llega a su dispositivo:
    /// `$env:RUST_SONAR_PROBE_OUT="{id}"; cargo test --release -- --ignored probe_output_level --nocapture`
    #[test]
    #[ignore]
    fn probe_output_level() {
        let _com = ComGuard::init();
        let id = std::env::var("RUST_SONAR_PROBE_OUT").expect("falta RUST_SONAR_PROBE_OUT con el ID de la salida");
        let (dev, name, _) = wasapi::get_device(Some(&id), eRender).unwrap();
        let mut cap = CaptureStream::loopback(&dev).unwrap();
        let (mut scratch, mut max, t) = (Vec::new(), 0f32, Instant::now());
        while t.elapsed() < Duration::from_secs(3) {
            cap.read(100, &mut scratch, |x| max = max.max(peak(x))).unwrap();
        }
        println!("{name}: pico {:.1} dBFS", crate::dsp::lin_to_db(max));
    }

    /// Cortes y chasquidos del tono de `play_tone` (440 Hz) en la salida `RUST_SONAR_PROBE_OUT` durante
    /// `PROBE_SECS`: en un seno limpio x[n+1] + x[n-1] = 2·cos(w)·x[n]; un salto rompe la igualdad.
    #[test]
    #[ignore]
    fn probe_glitches() {
        let _com = ComGuard::init();
        let id = std::env::var("RUST_SONAR_PROBE_OUT").expect("falta RUST_SONAR_PROBE_OUT con el ID de la salida");
        let secs: u64 = std::env::var("PROBE_SECS").ok().and_then(|s| s.parse().ok()).unwrap_or(10);
        let (dev, name, _) = wasapi::get_device(Some(&id), eRender).unwrap();
        let mut cap = CaptureStream::loopback(&dev).unwrap();
        let ch = cap.channels();
        let (mut scratch, mut x, t) = (Vec::new(), Vec::new(), Instant::now());
        while t.elapsed() < Duration::from_secs(secs) {
            cap.read(100, &mut scratch, |s| x.extend(s.iter().step_by(ch).copied())).unwrap();
        }
        let amp = peak(&x);
        let k = 2.0 * (std::f32::consts::TAU * 440.0 / SAMPLE_RATE as f32).cos();
        let mut last = 0;
        let mut glitches = 0;
        for i in 1..x.len() - 1 {
            // Los del mismo sitio (5 ms) son uno solo.
            if (x[i + 1] + x[i - 1] - k * x[i]).abs() > amp * 0.05 && i > last + 240 {
                glitches += 1;
                last = i;
            }
        }
        println!("LIMPIEZA {name}: {glitches} saltos en {:.1} s, pico {:.1} dBFS", x.len() as f32 / SAMPLE_RATE as f32, crate::dsp::lin_to_db(amp));
    }

    /// ¿Vuelve a sonar en algún sitio lo que sale por el micro virtual? Reproduce pitidos en
    /// `RUST_SONAR_PROBE_OUT` (la entrada del cable del micro) y mide cada salida en loopback, antes
    /// y durante. `cargo test --release --bin rust_sonar -- --ignored probe_mic_echo --nocapture`
    #[test]
    #[ignore]
    fn probe_mic_echo() {
        let _com = ComGuard::init();
        let id = std::env::var("RUST_SONAR_PROBE_OUT").expect("falta RUST_SONAR_PROBE_OUT");
        let (src_dev, src_name, _) = wasapi::get_device(Some(&id), eRender).unwrap();
        let outs = wasapi::list_devices(eRender).unwrap();
        let mut caps: Vec<(String, CaptureStream, f32, f32)> = outs
            .iter()
            .filter(|d| d.id != id)
            .filter_map(|d| wasapi::get_device(Some(&d.id), eRender).ok().and_then(|(dev, ..)| CaptureStream::loopback(&dev).ok()).map(|c| (d.name.clone(), c, 0.0, 0.0)))
            .collect();
        // Y cada programa que tenga una sesión de sonido, por separado.
        for p in wasapi::list_session_processes().unwrap_or_default() {
            if let Ok(c) = CaptureStream::process_loopback(p.pid) {
                caps.push((format!("proceso {} ({})", p.name, p.pid), c, 0.0, 0.0));
            }
        }
        // Nivel del tono de 700 Hz (Goertzel) en el primer canal: así la voz de la llamada no cuenta.
        fn tone_level(x: &[f32], channels: usize) -> f32 {
            let w = 2.0 * std::f32::consts::PI * 700.0 / 48000.0;
            let (c, mut s1, mut s2) = (2.0 * w.cos(), 0f32, 0f32);
            let n = x.len() / channels.max(1);
            for v in x.iter().step_by(channels.max(1)) {
                let s0 = v + c * s1 - s2;
                s2 = s1;
                s1 = s0;
            }
            (s1 * s1 + s2 * s2 - c * s1 * s2).max(0.0).sqrt() * 2.0 / n.max(1) as f32
        }
        // Pitidos de 120 ms en un patrón irregular: si el mismo patrón vuelve desplazado, es eco.
        const BEEPS: [u128; 5] = [0, 600, 1000, 1900, 2300];
        let mut timeline: Vec<Vec<(u128, f32)>> = vec![Vec::new(); caps.len()];
        let mut scratch = Vec::new();
        let mut out = RenderStream::open(&src_dev, 2).unwrap();
        let (mut phase, t) = (0f32, Instant::now());
        while t.elapsed() < Duration::from_secs(4) {
            let ms = t.elapsed().as_millis();
            let on = BEEPS.iter().any(|b| ms >= *b && ms < b + 120);
            out.write(10, |buf| {
                for f in buf.chunks_exact_mut(2) {
                    let v = if on { phase.sin() * 0.1 } else { 0.0 };
                    phase += 2.0 * std::f32::consts::PI * 700.0 / 48000.0;
                    f[0] = v;
                    f[1] = v;
                }
            })
            .unwrap();
            for (i, (_, c, ..)) in caps.iter_mut().enumerate() {
                let ch = c.channels() as usize;
                let _ = c.read(0, &mut scratch, |x| timeline[i].push((t.elapsed().as_millis(), tone_level(x, ch))));
            }
        }
        println!("PITIDOS de 700 Hz en {src_name} (-20 dBFS) a los {BEEPS:?} ms");
        for ((name, ..), tl) in caps.iter().zip(&timeline) {
            // Tramos en los que el tono pasa de -80 dB.
            let mut spans: Vec<(u128, u128, f32)> = Vec::new();
            for &(ms, lvl) in tl {
                if lvl < 1e-4 {
                    continue;
                }
                match spans.last_mut() {
                    Some(s) if ms <= s.1 + 40 => {
                        s.1 = ms;
                        s.2 = s.2.max(lvl);
                    }
                    _ => spans.push((ms, ms, lvl)),
                }
            }
            let txt: Vec<String> = spans.iter().map(|(a, b, l)| format!("{a}-{b} ms ({:.0} dB)", crate::dsp::lin_to_db(*l))).collect();
            println!("  {name}: {}", if txt.is_empty() { "nada".into() } else { txt.join(", ") });
        }
    }

    #[test]
    fn chatmix_still_applies_to_device_channels() {
        let s = Settings { chatmix: 0.5, ..Default::default() };
        assert_eq!(channel_gain(&s, Channel::Game, true), 0.5);
    }

    #[test]
    fn wanted_defaults_need_existing_devices() {
        let mut s = Settings::default();
        s.channel_mut(Channel::Game).device = Some("game".into());
        let none = wanted_defaults(&s, &Devices::default());
        assert_eq!(none.render, None);
        let devices = Devices {
            outputs: vec![crate::state::DeviceInfo { id: "game".into(), name: "SteelSeries Sonar - Gaming (X)".into() }],
            inputs: vec![],
        };
        let d = wanted_defaults(&s, &devices);
        assert_eq!(d.render.as_deref(), Some("game"));
        // Sin dispositivo de Chat, las comunicaciones también van a Juego.
        assert_eq!(d.communications.as_deref(), Some("game"));
        assert_eq!(d.capture, None);
    }

    #[test]
    fn sink_is_the_default_when_there_is_no_game_device() {
        let s = Settings { sink_device: Some("hd".into()), ..Default::default() };
        let devices = Devices {
            outputs: vec![crate::state::DeviceInfo { id: "hd".into(), name: "Altavoces (High Definition Audio Device)".into() }],
            inputs: vec![],
        };
        assert_eq!(wanted_defaults(&s, &devices).render.as_deref(), Some("hd"));
    }
}
