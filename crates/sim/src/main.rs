//! Fake phone for trying the Windows app without a phone:
//! `hamgam-sim [data-dir]` listens on the real ports, prints a pairing code,
//! and posts a Persian test notification and SMS every 20 seconds.

use hamgam::{Core, Platform};
use hamgam_proto::msg::{Notification, Sms, VolStream, Volume};
use hamgam_proto::now_ms;
use std::sync::Mutex;

static VOLUME: Mutex<Option<Volume>> = Mutex::new(None);

struct Fake;
impl Platform for Fake {
    fn volume(&self) -> Option<Volume> {
        let mut g = VOLUME.lock().unwrap();
        Some(
            g.get_or_insert_with(|| Volume {
                streams: hamgam_proto::msg::stream::ALL.iter().map(|id| VolStream { id: id.to_string(), level: 7, max: if *id == "call" { 5 } else { 15 }, muted: false }).collect(),
                ringer: "normal".into(),
            })
            .clone(),
        )
    }
    fn set_volume(&self, stream: &str, level: Option<i32>, mute: Option<bool>, ringer: Option<&str>) -> Result<(), String> {
        println!("volume {stream} level={level:?} mute={mute:?} ringer={ringer:?}");
        self.volume();
        let mut g = VOLUME.lock().unwrap();
        let v = g.as_mut().unwrap();
        if let Some(r) = ringer {
            v.ringer = r.to_string();
        }
        if let Some(s) = v.streams.iter_mut().find(|s| s.id == stream) {
            if let Some(m) = mute {
                s.muted = m;
            }
            if let Some(l) = level {
                s.level = l.clamp(0, s.max);
            }
        }
        Ok(())
    }
    fn sms_mark_read(&self, addr: &str, name: &str) -> Result<(), String> {
        println!("mark read {addr} ({name})");
        Ok(())
    }
    fn send_sms(&self, addr: &str, body: &str) -> Result<(), String> {
        println!("SMS to {addr}: {body}");
        Ok(())
    }
    fn reply_notification(&self, key: &str, text: &str) -> Result<(), String> {
        println!("reply to {key}: {text}");
        Ok(())
    }
    fn notification_action(&self, key: &str, idx: u32) -> Result<(), String> {
        println!("action {idx} on {key}");
        Ok(())
    }
    fn dismiss_notification(&self, key: &str) {
        println!("dismiss {key}");
    }
    fn query_sms(&self, _since: i64, _limit: u32) -> Vec<Sms> {
        vec![Sms { id: 1, thread: 1, addr: "+989121234567".into(), name: "مریم".into(), body: "سلام، رسیدی؟".into(), time: now_ms() - 3_600_000, out: false, sim: 0 }]
    }
    fn app_icon(&self, _id: &str) -> Option<Vec<u8>> {
        None
    }
    fn state_changed(&self) {}
}

fn main() {
    let dir = std::env::args().nth(1).unwrap_or_else(|| "./sim-data".into());
    let core = Core::start(dir.into(), "گوشی آزمایشی".into(), Box::new(Fake), hamgam_proto::TCP_PORT, hamgam_proto::DISCOVERY_PORT).expect("start");
    println!("pairing code: {}", core.start_pairing());
    let mut i = 0u32;
    loop {
        std::thread::sleep(std::time::Duration::from_secs(20));
        i += 1;
        core.post_notification(Notification {
            key: format!("k{i}"),
            pkg: "org.telegram.messenger".into(),
            app: "Telegram".into(),
            title: "علی رضایی".into(),
            text: format!("پیام آزمایشی شماره {i}"),
            time: now_ms(),
            reply: true,
            clearable: true,
            icon: "org.telegram.messenger".into(),
            ..Default::default()
        });
        core.sms_received(Sms { addr: "+989121234567".into(), name: "مریم".into(), body: format!("پیامک {i}"), time: now_ms(), ..Default::default() });
    }
}
