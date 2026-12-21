//! LAN discovery over UDP. The laptop broadcasts a probe; the phone answers
//! with its name, port, key fingerprint and whether it is in pairing mode.
//! The phone's socket simply blocks in `recv_from`, so it costs nothing
//! while nobody is probing.

use serde::{Deserialize, Serialize};
use std::net::{IpAddr, SocketAddr, UdpSocket};
use std::time::{Duration, Instant};

pub const PROBE: &[u8; 5] = b"HGM1?";
pub const ANSWER: &[u8; 5] = b"HGM1!";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Announce {
    pub name: String,
    pub port: u16,
    /// identity fingerprint (see `identity::fingerprint`)
    pub fp: String,
    #[serde(default)]
    pub pairing: bool,
    #[serde(default)]
    pub ver: u16,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    pub ip: IpAddr,
    pub info: Announce,
}

/// Phone side: answer probes forever (run on its own thread). `info` is
/// called per probe so the pairing flag is always current. Returns when the
/// socket errors (e.g. closed by `stop`).
pub fn serve(sock: &UdpSocket, info: impl Fn() -> Announce, stop: impl Fn() -> bool) {
    let mut buf = [0u8; 64];
    loop {
        match sock.recv_from(&mut buf) {
            Ok((n, from)) => {
                if stop() {
                    return;
                }
                if n >= 5 && &buf[..5] == PROBE {
                    let mut out = ANSWER.to_vec();
                    out.extend_from_slice(&serde_json::to_vec(&info()).unwrap());
                    let _ = sock.send_to(&out, from);
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(_) => {
                if stop() {
                    return;
                }
                std::thread::sleep(Duration::from_millis(500));
            }
        }
    }
}

/// Laptop side: send probes to every target and collect answers for `wait`.
pub fn probe(targets: &[SocketAddr], wait: Duration) -> Vec<Found> {
    let Ok(sock) = UdpSocket::bind(("0.0.0.0", 0)) else { return vec![] };
    probe_on(&sock, targets, wait)
}

/// Like [`probe`], on a socket the caller prepared (e.g. bound to one
/// network interface so a VPN's routes cannot capture the probe).
pub fn probe_on(sock: &UdpSocket, targets: &[SocketAddr], wait: Duration) -> Vec<Found> {
    let _ = sock.set_broadcast(true);
    for t in targets {
        let _ = sock.send_to(PROBE, t);
    }
    let deadline = Instant::now() + wait;
    let mut found: Vec<Found> = Vec::new();
    let mut buf = [0u8; 1024];
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            break;
        }
        let _ = sock.set_read_timeout(Some(left.max(Duration::from_millis(1))));
        match sock.recv_from(&mut buf) {
            Ok((n, from)) if n > 5 && &buf[..5] == ANSWER => {
                if let Ok(info) = serde_json::from_slice::<Announce>(&buf[5..n]) {
                    if !found.iter().any(|f| f.info.fp == info.fp) {
                        found.push(Found { ip: from.ip(), info });
                    }
                }
            }
            Ok(_) => {}
            Err(_) => break,
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn probe_answer() {
        let s = UdpSocket::bind("127.0.0.1:0").unwrap();
        let addr = s.local_addr().unwrap();
        std::thread::spawn(move || {
            serve(
                &s,
                || Announce { name: "Pixel".into(), port: 1, fp: "ab".into(), pairing: true, ver: 1 },
                || false,
            )
        });
        let f = probe(&[addr], Duration::from_millis(300));
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].info.name, "Pixel");
        assert!(f[0].info.pairing);
    }

    fn announce(name: &str, fp: &str) -> Announce {
        Announce { name: name.into(), port: 1, fp: fp.into(), pairing: false, ver: 1 }
    }

    #[test]
    fn serve_ignores_non_probe_datagrams() {
        let s = UdpSocket::bind("127.0.0.1:0").unwrap();
        let addr = s.local_addr().unwrap();
        std::thread::spawn(move || serve(&s, || announce("Pixel", "ab"), || false));

        let client = UdpSocket::bind("127.0.0.1:0").unwrap();
        client.set_read_timeout(Some(Duration::from_millis(300))).unwrap();
        let mut buf = [0u8; 1024];

        // Garbage must get no answer.
        client.send_to(b"nope!", addr).unwrap();
        assert!(client.recv_from(&mut buf).is_err());

        // A real probe still works afterwards.
        client.send_to(PROBE, addr).unwrap();
        let (n, _) = client.recv_from(&mut buf).unwrap();
        assert_eq!(&buf[..5], ANSWER);
        let info: Announce = serde_json::from_slice(&buf[5..n]).unwrap();
        assert_eq!(info.name, "Pixel");
    }

    #[test]
    fn probe_dedups_by_fingerprint() {
        let a = UdpSocket::bind("127.0.0.1:0").unwrap();
        let b = UdpSocket::bind("127.0.0.1:0").unwrap();
        let targets = [a.local_addr().unwrap(), b.local_addr().unwrap()];
        // Two targets answering with the same fingerprint (e.g. one phone
        // reachable on two interfaces) must be reported once.
        std::thread::spawn(move || serve(&a, || announce("Pixel", "same"), || false));
        std::thread::spawn(move || serve(&b, || announce("Pixel", "same"), || false));
        let f = probe(&targets, Duration::from_millis(400));
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].info.fp, "same");
    }
}
