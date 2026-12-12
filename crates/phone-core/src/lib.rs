//! Phone core. Owns the LAN server, pairing, the cache of posted
//! notifications and fan-out to connected laptops. Platform work (sending an
//! SMS, firing a RemoteInput) goes back to Android through [`Platform`].
//!
//! Power: every thread blocks in the kernel (accept, recv, channel recv).
//! Nothing polls; the CPU only wakes for a real event or a laptop packet.

#[cfg(target_os = "android")]
mod android;
mod log;

use hamgam_proto::discovery::{self, Announce};
use hamgam_proto::identity::{fingerprint, Identity, Peer, Peers};
use hamgam_proto::msg::{Hello, Msg, Notification, Sms, Volume};
use hamgam_proto::secure::{accept_session, SecureReader, SecureWriter};
use hamgam_proto::{caps, now_ms, pairing, tune_tcp, PREFACE_PAIR, PREFACE_SESSION, PROTO_VERSION};
use std::collections::HashMap;
use std::io::Read;
use std::net::{SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub use hamgam_proto;

pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
/// How long a pairing code stays valid.
pub const PAIRING_TTL: Duration = Duration::from_secs(180);
/// Close a session that has been silent this long (laptop pings every 4 min).
pub const IDLE_TIMEOUT: Duration = Duration::from_secs(11 * 60);
const MAX_PEERS: usize = 5;
const MAX_NOTIFS: usize = 300;

/// What the core needs from Android.
pub trait Platform: Send + Sync + 'static {
    fn send_sms(&self, addr: &str, body: &str) -> Result<(), String>;
    fn reply_notification(&self, key: &str, text: &str) -> Result<(), String>;
    fn notification_action(&self, key: &str, idx: u32) -> Result<(), String>;
    fn dismiss_notification(&self, key: &str);
    fn query_sms(&self, since: i64, limit: u32) -> Vec<Sms>;
    /// PNG bytes for an icon id (usually a package name).
    fn app_icon(&self, id: &str) -> Option<Vec<u8>>;
    /// Media transport command for the notification's MediaSession.
    fn media(&self, _key: &str, _cmd: &str, _pos: i64) -> Result<(), String> {
        Err("unsupported".into())
    }
    /// Send through a given SIM (subscription id, 0 = default).
    fn send_sms_on(&self, addr: &str, body: &str, _sim: i32) -> Result<(), String> {
        self.send_sms(addr, body)
    }
    /// Active SIMs and the default SMS subscription id.
    fn sims(&self) -> (Vec<hamgam_proto::msg::Sim>, i32) {
        (Vec::new(), 0)
    }
    fn contacts(&self) -> Vec<hamgam_proto::msg::Contact> {
        Vec::new()
    }
    /// Current volume state, or None when this platform cannot report it
    /// (then the "volume" cap is not announced).
    fn volume(&self) -> Option<Volume> {
        None
    }
    /// Change a stream's level/mute (`stream` non-empty) or the ringer mode.
    fn set_volume(&self, _stream: &str, _level: Option<i32>, _mute: Option<bool>, _ringer: Option<&str>) -> Result<(), String> {
        Err("unsupported".into())
    }
    /// Best effort: mark a sender's SMS read on the phone (provider and/or
    /// the SMS app's own "mark as read" notification action).
    fn sms_mark_read(&self, _addr: &str, _name: &str) -> Result<(), String> {
        Err("unsupported".into())
    }
    /// Called whenever [`Core::status_json`] would change, to refresh the phone UI.
    fn state_changed(&self);
}

struct Session {
    id: u64,
    peer: [u8; 32],
    tx: Sender<Msg>,
    /// Used to unblock the reader when this session is replaced or stopped.
    closer: Arc<Mutex<Option<TcpStream>>>,
}

struct Pairing {
    code: String,
    until: Instant,
}

struct Inner {
    dir: PathBuf,
    name: Mutex<String>,
    me: Identity,
    peers: Mutex<Peers>,
    pairing: Mutex<Option<Pairing>>,
    sessions: Mutex<Vec<Session>>,
    notifs: Mutex<HashMap<String, Notification>>,
    battery: Mutex<Option<(u8, bool)>>,
    /// Last volume state sent, to drop duplicate change events.
    volume: Mutex<Option<Volume>>,
    platform: Box<dyn Platform>,
    stopped: AtomicBool,
    next_session: AtomicU64,
    port: u16,
    disc_port: u16,
    last_error: Mutex<String>,
}

#[derive(Clone)]
pub struct Core {
    inner: Arc<Inner>,
}

impl Core {
    /// Bind the server and discovery sockets and start their threads.
    /// `port` 0 picks a free port (tests); Android passes [`hamgam_proto::TCP_PORT`].
    pub fn start(dir: PathBuf, name: String, platform: Box<dyn Platform>, port: u16, disc_port: u16) -> std::io::Result<Core> {
        std::fs::create_dir_all(&dir)?;
        let me = Identity::load_or_create(&dir.join("identity.json"))?;
        let peers = Peers::load(&dir.join("peers.json"));
        let listener = bind_tcp(port)?;
        let port = listener.local_addr()?.port();
        let inner = Arc::new(Inner {
            dir,
            name: Mutex::new(name),
            me,
            peers: Mutex::new(peers),
            pairing: Mutex::new(None),
            sessions: Mutex::new(Vec::new()),
            notifs: Mutex::new(HashMap::new()),
            battery: Mutex::new(None),
            volume: Mutex::new(None),
            platform,
            stopped: AtomicBool::new(false),
            next_session: AtomicU64::new(1),
            port,
            disc_port,
            last_error: Mutex::new(String::new()),
        });
        let core = Core { inner };

        let c = core.clone();
        std::thread::Builder::new()
            .name("hg-accept".into())
            .spawn(move || c.accept_loop(listener))?;

        match bind_udp(disc_port) {
            Ok(udp) => {
                let c = core.clone();
                std::thread::Builder::new().name("hg-disc".into()).spawn(move || {
                    let c2 = c.clone();
                    discovery::serve(&udp, || c.announce(), || c2.inner.stopped.load(Ordering::Relaxed));
                })?;
            }
            Err(e) => {
                // Discovery is a convenience; the laptop also tries the gateway directly.
                log::warn(&format!("discovery bind failed: {e}"));
            }
        }
        log::info(&format!("core started on :{port}, id {}", fingerprint(&core.inner.me.public)));
        Ok(core)
    }

    pub fn port(&self) -> u16 {
        self.inner.port
    }

    pub fn fingerprint(&self) -> String {
        fingerprint(&self.inner.me.public)
    }

    pub fn public_key(&self) -> [u8; 32] {
        self.inner.me.public
    }

    pub fn set_name(&self, name: String) {
        *self.inner.name.lock().unwrap() = name;
    }

    fn announce(&self) -> Announce {
        Announce {
            name: self.inner.name.lock().unwrap().clone(),
            port: self.inner.port,
            fp: self.fingerprint(),
            pairing: self.pairing_code().is_some(),
            ver: PROTO_VERSION,
        }
    }

    // ---------------- events from Android ----------------

    pub fn post_notification(&self, n: Notification) {
        {
            let mut m = self.inner.notifs.lock().unwrap();
            m.insert(n.key.clone(), n.clone());
            if m.len() > MAX_NOTIFS {
                if let Some(oldest) = m.values().min_by_key(|n| n.time).map(|n| n.key.clone()) {
                    m.remove(&oldest);
                }
            }
        }
        self.broadcast(Msg::Notif(n));
    }

    pub fn remove_notification(&self, key: &str) {
        let had = self.inner.notifs.lock().unwrap().remove(key).is_some();
        if had {
            self.broadcast(Msg::NotifRemoved { key: key.to_string() });
        }
    }

    /// Replace the whole cache (e.g. after the listener reconnects).
    pub fn reset_notifications(&self, items: Vec<Notification>) {
        {
            let mut m = self.inner.notifs.lock().unwrap();
            m.clear();
            for n in &items {
                m.insert(n.key.clone(), n.clone());
            }
        }
        self.broadcast(Msg::NotifSnapshot { items: self.snapshot() });
    }

    pub fn sms_received(&self, sms: Sms) {
        self.broadcast(Msg::SmsNew(sms));
    }

    pub fn battery(&self, level: u8, charging: bool) {
        let changed = {
            let mut b = self.inner.battery.lock().unwrap();
            let changed = *b != Some((level, charging));
            *b = Some((level, charging));
            changed
        };
        if changed {
            self.broadcast(Msg::Battery { level, charging });
        }
    }

    /// Volume or ringer changed on the phone (Android debounces it).
    /// Sent only when it differs from what laptops last got.
    pub fn volume_changed(&self, v: Volume) {
        let changed = {
            let mut cur = self.inner.volume.lock().unwrap();
            let changed = cur.as_ref() != Some(&v);
            *cur = Some(v.clone());
            changed
        };
        if changed {
            self.broadcast(Msg::Volume(v));
        }
    }

    // ---------------- pairing ----------------

    /// Enter pairing mode and return the 6-digit code to show.
    pub fn start_pairing(&self) -> String {
        let code = pairing::new_code();
        *self.inner.pairing.lock().unwrap() = Some(Pairing { code: code.clone(), until: Instant::now() + PAIRING_TTL });
        self.inner.platform.state_changed();
        code
    }

    pub fn cancel_pairing(&self) {
        *self.inner.pairing.lock().unwrap() = None;
        self.inner.platform.state_changed();
    }

    fn pairing_code(&self) -> Option<String> {
        let mut p = self.inner.pairing.lock().unwrap();
        match &*p {
            Some(x) if x.until > Instant::now() => Some(x.code.clone()),
            Some(_) => {
                *p = None;
                None
            }
            None => None,
        }
    }

    pub fn unpair(&self, id: &str) -> bool {
        let removed_key = {
            let mut peers = self.inner.peers.lock().unwrap();
            let key = peers.peers.iter().find(|p| p.id() == id).map(|p| p.public);
            if peers.remove(id) {
                let _ = peers.save(&self.inner.dir.join("peers.json"));
            }
            key
        };
        if let Some(k) = removed_key {
            self.close_sessions_of(&k, Some(Msg::Bye { reason: "unpaired".into() }));
            self.inner.platform.state_changed();
            true
        } else {
            false
        }
    }

    // ---------------- status ----------------

    pub fn connected_count(&self) -> usize {
        self.inner.sessions.lock().unwrap().len()
    }

    /// JSON for the phone UI and the foreground notification.
    pub fn status_json(&self) -> String {
        let connected: Vec<[u8; 32]> = self.inner.sessions.lock().unwrap().iter().map(|s| s.peer).collect();
        let peers = self.inner.peers.lock().unwrap().clone();
        let pairing = {
            let p = self.inner.pairing.lock().unwrap();
            p.as_ref().filter(|x| x.until > Instant::now()).map(|x| {
                serde_json::json!({ "code": x.code, "left": x.until.saturating_duration_since(Instant::now()).as_secs() })
            })
        };
        serde_json::json!({
            "version": APP_VERSION,
            "name": *self.inner.name.lock().unwrap(),
            "fp": self.fingerprint(),
            "port": self.inner.port,
            "pairing": pairing,
            "peers": peers.peers.iter().map(|p| serde_json::json!({
                "id": p.id(), "name": p.name, "paired_at": p.paired_at,
                "connected": connected.contains(&p.public),
            })).collect::<Vec<_>>(),
            "notifications": self.inner.notifs.lock().unwrap().len(),
            "error": *self.inner.last_error.lock().unwrap(),
        })
        .to_string()
    }

    pub fn stop(&self) {
        if self.inner.stopped.swap(true, Ordering::SeqCst) {
            return;
        }
        let ids: Vec<[u8; 32]> = self.inner.sessions.lock().unwrap().iter().map(|s| s.peer).collect();
        for p in ids {
            self.close_sessions_of(&p, Some(Msg::Bye { reason: "stopped".into() }));
        }
        // Unblock accept() and recv_from() by poking our own sockets.
        let _ = TcpStream::connect_timeout(&SocketAddr::from(([127, 0, 0, 1], self.inner.port)), Duration::from_millis(300));
        if let Ok(s) = UdpSocket::bind(("127.0.0.1", 0)) {
            let _ = s.send_to(b"x", ("127.0.0.1", self.inner.disc_port));
        }
    }

    // ---------------- networking ----------------

    fn snapshot(&self) -> Vec<Notification> {
        let mut v: Vec<Notification> = self.inner.notifs.lock().unwrap().values().cloned().collect();
        v.sort_by_key(|n| n.time);
        v
    }

    fn broadcast(&self, m: Msg) {
        let sessions = self.inner.sessions.lock().unwrap();
        for s in sessions.iter() {
            let _ = s.tx.send(m.clone());
        }
    }

    fn close_sessions_of(&self, peer: &[u8; 32], bye: Option<Msg>) {
        let gone: Vec<Session> = {
            let mut s = self.inner.sessions.lock().unwrap();
            let (gone, keep): (Vec<_>, Vec<_>) = s.drain(..).partition(|x| &x.peer == peer);
            *s = keep;
            gone
        };
        for s in gone {
            if let Some(b) = &bye {
                let _ = s.tx.send(b.clone());
            }
            // Give the writer a moment to flush the Bye, then cut the socket.
            let closer = s.closer.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(200));
                if let Some(st) = closer.lock().unwrap().take() {
                    let _ = st.shutdown(std::net::Shutdown::Both);
                }
            });
        }
    }

    fn accept_loop(&self, listener: TcpListener) {
        loop {
            match listener.accept() {
                Ok((stream, from)) => {
                    if self.inner.stopped.load(Ordering::Relaxed) {
                        return;
                    }
                    let c = self.clone();
                    let _ = std::thread::Builder::new().name("hg-conn".into()).spawn(move || {
                        if let Err(e) = c.handle(stream) {
                            log::info(&format!("connection from {from} ended: {e}"));
                        }
                    });
                }
                Err(e) => {
                    if self.inner.stopped.load(Ordering::Relaxed) {
                        return;
                    }
                    log::warn(&format!("accept: {e}"));
                    std::thread::sleep(Duration::from_millis(500));
                }
            }
        }
    }

    fn handle(&self, mut stream: TcpStream) -> hamgam_proto::Result<()> {
        tune_tcp(&stream);
        stream.set_read_timeout(Some(Duration::from_secs(10)))?;
        let mut pre = [0u8; 5];
        stream.read_exact(&mut pre)?;
        if &pre == PREFACE_PAIR {
            return self.handle_pair(stream);
        }
        if &pre != PREFACE_SESSION {
            return Err(hamgam_proto::Error::Protocol("bad preface"));
        }
        let me = self.inner.me.clone();
        let (reader, writer, peer) = {
            let peers = self.inner.peers.lock().unwrap().clone();
            accept_session(stream.try_clone()?, &me, |k| peers.find(k).is_some())?
        };
        self.run_session(reader, writer, peer, stream)
    }

    fn handle_pair(&self, stream: TcpStream) -> hamgam_proto::Result<()> {
        let code = self.pairing_code();
        let name = self.inner.name.lock().unwrap().clone();
        let had_code = code.is_some();
        // One attempt per code: whatever happens, the code is used up.
        if had_code {
            *self.inner.pairing.lock().unwrap() = None;
        }
        let res = pairing::pair_responder(stream, &self.inner.me, &name, code.as_deref());
        match res {
            Ok(p) => {
                {
                    let mut peers = self.inner.peers.lock().unwrap();
                    peers.upsert(Peer { name: p.name.clone(), public: p.public, paired_at: now_ms(), last_addr: String::new() }, MAX_PEERS);
                    peers.save(&self.inner.dir.join("peers.json"))?;
                }
                self.inner.last_error.lock().unwrap().clear();
                log::info(&format!("paired with {}", p.name));
                self.inner.platform.state_changed();
                Ok(())
            }
            Err(e) => {
                if had_code {
                    *self.inner.last_error.lock().unwrap() = "pair_failed".into();
                    self.inner.platform.state_changed();
                }
                Err(e)
            }
        }
    }

    fn run_session(&self, mut reader: SecureReader, mut writer: SecureWriter, peer: [u8; 32], stream: TcpStream) -> hamgam_proto::Result<()> {
        // Only one live session per laptop: drop the stale one.
        self.close_sessions_of(&peer, None);

        let (tx, rx) = channel::<Msg>();
        let sid = self.inner.next_session.fetch_add(1, Ordering::Relaxed);
        let closer = Arc::new(Mutex::new(Some(stream)));

        // Read the volume before taking any lock (it calls into Android).
        let volume = self.inner.platform.volume();
        let mut cap_list = vec![caps::NOTIFICATIONS, caps::NOTIF_REPLY, caps::NOTIF_DISMISS, caps::NOTIF_ACTIONS, caps::SMS, caps::SMS_SEND, caps::ICONS, caps::BATTERY, caps::MEDIA, caps::RICH, caps::SIMS, caps::CONTACTS, caps::SMS_READ];
        if volume.is_some() {
            cap_list.push(caps::VOLUME);
        }
        // Greeting goes first, before the session is visible to broadcast().
        writer.send(&Msg::Hello(Hello {
            ver: PROTO_VERSION,
            app: APP_VERSION.into(),
            name: self.inner.name.lock().unwrap().clone(),
            caps: cap_list.iter().map(|s| s.to_string()).collect(),
        }))?;
        {
            let mut sessions = self.inner.sessions.lock().unwrap();
            writer.send(&Msg::NotifSnapshot { items: self.snapshot() })?;
            if let Some((level, charging)) = *self.inner.battery.lock().unwrap() {
                writer.send(&Msg::Battery { level, charging })?;
            }
            if let Some(v) = volume {
                *self.inner.volume.lock().unwrap() = Some(v.clone());
                writer.send(&Msg::Volume(v))?;
            }
            sessions.push(Session { id: sid, peer, tx: tx.clone(), closer: closer.clone() });
        }
        self.inner.platform.state_changed();

        let wcloser = closer.clone();
        let writer_thread = std::thread::Builder::new().name("hg-write".into()).spawn(move || {
            while let Ok(m) = rx.recv() {
                let bye = matches!(m, Msg::Bye { .. });
                if writer.send(&m).is_err() || bye {
                    break;
                }
            }
            if let Some(s) = wcloser.lock().unwrap().take() {
                let _ = s.shutdown(std::net::Shutdown::Both);
            }
        })?;

        reader.set_timeout(Some(IDLE_TIMEOUT));
        let result = loop {
            let m = match reader.recv() {
                Ok(m) => m,
                Err(e) => break Err(e),
            };
            if let Err(e) = self.on_message(m, &tx) {
                break Err(e);
            }
        };

        // Teardown.
        self.inner.sessions.lock().unwrap().retain(|s| s.id != sid);
        drop(tx);
        if let Some(s) = closer.lock().unwrap().take() {
            let _ = s.shutdown(std::net::Shutdown::Both);
        }
        let _ = writer_thread.join();
        self.inner.platform.state_changed();
        match result {
            Err(hamgam_proto::Error::Protocol("bye")) => Ok(()),
            r => r,
        }
    }

    fn on_message(&self, m: Msg, tx: &Sender<Msg>) -> hamgam_proto::Result<()> {
        let p = &self.inner.platform;
        let reply = |req: u64, r: Result<(), String>| {
            let (ok, err) = match r {
                Ok(()) => (true, String::new()),
                Err(e) => (false, e),
            };
            let _ = tx.send(Msg::Result { req, ok, err });
        };
        match m {
            Msg::Ping { id } => {
                let _ = tx.send(Msg::Pong { id });
            }
            Msg::Hello(h) => log::info(&format!("laptop {} v{} connected", h.name, h.app)),
            Msg::Bye { .. } => return Err(hamgam_proto::Error::Protocol("bye")),
            Msg::NotifReply { req, key, text } => reply(req, p.reply_notification(&key, &text)),
            Msg::NotifAction { req, key, idx } => reply(req, p.notification_action(&key, idx)),
            Msg::NotifDismiss { key } => p.dismiss_notification(&key),
            Msg::MediaCmd { req, key, cmd, pos } => reply(req, p.media(&key, &cmd, pos)),
            Msg::SmsSend { req, addr, body, sim } => {
                if addr.trim().is_empty() || body.is_empty() {
                    reply(req, Err("empty".into()));
                } else {
                    reply(req, p.send_sms_on(&addr, &body, sim));
                }
            }
            Msg::SmsRead { req, addr, name } => {
                if addr.trim().is_empty() {
                    reply(req, Err("empty".into()));
                } else {
                    reply(req, p.sms_mark_read(&addr, &name));
                }
            }
            Msg::VolumeReq {} => {
                if let Some(v) = p.volume() {
                    *self.inner.volume.lock().unwrap() = Some(v.clone());
                    let _ = tx.send(Msg::Volume(v));
                }
            }
            Msg::VolumeSet { req, stream, level, mute, ringer } => {
                let r = if stream.is_empty() && ringer.is_none() {
                    Err("empty".into())
                } else {
                    p.set_volume(&stream, level, mute, ringer.as_deref())
                };
                reply(req, r);
                // Always answer with the real state, so an optimistic UI
                // snaps back after a refused or clamped change. Other laptops
                // get it too when it changed; the observer's echo is deduped.
                if let Some(v) = p.volume() {
                    let changed = {
                        let mut cur = self.inner.volume.lock().unwrap();
                        let changed = cur.as_ref() != Some(&v);
                        *cur = Some(v.clone());
                        changed
                    };
                    if changed {
                        self.broadcast(Msg::Volume(v));
                    } else {
                        let _ = tx.send(Msg::Volume(v));
                    }
                }
            }
            Msg::SimsReq {} => {
                let (items, default) = p.sims();
                let _ = tx.send(Msg::Sims { items, default });
            }
            Msg::ContactsReq {} => {
                let items = p.contacts();
                let _ = tx.send(Msg::Contacts { items });
            }
            Msg::SmsSyncReq { since, limit } => {
                let items = p.query_sms(since, limit.min(2000));
                let _ = tx.send(Msg::SmsSync { items });
            }
            Msg::IconReq { id } => {
                if let Some(png) = p.app_icon(&id) {
                    use base64::Engine;
                    let png = base64::engine::general_purpose::STANDARD.encode(png);
                    let _ = tx.send(Msg::Icon { id, png });
                }
            }
            // Phone-originated kinds or unknown features: ignore.
            _ => {}
        }
        Ok(())
    }
}

fn bind_tcp(port: u16) -> std::io::Result<TcpListener> {
    use socket2::{Domain, Protocol, Socket, Type};
    let s = Socket::new(Domain::IPV4, Type::STREAM, Some(Protocol::TCP))?;
    s.set_reuse_address(true)?;
    s.bind(&SocketAddr::from(([0, 0, 0, 0], port)).into())?;
    s.listen(8)?;
    Ok(s.into())
}

fn bind_udp(port: u16) -> std::io::Result<UdpSocket> {
    use socket2::{Domain, Protocol, Socket, Type};
    let s = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
    s.set_reuse_address(true)?;
    s.set_broadcast(true)?;
    s.bind(&SocketAddr::from(([0, 0, 0, 0], port)).into())?;
    Ok(s.into())
}
