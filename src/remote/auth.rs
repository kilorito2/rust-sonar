//! Autenticación del listener remoto: token Bearer comparado en tiempo constante.
//!
//! El token nunca se imprime: ni en logs ni en mensajes de error. Una petición sin token, con uno
//! malo o con el modo sin token generado recibe un `401` vacío, igual para todas las rutas.

use crate::state::Shared;
use axum::extract::{Request, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use std::sync::Arc;
use subtle::ConstantTimeEq;

/// Bytes aleatorios del token (256 bits).
pub const TOKEN_BYTES: usize = 32;

/// Token nuevo: 32 bytes del generador seguro del sistema operativo, en base64url sin relleno.
pub fn generate_token() -> String {
    let mut bytes = [0u8; TOKEN_BYTES];
    // Sin aleatoriedad del sistema no se puede emparejar nada de forma segura: mejor no seguir.
    getrandom::fill(&mut bytes).expect("el sistema no da bytes aleatorios");
    base64url(&bytes)
}

/// base64url (RFC 4648 §5) sin relleno `=`.
pub fn base64url(data: &[u8]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
        let n = (b[0] as u32) << 16 | (b[1] as u32) << 8 | b[2] as u32;
        let chars = chunk.len() + 1; // 1 byte → 2 caracteres, 2 → 3, 3 → 4
        for i in 0..chars {
            out.push(ABC[(n >> (18 - 6 * i) & 63) as usize] as char);
        }
    }
    out
}

/// Compara dos tokens sin que el tiempo dependa de cuántos caracteres coinciden.
pub fn token_eq(expected: &str, provided: &str) -> bool {
    // `ct_eq` de slices ya devuelve falso si la longitud difiere (la longitud no es secreta).
    expected.as_bytes().ct_eq(provided.as_bytes()).into()
}

/// `Authorization: Bearer <token>` (el esquema sin distinguir mayúsculas).
fn bearer(headers: &HeaderMap) -> Option<&str> {
    let value = headers.get(header::AUTHORIZATION)?.to_str().ok()?;
    let (scheme, token) = value.split_once(' ')?;
    scheme.eq_ignore_ascii_case("bearer").then(|| token.trim())
}

/// `?token=…` de la URL. Solo se acepta en el WebSocket (algunos clientes no mandan cabeceras).
fn query_token(query: Option<&str>) -> Option<&str> {
    query?.split('&').find_map(|kv| kv.strip_prefix("token="))
}

/// Token que trae la petición, si trae.
pub fn provided_token<'a>(headers: &'a HeaderMap, path: &str, query: Option<&'a str>) -> Option<&'a str> {
    bearer(headers).or_else(|| if path == super::routes::WS_PATH { query_token(query) } else { None })
}

/// Middleware: deja pasar solo con el token vigente.
pub async fn require_token(State(sh): State<Arc<Shared>>, req: Request, next: Next) -> Response {
    let ok = {
        let s = sh.settings.read();
        match (&s.remote_token, provided_token(req.headers(), req.uri().path(), req.uri().query())) {
            (Some(expected), Some(provided)) => token_eq(expected, provided),
            _ => false,
        }
    };
    if ok { next.run(req).await } else { StatusCode::UNAUTHORIZED.into_response() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64url_matches_rfc4648_vectors() {
        // Vectores del RFC 4648 §10 (sin relleno).
        for (input, expected) in [("", ""), ("f", "Zg"), ("fo", "Zm8"), ("foo", "Zm9v"), ("foob", "Zm9vYg"), ("fooba", "Zm9vYmE"), ("foobar", "Zm9vYmFy")] {
            assert_eq!(base64url(input.as_bytes()), expected);
        }
        // Los caracteres 62 y 63 son - y _ (no + y /).
        assert_eq!(base64url(&[0xfb, 0xff]), "-_8");
    }

    #[test]
    fn tokens_are_random_and_url_safe() {
        let a = generate_token();
        let b = generate_token();
        assert_eq!(a.len(), 43, "32 bytes en base64url sin relleno");
        assert_ne!(a, b);
        assert!(a.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_'));
    }

    #[test]
    fn token_comparison() {
        assert!(token_eq("abc", "abc"));
        assert!(!token_eq("abc", "abd"));
        assert!(!token_eq("abc", "ab"));
        assert!(!token_eq("abc", ""));
    }

    #[test]
    fn reads_bearer_and_ws_query_token() {
        let mut h = HeaderMap::new();
        assert_eq!(provided_token(&h, "/api/state", Some("token=x")), None, "la query solo vale en el WebSocket");
        assert_eq!(provided_token(&h, super::super::routes::WS_PATH, Some("a=1&token=x")), Some("x"));
        h.insert(header::AUTHORIZATION, "bearer  t0k ".parse().unwrap());
        assert_eq!(provided_token(&h, "/api/state", None), Some("t0k"));
        h.insert(header::AUTHORIZATION, "Basic t0k".parse().unwrap());
        assert_eq!(provided_token(&h, "/api/state", None), None);
    }
}
