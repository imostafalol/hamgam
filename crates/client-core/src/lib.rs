//! Laptop-side engine. Finds the paired phone on the hotspot, keeps one
//! encrypted session alive, reconnects on its own, and reports everything as
//! [`Event`]s to whatever UI hosts it. No UI code lives here, so the same
//! engine runs the Windows app and the Linux integration tests.

mod net;

use hamgam_proto::identity::{fingerprint, Identity, Peer, Peers};
use hamgam_proto::msg::{Hello, Msg, Notification, Sms, Volume};
use hamgam_proto::{now_ms, pairing, tune_tcp, TCP_PORT};
use std::net::{IpAddr, SocketAddr, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

pub use hamgam_proto;

pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
/// Laptop sends a ping this often; it is the only periodic traffic.
pub const PING_EVERY: Duration = Duration::from_secs(240);
/// No bytes from the phone for this long means the link is dead.
pub const DEAD_AFTER: Duration = Duration::from_secs(270);
/// SMS history pulled on each connect.
pub const SMS_SYNC_DAYS: i64 = 60;
pub const SMS_SYNC_LIMIT: u32 = 1500;

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum ConnState {
    Unpaired,
    Searching,
    Connected { phone: String, addr: String },
}

#[derive(Debug, Clone)]
pub enum Event {
    State(ConnState),
    Hello(Hello),
    Notif(Notification),
    NotifRemoved(String),
    NotifSnapshot(Vec<Notification>),
    Sms(Sms),
    SmsSync(Vec<Sms>),
    /// Icon PNG became available (already cached on disk).
    Icon { id: String, png: Vec<u8> },
    Battery { level: u8, charging: bool },
    Result { req: u64, ok: bool, err: String },
    PairDone { phone: String },
    PairFailed(PairError),
    Sims { items: Vec<hamgam_proto::msg::Sim>, default: i32 },
    Contacts(Vec<hamgam_proto::msg::Contact>),
    /// Phone volume state changed. None = no volume control (phone lacks
    /// the "volume" cap, or the session ended).
    Volume(Option<Volume>),
}

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PairError {
    /// No phone answered at all.
    NotFound,
    /// A phone answered but is not showing a code.
    NotPairing,
    /// Code mismatch.
    WrongCode,
    Io,
}

pub type Sink = Arc<dyn Fn(Event) + Send + Sync>;

struct Inner {
    dir: PathBuf,
    name: String,
    me: Identity,
    phone: Mutex<Option<Peer>>,
    sink: Sink,
    tx: Mutex<Option<Sender<Msg>>>,
    /// Socket of the live session, to cut it on unpair/stop.
    live: Mutex<Option<TcpStream>>,
    wake: (Mutex<bool>, Condvar),
    stopped: AtomicBool,
    pairing: AtomicBool,
    req: AtomicU64,
    state: Mutex<ConnState>,
    /// Override for tests: connect here instead of discovering.
    fixed: Option<SocketAddr>,
    disc_port: u16,
    /// A VPN adapter was up on the last search (for the UI hint).
    vpn: AtomicBool,
    /// Image ids already requested in this session.
    asked: Mutex<std::collections::HashSet<String>>,
    /// Caps of the phone in the live session (empty when offline).
    caps: Mutex<Vec<String>>,
    /// Last volume state from the phone (None when offline or unsupported).
    volume: Mutex<Option<Volume>>,
}

#[derive(Clone)]
pub struct Client {
    inner: Arc<Inner>,
}

impl Client {
    pub fn start(dir: PathBuf, name: String, sink: Sink) -> std::io::Result<Client> {
        Self::start_with(dir, name, sink, None, hamgam_proto::DISCOVERY_PORT)
    }

    /// `fixed`: always use this phone address (tests, manual IP setting).
    pub fn start_with(dir: PathBuf, name: String, sink: Sink, fixed: Option<SocketAddr>, disc_port: u16) -> std::io::Result<Client> {
        std::fs::create_dir_all(dir.join("icons"))?;
        let me = Identity::load_or_create(&dir.join("identity.json"))?;
        let phone = Peers::load(&dir.join("phone.json")).peers.into_iter().last();
        let c = Client {
            inner: Arc::new(Inner {
                dir,
                name,
                me,
                phone: Mutex::new(phone),
                sink,
                tx: Mutex::new(None),
                live: Mutex::new(None),
                wake: (Mutex::new(false), Condvar::new()),
                stopped: AtomicBool::new(false),
                pairing: AtomicBool::new(false),
                req: AtomicU64::new(1),
                state: Mutex::new(ConnState::Unpaired),
                fixed,
                disc_port,
                vpn: AtomicBool::new(false),
                asked: Mutex::new(Default::default()),
                caps: Mutex::new(Vec::new()),
                volume: Mutex::new(None),
            }),
        };
        let c2 = c.clone();
        std::thread::Builder::new().name("hg-conn".into()).spawn(move || c2.run())?;
        Ok(c)
    }

    /// Whether a VPN adapter was up during the last search. The engine
    /// routes around it on its own; the UI only uses this to explain a
    /// search that still fails (a VPN "kill switch" can block the LAN).
    pub fn vpn_active(&self) -> bool {
        self.inner.vpn.load(Ordering::Relaxed)
    }

    pub fn fingerprint(&self) -> String {
        fingerprint(&self.inner.me.public)
    }

    pub fn phone(&self) -> Option<Peer> {
        self.inner.phone.lock().unwrap().clone()
    }

    pub fn state(&self) -> ConnState {
        self.inner.state.lock().unwrap().clone()
    }

    pub fn icon_path(&self, id: &str) -> PathBuf {
        self.inner.dir.join("icons").join(format!("{}.png", safe_name(id)))
    }

    pub fn next_req(&self) -> u64 {
        self.inner.req.fetch_add(1, Ordering::Relaxed)
    }

    /// Queue a message to the phone. Returns false when not connected.
    pub fn send(&self, m: Msg) -> bool {
        match &*self.inner.tx.lock().unwrap() {
            Some(tx) => tx.send(m).is_ok(),
            None => false,
        }
    }

    pub fn send_sms(&self, addr: &str, body: &str) -> Option<u64> {
        self.send_sms_on(addr, body, 0)
    }

    /// Send through a given SIM subscription id (0 = phone default).
    pub fn send_sms_on(&self, addr: &str, body: &str, sim: i32) -> Option<u64> {
        let req = self.next_req();
        self.send(Msg::SmsSend { req, addr: addr.into(), body: body.into(), sim }).then_some(req)
    }

    /// Ask the phone for its contacts again (answer: Event::Contacts).
    pub fn refresh_contacts(&self) -> bool {
        self.send(Msg::ContactsReq {})
    }

    /// Ask the phone for its SIM list again (answer: Event::Sims).
    pub fn refresh_sims(&self) -> bool {
        self.send(Msg::SimsReq {})
    }

    /// Whether the phone of the live session announced `cap`.
    pub fn has_cap(&self, cap: &str) -> bool {
        self.inner.caps.lock().unwrap().iter().any(|c| c == cap)
    }

    /// Last known phone volume state (None when offline / unsupported).
    pub fn volume(&self) -> Option<Volume> {
        self.inner.volume.lock().unwrap().clone()
    }

    /// Set a stream's absolute level (clamped to 0..max by the caller's
    /// last known state and again on the phone). None when offline or the
    /// phone has no volume cap.
    pub fn set_volume(&self, stream: &str, level: Option<i32>, mute: Option<bool>) -> Option<u64> {
        if !self.has_cap(hamgam_proto::caps::VOLUME) || stream.is_empty() {
            return None;
        }
        let level = level.map(|l| {
            let max = self.volume().and_then(|v| v.stream(stream).map(|s| s.max)).unwrap_or(i32::MAX);
            l.clamp(0, max.max(0))
        });
        let req = self.next_req();
        self.send(Msg::VolumeSet { req, stream: stream.into(), level, mute, ringer: None }).then_some(req)
    }

    /// Ringer mode: "normal" | "vibrate" | "silent".
    pub fn set_ringer(&self, mode: &str) -> Option<u64> {
        if !self.has_cap(hamgam_proto::caps::VOLUME) || !matches!(mode, "normal" | "vibrate" | "silent") {
            return None;
        }
        let req = self.next_req();
        self.send(Msg::VolumeSet { req, stream: String::new(), level: None, mute: None, ringer: Some(mode.into()) }).then_some(req)
    }

    /// Ask the phone for its volume state again (answer: Event::Volume).
    pub fn refresh_volume(&self) -> bool {
        self.has_cap(hamgam_proto::caps::VOLUME) && self.send(Msg::VolumeReq {})
    }

    /// Best effort: mark a sender's SMS read on the phone (cap "sms.read").
    pub fn sms_mark_read(&self, addr: &str, name: &str) -> Option<u64> {
        if !self.has_cap(hamgam_proto::caps::SMS_READ) {
            return None;
        }
        let req = self.next_req();
        self.send(Msg::SmsRead { req, addr: addr.into(), name: name.into() }).then_some(req)
    }

    pub fn reply_notification(&self, key: &str, text: &str) -> Option<u64> {
        let req = self.next_req();
        self.send(Msg::NotifReply { req, key: key.into(), text: text.into() }).then_some(req)
    }

    pub fn notification_action(&self, key: &str, idx: u32) -> Option<u64> {
        let req = self.next_req();
        self.send(Msg::NotifAction { req, key: key.into(), idx }).then_some(req)
    }

    pub fn dismiss(&self, key: &str) -> bool {
        self.send(Msg::NotifDismiss { key: key.into() })
    }

    /// Media transport command ("play", "pause", "toggle", "next", "prev",
    /// "seek" with `pos` ms, "stop").
    pub fn media(&self, key: &str, cmd: &str, pos: i64) -> Option<u64> {
        let req = self.next_req();
        self.send(Msg::MediaCmd { req, key: key.into(), cmd: cmd.into(), pos }).then_some(req)
    }

    /// Pair with a phone that is showing `code`. Runs in the background and
    /// reports [`Event::PairDone`] or [`Event::PairFailed`].
    pub fn pair(&self, code: String) {
        if self.inner.pairing.swap(true, Ordering::SeqCst) {
            return;
        }
        let c = self.clone();
        std::thread::spawn(move || {
            let r = c.do_pair(&code);
            c.inner.pairing.store(false, Ordering::SeqCst);
            match r {
                Ok(name) => (c.inner.sink)(Event::PairDone { phone: name }),
                Err(e) => (c.inner.sink)(Event::PairFailed(e)),
            }
        });
    }

    fn do_pair(&self, code: &str) -> Result<String, PairError> {
        let candidates = self.candidates(true);
        if candidates.is_empty() {
            return Err(PairError::NotFound);
        }
        let mut last = PairError::NotFound;
        for addr in candidates {
            let Ok(stream) = net::connect(&addr, Duration::from_secs(2)) else { continue };
            tune_tcp(&stream);
            match pairing::pair_initiator(stream, &self.inner.me, &self.inner.name, code) {
                Ok(p) => {
                    let peer = Peer { name: p.name.clone(), public: p.public, paired_at: now_ms(), last_addr: addr.ip().to_string() };
                    let peers = Peers { peers: vec![peer.clone()] };
                    peers.save(&self.inner.dir.join("phone.json")).map_err(|_| PairError::Io)?;
                    // Replace any previous phone and reconnect to the new one.
                    *self.inner.phone.lock().unwrap() = Some(peer);
                    self.cut_live();
                    self.poke();
                    return Ok(p.name);
                }
                Err(hamgam_proto::Error::Protocol("phone is not in pairing mode")) => last = PairError::NotPairing,
                Err(hamgam_proto::Error::PairingFailed) | Err(hamgam_proto::Error::Noise(_)) => return Err(PairError::WrongCode),
                Err(hamgam_proto::Error::Io(_)) => {
                    // The phone closes the socket when the code is wrong.
                    if last != PairError::NotPairing {
                        last = PairError::WrongCode;
                    }
                }
                Err(_) => {}
            }
        }
        Err(last)
    }

    /// Forget the phone (does not touch the phone's own list; it drops us on
    /// the next failed handshake attempt anyway).
    pub fn unpair(&self) {
        *self.inner.phone.lock().unwrap() = None;
        let _ = std::fs::remove_file(self.inner.dir.join("phone.json"));
        self.send(Msg::Bye { reason: "unpaired".into() });
        std::thread::sleep(Duration::from_millis(150));
        self.cut_live();
        self.poke();
    }

    /// Reconnect now (e.g. user pressed retry, or the network changed).
    pub fn poke(&self) {
        let (m, cv) = &self.inner.wake;
        *m.lock().unwrap() = true;
        cv.notify_all();
    }

    pub fn stop(&self) {
        self.inner.stopped.store(true, Ordering::SeqCst);
        self.send(Msg::Bye { reason: "stopped".into() });
        std::thread::sleep(Duration::from_millis(100));
        self.cut_live();
        self.poke();
    }

    fn cut_live(&self) {
        if let Some(s) = self.inner.live.lock().unwrap().take() {
            let _ = s.shutdown(std::net::Shutdown::Both);
        }
    }

    fn set_state(&self, s: ConnState) {
        let changed = {
            let mut cur = self.inner.state.lock().unwrap();
            let changed = *cur != s;
            *cur = s.clone();
            changed
        };
        if changed {
            (self.inner.sink)(Event::State(s));
        }
    }

    /// Wait up to `d` or until poked.
    fn sleep(&self, d: Duration) {
        let (m, cv) = &self.inner.wake;
        let mut woke = m.lock().unwrap();
        if !*woke {
            woke = cv.wait_timeout(woke, d).unwrap().0;
        }
        *woke = false;
    }

    /// Addresses worth trying, best first.
    fn candidates(&self, pairing: bool) -> Vec<SocketAddr> {
        if let Some(a) = self.inner.fixed {
            return vec![a];
        }
        let want_fp = self.phone().map(|p| p.id());
        let mut out: Vec<SocketAddr> = Vec::new();
        let mut push = |a: SocketAddr| {
            if !out.contains(&a) {
                out.push(a)
            }
        };
        self.inner.vpn.store(net::vpn_active(), Ordering::Relaxed);
        // 1. Discovery answers (gives the port and confirms the identity).
        for f in net::discover(self.inner.disc_port, Duration::from_millis(700)) {
            let ok = if pairing { f.info.pairing } else { Some(&f.info.fp) == want_fp.as_ref() };
            if ok {
                push(SocketAddr::new(f.ip, f.info.port));
            }
        }
        if !pairing {
            // 2. Where we last saw it.
            if let Some(ip) = self.phone().and_then(|p| p.last_addr.parse::<IpAddr>().ok()) {
                push(SocketAddr::new(ip, TCP_PORT));
            }
        }
        // 3. The default gateway: on a phone hotspot, that is the phone.
        for g in net::gateways() {
            push(SocketAddr::new(g, TCP_PORT));
        }
        out
    }

    fn run(&self) {
        // Announce the initial state so the UI never waits for a change.
        (self.inner.sink)(Event::State(self.state()));
        let mut backoff = Duration::from_secs(1);
        while !self.inner.stopped.load(Ordering::SeqCst) {
            let Some(phone) = self.phone() else {
                self.set_state(ConnState::Unpaired);
                self.sleep(Duration::from_secs(3600));
                continue;
            };
            self.inner.vpn.store(net::vpn_active(), Ordering::Relaxed);
            self.set_state(ConnState::Searching);
            let mut connected = false;
            for addr in self.candidates(false) {
                if self.inner.stopped.load(Ordering::SeqCst) || self.phone().map(|p| p.public) != Some(phone.public) {
                    break;
                }
                let Ok(stream) = net::connect(&addr, Duration::from_secs(2)) else { continue };
                tune_tcp(&stream);
                match self.session(stream, &phone, addr) {
                    Ok(()) => connected = true,
                    Err(SessionEnd::NeverStarted) => continue,
                    Err(SessionEnd::Dropped) => connected = true,
                }
                break;
            }
            if self.inner.stopped.load(Ordering::SeqCst) {
                break;
            }
            if connected {
                backoff = Duration::from_secs(1);
                self.set_state(ConnState::Searching);
            } else {
                backoff = (backoff * 2).min(Duration::from_secs(8));
            }
            self.sleep(backoff);
        }
    }

    fn session(&self, stream: TcpStream, phone: &Peer, addr: SocketAddr) -> Result<(), SessionEnd> {
        let live = stream.try_clone().map_err(|_| SessionEnd::NeverStarted)?;
        let (mut reader, mut writer) =
            hamgam_proto::secure::connect_session(stream, &self.inner.me, &phone.public).map_err(|_| SessionEnd::NeverStarted)?;
        *self.inner.live.lock().unwrap() = Some(live);

        // Remember the address for a fast reconnect next time.
        if phone.last_addr != addr.ip().to_string() {
            let mut p = phone.clone();
            p.last_addr = addr.ip().to_string();
            let _ = Peers { peers: vec![p.clone()] }.save(&self.inner.dir.join("phone.json"));
            if let Some(cur) = self.inner.phone.lock().unwrap().as_mut() {
                if cur.public == p.public {
                    cur.last_addr = p.last_addr;
                }
            }
        }

        let _ = writer.send(&Msg::Hello(Hello {
            ver: hamgam_proto::PROTO_VERSION,
            app: APP_VERSION.into(),
            name: self.inner.name.clone(),
            caps: vec![hamgam_proto::caps::NOTIFICATIONS.into(), hamgam_proto::caps::SMS.into()],
        }));

        let (tx, rx) = channel::<Msg>();
        *self.inner.tx.lock().unwrap() = Some(tx.clone());

        // Writer + pinger in one thread: wakes only to send or every PING_EVERY.
        let w = std::thread::spawn(move || {
            let mut n = 0u64;
            let mut next_ping = Instant::now() + PING_EVERY;
            loop {
                let wait = next_ping.saturating_duration_since(Instant::now());
                match rx.recv_timeout(wait) {
                    Ok(m) => {
                        let bye = matches!(m, Msg::Bye { .. });
                        if writer.send(&m).is_err() || bye {
                            break;
                        }
                    }
                    Err(RecvTimeoutError::Timeout) => {
                        n += 1;
                        if writer.send(&Msg::Ping { id: n }).is_err() {
                            break;
                        }
                        next_ping = Instant::now() + PING_EVERY;
                    }
                    Err(RecvTimeoutError::Disconnected) => break,
                }
            }
            writer.shutdown();
        });

        reader.set_timeout(Some(DEAD_AFTER));
        let mut phone_name = phone.name.clone();
        let mut started = false;
        loop {
            let m = match reader.recv() {
                Ok(m) => m,
                Err(_) => break,
            };
            match m {
                Msg::Hello(h) => {
                    phone_name = if h.name.is_empty() { phone_name } else { h.name.clone() };
                    started = true;
                    self.set_state(ConnState::Connected { phone: phone_name.clone(), addr: addr.ip().to_string() });
                    self.inner.asked.lock().unwrap().clear();
                    let has_sims = h.caps.iter().any(|c| c == hamgam_proto::caps::SIMS);
                    let has_contacts = h.caps.iter().any(|c| c == hamgam_proto::caps::CONTACTS);
                    let has_volume = h.has(hamgam_proto::caps::VOLUME);
                    *self.inner.caps.lock().unwrap() = h.caps.clone();
                    (self.inner.sink)(Event::Hello(h));
                    if !has_volume && self.inner.volume.lock().unwrap().take().is_some() {
                        (self.inner.sink)(Event::Volume(None));
                    }
                    let since = now_ms() - SMS_SYNC_DAYS * 86_400_000;
                    let _ = tx.send(Msg::SmsSyncReq { since, limit: SMS_SYNC_LIMIT });
                    if has_sims {
                        let _ = tx.send(Msg::SimsReq {});
                    }
                    if has_contacts {
                        let _ = tx.send(Msg::ContactsReq {});
                    }
                }
                Msg::Notif(n) => {
                    self.want_icon(&n, &tx);
                    (self.inner.sink)(Event::Notif(n));
                }
                Msg::NotifRemoved { key } => (self.inner.sink)(Event::NotifRemoved(key)),
                Msg::NotifSnapshot { items } => {
                    for n in &items {
                        self.want_icon(n, &tx);
                    }
                    (self.inner.sink)(Event::NotifSnapshot(items));
                }
                Msg::SmsNew(s) => (self.inner.sink)(Event::Sms(s)),
                Msg::SmsSync { items } => (self.inner.sink)(Event::SmsSync(items)),
                Msg::Icon { id, png } => {
                    use base64::Engine;
                    if let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(png) {
                        if bytes.starts_with(b"\x89PNG") {
                            let _ = std::fs::write(self.icon_path(&id), &bytes);
                            (self.inner.sink)(Event::Icon { id, png: bytes });
                        }
                    }
                }
                Msg::Battery { level, charging } => (self.inner.sink)(Event::Battery { level, charging }),
                Msg::Volume(v) => {
                    *self.inner.volume.lock().unwrap() = Some(v.clone());
                    (self.inner.sink)(Event::Volume(Some(v)));
                }
                Msg::Sims { items, default } => (self.inner.sink)(Event::Sims { items, default }),
                Msg::Contacts { items } => (self.inner.sink)(Event::Contacts(items)),
                Msg::Result { req, ok, err } => (self.inner.sink)(Event::Result { req, ok, err }),
                Msg::Ping { id } => {
                    let _ = tx.send(Msg::Pong { id });
                }
                Msg::Bye { reason } => {
                    if reason == "unpaired" {
                        // The phone removed us: forget it so we stop knocking.
                        *self.inner.phone.lock().unwrap() = None;
                        let _ = std::fs::remove_file(self.inner.dir.join("phone.json"));
                    }
                    break;
                }
                _ => {}
            }
        }
        *self.inner.tx.lock().unwrap() = None;
        self.inner.caps.lock().unwrap().clear();
        if self.inner.volume.lock().unwrap().take().is_some() {
            (self.inner.sink)(Event::Volume(None));
        }
        drop(tx);
        self.cut_live();
        let _ = w.join();
        if started {
            Ok(())
        } else {
            Err(SessionEnd::Dropped)
        }
    }

    fn want_icon(&self, n: &Notification, tx: &Sender<Msg>) {
        let mut ids: Vec<&str> = vec![&n.icon, &n.large, &n.picture];
        if let Some(m) = &n.media {
            ids.push(&m.art);
        }
        for a in &n.actions {
            ids.push(&a.icon);
        }
        let mut asked = self.inner.asked.lock().unwrap();
        for id in ids {
            if id.is_empty() || asked.contains(id) || self.icon_path(id).exists() {
                continue;
            }
            // Ask once per session; images are immutable per id.
            if asked.len() > 2000 {
                asked.clear();
            }
            asked.insert(id.to_string());
            let _ = tx.send(Msg::IconReq { id: id.to_string() });
        }
    }
}

enum SessionEnd {
    NeverStarted,
    Dropped,
}

/// File-system-safe name for an icon id.
pub fn safe_name(id: &str) -> String {
    id.chars().map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '-' { c } else { '_' }).collect()
}

#[cfg(test)]
mod tests {
    use super::safe_name;

    #[test]
    fn safe_name_keeps_allowed_characters() {
        assert_eq!(safe_name("com.app-1_x"), "com.app-1_x");
    }

    #[test]
    fn safe_name_replaces_path_separators() {
        let n = safe_name("../etc/passwd");
        assert!(!n.contains('/'));
        assert_eq!(n, ".._etc_passwd");
    }

    #[test]
    fn safe_name_replaces_each_non_ascii_char() {
        assert_eq!(safe_name("a b\\c:é"), "a_b_c__");
    }
}
