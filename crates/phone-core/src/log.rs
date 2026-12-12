//! Minimal logging: logcat on Android, stderr elsewhere. No dependencies.

#[cfg(target_os = "android")]
mod imp {
    use std::ffi::CString;
    #[link(name = "log")]
    extern "C" {
        fn __android_log_write(prio: i32, tag: *const std::ffi::c_char, text: *const std::ffi::c_char) -> i32;
    }
    pub fn write(prio: i32, msg: &str) {
        let tag = c"Hamgam";
        if let Ok(text) = CString::new(msg.replace('\0', "")) {
            unsafe {
                __android_log_write(prio, tag.as_ptr(), text.as_ptr());
            }
        }
    }
}

#[cfg(not(target_os = "android"))]
mod imp {
    pub fn write(prio: i32, msg: &str) {
        if std::env::var_os("HAMGAM_LOG").is_some() || prio >= 5 {
            eprintln!("[hamgam] {msg}");
        }
    }
}

pub fn info(msg: &str) {
    imp::write(4, msg)
}
pub fn warn(msg: &str) {
    imp::write(5, msg)
}
