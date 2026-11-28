//! Anuncio mDNS `_rustsonar._tcp.local.` para que el celular encuentre la PC sin escribir la IP.
//!
//! Solo existe mientras el modo remoto está prendido: al apagarlo se des-registra el servicio y se
//! apaga el demonio (su hilo y sus sockets UDP). El token nunca va en el TXT.

use mdns_sd::{IfKind, ServiceDaemon, ServiceInfo};
use std::net::{IpAddr, Ipv4Addr};
use std::time::Duration;

pub const SERVICE_TYPE: &str = "_rustsonar._tcp.local.";

pub struct Announcer {
    daemon: ServiceDaemon,
    fullname: String,
    pub ip: Ipv4Addr,
    pub port: u16,
}

/// Nombre de host DNS válido a partir del de la PC (letras, números y guiones).
fn host_label(pc: &str) -> String {
    let label: String = pc.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '-' }).collect();
    let label = label.trim_matches('-');
    if label.is_empty() { "rust-sonar".into() } else { label.to_string() }
}

impl Announcer {
    /// Empieza a anunciar `name` en `ip:port`, solo por la interfaz de esa IP.
    pub fn start(name: &str, ip: Ipv4Addr, port: u16) -> anyhow::Result<Self> {
        let daemon = ServiceDaemon::new()?;
        // Solo la red elegida: ni VPN, ni adaptadores virtuales, ni IPv6.
        daemon.disable_interface(IfKind::All)?;
        daemon.enable_interface(IfKind::Addr(IpAddr::V4(ip)))?;
        let host = format!("{}.local.", host_label(name));
        let props = [("v", "1"), ("name", name)];
        let info = ServiceInfo::new(SERVICE_TYPE, name, &host, IpAddr::V4(ip), port, &props[..])?;
        let fullname = info.get_fullname().to_string();
        daemon.register(info)?;
        Ok(Self { daemon, fullname, ip, port })
    }

    /// Des-registra el servicio (manda el «adiós» por la red) y apaga el demonio. Bloquea hasta 1 s.
    pub fn stop(self) {
        if let Ok(rx) = self.daemon.unregister(&self.fullname) {
            let _ = rx.recv_timeout(Duration::from_secs(1));
        }
        if let Ok(rx) = self.daemon.shutdown() {
            let _ = rx.recv_timeout(Duration::from_secs(1));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Prueba manual con el motor corriendo y el modo remoto prendido:
    /// `cargo test --release browse_live -- --ignored --nocapture`
    #[test]
    #[ignore = "necesita Rust Sonar corriendo con el modo remoto prendido"]
    fn browse_live() {
        let daemon = ServiceDaemon::new().unwrap();
        let rx = daemon.browse(SERVICE_TYPE).unwrap();
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        let mut found = false;
        while let Some(left) = deadline.checked_duration_since(std::time::Instant::now()) {
            match rx.recv_timeout(left) {
                Ok(mdns_sd::ServiceEvent::ServiceResolved(info)) => {
                    println!("encontrado: {info:?}");
                    found = true;
                    break;
                }
                Ok(other) => println!("evento: {other:?}"),
                Err(_) => break,
            }
        }
        let _ = daemon.shutdown();
        assert!(found, "no apareció _rustsonar._tcp en la red");
    }

    #[test]
    fn host_labels_are_dns_safe() {
        assert_eq!(host_label("DESKTOP-ABC123"), "DESKTOP-ABC123");
        assert_eq!(host_label("PC de Rodri"), "PC-de-Rodri");
        assert_eq!(host_label("ñ"), "rust-sonar");
    }
}
