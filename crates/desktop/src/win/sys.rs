//! Small Win32 helpers: single instance, registry (autostart, toast identity).

use std::sync::atomic::{AtomicUsize, Ordering};
use windows::core::{Interface, HSTRING, PCWSTR};
use windows::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE, HWND, WAIT_OBJECT_0};
use windows::Win32::Security::{PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES};
use windows::Win32::System::Registry::{RegDeleteKeyValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ};
use windows::Win32::System::Threading::{CreateEventW, CreateMutexW, OpenEventW, SetEvent, WaitForSingleObject, EVENT_MODIFY_STATE, INFINITE};

pub const AUMID: &str = "Hamgam.Desktop";
const MUTEX: &str = "Local\\Hamgam.Desktop.Instance";
const SHOW_EVENT: &str = "Local\\Hamgam.Desktop.Show";
const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";

/// Named-object security for the instance mutex and the show event: any
/// signed-in user of this session at any integrity level may signal it, so
/// a normal launch can still wake a copy that was started elevated.
fn shared_sa() -> Option<SECURITY_ATTRIBUTES> {
    use windows::Win32::Security::Authorization::{ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1};
    let mut psd = PSECURITY_DESCRIPTOR::default();
    unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(&HSTRING::from("D:(A;;GA;;;AU)(A;;GA;;;SY)S:(ML;;NW;;;LW)"), SDDL_REVISION_1, &mut psd, None).ok()?;
    }
    // Leaked on purpose: used for objects that live as long as the process.
    Some(SECURITY_ATTRIBUTES { nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: psd.0, bInheritHandle: false.into() })
}

/// Handle of the show event (first instance only), as usize.
static SHOW_HANDLE: AtomicUsize = AtomicUsize::new(0);

const ACK_EVENT: &str = "Local\\Hamgam.Desktop.ShowAck";

/// Append one line to %APPDATA%\\Hamgam\\hamgam.log (kept under 256 KB).
pub fn log(msg: &str) {
    use std::io::Write;
    let Some(dir) = std::env::var_os("APPDATA").map(std::path::PathBuf::from) else { return };
    let dir = dir.join("Hamgam");
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("hamgam.log");
    if std::fs::metadata(&path).map(|m| m.len() > 256 * 1024).unwrap_or(false) {
        let _ = std::fs::rename(&path, dir.join("hamgam.old.log"));
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let _ = writeln!(f, "{t} [{}] {msg}", std::process::id());
    }
}

/// Log native crashes (access violation etc.), which skip the panic hook.
pub fn install_crash_logger() {
    use windows::Win32::System::Diagnostics::Debug::{SetUnhandledExceptionFilter, EXCEPTION_POINTERS};
    unsafe extern "system" fn filter(info: *const EXCEPTION_POINTERS) -> i32 {
        let (code, addr) = unsafe {
            info.as_ref().and_then(|i| i.ExceptionRecord.as_ref()).map(|r| (r.ExceptionCode.0 as u32, r.ExceptionAddress as usize)).unwrap_or((0, 0))
        };
        let base = unsafe { windows::Win32::System::LibraryLoader::GetModuleHandleW(None).map(|h| h.0 as usize).unwrap_or(0) };
        log(&format!("NATIVE CRASH code=0x{code:08x} addr=0x{addr:x} exe_base=0x{base:x} rva=0x{:x}", addr.wrapping_sub(base)));
        fatal(&format!("همگام بسته شد (خطای 0x{code:08x}). لطفاً فایل hamgam.log را از پوشهٔ %APPDATA%\\Hamgam بفرستید."));
        0 // EXCEPTION_CONTINUE_SEARCH
    }
    unsafe {
        SetUnhandledExceptionFilter(Some(filter));
    }
}

fn create_instance_mutex(sa_ptr: Option<*const SECURITY_ATTRIBUTES>) -> (bool, Option<HANDLE>) {
    use windows::Win32::Foundation::ERROR_ACCESS_DENIED;
    unsafe {
        let m = CreateMutexW(sa_ptr, false, &HSTRING::from(MUTEX));
        // Read the last error before any other call can overwrite it.
        match m {
            Ok(h) => (GetLastError() == ERROR_ALREADY_EXISTS, Some(h)),
            // Exists but made by an elevated copy without our DACL.
            Err(e) => (e.code() == ERROR_ACCESS_DENIED.to_hresult(), None),
        }
    }
}

/// True when this is the first instance. A second instance hands its
/// foreground right to the first one, asks it to show its window (unless it
/// was itself started `--hidden`, e.g. by autostart) and returns false.
/// When the running copy does not answer (an older build, or one that hung),
/// it is closed and this launch takes over, so opening Hamgam always works.
pub fn single_instance(hidden: bool) -> bool {
    let sa = shared_sa();
    let sa_ptr = sa.as_ref().map(|s| s as *const SECURITY_ATTRIBUTES);
    let (mut exists, mut handle) = create_instance_mutex(sa_ptr);
    if exists {
        if let Some(h) = handle.take() {
            unsafe { let _ = CloseHandle(h); }
        }
        if hidden {
            log("second launch (--hidden): exit");
            return false;
        }
        if wake_first() {
            log("second launch: woke running copy");
            return false;
        }
        log("running copy did not answer: closing it and taking over");
        kill_other_copies();
        std::thread::sleep(std::time::Duration::from_millis(400));
        let r = create_instance_mutex(sa_ptr);
        exists = r.0;
        handle = r.1;
        if exists {
            log("takeover failed: mutex still held");
            fatal("نسخهٔ دیگری از همگام در حال اجراست ولی پاسخ نمی‌دهد. از Task Manager برنامهٔ Hamgam را ببندید و دوباره باز کنید.");
            return false;
        }
    }
    unsafe {
        // Create the show event right away so a fast second launch finds it.
        let ev = CreateEventW(sa_ptr, false, false, &HSTRING::from(SHOW_EVENT)).or_else(|_| CreateEventW(None, false, false, &HSTRING::from(SHOW_EVENT)));
        match ev {
            Ok(ev) => SHOW_HANDLE.store(ev.0 as usize, Ordering::SeqCst),
            Err(e) => log(&format!("show event: {e}")),
        }
        if let Ok(a) = CreateEventW(sa_ptr, false, false, &HSTRING::from(ACK_EVENT)).or_else(|_| CreateEventW(None, false, false, &HSTRING::from(ACK_EVENT))) {
            ACK_HANDLE.store(a.0 as usize, Ordering::SeqCst);
        }
    }
    // Keep the mutex handle open for the life of the process.
    let _keep = handle; // HANDLE is Copy: never closed, lives with the process
    true
}

static ACK_HANDLE: AtomicUsize = AtomicUsize::new(0);

/// Called by the first instance's UI thread once a show request was handled.
pub fn ack_show() {
    let raw = ACK_HANDLE.load(Ordering::SeqCst);
    if raw != 0 {
        unsafe { let _ = SetEvent(HANDLE(raw as *mut _)); }
    }
}

/// Signal the running copy and wait for its UI thread to answer.
fn wake_first() -> bool {
    use windows::Win32::System::Threading::SYNCHRONIZATION_SYNCHRONIZE;
    use windows::Win32::UI::WindowsAndMessaging::{AllowSetForegroundWindow, ASFW_ANY};
    unsafe {
        // We are the process the user just started, so we hold the
        // foreground right; pass it on, or the other copy's window would
        // open behind the current app (looks like "nothing happened").
        let _ = AllowSetForegroundWindow(ASFW_ANY);
        // The first copy may still be starting: retry for ~3 s.
        for _ in 0..20 {
            if let Ok(h) = OpenEventW(EVENT_MODIFY_STATE, false, &HSTRING::from(SHOW_EVENT)) {
                let ack = OpenEventW(SYNCHRONIZATION_SYNCHRONIZE, false, &HSTRING::from(ACK_EVENT)).ok();
                let _ = SetEvent(h);
                let _ = CloseHandle(h);
                let Some(ack) = ack else {
                    // Older build without the answer channel: it can't confirm.
                    return false;
                };
                let r = WaitForSingleObject(ack, 3000);
                let _ = CloseHandle(ack);
                return r == WAIT_OBJECT_0;
            }
            std::thread::sleep(std::time::Duration::from_millis(150));
        }
        false
    }
}

/// Terminate every other Hamgam.exe of this user (same file name).
fn kill_other_copies() {
    use windows::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS};
    use windows::Win32::System::Threading::{OpenProcess, TerminateProcess, PROCESS_TERMINATE};
    let me = std::process::id();
    let name = std::env::current_exe().ok().and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_lowercase())).unwrap_or_else(|| "hamgam.exe".into());
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return };
        let mut e = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut ok = Process32FirstW(snap, &mut e).is_ok();
        while ok {
            let n = e.szExeFile.iter().position(|&c| c == 0).unwrap_or(e.szExeFile.len());
            let exe = String::from_utf16_lossy(&e.szExeFile[..n]).to_lowercase();
            if exe == name && e.th32ProcessID != me {
                if let Ok(h) = OpenProcess(PROCESS_TERMINATE, false, e.th32ProcessID) {
                    let _ = TerminateProcess(h, 1);
                    let _ = CloseHandle(h);
                    log(&format!("terminated stale copy {}", e.th32ProcessID));
                }
            }
            ok = Process32NextW(snap, &mut e).is_ok();
        }
        let _ = CloseHandle(snap);
    }
}

/// Calls `f` every time a second instance asks us to show the window.
pub fn on_show_request(f: impl Fn() + Send + 'static) {
    let raw = SHOW_HANDLE.load(Ordering::SeqCst);
    if raw == 0 {
        return;
    }
    std::thread::spawn(move || loop {
        let h = HANDLE(raw as *mut _);
        let r = unsafe { WaitForSingleObject(h, INFINITE) };
        if r == WAIT_OBJECT_0 {
            f();
        } else {
            return;
        }
    });
}

/// Bring a window to the front and give it the keyboard, even when this
/// process is not the foreground one (tray click, second launch). Returns
/// whether it ended up in the foreground; if not, it is at least on top and
/// its taskbar button flashes.
pub fn force_foreground(hwnd: isize) -> bool {
    use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
    use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
    use windows::Win32::UI::WindowsAndMessaging::{
        BringWindowToTop, FlashWindowEx, GetForegroundWindow, GetWindowThreadProcessId, IsIconic, SetForegroundWindow, SetWindowPos, ShowWindow, FLASHWINFO, FLASHW_TIMERNOFG, FLASHW_TRAY,
        HWND_NOTOPMOST, HWND_TOPMOST, SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW, SW_RESTORE, SW_SHOW,
    };
    let h = HWND(hwnd as *mut core::ffi::c_void);
    unsafe {
        let _ = ShowWindow(h, if IsIconic(h).as_bool() { SW_RESTORE } else { SW_SHOW });
        let fg = GetForegroundWindow();
        if fg == h {
            return true;
        }
        let me = GetCurrentThreadId();
        let other = if fg.is_invalid() { 0 } else { GetWindowThreadProcessId(fg, None) };
        let attached = other != 0 && other != me && AttachThreadInput(me, other, true).as_bool();
        let _ = BringWindowToTop(h);
        let _ = SetForegroundWindow(h);
        let _ = SetFocus(Some(h));
        if attached {
            let _ = AttachThreadInput(me, other, false);
        }
        if GetForegroundWindow() == h {
            return true;
        }
        // Not allowed to take the foreground: still put it on top of the
        // z-order so it is visible, and flash the taskbar button.
        let _ = SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW);
        let _ = SetWindowPos(h, Some(HWND_NOTOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW);
        let fi = FLASHWINFO { cbSize: std::mem::size_of::<FLASHWINFO>() as u32, hwnd: h, dwFlags: FLASHW_TRAY | FLASHW_TIMERNOFG, uCount: 0, dwTimeout: 0 };
        let _ = FlashWindowEx(&fi);
        false
    }
}

/// System double-click interval.
pub fn double_click_ms() -> u64 {
    let t = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime() };
    (t as u64).clamp(200, 900)
}

/// Apps use the dark theme (Settings > Personalization > Colors).
pub fn system_dark() -> bool {
    use windows::Win32::System::Registry::{RegGetValueW, RRF_RT_REG_DWORD};
    let mut v: u32 = 1;
    let mut n = 4u32;
    let r = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            &HSTRING::from("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            &HSTRING::from("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut v as *mut u32 as *mut _),
            Some(&mut n),
        )
    };
    r.is_ok() && v == 0
}

/// A VT_LPWSTR PROPVARIANT borrowing `buf` (keep `buf` alive while used;
/// do not PropVariantClear it).
fn pv_str(buf: &[u16]) -> windows::Win32::System::Com::StructuredStorage::PROPVARIANT {
    use windows::Win32::System::Com::StructuredStorage::{PROPVARIANT, PROPVARIANT_0, PROPVARIANT_0_0, PROPVARIANT_0_0_0};
    use windows::Win32::System::Variant::VT_LPWSTR;
    PROPVARIANT {
        Anonymous: PROPVARIANT_0 {
            Anonymous: std::mem::ManuallyDrop::new(PROPVARIANT_0_0 {
                vt: VT_LPWSTR,
                wReserved1: 0,
                wReserved2: 0,
                wReserved3: 0,
                Anonymous: PROPVARIANT_0_0_0 { pwszVal: windows::core::PWSTR(buf.as_ptr() as *mut u16) },
            }),
        },
    }
}

fn pv_read(pv: &windows::Win32::System::Com::StructuredStorage::PROPVARIANT) -> Option<String> {
    use windows::Win32::System::Variant::VT_LPWSTR;
    unsafe {
        let inner = &pv.Anonymous.Anonymous;
        if inner.vt != VT_LPWSTR || inner.Anonymous.pwszVal.is_null() {
            return None;
        }
        inner.Anonymous.pwszVal.to_string().ok()
    }
}

/// Give the main window our AppUserModelID and a relaunch command, so a
/// taskbar pin made from the running window starts Hamgam.exe (which then
/// wakes this instance) and the pin and the window share one button.
#[allow(dead_code)]
pub fn set_window_identity(hwnd: isize) {
    use windows::Win32::Storage::EnhancedStorage::{PKEY_AppUserModel_ID, PKEY_AppUserModel_RelaunchCommand, PKEY_AppUserModel_RelaunchDisplayNameResource, PKEY_AppUserModel_RelaunchIconResource};
    use windows::Win32::UI::Shell::PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow};
    let Ok(exe) = std::env::current_exe() else { return };
    let exe = exe.to_string_lossy().to_string();
    let id = wide(AUMID);
    let cmd = wide(&format!("\"{exe}\""));
    let name = wide("همگام");
    let icon = wide(&format!("{exe},0"));
    unsafe {
        let Ok(store) = SHGetPropertyStoreForWindow::<IPropertyStore>(HWND(hwnd as *mut core::ffi::c_void)) else { return };
        let _ = store.SetValue(&PKEY_AppUserModel_ID, &pv_str(&id));
        let _ = store.SetValue(&PKEY_AppUserModel_RelaunchCommand, &pv_str(&cmd));
        let _ = store.SetValue(&PKEY_AppUserModel_RelaunchDisplayNameResource, &pv_str(&name));
        let _ = store.SetValue(&PKEY_AppUserModel_RelaunchIconResource, &pv_str(&icon));
        let _ = store.Commit();
    }
}

/// Stamp our AppUserModelID on the Start-menu shortcut and on taskbar pins
/// that point at this exe, so clicking them while Hamgam runs activates its
/// window button instead of looking like a different app. Runs on its own
/// COM thread; touches only .lnk files whose target is this exe.
#[allow(dead_code)]
pub fn fix_shortcuts() {
    std::thread::spawn(|| {
        use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, IPersistFile, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, STGM_READWRITE};
        use windows::Win32::System::Com::StructuredStorage::PropVariantClear;
        use windows::Win32::Storage::EnhancedStorage::PKEY_AppUserModel_ID;
        use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
        use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
        let Ok(exe) = std::env::current_exe() else { return };
        let exe_l = exe.to_string_lossy().to_lowercase();
        let Some(appdata) = std::env::var_os("APPDATA").map(std::path::PathBuf::from) else { return };
        let mut links = vec![appdata.join("Microsoft\\Windows\\Start Menu\\Programs\\همگام.lnk")];
        if let Ok(rd) = std::fs::read_dir(appdata.join("Microsoft\\Internet Explorer\\Quick Launch\\User Pinned\\TaskBar")) {
            links.extend(rd.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().map(|x| x.eq_ignore_ascii_case("lnk")).unwrap_or(false)));
        }
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            for lnk in links.into_iter().filter(|p| p.exists()) {
                let r: windows::core::Result<()> = (|| {
                    let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
                    let pf: IPersistFile = link.cast()?;
                    let path = HSTRING::from(lnk.as_os_str());
                    pf.Load(&path, STGM_READWRITE)?;
                    let mut buf = [0u16; 1024];
                    link.GetPath(&mut buf, std::ptr::null_mut(), 0)?;
                    let n = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
                    if String::from_utf16_lossy(&buf[..n]).to_lowercase() != exe_l {
                        return Ok(());
                    }
                    let store: IPropertyStore = link.cast()?;
                    let mut cur = store.GetValue(&PKEY_AppUserModel_ID)?;
                    let same = pv_read(&cur).as_deref() == Some(AUMID);
                    let _ = PropVariantClear(&mut cur);
                    if same {
                        return Ok(());
                    }
                    let id = wide(AUMID);
                    store.SetValue(&PKEY_AppUserModel_ID, &pv_str(&id))?;
                    store.Commit()?;
                    pf.Save(PCWSTR::null(), true)?;
                    Ok(())
                })();
                if let Err(e) = r {
                    eprintln!("shortcut {}: {e}", lnk.display());
                }
            }
        }
    });
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn set_string(subkey: &str, name: &str, value: &str) -> bool {
    let data = wide(value);
    unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            &HSTRING::from(subkey),
            &HSTRING::from(name),
            REG_SZ.0,
            Some(data.as_ptr() as *const _),
            (data.len() * 2) as u32,
        )
        .is_ok()
    }
}

/// Register the toast identity for this unpackaged app (display name and icon).
pub fn register_aumid(display_name: &str, icon_png: &std::path::Path) {
    let key = format!("Software\\Classes\\AppUserModelId\\{AUMID}");
    set_string(&key, "DisplayName", display_name);
    set_string(&key, "IconUri", &icon_png.to_string_lossy());
    set_string(&key, "IconBackgroundColor", "FF2F6BFF");
    unsafe {
        let _ = windows::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID(&HSTRING::from(AUMID));
    }
}

pub fn set_autostart(on: bool) {
    if on {
        if let Ok(exe) = std::env::current_exe() {
            set_string(RUN_KEY, "Hamgam", &format!("\"{}\" --hidden", exe.display()));
        }
    } else {
        unsafe {
            let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(RUN_KEY), &HSTRING::from("Hamgam"));
        }
    }
}

/// Blocking error box (used when WebView2 is missing).
pub fn fatal(text: &str) {
    use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK, MB_RTLREADING, MB_RIGHT};
    unsafe {
        MessageBoxW(None, &HSTRING::from(text), &HSTRING::from("همگام"), MB_OK | MB_ICONERROR | MB_RTLREADING | MB_RIGHT);
    }
}

/// Work area of the primary monitor (screen minus taskbar), physical px:
/// (left, top, right, bottom).
pub fn work_area() -> Option<(i32, i32, i32, i32)> {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPI_GETWORKAREA, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS};
    let mut r = RECT::default();
    unsafe { SystemParametersInfoW(SPI_GETWORKAREA, 0, Some(&mut r as *mut RECT as *mut core::ffi::c_void), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)).ok()? };
    Some((r.left, r.top, r.right, r.bottom))
}

/// Windows' own "new notification" sound, asynchronously.
pub fn play_alert() {
    use windows::Win32::Media::Audio::{PlaySoundW, SND_ALIAS, SND_ASYNC, SND_NODEFAULT};
    unsafe {
        let _ = PlaySoundW(&HSTRING::from("Notification.Default"), None, SND_ALIAS | SND_ASYNC | SND_NODEFAULT);
    }
}

/// Show or hide a window without activating it (the popup must never
/// steal focus from what the user is typing in).
pub fn show_passive(hwnd: isize, show: bool) {
    use windows::Win32::UI::WindowsAndMessaging::{SetWindowPos, ShowWindow, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SW_HIDE, SW_SHOWNOACTIVATE};
    let h = HWND(hwnd as *mut core::ffi::c_void);
    unsafe {
        if show {
            let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
            let _ = SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        } else {
            let _ = ShowWindow(h, SW_HIDE);
        }
    }
}
