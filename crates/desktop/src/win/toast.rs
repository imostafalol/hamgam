//! Native Windows toasts with an inline reply box. Activation (a click or a
//! reply typed in the toast) comes back through the in-process `Activated`
//! event, which works for a running unpackaged app.

use super::sys::AUMID;
use hamgam_desktop::xml;
use std::collections::VecDeque;
use std::path::Path;
use std::sync::Mutex;
use windows::core::{Interface, HSTRING, IInspectable};
use windows::Data::Xml::Dom::XmlDocument;
use windows::Foundation::{IPropertyValue, TypedEventHandler};
use windows::UI::Notifications::{ToastActivatedEventArgs, ToastNotification, ToastNotificationManager, ToastNotifier};

#[derive(Debug)]
pub struct Activation {
    pub args: String,
    pub input: Option<String>,
}

pub struct Toaster {
    notifier: Option<ToastNotifier>,
    /// Keep toast objects alive so their Activated handlers stay registered.
    keep: Mutex<VecDeque<ToastNotification>>,
    on_activate: Box<dyn Fn(Activation) + Send + Sync>,
}

pub struct Toast<'a> {
    pub tag: &'a str,
    pub group: &'a str,
    pub title: &'a str,
    pub body: &'a str,
    pub attribution: &'a str,
    /// Launch arguments (`k=v&k=v`), returned on activation.
    pub args: &'a str,
    /// Show a reply box with this placeholder.
    pub reply: Option<&'a str>,
    /// Add a «خوانده شد» button (activation args get `&a=read`).
    pub read: bool,
    pub logo: Option<&'a Path>,
    pub silent: bool,
}

impl Toaster {
    pub fn new(on_activate: impl Fn(Activation) + Send + Sync + 'static) -> Toaster {
        let notifier = ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(AUMID)).ok();
        Toaster { notifier, keep: Mutex::new(VecDeque::new()), on_activate: Box::new(on_activate) }
    }

    pub fn show(&'static self, t: Toast) {
        let Some(notifier) = &self.notifier else { return };
        let logo = t
            .logo
            .filter(|p| p.exists())
            .map(|p| format!(r#"<image placement="appLogoOverride" hint-crop="circle" src="{}"/>"#, xml(&format!("file:///{}", p.to_string_lossy().replace('\\', "/")))))
            .unwrap_or_default();
        // Foreground activation is what reaches the in-process Activated
        // handler of an unpackaged app; "read" never opens the window.
        let mut inner = String::new();
        if let Some(ph) = t.reply {
            inner.push_str(&format!(
                r#"<input id="reply" type="text" placeHolderContent="{}"/><action content="ارسال" arguments="{}" hint-inputId="reply" activationType="foreground"/>"#,
                xml(ph),
                xml(&format!("{}&a=reply", t.args))
            ));
        }
        if t.read {
            inner.push_str(&format!(r#"<action content="خوانده شد" arguments="{}" activationType="foreground"/>"#, xml(&format!("{}&a=read", t.args))));
        }
        let actions = if inner.is_empty() { String::new() } else { format!("<actions>{inner}</actions>") };
        let audio = if t.silent { r#"<audio silent="true"/>"# } else { r#"<audio src="ms-winsoundevent:Notification.Default"/>"# };
        let attribution = if t.attribution.is_empty() { String::new() } else { format!(r#"<text placement="attribution">{}</text>"#, xml(t.attribution)) };
        let doc = format!(
            r#"<toast launch="{}" activationType="foreground"><visual lang="fa-IR"><binding template="ToastGeneric"><text hint-maxLines="2">{}</text><text>{}</text>{}{}</binding></visual>{}{}</toast>"#,
            xml(t.args),
            xml(t.title),
            xml(&clip(t.body, 600)),
            attribution,
            logo,
            actions,
            audio
        );
        let r: windows::core::Result<()> = (|| {
            let x = XmlDocument::new()?;
            x.LoadXml(&HSTRING::from(doc))?;
            let toast = ToastNotification::CreateToastNotification(&x)?;
            toast.SetTag(&HSTRING::from(t.tag))?;
            toast.SetGroup(&HSTRING::from(t.group))?;
            let me: &'static Toaster = self;
            toast.Activated(&TypedEventHandler::<ToastNotification, IInspectable>::new(move |_, args| {
                let Some(args) = args.as_ref() else { return Ok(()) };
                let a: ToastActivatedEventArgs = args.cast()?;
                let arguments = a.Arguments()?.to_string();
                let input = a
                    .UserInput()
                    .ok()
                    .and_then(|set| set.Lookup(&HSTRING::from("reply")).ok())
                    .and_then(|v| v.cast::<IPropertyValue>().ok())
                    .and_then(|p| p.GetString().ok())
                    .map(|h| h.to_string())
                    .filter(|s| !s.trim().is_empty());
                (me.on_activate)(Activation { args: arguments, input });
                Ok(())
            }))?;
            notifier.Show(&toast)?;
            let mut keep = self.keep.lock().unwrap();
            keep.push_back(toast);
            while keep.len() > 60 {
                keep.pop_front();
            }
            Ok(())
        })();
        if let Err(e) = r {
            eprintln!("toast failed: {e}");
        }
    }

    /// Remove a toast from Action Center (e.g. dismissed on the phone, or read here).
    pub fn remove(&self, tag: &str, group: &str) {
        if let Ok(h) = ToastNotificationManager::History() {
            let _ = h.RemoveGroupedTagWithId(&HSTRING::from(tag), &HSTRING::from(group), &HSTRING::from(AUMID));
        }
    }
}

fn clip(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        s.chars().take(max).collect::<String>() + "…"
    }
}

/// Short stable tag (toast tags are limited to 64 chars).
pub fn tag_for(key: &str) -> String {
    // FNV-1a 64
    let mut h: u64 = 0xcbf29ce484222325;
    for b in key.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{h:016x}")
}
