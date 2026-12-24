//! Aviso de versiones nuevas: pregunta a GitHub cuál es la última publicada y, si es más nueva que
//! esta, lo enseña en la ventana y (una vez por versión) en una notificación de Windows.
//!
//! No descarga ni instala nada: el botón abre la página de la versión. La petición no lleva ningún
//! dato del usuario ni del equipo.

use crate::audio::notify::Waker;
use crate::state::Shared;
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::os::windows::process::CommandExt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock};
use std::time::Duration;

pub const CURRENT: &str = env!("CARGO_PKG_VERSION");
const LATEST_URL: &str = "https://api.github.com/repos/kilorito2/rust-sonar/releases/latest";
const RELEASES_PAGE: &str = "https://github.com/kilorito2/rust-sonar/releases/tag/v";
const FIRST_CHECK: Duration = Duration::from_secs(30);
const EVERY: Duration = Duration::from_secs(12 * 3600);
/// Tras un fallo (p. ej. el PC arrancó sin conexión) se reintenta antes.
const RETRY: Duration = Duration::from_secs(30 * 60);

/// Lo que sabe el motor (viaja a la ventana dentro de `Status`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UpdateStatus {
    pub checking: bool,
    /// La última consulta salió bien.
    pub checked: bool,
    pub error: Option<String>,
    /// Versión publicada más nueva que esta («0.5.0»).
    pub available: Option<String>,
}

type Version = (u32, u32, u32);

/// «v0.4.1» o «0.4.1». Cualquier otra cosa (betas incluidas) no cuenta como versión.
fn parse_version(s: &str) -> Option<Version> {
    let mut parts = s.strip_prefix('v').unwrap_or(s).split('.').map(|p| {
        // `parse` acepta «+1»: solo dígitos, porque el texto acaba en un enlace.
        p.bytes().all(|b| b.is_ascii_digit()).then(|| p.parse().ok()).flatten()
    });
    let v = (parts.next()??, parts.next()??, parts.next()??);
    parts.next().is_none().then_some(v)
}

/// La versión de la respuesta de GitHub si es más nueva que `current`.
fn newer_than(current: &str, json: &str) -> Result<Option<String>> {
    #[derive(Deserialize)]
    struct Release {
        tag_name: String,
    }
    let r: Release = serde_json::from_str(json).context(tr!("respuesta de GitHub inesperada", "unexpected GitHub response"))?;
    let Some(latest) = parse_version(&r.tag_name) else {
        bail!(tr!("respuesta de GitHub inesperada", "unexpected GitHub response"));
    };
    let (a, b, c) = latest;
    Ok((Some(latest) > parse_version(current)).then(|| format!("{a}.{b}.{c}")))
}

/// Página de descarga de una versión.
pub fn page(version: &str) -> String {
    format!("{RELEASES_PAGE}{version}")
}

/// Con el `curl.exe` que trae Windows, como la importación de Sonar: sin cliente HTTPS en el binario.
fn fetch() -> Result<String> {
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let out = std::process::Command::new("curl.exe")
        .args(["-s", "-f", "-L", "--max-time", "15", "--max-filesize", "1048576", "--proto", "=https"])
        .args(["-A", "RustSonar", "-H", "Accept: application/vnd.github+json", LATEST_URL])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .context(tr!("no se pudo ejecutar curl.exe", "couldn't run curl.exe"))?;
    if !out.status.success() {
        bail!(tr!("no se pudo consultar GitHub (¿sin conexión?)", "couldn't reach GitHub (offline?)"));
    }
    String::from_utf8(out.stdout).context(tr!("respuesta de GitHub inesperada", "unexpected GitHub response"))
}

fn check(shared: &Shared) -> bool {
    shared.status.write().update.checking = true;
    let result = fetch().and_then(|json| newer_than(CURRENT, &json));
    let ok = result.is_ok();
    let status = &mut shared.status.write().update;
    status.checking = false;
    match result {
        Ok(available) => *status = UpdateStatus { checked: true, available, ..Default::default() },
        Err(e) => {
            // Sin conexión se conserva lo que ya se sabía.
            status.checked = false;
            status.error = Some(format!("{e:#}"));
        }
    }
    ok
}

static WAKE: LazyLock<Waker> = LazyLock::new(Default::default);
static FORCED: AtomicBool = AtomicBool::new(false);

/// «Buscar ahora», aunque el aviso automático esté apagado. No espera a la respuesta.
pub fn check_now(shared: &Shared) {
    shared.status.write().update.checking = true;
    FORCED.store(true, Ordering::Release);
    WAKE.wake();
}

/// Hilo del motor. Duerme entre consultas.
pub fn spawn(shared: Arc<Shared>) {
    std::thread::Builder::new()
        .name("actualizaciones".into())
        .spawn(move || {
            let mut wait = FIRST_CHECK;
            while !shared.quit.load(Ordering::Relaxed) {
                WAKE.wait(wait);
                let forced = FORCED.swap(false, Ordering::AcqRel);
                if !forced && !shared.settings.read().check_updates {
                    wait = EVERY;
                    continue;
                }
                wait = if check(&shared) { EVERY } else { RETRY };
                if !forced {
                    announce(&shared);
                }
            }
        })
        .unwrap();
}

/// Notificación de Windows, una sola vez por versión (la app suele estar en la bandeja, sin ventana).
fn announce(shared: &Shared) {
    let Some(v) = shared.status.read().update.available.clone() else { return };
    if shared.settings.read().update_notified.as_ref() == Some(&v) {
        return;
    }
    let shown = crate::tray::notify(
        &trf!("Rust Sonar {v} disponible", "Rust Sonar {v} is available"),
        tr!("Haz clic para abrir Rust Sonar y descargarla.", "Click to open Rust Sonar and download it."),
    );
    if shown {
        shared.update(|s| s.update_notified = Some(v));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_as_numbers() {
        let json = |tag: &str| format!(r#"{{"tag_name":"{tag}","draft":false}}"#);
        assert_eq!(newer_than("0.4.2", &json("v0.4.10")).unwrap().as_deref(), Some("0.4.10"));
        assert_eq!(newer_than("0.9.9", &json("v1.0.0")).unwrap().as_deref(), Some("1.0.0"));
        assert_eq!(newer_than("0.4.2", &json("v0.4.2")).unwrap(), None);
        assert_eq!(newer_than("0.4.2", &json("v0.4.1")).unwrap(), None);
    }

    #[test]
    fn strange_answers_are_errors_not_updates() {
        for bad in ["", "{}", "<html>", r#"{"tag_name":"v9.9"}"#, r#"{"tag_name":"v9.9.9/../x"}"#, r#"{"tag_name":"v+9.0.0"}"#, r#"{"tag_name":"v1.0.0-beta"}"#, r#"{"tag_name":"v1..0"}"#] {
            assert!(newer_than("0.4.2", bad).is_err(), "{bad}");
        }
        assert!(parse_version(CURRENT).is_some());
    }

    /// Consulta real: `cargo test -- --ignored probe_latest_release --nocapture`
    #[test]
    #[ignore]
    fn probe_latest_release() {
        let json = fetch().unwrap();
        println!("desde {CURRENT}: {:?}; desde 0.0.1: {:?}", newer_than(CURRENT, &json).unwrap(), newer_than("0.0.1", &json).unwrap());
        assert!(newer_than("0.0.1", &json).unwrap().is_some());
    }
}
