//! Tests del listener remoto: token, allowlist, datos que no deben salir, WebSocket y la parte local.

use super::*;
use crate::config::Settings;
use axum::Router;
use axum::body::Body;
use axum::http::{Request, header};
use tower::ServiceExt;

const TOKEN: &str = "test-token-0123456789abcdefghijklmnopqrstuv";
const SECRET_DEVICE: &str = "{0.0.0.00000000}.{secreto-wasapi-1234}";

fn shared() -> Arc<Shared> {
    let mut s = Settings { remote_enabled: true, remote_token: Some(TOKEN.into()), ..Default::default() };
    s.channels[0].device = Some(SECRET_DEVICE.into());
    s.streamer.device = Some(SECRET_DEVICE.into());
    s.output_device = Some(SECRET_DEVICE.into());
    s.output_fallbacks = vec![SECRET_DEVICE.into()];
    s.channels[1].outputs = vec![SECRET_DEVICE.into()];
    s.device_names.insert(SECRET_DEVICE.into(), "secreto-nombre".into());
    Arc::new(Shared::new(s))
}

async fn call(app: Router, method: &str, uri: &str, token: Option<&str>, body: Option<&str>) -> (StatusCode, String) {
    let mut req = Request::builder().method(method).uri(uri).header(header::CONTENT_TYPE, "application/json");
    if let Some(t) = token {
        req = req.header(header::AUTHORIZATION, format!("Bearer {t}"));
    }
    let req = req.body(body.map(|b| Body::from(b.to_string())).unwrap_or_default()).unwrap();
    let resp = app.oneshot(req).await.unwrap();
    let status = resp.status();
    let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX).await.unwrap();
    (status, String::from_utf8_lossy(&bytes).into_owned())
}

async fn remote(sh: &Arc<Shared>, method: &str, uri: &str, token: Option<&str>, body: Option<&str>) -> (StatusCode, String) {
    call(routes::router(sh.clone()), method, uri, token, body).await
}

/// «Copiar diagnóstico» lleva nombres de dispositivos: solo sale por el listener local.
#[tokio::test]
async fn diagnostics_stay_on_this_pc() {
    let sh = shared();
    let (code, body) = call(crate::api::router(sh.clone()), "GET", "/api/diagnostics", None, None).await;
    assert_eq!(code, StatusCode::OK);
    assert!(body.contains("Rust Sonar") && !body.contains(TOKEN) && !body.contains(SECRET_DEVICE), "{body}");
    let (code, body) = remote(&sh, "GET", "/api/diagnostics", Some(TOKEN), None).await;
    assert_eq!(code, StatusCode::NOT_FOUND, "{body}");
}

#[tokio::test]
async fn without_token_is_401() {
    let sh = shared();
    let (code, body) = remote(&sh, "GET", "/api/state", None, None).await;
    assert_eq!(code, StatusCode::UNAUTHORIZED);
    assert!(body.is_empty(), "401 sin pistas");
}

#[tokio::test]
async fn bad_token_is_401() {
    let sh = shared();
    for bad in ["nope", &TOKEN[..TOKEN.len() - 1], &format!("{TOKEN}x"), ""] {
        let (code, _) = remote(&sh, "GET", "/api/state", Some(bad), None).await;
        assert_eq!(code, StatusCode::UNAUTHORIZED, "token {bad:?}");
    }
    // El token en la query solo vale para el WebSocket.
    let (code, _) = remote(&sh, "GET", &format!("/api/state?token={TOKEN}"), None, None).await;
    assert_eq!(code, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn no_token_generated_rejects_everything() {
    let sh = Arc::new(Shared::new(Settings { remote_enabled: true, ..Default::default() }));
    let (code, _) = remote(&sh, "GET", "/api/state", Some(""), None).await;
    assert_eq!(code, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn good_token_is_200() {
    let sh = shared();
    let (code, body) = remote(&sh, "GET", "/api/state", Some(TOKEN), None).await;
    assert_eq!(code, StatusCode::OK);
    let v: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(v["channels"].as_array().unwrap().len(), 4);
    assert_eq!(v["channels"][0]["id"], "game");
    assert!(v["presets"]["mic"].as_array().unwrap().iter().any(|p| p == "Voz clara"));
    let (code, body) = remote(&sh, "GET", "/api/apps", Some(TOKEN), None).await;
    assert_eq!((code, body.as_str()), (StatusCode::OK, "[]"));
}

#[tokio::test]
async fn blocked_routes_are_404_even_with_token() {
    let sh = shared();
    for (method, uri) in [
        ("POST", "/api/quit"),
        ("POST", "/api/setup"),
        ("GET", "/api/devices"),
        ("GET", "/api/priority"),
        ("PUT", "/api/priority/output"),
        ("POST", "/api/devices/tidy"),
        ("POST", "/api/devices/show-hidden"),
        ("POST", "/api/import"),
        ("GET", "/api/channels/game/export"),
        ("PUT", "/api/channels/game/eq"),
        ("GET", "/api/ui/state"),
        ("GET", "/api/ui/meters?mic=1"),
        ("PUT", "/api/ui/settings"),
        ("GET", "/api/ui/remote"),
        ("POST", "/api/ui/remote/regenerate"),
        ("DELETE", "/api/state"),
        ("GET", "/api/../api/quit"),
        ("GET", "/api/state/"),
        // Intentos de colarse en la allowlist.
        ("POST", "/api/%71uit"),
        ("POST", "/API/QUIT"),
        ("POST", "//api/quit"),
        ("POST", "/api/quit/"),
        ("GET", "/api/channels/game/eq/../export"),
        ("POST", "/api/remote/info/../../quit"),
    ] {
        let (code, _) = remote(&sh, method, uri, Some(TOKEN), Some("{}")).await;
        assert_eq!(code, StatusCode::NOT_FOUND, "{method} {uri}");
    }
    // Sin token, ni siquiera se sabe si existen.
    let (code, _) = remote(&sh, "POST", "/api/quit", None, None).await;
    assert_eq!(code, StatusCode::UNAUTHORIZED);
    assert!(!sh.quit.load(Ordering::Relaxed), "nadie cerró la app");
}

#[tokio::test]
async fn info_needs_no_token_and_says_nothing_sensitive() {
    let sh = shared();
    let (code, body) = remote(&sh, "GET", "/api/remote/info", None, None).await;
    assert_eq!(code, StatusCode::OK);
    assert!(body.contains("\"auth\":\"bearer\""));
    assert!(!body.contains(TOKEN) && !body.contains("secreto"));
}

#[tokio::test]
async fn remote_state_hides_device_ids_and_token() {
    let sh = shared();
    for uri in ["/api/state", "/api/apps"] {
        let (_, body) = remote(&sh, "GET", uri, Some(TOKEN), None).await;
        assert!(!body.contains("secreto") && !body.contains(TOKEN), "{uri}: {body}");
        assert!(!body.contains("api_port") && !body.contains("hotkeys") && !body.contains("renamed"));
    }
    let (_, body) = remote(&sh, "PATCH", "/api/master", Some(TOKEN), Some(r#"{"volume":0.5}"#)).await;
    assert!(!body.contains("secreto") && !body.contains(TOKEN), "las respuestas de los PATCH tampoco");
}

#[tokio::test]
async fn patches_reuse_api_handlers() {
    let sh = shared();
    let (code, body) = remote(&sh, "PATCH", "/api/channels/chat", Some(TOKEN), Some(r#"{"volume":2.0,"muted":true}"#)).await;
    assert_eq!(code, StatusCode::OK);
    let v: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(v["channels"][1]["volume"], 1.0, "mismo límite que la API local");
    assert_eq!(v["channels"][1]["muted"], true);
    assert!(sh.settings.read().channels[1].muted);

    let (code, _) = remote(&sh, "PUT", "/api/chatmix", Some(TOKEN), Some(r#"{"value":-0.5}"#)).await;
    assert_eq!(code, StatusCode::OK);
    assert_eq!(sh.settings.read().chatmix, -0.5);

    let (code, _) = remote(&sh, "PATCH", "/api/mic", Some(TOKEN), Some(r#"{"muted":true,"noise_suppression":false}"#)).await;
    assert_eq!(code, StatusCode::OK);
    assert!(sh.settings.read().mic.muted);

    let (code, body) = remote(&sh, "POST", "/api/channels/game/eq/preset/Graves+", Some(TOKEN), None).await;
    assert_eq!(code, StatusCode::OK);
    assert!(body.contains(r#""preset":"Graves+""#));
    let (code, _) = remote(&sh, "POST", "/api/channels/game/eq/preset/NoExiste", Some(TOKEN), None).await;
    assert_eq!(code, StatusCode::NOT_FOUND);
    let (code, _) = remote(&sh, "PATCH", "/api/channels/nada", Some(TOKEN), Some("{}")).await;
    assert_eq!(code, StatusCode::NOT_FOUND);

    let (code, _) = remote(&sh, "PATCH", "/api/streamer/channels/mic", Some(TOKEN), Some(r#"{"volume":0.25}"#)).await;
    assert_eq!(code, StatusCode::OK);
    assert_eq!(sh.settings.read().streamer.mic.volume, 0.25);

    let (code, body) = remote(&sh, "PUT", "/api/apps/Discord", Some(TOKEN), Some(r#"{"channel":"media"}"#)).await;
    assert_eq!(code, StatusCode::OK, "{body}");
    assert_eq!(sh.settings.read().route_for("discord"), Channel::Media);
}

#[tokio::test]
async fn streamer_patch_ignores_device() {
    let sh = shared();
    let (code, _) = remote(&sh, "PATCH", "/api/streamer", Some(TOKEN), Some(r#"{"enabled":true,"volume":0.4,"device":""}"#)).await;
    assert_eq!(code, StatusCode::OK);
    let s = sh.settings.read();
    assert!(s.streamer.enabled);
    assert_eq!(s.streamer.volume, 0.4);
    assert_eq!(s.streamer.device.as_deref(), Some(SECRET_DEVICE), "el celular no cambia dispositivos");
}

#[tokio::test]
async fn rejects_junk_app_names_and_big_bodies() {
    let sh = shared();
    let long = "a".repeat(65);
    let (code, _) = remote(&sh, "PUT", &format!("/api/apps/{long}"), Some(TOKEN), Some(r#"{"channel":"chat"}"#)).await;
    assert_eq!(code, StatusCode::BAD_REQUEST);
    let (code, _) = remote(&sh, "PUT", "/api/apps/a%0Ab", Some(TOKEN), Some(r#"{"channel":"chat"}"#)).await;
    assert_eq!(code, StatusCode::BAD_REQUEST);
    assert!(routes::app_name_ok("discord") && !routes::app_name_ok(" ") && !routes::app_name_ok("a\u{7}"));

    let big = format!(r#"{{"volume":0.5,"x":"{}"}}"#, "x".repeat(routes::MAX_BODY));
    let (code, _) = remote(&sh, "PATCH", "/api/master", Some(TOKEN), Some(&big)).await;
    assert_eq!(code, StatusCode::PAYLOAD_TOO_LARGE);
    assert_eq!(sh.settings.read().master_volume, 1.0);
}

#[test]
fn ws_client_messages() {
    assert_eq!(ws::parse_client(r#"{"type":"subscribe","mic_meters":true}"#), Some((true, true)));
    assert_eq!(ws::parse_client(r#"{"type":"subscribe"}"#), Some((true, false)));
    assert_eq!(ws::parse_client(r#"{"type":"ping"}"#), Some((false, false)));
    assert_eq!(ws::parse_client(r#"{"type":"quit"}"#), None);
}

// ───────────── Listener local: rutas de la ventana ─────────────

async fn local(sh: &Arc<Shared>, method: &str, uri: &str, host: &str, body: Option<&str>) -> (StatusCode, String) {
    let req = Request::builder()
        .method(method)
        .uri(uri)
        .header(header::HOST, host)
        .header(header::CONTENT_TYPE, "application/json")
        .body(body.map(|b| Body::from(b.to_string())).unwrap_or_default())
        .unwrap();
    let resp = crate::api::router(sh.clone()).oneshot(req).await.unwrap();
    let status = resp.status();
    let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX).await.unwrap();
    (status, String::from_utf8_lossy(&bytes).into_owned())
}

#[tokio::test]
async fn window_cannot_overwrite_token() {
    let sh = shared();
    let mut from_window = sh.snapshot();
    from_window.remote_token = None;
    from_window.master_volume = 0.3;
    let body = serde_json::to_string(&from_window).unwrap();
    let (code, _) = local(&sh, "PUT", "/api/ui/settings", "127.0.0.1:7878", Some(&body)).await;
    assert_eq!(code, StatusCode::NO_CONTENT);
    let s = sh.settings.read();
    assert_eq!(s.master_volume, 0.3);
    assert_eq!(s.remote_token.as_deref(), Some(TOKEN));
}

#[tokio::test]
async fn ui_remote_requires_loopback_host_and_regenerates() {
    let sh = shared();
    let (code, _) = local(&sh, "GET", "/api/ui/remote", "evil.example:7878", None).await;
    assert_eq!(code, StatusCode::FORBIDDEN, "DNS rebinding");
    let (code, body) = local(&sh, "GET", "/api/ui/remote", "127.0.0.1:7878", None).await;
    assert_eq!(code, StatusCode::OK);
    let info: UiInfo = serde_json::from_str(&body).unwrap();
    assert!(info.enabled);
    assert_eq!(info.max_clients, 4);

    let (code, _) = local(&sh, "POST", "/api/ui/remote/regenerate", "localhost:7878", None).await;
    assert_eq!(code, StatusCode::OK);
    let new = sh.settings.read().remote_token.clone().unwrap();
    assert_ne!(new, TOKEN);
    assert_eq!(new.len(), 43);
    let (code, _) = remote(&sh, "GET", "/api/state", Some(TOKEN), None).await;
    assert_eq!(code, StatusCode::UNAUTHORIZED, "el token viejo deja de valer");
    let (code, _) = remote(&sh, "GET", "/api/state", Some(&new), None).await;
    assert_eq!(code, StatusCode::OK);
}

#[test]
fn loopback_host_check() {
    let h = |v: &str| {
        let mut m = HeaderMap::new();
        m.insert(header::HOST, v.parse().unwrap());
        loopback_host(&m)
    };
    assert!(h("127.0.0.1:7878") && h("localhost") && h("[::1]:7878"));
    assert!(!h("192.168.1.9:7878") && !h("127.0.0.1.evil.com") && !h("localhost.evil:80"));
    assert!(!loopback_host(&HeaderMap::new()));
}

// ───────────── WebSocket de verdad (listener en 127.0.0.1:0) ─────────────

mod ws_client {
    use std::io::{Read, Write};
    use std::net::{SocketAddr, TcpStream};
    use std::time::Duration;

    /// Abre el WebSocket; devuelve el socket o el código HTTP si no hubo upgrade.
    pub fn connect(addr: SocketAddr, auth: Option<&str>, query: &str) -> Result<TcpStream, u16> {
        let mut s = TcpStream::connect(addr).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        let auth = auth.map(|t| format!("Authorization: Bearer {t}\r\n")).unwrap_or_default();
        write!(
            s,
            "GET /api/remote/ws{query} HTTP/1.1\r\nHost: {addr}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n\
             Sec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\n{auth}\r\n"
        )
        .unwrap();
        let mut head = Vec::new();
        let mut b = [0u8; 1];
        while !head.ends_with(b"\r\n\r\n") {
            s.read_exact(&mut b).unwrap();
            head.push(b[0]);
        }
        let head = String::from_utf8(head).unwrap();
        let code: u16 = head.split_whitespace().nth(1).unwrap().parse().unwrap();
        if code == 101 { Ok(s) } else { Err(code) }
    }

    /// Lee una trama de texto del servidor (sin máscara). Devuelve None si es de cierre.
    pub fn read_text(s: &mut TcpStream) -> Option<String> {
        let mut h = [0u8; 2];
        s.read_exact(&mut h).ok()?;
        let op = h[0] & 0x0f;
        let mut len = (h[1] & 0x7f) as usize;
        if len == 126 {
            let mut e = [0u8; 2];
            s.read_exact(&mut e).unwrap();
            len = u16::from_be_bytes(e) as usize;
        } else if len == 127 {
            let mut e = [0u8; 8];
            s.read_exact(&mut e).unwrap();
            len = u64::from_be_bytes(e) as usize;
        }
        let mut payload = vec![0u8; len];
        s.read_exact(&mut payload).unwrap();
        if op == 8 { None } else { Some(String::from_utf8(payload).unwrap()) }
    }

    /// Manda texto (los clientes enmascaran siempre).
    pub fn send_text(s: &mut TcpStream, text: &str) {
        let key = [0x12u8, 0x34, 0x56, 0x78];
        let mut frame = vec![0x81, 0x80 | text.len() as u8];
        frame.extend_from_slice(&key);
        frame.extend(text.bytes().enumerate().map(|(i, b)| b ^ key[i % 4]));
        s.write_all(&frame).unwrap();
    }

    /// Lee hasta un mensaje que contenga `needle` (saltando vúmetros).
    pub fn wait_for(s: &mut TcpStream, needle: &str) -> Option<String> {
        for _ in 0..200 {
            let msg = read_text(s)?;
            if msg.contains(needle) {
                return Some(msg);
            }
        }
        None
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn websocket_pushes_state_meters_and_honours_limits() {
    let sh = shared();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let app = routes::router(sh.clone());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });

    let sh2 = sh.clone();
    tokio::task::spawn_blocking(move || {
        // Sin token / token malo: no hay upgrade.
        assert_eq!(ws_client::connect(addr, None, "").err(), Some(401));
        assert_eq!(ws_client::connect(addr, Some("malo"), "").err(), Some(401));

        // Con token en la query (alternativa para clientes sin cabeceras).
        let mut a = ws_client::connect(addr, None, &format!("?token={TOKEN}")).unwrap();
        let first = ws_client::read_text(&mut a).unwrap();
        assert!(first.starts_with(r#"{"type":"state","state":{"#), "{first}");
        assert!(!first.contains("secreto") && !first.contains(TOKEN));
        assert!(ws_client::wait_for(&mut a, r#""type":"meters""#).is_some());

        ws_client::send_text(&mut a, r#"{"type":"ping"}"#);
        assert!(ws_client::wait_for(&mut a, r#""type":"pong""#).is_some());

        // subscribe mic_meters → renueva ui_mic_until como la pestaña Micrófono.
        sh2.ui_mic_until.store(0, Ordering::Relaxed);
        ws_client::send_text(&mut a, r#"{"type":"subscribe","mic_meters":true}"#);
        ws_client::wait_for(&mut a, r#""type":"meters""#);
        ws_client::wait_for(&mut a, r#""type":"meters""#);
        assert!(sh2.ui_mic_until.load(Ordering::Relaxed) > crate::state::unix_ms());

        // Un cambio por REST llega como `state`.
        sh2.update(|s| s.master_volume = 0.42);
        let st = ws_client::wait_for(&mut a, r#""type":"state""#).unwrap();
        assert!(st.contains(r#""volume":0.42"#), "{st}");

        // Como mucho 4 a la vez.
        let mut others: Vec<_> = (0..3).map(|_| ws_client::connect(addr, Some(TOKEN), "").unwrap()).collect();
        assert_eq!(ws_client::connect(addr, Some(TOKEN), "").err(), Some(503));
        assert_eq!(ws::clients(), 4);

        // Regenerar el token cierra las conexiones abiertas.
        sh2.update(|s| s.remote_token = Some("otro".into()));
        assert!(ws_client::wait_for(&mut a, "nunca llega").is_none(), "el servidor cierra");
        for o in &mut others {
            assert!(ws_client::wait_for(o, "nunca llega").is_none());
        }
    })
    .await
    .unwrap();

    // Los cupos se liberan al cerrarse.
    for _ in 0..50 {
        if ws::clients() == 0 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert_eq!(ws::clients(), 0);
}

/// Bajar el juego al hablar: se cambia por la API local, con límites, y no desde la red.
#[tokio::test]
async fn ducking_is_patched_locally_only() {
    let sh = shared();
    let (code, body) = local(&sh, "PATCH", "/api/ducking", "127.0.0.1:7878", Some(r#"{"enabled":true,"amount_db":99}"#)).await;
    assert_eq!(code, StatusCode::OK, "{body}");
    let d = sh.settings.read().ducking.clone();
    assert!(d.enabled && !d.media && d.amount_db == crate::config::DuckingSettings::MAX_DB);
    let (code, _) = remote(&sh, "PATCH", "/api/ducking", sh.settings.read().remote_token.clone().as_deref(), Some(r#"{"enabled":false}"#)).await;
    assert_eq!(code, StatusCode::NOT_FOUND);
}
