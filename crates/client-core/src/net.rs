//! Finding and reaching the phone on the hotspot, even with a VPN on.
//!
//! A VPN ("filter-shekan") adds a tunnel adapter and routes that can capture
//! traffic meant for the phone: the limited broadcast, the gateway probe, or
//! the whole LAN. So every socket here is pinned to a real LAN adapter
//! (Wi-Fi/Ethernet): bound to that adapter's address and, on Windows, forced
//! out of it with IP_UNICAST_IF. Tunnel adapters are never used.

use hamgam_proto::discovery::{self, Found};
use socket2::{Domain, Protocol, SockAddr, Socket, Type};
use std::io;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, SocketAddrV4, TcpStream, UdpSocket};
use std::time::Duration;

/// One usable local-network adapter.
#[derive(Debug, Clone)]
pub struct Lan {
    pub index: u32,
    pub ip: Ipv4Addr,
    pub mask: Ipv4Addr,
    pub gateway: Option<Ipv4Addr>,
}

impl Lan {
    fn contains(&self, ip: Ipv4Addr) -> bool {
        let m = u32::from(self.mask);
        u32::from(self.ip) & m == u32::from(ip) & m
    }
    fn broadcast(&self) -> Ipv4Addr {
        Ipv4Addr::from(u32::from(self.ip) | !u32::from(self.mask))
    }
}

/// Names VPN and virtual adapters use. A phone hotspot adapter never matches.
const VIRTUAL_HINTS: &[&str] = &[
    "vpn", "tun", "tap", "wintun", "wireguard", "openvpn", "v2ray", "xray", "sing-box", "singbox", "clash", "hiddify", "nekoray", "nekobox",
    "outline", "psiphon", "lantern", "windscribe", "nordlynx", "nordvpn", "proton", "expressvpn", "surfshark", "cisco", "anyconnect", "fortinet",
    "forticlient", "pangp", "zerotier", "tailscale", "hamachi", "radmin", "softether", "cloudflare", "warp", "virtualbox",
    "vmware", "hyper-v", "vethernet", "loopback", "pseudo", "teredo", "isatap",
];

fn looks_virtual(iface: &netdev::Interface) -> bool {
    use netdev::interface::InterfaceType as T;
    if matches!(iface.if_type, T::Tunnel | T::Ppp | T::Loopback) || iface.is_loopback() || iface.is_tun() {
        return true;
    }
    let mut text = iface.name.to_lowercase();
    for s in [&iface.friendly_name, &iface.description].into_iter().flatten() {
        text.push(' ');
        text.push_str(&s.to_lowercase());
    }
    // Match whole words so "Intel(R) Wi-Fi 6 AX201" never hits "tun"/"tap".
    let words: Vec<&str> = text.split(|c: char| !c.is_ascii_alphanumeric() && c != '-').filter(|w| !w.is_empty()).collect();
    VIRTUAL_HINTS.iter().any(|h| words.iter().any(|w| w == h || (h.len() > 4 && w.contains(h))))
}

/// Real LAN adapters that are up and have an IPv4 address, hotspot-like
/// ones (with a gateway) first.
pub fn lans() -> Vec<Lan> {
    let mut out = Vec::new();
    for iface in netdev::get_interfaces() {
        if !iface.is_up() || looks_virtual(&iface) {
            continue;
        }
        let gw = iface.gateway.as_ref().and_then(|g| g.ipv4.iter().copied().find(|ip| !ip.is_unspecified()));
        for net in &iface.ipv4 {
            let ip = net.addr();
            if ip.is_loopback() || ip.is_link_local() || ip.is_unspecified() {
                continue;
            }
            out.push(Lan { index: iface.index, ip, mask: net.netmask(), gateway: gw });
        }
    }
    out.sort_by_key(|l| l.gateway.is_none());
    out
}

/// True when a VPN/tunnel adapter is up. Only used to word the UI hint.
pub fn vpn_active() -> bool {
    netdev::get_interfaces().iter().any(|i| {
        i.is_up() && looks_virtual(i) && !i.is_loopback() && i.ipv4.iter().any(|n| !n.addr().is_loopback())
    })
}

/// Gateways of the real LAN adapters. On a phone hotspot that is the phone.
pub fn gateways() -> Vec<IpAddr> {
    let mut out = Vec::new();
    for l in lans() {
        if let Some(g) = l.gateway {
            if !out.contains(&IpAddr::V4(g)) {
                out.push(IpAddr::V4(g));
            }
        }
    }
    out
}

#[cfg(windows)]
fn pin(sock: &Socket, index: u32) {
    use std::os::windows::io::AsRawSocket;
    #[link(name = "ws2_32")]
    extern "system" {
        fn setsockopt(s: usize, level: i32, name: i32, val: *const u8, len: i32) -> i32;
    }
    const IPPROTO_IP: i32 = 0;
    const IP_UNICAST_IF: i32 = 31;
    // IPv4 takes the interface index in network byte order.
    let v: u32 = index.to_be();
    unsafe {
        setsockopt(sock.as_raw_socket() as usize, IPPROTO_IP, IP_UNICAST_IF, &v as *const u32 as *const u8, 4);
    }
}

#[cfg(not(windows))]
fn pin(_sock: &Socket, _index: u32) {}

fn pinned(ty: Type, proto: Protocol, lan: &Lan) -> io::Result<Socket> {
    let s = Socket::new(Domain::IPV4, ty, Some(proto))?;
    pin(&s, lan.index);
    s.bind(&SockAddr::from(SocketAddrV4::new(lan.ip, 0)))?;
    Ok(s)
}

/// Connect to the phone. An address on a LAN adapter's subnet goes out of
/// that adapter whatever the VPN's routes say; anything else connects
/// normally.
pub fn connect(addr: &SocketAddr, timeout: Duration) -> io::Result<TcpStream> {
    if let IpAddr::V4(v4) = addr.ip() {
        if !v4.is_loopback() {
            if let Some(lan) = lans().into_iter().find(|l| l.contains(v4)) {
                if let Ok(s) = pinned(Type::STREAM, Protocol::TCP, &lan) {
                    if s.connect_timeout(&SockAddr::from(*addr), timeout).is_ok() {
                        return Ok(s.into());
                    }
                }
            }
        }
    }
    TcpStream::connect_timeout(addr, timeout)
}

/// Ask every phone on every real LAN to announce itself.
pub fn discover(port: u16, wait: Duration) -> Vec<Found> {
    let mut jobs = Vec::new();
    for lan in lans() {
        let mut targets = vec![SocketAddr::from((lan.broadcast(), port))];
        if let Some(g) = lan.gateway {
            targets.push(SocketAddr::from((g, port)));
        }
        if let Ok(s) = pinned(Type::DGRAM, Protocol::UDP, &lan) {
            let sock: UdpSocket = s.into();
            jobs.push(std::thread::spawn(move || discovery::probe_on(&sock, &targets, wait)));
        }
    }
    // Unpinned fallback: limited broadcast and loopback (a phone simulator on
    // this machine answers there).
    let fallback = vec![SocketAddr::from((Ipv4Addr::BROADCAST, port)), SocketAddr::from((Ipv4Addr::LOCALHOST, port))];
    let mut found = discovery::probe(&fallback, wait);
    for j in jobs {
        for f in j.join().unwrap_or_default() {
            if !found.iter().any(|x| x.info.fp == f.info.fp) {
                found.push(f);
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subnet_math() {
        let l = Lan { index: 1, ip: Ipv4Addr::new(192, 168, 43, 17), mask: Ipv4Addr::new(255, 255, 255, 0), gateway: None };
        assert!(l.contains(Ipv4Addr::new(192, 168, 43, 1)));
        assert!(!l.contains(Ipv4Addr::new(10, 0, 0, 1)));
        assert_eq!(l.broadcast(), Ipv4Addr::new(192, 168, 43, 255));
    }

    #[test]
    fn lans_are_listed() {
        let _ = lans();
        let _ = vpn_active();
    }
}
