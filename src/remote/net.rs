//! IP de la PC en la red local (la que va en el QR y en el mDNS) y nombre de la PC.
//!
//! Se queda con adaptadores conectados, con puerta de enlace IPv4 y una IPv4 privada, y descarta los
//! virtuales (VirtualBox, Hyper-V, WSL, VPN…). Primero el de la ruta por defecto.

use serde::{Deserialize, Serialize};
use std::net::{Ipv4Addr, UdpSocket};

/// Un adaptador de red utilizable para el modo remoto.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Iface {
    /// Nombre del adaptador en Windows («Wi-Fi», «Ethernet»…). Es lo que se guarda en `remote_iface`.
    pub name: String,
    pub description: String,
    pub ip: Ipv4Addr,
}

/// Palabras que delatan un adaptador virtual o de VPN (en nombre o descripción, en minúsculas).
const VIRTUAL_HINTS: &[&str] = &[
    "virtualbox", "hyper-v", "vethernet", "vmware", "wsl", "docker", "tap-", "tap adapter", "tun", "wireguard",
    "tailscale", "zerotier", "openvpn", "hamachi", "vpn", "npcap", "loopback", "bluetooth",
];

pub fn is_private(ip: Ipv4Addr) -> bool {
    ip.is_private() && !ip.is_link_local()
}

pub fn looks_virtual(name: &str, description: &str) -> bool {
    let text = format!("{} {}", name.to_lowercase(), description.to_lowercase());
    VIRTUAL_HINTS.iter().any(|h| text.contains(h))
}

/// Ordena los candidatos: el de la ruta por defecto primero; el resto, como vienen.
pub fn rank(mut list: Vec<Iface>, default_ip: Option<Ipv4Addr>) -> Vec<Iface> {
    list.sort_by_key(|i| Some(i.ip) != default_ip);
    list
}

/// El adaptador a usar: el elegido en Ajustes si sigue disponible; si no, el primero.
pub fn choose<'a>(list: &'a [Iface], preferred: Option<&str>) -> Option<&'a Iface> {
    preferred.and_then(|p| list.iter().find(|i| i.name == p)).or_else(|| list.first())
}

/// IP local con la que el sistema saldría a internet. `connect` en UDP no envía nada: solo elige ruta.
fn default_route_ip() -> Option<Ipv4Addr> {
    let s = UdpSocket::bind(("0.0.0.0", 0)).ok()?;
    s.connect(("8.8.8.8", 53)).ok()?;
    match s.local_addr().ok()?.ip() {
        std::net::IpAddr::V4(ip) if !ip.is_unspecified() => Some(ip),
        _ => None,
    }
}

/// Adaptadores utilizables, ordenados (ver `rank`).
pub fn lan_interfaces() -> Vec<Iface> {
    rank(adapters().into_iter().filter(|i| !looks_virtual(&i.name, &i.description)).collect(), default_route_ip())
}

/// Adaptadores conectados con puerta de enlace IPv4 e IPv4 privada (sin filtrar virtuales).
fn adapters() -> Vec<Iface> {
    use windows::Win32::Foundation::{ERROR_BUFFER_OVERFLOW, NO_ERROR};
    use windows::Win32::NetworkManagement::IpHelper::{
        GAA_FLAG_INCLUDE_GATEWAYS, GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_DNS_SERVER, GAA_FLAG_SKIP_MULTICAST, GetAdaptersAddresses,
        IF_TYPE_SOFTWARE_LOOPBACK, IF_TYPE_TUNNEL, IP_ADAPTER_ADDRESSES_LH,
    };
    use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
    use windows::Win32::Networking::WinSock::{AF_INET, SOCKADDR, SOCKADDR_IN};

    /// IPv4 de una SOCKADDR (si es IPv4).
    unsafe fn ipv4(sa: *const SOCKADDR) -> Option<Ipv4Addr> {
        unsafe {
            if sa.is_null() || (*sa).sa_family != AF_INET {
                return None;
            }
            let sin = &*(sa as *const SOCKADDR_IN);
            Some(Ipv4Addr::from(u32::from_be(sin.sin_addr.S_un.S_addr)))
        }
    }

    let flags = GAA_FLAG_INCLUDE_GATEWAYS | GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER;
    // u64 para que el búfer quede alineado como la estructura.
    let mut size: u32 = 16 * 1024;
    let mut buf: Vec<u64>;
    loop {
        buf = vec![0u64; (size as usize).div_ceil(8)];
        let ret = unsafe { GetAdaptersAddresses(AF_INET.0 as u32, flags, None, Some(buf.as_mut_ptr() as *mut IP_ADAPTER_ADDRESSES_LH), &mut size) };
        if ret == ERROR_BUFFER_OVERFLOW.0 {
            continue;
        }
        if ret != NO_ERROR.0 {
            return Vec::new();
        }
        break;
    }

    let mut out = Vec::new();
    let mut p = buf.as_ptr() as *const IP_ADAPTER_ADDRESSES_LH;
    while !p.is_null() {
        let a = unsafe { &*p };
        p = a.Next;
        if a.OperStatus != IfOperStatusUp || a.IfType == IF_TYPE_SOFTWARE_LOOPBACK || a.IfType == IF_TYPE_TUNNEL {
            continue;
        }
        // Puerta de enlace IPv4 (sin ella no es la red de casa: p. ej. un adaptador solo-anfitrión).
        let mut has_gateway = false;
        let mut g = a.FirstGatewayAddress;
        while !g.is_null() {
            let gw = unsafe { &*g };
            if unsafe { ipv4(gw.Address.lpSockaddr) }.is_some_and(|ip| !ip.is_unspecified()) {
                has_gateway = true;
            }
            g = gw.Next;
        }
        if !has_gateway {
            continue;
        }
        let mut ip = None;
        let mut u = a.FirstUnicastAddress;
        while !u.is_null() {
            let ua = unsafe { &*u };
            if let Some(v4) = unsafe { ipv4(ua.Address.lpSockaddr) }.filter(|v4| is_private(*v4)) {
                ip = Some(v4);
                break;
            }
            u = ua.Next;
        }
        let Some(ip) = ip else { continue };
        let name = unsafe { a.FriendlyName.to_string() }.unwrap_or_default();
        let description = unsafe { a.Description.to_string() }.unwrap_or_default();
        out.push(Iface { name, description, ip });
    }
    out
}

/// Nombre de la PC (el de red, p. ej. «DESKTOP-ABC123»).
pub fn pc_name() -> String {
    use windows::Win32::System::SystemInformation::{ComputerNameDnsHostname, GetComputerNameExW};
    use windows::core::PWSTR;
    let mut buf = [0u16; 256];
    let mut len = buf.len() as u32;
    if unsafe { GetComputerNameExW(ComputerNameDnsHostname, Some(PWSTR(buf.as_mut_ptr())), &mut len) }.is_ok() && len > 0 {
        return String::from_utf16_lossy(&buf[..len as usize]);
    }
    std::env::var("COMPUTERNAME").unwrap_or_else(|_| "Rust Sonar".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn iface(name: &str, ip: [u8; 4]) -> Iface {
        Iface { name: name.into(), description: String::new(), ip: Ipv4Addr::from(ip) }
    }

    #[test]
    fn private_ranges() {
        assert!(is_private(Ipv4Addr::new(192, 168, 1, 9)));
        assert!(is_private(Ipv4Addr::new(10, 0, 0, 2)));
        assert!(is_private(Ipv4Addr::new(172, 20, 0, 1)));
        assert!(!is_private(Ipv4Addr::new(172, 32, 0, 1)));
        assert!(!is_private(Ipv4Addr::new(8, 8, 8, 8)));
        assert!(!is_private(Ipv4Addr::new(169, 254, 3, 4)));
    }

    #[test]
    fn filters_virtual_adapters() {
        assert!(looks_virtual("vEthernet (WSL)", "Hyper-V Virtual Ethernet Adapter"));
        assert!(looks_virtual("Ethernet 3", "VirtualBox Host-Only Ethernet Adapter"));
        assert!(looks_virtual("Tailscale", "Tailscale Tunnel"));
        assert!(looks_virtual("Ethernet 2", "TAP-Windows Adapter V9"));
        assert!(!looks_virtual("Wi-Fi", "Intel(R) Wi-Fi 6 AX201 160MHz"));
        assert!(!looks_virtual("Ethernet", "Realtek PCIe GbE Family Controller"));
    }

    #[test]
    fn default_route_goes_first_and_preference_wins() {
        let list = rank(vec![iface("Ethernet", [10, 0, 0, 5]), iface("Wi-Fi", [192, 168, 1, 9])], Some(Ipv4Addr::new(192, 168, 1, 9)));
        assert_eq!(list[0].name, "Wi-Fi");
        assert_eq!(choose(&list, None).unwrap().name, "Wi-Fi");
        assert_eq!(choose(&list, Some("Ethernet")).unwrap().name, "Ethernet");
        // Si el elegido ya no existe, vuelve a automático.
        assert_eq!(choose(&list, Some("Wi-Fi 2")).unwrap().name, "Wi-Fi");
        assert!(choose(&[], None).is_none());
    }

    #[test]
    fn finds_this_pc() {
        // En la máquina de desarrollo/CI: no rompe y devuelve IPs privadas.
        for i in lan_interfaces() {
            assert!(is_private(i.ip), "{i:?}");
        }
        assert!(!pc_name().is_empty());
    }
}
