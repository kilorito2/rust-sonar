//! Payload y matriz del QR de emparejamiento:
//! `rustsonar://pair?host=<ip>&port=<puerto>&token=<token>&name=<pc>&v=1`.

/// Versión del protocolo de emparejamiento (la lee la app del celular).
pub const PAIR_VERSION: u32 = 1;

/// Percent-encoding de RFC 3986: deja sin tocar solo los caracteres no reservados.
pub fn percent_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// URL que va dentro del QR.
pub fn pair_url(host: &str, port: u16, token: &str, name: &str) -> String {
    format!(
        "rustsonar://pair?host={}&port={port}&token={}&name={}&v={PAIR_VERSION}",
        percent_encode(host),
        percent_encode(token),
        percent_encode(name)
    )
}

/// Matriz del QR: (lado en módulos, módulos oscuros fila a fila). None si no cabe en un QR.
pub fn matrix(data: &str) -> Option<(usize, Vec<bool>)> {
    // Corrección de errores media: el QR sigue leyéndose con la pantalla con reflejos.
    let code = qrcode::QrCode::with_error_correction_level(data.as_bytes(), qrcode::EcLevel::M).ok()?;
    let width = code.width();
    let dark = code.to_colors().into_iter().map(|c| c == qrcode::Color::Dark).collect();
    Some((width, dark))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Decodifica la query como lo haría el celular.
    fn query(url: &str) -> Vec<(String, String)> {
        let q = url.split_once('?').unwrap().1;
        q.split('&')
            .map(|kv| {
                let (k, v) = kv.split_once('=').unwrap();
                let mut bytes = Vec::new();
                let mut it = v.bytes();
                while let Some(b) = it.next() {
                    if b == b'%' {
                        let hex = [it.next().unwrap(), it.next().unwrap()];
                        bytes.push(u8::from_str_radix(std::str::from_utf8(&hex).unwrap(), 16).unwrap());
                    } else {
                        bytes.push(b);
                    }
                }
                (k.to_string(), String::from_utf8(bytes).unwrap())
            })
            .collect()
    }

    #[test]
    fn pair_url_is_well_formed() {
        let url = pair_url("192.168.1.9", 7879, "aB3-_xyz", "PC de Rodri & Cía");
        assert!(url.starts_with("rustsonar://pair?"));
        assert!(!url.contains(' '), "sin espacios sin codificar: {url}");
        let q = query(&url);
        let keys: Vec<&str> = q.iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(keys, ["host", "port", "token", "name", "v"]);
        assert_eq!(q[0].1, "192.168.1.9");
        assert_eq!(q[1].1, "7879");
        assert_eq!(q[2].1, "aB3-_xyz", "base64url pasa sin codificar");
        assert_eq!(q[3].1, "PC de Rodri & Cía", "el nombre vuelve igual tras decodificar");
        assert_eq!(q[4].1, "1");
    }

    #[test]
    fn qr_matrix_has_square_size() {
        let url = pair_url("192.168.1.9", 7879, &crate::remote::auth::generate_token(), "DESKTOP-ABC123");
        let (w, dark) = matrix(&url).unwrap();
        assert_eq!(dark.len(), w * w);
        assert!((21..=177).contains(&w), "tamaño de QR válido: {w}");
        assert!(dark.iter().any(|d| *d) && dark.iter().any(|d| !*d));
    }
}
