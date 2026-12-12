//! UI-independent state of the Windows app: SMS threads, notifications,
//! unread counts, pending sends and settings. Pure Rust, unit-tested on any OS.

use hamgam_client::ConnState;
use hamgam_proto::msg::{normalize_addr, Contact, Notification, Sim, Sms, Volume};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::Path;

pub const MAX_PER_THREAD: usize = 600;
/// Two copies of one SMS (radio broadcast vs provider row) are this close in time.
const SAME_MSG_WINDOW_MS: i64 = 3 * 60_000;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Settings {
    pub toasts: bool,
    /// Also toast low-importance (silent) notifications.
    pub toast_silent: bool,
    pub autostart: bool,
    /// "system" | "dark" | "light"
    pub theme: String,
    /// "popup" = Hamgam's own animated popup window; "windows" = native toast.
    pub alert_style: String,
    /// Seconds the popup stays up when not hovered.
    pub popup_secs: u32,
    /// Sidebar pinned open (else it expands on hover).
    pub sidebar_pinned: bool,
    /// Per-app preferences, by package name.
    pub apps: HashMap<String, AppPref>,
    /// Notification key -> laptop time (ms) until which it is snoozed.
    pub snoozed: HashMap<String, i64>,
    /// Keys the user pinned to the top.
    pub pinned: Vec<String>,
    /// Play the alert sound.
    pub sound: bool,
    /// UI animations ("full" | "reduced").
    pub motion: String,
    /// SIM for new messages: 0 = phone's default, -1 = ask every time,
    /// else a subscription id.
    pub sim: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct AppPref {
    /// No toast/popup for this app (still listed).
    pub mute: bool,
    /// Not listed and no alerts at all.
    pub hide: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            toasts: true,
            toast_silent: false,
            autostart: true,
            theme: "system".into(),
            alert_style: "popup".into(),
            popup_secs: 7,
            sidebar_pinned: false,
            apps: HashMap::new(),
            snoozed: HashMap::new(),
            pinned: Vec::new(),
            sound: true,
            motion: "full".into(),
            sim: 0,
        }
    }
}

impl Settings {
    /// Should a notification from `pkg` with `key` alert right now?
    pub fn alerts_for(&self, pkg: &str, key: &str, now: i64) -> bool {
        let p = self.apps.get(pkg);
        if p.map(|p| p.mute || p.hide).unwrap_or(false) {
            return false;
        }
        !self.snoozed.get(key).map(|&t| t > now).unwrap_or(false)
    }
}

impl Settings {
    pub fn load(path: &Path) -> Settings {
        std::fs::read(path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }
    pub fn save(&self, path: &Path) {
        let _ = hamgam_proto::identity::write_atomic(path, &serde_json::to_vec_pretty(self).unwrap());
    }
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Bubble {
    /// Provider id, 0 for not-yet-synced.
    pub id: i64,
    /// Local id for messages typed on the laptop, 0 otherwise.
    pub local: u64,
    pub body: String,
    pub time: i64,
    pub out: bool,
    /// "ok" | "sending" | "failed"
    pub state: &'static str,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub err: String,
    /// SIM subscription id it went through, 0 = unknown/default.
    #[serde(skip_serializing_if = "is_zero")]
    pub sim: i32,
}

fn is_zero(v: &i32) -> bool {
    *v == 0
}

#[derive(Debug, Clone, Serialize)]
pub struct Thread {
    pub key: String,
    pub addr: String,
    pub name: String,
    pub unread: u32,
    pub msgs: Vec<Bubble>,
}

impl Thread {
    pub fn last_time(&self) -> i64 {
        self.msgs.last().map(|m| m.time).unwrap_or(0)
    }
}

#[derive(Default)]
pub struct Model {
    pub conn: Option<ConnState>,
    pub battery: Option<(u8, bool)>,
    pub notifs: HashMap<String, Notification>,
    pub unseen: std::collections::HashSet<String>,
    pub threads: HashMap<String, Thread>,
    /// req id -> (thread key, local id)
    pending_sms: HashMap<u64, (String, u64)>,
    /// req id -> notification key
    pub pending_reply: HashMap<u64, String>,
    next_local: u64,
    /// Thread or notification key the window currently shows (no unread bump).
    pub open: Option<String>,
    pub synced: bool,
    pub sims: Vec<Sim>,
    /// Phone's default SMS subscription id.
    pub sim_default: i32,
    pub contacts: Vec<Contact>,
    /// Phone volume state; None = phone can't (old APK) or offline.
    pub volume: Option<Volume>,
    /// Requests whose failure the UI should not hear about (best-effort
    /// mark-read on the phone).
    pub pending_quiet: std::collections::HashSet<u64>,
    /// VolumeSet requests in flight (a failure is reported as kind "volume").
    pub pending_volume: std::collections::HashSet<u64>,
}

/// What the app should do after a model change.
#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    /// Show a toast for this notification.
    ToastNotif(String),
    /// Show a toast for a new incoming SMS in this thread.
    ToastSms(String),
}

impl Model {
    pub fn new() -> Model {
        Model { next_local: 1, ..Default::default() }
    }

    // ---------- notifications ----------

    /// Returns true when it is new or its text changed (worth a toast).
    pub fn upsert_notif(&mut self, n: Notification) -> bool {
        let fresh = match self.notifs.get(&n.key) {
            None => true,
            Some(old) => old.text != n.text || old.title != n.title || old.messages.len() != n.messages.len(),
        } && !n.quiet
            && !n.ongoing
            && n.style != "media"
            && n.style != "progress";
        if fresh && self.open.as_deref() != Some(n.key.as_str()) {
            self.unseen.insert(n.key.clone());
        }
        self.notifs.insert(n.key.clone(), n);
        fresh
    }

    pub fn remove_notif(&mut self, key: &str) -> bool {
        self.unseen.remove(key);
        self.notifs.remove(key).is_some()
    }

    pub fn replace_notifs(&mut self, items: Vec<Notification>) {
        let old = std::mem::take(&mut self.notifs);
        self.unseen.retain(|k| items.iter().any(|n| &n.key == k));
        for n in items {
            if !old.contains_key(&n.key) {
                self.unseen.insert(n.key.clone());
            }
            self.notifs.insert(n.key.clone(), n);
        }
    }

    // ---------- sms ----------

    fn thread_mut(&mut self, addr: &str, name: &str) -> &mut Thread {
        let key = normalize_addr(addr);
        let t = self.threads.entry(key.clone()).or_insert_with(|| Thread { key, addr: addr.to_string(), name: String::new(), unread: 0, msgs: Vec::new() });
        if !name.is_empty() {
            t.name = name.to_string();
        }
        // Prefer the international form for display/sending.
        if addr.starts_with('+') && !t.addr.starts_with('+') {
            t.addr = addr.to_string();
        }
        t
    }

    /// Merge one SMS. Returns the thread key and whether it was new.
    fn merge_sms(&mut self, s: &Sms) -> (String, bool) {
        let t = self.thread_mut(&s.addr, &s.name);
        let key = t.key.clone();
        // Same provider row already present?
        if s.id != 0 && t.msgs.iter().any(|m| m.id == s.id) {
            return (key, false);
        }
        // Same message seen through the other path (radio vs provider, or
        // our own pending send)?
        if let Some(m) = t.msgs.iter_mut().find(|m| {
            m.out == s.out && m.body == s.body && (m.id == 0 || s.id == 0) && (m.time - s.time).abs() < SAME_MSG_WINDOW_MS
        }) {
            if s.id != 0 {
                m.id = s.id;
            }
            if m.state == "sending" && s.id != 0 {
                m.state = "ok";
            }
            return (key, false);
        }
        let b = Bubble { id: s.id, local: 0, body: s.body.clone(), time: s.time, out: s.out, state: "ok", err: String::new(), sim: s.sim };
        let pos = t.msgs.partition_point(|m| m.time <= b.time);
        t.msgs.insert(pos, b);
        if t.msgs.len() > MAX_PER_THREAD {
            let extra = t.msgs.len() - MAX_PER_THREAD;
            t.msgs.drain(..extra);
        }
        (key, true)
    }

    /// Live SMS from the phone (incoming, or sent on the phone itself).
    pub fn sms_new(&mut self, s: Sms) -> (String, Option<Effect>) {
        let (key, fresh) = self.merge_sms(&s);
        let mut eff = None;
        if fresh && !s.out {
            if self.open.as_deref() != Some(key.as_str()) {
                if let Some(t) = self.threads.get_mut(&key) {
                    t.unread += 1;
                }
            }
            eff = Some(Effect::ToastSms(key.clone()));
        }
        (key, eff)
    }

    /// Record which SIM the newest message of a thread went out on.
    pub fn tag_sim(&mut self, key: &str, sim: i32) {
        if let Some(m) = self.threads.get_mut(key).and_then(|t| t.msgs.last_mut()) {
            m.sim = sim;
        }
    }

    /// SIM to answer a thread from when the user did not pick one: the
    /// SIM of the newest message in it that names one.
    pub fn thread_sim(&self, key: &str) -> i32 {
        self.threads.get(key).and_then(|t| t.msgs.iter().rev().find(|m| m.sim != 0)).map(|m| m.sim).unwrap_or(0)
    }

    pub fn sms_sync(&mut self, items: Vec<Sms>) {
        for s in &items {
            self.merge_sms(s);
        }
        self.synced = true;
    }

    /// A message typed on the laptop, before the phone confirms it.
    pub fn sms_outgoing(&mut self, req: u64, addr: &str, body: &str, now: i64) -> String {
        let local = self.next_local;
        self.next_local += 1;
        let t = self.thread_mut(addr, "");
        let key = t.key.clone();
        t.msgs.push(Bubble { id: 0, local, body: body.to_string(), time: now, out: true, state: "sending", err: String::new(), sim: 0 });
        t.unread = 0;
        self.pending_sms.insert(req, (key.clone(), local));
        key
    }

    /// Mark a laptop send that could not even be queued (offline).
    pub fn sms_failed_local(&mut self, addr: &str, body: &str, now: i64) -> String {
        let local = self.next_local;
        self.next_local += 1;
        let t = self.thread_mut(addr, "");
        t.msgs.push(Bubble { id: 0, local, body: body.to_string(), time: now, out: true, state: "failed", err: "offline".into(), sim: 0 });
        t.key.clone()
    }

    /// Phone answered a request. Returns the affected thread key, if it was an SMS.
    pub fn result(&mut self, req: u64, ok: bool, err: &str) -> Option<String> {
        if let Some((key, local)) = self.pending_sms.remove(&req) {
            if let Some(t) = self.threads.get_mut(&key) {
                if let Some(m) = t.msgs.iter_mut().find(|m| m.local == local) {
                    m.state = if ok { "ok" } else { "failed" };
                    m.err = err.to_string();
                }
            }
            return Some(key);
        }
        None
    }

    /// Remove a failed bubble (before retrying it).
    pub fn drop_local(&mut self, key: &str, local: u64) -> Option<Bubble> {
        let t = self.threads.get_mut(key)?;
        let i = t.msgs.iter().position(|m| m.local == local)?;
        Some(t.msgs.remove(i))
    }

    pub fn mark_read(&mut self, key: &str) {
        if let Some(t) = self.threads.get_mut(key) {
            t.unread = 0;
        }
        self.unseen.remove(key);
    }

    /// Index of the notification's own "mark as read" action (sem 2).
    pub fn notif_read_action(&self, key: &str) -> Option<u32> {
        self.notifs.get(key)?.actions.iter().find(|a| a.sem == 2).map(|a| a.idx)
    }

    /// Clear a notification's unseen flag without dismissing it.
    /// Returns false when the notification is unknown.
    pub fn mark_notif_read(&mut self, key: &str) -> bool {
        self.unseen.remove(key);
        self.notifs.contains_key(key)
    }

    pub fn mark_all_notifs_seen(&mut self) {
        self.unseen.clear();
    }

    /// When the connection drops, sends still in flight will never be answered.
    pub fn fail_pending(&mut self) -> Vec<String> {
        let mut keys = Vec::new();
        for (_, (key, local)) in self.pending_sms.drain() {
            if let Some(t) = self.threads.get_mut(&key) {
                if let Some(m) = t.msgs.iter_mut().find(|m| m.local == local && m.state == "sending") {
                    m.state = "failed";
                    m.err = "disconnected".into();
                }
            }
            keys.push(key);
        }
        self.pending_reply.clear();
        self.pending_quiet.clear();
        self.pending_volume.clear();
        keys
    }

    // ---------- JSON for the web UI ----------

    pub fn thread_json(&self, key: &str) -> Value {
        match self.threads.get(key) {
            Some(t) => json!({
                "key": t.key, "addr": t.addr, "name": t.name, "unread": t.unread,
                "last": t.last_time(), "msgs": t.msgs,
            }),
            None => Value::Null,
        }
    }

    pub fn notif_json(&self, n: &Notification) -> Value {
        let mut v = serde_json::to_value(n).unwrap_or(Value::Null);
        if let Value::Object(o) = &mut v {
            o.insert("unseen".into(), json!(self.unseen.contains(&n.key)));
        }
        v
    }

    pub fn snapshot(&self) -> Value {
        let mut threads: Vec<&Thread> = self.threads.values().collect();
        threads.sort_by_key(|t| std::cmp::Reverse(t.last_time()));
        let mut notifs: Vec<&Notification> = self.notifs.values().collect();
        notifs.sort_by_key(|n| std::cmp::Reverse(n.time));
        json!({
            "threads": threads.iter().map(|t| self.thread_json(&t.key)).collect::<Vec<_>>(),
            "notifs": notifs.iter().map(|n| self.notif_json(n)).collect::<Vec<_>>(),
            "battery": self.battery.map(|(l, c)| json!({"level": l, "charging": c})),
            "conn": self.conn,
            "synced": self.synced,
            "sims": self.sims,
            "sim_default": self.sim_default,
            "volume": self.volume,
        })
    }

    pub fn unread_total(&self) -> u32 {
        self.threads.values().map(|t| t.unread).sum::<u32>() + self.unseen.len() as u32
    }
}

/// Parse `k=v&k=v` toast arguments.
pub fn parse_args(s: &str) -> HashMap<String, String> {
    s.split('&')
        .filter_map(|kv| {
            let (k, v) = kv.split_once('=')?;
            Some((k.to_string(), unescape(v)))
        })
        .collect()
}

/// Percent-encode a value for toast arguments.
pub fn escape(v: &str) -> String {
    v.bytes()
        .map(|b| if b.is_ascii_alphanumeric() || b"-_.+:|".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") })
        .collect()
}

fn unescape(v: &str) -> String {
    let b = v.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() + 1 && i + 2 <= b.len() - 1 {
            let hex = std::str::from_utf8(&b[i + 1..i + 3]).ok().and_then(|h| u8::from_str_radix(h, 16).ok());
            if let Some(x) = hex {
                out.push(x);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Escape text for toast XML.
pub fn xml(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            '\'' => o.push_str("&apos;"),
            c if (c as u32) < 0x20 && c != '\n' && c != '\t' => {}
            c => o.push(c),
        }
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sms(id: i64, addr: &str, body: &str, time: i64, out: bool) -> Sms {
        Sms { id, thread: 0, addr: addr.into(), name: String::new(), body: body.into(), time, out, sim: 0 }
    }

    #[test]
    fn radio_then_provider_is_one_message() {
        let mut m = Model::new();
        let (k, e) = m.sms_new(sms(0, "+989121234567", "سلام", 1000, false));
        assert_eq!(e, Some(Effect::ToastSms(k.clone())));
        m.sms_sync(vec![sms(55, "09121234567", "سلام", 1500, false)]);
        let t = &m.threads[&k];
        assert_eq!(t.msgs.len(), 1);
        assert_eq!(t.msgs[0].id, 55);
        assert_eq!(t.unread, 1);
        assert_eq!(t.addr, "+989121234567");
    }

    #[test]
    fn outgoing_lifecycle() {
        let mut m = Model::new();
        let k = m.sms_outgoing(7, "+989121234567", "باشه", 2000);
        assert_eq!(m.threads[&k].msgs[0].state, "sending");
        assert_eq!(m.result(7, true, ""), Some(k.clone()));
        assert_eq!(m.threads[&k].msgs[0].state, "ok");
        // Provider row for the same send merges instead of duplicating.
        m.sms_sync(vec![sms(90, "09121234567", "باشه", 2500, true)]);
        assert_eq!(m.threads[&k].msgs.len(), 1);
        assert_eq!(m.threads[&k].msgs[0].id, 90);
        // Echo from the phone's content observer also merges.
        let (_, e) = m.sms_new(sms(90, "09121234567", "باشه", 2500, true));
        assert_eq!(e, None);
        assert_eq!(m.threads[&k].msgs.len(), 1);
    }

    #[test]
    fn failed_and_disconnect() {
        let mut m = Model::new();
        let k = m.sms_outgoing(1, "123456789", "a", 1);
        m.sms_outgoing(2, "123456789", "b", 2);
        assert_eq!(m.result(1, false, "no_service"), Some(k.clone()));
        assert_eq!(m.threads[&k].msgs[0].state, "failed");
        m.fail_pending();
        assert_eq!(m.threads[&k].msgs[1].state, "failed");
    }

    #[test]
    fn open_thread_gets_no_unread() {
        let mut m = Model::new();
        let k = normalize_addr("+989121234567");
        m.open = Some(k.clone());
        m.sms_new(sms(0, "+989121234567", "x", 1, false));
        assert_eq!(m.threads[&k].unread, 0);
    }

    #[test]
    fn notif_fresh_logic() {
        let mut m = Model::new();
        let n = Notification { key: "a".into(), text: "1".into(), ..Default::default() };
        assert!(m.upsert_notif(n.clone()));
        assert!(!m.upsert_notif(n.clone()));
        assert!(m.upsert_notif(Notification { text: "2".into(), ..n }));
        assert!(m.unseen.contains("a"));
        assert!(m.remove_notif("a"));
        assert!(m.unseen.is_empty());
    }

    #[test]
    fn mark_read_paths() {
        use hamgam_proto::msg::NotifAction;
        let mut m = Model::new();
        let (k, _) = m.sms_new(sms(0, "+989121234567", "x", 1, false));
        m.sms_new(sms(0, "+989121234567", "y", 2, false));
        assert_eq!(m.threads[&k].unread, 2);
        m.mark_read(&k);
        assert_eq!(m.threads[&k].unread, 0);
        assert_eq!(m.unread_total(), 0);

        let n = Notification {
            key: "t".into(),
            text: "hi".into(),
            actions: vec![NotifAction { idx: 0, title: "Reply".into(), icon: String::new(), sem: 1 }, NotifAction { idx: 2, title: "Mark as read".into(), icon: String::new(), sem: 2 }],
            ..Default::default()
        };
        m.upsert_notif(n);
        assert_eq!(m.notif_read_action("t"), Some(2));
        assert!(m.unseen.contains("t"));
        assert!(m.mark_notif_read("t"));
        assert!(!m.unseen.contains("t"));
        assert!(m.notifs.contains_key("t"), "mark read must not dismiss");
        assert!(!m.mark_notif_read("gone"));
        assert_eq!(m.notif_read_action("gone"), None);
    }

    #[test]
    fn snapshot_volume() {
        let mut m = Model::new();
        assert!(m.snapshot()["volume"].is_null());
        m.volume = Some(Volume { streams: vec![hamgam_proto::msg::VolStream { id: "music".into(), level: 3, max: 15, muted: false }], ringer: "normal".into() });
        let v = &m.snapshot()["volume"];
        assert_eq!(v["streams"][0]["id"], "music");
        assert_eq!(v["streams"][0]["max"], 15);
        assert_eq!(v["ringer"], "normal");
    }

    #[test]
    fn args_roundtrip() {
        let a = format!("k=sms&id={}", escape("bank melli & co"));
        let p = parse_args(&a);
        assert_eq!(p["k"], "sms");
        assert_eq!(p["id"], "bank melli & co");
        let a = format!("id={}", escape("0|org.telegram|12|null|10123"));
        assert_eq!(parse_args(&a)["id"], "0|org.telegram|12|null|10123");
        let a = format!("id={}", escape("مریم"));
        assert_eq!(parse_args(&a)["id"], "مریم");
        assert_eq!(xml("a<b & \"c\""), "a&lt;b &amp; &quot;c&quot;");
    }
}
