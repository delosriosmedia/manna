//! Las direcciones de la red del equipo (`server/modules/system/network.js`).
use std::net::{Ipv4Addr, UdpSocket};

/// Una dirección IPv4 del equipo, con lo que hace falta para ordenarla y para anunciarla.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Interfaz {
    pub nombre: String,
    pub direccion: Ipv4Addr,
    pub mascara: Ipv4Addr,
    pub es_virtual: bool,
    puntos: i32,
}

/// Interfaces que casi nunca son la red de la iglesia: VPN, máquinas virtuales, contenedores, Bluetooth.
fn es_virtual(nombre: &str) -> bool {
    const PREFIJOS: [&str; 16] = ["utun", "tun", "tap", "ppp", "ipsec", "awdl", "llw", "anpi", "bridge", "vmnet", "vboxnet", "docker", "veth", "br-", "virbr", "zt"];
    const CONTIENE: [&str; 9] = ["virtual", "vethernet", "vmware", "hyper-v", "bluetooth", "vpn", "wireguard", "tailscale", "zerotier"];
    let n = nombre.to_lowercase();
    PREFIJOS.iter().any(|p| n.starts_with(p)) || CONTIENE.iter().any(|c| n.contains(c))
}

fn puntos(virtual_: bool, d: Ipv4Addr, salida: Option<Ipv4Addr>) -> i32 {
    let [a, b, ..] = d.octets();
    let mut p = if virtual_ { 0 } else { 50 };
    // La dirección por la que el equipo sale a la red es casi siempre la buena, salvo que sea una VPN.
    if Some(d) == salida && !virtual_ {
        p += 100;
    }
    match (a, b) {
        (192, 168) => p += 30,
        (10, _) | (172, 16..=31) => p += 20,
        (169, 254) => p -= 40,       // sin DHCP: rara vez sirve
        (100, 64..=127) => p -= 20,  // redes de VPN (CGNAT)
        _ => {}
    }
    p
}

/// IPv4 del equipo, de más a menos probable para conectar otros dispositivos. `crudas`: (nombre, dirección, máscara) sin
/// las de loopback. Las `169.254…` (las que el equipo se pone a sí mismo sin red) solo quedan si no hay otra.
pub fn ordenar_interfaces(crudas: &[(String, Ipv4Addr, Ipv4Addr)], salida: Option<Ipv4Addr>) -> Vec<Interfaz> {
    let todas: Vec<Interfaz> = crudas
        .iter()
        .map(|(n, d, m)| {
            let v = es_virtual(n);
            Interfaz { nombre: n.clone(), direccion: *d, mascara: *m, es_virtual: v, puntos: puntos(v, *d, salida) }
        })
        .collect();
    let reales: Vec<Interfaz> = todas.iter().filter(|i| !i.direccion.is_link_local()).cloned().collect();
    let mut v = if reales.is_empty() { todas } else { reales };
    v.sort_by_key(|x| std::cmp::Reverse(x.puntos));
    v
}

/// La dirección por la que el sistema saldría a la red. «Conectar» un socket UDP no envía nada: solo hace que el
/// sistema elija la interfaz. `None` si no hay ruta.
pub fn direccion_de_salida() -> Option<Ipv4Addr> {
    let s = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    s.connect((Ipv4Addr::new(192, 0, 2, 1), 53)).ok()?;
    match s.local_addr().ok()?.ip() {
        std::net::IpAddr::V4(d) => Some(d),
        std::net::IpAddr::V6(_) => None,
    }
}

/// Las IPv4 del equipo que están activas (con loopback si `con_loopback`: el certificado las lleva todas).
pub fn interfaces_crudas(con_loopback: bool) -> Vec<(String, Ipv4Addr, Ipv4Addr)> {
    if_addrs::get_if_addrs()
        .unwrap_or_default()
        .into_iter()
        .filter(|i| i.is_oper_up() && (con_loopback || !i.is_loopback()))
        .filter_map(|i| match i.addr {
            if_addrs::IfAddr::V4(a) => Some((i.name, a.ip, a.netmask)),
            if_addrs::IfAddr::V6(_) => None,
        })
        .collect()
}

pub fn interfaces_lan() -> Vec<Interfaz> {
    ordenar_interfaces(&interfaces_crudas(false), direccion_de_salida())
}

/// Dirección web sin el puerto cuando es el 80, que es el que el navegador usa por defecto.
pub fn origen(host: &str, puerto: u16) -> String {
    if puerto == 80 { format!("http://{host}") } else { format!("http://{host}:{puerto}") }
}

/// ¿Están `a` y `b` en la misma red? Sin máscara se da por cierto.
pub fn misma_subred(a: Ipv4Addr, b: Ipv4Addr, mascara: Option<Ipv4Addr>) -> bool {
    mascara.is_none_or(|m| u32::from(a) & u32::from(m) == u32::from(b) & u32::from(m))
}
