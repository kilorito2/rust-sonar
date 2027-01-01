//! Sin eco al compartir la pantalla en Discord (issue #21).
//!
//! Al compartir la pantalla entera, Discord captura lo que suena en todas las salidas menos lo suyo.
//! Pero las voces de la llamada las saca Rust Sonar por los auriculares, y el micro por su cable:
//! para Discord son el sonido de otra app, así que se las devuelve a quienes están en la llamada.
//!
//! Windows crea una sesión de Discord en cada salida que captura, y silenciarla deja en silencio esa
//! parte de la captura. Mientras comparte se silencia a Discord en las salidas por las que suena
//! Rust Sonar; el juego le sigue llegando desde el dispositivo virtual de su canal.
//!
//! Hay dos cosas que cuidar:
//! - Captura y reproducción comparten sesión y no se distinguen: silenciar a Discord donde de verdad
//!   suena lo dejaría mudo (ver `targets`).
//! - Windows puede recordar el silencio de cada programa en cada dispositivo. Hay que quitarlo
//!   siempre, o Discord seguiría mudo sin Rust Sonar. Lo que quede puesto si el motor muere a medias se apunta
//!   en un archivo y se quita en cuanto se puede.

use super::wasapi::{self, AppSession, SessionProcess};
use std::collections::{BTreeSet, HashSet};
use std::path::PathBuf;
use std::time::{Duration, Instant};

const DISCORD: [&str; 4] = ["discord", "discordptb", "discordcanary", "discorddevelopment"];

pub fn is_discord(name: &str) -> bool {
    DISCORD.iter().any(|d| name.eq_ignore_ascii_case(d))
}

/// Por dónde pasa el audio de Rust Sonar ahora mismo (IDs de dispositivos de salida). Vacío = no
/// hay que silenciar nada.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Scene {
    /// Donde suenan las apps hacia el mezclador: los canales y la salida silenciosa.
    pub inputs: Vec<String>,
    /// Donde suena la mezcla: auriculares, salidas propias de los canales y retransmisión.
    pub outputs: Vec<String>,
    /// Cable del micro: ahí solo suena el micro procesado.
    pub mic: Option<String>,
}

pub struct EchoGuard {
    /// Lo que hemos silenciado, con su dispositivo. El control sirve aunque Discord ya se haya cerrado.
    muted: Vec<(String, AppSession)>,
    /// Dispositivos en los que un Discord silenciado es cosa nuestra y no del usuario.
    ours: BTreeSet<String>,
    /// Silencios de una ejecución que murió a medias, por quitar.
    pending: BTreeSet<String>,
    /// Salidas en las que Discord suena directamente, sin pasar por Rust Sonar.
    direct: HashSet<String>,
    file: Option<PathBuf>,
}

impl EchoGuard {
    /// `file`: dónde apuntar lo que está silenciado, por si el motor muere sin deshacerlo.
    pub fn new(file: Option<PathBuf>) -> Self {
        let text = file.as_ref().and_then(|f| std::fs::read_to_string(f).ok()).unwrap_or_default();
        let pending: BTreeSet<String> = text.lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect();
        Self { muted: Vec::new(), ours: pending.clone(), pending, direct: HashSet::new(), file }
    }

    /// Pone y quita silencios según dónde tiene Discord sesiones activas. `procs` es lo que devuelve
    /// `wasapi::list_session_processes`.
    pub fn update(&mut self, procs: &[SessionProcess], scene: &Scene) {
        let discord = || procs.iter().filter(|p| is_discord(&p.name));
        let active: HashSet<&str> = discord().flat_map(|p| &p.devices).map(String::as_str).collect();
        let want = self.targets(&active, scene);
        self.undo(|device| !want.iter().any(|w| w == device));
        for device in &want {
            self.mute(device);
        }
        if discord().next().is_some() {
            self.heal();
        }
    }

    /// ¿Está Discord silenciado en este dispositivo? Entonces ahí solo captura: no suena.
    pub fn mutes(&self, device: &str) -> bool {
        self.muted.iter().any(|(d, _)| d == device)
    }

    /// Deshace todo lo que hay puesto.
    pub fn release(&mut self) {
        self.undo(|_| true);
        self.direct.clear();
    }

    /// Al cerrar, con las apps ya devueltas a su salida normal: si quedaba algo de una ejecución
    /// anterior, Discord acaba de volver a los auriculares y por fin se le puede quitar.
    pub fn finish(&mut self) {
        self.release();
        let start = Instant::now();
        while !self.pending.is_empty() && start.elapsed() < Duration::from_millis(1500) && wasapi::process_running(&DISCORD) {
            self.heal();
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    /// Dónde silenciar a Discord, sabiendo dónde tiene sesiones activas.
    ///
    /// En los auriculares, solo si además suena hacia el mezclador: entonces su sesión de los
    /// auriculares es la de la captura. Quien haya elegido los auriculares en los ajustes de Discord
    /// lo oye por ahí directamente; se le reconoce porque su sesión aparece antes de que comparta
    /// nada, y se recuerda, porque al compartir aparecerán también las demás.
    fn targets(&mut self, active: &HashSet<&str>, scene: &Scene) -> Vec<String> {
        let to_mixer = scene.inputs.iter().any(|d| active.contains(d.as_str()));
        let mut want: Vec<String> = Vec::new();
        for out in &scene.outputs {
            match (active.contains(out.as_str()), to_mixer) {
                (true, false) => {
                    self.direct.insert(out.clone());
                }
                (false, true) => {
                    self.direct.remove(out);
                }
                (true, true) if !self.direct.contains(out) && !want.contains(out) => want.push(out.clone()),
                _ => {}
            }
        }
        // En el cable del micro Discord no suena nunca: si tiene sesión, es que captura.
        want.extend(scene.mic.iter().filter(|m| active.contains(m.as_str())).cloned());
        want
    }

    fn mute(&mut self, device: &str) {
        for session in wasapi::app_sessions(device, is_discord).unwrap_or_default() {
            if self.muted.iter().any(|(_, known)| known.id == session.id) {
                continue;
            }
            // Silenciado de antes y no por nosotros: lo ha hecho el usuario y así se queda.
            if session.muted() && !self.ours.contains(device) {
                continue;
            }
            self.ours.insert(device.to_string());
            self.pending.remove(device);
            // Se apunta antes de silenciar: si el motor muere justo después, consta.
            self.save(Some(device));
            match session.set_muted(true) {
                Ok(()) => self.muted.push((device.to_string(), session)),
                Err(e) => eprintln!("[eco de Discord] no se pudo silenciar: {e:#}"),
            }
        }
    }

    /// Quita el silencio en los dispositivos que diga `done`, y el de las sesiones que ya terminaron.
    fn undo(&mut self, done: impl Fn(&str) -> bool) {
        let before = self.muted.len();
        let pending = &mut self.pending;
        self.muted.retain(|(device, session)| {
            if !done(device) && !session.expired() {
                return true;
            }
            if let Err(e) = session.set_muted(false) {
                eprintln!("[eco de Discord] no se pudo devolver el sonido: {e:#}");
                pending.insert(device.clone());
            }
            false
        });
        if self.muted.len() != before {
            self.save(None);
        }
    }

    /// Quita los silencios pendientes donde Discord tenga sesión: sin ella, Windows no deja.
    fn heal(&mut self) {
        let before = self.pending.len();
        self.pending.retain(|device| {
            let sessions = wasapi::app_sessions(device, is_discord).unwrap_or_default();
            sessions.is_empty() || sessions.iter().any(|s| s.set_muted(false).is_err())
        });
        if self.pending.len() != before {
            self.save(None);
        }
    }

    /// Apunta los dispositivos con un silencio nuestro (más `extra`, que está a punto de tenerlo).
    fn save(&self, extra: Option<&str>) {
        let Some(file) = &self.file else { return };
        let ids: BTreeSet<&str> = self.muted.iter().map(|(d, _)| d.as_str()).chain(self.pending.iter().map(String::as_str)).chain(extra).collect();
        let result = if ids.is_empty() {
            match std::fs::remove_file(file) {
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
                r => r,
            }
        } else {
            std::fs::write(file, ids.into_iter().collect::<Vec<_>>().join("\n"))
        };
        if let Err(e) = result {
            eprintln!("[eco de Discord] {}: {e}", file.display());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scene() -> Scene {
        Scene { inputs: vec!["juego".into(), "chat".into()], outputs: vec!["cascos".into()], mic: Some("cable".into()) }
    }

    /// Dónde silencia tras ver, una detrás de otra, estas sesiones activas de Discord.
    fn after(steps: &[&[&str]]) -> Vec<String> {
        let mut g = EchoGuard::new(None);
        steps.iter().map(|s| g.targets(&s.iter().copied().collect(), &scene())).last().unwrap()
    }

    #[test]
    fn mutes_only_while_sharing() {
        assert!(after(&[&["chat"]]).is_empty(), "en una llamada sin compartir no se toca nada");
        assert_eq!(after(&[&["chat"], &["chat", "juego", "cascos", "cable"]]), ["cascos", "cable"]);
        assert!(after(&[&["chat", "cascos", "cable"], &["chat"]]).is_empty(), "al dejar de compartir se quita");
        assert!(after(&[&[]]).is_empty());
    }

    /// Discord con los auriculares elegidos en sus ajustes: silenciarlo ahí lo dejaría mudo.
    #[test]
    fn discord_playing_straight_to_the_headphones_is_never_muted_there() {
        assert!(after(&[&["cascos"]]).is_empty());
        assert_eq!(after(&[&["cascos"], &["cascos", "juego", "chat", "cable"]]), ["cable"]);
        // Vuelve a pasar por Rust Sonar: otra vez como siempre.
        assert_eq!(after(&[&["cascos"], &["chat"], &["chat", "cascos"]]), ["cascos"]);
    }

    /// Solo el cable del micro: el chat no pasa por Rust Sonar, pero el micro sí se oiría dos veces.
    #[test]
    fn mic_only_mutes_just_the_cable() {
        let mut g = EchoGuard::new(None);
        let scene = Scene { inputs: vec![], ..scene() };
        assert_eq!(g.targets(&HashSet::from(["cascos", "cable"]), &scene), ["cable"]);
    }

    #[test]
    fn leftovers_from_a_crash_are_remembered_until_fixed() {
        let file = std::env::temp_dir().join(format!("rust-sonar-eco-{}.txt", std::process::id()));
        let g = EchoGuard::new(Some(file.clone()));
        g.save(Some("a"));
        let mut g = EchoGuard::new(Some(file.clone()));
        assert!(g.pending.contains("a") && g.ours.contains("a"));
        g.save(None);
        assert!(file.exists(), "sigue pendiente");
        g.pending.clear();
        g.save(None);
        assert!(!file.exists());
        g.save(None); // sin archivo no es un error
    }

    #[test]
    fn knows_every_discord() {
        assert!(["Discord", "discordptb", "DiscordCanary"].iter().all(|n| is_discord(n)));
        assert!(!is_discord("DiscordSystemHelper") && !is_discord("spotify"));
    }

    // ---- Sonda con dispositivos de verdad ----

    const VOICE: f32 = 1000.0;
    const MIC: f32 = 1500.0;
    const GAME: f32 = 2000.0;

    fn device(name: &str) -> String {
        let all = wasapi::list_devices(windows::Win32::Media::Audio::eRender).unwrap();
        all.into_iter().find(|d| d.name.contains(name)).unwrap_or_else(|| panic!("falta {name}")).id
    }

    /// Un tono inaudible (-66 dB) en un dispositivo, mientras `on`.
    fn play(name: &str, freq: f32, on: impl Fn() -> bool) {
        let _com = wasapi::ComGuard::init();
        let (dev, ..) = wasapi::get_device(Some(&device(name)), windows::Win32::Media::Audio::eRender).unwrap();
        let mut out = wasapi::RenderStream::open(&dev, 2).unwrap();
        let mut n = 0u32;
        while on() {
            out.write(50, |buf| {
                for f in buf.chunks_mut(2) {
                    f.fill(0.0005 * (n as f32 * freq * std::f32::consts::TAU / 48000.0).sin());
                    n = (n + 1) % 48000;
                }
            })
            .unwrap();
        }
    }

    /// Cuánto hay de una frecuencia, respecto al tono de `play` (1 = tal cual).
    fn level(samples: &[f32], freq: f32) -> f32 {
        let (mut re, mut im) = (0f64, 0f64);
        for (i, s) in samples.iter().enumerate() {
            let a = i as f64 * freq as f64 * std::f64::consts::TAU / 48000.0;
            re += *s as f64 * a.cos();
            im += *s as f64 * a.sin();
        }
        ((re * re + im * im).sqrt() * 2.0 / samples.len() as f64 / 0.0005) as f32
    }

    /// Los otros programas de `probe_discord_share`: «juego» suena en Juego; «Discord» suena en Chat
    /// y, pasado un segundo y medio, comparte pantalla durante dos y medio.
    #[test]
    #[ignore]
    fn probe_other_app() {
        match std::env::var("RUST_SONAR_ROLE").as_deref() {
            Ok("game") => play("Rust Sonar - Juego", GAME, || true), // hasta que lo cierren
            // Sin Rust Sonar: Discord suena directamente en los auriculares.
            Ok("direct") => {
                let start = Instant::now();
                play(&std::env::var("RUST_SONAR_OUT").unwrap(), VOICE, || start.elapsed() < Duration::from_secs(3));
            }
            Ok("discord") => {
                let call = Instant::now();
                let voice = std::thread::spawn(move || play("Rust Sonar - Chat", VOICE, || call.elapsed() < Duration::from_secs(5)));
                std::thread::sleep(Duration::from_millis(1500));
                let _com = wasapi::ComGuard::init();
                let mut cap = wasapi::CaptureStream::everything_but(std::process::id()).unwrap();
                let (start, mut scratch, mut heard) = (Instant::now(), Vec::new(), Vec::new());
                while start.elapsed() < Duration::from_millis(2500) {
                    cap.read(20, &mut scratch, |s| heard.extend(s.iter().step_by(2))).unwrap();
                }
                drop(cap);
                // El último segundo, ya estable.
                let last = &heard[heard.len().saturating_sub(48000)..];
                eprintln!("  la llamada recibe: voces {:.2}  micro {:.2}  juego {:.2}", level(last, VOICE), level(last, MIC), level(last, GAME));
                voice.join().unwrap();
            }
            _ => {}
        }
    }

    /// Issue #21 de punta a punta. Necesita Rust Sonar en marcha (con Juego, Chat y el cable del micro)
    /// sonando por `RUST_SONAR_OUT`: es quien devuelve las voces. Otro proceso hace de Discord.
    /// `cargo test -- --ignored probe_discord_share --nocapture`
    #[test]
    #[ignore]
    fn probe_discord_share() {
        let _com = wasapi::ComGuard::init();
        let out = device(&std::env::var("RUST_SONAR_OUT").expect("RUST_SONAR_OUT"));
        let scene = Scene { inputs: vec![device("Rust Sonar - Juego"), device("Rust Sonar - Chat")], outputs: vec![out.clone()], mic: Some(device("Rust Sonar - Envío micro")) };
        let dir = std::env::temp_dir().join(format!("rust-sonar-eco-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("silenciado.txt");
        let spawn = |exe: &str, role: &str| {
            let path = dir.join(exe);
            if !path.exists() {
                std::fs::copy(std::env::current_exe().unwrap(), &path).unwrap();
            }
            let args = ["--ignored", "--exact", "--nocapture", "audio::echo::tests::probe_other_app"];
            std::process::Command::new(path).args(args).env("RUST_SONAR_ROLE", role).stdout(std::process::Stdio::null()).spawn().unwrap()
        };
        for guarded in [false, true] {
            println!("== {}", if guarded { "con el arreglo" } else { "sin el arreglo" });
            let on = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true));
            let playing = on.clone();
            let mic = std::thread::spawn(move || play("Rust Sonar - Envío micro", MIC, || playing.load(std::sync::atomic::Ordering::Relaxed)));
            let mut game = spawn("juego.exe", "game");
            let mut discord = spawn("Discord.exe", "discord");
            let mut guard = EchoGuard::new(Some(file.clone()));
            let mut said = None;
            while discord.try_wait().unwrap().is_none() {
                if guarded {
                    guard.update(&wasapi::list_session_processes().unwrap(), &scene);
                    let now = (guard.mutes(&out), guard.mutes(scene.mic.as_ref().unwrap()), file.exists());
                    if said != Some(now) {
                        println!("  silenciado en la salida {}, en el cable {}, apuntado {}", now.0, now.1, now.2);
                        said = Some(now);
                    }
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            guard.release();
            assert!(!file.exists());
            on.store(false, std::sync::atomic::Ordering::Relaxed);
            let _ = (game.kill(), game.wait(), mic.join());
        }

        // El motor murió a medias y el silencio se quedó guardado. Medido: Windows lo guarda si Discord
        // sonaba ahí, no si solo capturaba; se prueba el caso malo.
        let sessions = |discord: &mut std::process::Child| loop {
            let found = wasapi::app_sessions(&out, is_discord).unwrap();
            if !found.is_empty() {
                break found;
            }
            assert!(discord.try_wait().unwrap().is_none());
            std::thread::sleep(Duration::from_millis(20));
        };
        let mut discord = spawn("Discord.exe", "direct");
        sessions(&mut discord)[0].set_muted(true).unwrap();
        std::fs::write(&file, &out).unwrap();
        let _ = discord.wait();
        std::thread::sleep(Duration::from_secs(1));
        let mut discord = spawn("Discord.exe", "direct");
        let sessions = sessions(&mut discord);
        assert!(sessions[0].muted(), "la sonda no reproduce el problema");
        println!("== tras morir a medias: Discord vuelve silenciado {}, apuntado {}", sessions[0].muted(), file.exists());
        EchoGuard::new(Some(file.clone())).finish();
        println!("  después de repararlo: silenciado {}, apuntado {}", sessions[0].muted(), file.exists());
        assert!(!sessions[0].muted() && !file.exists());
        let _ = discord.wait();
        let _ = std::fs::remove_dir_all(&dir);
    }
}
