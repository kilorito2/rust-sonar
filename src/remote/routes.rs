//! Router del listener remoto (`0.0.0.0:remote_port`): **allowlist** explícita.
//!
//! Todo lo que no está aquí responde `404` (también otro método en una ruta que sí existe), y
//! siempre después de pasar el token: sin token todo es `401`, así no se puede saber qué rutas hay.
//! Bloqueadas sí o sí: `/api/quit`, `/api/setup`, `/api/devices*`, `/api/import`, `/api/ui/*`,
//! exportar y `PUT /api/channels/{ch}/eq`.
//!
//! Cada ruta reutiliza el handler de `api.rs` (misma validación y mismos límites) y, en vez de su
//! respuesta (que trae la configuración entera), devuelve `RemoteState`.

use super::{RemoteApp, RemoteState, auth, remote_state};
use crate::api::{self, AppState};
use crate::state::Shared;
use axum::extract::{DefaultBodyLimit, Path, State};
use axum::http::StatusCode;
use axum::routing::{get, patch, post, put};
use axum::{Json, Router, middleware};
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;

pub const WS_PATH: &str = "/api/remote/ws";
/// Cuerpo máximo de una petición remota (los PATCH reales ocupan menos de 200 bytes).
pub const MAX_BODY: usize = 8 * 1024;
/// Largo máximo del nombre de una app en `PUT /api/apps/{name}`.
const MAX_APP_NAME: usize = 64;

/// Los handlers de `api.rs` devuelven la configuración entera: se descarta (`_full_state`) y se
/// responde con `RemoteState`.
type RemoteResult = Result<Json<RemoteState>, (StatusCode, String)>;

pub fn router(sh: Arc<Shared>) -> Router {
    Router::new()
        .route("/api/state", get(state))
        .route("/api/apps", get(apps))
        .route("/api/apps/{name}", put(app_channel))
        .route("/api/master", patch(master))
        .route("/api/chatmix", put(chatmix))
        .route("/api/channels/{ch}", patch(channel))
        .route("/api/channels/{ch}/eq/preset/{name}", post(eq_preset))
        .route("/api/mic", patch(mic))
        .route("/api/streamer", patch(streamer))
        .route("/api/streamer/channels/{ch}", patch(stream_send))
        .route(WS_PATH, get(super::ws::handler))
        .fallback(not_found)
        .method_not_allowed_fallback(not_found)
        // El token protege todo lo anterior, fallback incluido.
        .layer(middleware::from_fn_with_state(sh.clone(), auth::require_token))
        // Sin token: solo dice qué es y que pide token.
        .route("/api/remote/info", get(info))
        .layer(DefaultBodyLimit::max(MAX_BODY))
        .with_state(sh)
}

async fn not_found() -> StatusCode {
    StatusCode::NOT_FOUND
}

fn view(sh: &Shared) -> RemoteResult {
    Ok(Json(remote_state(sh)))
}

/// GET /api/remote/info (sin token): nada sensible.
async fn info() -> Json<Value> {
    Json(json!({
        "app": "rust-sonar",
        "version": env!("CARGO_PKG_VERSION"),
        "name": super::pc_name(),
        "auth": "bearer",
        "v": super::qr::PAIR_VERSION,
    }))
}

async fn state(State(sh): State<AppState>) -> Json<RemoteState> {
    Json(remote_state(&sh))
}

async fn apps(State(sh): State<AppState>) -> Json<Vec<RemoteApp>> {
    Json(remote_state(&sh).apps)
}

async fn master(State(sh): State<AppState>, body: Json<api::ChannelPatch>) -> RemoteResult {
    let _full_state = api::set_master(State(sh.clone()), body).await?;
    view(&sh)
}

async fn chatmix(State(sh): State<AppState>, body: Json<api::ChatMixBody>) -> RemoteResult {
    let _full_state = api::set_chatmix(State(sh.clone()), body).await?;
    view(&sh)
}

async fn channel(State(sh): State<AppState>, ch: Path<String>, body: Json<api::ChannelPatch>) -> RemoteResult {
    let _full_state = api::patch_channel(State(sh.clone()), ch, body).await?;
    view(&sh)
}

async fn eq_preset(State(sh): State<AppState>, params: Path<(String, String)>) -> RemoteResult {
    let _full_state = api::set_eq_preset(State(sh.clone()), params).await?;
    view(&sh)
}

async fn mic(State(sh): State<AppState>, body: Json<api::MicPatch>) -> RemoteResult {
    let _full_state = api::patch_mic(State(sh.clone()), body).await?;
    view(&sh)
}

/// Lo que el celular puede cambiar del modo streamer: sin `device` (no elige dispositivos).
#[derive(Deserialize)]
struct StreamerBody {
    enabled: Option<bool>,
    volume: Option<f32>,
    muted: Option<bool>,
}

async fn streamer(State(sh): State<AppState>, Json(b): Json<StreamerBody>) -> RemoteResult {
    let patch = api::StreamerPatch { enabled: b.enabled, volume: b.volume, muted: b.muted, device: None };
    let _full_state = api::patch_streamer(State(sh.clone()), Json(patch)).await?;
    view(&sh)
}

async fn stream_send(State(sh): State<AppState>, ch: Path<String>, body: Json<api::ChannelPatch>) -> RemoteResult {
    let _full_state = api::patch_stream_send(State(sh.clone()), ch, body).await?;
    view(&sh)
}

/// Nombre de app aceptable desde la red: corto y sin caracteres de control (no llena
/// `app_routes` de basura).
fn valid_app_name(name: &str) -> bool {
    !name.trim().is_empty() && name.chars().count() <= MAX_APP_NAME && !name.chars().any(char::is_control)
}

async fn app_channel(State(sh): State<AppState>, Path(name): Path<String>, body: Json<api::ChannelBody>) -> RemoteResult {
    if !valid_app_name(&name) {
        return Err((StatusCode::BAD_REQUEST, tr!("nombre de app no válido", "invalid app name").into()));
    }
    let _full_state = api::set_app_channel(State(sh.clone()), Path(name), body).await?;
    view(&sh)
}

#[cfg(test)]
pub(super) fn app_name_ok(name: &str) -> bool {
    valid_app_name(name)
}
