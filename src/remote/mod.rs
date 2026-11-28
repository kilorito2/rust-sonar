//! Modo remoto: controlar Rust Sonar desde el celular por la red local.
//!
//! - `routes`: router de la LAN (allowlist) que reutiliza los handlers de `api.rs`.
//! - `auth`: token Bearer en tiempo constante.
//! - `ws`: WebSocket de estado y vúmetros.
//! - `mdns`: anuncio `_rustsonar._tcp.local.`.
//! - `net`: IP de la red local y nombre de la PC.
//! - `qr`: payload y matriz del QR de emparejamiento.
//!
//! Ciclo de vida: `supervise` es una tarea del runtime de un hilo de la API. Con el modo apagado
//! duerme en un `Notify` (sin timers, sin sockets, sin mDNS); `notify()` la despierta cuando la
//! ventana cambia la configuración o se regenera el token, y entonces levanta o baja el listener de
//! `0.0.0.0:remote_port` y el anuncio mDNS en caliente. Spec: `docs/remote/SPEC.md`.

pub mod auth;
mod mdns;
pub mod net;
pub mod qr;
pub mod routes;
mod ws;

use crate::config::{Channel, EQ_PRESETS, EqTarget};
use crate::state::Shared;
use axum::Json;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::net::Ipv4Addr;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use tokio::sync::{Notify, oneshot};

// ───────────────────────────── Estado que ve el celular ─────────────────────────────

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Level {
    pub volume: f32,
    pub muted: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ChatMixView {
    pub enabled: bool,
    pub value: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ChannelView {
    pub id: &'static str,
    pub volume: f32,
    pub muted: bool,
    pub boost_db: f32,
    pub smart_volume: bool,
    pub spatial: bool,
    pub preset: Option<String>,
    pub preset_modified: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct MicView {
    pub enabled: bool,
    pub muted: bool,
    pub volume: f32,
    pub noise_suppression: bool,
    pub suppression: &'static str,
    pub preset: Option<String>,
    pub preset_modified: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SendView {
    pub id: &'static str,
    pub volume: f32,
    pub muted: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct StreamerView {
    pub enabled: bool,
    /// Hay salida de retransmisión asignada (sin decir cuál).
    pub available: bool,
    pub volume: f32,
    pub muted: bool,
    pub channels: Vec<SendView>,
    pub mic: Level,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct RemoteApp {
    pub name: String,
    pub channel: &'static str,
    /// false si Windows no dejó capturarla o enrutarla.
    pub ok: bool,
}

/// Todo lo que ve el celular. Sin IDs de dispositivos, rutas, atajos, puertos, PIDs ni el token.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct RemoteState {
    pub name: String,
    pub paused: bool,
    pub master: Level,
    pub chatmix: ChatMixView,
    pub channels: Vec<ChannelView>,
    pub mic: MicView,
    pub streamer: StreamerView,
    pub apps: Vec<RemoteApp>,
    /// target ("game", …, "mic") → nombres de presets: los integrados (por su clave en español, la
    /// misma de la API) y después los del usuario.
    pub presets: BTreeMap<&'static str, Vec<String>>,
}

pub fn remote_state(sh: &Shared) -> RemoteState {
    // Primero las apps y después la configuración, sin tener los dos locks a la vez.
    let playing: Vec<(String, bool)> = sh.apps.read().iter().map(|a| (a.name.to_ascii_lowercase(), a.error.is_none())).collect();
    let s = sh.settings.read();
    let channels = Channel::ALL
        .iter()
        .map(|&ch| {
            let c = s.channel(ch);
            let t = EqTarget::Channel(ch);
            ChannelView {
                id: t.key(),
                volume: c.volume,
                muted: c.muted,
                boost_db: c.boost_db,
                smart_volume: c.smart_volume,
                spatial: c.surround.enabled,
                preset: s.active_preset(t).map(str::to_string),
                preset_modified: s.preset_modified(t),
            }
        })
        .collect();
    let presets = EqTarget::ALL
        .iter()
        .map(|&t| {
            let mut names: Vec<String> = EQ_PRESETS.iter().map(|n| n.to_string()).collect();
            names.extend(s.presets_for(t).map(|p| p.name.clone()));
            (t.key(), names)
        })
        .collect();
    // Una entrada por ejecutable (Chrome tiene varios procesos), con el canal al que va ahora.
    let mut apps: Vec<RemoteApp> = Vec::new();
    for (name, ok) in playing {
        if !apps.iter().any(|x| x.name == name) {
            apps.push(RemoteApp { channel: EqTarget::Channel(s.route_for(&name)).key(), ok, name });
        }
    }
    apps.sort_by(|a, b| a.name.cmp(&b.name));
    RemoteState {
        name: pc_name().to_string(),
        paused: sh.paused.load(Ordering::Relaxed),
        master: Level { volume: s.master_volume, muted: s.master_muted },
        chatmix: ChatMixView { enabled: s.chatmix_enabled, value: s.chatmix },
        channels,
        mic: MicView {
            enabled: s.mic.enabled,
            muted: s.mic.muted,
            volume: s.mic.volume,
            noise_suppression: s.mic.noise_suppression,
            suppression: s.mic.suppression.key(),
            preset: s.active_preset(EqTarget::Mic).map(str::to_string),
            preset_modified: s.preset_modified(EqTarget::Mic),
        },
        streamer: StreamerView {
            enabled: s.streamer.enabled,
            available: s.streamer.device.is_some(),
            volume: s.streamer.volume,
            muted: s.streamer.muted,
            channels: Channel::ALL
                .iter()
                .map(|&ch| SendView { id: EqTarget::Channel(ch).key(), volume: s.streamer.channels[ch.index()].volume, muted: s.streamer.channels[ch.index()].muted })
                .collect(),
            mic: Level { volume: s.streamer.mic.volume, muted: s.streamer.mic.muted },
        },
        apps,
        presets,
    }
}

/// Nombre de la PC (se lee una vez).
pub fn pc_name() -> &'static str {
    static NAME: OnceLock<String> = OnceLock::new();
    NAME.get_or_init(net::pc_name)
}

// ───────────────────────────── Ciclo de vida ─────────────────────────────

static WAKE: Notify = Notify::const_new();
/// Cambia cada vez que se baja el listener: los WebSockets abiertos lo comparan y se cierran.
static GENERATION: AtomicU64 = AtomicU64::new(0);
static STATUS: Mutex<Status> = Mutex::new(Status::off());

/// Estado del listener remoto (para Ajustes).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Status {
    pub running: bool,
    pub port: u16,
    pub error: Option<String>,
    pub ip: Option<Ipv4Addr>,
    pub mdns: bool,
    /// Existe la regla del firewall que crea el instalador (None = no se sabe).
    pub firewall_rule: Option<bool>,
}

impl Status {
    const fn off() -> Self {
        Self { running: false, port: 0, error: None, ip: None, mdns: false, firewall_rule: None }
    }
}

pub fn generation() -> u64 {
    GENERATION.load(Ordering::Acquire)
}

/// Despierta al supervisor para que aplique la configuración remota actual.
pub fn notify() {
    WAKE.notify_one();
}

/// La parte de la configuración que le importa al supervisor.
pub fn remote_fields(s: &crate::config::Settings) -> (bool, u16, Option<String>) {
    (s.remote_enabled, s.remote_port, s.remote_iface.clone())
}

struct Running {
    port: u16,
    stop: oneshot::Sender<()>,
    task: tokio::task::JoinHandle<()>,
    mdns: Option<mdns::Announcer>,
    firewall_rule: Option<bool>,
}

/// Tarea del runtime de la API: levanta y baja el listener remoto según la configuración.
pub async fn supervise(sh: Arc<Shared>) {
    let mut running: Option<Running> = None;
    loop {
        reconcile(&sh, &mut running).await;
        if running.is_some() {
            // Prendido: además se revisa cada 30 s por si cambió la IP (otra WiFi, DHCP).
            tokio::select! {
                _ = WAKE.notified() => {}
                _ = tokio::time::sleep(Duration::from_secs(30)) => {}
            }
        } else {
            // Apagado: dormida hasta que alguien cambie la configuración. Sin timers.
            WAKE.notified().await;
        }
    }
}

async fn reconcile(sh: &Arc<Shared>, running: &mut Option<Running>) {
    let (enabled, port, iface) = remote_fields(&sh.settings.read());
    if !enabled {
        if let Some(r) = running.take() {
            stop(r).await;
            println!("[remoto] apagado");
        }
        *STATUS.lock() = Status::off();
        return;
    }
    // La primera vez que se prende: token nuevo, guardado en la configuración.
    if sh.settings.read().remote_token.is_none() {
        sh.update(|s| {
            if s.remote_token.is_none() {
                s.remote_token = Some(auth::generate_token());
            }
        });
    }
    if running.as_ref().is_some_and(|r| r.port != port) {
        stop(running.take().unwrap()).await;
    }
    if running.is_none() {
        let listener = match tokio::net::TcpListener::bind((Ipv4Addr::UNSPECIFIED, port)).await {
            Ok(l) => l,
            Err(e) => {
                eprintln!("[remoto] no se pudo abrir el puerto {port}: {e}");
                *STATUS.lock() = Status { port, error: Some(trf!("No se pudo abrir el puerto {port}: {e}", "Couldn't open port {port}: {e}")), ..Status::off() };
                return;
            }
        };
        let (tx, rx) = oneshot::channel::<()>();
        let app = routes::router(sh.clone());
        let task = tokio::spawn(async move {
            if let Err(e) = axum::serve(listener, app).with_graceful_shutdown(async { rx.await.ok(); }).await {
                eprintln!("[remoto] {e}");
            }
        });
        println!("[remoto] escuchando en 0.0.0.0:{port}");
        let firewall_rule = tokio::task::spawn_blocking(firewall_rule_exists).await.ok().flatten();
        *running = Some(Running { port, stop: tx, task, mdns: None, firewall_rule });
    }
    let Some(r) = running.as_mut() else { return };

    // mDNS solo por la red elegida; si cambia la IP, se vuelve a anunciar.
    let chosen = tokio::task::spawn_blocking(move || net::choose(&net::lan_interfaces(), iface.as_deref()).cloned()).await.ok().flatten();
    let ip = chosen.as_ref().map(|i| i.ip);
    if r.mdns.as_ref().map(|a| (a.ip, a.port)) != ip.map(|ip| (ip, port)) {
        if let Some(old) = r.mdns.take() {
            let _ = tokio::task::spawn_blocking(move || old.stop()).await;
        }
        if let Some(ip) = ip {
            match mdns::Announcer::start(pc_name(), ip, port) {
                Ok(a) => r.mdns = Some(a),
                Err(e) => eprintln!("[remoto] mDNS: {e:#}"),
            }
        }
    }
    *STATUS.lock() = Status { running: true, port, error: None, ip, mdns: r.mdns.is_some(), firewall_rule: r.firewall_rule };
}

/// Baja el listener: deja de aceptar, cierra los WebSockets y apaga el mDNS.
async fn stop(r: Running) {
    GENERATION.fetch_add(1, Ordering::AcqRel);
    let _ = r.stop.send(());
    if let Some(a) = r.mdns {
        let _ = tokio::task::spawn_blocking(move || a.stop()).await;
    }
    let mut task = r.task;
    if tokio::time::timeout(Duration::from_secs(3), &mut task).await.is_err() {
        task.abort();
    }
}

/// Nombres de las reglas que crea el instalador (installer/RustSonar.iss).
pub const FIREWALL_RULE_TCP: &str = "Rust Sonar Remote (TCP)";
pub const FIREWALL_RULE_MDNS: &str = "Rust Sonar Remote (mDNS)";

/// ¿Existe la regla del firewall del instalador? (`netsh` devuelve error si no hay ninguna.)
fn firewall_rule_exists() -> Option<bool> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let status = std::process::Command::new("netsh")
        .args(["advfirewall", "firewall", "show", "rule", &format!("name={FIREWALL_RULE_TCP}")])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .ok()?;
    Some(status.success())
}

// ───────────────────────────── Datos para la ventana (solo listener local) ─────────────────────────────

/// Lo que la ventana necesita para la tarjeta «Control remoto».
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct UiInfo {
    pub enabled: bool,
    pub status: Status,
    pub name: String,
    /// WebSockets abiertos ahora (≈ celulares conectados).
    pub clients: usize,
    pub max_clients: usize,
    pub interfaces: Vec<net::Iface>,
    /// Adaptador en uso (el elegido o el automático).
    pub iface: Option<String>,
    /// Payload del QR; None si el modo no está escuchando o no hay red.
    pub pair_url: Option<String>,
}

/// `Host` de loopback: así una web no puede leer el token con *DNS rebinding*.
fn loopback_host(headers: &HeaderMap) -> bool {
    let Some(host) = headers.get(header::HOST).and_then(|h| h.to_str().ok()) else { return false };
    let name = host.rsplit_once(':').map_or(host, |(h, port)| if port.chars().all(|c| c.is_ascii_digit()) { h } else { host });
    matches!(name, "127.0.0.1" | "localhost" | "[::1]")
}

fn ui_info(sh: &Shared) -> UiInfo {
    let (enabled, port, iface, token) = {
        let s = sh.settings.read();
        (s.remote_enabled, s.remote_port, s.remote_iface.clone(), s.remote_token.clone())
    };
    let status = STATUS.lock().clone();
    let interfaces = net::lan_interfaces();
    let chosen = net::choose(&interfaces, iface.as_deref()).cloned();
    // La IP cambió desde el último anuncio: que el supervisor lo rehaga.
    if status.running && chosen.as_ref().map(|i| i.ip) != status.ip {
        notify();
    }
    let pair_url = match (&chosen, &token) {
        (Some(i), Some(t)) if status.running => Some(qr::pair_url(&i.ip.to_string(), port, t, pc_name())),
        _ => None,
    };
    UiInfo {
        enabled,
        status,
        name: pc_name().to_string(),
        clients: ws::clients(),
        max_clients: ws::MAX_CLIENTS,
        iface: chosen.map(|i| i.name),
        interfaces,
        pair_url,
    }
}

/// GET /api/ui/remote (solo listener local).
pub async fn ui_remote(State(sh): State<Arc<Shared>>, headers: HeaderMap) -> Response {
    if !loopback_host(&headers) {
        return StatusCode::FORBIDDEN.into_response();
    }
    let sh2 = sh.clone();
    match tokio::task::spawn_blocking(move || ui_info(&sh2)).await {
        Ok(info) => Json(info).into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// POST /api/ui/remote/regenerate (solo listener local): token nuevo; los celulares emparejados
/// dejan de funcionar y sus WebSockets se cierran.
pub async fn ui_regenerate(State(sh): State<Arc<Shared>>, headers: HeaderMap) -> Response {
    if !loopback_host(&headers) {
        return StatusCode::FORBIDDEN.into_response();
    }
    sh.update(|s| s.remote_token = Some(auth::generate_token()));
    println!("[remoto] token regenerado");
    ui_remote(State(sh), headers).await
}

#[cfg(test)]
mod tests;
