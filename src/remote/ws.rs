//! WebSocket `GET /api/remote/ws`: empuja el estado y los vúmetros al celular.
//!
//! Servidor → cliente: `state` al conectar y cuando cambia (revisado a 4 Hz), `meters` a 20 Hz y
//! `pong`. Cliente → servidor: `subscribe` (`mic_meters`) y `ping`. Los cambios van por REST.
//!
//! Cada conexión tiene su propio `interval`: sin clientes no hay ningún timer. Como mucho
//! `MAX_CLIENTS` a la vez; cada envío tiene un plazo para que un cliente que no lee no ocupe un cupo.

use super::{remote_state, routes::MAX_BODY};
use crate::api::AppState;
use crate::state::{Shared, unix_ms};
use axum::extract::State;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

pub const MAX_CLIENTS: usize = 4;
/// Mensajes del cliente: los reales ocupan menos de 60 bytes.
const MAX_MESSAGE: usize = 1024;
const TICK: Duration = Duration::from_millis(50); // 20 Hz
/// Cada cuántos ticks se revisa el estado y la validez del token (5 × 50 ms = 4 Hz).
const STATE_EVERY: u32 = 5;
const SEND_TIMEOUT: Duration = Duration::from_secs(2);
/// Lo mismo que pide la ventana con `/api/ui/meters?mic=1`.
const MIC_HOLD_MS: u64 = 1500;

static CLIENTS: AtomicUsize = AtomicUsize::new(0);

pub fn clients() -> usize {
    CLIENTS.load(Ordering::Relaxed)
}

/// Un cupo de conexión; se libera al soltarse (también si la conexión nunca llega a abrirse).
struct Slot;

impl Slot {
    fn acquire() -> Option<Slot> {
        CLIENTS.fetch_update(Ordering::AcqRel, Ordering::Acquire, |n| (n < MAX_CLIENTS).then_some(n + 1)).ok().map(|_| Slot)
    }
}

impl Drop for Slot {
    fn drop(&mut self) {
        CLIENTS.fetch_sub(1, Ordering::AcqRel);
    }
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
enum ClientMsg {
    Subscribe {
        #[serde(default)]
        mic_meters: bool,
    },
    Ping,
}

#[derive(Serialize)]
struct MetersMsg {
    #[serde(rename = "type")]
    kind: &'static str,
    game: f32,
    chat: f32,
    media: f32,
    aux: f32,
    master: f32,
    mic_in: f32,
    mic_out: f32,
    stream: f32,
}

pub async fn handler(State(sh): State<AppState>, ws: WebSocketUpgrade) -> Response {
    let Some(slot) = Slot::acquire() else {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
    // El middleware ya comprobó que el token es este.
    let Some(token) = sh.settings.read().remote_token.clone() else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let generation = super::generation();
    ws.max_message_size(MAX_MESSAGE.min(MAX_BODY))
        .max_frame_size(MAX_MESSAGE)
        .on_upgrade(move |socket| async move {
            let _slot = slot;
            run(socket, sh, token, generation).await;
        })
}

/// Pide el micro activo un rato más (igual que la ventana en su pestaña Micrófono).
fn keep_mic_awake(sh: &Shared) {
    sh.ui_mic_until.store(unix_ms() + MIC_HOLD_MS, Ordering::Relaxed);
    if !sh.mic_wanted.load(Ordering::Relaxed) {
        sh.wake.wake();
    }
}

/// La conexión sigue valiendo: modo prendido, mismo listener y mismo token.
fn still_valid(sh: &Shared, token: &str, generation: u64) -> bool {
    let s = sh.settings.read();
    s.remote_enabled && super::generation() == generation && s.remote_token.as_deref().is_some_and(|t| super::auth::token_eq(t, token))
}

async fn send(socket: &mut WebSocket, text: String) -> bool {
    matches!(tokio::time::timeout(SEND_TIMEOUT, socket.send(Message::Text(text.into()))).await, Ok(Ok(())))
}

/// Manda el estado si cambió desde el último envío.
async fn send_state_if_changed(socket: &mut WebSocket, sh: &Shared, last: &mut String) -> bool {
    let state = serde_json::to_string(&remote_state(sh)).unwrap_or_default();
    if state == *last {
        return true;
    }
    let msg = format!(r#"{{"type":"state","state":{state}}}"#);
    *last = state;
    send(socket, msg).await
}

fn meters_json(sh: &Shared) -> String {
    let m = sh.meters.snapshot();
    let msg = MetersMsg { kind: "meters", game: m.game, chat: m.chat, media: m.media, aux: m.aux, master: m.master, mic_in: m.mic_in, mic_out: m.mic_out, stream: m.stream };
    serde_json::to_string(&msg).unwrap_or_default()
}

async fn run(mut socket: WebSocket, sh: AppState, token: String, generation: u64) {
    let mut last_state = String::new();
    if !send_state_if_changed(&mut socket, &sh, &mut last_state).await {
        return;
    }
    let mut tick = tokio::time::interval(TICK);
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let mut mic_meters = false;
    let mut n: u32 = 0;
    loop {
        tokio::select! {
            msg = socket.recv() => {
                let Some(Ok(msg)) = msg else { break };
                match msg {
                    Message::Text(text) => match serde_json::from_str::<ClientMsg>(text.as_str()) {
                        Ok(ClientMsg::Subscribe { mic_meters: on }) => {
                            mic_meters = on;
                            if on {
                                keep_mic_awake(&sh);
                            }
                        }
                        Ok(ClientMsg::Ping) => {
                            if !send(&mut socket, r#"{"type":"pong"}"#.into()).await {
                                break;
                            }
                        }
                        Err(_) => {} // mensaje desconocido: se ignora
                    },
                    Message::Binary(_) | Message::Close(_) => break,
                    Message::Ping(_) | Message::Pong(_) => {} // axum responde los ping de protocolo
                }
            }
            _ = tick.tick() => {
                if mic_meters {
                    keep_mic_awake(&sh);
                }
                if !send(&mut socket, meters_json(&sh)).await {
                    break;
                }
                n = n.wrapping_add(1);
                if n.is_multiple_of(STATE_EVERY) {
                    if !still_valid(&sh, &token, generation) {
                        let _ = tokio::time::timeout(SEND_TIMEOUT, socket.send(Message::Close(None))).await;
                        break;
                    }
                    if !send_state_if_changed(&mut socket, &sh, &mut last_state).await {
                        break;
                    }
                }
            }
        }
    }
    // Al irse el cliente se deja de renovar `ui_mic_until`: el micro vuelve a «a demanda» en 1,5 s.
}

#[cfg(test)]
pub(super) fn parse_client(text: &str) -> Option<(bool, bool)> {
    // (es_subscribe, mic_meters) o ping → (false, false)
    match serde_json::from_str::<ClientMsg>(text).ok()? {
        ClientMsg::Subscribe { mic_meters } => Some((true, mic_meters)),
        ClientMsg::Ping => Some((false, false)),
    }
}
