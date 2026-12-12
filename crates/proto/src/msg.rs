//! Application messages. JSON, internally tagged by `"t"`.
//!
//! Compatibility rules (see docs/EXTENDING.md):
//! - New message kinds are new variants; old peers decode them as `Unknown`
//!   and ignore them.
//! - New fields must be `#[serde(default)]` (or `Option`) so old payloads parse.
//! - Never rename or repurpose an existing tag or field.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "t", rename_all = "snake_case")]
pub enum Msg {
    /// First message each side sends inside a session.
    Hello(Hello),
    Ping { id: u64 },
    Pong { id: u64 },
    /// Polite close (unpaired, shutting down...).
    Bye { #[serde(default)] reason: String },

    // ---- notifications (phone -> laptop) ----
    Notif(Notification),
    NotifRemoved { key: String },
    /// Every currently posted notification, sent right after Hello.
    NotifSnapshot { items: Vec<Notification> },

    // ---- notifications (laptop -> phone) ----
    NotifReply { req: u64, key: String, text: String },
    NotifAction { req: u64, key: String, idx: u32 },
    NotifDismiss { key: String },
    /// Media transport control for a notification that carries `media`.
    /// `cmd`: "play" | "pause" | "toggle" | "next" | "prev" | "seek" (pos ms)
    /// | "stop". Answered with Result.
    MediaCmd { req: u64, key: String, cmd: String, #[serde(default)] pos: i64 },

    // ---- icons ----
    IconReq { id: String },
    Icon { id: String, png: String },

    // ---- sms ----
    SmsNew(Sms),
    SmsSyncReq { since: i64, limit: u32 },
    SmsSync { items: Vec<Sms> },
    /// `sim`: subscription id to send from, 0 = the phone's default.
    SmsSend { req: u64, addr: String, body: String, #[serde(default, skip_serializing_if = "is_zero_i32")] sim: i32 },
    /// Ask for the phone's active SIM cards (cap "sims").
    SimsReq {},
    Sims { items: Vec<Sim>, #[serde(default)] default: i32 },
    /// Ask for the phone's contacts with numbers (cap "contacts").
    ContactsReq {},
    Contacts { items: Vec<Contact> },

    /// Laptop read a conversation: mark that sender's SMS read on the phone
    /// (cap "sms.read", best effort). Answered with Result.
    SmsRead { req: u64, addr: String, #[serde(default, skip_serializing_if = "String::is_empty")] name: String },

    // ---- volume (cap "volume") ----
    /// Ask for the current volume state. Answer: Volume.
    VolumeReq {},
    /// Phone's volume state: sent after Hello and on every change.
    Volume(Volume),
    /// Change one stream (`stream` + `level` and/or `mute`) or the ringer
    /// mode (`ringer`). Answered with Result, then a fresh Volume.
    VolumeSet {
        req: u64,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        stream: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        level: Option<i32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        mute: Option<bool>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        ringer: Option<String>,
    },

    // ---- misc ----
    Battery { level: u8, charging: bool },
    /// Answer to any request carrying `req`.
    Result { req: u64, ok: bool, #[serde(default)] err: String },

    /// Any message kind this build does not know. Ignored.
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct Hello {
    pub ver: u16,
    /// App version string, e.g. "1.0.0".
    pub app: String,
    /// Human readable device name.
    pub name: String,
    /// Capability strings, see [`crate::caps`].
    #[serde(default)]
    pub caps: Vec<String>,
}

impl Hello {
    pub fn has(&self, cap: &str) -> bool {
        self.caps.iter().any(|c| c == cap)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct Notification {
    /// StatusBarNotification key; unique and stable while posted.
    pub key: String,
    pub pkg: String,
    /// Application label, e.g. "Telegram".
    #[serde(default)]
    pub app: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub text: String,
    /// Expanded text (BigTextStyle / InboxStyle lines joined).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub big: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub sub: String,
    /// Post time, ms since epoch.
    #[serde(default)]
    pub time: i64,
    /// Has a RemoteInput reply action.
    #[serde(default)]
    pub reply: bool,
    /// Label of the reply action, if any.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub reply_label: String,
    /// Plain (non-reply) actions, by index into Notification.actions.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub actions: Vec<NotifAction>,
    /// MessagingStyle history, newest last.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub messages: Vec<ChatLine>,
    /// Conversation title for group chats.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub conv: String,
    #[serde(default)]
    pub ongoing: bool,
    /// Low-importance / silent notification: list it, but do not toast.
    #[serde(default)]
    pub silent: bool,
    #[serde(default)]
    pub clearable: bool,
    /// Icon id to request with IconReq when not cached (usually the package).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub icon: String,

    // ---- rich content (v1.0.3+, all optional) ----
    /// Template: "media" | "messaging" | "bigpicture" | "bigtext" | "inbox"
    /// | "progress" | "call" | "" (plain).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub style: String,
    /// Notification.category, e.g. "msg", "call", "email", "transport".
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub category: String,
    /// Accent color 0xAARRGGBB, 0 = none.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub color: u32,
    /// Image id (IconReq) of the large icon: sender avatar, cover, etc.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub large: String,
    /// Image id of the BigPictureStyle picture.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub picture: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub progress: Option<Progress>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub media: Option<Media>,
    /// An update of an already-shown notification that must not alert
    /// (media position, download progress).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub quiet: bool,
}

fn is_zero(v: &u32) -> bool {
    *v == 0
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct Progress {
    #[serde(default)]
    pub max: i32,
    #[serde(default)]
    pub cur: i32,
    /// Indeterminate (spinner/bar without value).
    #[serde(default)]
    pub ind: bool,
}

/// Now-playing state from the notification's MediaSession.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct Media {
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub artist: String,
    #[serde(default)]
    pub album: String,
    /// Image id of the album art.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub art: String,
    /// "playing" | "paused" | "buffering" | "stopped" | "none"
    #[serde(default)]
    pub state: String,
    /// Position in ms at the moment the message was built.
    #[serde(default)]
    pub pos: i64,
    /// Duration in ms, 0 = unknown/live.
    #[serde(default)]
    pub dur: i64,
    #[serde(default)]
    pub speed: f32,
    #[serde(default)]
    pub next: bool,
    #[serde(default)]
    pub prev: bool,
    #[serde(default)]
    pub seek: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct NotifAction {
    pub idx: u32,
    pub title: String,
    /// Image id of the action's icon (monochrome glyph, use as a mask).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub icon: String,
    /// Android semantic action: 1 reply, 2 mark read, 3 mark unread,
    /// 4 delete, 5 archive, 6 mute, 7 unmute, 8 thumbs up, 9 thumbs down,
    /// 10 call. 0 = none.
    #[serde(default, skip_serializing_if = "is_zero_u8")]
    pub sem: u8,
}

fn is_zero_u8(v: &u8) -> bool {
    *v == 0
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct ChatLine {
    #[serde(default)]
    pub from: String,
    pub text: String,
    #[serde(default)]
    pub time: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct Sms {
    /// Provider row id (0 when not yet known, e.g. just received).
    #[serde(default)]
    pub id: i64,
    /// Thread id; 0 when unknown (laptop groups by normalized address then).
    #[serde(default)]
    pub thread: i64,
    pub addr: String,
    /// Contact display name, when READ_CONTACTS is granted.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    pub body: String,
    pub time: i64,
    /// Sent by the phone's owner.
    #[serde(default)]
    pub out: bool,
    /// Subscription id of the SIM it went through, 0 = unknown.
    #[serde(default, skip_serializing_if = "is_zero_i32")]
    pub sim: i32,
}

fn is_zero_i32(v: &i32) -> bool {
    *v == 0
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct Sim {
    /// Subscription id (what SmsSend.sim takes).
    pub id: i32,
    /// SIM slot, 0-based.
    #[serde(default)]
    pub slot: i32,
    /// User-visible name, e.g. "Irancell".
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub carrier: String,
    /// 0xAARRGGBB tint the phone shows for this SIM.
    #[serde(default)]
    pub color: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct Contact {
    pub name: String,
    #[serde(default)]
    pub nums: Vec<ContactNum>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub starred: bool,
    /// Times contacted, for ordering suggestions.
    #[serde(default, skip_serializing_if = "is_zero_i32")]
    pub times: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct ContactNum {
    pub num: String,
    /// Localized type, e.g. "Mobile" / "موبایل".
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub label: String,
}

/// Volume stream ids.
pub mod stream {
    pub const MUSIC: &str = "music";
    pub const RING: &str = "ring";
    pub const NOTIF: &str = "notif";
    pub const ALARM: &str = "alarm";
    pub const CALL: &str = "call";
    pub const ALL: [&str; 5] = [MUSIC, RING, NOTIF, ALARM, CALL];
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct Volume {
    #[serde(default)]
    pub streams: Vec<VolStream>,
    /// "normal" | "vibrate" | "silent" ("" = unknown).
    #[serde(default)]
    pub ringer: String,
}

impl Volume {
    pub fn stream(&self, id: &str) -> Option<&VolStream> {
        self.streams.iter().find(|s| s.id == id)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct VolStream {
    /// See [`stream`].
    pub id: String,
    #[serde(default)]
    pub level: i32,
    #[serde(default)]
    pub max: i32,
    #[serde(default)]
    pub muted: bool,
}

impl Msg {
    pub fn to_bytes(&self) -> Vec<u8> {
        serde_json::to_vec(self).expect("Msg always serializes")
    }
    pub fn from_bytes(b: &[u8]) -> crate::Result<Msg> {
        Ok(serde_json::from_slice(b)?)
    }
}

/// Normalize a phone number so "+98 912 345 6789", "09123456789" and
/// "989123456789" group into one conversation. Non-numeric senders
/// (e.g. bank short names) are lowercased and kept.
pub fn normalize_addr(addr: &str) -> String {
    let digits: String = addr
        .chars()
        .filter_map(|c| match c {
            '0'..='9' => Some(c),
            '۰'..='۹' => char::from_digit(c as u32 - '۰' as u32, 10),
            '٠'..='٩' => char::from_digit(c as u32 - '٠' as u32, 10),
            _ => None,
        })
        .collect();
    let has_letters = addr.chars().any(|c| c.is_alphabetic());
    if has_letters || digits.len() < 7 {
        return addr.trim().to_lowercase();
    }
    // Compare on the last 10 digits (national significant number for Iran
    // and most countries).
    let n = digits.len();
    digits[n.saturating_sub(10)..].to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_tag_is_ignored() {
        let m = Msg::from_bytes(br#"{"t":"future_thing","x":1}"#).unwrap();
        assert_eq!(m, Msg::Unknown);
    }

    #[test]
    fn extra_fields_ok() {
        let m = Msg::from_bytes(br#"{"t":"ping","id":3,"new_field":true}"#).unwrap();
        assert_eq!(m, Msg::Ping { id: 3 });
    }

    #[test]
    fn notif_roundtrip() {
        let n = Notification {
            key: "k".into(),
            pkg: "org.telegram".into(),
            title: "علی".into(),
            text: "سلام".into(),
            reply: true,
            ..Default::default()
        };
        let m = Msg::Notif(n.clone());
        assert_eq!(Msg::from_bytes(&m.to_bytes()).unwrap(), Msg::Notif(n));
    }

    #[test]
    fn volume_roundtrip() {
        let v = Volume { streams: vec![VolStream { id: "music".into(), level: 7, max: 15, muted: false }], ringer: "vibrate".into() };
        let m = Msg::Volume(v.clone());
        let b = m.to_bytes();
        assert_eq!(std::str::from_utf8(&b).unwrap(), r#"{"t":"volume","streams":[{"id":"music","level":7,"max":15,"muted":false}],"ringer":"vibrate"}"#);
        assert_eq!(Msg::from_bytes(&b).unwrap(), m);
        let set = Msg::VolumeSet { req: 3, stream: "ring".into(), level: None, mute: Some(true), ringer: None };
        assert_eq!(std::str::from_utf8(&set.to_bytes()).unwrap(), r#"{"t":"volume_set","req":3,"stream":"ring","mute":true}"#);
        assert_eq!(Msg::from_bytes(br#"{"t":"volume_set","req":4,"ringer":"silent"}"#).unwrap(), Msg::VolumeSet { req: 4, stream: String::new(), level: None, mute: None, ringer: Some("silent".into()) });
        assert_eq!(Msg::from_bytes(br#"{"t":"volume_req"}"#).unwrap(), Msg::VolumeReq {});
        assert_eq!(Msg::from_bytes(br#"{"t":"sms_read","req":1,"addr":"+98912"}"#).unwrap(), Msg::SmsRead { req: 1, addr: "+98912".into(), name: String::new() });
    }

    #[test]
    fn addr_norm() {
        assert_eq!(normalize_addr("+98 912 345 6789"), "9123456789");
        assert_eq!(normalize_addr("09123456789"), "9123456789");
        assert_eq!(normalize_addr("۰۹۱۲۳۴۵۶۷۸۹"), "9123456789");
        assert_eq!(normalize_addr("Bank Melli"), "bank melli");
        assert_eq!(normalize_addr("3000"), "3000");
    }
}
