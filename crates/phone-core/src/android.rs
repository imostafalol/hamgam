//! JNI surface. Java side: `ir.hamgam.Native` (calls in) and
//! `ir.hamgam.Bridge` (static callbacks out). All payloads are JSON strings,
//! so adding a field never changes a JNI signature.

use crate::{log, Core, Platform};
use hamgam_proto::msg::{Notification, Sms, Volume};
use jni::objects::{GlobalRef, JByteArray, JClass, JObject, JString, JValue};
use jni::sys::{jboolean, jint, jstring, JNI_FALSE, JNI_TRUE};
use jni::{JNIEnv, JavaVM};
use std::sync::Mutex;

static CORE: Mutex<Option<Core>> = Mutex::new(None);

struct JavaPlatform {
    vm: JavaVM,
    bridge: GlobalRef,
}

impl JavaPlatform {
    /// Run `f` with an attached env inside a local frame, clearing any Java
    /// exception so a misbehaving callback can never crash the core.
    fn with_env<T>(&self, default: T, f: impl FnOnce(&mut JNIEnv, &JClass) -> jni::errors::Result<T>) -> T {
        let Ok(mut env) = self.vm.attach_current_thread_permanently() else {
            return default;
        };
        let cls: &JClass = self.bridge.as_obj().into();
        let r = env.with_local_frame(16, |env| f(env, cls));
        if env.exception_check().unwrap_or(false) {
            let _ = env.exception_describe();
            let _ = env.exception_clear();
        }
        match r {
            Ok(v) => v,
            Err(e) => {
                log::warn(&format!("jni callback failed: {e}"));
                default
            }
        }
    }

    fn opt_string(env: &mut JNIEnv, o: JObject) -> jni::errors::Result<Option<String>> {
        if o.is_null() {
            return Ok(None);
        }
        let s = JString::from(o);
        let v: String = env.get_string(&s)?.into();
        Ok(Some(v))
    }

    /// Call a static `String f(...)` that returns null on success or an error text.
    fn call_err(&self, name: &str, sig: &str, args: Vec<Arg>) -> Result<(), String> {
        self.with_env(Err("bridge unavailable".to_string()), |env, cls| {
            let vals = to_values(env, &args)?;
            let jv: Vec<JValue> = vals.iter().map(|v| v.borrow()).collect();
            let r = env.call_static_method(cls, name, sig, &jv)?.l()?;
            Ok(match Self::opt_string(env, r)? {
                None => Ok(()),
                Some(e) => Err(e),
            })
        })
    }
}

enum Arg {
    S(String),
    I(i32),
    J(i64),
}

enum Val<'a> {
    O(JObject<'a>),
    I(i32),
    J(i64),
}
impl<'a> Val<'a> {
    fn borrow(&self) -> JValue<'_, '_> {
        match self {
            Val::O(o) => JValue::Object(o),
            Val::I(i) => JValue::Int(*i),
            Val::J(j) => JValue::Long(*j),
        }
    }
}

fn to_values<'a>(env: &mut JNIEnv<'a>, args: &[Arg]) -> jni::errors::Result<Vec<Val<'a>>> {
    let mut out = Vec::with_capacity(args.len());
    for a in args {
        out.push(match a {
            Arg::S(s) => Val::O(JObject::from(env.new_string(s)?)),
            Arg::I(i) => Val::I(*i),
            Arg::J(j) => Val::J(*j),
        });
    }
    Ok(out)
}

const SIG_SS_S: &str = "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;";

impl Platform for JavaPlatform {
    fn send_sms(&self, addr: &str, body: &str) -> Result<(), String> {
        self.send_sms_on(addr, body, 0)
    }
    fn send_sms_on(&self, addr: &str, body: &str, sim: i32) -> Result<(), String> {
        self.call_err("sendSms", "(Ljava/lang/String;Ljava/lang/String;I)Ljava/lang/String;", vec![Arg::S(addr.into()), Arg::S(body.into()), Arg::I(sim)])
    }
    fn sims(&self) -> (Vec<hamgam_proto::msg::Sim>, i32) {
        #[derive(serde::Deserialize, Default)]
        #[serde(default)]
        struct R {
            items: Vec<hamgam_proto::msg::Sim>,
            default: i32,
        }
        self.with_env((Vec::new(), 0), |env, cls| {
            let r = env.call_static_method(cls, "sims", "()Ljava/lang/String;", &[])?.l()?;
            Ok(Self::opt_string(env, r)?
                .and_then(|s| serde_json::from_str::<R>(&s).ok())
                .map(|r| (r.items, r.default))
                .unwrap_or_default())
        })
    }
    fn contacts(&self) -> Vec<hamgam_proto::msg::Contact> {
        self.with_env(Vec::new(), |env, cls| {
            let r = env.call_static_method(cls, "contacts", "()Ljava/lang/String;", &[])?.l()?;
            Ok(Self::opt_string(env, r)?
                .and_then(|s| serde_json::from_str::<Vec<hamgam_proto::msg::Contact>>(&s).map_err(|e| log::warn(&format!("contacts json: {e}"))).ok())
                .unwrap_or_default())
        })
    }
    fn reply_notification(&self, key: &str, text: &str) -> Result<(), String> {
        self.call_err("replyNotification", SIG_SS_S, vec![Arg::S(key.into()), Arg::S(text.into())])
    }
    fn notification_action(&self, key: &str, idx: u32) -> Result<(), String> {
        self.call_err("notificationAction", "(Ljava/lang/String;I)Ljava/lang/String;", vec![Arg::S(key.into()), Arg::I(idx as i32)])
    }
    fn media(&self, key: &str, cmd: &str, pos: i64) -> Result<(), String> {
        self.call_err("mediaCommand", "(Ljava/lang/String;Ljava/lang/String;J)Ljava/lang/String;", vec![Arg::S(key.into()), Arg::S(cmd.into()), Arg::J(pos)])
    }
    fn dismiss_notification(&self, key: &str) {
        let _ = self.call_err("dismissNotification", "(Ljava/lang/String;)Ljava/lang/String;", vec![Arg::S(key.into())]);
    }
    fn query_sms(&self, since: i64, limit: u32) -> Vec<Sms> {
        self.with_env(Vec::new(), |env, cls| {
            let vals = to_values(env, &[Arg::J(since), Arg::I(limit as i32)])?;
            let jv: Vec<JValue> = vals.iter().map(|v| v.borrow()).collect();
            let r = env.call_static_method(cls, "querySms", "(JI)Ljava/lang/String;", &jv)?.l()?;
            Ok(Self::opt_string(env, r)?
                .and_then(|s| serde_json::from_str::<Vec<Sms>>(&s).map_err(|e| log::warn(&format!("sms json: {e}"))).ok())
                .unwrap_or_default())
        })
    }
    fn app_icon(&self, id: &str) -> Option<Vec<u8>> {
        self.with_env(None, |env, cls| {
            let vals = to_values(env, &[Arg::S(id.into())])?;
            let jv: Vec<JValue> = vals.iter().map(|v| v.borrow()).collect();
            let r = env.call_static_method(cls, "appIcon", "(Ljava/lang/String;)[B", &jv)?.l()?;
            if r.is_null() {
                return Ok(None);
            }
            let arr = JByteArray::from(r);
            Ok(Some(env.convert_byte_array(&arr)?))
        })
    }
    fn volume(&self) -> Option<Volume> {
        self.with_env(None, |env, cls| {
            let r = env.call_static_method(cls, "volume", "()Ljava/lang/String;", &[])?.l()?;
            Ok(Self::opt_string(env, r)?.and_then(|s| serde_json::from_str::<Volume>(&s).map_err(|e| log::warn(&format!("volume json: {e}"))).ok()))
        })
    }
    fn set_volume(&self, stream: &str, level: Option<i32>, mute: Option<bool>, ringer: Option<&str>) -> Result<(), String> {
        // -1 = leave unchanged (level/mute), "" = no ringer change.
        let mute = match mute {
            None => -1,
            Some(false) => 0,
            Some(true) => 1,
        };
        self.call_err(
            "setVolume",
            "(Ljava/lang/String;IILjava/lang/String;)Ljava/lang/String;",
            vec![Arg::S(stream.into()), Arg::I(level.map(|l| l.max(0)).unwrap_or(-1)), Arg::I(mute), Arg::S(ringer.unwrap_or("").into())],
        )
    }
    fn sms_mark_read(&self, addr: &str, name: &str) -> Result<(), String> {
        self.call_err("smsMarkRead", SIG_SS_S, vec![Arg::S(addr.into()), Arg::S(name.into())])
    }
    fn state_changed(&self) {
        self.with_env((), |env, cls| {
            env.call_static_method(cls, "stateChanged", "()V", &[])?;
            Ok(())
        })
    }
}

fn jstr(env: &mut JNIEnv, s: &JString) -> String {
    env.get_string(s).map(|s| s.into()).unwrap_or_default()
}

fn guard<T>(default: T, f: impl FnOnce() -> T + std::panic::UnwindSafe) -> T {
    std::panic::catch_unwind(f).unwrap_or_else(|_| {
        log::warn("panic caught at JNI boundary");
        default
    })
}

fn core() -> Option<Core> {
    CORE.lock().ok().and_then(|c| c.clone())
}

#[no_mangle]
pub extern "system" fn Java_ir_hamgam_Native_start<'l>(mut env: JNIEnv<'l>, _c: JClass<'l>, dir: JString<'l>, name: JString<'l>) -> jboolean {
    let dir = jstr(&mut env, &dir);
    let name = jstr(&mut env, &name);
    if let Some(c) = core() {
        c.set_name(name);
        return JNI_TRUE;
    }
    let vm = match env.get_java_vm() {
        Ok(v) => v,
        Err(_) => return JNI_FALSE,
    };
    // FindClass here, on a Java thread, so the app class loader is used.
    let bridge = match env.find_class("ir/hamgam/Bridge").and_then(|c| env.new_global_ref(c)) {
        Ok(b) => b,
        Err(e) => {
            log::warn(&format!("Bridge class missing: {e}"));
            return JNI_FALSE;
        }
    };
    let platform = Box::new(JavaPlatform { vm, bridge });
    match Core::start(dir.into(), name, platform, hamgam_proto::TCP_PORT, hamgam_proto::DISCOVERY_PORT) {
        Ok(c) => {
            *CORE.lock().unwrap() = Some(c);
            JNI_TRUE
        }
        Err(e) => {
            log::warn(&format!("core start failed: {e}"));
            JNI_FALSE
        }
    }
}

#[no_mangle]
pub extern "system" fn Java_ir_hamgam_Native_stop<'l>(_env: JNIEnv<'l>, _c: JClass<'l>) {
    guard((), || {
        if let Some(c) = CORE.lock().unwrap().take() {
            c.stop();
        }
    })
}

#[no_mangle]
pub extern "system" fn Java_ir_hamgam_Native_postNotification<'l>(mut env: JNIEnv<'l>, _c: JClass<'l>, json: JString<'l>) {
    let s = jstr(&mut env, &json);
    guard((), move || match serde_json::from_str::<Notification>(&s) {
        Ok(n) => {
            if let Some(c) = core() {
                c.post_notification(n)
            }
        }
        Err(e) => log::warn(&format!("notification json: {e}")),
    })
}

#[no_mangle]
pub extern "system" fn Java_ir_hamgam_Native_removeNotification<'l>(mut env: JNIEnv<'l>, _c: JClass<'l>, key: JString<'l>) {
    let k = jstr(&mut env, &key);
    guard((), move || {
        if let Some(c) = core() {
            c.remove_notification(&k)
        }
    })
}

#[no_mangle]
pub extern "system" fn Java_ir_hamgam_Native_resetNotifications<'l>(mut env: JNIEnv<'l>, _c: JClass<'l>, json: JString<'l>) {
    let s = jstr(&mut env, &json);
    guard((), move || {
        if let (Some(c), Ok(v)) = (core(), serde_json::from_str::<Vec<Notification>>(&s)) {
            c.reset_notifications(v)
        }
    })
}

#[no_mangle]
pub extern "system" fn Java_ir_hamgam_Native_smsReceived<'l>(mut env: JNIEnv<'l>, _c: JClass<'l>, json: JString<'l>) {
    let s = jstr(&mut env, &json);
    guard((), move || match serde_json::from_str::<Sms>(&s) {
        Ok(m) => {
            if let Some(c) = core() {
                c.sms_received(m)
            }
        }
        Err(e) => log::warn(&format!("sms json: {e}")),
    })
}

#[no_mangle]
pub extern "system" fn Java_ir_hamgam_Native_battery<'l>(_env: JNIEnv<'l>, _c: JClass<'l>, level: jint, charging: jboolean) {
    guard((), move || {
        if let Some(c) = core() {
            c.battery(level.clamp(0, 100) as u8, charging != 0)
        }
    })
}

#[no_mangle]
pub extern "system" fn Java_ir_hamgam_Native_volume<'l>(mut env: JNIEnv<'l>, _c: JClass<'l>, json: JString<'l>) {
    let s = jstr(&mut env, &json);
    guard((), move || match serde_json::from_str::<Volume>(&s) {
        Ok(v) => {
            if let Some(c) = core() {
                c.volume_changed(v)
            }
        }
        Err(e) => log::warn(&format!("volume json: {e}")),
    })
}

fn ret_string(env: &mut JNIEnv, s: String) -> jstring {
    env.new_string(s).map(|s| s.into_raw()).unwrap_or(std::ptr::null_mut())
}

#[no_mangle]
pub extern "system" fn Java_ir_hamgam_Native_startPairing<'l>(mut env: JNIEnv<'l>, _c: JClass<'l>) -> jstring {
    let code = guard(String::new(), || core().map(|c| c.start_pairing()).unwrap_or_default());
    ret_string(&mut env, code)
}

#[no_mangle]
pub extern "system" fn Java_ir_hamgam_Native_cancelPairing<'l>(_env: JNIEnv<'l>, _c: JClass<'l>) {
    guard((), || {
        if let Some(c) = core() {
            c.cancel_pairing()
        }
    })
}

#[no_mangle]
pub extern "system" fn Java_ir_hamgam_Native_status<'l>(mut env: JNIEnv<'l>, _c: JClass<'l>) -> jstring {
    let s = guard("{}".to_string(), || core().map(|c| c.status_json()).unwrap_or_else(|| "{\"running\":false}".into()));
    ret_string(&mut env, s)
}

#[no_mangle]
pub extern "system" fn Java_ir_hamgam_Native_unpair<'l>(mut env: JNIEnv<'l>, _c: JClass<'l>, id: JString<'l>) -> jboolean {
    let id = jstr(&mut env, &id);
    let ok = guard(false, move || core().map(|c| c.unpair(&id)).unwrap_or(false));
    if ok {
        JNI_TRUE
    } else {
        JNI_FALSE
    }
}

#[no_mangle]
pub extern "system" fn Java_ir_hamgam_Native_connectedCount<'l>(_env: JNIEnv<'l>, _c: JClass<'l>) -> jint {
    guard(0, || core().map(|c| c.connected_count() as jint).unwrap_or(0))
}
