//! Windows shell: tray icon, the inbox window (WebView2), toasts, and the
//! glue between the UI and the laptop engine.

mod sys;
mod toast;

use hamgam_client::{Client, ConnState, Event as Core, PairError};
use hamgam_desktop::{escape, parse_args, Effect, Model, Settings};
use hamgam_proto::msg::normalize_addr;
use hamgam_proto::now_ms;
use serde_json::{json, Value};
use std::borrow::Cow;
use std::path::PathBuf;
use tao::event::{Event, StartCause, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::window::{Icon as WinIcon, Theme, Window, WindowBuilder};
use toast::{tag_for, Toast, Toaster};
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon as TrayIcon, MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use wry::http::{header::CONTENT_TYPE, Response};
use wry::{WebView, WebViewBuilder};

const INDEX: &[u8] = include_bytes!("../../ui/index.html");
const CSS: &[u8] = include_bytes!("../../ui/app.css");
const JS: &[u8] = include_bytes!("../../ui/app.js");
const FONT: &[u8] = include_bytes!("../../ui/Vazirmatn.woff2");
const ICON_PNG: &[u8] = include_bytes!("../../ui/icon.png");
const TOAST_LOGO: &[u8] = include_bytes!("../../res/toast-logo.png");
const TRAY_RGBA: &[u8] = include_bytes!("../../res/tray-32.rgba");
const APP_RGBA: &[u8] = include_bytes!("../../res/app-64.rgba");
const URL: &str = "http://hamgam.localhost/index.html";
/// Page background of the UI per theme (app.css `--page`), painted by the
/// window and the WebView before the first frame so opening never flashes.
const BG_DARK: (u8, u8, u8) = (0x0a, 0x0b, 0x0d);
const BG_LIGHT: (u8, u8, u8) = (0xe6, 0xe9, 0xef);
/// Longest wait for the page's `ready` before showing a fresh window anyway.
const FIRST_PAINT_WAIT: std::time::Duration = std::time::Duration::from_millis(900);

#[derive(Debug)]
enum UserEvent {
    Core(Core),
    Ipc(String),
    Tray(TrayIconEvent),
    Menu(MenuEvent),
    Toast(toast::Activation),
    Show,
    PopupIpc(String),
}

/// Hamgam's own new-message popup: a frameless, transparent, topmost
/// window in the corner above the taskbar. Built on demand and dropped a
/// little after it closes, so it costs nothing while idle.
struct Popup {
    window: Window,
    webview: Option<WebView>,
    ready: bool,
    shown: bool,
    queue: Vec<Value>,
    drop_at: Option<std::time::Instant>,
}

const POPUP_URL: &str = "http://hamgam.localhost/index.html?popup=1";
const POPUP_W: f64 = 392.0;
const POPUP_H: f64 = 212.0;

struct App {
    dir: PathBuf,
    client: Client,
    model: Model,
    settings: Settings,
    window: Window,
    webview: Option<WebView>,
    web_ctx: wry::WebContext,
    icons_dir: PathBuf,
    proxy: tao::event_loop::EventLoopProxy<UserEvent>,
    tray: Option<tray_icon::TrayIcon>,
    toaster: &'static Toaster,
    ui_ready: bool,
    menu_open: tray_icon::menu::MenuId,
    menu_quit: tray_icon::menu::MenuId,
    popup: Option<Popup>,
    /// Popup items waiting for the event loop to build the window.
    want_popup: Vec<Value>,
    /// Current UI theme (for the pre-paint background).
    dark: bool,
    /// A fresh WebView is loading: show the window on `ready` or at this deadline.
    pending_show: Option<std::time::Instant>,
    /// When the main window last lost focus (a tray click steals it first).
    last_blur: Option<std::time::Instant>,
    last_tray_click: Option<std::time::Instant>,
}

pub fn run() {
    std::panic::set_hook(Box::new(|info| {
        let msg = format!("panic: {info}");
        sys::log(&msg);
        sys::fatal(&format!("همگام با خطا روبه‌رو شد و بسته می‌شود.\n\n{msg}\n\nجزئیات در %APPDATA%\\Hamgam\\hamgam.log"));
    }));
    let hidden = std::env::args().any(|a| a == "--hidden");
    sys::install_crash_logger();
    sys::log(&format!("start hidden={hidden} exe={:?}", std::env::current_exe().ok()));
    if !sys::single_instance(hidden) {
        return;
    }
    let dir = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(".")).join("Hamgam");
    let _ = std::fs::create_dir_all(&dir);
    let logo = dir.join("hamgam-logo.png");
    if !logo.exists() {
        let _ = std::fs::write(&logo, TOAST_LOGO);
    }
    sys::log("step: aumid");
    sys::register_aumid("همگام", &logo);
    sys::log("step: settings");

    let settings = Settings::load(&dir.join("settings.json"));
    sys::set_autostart(settings.autostart);
    let dark = match settings.theme.as_str() {
        "light" => false,
        "dark" => true,
        _ => sys::system_dark(),
    };

    sys::log("step: event loop");
    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    // Background sources -> event loop.
    {
        let p = proxy.clone();
        TrayIconEvent::set_event_handler(Some(move |e| {
            let _ = p.send_event(UserEvent::Tray(e));
        }));
        let p = proxy.clone();
        MenuEvent::set_event_handler(Some(move |e| {
            let _ = p.send_event(UserEvent::Menu(e));
        }));
        let p = proxy.clone();
        sys::on_show_request(move || {
            let _ = p.send_event(UserEvent::Show);
        });
    }
    let p = proxy.clone();
    let toaster: &'static Toaster = Box::leak(Box::new(Toaster::new(move |a| {
        let _ = p.send_event(UserEvent::Toast(a));
    })));

    sys::log("step: window");
    let window = WindowBuilder::new()
        .with_title("همگام")
        .with_inner_size(tao::dpi::LogicalSize::new(1080.0, 700.0))
        .with_min_inner_size(tao::dpi::LogicalSize::new(720.0, 500.0))
        .with_window_icon(WinIcon::from_rgba(APP_RGBA.to_vec(), 64, 64).ok())
        .with_theme(Some(if dark { Theme::Dark } else { Theme::Light }))
        .with_background_color(rgba(dark))
        .with_visible(false)
        .build(&event_loop)
        .expect("window");
    // Per-window AUMID (set_window_identity) and shortcut rewriting
    // (fix_shortcuts) are off: the process-wide AUMID covers taskbar
    // grouping, and these COM calls were the prime suspect for a silent
    // start-up crash on 2026-12-12.
    sys::log("step: webview");

    let mut web_ctx = wry::WebContext::new(Some(dir.join("webview")));
    let icons_dir = dir.join("icons");
    let initial_webview = if hidden {
        None
    } else {
        match build_webview(&window, &mut web_ctx, &proxy, &icons_dir, false, bg(dark)) {
            Some(w) => Some(w),
            None => {
                sys::fatal("برای اجرای همگام، «Microsoft Edge WebView2 Runtime» لازم است. آن را از سایت مایکروسافت نصب کنید و دوباره همگام را باز کنید.");
                return;
            }
        }
    };

    sys::log("step: engine");
    let p = proxy.clone();
    let name = std::env::var("COMPUTERNAME").unwrap_or_else(|_| "Windows".into());
    let client = Client::start(dir.clone(), name, std::sync::Arc::new(move |e| {
        let _ = p.send_event(UserEvent::Core(e));
    }))
    .expect("engine");

    sys::log("step: tray");
    let menu = Menu::new();
    let open = MenuItem::new("باز کردن همگام", true, None);
    let quit = MenuItem::new("خروج", true, None);
    let _ = menu.append_items(&[&open, &PredefinedMenuItem::separator(), &quit]);
    let tray = TrayIconBuilder::new()
        .with_icon(TrayIcon::from_rgba(TRAY_RGBA.to_vec(), 32, 32).expect("tray icon"))
        .with_tooltip("همگام")
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .build()
        .ok();

    let mut app = App {
        dir,
        client,
        model: Model::new(),
        settings,
        window,
        webview: initial_webview,
        web_ctx,
        icons_dir,
        proxy: proxy.clone(),
        tray,
        toaster,
        ui_ready: false,
        menu_open: open.id().clone(),
        menu_quit: quit.id().clone(),
        popup: None,
        want_popup: Vec::new(),
        dark,
        pending_show: None,
        last_blur: None,
        last_tray_click: None,
    };
    sys::log("step: show");
    if !hidden {
        app.show();
    }
    sys::log("step: run loop");

    event_loop.run(move |event, target, flow| {
        *flow = ControlFlow::Wait;
        let main_id = app.window.id();
        match event {
            Event::NewEvents(StartCause::Init) => sys::log("loop: init"),
            Event::WindowEvent { window_id, event: WindowEvent::CloseRequested, .. } if window_id == main_id => app.hide(),
            Event::WindowEvent { window_id, event: WindowEvent::Focused(true), .. } if window_id == main_id => app.on_focus(),
            Event::WindowEvent { window_id, event: WindowEvent::Focused(false), .. } if window_id == main_id => app.last_blur = Some(std::time::Instant::now()),
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => app.popup_hide(),
            Event::UserEvent(UserEvent::PopupIpc(s)) => {
                if let Ok(v) = serde_json::from_str::<Value>(&s) {
                    app.on_popup_ipc(v);
                }
            }
            Event::UserEvent(UserEvent::Core(e)) => app.on_core(e),
            Event::UserEvent(UserEvent::Ipc(s)) => {
                if let Ok(v) = serde_json::from_str::<Value>(&s) {
                    if app.on_ipc(v) {
                        *flow = ControlFlow::Exit;
                    }
                }
            }
            Event::UserEvent(UserEvent::Tray(TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. })) => app.tray_click(),
            Event::UserEvent(UserEvent::Tray(TrayIconEvent::DoubleClick { button: MouseButton::Left, .. })) => {
                app.last_tray_click = Some(std::time::Instant::now());
                app.show();
            }
            Event::UserEvent(UserEvent::Tray(_)) => {}
            Event::UserEvent(UserEvent::Menu(m)) => {
                if m.id == app.menu_quit {
                    app.client.stop();
                    app.tray.take();
                    *flow = ControlFlow::Exit;
                } else if m.id == app.menu_open {
                    app.show();
                }
            }
            Event::UserEvent(UserEvent::Toast(a)) => app.on_toast(a),
            Event::UserEvent(UserEvent::Show) => {
                app.show();
                sys::ack_show();
            }
            _ => {}
        }
        app.popup_tick(target);
        if app.pending_show.map(|t| std::time::Instant::now() >= t).unwrap_or(false) {
            app.reveal();
        }
        if *flow != ControlFlow::Exit {
            let next = [app.popup.as_ref().and_then(|p| p.drop_at), app.pending_show].into_iter().flatten().min();
            if let Some(t) = next {
                *flow = ControlFlow::WaitUntil(t);
            }
        }
    });
}

fn bg(dark: bool) -> (u8, u8, u8) {
    if dark {
        BG_DARK
    } else {
        BG_LIGHT
    }
}

fn rgba(dark: bool) -> (u8, u8, u8, u8) {
    let (r, g, b) = bg(dark);
    (r, g, b, 255)
}

fn build_webview(window: &Window, ctx: &mut wry::WebContext, proxy: &tao::event_loop::EventLoopProxy<UserEvent>, icons_dir: &std::path::Path, popup: bool, bg: (u8, u8, u8)) -> Option<WebView> {
    use wry::WebViewBuilderExtWindows;
    let icons = icons_dir.to_path_buf();
    let p = proxy.clone();
    WebViewBuilder::new_with_web_context(ctx)
        .with_custom_protocol("hamgam".into(), move |_id, req| serve(&icons, req.uri().path()))
        .with_url(if popup { POPUP_URL } else { URL })
        .with_initialization_script("(function(){var s=function(m){try{window.ipc.postMessage(JSON.stringify({cmd:'jserr',msg:String(m).slice(0,600)}))}catch(e){}};window.addEventListener('error',function(e){s((e.message||'')+' @'+(e.filename||'')+':'+(e.lineno||0))});window.addEventListener('unhandledrejection',function(e){s('rejection: '+(e.reason&&e.reason.stack||e.reason))});})();")
        .with_ipc_handler(move |req| {
            let body = req.into_body();
            let _ = p.send_event(if popup { UserEvent::PopupIpc(body) } else { UserEvent::Ipc(body) });
        })
        .with_navigation_handler(|url| url.starts_with("http://hamgam.localhost/"))
        .with_new_window_req_handler(|_url, _features| wry::NewWindowResponse::Deny)
        .with_transparent(popup)
        .with_background_color(if popup { (0, 0, 0, 0) } else { (bg.0, bg.1, bg.2, 255) })
        .with_devtools(cfg!(debug_assertions))
        .with_autoplay(false)
        // Lean WebView2: one renderer, no background services, small JS heap.
        .with_additional_browser_args(
            "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection,Translate,AutofillServerCommunication \
             --disable-background-networking --disable-component-update --disable-sync --no-first-run \
             --renderer-process-limit=1 --disable-extensions --js-flags=--max-old-space-size=48",
        )
        .build(window)
        .ok()
}

/// Serve the embedded UI and cached app icons.
fn serve(icons: &std::path::Path, path: &str) -> Response<Cow<'static, [u8]>> {
    let (body, mime): (Cow<'static, [u8]>, &str) = match path.trim_start_matches('/') {
        "" | "index.html" => (INDEX.into(), "text/html; charset=utf-8"),
        "app.css" => (CSS.into(), "text/css; charset=utf-8"),
        "app.js" => (JS.into(), "text/javascript; charset=utf-8"),
        "Vazirmatn.woff2" => (FONT.into(), "font/woff2"),
        "icon.png" => (ICON_PNG.into(), "image/png"),
        p if p.starts_with("icon/") => {
            let name = &p[5..];
            let safe = !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c)) && !name.contains("..");
            match safe.then(|| std::fs::read(icons.join(name)).ok()).flatten() {
                Some(b) => (b.into(), "image/png"),
                None => return Response::builder().status(404).body(Cow::Borrowed(&[][..])).unwrap(),
            }
        }
        _ => return Response::builder().status(404).body(Cow::Borrowed(&[][..])).unwrap(),
    };
    Response::builder()
        .header(CONTENT_TYPE, mime)
        .header("Cache-Control", if path.starts_with("/icon/") { "no-cache" } else { "max-age=31536000" })
        .body(body)
        .unwrap()
}

impl App {
    fn js(&self, v: Value) {
        if let (true, Some(wv)) = (self.ui_ready, &self.webview) {
            let _ = wv.evaluate_script(&format!("window.hg&&window.hg.on({v})"));
        }
    }

    fn info(&self) -> Value {
        json!({ "fp": self.client.fingerprint(), "ver": hamgam_client::APP_VERSION, "phone": self.client.phone().map(|p| p.name).unwrap_or_default(), "vpn": self.client.vpn_active() })
    }

    fn full(&self) {
        self.js(json!({ "type": "full", "snapshot": self.model.snapshot(), "settings": self.settings, "info": self.info() }));
    }

    /// Hide to tray and drop the WebView: its browser processes are the
    /// only heavy part, so the tray-resident app stays at a few MB of RAM.
    fn hide(&mut self) {
        self.pending_show = None;
        self.window.set_visible(false);
        self.webview = None;
        self.ui_ready = false;
    }

    /// Open the main window in front. A WebView dropped on hide is rebuilt;
    /// the window then waits (≤ FIRST_PAINT_WAIT) for the page's `ready`
    /// so it never shows an empty frame.
    fn show(&mut self) {
        if self.webview.is_none() {
            self.window.set_background_color(Some(rgba(self.dark)));
            self.webview = build_webview(&self.window, &mut self.web_ctx, &self.proxy, &self.icons_dir, false, bg(self.dark));
            if self.webview.is_none() {
                sys::log("webview rebuild failed");
                sys::fatal("پنجرهٔ همگام باز نشد: WebView2 در دسترس نیست. «Microsoft Edge WebView2 Runtime» را نصب یا تعمیر کنید و دوباره همگام را باز کنید.");
                return;
            }
        }
        if self.webview.is_some() && !self.ui_ready && !self.window.is_visible() {
            // Page still loading: `ready` or the deadline reveals it.
            self.pending_show.get_or_insert(std::time::Instant::now() + FIRST_PAINT_WAIT);
            return;
        }
        self.reveal();
    }

    fn reveal(&mut self) {
        if self.pending_show.is_some() {
            sys::log(if self.ui_ready { "reveal on ready" } else { "reveal on deadline (page not ready)" });
        }
        self.pending_show = None;
        self.window.set_visible(true);
        if self.window.is_minimized() {
            self.window.set_minimized(false);
        }
        sys::force_foreground(popup_hwnd(&self.window));
    }

    /// Tray left click: hide when the window is in front, else open it.
    /// Clicking the tray icon takes focus from the window just before the
    /// click arrives, so "in front" also counts a focus loss a moment ago.
    /// The second click of a double click never hides.
    fn tray_click(&mut self) {
        let now = std::time::Instant::now();
        let rapid = self.last_tray_click.map(|t| now.duration_since(t).as_millis() < sys::double_click_ms() as u128).unwrap_or(false);
        self.last_tray_click = Some(now);
        if rapid || self.pending_show.is_some() {
            self.show();
            return;
        }
        let recently_focused = self.window.is_focused() || self.last_blur.map(|t| now.duration_since(t).as_millis() < 600).unwrap_or(false);
        if self.window.is_visible() && !self.window.is_minimized() && recently_focused {
            self.hide();
        } else {
            self.show();
        }
    }

    fn on_focus(&mut self) {
        // Reading in the window clears the matching toast.
        if let Some(k) = self.model.open.clone() {
            self.toaster.remove(&tag_for(&k), "s");
            self.toaster.remove(&tag_for(&k), "n");
        }
    }

    fn window_active(&self) -> bool {
        self.window.is_visible() && self.window.is_focused() && !self.window.is_minimized()
    }

    fn update_tray(&self) {
        if let Some(t) = &self.tray {
            let n = self.model.unread_total();
            let state = match &self.model.conn {
                Some(ConnState::Connected { phone, .. }) => format!("وصل به {phone}"),
                Some(ConnState::Searching) => "در جستجوی گوشی".to_string(),
                _ => "جفت نشده".to_string(),
            };
            let tip = if n > 0 { format!("همگام · {state} · {} خوانده‌نشده", fa_num(n)) } else { format!("همگام · {state}") };
            let _ = t.set_tooltip(Some(tip));
        }
    }

    fn on_core(&mut self, e: Core) {
        match e {
            Core::State(s) => {
                if !matches!(s, ConnState::Connected { .. }) {
                    for key in self.model.fail_pending() {
                        self.js(json!({ "type": "thread", "thread": self.model.thread_json(&key) }));
                    }
                }
                self.model.conn = Some(s.clone());
                self.js(json!({ "type": "state", "conn": s, "info": self.info() }));
            }
            Core::Hello(_) => {}
            Core::NotifSnapshot(items) => {
                self.model.replace_notifs(items);
                self.js(json!({ "type": "notifs", "notifs": self.model.snapshot()["notifs"] }));
            }
            Core::Notif(n) => {
                let fresh = self.model.upsert_notif(n.clone());
                self.js(json!({ "type": "notif", "notif": self.model.notif_json(&n) }));
                if fresh {
                    self.alert_notif(&n);
                }
            }
            Core::NotifRemoved(k) => {
                self.model.remove_notif(&k);
                self.toaster.remove(&tag_for(&k), "n");
                self.js(json!({ "type": "notif_removed", "key": k }));
            }
            Core::Sms(s) => {
                let (key, eff) = self.model.sms_new(s);
                self.js(json!({ "type": "thread", "thread": self.model.thread_json(&key) }));
                if let Some(Effect::ToastSms(k)) = eff {
                    self.alert_sms(&k);
                }
            }
            Core::SmsSync(items) => {
                self.model.sms_sync(items);
                self.full();
            }
            Core::Icon { id, .. } => self.js(json!({ "type": "icon", "id": id })),
            Core::Sims { items, default } => {
                self.model.sims = items;
                self.model.sim_default = default;
                self.js(json!({ "type": "sims", "sims": self.model.sims, "default": default }));
            }
            Core::Contacts(items) => {
                self.model.contacts = items;
                self.js(json!({ "type": "contacts", "contacts": self.model.contacts }));
            }
            Core::Volume(v) => {
                self.model.volume = v;
                self.js(json!({ "type": "volume", "volume": self.model.volume }));
            }
            Core::Battery { level, charging } => {
                self.model.battery = Some((level, charging));
                self.js(json!({ "type": "battery", "battery": { "level": level, "charging": charging } }));
            }
            Core::Result { req, ok, err } => {
                if let Some(key) = self.model.result(req, ok, &err) {
                    self.js(json!({ "type": "thread", "thread": self.model.thread_json(&key) }));
                    if !ok {
                        self.js(json!({ "type": "result", "ok": false, "err": err, "kind": "sms" }));
                    }
                } else if self.model.pending_quiet.remove(&req) {
                    // Best-effort mark-read on the phone: local state already changed.
                } else if self.model.pending_volume.remove(&req) {
                    if !ok {
                        self.js(json!({ "type": "result", "ok": false, "err": err, "kind": "volume" }));
                        // The phone follows a refused change with its real state;
                        // resend ours too so the slider snaps back even if it doesn't.
                        self.js(json!({ "type": "volume", "volume": self.model.volume }));
                    }
                } else if self.model.pending_reply.remove(&req).is_some() {
                    self.js(json!({ "type": "result", "ok": ok, "err": err, "kind": "reply" }));
                } else if !ok {
                    self.js(json!({ "type": "result", "ok": false, "err": err, "kind": "action" }));
                }
            }
            Core::PairDone { phone } => self.js(json!({ "type": "pair", "ok": true, "phone": phone })),
            Core::PairFailed(e) => {
                let err = match e {
                    PairError::NotFound => "not_found",
                    PairError::NotPairing => "not_pairing",
                    PairError::WrongCode => "wrong_code",
                    PairError::Io => "io",
                };
                self.js(json!({ "type": "pair", "ok": false, "err": err }));
            }
        }
        self.update_tray();
    }

    /// New notification: in-window quick view when the window is in front,
    /// else Hamgam's popup or a Windows toast, per settings.
    fn alert_notif(&mut self, n: &hamgam_proto::msg::Notification) {
        if !self.settings.toasts || (n.silent && !self.settings.toast_silent) || !self.settings.alerts_for(&n.pkg, &n.key, now_ms()) {
            return;
        }
        if self.window_active() {
            if self.model.open.as_deref() != Some(n.key.as_str()) {
                self.js(json!({ "type": "incoming", "kind": "notif", "key": n.key }));
            }
            return;
        }
        if self.settings.alert_style == "windows" {
            self.toast_notif(n);
            return;
        }
        let body = n.messages.last().map(|m| if m.from.is_empty() { m.text.clone() } else { format!("{}: {}", m.from, m.text) }).unwrap_or_else(|| if n.text.is_empty() { n.big.clone() } else { n.text.clone() });
        let title = if !n.conv.is_empty() { &n.conv } else if !n.title.is_empty() { &n.title } else { &n.app };
        let item = json!({
            "kind": "notif", "key": n.key, "title": title, "body": body, "app": n.app, "pkg": n.pkg,
            "icon": if n.icon.is_empty() { &n.pkg } else { &n.icon }, "large": n.large, "time": n.time,
            "reply": n.reply, "color": n.color, "can_read": true,
        });
        self.queue_popup(item, n.silent);
    }

    fn alert_sms(&mut self, key: &str) {
        if !self.settings.toasts || !self.settings.alerts_for("sms", key, now_ms()) {
            return;
        }
        if self.window_active() {
            if self.model.open.as_deref() != Some(key) {
                self.js(json!({ "type": "incoming", "kind": "sms", "key": key }));
            }
            return;
        }
        if self.settings.alert_style == "windows" {
            self.toast_sms(key);
            return;
        }
        let Some(t) = self.model.threads.get(key) else { return };
        let Some(last) = t.msgs.last() else { return };
        let title = if t.name.is_empty() { t.addr.clone() } else { t.name.clone() };
        let item = json!({
            "kind": "sms", "key": key, "title": title, "body": last.body, "app": "پیامک", "pkg": "sms",
            "icon": "", "large": "", "time": last.time, "reply": true, "addr": t.addr, "color": 0, "can_read": true,
        });
        self.queue_popup(item, false);
    }

    fn queue_popup(&mut self, item: Value, silent: bool) {
        if self.settings.sound && !silent {
            sys::play_alert();
        }
        self.want_popup.push(item);
    }

    /// Runs after every event: builds/shows the popup for queued items and
    /// drops an idle popup window.
    fn popup_tick(&mut self, target: &tao::event_loop::EventLoopWindowTarget<UserEvent>) {
        if !self.want_popup.is_empty() {
            if self.popup.is_none() {
                self.popup = self.build_popup(target);
            }
            let items: Vec<Value> = self.want_popup.drain(..).collect();
            let full = json!({ "type": "full", "snapshot": { "threads": [], "notifs": [], "battery": null, "conn": self.client.state(), "synced": true }, "settings": self.settings, "info": self.info() });
            if let Some(p) = &mut self.popup {
                p.drop_at = None;
                for it in items {
                    let ev = json!({ "type": "popup", "item": it });
                    match (&p.webview, p.ready) {
                        (Some(wv), true) => {
                            let _ = wv.evaluate_script(&format!("window.hg&&window.hg.on({ev})"));
                        }
                        _ => p.queue.push(ev),
                    }
                }
                if p.queue.first().map(|e| e["type"] != "full").unwrap_or(false) {
                    p.queue.insert(0, full);
                }
                if !p.shown {
                    Self::place_popup(&p.window);
                    sys::show_passive(popup_hwnd(&p.window), true);
                    p.shown = true;
                }
            }
        }
        if let Some(t) = self.popup.as_ref().and_then(|p| p.drop_at) {
            if std::time::Instant::now() >= t {
                self.popup = None;
            }
        }
    }

    fn build_popup(&mut self, target: &tao::event_loop::EventLoopWindowTarget<UserEvent>) -> Option<Popup> {
        use tao::platform::windows::WindowBuilderExtWindows;
        let window = WindowBuilder::new()
            .with_title("همگام")
            .with_decorations(false)
            .with_transparent(true)
            .with_resizable(false)
            .with_always_on_top(true)
            .with_skip_taskbar(true)
            .with_undecorated_shadow(false)
            .with_focused(false)
            .with_visible(false)
            .with_inner_size(tao::dpi::LogicalSize::new(POPUP_W, POPUP_H))
            .build(target)
            .ok()?;
        let webview = build_webview(&window, &mut self.web_ctx, &self.proxy, &self.icons_dir, true, bg(self.dark));
        webview.as_ref()?;
        Some(Popup { window, webview, ready: false, shown: false, queue: Vec::new(), drop_at: None })
    }

    fn place_popup(w: &Window) {
        let size = w.outer_size();
        let scale = w.scale_factor();
        let margin = (14.0 * scale) as i32;
        let (right, bottom) = match sys::work_area() {
            Some((_, _, r, b)) => (r, b),
            None => match w.primary_monitor() {
                Some(m) => (m.size().width as i32, m.size().height as i32 - (48.0 * scale) as i32),
                None => return,
            },
        };
        w.set_outer_position(tao::dpi::PhysicalPosition::new(right - size.width as i32 - margin, bottom - size.height as i32 - margin));
    }

    fn popup_hide(&mut self) {
        if let Some(p) = &mut self.popup {
            if p.shown {
                sys::show_passive(popup_hwnd(&p.window), false);
                p.shown = false;
            }
            p.drop_at = Some(std::time::Instant::now() + std::time::Duration::from_secs(25));
        }
    }

    fn on_popup_ipc(&mut self, v: Value) {
        let s = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_string();
        match v.get("cmd").and_then(Value::as_str).unwrap_or("") {
            "ready" => {
                if let Some(p) = &mut self.popup {
                    p.ready = true;
                    if let Some(wv) = &p.webview {
                        for ev in p.queue.drain(..) {
                            let _ = wv.evaluate_script(&format!("window.hg&&window.hg.on({ev})"));
                        }
                    }
                }
            }
            "popup_close" => self.popup_hide(),
            "popup_hold" => {}
            "popup_open" => {
                self.popup_hide();
                let (kind, key) = (s("kind"), s("key"));
                self.show();
                self.js(json!({ "type": "open", "kind": kind, "key": key }));
            }
            "reply" | "send_sms" | "action" | "media" | "dismiss" | "open" | "mark_read" => {
                let _ = self.on_ipc(v);
            }
            _ => {}
        }
    }

    fn toast_notif(&self, n: &hamgam_proto::msg::Notification) {
        if !self.settings.toasts || (n.silent && !self.settings.toast_silent) || self.window_active() {
            return;
        }
        let body = n.messages.last().map(|m| if m.from.is_empty() { m.text.clone() } else { format!("{}: {}", m.from, m.text) }).unwrap_or_else(|| if n.text.is_empty() { n.big.clone() } else { n.text.clone() });
        let icon = self.client.icon_path(if n.icon.is_empty() { &n.pkg } else { &n.icon });
        let args = format!("k=notif&id={}", escape(&n.key));
        let title = if !n.conv.is_empty() { &n.conv } else if !n.title.is_empty() { &n.title } else { &n.app };
        self.toaster.show(Toast {
            tag: &tag_for(&n.key),
            group: "n",
            title,
            body: &body,
            attribution: &n.app,
            args: &args,
            reply: n.reply.then_some("پاسخ…"),
            read: true,
            logo: Some(&icon),
            silent: n.silent,
        });
    }

    fn toast_sms(&self, key: &str) {
        if !self.settings.toasts || (self.window_active() && self.model.open.as_deref() == Some(key)) {
            return;
        }
        let Some(t) = self.model.threads.get(key) else { return };
        let Some(last) = t.msgs.last() else { return };
        let title = if t.name.is_empty() { t.addr.clone() } else { t.name.clone() };
        let args = format!("k=sms&id={}", escape(key));
        self.toaster.show(Toast {
            tag: &tag_for(key),
            group: "s",
            title: &title,
            body: &last.body,
            attribution: "پیامک",
            args: &args,
            reply: Some("پاسخ پیامک…"),
            read: true,
            logo: None,
            silent: false,
        });
    }

    fn on_toast(&mut self, a: toast::Activation) {
        let args = parse_args(&a.args);
        let kind = args.get("k").map(String::as_str).unwrap_or("");
        let id = args.get("id").cloned().unwrap_or_default();
        if args.get("a").map(String::as_str) == Some("read") {
            // «خوانده شد» on the toast: even with text typed in the box.
            if kind == "sms" || kind == "notif" {
                self.mark_read(kind, &id);
            }
            return;
        }
        match (kind, a.input) {
            ("sms", Some(text)) => {
                if let Some(addr) = self.model.threads.get(&id).map(|t| t.addr.clone()) {
                    let sim = self.reply_sim(&id);
                    self.send_sms(&addr, &text, false, sim);
                }
            }
            ("notif", Some(text)) => self.reply(&id, &text),
            (k, None) if k == "sms" || k == "notif" => {
                self.show();
                self.js(json!({ "type": "open", "kind": k, "key": id }));
            }
            _ => self.show(),
        }
    }

    /// `mark_read{kind, key}` from the UI, the popup or a toast button.
    /// SMS: thread unread = 0 here, and best effort on the phone (provider
    /// and the SMS app's own "mark as read" action). Notification: fire its
    /// sem:2 action when it has one; always clear `unseen` here (never
    /// dismisses). Answers with the usual thread / notif upsert.
    fn mark_read(&mut self, kind: &str, key: &str) {
        match kind {
            "sms" => {
                self.model.mark_read(key);
                self.toaster.remove(&tag_for(key), "s");
                if let Some((addr, name)) = self.model.threads.get(key).map(|t| (t.addr.clone(), t.name.clone())) {
                    if let Some(req) = self.client.sms_mark_read(&addr, &name) {
                        self.model.pending_quiet.insert(req);
                    }
                    self.js(json!({ "type": "thread", "thread": self.model.thread_json(key) }));
                }
            }
            "notif" => {
                if let Some(idx) = self.model.notif_read_action(key) {
                    if let Some(req) = self.client.notification_action(key, idx) {
                        self.model.pending_quiet.insert(req);
                    }
                }
                self.toaster.remove(&tag_for(key), "n");
                if self.model.mark_notif_read(key) {
                    if let Some(n) = self.model.notifs.get(key) {
                        self.js(json!({ "type": "notif", "notif": self.model.notif_json(n) }));
                    }
                }
            }
            _ => return,
        }
        self.update_tray();
    }

    /// `volume{stream, level}` / `volume{stream, mute}` / `volume{ringer}`.
    fn set_volume(&mut self, v: &Value) {
        let req = if let Some(r) = v.get("ringer").and_then(Value::as_str) {
            self.client.set_ringer(r)
        } else {
            let stream = v.get("stream").and_then(Value::as_str).unwrap_or("");
            let level = v.get("level").and_then(Value::as_f64).map(|l| l.round() as i32);
            let mute = v.get("mute").and_then(Value::as_bool);
            if level.is_none() && mute.is_none() {
                None
            } else {
                self.client.set_volume(stream, level, mute)
            }
        };
        match req {
            Some(r) => {
                self.model.pending_volume.insert(r);
            }
            None => {
                let err = if matches!(self.client.state(), ConnState::Connected { .. }) { "unsupported" } else { "offline" };
                self.js(json!({ "type": "result", "ok": false, "err": err, "kind": "volume" }));
                self.js(json!({ "type": "volume", "volume": self.model.volume }));
            }
        }
    }

    /// SIM for a reply sent without the UI picking one (toast, popup).
    fn reply_sim(&self, key: &str) -> i32 {
        if self.settings.sim > 0 {
            return self.settings.sim;
        }
        self.model.thread_sim(key)
    }

    fn send_sms(&mut self, addr: &str, body: &str, open: bool, sim: i32) {
        let now = now_ms();
        let sim = sim.max(0);
        let key = match self.client.send_sms_on(addr, body, sim) {
            Some(req) => self.model.sms_outgoing(req, addr, body, now),
            None => self.model.sms_failed_local(addr, body, now),
        };
        self.model.tag_sim(&key, sim);
        self.js(json!({ "type": "thread", "thread": self.model.thread_json(&key) }));
        if open {
            self.js(json!({ "type": "open", "kind": "sms", "key": key }));
        }
    }

    fn reply(&mut self, key: &str, text: &str) {
        match self.client.reply_notification(key, text) {
            Some(req) => {
                self.model.pending_reply.insert(req, key.to_string());
            }
            None => self.js(json!({ "type": "result", "ok": false, "err": "offline", "kind": "reply" })),
        }
    }

    /// Returns true to quit.
    fn on_ipc(&mut self, v: Value) -> bool {
        let s = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_string();
        match v.get("cmd").and_then(Value::as_str).unwrap_or("") {
            "ready" => {
                sys::log("ui ready");
                self.ui_ready = true;
                self.full();
                if self.pending_show.is_some() {
                    self.reveal();
                }
                self.js(json!({ "type": "state", "conn": self.client.state(), "info": self.info() }));
                if !self.model.contacts.is_empty() {
                    self.js(json!({ "type": "contacts", "contacts": self.model.contacts }));
                }
            }
            "pair" => self.client.pair(s("code")),
            "unpair" => {
                self.client.unpair();
                self.model = Model::new();
                self.full();
            }
            "retry" => self.client.poke(),
            "send_sms" => {
                let (addr, body) = (s("addr"), s("body"));
                if !addr.trim().is_empty() && !body.trim().is_empty() {
                    let open = v.get("open").and_then(Value::as_bool).unwrap_or(false);
                    // UI sends the SIM it shows; absent = the reply rule.
                    let sim = match v.get("sim").and_then(Value::as_i64) {
                        Some(n) => n as i32,
                        None => {
                            let key = normalize_addr(addr.trim());
                            self.reply_sim(&key)
                        }
                    };
                    self.send_sms(addr.trim(), &body, open, sim);
                }
            }
            "retry_sms" => {
                let key = s("key");
                let local = v.get("local").and_then(Value::as_u64).unwrap_or(0);
                if let Some(b) = self.model.drop_local(&key, local) {
                    if let Some(addr) = self.model.threads.get(&key).map(|t| t.addr.clone()) {
                        let sim = if b.sim != 0 { b.sim } else { self.reply_sim(&key) };
                        self.send_sms(&addr, &b.body, false, sim);
                    }
                }
            }
            "reply" => {
                let (key, text) = (s("key"), s("text"));
                if !text.trim().is_empty() {
                    self.reply(&key, &text);
                }
            }
            "action" => {
                let idx = v.get("idx").and_then(Value::as_u64).unwrap_or(0) as u32;
                self.client.notification_action(&s("key"), idx);
            }
            "dismiss" => {
                self.client.dismiss(&s("key"));
            }
            "media" => {
                let pos = v.get("pos").and_then(Value::as_i64).unwrap_or(0);
                if self.client.media(&s("key"), &s("op"), pos).is_none() {
                    self.js(json!({ "type": "result", "ok": false, "err": "offline", "kind": "media" }));
                }
            }
            "sims" => {
                self.client.refresh_sims();
            }
            "volume" => self.set_volume(&v),
            "mark_read" => {
                let (kind, key) = (s("kind"), s("key"));
                self.mark_read(&kind, &key);
            }
            "contacts" => {
                if self.model.contacts.is_empty() || v.get("refresh").and_then(Value::as_bool).unwrap_or(false) {
                    self.client.refresh_contacts();
                }
                self.js(json!({ "type": "contacts", "contacts": self.model.contacts }));
            }
            "clear_all" => {
                let keys: Vec<String> = self.model.notifs.values().filter(|n| n.clearable).map(|n| n.key.clone()).collect();
                for k in keys {
                    self.client.dismiss(&k);
                }
            }
            "open" => {
                let key = v.get("key").and_then(Value::as_str).map(String::from);
                if let Some(k) = &key {
                    self.model.mark_read(k);
                    self.toaster.remove(&tag_for(k), "s");
                    self.toaster.remove(&tag_for(k), "n");
                }
                self.model.open = key;
                self.update_tray();
            }
            "seen_all" => {
                self.model.mark_all_notifs_seen();
                self.update_tray();
            }
            "settings" => {
                if let Some(st) = v.get("settings").and_then(|x| serde_json::from_value::<Settings>(x.clone()).ok()) {
                    if st.autostart != self.settings.autostart {
                        sys::set_autostart(st.autostart);
                    }
                    self.settings = st;
                    let now = now_ms();
                    self.settings.snoozed.retain(|_, t| *t > now);
                    self.settings.save(&self.dir.join("settings.json"));
                }
            }
            "theme" => {
                let dark = v.get("dark").and_then(Value::as_bool).unwrap_or(true);
                self.dark = dark;
                self.window.set_theme(Some(if dark { Theme::Dark } else { Theme::Light }));
                self.window.set_background_color(Some(rgba(dark)));
                if let Some(wv) = &self.webview {
                    let _ = wv.set_background_color(rgba(dark));
                }
            }
            "hide" => self.hide(),
            "jserr" => sys::log(&format!("js: {}", s("msg"))),
            "quit" => {
                self.client.stop();
                return true;
            }
            _ => {}
        }
        false
    }
}

fn fa_num(n: u32) -> String {
    n.to_string().chars().map(|c| char::from_u32('۰' as u32 + c.to_digit(10).unwrap_or(0)).unwrap_or(c)).collect()
}

fn popup_hwnd(w: &Window) -> isize {
    use tao::platform::windows::WindowExtWindows;
    w.hwnd() as isize
}
