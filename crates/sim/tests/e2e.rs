//! Real TCP, real crypto: phone core <-> laptop engine on localhost.

use hamgam_client::{Client, ConnState, Event, PairError};
use hamgam::{Core, Platform};
use hamgam_proto::msg::{Notification, Sms, VolStream, Volume};
use std::net::SocketAddr;
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Default)]
struct Log(Mutex<Vec<String>>, Mutex<Option<Volume>>);

fn vol0() -> Volume {
    Volume {
        streams: hamgam_proto::msg::stream::ALL.iter().map(|id| VolStream { id: id.to_string(), level: 5, max: if *id == "call" { 5 } else { 15 }, muted: false }).collect(),
        ringer: "normal".into(),
    }
}

struct Fake(Arc<Log>);
impl Platform for Fake {
    fn volume(&self) -> Option<Volume> {
        self.0 .1.lock().unwrap().clone()
    }
    fn set_volume(&self, stream: &str, level: Option<i32>, mute: Option<bool>, ringer: Option<&str>) -> Result<(), String> {
        self.0 .0.lock().unwrap().push(format!("volume {stream} {level:?} {mute:?} {ringer:?}"));
        let mut g = self.0 .1.lock().unwrap();
        let v = g.as_mut().ok_or("unsupported")?;
        if let Some(r) = ringer {
            if r == "silent" {
                return Err("dnd_access".into());
            }
            v.ringer = r.into();
        }
        if !stream.is_empty() {
            let s = v.streams.iter_mut().find(|s| s.id == stream).ok_or("bad_stream")?;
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
        self.0 .0.lock().unwrap().push(format!("read {addr} {name}"));
        if addr == "+989120000000" { Err("unsupported".into()) } else { Ok(()) }
    }
    fn send_sms(&self, addr: &str, body: &str) -> Result<(), String> {
        self.0 .0.lock().unwrap().push(format!("sms {addr} {body}"));
        if addr == "fail" { Err("no service".into()) } else { Ok(()) }
    }
    fn reply_notification(&self, key: &str, text: &str) -> Result<(), String> {
        self.0 .0.lock().unwrap().push(format!("reply {key} {text}"));
        Ok(())
    }
    fn notification_action(&self, key: &str, idx: u32) -> Result<(), String> {
        self.0 .0.lock().unwrap().push(format!("action {key} {idx}"));
        Ok(())
    }
    fn dismiss_notification(&self, key: &str) {
        self.0 .0.lock().unwrap().push(format!("dismiss {key}"));
    }
    fn query_sms(&self, _since: i64, limit: u32) -> Vec<Sms> {
        // Big enough to need several Noise chunks.
        (0..limit.min(1500)).map(|i| Sms { id: i as i64, thread: (i % 7) as i64, addr: format!("+98912000{:04}", i % 7), name: String::new(), body: "متن نسبتاً بلندی برای آزمایش تکه‌تکه شدن پیام‌ها در کانال رمزنگاری‌شده".repeat(2), time: 1_700_000_000_000 + i as i64, out: i % 3 == 0, sim: 0 }).collect()
    }
    fn app_icon(&self, id: &str) -> Option<Vec<u8>> {
        (id == "pkg.icon").then(|| b"\x89PNG\r\n\x1a\nfake".to_vec())
    }
    fn state_changed(&self) {}
}

fn tmp(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("hamgam-e2e-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

fn wait<F: FnMut(&Event) -> bool>(rx: &Receiver<Event>, mut f: F) -> Event {
    let end = Instant::now() + Duration::from_secs(15);
    loop {
        let left = end.saturating_duration_since(Instant::now());
        let e = rx.recv_timeout(left).expect("timed out waiting for event");
        if std::env::var("E2E_TRACE").is_ok() { eprintln!("ev {e:?}"); }
        if f(&e) {
            return e;
        }
    }
}

fn setup(name: &str) -> (Core, Arc<Log>, Client, Receiver<Event>) {
    setup_with(name, None)
}

fn setup_with(name: &str, vol: Option<Volume>) -> (Core, Arc<Log>, Client, Receiver<Event>) {
    let log = Arc::new(Log::default());
    *log.1.lock().unwrap() = vol;
    let phone = Core::start(tmp(&format!("{name}-phone")), "Pixel 7".into(), Box::new(Fake(log.clone())), 0, 0).unwrap();
    let (tx, rx) = channel();
    let tx = Mutex::new(tx);
    let addr: SocketAddr = format!("127.0.0.1:{}", phone.port()).parse().unwrap();
    let client = Client::start_with(tmp(&format!("{name}-laptop")), "Laptop".into(), Arc::new(move |e| { let _ = tx.lock().unwrap().send(e); }), Some(addr), 1).unwrap();
    (phone, log, client, rx)
}

#[test]
fn full_flow() {
    let (phone, log, client, rx) = setup("full");
    wait(&rx, |e| matches!(e, Event::State(ConnState::Unpaired)));

    // A notification posted before pairing shows up in the snapshot.
    phone.post_notification(Notification { key: "n0".into(), pkg: "pkg.icon".into(), title: "قبلی".into(), icon: "pkg.icon".into(), ..Default::default() });

    let code = phone.start_pairing();
    client.pair(code);
    wait(&rx, |e| matches!(e, Event::PairDone { phone } if phone == "Pixel 7"));
    wait(&rx, |e| matches!(e, Event::State(ConnState::Connected { .. })));
    let snap = wait(&rx, |e| matches!(e, Event::NotifSnapshot(_)));
    if let Event::NotifSnapshot(v) = snap { assert_eq!(v.len(), 1); assert_eq!(v[0].title, "قبلی"); }
    // Icon and SMS history arrive in either order.
    let (mut got_icon, mut got_sync) = (false, false);
    while !(got_icon && got_sync) {
        match wait(&rx, |e| matches!(e, Event::Icon { .. } | Event::SmsSync(_))) {
            Event::Icon { id, .. } => { assert_eq!(id, "pkg.icon"); got_icon = true; }
            Event::SmsSync(v) => { assert_eq!(v.len(), 1500); got_sync = true; }
            _ => unreachable!(),
        }
    }
    assert!(client.icon_path("pkg.icon").exists());

    // Live push.
    phone.post_notification(Notification { key: "n1".into(), pkg: "org.telegram".into(), title: "علی".into(), text: "سلام 👋".into(), reply: true, ..Default::default() });
    wait(&rx, |e| matches!(e, Event::Notif(n) if n.key == "n1" && n.text == "سلام 👋"));
    phone.sms_received(Sms { addr: "+989121112233".into(), body: "کد: ۱۲۳۴".into(), time: 5, ..Default::default() });
    wait(&rx, |e| matches!(e, Event::Sms(s) if s.body == "کد: ۱۲۳۴"));
    phone.battery(57, true);
    wait(&rx, |e| matches!(e, Event::Battery { level: 57, charging: true }));

    // Commands back to the phone.
    let r1 = client.reply_notification("n1", "باشه").unwrap();
    wait(&rx, |e| matches!(e, Event::Result { req, ok: true, .. } if *req == r1));
    let r2 = client.send_sms("+989121112233", "ممنون").unwrap();
    wait(&rx, |e| matches!(e, Event::Result { req, ok: true, .. } if *req == r2));
    let r3 = client.send_sms("fail", "x").unwrap();
    wait(&rx, |e| matches!(e, Event::Result { req, ok: false, err, .. } if *req == r3 && err == "no service"));
    client.dismiss("n1");
    // `dismiss` is fire-and-forget: the phone records it on its own thread, so
    // wait for that record instead of racing the local NotifRemoved event below.
    let end = Instant::now() + Duration::from_secs(15);
    while !log.0.lock().unwrap().contains(&"dismiss n1".to_string()) {
        assert!(Instant::now() < end, "phone never recorded `dismiss n1`");
        std::thread::sleep(Duration::from_millis(5));
    }
    phone.remove_notification("n1");
    wait(&rx, |e| matches!(e, Event::NotifRemoved(k) if k == "n1"));
    {
        let l = log.0.lock().unwrap();
        assert!(l.contains(&"reply n1 باشه".to_string()), "{l:?}");
        assert!(l.contains(&"sms +989121112233 ممنون".to_string()));
    }

    // Phone drops the link: laptop reconnects by itself.
    let id = client.fingerprint();
    assert!(phone.status_json().contains("\"connected\":true"));
    // Phone unpairs the laptop: laptop forgets the phone.
    assert!(phone.unpair(&id));
    wait(&rx, |e| matches!(e, Event::State(ConnState::Unpaired)));
    assert!(client.phone().is_none());
    phone.stop();
    client.stop();
}

#[test]
fn wrong_code_then_retry() {
    let (phone, _log, client, rx) = setup("wrong");
    let code = phone.start_pairing();
    let wrong = if code == "000000" { "111111".to_string() } else { "000000".to_string() };
    client.pair(wrong);
    let e = wait(&rx, |e| matches!(e, Event::PairFailed(_)));
    assert!(matches!(e, Event::PairFailed(PairError::WrongCode)), "{e:?}");
    // The code is burned after one attempt.
    client.pair(code.clone());
    let e = wait(&rx, |e| matches!(e, Event::PairFailed(_) | Event::PairDone { .. }));
    assert!(matches!(e, Event::PairFailed(PairError::NotPairing)), "{e:?}");
    // A fresh code works.
    client.pair(phone.start_pairing());
    wait(&rx, |e| matches!(e, Event::PairDone { .. }));
    wait(&rx, |e| matches!(e, Event::State(ConnState::Connected { .. })));
    phone.stop();
    client.stop();
}

#[test]
fn reconnect_after_phone_restart() {
    let log = Arc::new(Log::default());
    let pdir = tmp("restart-phone");
    let phone = Core::start(pdir.clone(), "P".into(), Box::new(Fake(log.clone())), 0, 0).unwrap();
    let port = phone.port();
    let (tx, rx) = channel();
    let tx = Mutex::new(tx);
    let client = Client::start_with(tmp("restart-laptop"), "L".into(), Arc::new(move |e| { let _ = tx.lock().unwrap().send(e); }), Some(format!("127.0.0.1:{port}").parse().unwrap()), 1).unwrap();
    client.pair(phone.start_pairing());
    wait(&rx, |e| matches!(e, Event::State(ConnState::Connected { .. })));
    phone.stop();
    drop(phone);
    wait(&rx, |e| matches!(e, Event::State(ConnState::Searching)));
    std::thread::sleep(Duration::from_millis(300));
    // Same identity, same port: the laptop gets back in without re-pairing.
    let phone2 = Core::start(pdir, "P".into(), Box::new(Fake(log)), port, 0).unwrap();
    client.poke();
    wait(&rx, |e| matches!(e, Event::State(ConnState::Connected { .. })));
    phone2.post_notification(Notification { key: "after".into(), ..Default::default() });
    wait(&rx, |e| matches!(e, Event::Notif(n) if n.key == "after"));
    phone2.stop();
    client.stop();
}

#[test]
fn stranger_is_rejected() {
    let (phone, _log, _client, _rx) = setup("stranger");
    // A laptop that never paired cannot open a session.
    let me = hamgam_proto::identity::Identity::generate();
    let s = std::net::TcpStream::connect(("127.0.0.1", phone.port())).unwrap();
    let r = hamgam_proto::secure::connect_session(s, &me, &phone.public_key());
    assert!(r.is_err());
    phone.stop();
}

#[test]
fn volume_control() {
    let (phone, log, client, rx) = setup_with("volume", Some(vol0()));
    client.pair(phone.start_pairing());
    // The state arrives right after Hello, and the cap is announced.
    let h = wait(&rx, |e| matches!(e, Event::Hello(_)));
    if let Event::Hello(h) = h { assert!(h.has(hamgam_proto::caps::VOLUME)); }
    wait(&rx, |e| matches!(e, Event::Volume(Some(v)) if v.stream("music").map(|s| s.level) == Some(5)));
    assert_eq!(client.volume().unwrap().ringer, "normal");

    // Absolute level, clamped to max on the laptop side already.
    let r = client.set_volume("music", Some(99), None).unwrap();
    wait(&rx, |e| matches!(e, Event::Result { req, ok: true, .. } if *req == r));
    wait(&rx, |e| matches!(e, Event::Volume(Some(v)) if v.stream("music").map(|s| s.level) == Some(15)));
    assert!(log.0.lock().unwrap().contains(&"volume music Some(15) None None".to_string()));

    // Mute.
    let r = client.set_volume("ring", None, Some(true)).unwrap();
    wait(&rx, |e| matches!(e, Event::Result { req, ok: true, .. } if *req == r));
    wait(&rx, |e| matches!(e, Event::Volume(Some(v)) if v.stream("ring").map(|s| s.muted) == Some(true)));

    // Ringer: vibrate works; silent is refused (no DND access) and the
    // phone still answers with the real state so the UI can snap back.
    let r = client.set_ringer("vibrate").unwrap();
    wait(&rx, |e| matches!(e, Event::Result { req, ok: true, .. } if *req == r));
    wait(&rx, |e| matches!(e, Event::Volume(Some(v)) if v.ringer == "vibrate"));
    let r = client.set_ringer("silent").unwrap();
    wait(&rx, |e| matches!(e, Event::Result { req, ok: false, err, .. } if *req == r && err == "dnd_access"));
    wait(&rx, |e| matches!(e, Event::Volume(Some(v)) if v.ringer == "vibrate"));
    assert!(client.set_ringer("loud").is_none());

    // A change made on the phone itself is pushed; a duplicate is not.
    let mut v = client.volume().unwrap();
    v.streams[0].level = 2;
    *log.1.lock().unwrap() = Some(v.clone());
    phone.volume_changed(v.clone());
    wait(&rx, |e| matches!(e, Event::Volume(Some(x)) if x.streams[0].level == 2));
    phone.volume_changed(v.clone());
    v.streams[0].level = 3;
    *log.1.lock().unwrap() = Some(v.clone());
    phone.volume_changed(v);
    // The next volume event must be level 3, not a repeat of 2.
    let e = wait(&rx, |e| matches!(e, Event::Volume(_)));
    assert!(matches!(&e, Event::Volume(Some(x)) if x.streams[0].level == 3), "{e:?}");

    assert!(client.refresh_volume());
    wait(&rx, |e| matches!(e, Event::Volume(Some(x)) if x.streams[0].level == 3));

    // Session ends: volume goes away.
    phone.stop();
    wait(&rx, |e| matches!(e, Event::Volume(None)));
    assert!(client.volume().is_none());
    client.stop();
}

#[test]
fn no_volume_on_old_phone() {
    let (phone, _log, client, rx) = setup_with("novol", None);
    client.pair(phone.start_pairing());
    let h = wait(&rx, |e| matches!(e, Event::Hello(_)));
    if let Event::Hello(h) = h { assert!(!h.has(hamgam_proto::caps::VOLUME)); }
    wait(&rx, |e| matches!(e, Event::NotifSnapshot(_)));
    assert!(client.volume().is_none());
    assert!(client.set_volume("music", Some(3), None).is_none());
    assert!(!client.refresh_volume());
    phone.stop();
    client.stop();
}

#[test]
fn sms_mark_read() {
    let (phone, log, client, rx) = setup("read");
    client.pair(phone.start_pairing());
    wait(&rx, |e| matches!(e, Event::State(ConnState::Connected { .. })));
    let r = client.sms_mark_read("+989121234567", "مریم").unwrap();
    wait(&rx, |e| matches!(e, Event::Result { req, ok: true, .. } if *req == r));
    let r = client.sms_mark_read("+989120000000", "").unwrap();
    wait(&rx, |e| matches!(e, Event::Result { req, ok: false, err, .. } if *req == r && err == "unsupported"));
    // Notification side of mark_read: the sem:2 action goes out as a normal action.
    phone.post_notification(Notification { key: "m".into(), text: "x".into(), actions: vec![hamgam_proto::msg::NotifAction { idx: 1, title: "Mark as read".into(), icon: String::new(), sem: 2 }], ..Default::default() });
    let n = wait(&rx, |e| matches!(e, Event::Notif(n) if n.key == "m"));
    let idx = if let Event::Notif(n) = n { n.actions.iter().find(|a| a.sem == 2).unwrap().idx } else { unreachable!() };
    let r = client.notification_action("m", idx).unwrap();
    wait(&rx, |e| matches!(e, Event::Result { req, ok: true, .. } if *req == r));
    {
        let l = log.0.lock().unwrap();
        assert!(l.contains(&"read +989121234567 مریم".to_string()), "{l:?}");
        assert!(l.contains(&"action m 1".to_string()), "{l:?}");
    }
    phone.stop();
    client.stop();
}
