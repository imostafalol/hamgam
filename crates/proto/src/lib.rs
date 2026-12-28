//! Hamgam wire protocol (v1).
//!
//! Layering, bottom to top:
//! 1. TCP on the hotspot LAN (phone listens on [`TCP_PORT`]).
//! 2. A 5-byte plaintext preface choosing the mode: pairing or session.
//! 3. Length-prefixed frames ([`frame`]).
//! 4. A Noise channel ([`secure`]): `Noise_IK` for sessions between paired
//!    devices, `Noise_XXpsk3` keyed by a SPAKE2 secret for pairing ([`pairing`]).
//! 5. JSON messages ([`msg::Msg`]), internally tagged by `"t"`, with unknown
//!    tags decoded as [`msg::Msg::Unknown`] so old peers ignore new features.
//!
//! Adding a feature: add a variant to [`msg::Msg`], announce a capability
//! string in [`msg::Hello::caps`], and gate on the peer's caps. See
//! `docs/EXTENDING.md`.

pub mod discovery;
pub mod frame;
pub mod identity;
pub mod msg;
pub mod pairing;
pub mod secure;

/// Protocol version. Bump only for incompatible changes; prefer capabilities.
pub const PROTO_VERSION: u16 = 1;
/// TCP port the phone listens on.
pub const TCP_PORT: u16 = 47310;
/// UDP port the phone answers discovery probes on.
pub const DISCOVERY_PORT: u16 = 47311;

/// Preface for an encrypted session between already-paired devices.
pub const PREFACE_SESSION: &[u8; 5] = b"HGM1S";
/// Preface for a pairing attempt.
pub const PREFACE_PAIR: &[u8; 5] = b"HGM1P";

/// Capabilities this build of the protocol crate knows about.
pub mod caps {
    pub const NOTIFICATIONS: &str = "notif";
    pub const NOTIF_REPLY: &str = "notif.reply";
    pub const NOTIF_DISMISS: &str = "notif.dismiss";
    pub const NOTIF_ACTIONS: &str = "notif.actions";
    pub const SMS: &str = "sms";
    pub const SMS_SEND: &str = "sms.send";
    pub const ICONS: &str = "icons";
    pub const BATTERY: &str = "battery";
    /// Rich notifications (style, images, progress) + MediaCmd.
    pub const MEDIA: &str = "media";
    pub const RICH: &str = "notif.rich";
    pub const SIMS: &str = "sims";
    pub const CONTACTS: &str = "contacts";
    /// Phone volume streams + ringer mode (Volume, VolumeReq, VolumeSet).
    pub const VOLUME: &str = "volume";
    /// SmsRead: mark a sender's SMS read on the phone (best effort).
    pub const SMS_READ: &str = "sms.read";
}

#[derive(Debug)]
pub enum Error {
    Io(std::io::Error),
    Noise(snow::Error),
    Json(serde_json::Error),
    Protocol(&'static str),
    UnknownPeer,
    PairingFailed,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Io(e) => write!(f, "io: {e}"),
            Error::Noise(e) => write!(f, "noise: {e}"),
            Error::Json(e) => write!(f, "json: {e}"),
            Error::Protocol(s) => write!(f, "protocol: {s}"),
            Error::UnknownPeer => write!(f, "unknown peer"),
            Error::PairingFailed => write!(f, "pairing failed"),
        }
    }
}
impl std::error::Error for Error {}
impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::Io(e)
    }
}
impl From<snow::Error> for Error {
    fn from(e: snow::Error) -> Self {
        Error::Noise(e)
    }
}
impl From<serde_json::Error> for Error {
    fn from(e: serde_json::Error) -> Self {
        Error::Json(e)
    }
}

pub type Result<T> = std::result::Result<T, Error>;

/// Milliseconds since the Unix epoch.
pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// Apply TCP keepalive and nodelay so a dead hotspot link is noticed without
/// application-level chatter. The OS sends the probes; no app wakeups.
pub fn tune_tcp(stream: &std::net::TcpStream) {
    let _ = stream.set_nodelay(true);
    let sock = socket2::SockRef::from(stream);
    let ka = socket2::TcpKeepalive::new()
        .with_time(std::time::Duration::from_secs(240))
        .with_interval(std::time::Duration::from_secs(20));
    #[cfg(not(windows))]
    let ka = ka.with_retries(3);
    let _ = sock.set_tcp_keepalive(&ka);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_display_is_stable() {
        assert_eq!(Error::Protocol("bad frame").to_string(), "protocol: bad frame");
        assert_eq!(Error::UnknownPeer.to_string(), "unknown peer");
        assert_eq!(Error::PairingFailed.to_string(), "pairing failed");
    }

    #[test]
    fn io_error_converts_and_keeps_message() {
        let e: Error = std::io::Error::new(std::io::ErrorKind::Other, "boom").into();
        assert!(matches!(e, Error::Io(_)));
        assert_eq!(e.to_string(), "io: boom");
    }

    #[test]
    fn prefaces_differ_and_ports_do_not_collide() {
        assert_ne!(PREFACE_SESSION, PREFACE_PAIR);
        assert_eq!(&PREFACE_SESSION[..4], &PREFACE_PAIR[..4]);
        assert_ne!(TCP_PORT, DISCOVERY_PORT);
    }

    #[test]
    fn now_ms_is_after_2020() {
        assert!(now_ms() > 1_577_836_800_000);
    }
}
