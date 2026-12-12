"use strict";
/* Hamgam window + popup. Talks to Rust through window.ipc.postMessage (out) and
   window.hg.on(event) (in); see docs/UI-CONTRACT.md. All untrusted text goes
   through textContent. Vanilla JS, no dependencies. */

// Theme before first paint: the WebView is rebuilt on every show, so start from the last
// resolved theme (or the system's) instead of flashing a default one.
(function bootTheme() {
  const q = new URLSearchParams(location.search);
  let t = null;
  try { t = localStorage.getItem("hg-theme"); } catch (_) { /* storage off */ }
  if (q.has("popup")) t = "dark";
  else if (q.get("demo") === "1" && q.get("theme")) t = q.get("theme");
  document.documentElement.dataset.theme = t === "dark" || t === "light" ? t : (matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light");
})();
const $ = (s, r) => (r || document).querySelector(s);
const $$ = (s, r) => [...(r || document).querySelectorAll(s)];
const params = new URLSearchParams(location.search);
const IS_POPUP = params.has("popup");
const DEMO = params.get("demo") === "1" && !(window.ipc && window.ipc.postMessage);

const DEF_SETTINGS = {
  toasts: true, toast_silent: false, autostart: true, theme: "system", alert_style: "popup", popup_secs: 7,
  sidebar_pinned: false, apps: {}, snoozed: {}, pinned: [], sound: true, motion: "full", sim: 0,
};
const S = {
  view: "sms", threads: [], notifs: [], conn: null, battery: null, synced: false,
  settings: { ...DEF_SETTINGS }, info: { fp: "", phone: "", vpn: false },
  sel: null, kind: null, q: "", filter: { sms: "all", notifs: "all" }, iconV: {}, pairBusy: false,
  appNames: {}, first: true,
  sims: [], simDefault: 0, simPick: {}, contacts: null, contactsBusy: false,
  nm: { open: false, q: "", to: null, active: 0, busy: false },
  volume: null,
};

// ---------------- bridge ----------------
function send(cmd) {
  if (window.ipc && window.ipc.postMessage) window.ipc.postMessage(JSON.stringify(cmd));
  else if (window.__demo) window.__demo(cmd);
}

// ---------------- helpers ----------------
const fmtNum = new Intl.NumberFormat("fa-IR", { useGrouping: false });
const fa = (n) => fmtNum.format(n);
const faDigits = (s) => String(s).replace(/[0-9]/g, (d) => "۰۱۲۳۴۵۶۷۸۹"[d]);
const tf = new Intl.DateTimeFormat("fa-IR", { hour: "2-digit", minute: "2-digit", hour12: false });
const df = new Intl.DateTimeFormat("fa-IR-u-ca-persian", { day: "numeric", month: "long" });
const dfy = new Intl.DateTimeFormat("fa-IR-u-ca-persian", { day: "numeric", month: "long", year: "numeric" });
const wf = new Intl.DateTimeFormat("fa-IR-u-ca-persian", { weekday: "long" });
const yf = new Intl.DateTimeFormat("en-u-ca-persian", { year: "numeric" });
function dayStart(t) { const d = new Date(t); d.setHours(0, 0, 0, 0); return d.getTime(); }
function daysAgo(t) { return Math.round((dayStart(Date.now()) - dayStart(t)) / 864e5); }
function sameJYear(t) { return yf.format(t) === yf.format(Date.now()); }
function shortTime(t) {
  if (!t) return "";
  const diff = daysAgo(t), mins = Math.floor((Date.now() - t) / 6e4);
  if (diff <= 0) {
    if (mins < 1) return "الان";
    if (mins < 60) return fa(mins) + " دقیقه پیش";
    return tf.format(t);
  }
  if (diff === 1) return "دیروز";
  if (diff < 7) return wf.format(t);
  return sameJYear(t) ? df.format(t) : dfy.format(t);
}
function dayLabel(t) {
  const diff = daysAgo(t);
  if (diff <= 0) return "امروز";
  if (diff === 1) return "دیروز";
  if (diff < 7) return wf.format(t);
  return sameJYear(t) ? wf.format(t) + "، " + df.format(t) : dfy.format(t);
}
function fmtDur(ms) {
  ms = Math.max(0, ms || 0);
  const s = Math.floor(ms / 1000), h = Math.floor(s / 3600), m = Math.floor((s % 3600) / 60), r = s % 60;
  const p = (x) => String(x).padStart(2, "0");
  return faDigits(h ? h + ":" + p(m) + ":" + p(r) : m + ":" + p(r));
}
function untilLabel(t) {
  const d = daysAgo(t);
  if (d === 0) return "تا " + tf.format(t);
  if (d === -1) return "تا فردا " + tf.format(t);
  return "تا " + wf.format(t) + " " + tf.format(t);
}
function errText(e) {
  return ({
    no_service: "گوشی آنتن ندارد.", radio_off: "حالت پرواز گوشی روشن است.", offline: "گوشی وصل نیست.",
    disconnected: "اتصال قطع شد.", no_permission: "مجوز پیامک روی گوشی داده نشده.", gone: "این اعلان دیگر روی گوشی نیست.",
    no_reply: "این اعلان پاسخ مستقیم ندارد.", canceled: "برنامه‌ی گوشی پاسخ را نپذیرفت.", timeout: "گوشی جواب نداد. دوباره تلاش کنید.",
    empty: "متن خالی است.",
  })[e] || "ارسال نشد. دوباره تلاش کنید.";
}
const palette = ["#5b8def", "#e5734f", "#2fae84", "#9a6ee0", "#d99a2b", "#e05f8a", "#2fa7c2", "#6f7fd6"];
function colorFor(s) { let h = 0; for (const c of s || "") h = (h * 31 + c.codePointAt(0)) >>> 0; return palette[h % palette.length]; }
function grad(s) { const c = colorFor(s); return `linear-gradient(140deg, ${c}, color-mix(in srgb, ${c} 70%, #000))`; }
function argb(c) { if (!c) return null; const a = (c >>> 24) & 255; if (!a) return null; return `rgb(${(c >>> 16) & 255},${(c >>> 8) & 255},${c & 255})`; }
function initial(s) { const m = (s || "").trim().match(/[\p{L}\p{N}]/u); return m ? m[0].toUpperCase() : "#"; }
function safeName(id) { return id.replace(/[^A-Za-z0-9._-]/g, "_"); }
function iconUrl(id) { return "icon/" + encodeURIComponent(safeName(id)) + ".png?v=" + (S.iconV[id] || 0); }
function displayAddr(a) { return /^[+\d\s()-]+$/.test(a || "") ? faDigits(a.replace(/^\+98/, "0").replace(/\s+/g, "")) : (a || ""); }
function normalizeDigits(s) { return s.replace(/[۰-۹]/g, (d) => "۰۱۲۳۴۵۶۷۸۹".indexOf(d)).replace(/[٠-٩]/g, (d) => "٠١٢٣٤٥٦٧٨٩".indexOf(d)); }
function norm(s) { return normalizeDigits((s || "").toLowerCase()).replace(/\u200c/g, "").replace(/[يى]/g, "ی").replace(/ك/g, "ک"); }
// Phone numbers in one shape for matching: Latin digits, no spaces/dashes, +98 / 0098 / 98… → 0….
function normPhone(s) {
  let d = normalizeDigits(String(s || "")).replace(/[^\d+]/g, "").replace(/(?!^)\+/g, "");
  if (d.startsWith("+98")) d = "0" + d.slice(3);
  else if (d.startsWith("0098")) d = "0" + d.slice(4);
  else if (/^98\d{10}$/.test(d)) d = "0" + d.slice(2);
  else if (/^9\d{9}$/.test(d)) d = "0" + d;
  return d;
}
// Readable grouping for Iranian numbers (0912 333 4455 · 021 8877 6655); others as typed, cleaned.
function fmtPhone(a) {
  if (!/^[+\d\s().\-۰-۹٠-٩]+$/.test(a || "")) return a || "";
  const p = normPhone(a);
  if (/^09\d{9}$/.test(p)) return faDigits(p.slice(0, 4) + " " + p.slice(4, 7) + " " + p.slice(7));
  if (/^0\d{10}$/.test(p)) return faDigits(p.slice(0, 3) + " " + p.slice(3, 7) + " " + p.slice(7));
  return faDigits(p);
}
function samePhone(a, b) { const x = normPhone(a), y = normPhone(b); return !!x && (x === y || (x.length >= 10 && y.length >= 10 && x.slice(-10) === y.slice(-10))); }
const reducedQuery = matchMedia("(prefers-reduced-motion: reduce)");
const SHOT = DEMO && params.has("shot"); // screenshot harness: no motion, so headless capture is never mid-frame
function reduced() { return SHOT || S.settings.motion === "reduced" || reducedQuery.matches; }
function anim(el, kf, opts) { if (!el || reduced() || !el.animate) return null; return el.animate(kf, opts); }

// ---------------- DOM helper ----------------
function h(tag, attrs, ...kids) {
  const el = document.createElement(tag);
  if (attrs) for (const [k, v] of Object.entries(attrs)) {
    if (v == null || v === false) continue;
    if (k === "class") el.className = v;
    else if (k.startsWith("on")) el.addEventListener(k.slice(2), v);
    else if (k === "text") el.textContent = v;
    else if (k === "style") el.style.cssText = v;
    else el.setAttribute(k, v === true ? "" : v);
  }
  for (const k of kids.flat()) if (k != null && k !== false) el.append(k.nodeType ? k : document.createTextNode(String(k)));
  return el;
}
function joinDots(parts) { const out = []; parts.filter(Boolean).forEach((p, i) => { if (i) out.push(" · "); out.push(bdi(p)); }); return out; }
function bdi(t) { return h("bdi", null, t); }
function rc(el, ...kids) { el.replaceChildren(...kids.flat().filter((k) => k != null && k !== false)); }
const SVGNS = "http://www.w3.org/2000/svg";
function ico(id, cls) {
  const s = document.createElementNS(SVGNS, "svg");
  s.setAttribute("class", "i" + (cls ? " " + cls : "")); s.setAttribute("aria-hidden", "true");
  const u = document.createElementNS(SVGNS, "use"); u.setAttribute("href", "#i-" + id); s.append(u);
  return s;
}

// Images: probed once per version, then drawn from memory (no flicker).
const imgState = {};
function imgReady(id) {
  if (!id) return false;
  const url = iconUrl(id), st = imgState[url];
  if (st) return st === "ok";
  imgState[url] = "loading";
  const img = new Image();
  img.onload = () => { imgState[url] = "ok"; scheduleRender(); };
  img.onerror = () => { imgState[url] = "fail"; scheduleRender(); };
  img.src = url;
  return false;
}
function imgLoading(id) { return !!id && imgState[iconUrl(id)] === "loading"; }
function imgKey(id) { return id ? imgState[iconUrl(id)] || "" : ""; }
let renderQueued = false;
function scheduleRender() {
  if (renderQueued) return;
  renderQueued = true;
  requestAnimationFrame(() => {
    renderQueued = false;
    if (IS_POPUP) { popupAvatar(); return; }
    renderPills(); renderList(); if (S.kind === "notif") renderPane(true);
    if (S.view === "settings") renderSettings();
  });
}

function avatar(name, cls) {
  return h("div", { class: "avatar " + (cls || ""), style: `background:${grad(name)}`, "aria-hidden": "true" }, initial(name));
}
function appIcon(n, cls) {
  const id = n.icon || n.pkg;
  if (imgReady(id)) return h("div", { class: "avatar app img " + (cls || ""), "aria-hidden": "true" }, h("img", { src: iconUrl(id), alt: "", draggable: "false" }));
  const c = argb(n.color);
  return h("div", { class: "avatar app " + (cls || ""), style: `background:${c || grad(n.pkg)};color:#fff`, "aria-hidden": "true" }, initial(n.app || n.pkg));
}
// A notification's face: its large picture (a contact photo) with a small app chip, else the app icon.
function notifFace(n, cls) {
  if (n.large && imgReady(n.large)) {
    const w = h("div", { class: "av-wrap", "aria-hidden": "true" }, h("div", { class: "avatar " + (cls || "") }, h("img", { src: iconUrl(n.large), alt: "", draggable: "false" })));
    w.append(appChip(n));
    return w;
  }
  return appIcon(n, cls);
}
function appChip(n) {
  const id = n.icon || n.pkg;
  if (imgReady(id)) return h("span", { class: "app-chip" }, h("img", { src: iconUrl(id), alt: "" }));
  return h("span", { class: "app-chip", style: `background:${grad(n.pkg)}` }, initial(n.app || n.pkg));
}
function smallAppIcon(pkg, name) {
  const n = S.notifs.find((x) => x.pkg === pkg);
  const id = n ? (n.icon || n.pkg) : pkg;
  if (imgReady(id)) return h("span", { class: "pill-ico", "aria-hidden": "true" }, h("img", { src: iconUrl(id), alt: "" }));
  return h("span", { class: "pill-ico", style: `background:${grad(pkg)}`, "aria-hidden": "true" }, initial(name || pkg));
}
function eq(playing) { return h("span", { class: "eq" + (playing ? "" : " paused"), "aria-hidden": "true" }, h("i"), h("i"), h("i"), h("i")); }

// ---------------- action glyphs ----------------
const SEM = { 1: "reply-arrow", 2: "envelope-open", 3: "envelope", 4: "trash", 5: "archive-box", 6: "bell-off", 7: "bell", 8: "thumbs-up", 9: "thumbs-down", 10: "phone" };
const GLYPHS = [
  [/dislike|thumbs?.?down|نپسند/i, "thumbs-down"],
  [/decline|reject|hang.?up|end call|رد تماس|^رد|قطع/i, "phone-down"],
  [/answer|accept|پاسخ دادن|جواب دادن|^قبول/i, "phone"],
  [/^pause|مکث|توقف موقت/i, "pause-filled"],
  [/^play|^resume|پخش/i, "play-filled"],
  [/play.?\/?.?pause/i, "play-filled"],
  [/next|skip|forward|بعدی/i, "skip-next-filled"],
  [/prev|back|rewind|قبلی/i, "skip-prev-filled"],
  [/like|fav|heart|love|star|پسند|علاقه|دوست/i, "heart"],
  [/delete|remove|trash|حذف|پاک/i, "trash"],
  [/archive|بایگانی|آرشیو/i, "archive-box"],
  [/mark.*unread|خوانده.?نشده/i, "envelope"],
  [/mark.*read|^read|خوانده/i, "envelope-open"],
  [/reply|respond|پاسخ|جواب/i, "reply-arrow"],
  [/call|dial|تماس|زنگ/i, "phone"],
  [/snooze|later|remind|تعویق|بعدا|یادآوری/i, "clock"],
  [/copy|کپی|رونوشت/i, "copy"],
  [/share|اشتراک|ارسال به/i, "share-nodes"],
  [/download|save|دانلود|ذخیره/i, "download"],
  [/retry|try again|again|تلاش|دوباره/i, "refresh"],
  [/unmute|صدادار/i, "bell"],
  [/mute|silence|بی.?صدا/i, "bell-off"],
  [/^stop$|^توقف$/i, "stop-square"],
  [/close|cancel|stop|dismiss|clear|بستن|لغو|انصراف|توقف|نادیده/i, "x"],
  [/open|view|show|see|باز|مشاهده|نمایش|دیدن/i, "external"],
];
function glyphFor(a, style) {
  if (a.sem && SEM[a.sem]) return SEM[a.sem];
  const t = (a.title || "").trim();
  if (style === "call" && /answer|accept|پاسخ/i.test(t) && !/decline|reject|رد/i.test(t)) return "phone";
  for (const [re, g] of GLYPHS) if (re.test(t)) return g;
  return "chevron-left";
}
// Transport buttons by label (EN/FA): media players that do not send a MediaSession still carry these.
function transportOf(a) {
  const t = (a.title || "").trim();
  if (/play\s*\/?\s*pause|pause\s*\/?\s*play|پخش\s*\/?\s*(توقف|مکث)/i.test(t)) return "toggle";
  if (/^pause|مکث|توقف موقت|^توقف$/i.test(t)) return "pause";
  if (/^play|^resume|پخش/i.test(t)) return "play";
  if (/next|skip|بعدی/i.test(t)) return "next";
  if (/prev|rewind|قبلی/i.test(t)) return "prev";
  return null;
}
function isMedia(n) { return n.style === "media" || (n.actions || []).filter((a) => transportOf(a)).length >= 2; }
function mediaState(n) {
  if (n.media) return n.media.state;
  if (n._fbState) return n._fbState;
  const ts = (n.actions || []).map(transportOf);
  if (ts.includes("pause")) return "playing";
  if (ts.includes("play")) return "paused";
  return n.ongoing === false ? "paused" : "playing";
}
function mediaTitle(n) { return (n.media && n.media.title) || n.title || n.app; }
function glyphEl(g, cls) {
  if (g === "reply-arrow") return ico("reply-arrow", "flip-rtl " + (cls || ""));
  return ico(g, cls);
}
function actionIcon(a, style) {
  if (a.icon && imgReady(a.icon)) return h("span", { class: "mask-ico", style: `--m:url("${iconUrl(a.icon)}")`, "aria-hidden": "true" });
  return glyphEl(glyphFor(a, style));
}

// ================================================================
//                         MAIN WINDOW
// ================================================================
window.hg = {
  on(e) {
    try { IS_POPUP ? popupOn(e) : mainOn(e); } catch (err) { console.error(err); }
  },
};

function stampNotif(n) { n._stamp = Date.now(); if (n._first == null) n._first = n.time; if (n.app) S.appNames[n.pkg] = n.app; return n; }
// The few settings that shape the first paint (theme, rail, motion) are remembered locally,
// so a freshly created WebView starts in the right layout before Rust's "full" arrives.
function rememberUi() { try { const { theme, sidebar_pinned, motion } = S.settings; localStorage.setItem("hg-ui", JSON.stringify({ theme, sidebar_pinned, motion })); } catch (_) { /* storage off */ } }
function recallUi() {
  try { const u = JSON.parse(localStorage.getItem("hg-ui") || "null"); if (u) for (const k of ["theme", "sidebar_pinned", "motion"]) if (k in u) S.settings[k] = u[k]; } catch (_) { /* storage off */ }
  if (DEMO) { if (params.get("theme")) S.settings.theme = params.get("theme"); S.settings.sidebar_pinned = params.get("rail") === "pinned"; }
}
function mergeSettings(st) { S.settings = { ...DEF_SETTINGS, ...(st || {}) }; S.settings.apps = S.settings.apps || {}; S.settings.snoozed = S.settings.snoozed || {}; S.settings.pinned = S.settings.pinned || []; if (!IS_POPUP) rememberUi(); }

function mainOn(e) {
  switch (e.type) {
    case "full": {
      const sn = e.snapshot || {};
      Object.assign(S, { threads: sn.threads || [], notifs: (sn.notifs || []).map(stampNotif), conn: sn.conn, battery: sn.battery, synced: !!sn.synced,
        sims: sortSims(sn.sims), simDefault: sn.sim_default || 0, volume: sn.volume || null });
      sortThreads(); sortNotifs();
      if (e.settings) mergeSettings(e.settings);
      if (e.info) S.info = e.info;
      applyMotion(); applyTheme(false); applyPinned(); render(); volumeChanged(); break;
    }
    case "volume": S.volume = keepLocalVolume(e.volume || null); volumeChanged(); break;
    case "state": S.conn = e.conn; if (e.info) S.info = e.info; render(); break;
    case "thread": {
      const old = S.threads.find((t) => t.key === e.thread.key);
      const oldLen = old ? old.msgs.length : 0;
      upsert(S.threads, e.thread, "key"); sortThreads();
      S.synced = true;
      renderSide(); renderPills(); renderList();
      if (S.kind === "sms" && S.sel === e.thread.key) renderPane(true, oldLen);
      if (S.nm.open) { if (S.nm.to) renderNMConv(); else renderNMList(); }
      break;
    }
    case "notif": {
      stampNotif(e.notif);
      { const old = S.notifs.find((x) => x.key === e.notif.key); e.notif._first = old ? old._first : e.notif.time; }
      upsert(S.notifs, e.notif, "key"); sortNotifs();
      renderSide(); renderPills(); renderList();
      if (S.kind === "notif" && S.sel === e.notif.key) renderPane(true);
      break;
    }
    case "notif_removed": removeNotif(e.key, true); break;
    case "notifs": S.notifs = (e.notifs || []).map(stampNotif); sortNotifs(); render(); break;
    case "battery": S.battery = e.battery; renderSide(); break;
    case "sims": S.sims = sortSims(e.sims); S.simDefault = e.default || 0; render(); break;
    case "contacts": S.contacts = e.contacts || []; S.contactsBusy = false; if (S.nm.open) renderNM(); break;
    case "icon": S.iconV[e.id] = (S.iconV[e.id] || 0) + 1; scheduleRender(); break;
    case "result":
      if (!e.ok && e.kind === "sms" && S.nm.busy) { S.nm.busy = false; renderNMComposer(); }
      if (!e.ok && e.kind === "volume") { V.hold = {}; snack(volErr(e.err), { err: true }); }
      else if (!e.ok) snack(errText(e.err), { err: true });
      else if (e.kind === "reply") snack("پاسخ فرستاده شد.", { ok: true });
      break;
    case "pair": pairResult(e); break;
    case "settings": mergeSettings(e.settings); applyMotion(); applyTheme(false); applyPinned(); render(); break;
    case "open": openItem(e.kind, e.key); break;
    case "incoming": incoming(e.kind, e.key); break;
  }
}
function upsert(arr, item, k) { const i = arr.findIndex((x) => x[k] === item[k]); if (i >= 0) arr[i] = item; else arr.push(item); }
function sortThreads() { S.threads.sort((a, b) => (b.last || 0) - (a.last || 0)); }
// Ongoing items (players, downloads) repost on every change: they keep the
// place they first appeared in, instead of jumping to the top each time.
function sortTime(n) { return (n.ongoing || isMedia(n)) ? (n._first || n.time) : n.time; }
function sortNotifs() { S.notifs.sort((a, b) => sortTime(b) - sortTime(a) || (a.key < b.key ? -1 : 1)); }
function openItem(kind, key) {
  const view = kind === "notif" ? "notifs" : "sms";
  if (S.nm.open) closeNewMsg(true);
  if (S.view !== view) switchView(view, true);
  select(key, kind === "notif" ? "notif" : "sms");
  closeQuick(true);
}

// ---------------- visibility rules ----------------
function appPref(pkg) { return S.settings.apps[pkg] || {}; }
function isHidden(n) { return !!appPref(n.pkg).hide; }
function snoozedUntil(key) { const t = S.settings.snoozed[key]; return t && t > Date.now() ? t : 0; }
function isPinned(key) { return S.settings.pinned.includes(key); }
function visibleNotifs() { return S.notifs.filter((n) => !isHidden(n)); }
let snoozeTimer = 0;
function armSnoozeTimer() {
  clearTimeout(snoozeTimer);
  const next = Object.values(S.settings.snoozed).filter((t) => t > Date.now()).sort((a, b) => a - b)[0];
  if (next) snoozeTimer = setTimeout(() => { renderSide(); renderPills(); renderList(); armSnoozeTimer(); }, Math.min(next - Date.now() + 200, 2 ** 31 - 1));
}
function saveSettings() {
  rememberUi();
  const now = Date.now();
  for (const [k, t] of Object.entries(S.settings.snoozed)) if (t <= now) delete S.settings.snoozed[k];
  for (const [k, v] of Object.entries(S.settings.apps)) if (!v.mute && !v.hide) delete S.settings.apps[k];
  send({ cmd: "settings", settings: S.settings });
  armSnoozeTimer();
}

// ---------------- render ----------------
function paired() { return S.conn && S.conn.state !== "unpaired"; }
function render() {
  const p = paired();
  $("#pair").hidden = !!p;
  const nm = !!p && S.nm.open && S.view === "sms";
  $("#inbox").hidden = !p || S.view === "settings" || nm;
  $("#newmsg").hidden = !nm;
  if (!nm) S.nm.open = false;
  $("#settings").hidden = !p || S.view !== "settings";
  $$(".nav-item[data-view]").forEach((b) => { b.classList.toggle("active", b.dataset.view === S.view); b.disabled = !p; b.setAttribute("aria-current", b.dataset.view === S.view ? "page" : "false"); });
  renderSide();
  $("#vol-btn").hidden = !p || !(S.volume && (S.volume.streams || []).length);
  if (!p) { $("#banner").hidden = true; $("#shell").classList.remove("has-banner"); setTimeout(() => otpInputs()[0].focus(), 60); return; }
  const searching = S.conn.state === "searching";
  $("#banner").hidden = !searching;
  $("#shell").classList.toggle("has-banner", searching);
  $("#banner-text").textContent = S.info && S.info.vpn
    ? "در جست‌وجوی گوشی… فیلترشکن روشن است؛ اگر وصل نشد، در تنظیمات فیلترشکن «دور زدن شبکه‌ی محلی» (Bypass LAN) را روشن کنید."
    : "در جست‌وجوی گوشی روی هات‌اسپات…";
  if (S.view === "settings") renderSettings();
  else if (nm) renderNM();
  else { renderHead(); renderPills(); renderList(); renderPane(); }
  armSnoozeTimer();
}

const lastBadge = {};
function setBadge(ids, n) {
  for (const id of ids) {
    const b = document.getElementById(id);
    const was = lastBadge[id] || 0;
    b.hidden = !n; b.textContent = n > 99 ? "+۹۹" : fa(n);
    if (n > was && !S.first && !reduced()) { b.classList.remove("bump"); void b.offsetWidth; b.classList.add("bump"); }
    lastBadge[id] = n;
  }
}
function renderSide() {
  const c = S.conn || { state: "unpaired" };
  $("#conn-dot").className = "dot " + (c.state === "connected" ? "on" : c.state === "searching" ? "wait" : "");
  rc($("#device-name"), bdi(c.phone || S.info.phone || "گوشی"));
  $("#conn-text").textContent = c.state === "connected" ? "وصل است" : c.state === "searching" ? "در جست‌وجو…" : "جفت نشده";
  const bat = $("#battery");
  if (S.battery && c.state === "connected") {
    const lv = Math.max(0, Math.min(100, S.battery.level | 0));
    bat.hidden = false;
    rc(bat, 
      ...(S.battery.charging ? [ico("bolt")] : []),
      h("span", null, fa(lv) + "٪"),
      h("span", { class: "batt" + (lv <= 15 && !S.battery.charging ? " low" : ""), "aria-hidden": "true" }, h("i", { style: `transform:scaleX(${lv / 100})` })),
    );
    bat.setAttribute("aria-label", "باتری " + fa(lv) + " درصد" + (S.battery.charging ? "، در حال شارژ" : ""));
  } else bat.hidden = true;
  const smsUnread = S.threads.reduce((a, t) => a + (t.unread || 0), 0);
  const nUnseen = visibleNotifs().filter((n) => n.unseen && !snoozedUntil(n.key)).length;
  setBadge(["badge-sms", "badge-sms-l"], smsUnread);
  setBadge(["badge-notifs", "badge-notifs-l"], nUnseen);
  S.first = false;
}

function matches(...fields) {
  if (!S.q) return true;
  const q = norm(S.q);
  return fields.some((f) => norm(f).includes(q));
}

function renderHead() {
  const isSms = S.view === "sms";
  $("#list-title").textContent = isSms ? "پیامک‌ها" : "اعلان‌ها";
  $("#new-sms").hidden = !isSms;
  const vis = visibleNotifs();
  $("#seen-all").hidden = isSms || !vis.some((n) => n.unseen);
  $("#clear-all").hidden = isSms || !vis.some((n) => n.clearable);
  $("#empty-ico").firstChild.setAttribute("href", isSms ? "#i-message-duo" : "#i-bell-duo");
  const total = isSms ? S.threads.length : vis.filter((n) => !snoozedUntil(n.key)).length;
  $("#list-count").textContent = total ? fa(total) + (isSms ? " گفتگو" : " اعلان") : "";
}

// ---------------- keyed reconcile ----------------
// Rows keep their DOM node for as long as their data-key survives. A row whose
// content signature (_sig) changed gets new innards inside the SAME wrapper, so the
// row under the pointer keeps :hover, focus and scroll never move, and nothing
// flickers. Only the selection/unread classes are synced on unchanged rows.
const KEEP_CLS = ["menu-open", "dragging"];
function syncAttrs(cur, el) {
  const keep = KEEP_CLS.filter((c) => cur.classList.contains(c));
  if (cur.className !== el.className) { cur.className = el.className; keep.forEach((c) => cur.classList.add(c)); }
  for (const at of [...cur.attributes]) if (at.name !== "class" && !el.hasAttribute(at.name)) cur.removeAttribute(at.name);
  for (const at of el.attributes) if (at.name !== "class" && cur.getAttribute(at.name) !== at.value) cur.setAttribute(at.name, at.value);
}
function syncNode(cur, el) {
  syncAttrs(cur, el);
  const m = cur.querySelector(".item-main"), m2 = el.querySelector(".item-main");
  if (m && m2) { const v = m2.getAttribute("aria-current"); if (v == null) m.removeAttribute("aria-current"); else m.setAttribute("aria-current", v); }
}
function patchNode(cur, el) {
  const a = document.activeElement;
  const fk = a && a !== cur && cur.contains(a) && a.dataset.f ? a.dataset.f : null;
  syncAttrs(cur, el);
  cur.replaceChildren(...el.childNodes);
  cur._sig = el._sig;
  if (fk) { const f = cur.querySelector(`[data-f="${fk}"]`); if (f) f.focus({ preventScroll: true }); }
}
const EASE = "cubic-bezier(.16,1,.3,1)";
function reconcile(box, els, o) {
  o = o || {};
  const old = new Map();
  for (const c of box.children) if (c.dataset && c.dataset.key) old.set(c.dataset.key, c);
  const tops = o.flip && !reduced() ? new Map([...old].map(([k, c]) => [k, c.getBoundingClientRect().top])) : null;
  const out = [], fresh = new Set();
  for (const el of els) {
    const k = el.dataset.key, cur = k ? old.get(k) : null;
    if (cur && cur.tagName === el.tagName) {
      old.delete(k);
      if (cur._sig !== el._sig) patchNode(cur, el); else syncNode(cur, el);
      out.push(cur);
    } else { out.push(el); fresh.add(el); }
  }
  let ref = box.firstChild;
  for (const el of out) { if (el === ref) { ref = el.nextSibling; continue; } box.insertBefore(el, ref); }
  while (ref) { const nx = ref.nextSibling; ref.remove(); ref = nx; }
  if (reduced()) return;
  if (o.stagger) {
    let i = 0;
    for (const el of out) { if (!fresh.has(el) || !el.dataset.key) continue; if (i >= 10) break; anim(el, [{ opacity: 0, transform: "translateY(4px)" }, { opacity: 1, transform: "none" }], { duration: 200, delay: i * 24, easing: EASE, fill: "backwards" }); i++; }
  } else if (tops) {
    for (const el of out) {
      const k = el.dataset.key;
      if (fresh.has(el)) { if (k) anim(el, [{ opacity: 0 }, { opacity: 1 }], { duration: 180, easing: EASE }); continue; }
      if (!tops.has(k)) continue;
      const dy = tops.get(k) - el.getBoundingClientRect().top;
      if (Math.abs(dy) > 1) anim(el, [{ transform: `translateY(${dy}px)` }, { transform: "none" }], { duration: 220, easing: EASE });
    }
  }
}

function pill(label, value, count, cur, onPick, iconEl, iconSig) {
  const on = value === cur;
  const b = h("button", {
    class: "pill" + (on ? " on" : "") + (count == null ? " no-cnt" : ""), type: "button", role: "tab", "aria-selected": on ? "true" : "false",
    "data-key": "p:" + S.view + ":" + value, onclick: () => onPick(value),
  }, iconEl || null, h("span", null, label), count != null ? h("span", { class: "cnt" }, count > 99 ? "+۹۹" : fa(count)) : null);
  b._sig = label + "|" + count + "|" + (iconSig || "");
  return b;
}
function renderPills() {
  if (S.view === "settings") return;
  const box = $("#pills");
  let els;
  if (S.view === "sms") {
    const unread = S.threads.filter((t) => t.unread > 0).length;
    const cur = S.filter.sms;
    const pick = (v) => { if (S.filter.sms === v) return; S.filter.sms = v; renderPills(); renderList(); };
    els = [pill("همه", "all", S.threads.length, cur, pick), pill("خوانده‌نشده", "unread", unread, cur, pick)];
  } else {
    const vis = visibleNotifs();
    const active = vis.filter((n) => !snoozedUntil(n.key));
    const apps = [];
    for (const n of active) { const a = apps.find((x) => x.pkg === n.pkg); if (a) a.n++; else apps.push({ pkg: n.pkg, app: n.app || n.pkg, n: 1 }); }
    const snoozed = vis.filter((n) => snoozedUntil(n.key)).length;
    let cur = S.filter.notifs;
    if (cur !== "all" && cur !== "snoozed" && !apps.some((a) => a.pkg === cur)) cur = S.filter.notifs = "all";
    if (cur === "snoozed" && !snoozed) cur = S.filter.notifs = "all";
    const pick = (v) => { if (S.filter.notifs === v) return; S.filter.notifs = v; renderPills(); renderList(); };
    els = [
      pill("همه", "all", active.length, cur, pick),
      ...apps.map((a) => { const ic = smallAppIcon(a.pkg, a.app); return pill(a.app, a.pkg, a.n, cur, pick, ic, ic.firstChild && ic.firstChild.tagName === "IMG" ? "img" : ""); }),
      snoozed ? pill("به‌تعویق‌افتاده", "snoozed", snoozed, cur, pick, ico("clock", "s16")) : null,
    ].filter(Boolean);
  }
  reconcile(box, els);
  box.classList.toggle("more", box.scrollWidth > box.clientWidth + 2);
}

let listSig = "";
function renderList() {
  if (S.view === "settings") return;
  const list = $("#list");
  const base = S.view + "|" + S.filter[S.view === "sms" ? "sms" : "notifs"];
  const sig = base + "|" + S.q;
  const same = sig === listSig, sameBase = listSig.startsWith(base + "|");
  listSig = sig;
  const els = S.view === "sms" ? buildSmsList() : buildNotifList();
  reconcile(list, els, { flip: same, stagger: !same && !sameBase });
  if (!same) list.scrollTop = 0;
}

function emptyState(icon, title, sub) {
  const el = h("div", { class: "list-empty", "data-key": "e:" + title }, ico(icon), h("b", null, title), sub ? h("div", { class: "small" }, sub) : null);
  el._sig = title + (sub || "");
  return el;
}
function skeletons(n) {
  return Array.from({ length: n }, (_, i) => { const r = h("div", { class: "skel-row", "aria-hidden": "true", "data-key": "sk:" + i, style: `opacity:${1 - i * 0.1}` },
    h("span", { class: "skel c" }), h("span", { class: "skel-lines" }, h("span", { class: "skel l1" }), h("span", { class: "skel l2" }))); r._sig = "sk"; return r; });
}
function loadingNote(text) { const el = h("span", { class: "sr", role: "status", "data-key": "sr:" + text }, text); el._sig = text; return el; }

function buildSmsList() {
  if (!S.threads.length && !S.synced) return [loadingNote("در حال دریافت پیامک‌ها…"), ...skeletons(8)];
  let items = S.threads.filter((t) => matches(t.name, t.addr, displayAddr(t.addr), lastMsg(t).body));
  // the open conversation stays put under the unread filter (reading it must not yank it away)
  if (S.filter.sms === "unread") items = items.filter((t) => t.unread > 0 || (S.kind === "sms" && S.sel === t.key));
  const out = items.map(threadRow);
  if (!items.length) out.push(S.q ? emptyState("search-duo", "چیزی پیدا نشد", "نام یا شماره‌ی دیگری را امتحان کنید.")
    : S.filter.sms === "unread" ? emptyState("check-duo", "همه را خوانده‌اید", "پیامک خوانده‌نشده‌ای نمانده.")
    : emptyState("message-duo", "هنوز پیامکی نیست", "پیامک‌های گوشی اینجا همگام می‌شوند."));
  return out;
}
function lastMsg(t) { return t.msgs[t.msgs.length - 1] || { body: "", time: t.last || 0, out: false }; }
function rowOf(e) { return e.currentTarget.closest(".item"); }
function threadRow(t) {
  const key = t.key, last = lastMsg(t);
  const name = t.name || displayAddr(t.addr);
  const sel = S.kind === "sms" && S.sel === key;
  const failed = last.state === "failed", time = shortTime(last.time);
  const cur = () => S.threads.find((x) => x.key === key) || t;
  const row = h("div", { class: "item" + (t.unread ? " unread" : "") + (sel ? " sel" : ""), role: "listitem", "data-key": "t:" + key });
  row._sig = JSON.stringify([name, t.addr, t.unread, last.body, last.out, last.state, time]);
  row.append(
    h("button", { class: "item-main", type: "button", "data-f": "main", "aria-current": sel ? "true" : null, onclick: () => select(key, "sms"),
      oncontextmenu: (e) => { e.preventDefault(); threadMenu(cur(), { x: e.clientX, y: e.clientY }, rowOf(e)); } },
      avatar(name),
      h("div", { class: "item-body" },
        h("div", { class: "item-top" }, h("span", { class: "item-name" }, bdi(name)), h("span", { class: "item-time" }, time)),
        h("div", { class: "item-bottom" },
          failed ? h("span", { class: "item-flags", style: "color:var(--danger)" }, ico("alert-circle")) : null,
          h("span", { class: "item-preview" }, last.out ? "شما: " : "", bdi((last.body || "").replace(/\s+/g, " "))),
          t.unread ? h("span", { class: "badge", role: "img", "aria-label": fa(t.unread) + " خوانده‌نشده" }, fa(t.unread)) : null))),
    h("div", { class: "item-acts" },
      t.unread ? h("button", { class: "item-act read", type: "button", "data-f": "read", "aria-label": "خوانده شد: " + name, title: "خوانده شد", onclick: (e) => { e.stopPropagation(); markRead("sms", key); } }, ico("envelope-open")) : null,
      h("button", { class: "item-act", type: "button", "data-f": "more", "aria-label": "گزینه‌های " + name, title: "گزینه‌ها", onclick: (e) => { e.stopPropagation(); threadMenu(cur(), e.currentTarget, rowOf(e)); } }, ico("dots"))),
  );
  return row;
}

function buildNotifList() {
  if (!S.notifs.length && !S.synced) return [loadingNote("در حال دریافت اعلان‌ها…"), ...skeletons(8)];
  const f = S.filter.notifs, out = [];
  const vis = visibleNotifs().filter((n) => matches(n.title, n.text, n.app, n.big, n.conv, n.media && n.media.title, n.media && n.media.artist));
  let items;
  if (f === "snoozed") {
    items = vis.filter((n) => snoozedUntil(n.key));
    out.push(groupLabel("clock", "به تعویق افتاده"), ...items.map(notifRow));
  } else {
    items = vis.filter((n) => !snoozedUntil(n.key) && (f === "all" || n.pkg === f));
    const pinned = items.filter((n) => isPinned(n.key));
    const ongoing = items.filter((n) => !isPinned(n.key) && (n.ongoing || isMedia(n)));
    const rest = items.filter((n) => !isPinned(n.key) && !(n.ongoing || isMedia(n)));
    if (pinned.length) out.push(groupLabel("pin", "سنجاق‌شده"), ...pinned.map(notifRow));
    if (ongoing.length) out.push(groupLabel("sparkles", "در جریان"), ...ongoing.map(notifRow));
    if (f === "all" && rest.length) {
      const groups = [];
      for (const n of rest) { const g = groups.find((x) => x.pkg === n.pkg); if (g) g.items.push(n); else groups.push({ pkg: n.pkg, app: n.app || n.pkg, items: [n] }); }
      for (const g of groups) out.push(appGroupLabel(g), ...g.items.map(notifRow));
    } else if (rest.length) {
      if (pinned.length || ongoing.length) out.push(groupLabel("bell", "اعلان‌ها"));
      out.push(...rest.map(notifRow));
    }
  }
  if (!items.length) out.push(S.q ? emptyState("search-duo", "چیزی پیدا نشد", "عبارت دیگری را امتحان کنید.")
    : f === "snoozed" ? emptyState("bell-duo", "اعلانی به تعویق نیفتاده")
    : emptyState("bell-duo", "اعلانی روی گوشی نیست", "اعلان‌های تازه همین‌جا می‌آیند."));
  return out;
}
function groupLabel(icon, text) { const el = h("div", { class: "group-label", "data-key": "l:" + text }, ico(icon), h("span", { class: "grow" }, text)); el._sig = text; return el; }
function appGroupLabel(g) {
  const muted = appPref(g.pkg).mute;
  const ic = smallAppIcon(g.pkg, g.app);
  const el = h("div", { class: "group-label", "data-key": "g:" + g.pkg },
    ic, h("span", { class: "grow" }, bdi(g.app)), muted ? ico("bell-off") : null,
    h("button", { class: "icon-btn", type: "button", "data-f": "more", "aria-label": "گزینه‌های " + g.app, title: "گزینه‌ها", onclick: (e) => appMenu(g.pkg, g.app, e.currentTarget) }, ico("dots", "s16")));
  el._sig = g.app + "|" + !!muted + "|" + (ic.firstChild && ic.firstChild.tagName === "IMG");
  return el;
}
function notifPreview(n) {
  if (n.style === "media" && n.media) return [n.media.artist, n.media.album].filter(Boolean).join(" · ") || n.text || n.app;
  if (isMedia(n)) return n.text || n.app;
  if (n.messages && n.messages.length) { const m = n.messages[n.messages.length - 1]; return (m.from ? m.from + ": " : "") + m.text; }
  if (n.style === "progress" && n.progress) return (n.text || "") + (n.progress.ind ? "" : " · " + fa(Math.round((n.progress.cur / (n.progress.max || 1)) * 100)) + "٪");
  return n.text || n.big || n.sub || n.app;
}
function hasReadAction(n) { return !!(n && (n.actions || []).some((a) => a.sem === 2)); }
function canReadNotif(n) { return !!n && (!!n.unseen || hasReadAction(n)); }
const dataSig = (o) => JSON.stringify(o, (k, v) => (k === "_stamp" ? undefined : v));
function notifRow(n) {
  const key = n.key;
  const sel = S.kind === "notif" && S.sel === key;
  const media = isMedia(n);
  const title = media ? mediaTitle(n) : (n.conv || n.title || n.app);
  const until = snoozedUntil(key);
  const playing = media && mediaState(n) === "playing";
  const time = until ? untilLabel(until) : shortTime(n.time);
  const cur = () => S.notifs.find((x) => x.key === key) || n;
  const row = h("div", { class: "item" + (n.unseen ? " unread" : "") + (sel ? " sel" : ""), role: "listitem", "data-key": "n:" + key });
  const face = notifFace(n);
  row._sig = dataSig([n, time, isPinned(key), !!appPref(n.pkg).mute, imgKey(n.large), imgKey(n.icon || n.pkg)]);
  row.append(
    h("div", { class: "swipe-bg", "aria-hidden": "true" }, ico("trash")),
    h("button", { class: "item-main", type: "button", "data-f": "main", "aria-current": sel ? "true" : null,
      onclick: (e) => { if (rowOf(e)._dragged) { e.preventDefault(); return; } select(key, "notif"); },
      oncontextmenu: (e) => { e.preventDefault(); notifMenu(cur(), { x: e.clientX, y: e.clientY }, rowOf(e)); } },
      face,
      h("div", { class: "item-body" },
        h("div", { class: "item-top" },
          h("span", { class: "item-name" }, bdi(title)),
          media ? eq(playing) : null,
          h("span", { class: "item-time" }, time)),
        h("div", { class: "item-bottom" },
          h("span", { class: "item-preview" }, bdi(notifPreview(n).replace(/\s+/g, " "))),
          h("span", { class: "item-flags" }, isPinned(key) ? ico("pin-filled", "pin") : null, appPref(n.pkg).mute ? ico("bell-off") : null),
          n.unseen ? h("span", { class: "unseen-dot", role: "img", "aria-label": "دیده‌نشده" }) : null))),
    h("div", { class: "item-acts" },
      canReadNotif(n) ? h("button", { class: "item-act read", type: "button", "data-f": "read", "aria-label": "خوانده شد: " + title, title: "خوانده شد", onclick: (e) => { e.stopPropagation(); markRead("notif", key); } }, ico("envelope-open")) : null,
      h("button", { class: "item-act", type: "button", "data-f": "more", "aria-label": "گزینه‌های " + title, title: "گزینه‌ها", onclick: (e) => { e.stopPropagation(); notifMenu(cur(), e.currentTarget, rowOf(e)); } }, ico("dots"))),
  );
  if (n.clearable) enableSwipe(row.querySelector(".item-main"), key);
  return row;
}

// Drag a row toward the end edge to dismiss it. Bound to .item-main; the row is
// looked up at event time because reconcile may move the main into a kept wrapper.
function enableSwipe(main, key) {
  let x0 = 0, y0 = 0, dx = 0, active = false, pid = null;
  const row = () => main.closest(".item");
  main.addEventListener("pointerdown", (e) => { if (e.button !== 0) return; x0 = e.clientX; y0 = e.clientY; dx = 0; active = false; pid = e.pointerId; const r = row(); if (r) r._dragged = false; });
  main.addEventListener("pointermove", (e) => {
    if (pid !== e.pointerId) return;
    const mx = e.clientX - x0, my = e.clientY - y0, r = row(); if (!r) return;
    if (!active) { if (Math.abs(mx) > 10 && Math.abs(mx) > Math.abs(my) * 1.4 && mx < 0) { active = true; r._dragged = true; main.setPointerCapture(pid); r.classList.add("dragging"); } else return; }
    dx = Math.min(0, mx);
    main.style.transform = `translateX(${dx}px)`;
    r.querySelector(".swipe-bg").style.opacity = Math.min(1, -dx / 90);
  });
  const end = () => {
    if (pid == null) return;
    pid = null;
    const r = row();
    if (!active || !r) return;
    r.classList.remove("dragging");
    if (dx < -90) { dismissNotif(key, r, dx); }
    else {
      main.style.transform = ""; r.querySelector(".swipe-bg").style.opacity = 0;
      anim(main, [{ transform: `translateX(${dx}px)` }, { transform: "none" }], { duration: 200, easing: EASE });
    }
    requestAnimationFrame(() => { r._dragged = false; });
  };
  main.addEventListener("pointerup", end); main.addEventListener("pointercancel", end);
}

function dismissNotif(key, row, fromX) {
  row = row || $(`#list [data-key="n:${CSS.escape(key)}"]`);
  send({ cmd: "dismiss", key });
  const done = () => removeNotif(key, false);
  if (!row || reduced()) { done(); return; }
  const main = row.querySelector(".item-main");
  const a = anim(main, [{ transform: `translateX(${fromX || 0}px)`, opacity: 1 }, { transform: "translateX(-60%)", opacity: 0 }], { duration: 200, easing: "cubic-bezier(.55,0,1,.45)", fill: "forwards" });
  if (a) a.onfinish = done; else done();
}
function removeNotif(key, animate) {
  const row = $(`#list [data-key="n:${CSS.escape(key)}"]`);
  const finish = () => {
    S.notifs = S.notifs.filter((n) => n.key !== key);
    if (S.kind === "notif" && S.sel === key) select(null);
    renderSide(); renderHead(); renderPills(); renderList();
  };
  if (animate && row && !reduced() && row.isConnected) {
    const a = anim(row, [{ opacity: 1 }, { opacity: 0 }], { duration: 160, easing: "cubic-bezier(.55,0,1,.45)", fill: "forwards" });
    if (a) { a.onfinish = finish; return; }
  }
  finish();
}

function select(key, kind) {
  const changed = S.sel !== key || S.kind !== kind;
  S.sel = key; S.kind = key ? kind : null;
  send({ cmd: "open", key: key || null, kind: key ? kind : null });
  if (kind === "sms") { const t = S.threads.find((x) => x.key === key); if (t) t.unread = 0; }
  if (kind === "notif") { const n = S.notifs.find((x) => x.key === key); if (n) n.unseen = false; }
  $("#inbox").classList.toggle("has-sel", !!S.kind);
  renderSide(); renderHead(); renderPills(); renderList(); renderPane(!changed);
  if (key && kind === "sms" && changed && !$("#composer").hidden) $("#msg").focus({ preventScroll: true });
}
function markRead(kind, key) {
  send({ cmd: "mark_read", kind, key });
  if (kind === "sms") { const t = S.threads.find((x) => x.key === key); if (t) t.unread = 0; }
  else { const n = S.notifs.find((x) => x.key === key); if (n) n.unseen = false; }
  renderSide(); renderHead(); renderPills(); renderList();
  if (S.sel === key) renderPane(true);
}

// ---------------- detail pane ----------------
function paneBtn(icon, label, onclick, cls) {
  const id = "a:" + String(icon).replace("-filled", "");
  const b = h("button", { class: "icon-btn solid " + (cls || ""), type: "button", "aria-label": label, title: label, "data-key": id, "data-f": id, onclick }, typeof icon === "string" ? ico(icon) : icon);
  b._sig = icon + "|" + label + "|" + (cls || "");
  return b;
}
let paneSig = "", bodySig = "", faceSig = "", emptySig = "";
function renderEmpty() {
  const sms = S.view === "sms";
  $("#empty-title").textContent = sms ? "یک گفتگو را انتخاب کنید" : "یک اعلان را انتخاب کنید";
  $("#empty-sub").textContent = sms ? "پیامک‌های گوشی اینجا همگام می‌شوند." : "اعلان‌های گوشی همین‌جا، با همه‌ی دکمه‌هایشان.";
  if (emptySig === S.view) return;
  emptySig = S.view;
  const key = (label, kbd, run) => h("button", { class: "empty-key", type: "button", onclick: run }, h("span", null, label), h("kbd", { class: "kbd" }, kbd));
  rc($("#empty-keys"),
    sms ? key("پیام جدید", "Ctrl N", () => openNewMsg()) : null,
    key("جست‌وجو", "Ctrl F", () => $("#search").focus()));
}
function threadBodySig(t) { return JSON.stringify([t.key, t.msgs.length, t.msgs.slice(-12), multiSim() && S.sims, S.settings.sim]); }
function notifBodySig(n) {
  if (isMedia(n)) return mediaSig(n);
  const m = n.media ? { ...n.media, state: 0, pos: 0 } : null;
  const ids = [n.picture, n.large, n.icon || n.pkg, m && m.art, ...(n.actions || []).map((a) => a.icon)].map(imgKey);
  return dataSig([{ ...n, media: m, _fbState: 0 }, ids, !!volStream("music"), isMedia(n) ? "" : shortTime(n.time)]);
}
// The player is rebuilt only when what it shows changes (track, cover, buttons
// it offers). Play/pause, position, the repost time and the play/pause action
// swapping its label are patched in place, so clicking never makes it jump.
function mediaSig(n) {
  const m = n.media, acts = n.actions || [];
  const extras = acts.filter((a) => !transportOf(a) && !MEDIA_GLYPHS.includes(glyphFor(a, "media"))).map((a) => [a.title, imgKey(a.icon)]);
  const has = (k) => acts.some((a) => transportOf(a) === k);
  const core = m ? [m.title, m.artist, m.album, imgKey(m.art), m.dur > 0, m.seek, m.prev, m.next]
    : [n.title, n.text, n.sub, has("prev"), has("next")];
  return dataSig(["media", n.key, !m, n.app, n.pkg, core, imgKey(n.large), imgKey(n.picture), imgKey(n.icon || n.pkg), extras, !!volStream("music")]);
}
function renderPane(keepScroll, oldLen) {
  if (S.view === "settings") return;
  const pane = $("#pane"), empty = $("#empty"), thread = $("#thread");
  const t = S.kind === "sms" ? S.threads.find((x) => x.key === S.sel) : null;
  const n = S.kind === "notif" ? S.notifs.find((x) => x.key === S.sel) : null;
  if (!t && !n) {
    stopMediaTicker();
    pane.hidden = true; empty.hidden = false; paneSig = ""; bodySig = ""; faceSig = "";
    renderEmpty();
    return;
  }
  const sig = S.kind + ":" + (S.sel || "");
  const fresh = sig !== paneSig;
  paneSig = sig;
  pane.hidden = false; empty.hidden = true;
  thread.classList.toggle("notif", !!n); pane.classList.toggle("is-notif", !!n);
  let canSend = true, placeholder = "پیام بنویسید…", btns;
  const bs = t ? threadBodySig(t) : notifBodySig(n);
  const rebuild = fresh || bs !== bodySig;
  bodySig = bs;
  const frag = rebuild ? document.createDocumentFragment() : null;
  const prevScroll = thread.scrollTop, atBottom = thread.scrollHeight - thread.scrollTop - thread.clientHeight < 40;

  if (t) {
    const name = t.name || displayAddr(t.addr);
    const fs = "a:" + name;
    if (fresh || fs !== faceSig) { faceSig = fs; setPaneAvatar(avatar(name)); }
    rc($("#pane-title"), bdi(name));
    const sub = $("#pane-sub"); rc(sub);
    if (t.name) sub.append(h("bdi", { dir: "ltr" }, displayAddr(t.addr)), " · ");
    sub.append("پیامک");
    const convSim = multiSim() && simById(lastSim(t) || (askMode() ? 0 : autoSim(t)));
    if (convSim) sub.append(" با ", simTag(convSim, "head"));
    btns = [paneBtn("copy", "کپی شماره", () => copyText(t.addr, "شماره کپی شد.")), paneBtn("dots", "گزینه‌های بیشتر", (e) => threadMenu(S.threads.find((x) => x.key === t.key) || t, e.currentTarget))];
    if (frag) {
      let lastDay = null, prev = null;
      t.msgs.forEach((m, i) => {
        const d = dayStart(m.time);
        if (d !== lastDay) { frag.append(h("div", { class: "day" }, dayLabel(m.time))); lastDay = d; prev = null; }
        const cont = prev && prev.out === m.out && m.time - prev.time < 3 * 6e4;
        const b = bubble(m, t, cont, !!prev && !cont);
        if (!fresh && oldLen != null && i >= oldLen) b.classList.add("pop");
        frag.append(b); prev = m;
      });
    }
    placeholder = "پیامک به " + name + "…";
  } else {
    const fs = "n:" + n.key + imgKey(n.large) + imgKey(n.icon || n.pkg);
    if (fresh || fs !== faceSig) { faceSig = fs; setPaneAvatar(notifFace(n)); }
    rc($("#pane-title"), bdi(isMedia(n) ? mediaTitle(n) : (n.conv || n.title || n.app)));
    rc($("#pane-sub"), joinDots([n.app, n.sub, shortTime(n.time)]));
    const pinned = isPinned(n.key), key = n.key;
    const cur = () => S.notifs.find((x) => x.key === key) || n;
    // optional buttons first (they sit nearest the title); pin, snooze and more stay anchored at the end edge
    btns = [
      hasReadAction(n) ? paneBtn("envelope-open", "خوانده شد", () => markRead("notif", key)) : null,
      n.clearable ? paneBtn("trash", "حذف از گوشی", () => dismissNotif(key)) : null,
      paneBtn(pinned ? "pin-filled" : "pin", pinned ? "برداشتن سنجاق" : "سنجاق به بالا", () => togglePin(key), pinned ? "on" : ""),
      paneBtn("clock", "تعویق", (e) => snoozeMenu(cur(), e.currentTarget)),
      paneBtn("dots", "گزینه‌های بیشتر", (e) => notifMenu(cur(), e.currentTarget)),
    ].filter(Boolean);
    if (frag) buildNotifBody(n, frag);
    canSend = !!n.reply;
    placeholder = n.reply_label ? n.reply_label + "…" : "پاسخ…";
  }
  reconcile($("#pane-actions"), btns);
  if (frag) {
    rc(thread, frag);
    if (t) thread.scrollTop = fresh || !keepScroll || atBottom ? thread.scrollHeight : prevScroll;
    else thread.scrollTop = fresh ? 0 : prevScroll;
    if (fresh) anim(thread, [{ opacity: 0 }, { opacity: 1 }], { duration: 140, easing: EASE });
  }
  $("#composer").hidden = !canSend;
  if (t) simChip($("#sim-chip"), t.key, t); else $("#sim-chip").hidden = true;
  $("#msg").placeholder = placeholder;
  updateSend();
  if (n && isMedia(n)) { patchMedia(n); startMediaTicker(); } else stopMediaTicker();
}
function setPaneAvatar(el) { const old = $("#pane-avatar"); el.id = "pane-avatar"; old.replaceWith(el); }

function bubble(m, t, cont, gap) {
  const cls = "bubble" + (m.out ? " out" : "") + (cont ? " cont" : m.out ? " tail-out" : " tail-in") + (gap ? " gap" : "") +
    (m.state === "failed" ? " failed" : m.state === "sending" ? " sending" : "");
  const meta = h("div", { class: "meta" }, tf.format(m.time));
  const sm = multiSim() && simById(m.sim);
  if (sm) meta.prepend(simTag(sm));
  if (m.out && m.state === "ok") meta.append(ico("check"));
  if (m.state === "sending") meta.append(h("span", { class: "spinner", style: "width:12px;height:12px;border-width:1.5px", role: "img", "aria-label": "در حال ارسال" }));
  if (m.state === "failed") meta.append(ico("alert-circle"), errText(m.err), h("button", { class: "retry", type: "button", onclick: () => send({ cmd: "retry_sms", key: t.key, local: m.local }) }, ico("refresh"), "تلاش دوباره"));
  return h("div", { class: cls }, h("span", { dir: "auto" }, m.body), meta);
}

// ---- notification bodies by style ----
function buildNotifBody(n, frag) {
  const acts = (n.actions || []).slice();
  if (isMedia(n)) { frag.append(mediaCard(n, acts)); return; }
  if (n.style === "call") { frag.append(callCard(n, acts)); return; }
  if (n.messages && n.messages.length) {
    let prev = null;
    for (const m of n.messages) {
      const out = !m.from;
      const cont = prev && prev.from === m.from;
      if (out) frag.append(h("div", { class: "bubble out" + (cont ? " cont" : " tail-out") }, h("span", { dir: "auto" }, m.text), h("div", { class: "meta" }, m.time ? tf.format(m.time) : "")));
      else frag.append(h("div", { class: "msg-row" + (cont ? " cont" : ""), style: cont ? "" : "margin-top:6px" },
        avatar(m.from),
        h("div", { class: "bubble" + (cont ? " cont" : " tail-in") },
          cont ? null : h("span", { class: "from", style: `color:${colorFor(m.from)}` }, bdi(m.from)),
          h("span", { dir: "auto" }, m.text), h("div", { class: "meta" }, m.time ? tf.format(m.time) : ""))));
      prev = m;
    }
    if (acts.length) frag.append(h("div", { class: "actions", style: "margin-top:12px" }, acts.map((a) => actBtn(n, a))));
    return;
  }
  const card = h("div", { class: "ncard" });
  if (n.title) card.append(h("h2", null, bdi(n.title)));
  if (n.sub) card.append(h("div", { class: "sub" }, bdi(n.sub)));
  if (n.style === "inbox" && n.big) {
    const lines = n.big.split(/\n+/).filter(Boolean);
    card.append(h("ul", { class: "inbox-lines" }, lines.map((l) => h("li", { dir: "auto" }, l))));
  } else card.append(h("div", { dir: "auto" }, n.big || n.text || ""));
  if (n.style === "bigpicture" || n.picture) {
    // the frame is reserved (16:9) before the picture arrives; a shimmer stands in while it loads
    const ready = n.picture && imgReady(n.picture), loading = !ready && imgLoading(n.picture);
    const box = h("div", { class: "big-pic" + (loading ? " skel" : "") });
    if (ready) box.append(h("img", { src: iconUrl(n.picture), alt: n.title ? "تصویر " + n.title : "تصویر اعلان" }));
    else if (!loading) box.append(ico("image"));
    card.append(box);
  }
  if (n.progress && (n.progress.max || n.progress.ind)) {
    const p = n.progress, pct = p.ind ? 0 : Math.max(0, Math.min(1, p.cur / (p.max || 1)));
    card.append(h("div", { class: "prog" + (p.ind ? " ind" : ""), role: "progressbar", "aria-valuemin": "0", "aria-valuemax": "100", "aria-valuenow": p.ind ? null : String(Math.round(pct * 100)) },
      h("i", { style: p.ind ? "" : `transform:scaleX(${pct})` })));
    card.append(h("div", { class: "prog-label" }, h("span", null, p.ind ? "در حال انجام…" : fa(Math.round(pct * 100)) + "٪"), h("span", null, p.ind || !p.max ? "" : faDigits(p.cur) + " از " + faDigits(p.max))));
  }
  card.append(h("div", { class: "meta" }, ico("clock", "s16"), joinDots([n.app, shortTime(n.time)])));
  if (acts.length) card.append(h("div", { class: "actions" }, acts.map((a) => actBtn(n, a))));
  frag.append(card);
}
// Feedback is immediate: the pill confirms with a check the moment it is pressed.
function actBtn(n, a) {
  const icon = actionIcon(a, n.style);
  const b = h("button", { class: "act", type: "button", title: a.title, onclick: () => {
    send({ cmd: "action", key: n.key, idx: a.idx });
    clearTimeout(b._t);
    b.classList.add("done"); b.firstChild.replaceWith(ico("check", "swap"));
    b._t = setTimeout(() => { if (!b.isConnected) return; b.classList.remove("done"); b.firstChild.replaceWith(icon); }, 1600);
  } }, icon, h("span", { class: "act-label", dir: "auto" }, a.title));
  return b;
}

// ---- media player ----
function livePos(n) {
  const m = n.media; if (!m) return 0;
  let p = m.pos || 0;
  if (m.state === "playing") p += (Date.now() - (n._stamp || Date.now())) * (m.speed || 1);
  return m.dur ? Math.max(0, Math.min(m.dur, p)) : Math.max(0, p);
}
// Optimistic: the card and the row change at once; Rust's next notif upsert reconciles.
function mediaCmd(n, op, pos) {
  send({ cmd: "media", key: n.key, op, pos: Math.round(pos || 0) });
  const m = n.media;
  if (op === "toggle" || op === "play" || op === "pause") {
    m.pos = livePos(n); n._stamp = Date.now();
    m.state = op === "play" ? "playing" : op === "pause" ? "paused" : (m.state === "playing" ? "paused" : "playing");
  } else if (op === "seek") { m.pos = pos; n._stamp = Date.now(); }
  if (S.kind === "notif" && S.sel === n.key) patchMedia(n);
  renderList();
}
const MEDIA_GLYPHS = ["play-filled", "pause-filled", "skip-next-filled", "skip-prev-filled"];
function mediaArt(n, m) {
  const ids = [m.art, n.large, n.picture].filter(Boolean);
  const artId = ids.find((id) => imgReady(id));
  if (artId) return { id: artId, el: h("div", { class: "art" }, h("img", { src: iconUrl(artId), alt: "کاور " + (m.title || "") })) };
  if (ids.some(imgLoading)) return { id: null, el: h("div", { class: "art skel", "aria-hidden": "true" }) };
  const appId = n.icon || n.pkg;
  return { id: null, el: h("div", { class: "art gen", style: `--c:${colorFor(n.app || n.pkg)}`, "aria-hidden": "true" },
    ico("music-note"), appId && imgReady(appId) ? h("img", { class: "art-app", src: iconUrl(appId), alt: "" }) : null) };
}
function mediaCard(n, acts) {
  // Without a MediaSession (some players only post transport actions), fall back to the notification itself.
  const fb = !n.media, key = n.key;
  const m = n.media || { title: n.title, artist: n.text, album: n.sub };
  const cur = () => S.notifs.find((x) => x.key === key) || n;
  const card = h("div", { class: "player" + (fb ? " fb" : ""), "data-media": key });
  const art = mediaArt(n, m);
  if (art.id) card.append(h("div", { class: "player-bg", style: `background-image:url("${iconUrl(art.id)}")`, "aria-hidden": "true" }));
  card.append(h("div", { class: "player-in" }, art.el,
    h("div", { class: "player-info" },
      h("div", { class: "player-app" }, smallAppIcon(n.pkg, n.app), h("span", { dir: "auto" }, n.app), eq(mediaState(n) === "playing")),
      h("div", { class: "player-title" }, bdi(m.title || n.title || "بدون نام")),
      m.artist ? h("div", { class: "player-artist" }, bdi(m.artist)) : null,
      m.album ? h("div", { class: "player-album" }, bdi(m.album)) : null)));
  // Timeline and transport are LTR by convention (time flows left to right), even in RTL UI.
  const ctl = h("div", { class: "player-ctl", dir: "ltr" });
  if (!fb && m.dur > 0) {
    const track = h("div", { class: "track" + (m.seek ? " seekable" : ""), role: m.seek ? "slider" : "progressbar", tabindex: m.seek ? "0" : null,
      "aria-label": "پیشرفت پخش", "aria-valuemin": "0", "aria-valuemax": String(Math.round(m.dur / 1000)) },
      h("div", { class: "track-bar" }, h("div", { class: "track-fill" })), h("div", { class: "track-head" }, h("div", { class: "track-thumb" })));
    if (m.seek) enableSeek(track, key);
    ctl.append(track, h("div", { class: "times" }, h("span", { class: "t-pos" }, fmtDur(livePos(n))), h("span", null, fmtDur(m.dur))));
  }
  const tp = (k, nn) => ((nn || cur()).actions || []).find((a) => transportOf(a) === k);
  const prevA = tp("prev", n), nextA = tp("next", n);
  const fire = (a) => send({ cmd: "action", key, idx: a.idx });
  const extras = acts.filter((a) => !transportOf(a) && !MEDIA_GLYPHS.includes(glyphFor(a, "media")))
    .sort((x, y) => (glyphFor(x, "media") === "x") - (glyphFor(y, "media") === "x")); // a close/cancel sits at the far end
  const playBtn = h("button", { class: "ctl main", type: "button",
    onclick: () => {
      const nn = cur();
      if (nn.media) { mediaCmd(nn, "toggle"); return; }
      const pl = mediaState(nn) === "playing";
      // Some players lag a repost behind: fall back to whichever play/pause action is there.
      const a = (pl ? tp("pause", nn) : tp("play", nn)) || tp("toggle", nn) || tp(pl ? "play" : "pause", nn);
      if (!a) return;
      fire(a); nn._fbState = pl ? "paused" : "playing"; patchMedia(nn); renderList();
    } });
  playBtn._fb = fb;
  const side = (a) => a ? extraBtn(n, a) : h("span", { class: "ctl-ph", "aria-hidden": "true" });
  ctl.append(h("div", { class: "controls" },
    side(extras[0]),
    h("span", { class: "spacer" }),
    h("button", { class: "ctl", type: "button", "aria-label": "قبلی", title: "قبلی", disabled: (fb ? !prevA : m.prev === false) ? true : null, onclick: () => { const nn = cur(); if (nn.media) mediaCmd(nn, "prev"); else { const a = tp("prev", nn); if (a) fire(a); } } }, ico("skip-prev-filled")),
    playBtn,
    h("button", { class: "ctl", type: "button", "aria-label": "بعدی", title: "بعدی", disabled: (fb ? !nextA : m.next === false) ? true : null, onclick: () => { const nn = cur(); if (nn.media) mediaCmd(nn, "next"); else { const a = tp("next", nn); if (a) fire(a); } } }, ico("skip-next-filled")),
    h("span", { class: "spacer" }),
    side(extras[extras.length > 1 ? extras.length - 1 : -1])));
  if (extras.length > 2) ctl.append(h("div", { class: "player-extras" }, extras.slice(1, -1).map((a) => extraBtn(n, a))));
  if (volStream("music")) ctl.append(volRow("music", true));
  card.append(ctl);
  return card;
}
// Dynamic bits of the player, patched in place (no rebuild, no entrance animation).
function patchMedia(n) {
  const card = $("#thread .player"); if (!card || card.dataset.media !== n.key) return;
  const state = mediaState(n), playing = state === "playing" || state === "buffering";
  card.classList.toggle("paused", !playing);
  const e = card.querySelector(".player-app .eq"); if (e) e.classList.toggle("paused", state !== "playing");
  const pb = card.querySelector(".ctl.main");
  if (pb && pb._playing !== playing) {
    const first = pb._playing == null;
    pb._playing = playing;
    const lbl = playing ? "مکث" : "پخش";
    pb.setAttribute("aria-label", lbl); pb.title = lbl;
    rc(pb, ico(playing ? "pause-filled" : "play-filled", first || reduced() ? "" : "swap"));
  }
  if (pb && pb._fb) {
    const ts = (n.actions || []).map(transportOf);
    pb.disabled = !(ts.includes("toggle") || ts.includes("pause") || ts.includes("play"));
  }
  mediaProgress(card, n);
}
function mediaProgress(card, n) {
  const m = n.media, track = card.querySelector(".track");
  if (!m || !m.dur || !track || (track._dragging && track._dragging())) return;
  const fill = track.querySelector(".track-fill"), head = track.querySelector(".track-head");
  (track._anims || []).forEach((a) => a.cancel()); track._anims = [];
  const p = livePos(n), f = p / m.dur;
  fill.style.transform = `scaleX(${f})`; head.style.transform = `translateX(${(f - 1) * 100}%)`;
  // While playing the bar glides on the compositor (one linear animation to the end), not in 250 ms steps.
  if (m.state === "playing" && f < 1 && fill.animate) {
    const left = (m.dur - p) / (m.speed || 1), o = { duration: left, easing: "linear", fill: "forwards" };
    track._anims = [fill.animate([{ transform: `scaleX(${f})` }, { transform: "scaleX(1)" }], o), head.animate([{ transform: `translateX(${(f - 1) * 100}%)` }, { transform: "translateX(0%)" }], o)];
  }
  mediaText(card, n);
}
function mediaText(card, n) {
  const m = n.media, track = card.querySelector(".track"); if (!m || !m.dur || !track || (track._dragging && track._dragging())) return;
  const p = livePos(n), tp = card.querySelector(".t-pos"), txt = fmtDur(p);
  if (tp.textContent !== txt) tp.textContent = txt;
  track.setAttribute("aria-valuenow", String(Math.round(p / 1000)));
  track.setAttribute("aria-valuetext", txt + " از " + fmtDur(m.dur));
}
const GLYPH_FA = { x: "بستن", heart: "علاقه‌مندی", "thumbs-up": "پسندیدن", "thumbs-down": "نپسندیدن", trash: "حذف", "stop-square": "توقف", "bell-off": "بی‌صدا", "share-nodes": "اشتراک‌گذاری", download: "دانلود" };
function actLabel(a, g) { return /[\u0600-\u06FF]/.test(a.title || "") ? a.title : GLYPH_FA[g] || a.title || ""; }
function extraBtn(n, a) {
  const g = glyphFor(a, "media"), lbl = actLabel(a, g);
  const b = h("button", { class: "ctl extra", type: "button", "aria-label": lbl, title: lbl, onclick: () => {
    send({ cmd: "action", key: n.key, idx: a.idx });
    if (g === "heart") { const on = !b.classList.contains("liked"); b.classList.toggle("liked", on); rc(b, ico(on ? "heart-filled" : "heart", "swap")); b.setAttribute("aria-pressed", String(on)); }
  } }, actionIcon(a, "media"));
  return b;
}
function enableSeek(track, key) {
  let dragging = false;
  const nn = () => S.notifs.find((x) => x.key === key);
  const frac = (e) => { const r = track.getBoundingClientRect(); return Math.max(0, Math.min(1, (e.clientX - r.left) / r.width)); };
  const show = (f) => {
    (track._anims || []).forEach((a) => a.cancel()); track._anims = [];
    track.querySelector(".track-fill").style.transform = `scaleX(${f})`; track.querySelector(".track-head").style.transform = `translateX(${(f - 1) * 100}%)`;
    const n = nn(), tp = track.parentNode.querySelector(".t-pos"); if (tp && n && n.media) tp.textContent = fmtDur(f * n.media.dur);
  };
  track.addEventListener("pointerdown", (e) => { if (e.button !== 0) return; dragging = true; track.classList.add("drag"); track.setPointerCapture(e.pointerId); show(frac(e)); });
  track.addEventListener("pointermove", (e) => { if (dragging) show(frac(e)); });
  track.addEventListener("pointerup", (e) => { if (!dragging) return; dragging = false; track.classList.remove("drag"); const n = nn(); if (n && n.media) mediaCmd(n, "seek", frac(e) * n.media.dur); });
  track.addEventListener("pointercancel", () => { dragging = false; track.classList.remove("drag"); const n = nn(); if (n) patchMedia(n); });
  track.addEventListener("keydown", (e) => {
    const step = { ArrowRight: 5000, ArrowLeft: -5000 }[e.key], n = nn();
    if (step && n && n.media) { e.preventDefault(); mediaCmd(n, "seek", Math.max(0, Math.min(n.media.dur, livePos(n) + step))); }
  });
  track._dragging = () => dragging;
}
let mediaTimer = 0;
function startMediaTicker() { if (mediaTimer) return; mediaTimer = setInterval(() => {
  const card = $("#thread .player"); if (!card) { stopMediaTicker(); return; }
  const n = S.notifs.find((x) => x.key === card.dataset.media); if (n && n.media) mediaText(card, n);
}, 1000); }
function stopMediaTicker() { clearInterval(mediaTimer); mediaTimer = 0; }

// ---- call ----
function callCard(n, acts) {
  const answer = acts.find((a) => glyphFor(a, "call") === "phone");
  const decline = acts.find((a) => glyphFor(a, "call") === "phone-down" || (a !== answer && glyphFor(a, "call") === "x"));
  const rest = acts.filter((a) => a !== answer && a !== decline);
  const name = n.title || n.app;
  const face = n.large && imgReady(n.large) ? h("div", { class: "avatar" }, h("img", { src: iconUrl(n.large), alt: "" })) : avatar(name);
  const card = h("div", { class: "call" },
    h("div", { class: "call-av", "aria-hidden": "true" }, h("span", { class: "ring" }), h("span", { class: "ring r2" }), face),
    h("h2", null, bdi(name)), h("div", { class: "sub" }, bdi(n.text || "تماس ورودی")),
    h("div", { class: "call-btns" },
      decline ? h("button", { class: "call-btn decline", type: "button", onclick: () => send({ cmd: "action", key: n.key, idx: decline.idx }) }, h("span", { class: "c" }, ico("phone-down")), h("span", { dir: "auto" }, decline.title)) : null,
      answer ? h("button", { class: "call-btn answer", type: "button", onclick: () => send({ cmd: "action", key: n.key, idx: answer.idx }) }, h("span", { class: "c" }, ico("phone")), h("span", { dir: "auto" }, answer.title)) : null));
  if (rest.length) card.append(h("div", { class: "actions", style: "justify-content:center;margin-top:20px" }, rest.map((a) => actBtn(n, a))));
  return card;
}

// ---------------- SIM cards ----------------
const SIM_TINT = ["#2f7cf6", "#e3a008"];
function sortSims(a) { return (a || []).slice().sort((x, y) => (x.slot || 0) - (y.slot || 0)); }
function multiSim() { return S.sims.length >= 2; }
function simById(id) { return id > 0 ? S.sims.find((x) => x.id === id) || null : null; }
function simColor(sm) { return argb(sm.color) || SIM_TINT[(sm.slot || 0) % 2]; }
function simName(sm) { return "سیم " + fa((sm.slot || 0) + 1); }
function simCarrier(sm) { return (sm.name || "").trim() || (sm.carrier || "").trim(); }
function simFull(sm) { const c = simCarrier(sm); return simName(sm) + (c ? " · " + c : ""); }
function simDot(sm) { return h("span", { class: "sim-dot", style: `--sc:${simColor(sm)}`, "aria-hidden": "true" }); }
function simTag(sm, cls) { return h("span", { class: "sim-tag " + (cls || ""), title: simFull(sm) }, simDot(sm), simName(sm)); }
function lastSim(t) { if (t) for (let i = t.msgs.length - 1; i >= 0; i--) if (t.msgs[i].sim > 0) return t.msgs[i].sim; return 0; }
function askMode() { return S.settings.sim === -1 && multiSim(); }
// The SIM the UI sends with when nobody chose one: settings.sim>0, else this thread's last SIM, else the phone's default.
function autoSim(t) {
  const st = S.settings.sim;
  if (st > 0 && (simById(st) || !S.sims.length)) return st;
  return lastSim(t) || S.simDefault || 0;
}
// null = ask before sending.
function pickedSim(key, t) {
  if (key && S.simPick[key] != null && (simById(S.simPick[key]) || S.simPick[key] === 0)) return S.simPick[key];
  if (askMode()) return null;
  return autoSim(t);
}
function chooseSim(anchor, cur, onPick, title) {
  openMenu([{ head: title || "ارسال با کدام سیم‌کارت؟" }, ...S.sims.map((sm) => ({ icon: simDot(sm), label: simFull(sm), on: sm.id === cur, run: () => onPick(sm.id) }))], anchor);
}
function simChip(btn, key, t, after) {
  if (!multiSim()) { btn.hidden = true; return; }
  btn.hidden = false;
  const cur = pickedSim(key, t), sm = simById(cur);
  btn.classList.toggle("ask", !sm);
  if (sm) rc(btn, simDot(sm), h("span", null, simName(sm)));
  else rc(btn, h("span", { class: "sim-dots", "aria-hidden": "true" }, S.sims.slice(0, 2).map(simDot)), h("span", null, cur === null ? "انتخاب سیم" : "پیش‌فرض"));
  const lbl = sm ? "ارسال با " + simFull(sm) + " — تغییر سیم‌کارت" : "سیم‌کارت هنگام ارسال پرسیده می‌شود — انتخاب سیم‌کارت";
  btn.setAttribute("aria-label", lbl); btn.title = lbl;
  btn.onclick = () => chooseSim(btn, cur, (id) => { S.simPick[key] = id; simChip(btn, key, t, after); if (after) after(); }, "ارسال این گفتگو با");
}
// Resolve the SIM (asking when settings say so), then send. `anchor` is where the chooser opens.
function withSim(key, t, anchor, go) {
  const sim = pickedSim(key, t);
  if (sim !== null) { go(sim); return; }
  chooseSim(anchor, null, (id) => go(id));
}

// ---------------- composer ----------------
function smsParts(s) {
  const gsm = /^[\x20-\x7E\n\r]*$/.test(s);
  const single = gsm ? 160 : 70, multi = gsm ? 153 : 67;
  const len = [...s].length;
  if (!len) return "";
  const parts = len <= single ? 1 : Math.ceil(len / multi);
  return fa(len) + (parts > 1 ? " · " + fa(parts) + " پیامک" : "");
}
function connected() { return S.conn && S.conn.state === "connected"; }
function updateSend() {
  const v = $("#msg").value;
  const ok = v.trim().length > 0;
  $("#send").disabled = !ok || !connected();
  $("#send").title = connected() ? "ارسال" : "گوشی وصل نیست";
  $("#counter").textContent = S.kind === "notif" ? "" : smsParts(v);
}
function autoGrow() { const m = $("#msg"); m.style.height = "auto"; m.style.height = Math.min(m.scrollHeight, 160) + "px"; }
function insertText(el, text) {
  const s = el.selectionStart ?? el.value.length, e = el.selectionEnd ?? el.value.length;
  el.value = el.value.slice(0, s) + text + el.value.slice(e);
  el.selectionStart = el.selectionEnd = s + text.length;
  el.focus(); el.dispatchEvent(new Event("input"));
}

// ---------------- menus ----------------
let menuCtx = null;
function openMenu(items, at, owner) {
  closeMenu(true);
  const m = $("#menu");
  rc(m, ...items.filter(Boolean).map((it) => {
    if (it === "-") return h("div", { class: "menu-sep", role: "separator" });
    if (it.head) return h("div", { class: "menu-head" }, it.head);
    if (it.chips) return h("div", { class: "menu-chips" }, it.chips.map((c) => h("button", { type: "button", role: "menuitem", onclick: () => { closeMenu(); c.run(); } }, c.label)));
    return h("button", { class: "menu-item" + (it.danger ? " danger" : "") + (it.on ? " on" : ""), type: "button", role: it.on != null ? "menuitemradio" : "menuitem", "aria-checked": it.on != null ? String(!!it.on) : null, onclick: () => { closeMenu(); it.run(); } },
      typeof it.icon === "string" ? glyphEl(it.icon) : it.icon, h("span", { class: "grow" }, it.label), it.on ? ico("check", "menu-check") : null);
  }));
  m.hidden = false; m.classList.remove("out");
  const r = at.getBoundingClientRect ? at.getBoundingClientRect() : { left: at.x, right: at.x, top: at.y, bottom: at.y };
  const mw = m.offsetWidth, mh = m.offsetHeight, W = innerWidth, H = innerHeight;
  // RTL: the menu's right edge aligns with the anchor's right edge.
  let x = Math.min(r.right, W - 8) - mw; if (x < 8) x = Math.min(r.left, W - mw - 8);
  let y = r.bottom + 4; if (y + mh > H - 8) y = Math.max(8, r.top - mh - 4);
  m.style.left = x + "px"; m.style.top = y + "px";
  m.style.transformOrigin = (r.top > y ? "bottom" : "top") + " right";
  menuCtx = { owner, ret: document.activeElement };
  closeVolume(true);
  if (owner) owner.classList.add("menu-open");
  const first = m.querySelector("button"); if (first) first.focus({ preventScroll: true });
}
function closeMenu(instant) {
  const m = $("#menu");
  if (m.hidden) return;
  if (menuCtx && menuCtx.owner) menuCtx.owner.classList.remove("menu-open");
  const ret = menuCtx && menuCtx.ret; menuCtx = null;
  if (instant || reduced()) m.hidden = true;
  else { m.classList.add("out"); setTimeout(() => { m.hidden = true; m.classList.remove("out"); }, 140); }
  if (ret && ret.isConnected && !instant) ret.focus({ preventScroll: true });
}
$("#menu").addEventListener("keydown", (e) => {
  const btns = $$("#menu button"), i = btns.indexOf(document.activeElement);
  if (e.key === "ArrowDown") { e.preventDefault(); btns[(i + 1) % btns.length].focus(); }
  else if (e.key === "ArrowUp") { e.preventDefault(); btns[(i - 1 + btns.length) % btns.length].focus(); }
  else if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); closeMenu(); }
  else if (e.key === "Tab") { e.preventDefault(); }
});
document.addEventListener("pointerdown", (e) => {
  if (!$("#menu").hidden && !e.target.closest("#menu")) closeMenu(true);
  if (!$("#emoji-pop").hidden && !e.target.closest("#emoji-pop, #emoji-btn")) $("#emoji-pop").hidden = true;
  if (!$("#vol-pop").hidden && !e.target.closest("#vol-pop, #vol-btn")) closeVolume();
}, true);

function tomorrowMorning() { const d = new Date(); d.setDate(d.getDate() + 1); d.setHours(8, 0, 0, 0); return d.getTime(); }
function snoozeChips(n) {
  return { chips: [
    { label: "۱۵ دقیقه", run: () => snooze(n, Date.now() + 15 * 6e4) },
    { label: "۱ ساعت", run: () => snooze(n, Date.now() + 36e5) },
    { label: "تا فردا", run: () => snooze(n, tomorrowMorning()) },
  ] };
}
function snoozeMenu(n, at) {
  const until = snoozedUntil(n.key);
  openMenu([{ head: "تعویق تا" }, snoozeChips(n), until ? "-" : null, until ? { icon: "x", label: "لغو تعویق", run: () => snooze(n, 0) } : null], at);
}
function notifMenu(n, at, row) {
  const pinned = isPinned(n.key), until = snoozedUntil(n.key), pref = appPref(n.pkg), app = n.app || n.pkg;
  openMenu([
    { icon: "external", label: "باز کردن", run: () => select(n.key, "notif") },
    canReadNotif(n) ? { icon: "envelope-open", label: "خوانده شد", run: () => markRead("notif", n.key) } : null,
    { icon: pinned ? "pin-filled" : "pin", label: pinned ? "برداشتن سنجاق" : "سنجاق به بالا", run: () => togglePin(n.key) },
    "-", { head: until ? "تعویق (" + untilLabel(until) + ")" : "تعویق" }, snoozeChips(n),
    until ? { icon: "x", label: "لغو تعویق", run: () => snooze(n, 0) } : null,
    "-",
    { icon: pref.mute ? "bell" : "bell-off", label: pref.mute ? "صدادار کردن " + app : "بی‌صدا کردن " + app, run: () => setApp(n.pkg, { mute: !pref.mute }) },
    { icon: "eye-off", label: "پنهان کردن " + app, run: () => hideApp(n.pkg, app) },
    n.clearable ? "-" : null,
    n.clearable ? { icon: "trash", label: "حذف از گوشی", danger: true, run: () => dismissNotif(n.key, row) } : null,
  ], at, row);
}
function appMenu(pkg, app, at) {
  const pref = appPref(pkg);
  const clearable = visibleNotifs().filter((n) => n.pkg === pkg && n.clearable);
  openMenu([
    { icon: "magnifier", label: "فقط " + app, run: () => { S.filter.notifs = pkg; renderPills(); renderList(); } },
    { icon: pref.mute ? "bell" : "bell-off", label: pref.mute ? "صدادار کردن" : "بی‌صدا کردن", run: () => setApp(pkg, { mute: !pref.mute }) },
    { icon: "eye-off", label: "پنهان کردن برنامه", run: () => hideApp(pkg, app) },
    clearable.length ? "-" : null,
    clearable.length ? { icon: "trash", label: "حذف اعلان‌های این برنامه", danger: true, run: () => clearable.forEach((n, i) => setTimeout(() => dismissNotif(n.key), i * 60)) } : null,
  ], at);
}
function threadMenu(t, at, row) {
  const name = t.name || displayAddr(t.addr);
  openMenu([
    { icon: "external", label: "باز کردن", run: () => select(t.key, "sms") },
    t.unread ? { icon: "envelope-open", label: "خوانده شد", run: () => markRead("sms", t.key) } : null,
    { icon: "copy", label: "کپی شماره", run: () => copyText(t.addr, "شماره کپی شد.") },
    t.msgs.length ? { icon: "copy", label: "کپی آخرین پیام", run: () => copyText(lastMsg(t).body, "پیام کپی شد.") } : null,
    { icon: "pencil-square", label: "پیام جدید به " + name, run: () => openNewMsg({ name: t.name || "", num: t.addr }) },
  ], at, row);
}
function togglePin(key) {
  const p = S.settings.pinned, i = p.indexOf(key);
  if (i >= 0) p.splice(i, 1); else p.unshift(key);
  saveSettings(); renderList(); renderPane(true);
  snack(i >= 0 ? "سنجاق برداشته شد." : "به بالای فهرست سنجاق شد.", { ok: true });
}
function snooze(n, until) {
  if (until) S.settings.snoozed[n.key] = until; else delete S.settings.snoozed[n.key];
  saveSettings();
  const row = $(`#list [data-key="n:${CSS.escape(n.key)}"]`);
  const go = () => { if (until && S.sel === n.key) select(null); renderSide(); renderPills(); renderList(); };
  const a = until && row ? anim(row, [{ opacity: 1, transform: "none" }, { opacity: 0, transform: "translateY(-6px) scale(.97)" }], { duration: 200, easing: "cubic-bezier(.55,0,1,.45)", fill: "forwards" }) : null;
  if (a) a.onfinish = go; else go();
  if (until) snack("به تعویق افتاد " + untilLabel(until).replace(/^تا/, "تا") + ".", { action: "برگرداندن", run: () => snooze(n, 0) });
}
function setApp(pkg, patch) {
  S.settings.apps[pkg] = { mute: false, hide: false, ...(S.settings.apps[pkg] || {}), ...patch };
  saveSettings(); renderList(); renderPane(true); if (S.view === "settings") renderSettings();
  if ("mute" in patch) snack(patch.mute ? "این برنامه دیگر هشدار نمی‌دهد." : "هشدارهای این برنامه برگشت.", { ok: true });
}
function hideApp(pkg, app) {
  setApp(pkg, { hide: true });
  if (S.kind === "notif" && S.notifs.find((n) => n.key === S.sel && n.pkg === pkg)) select(null);
  renderSide(); renderHead(); renderPills(); renderList();
  snack("اعلان‌های " + app + " پنهان شد.", { action: "برگرداندن", run: () => { setApp(pkg, { hide: false }); renderSide(); renderHead(); renderPills(); renderList(); } });
}
function copyText(s, msg) {
  const done = () => snack(msg, { ok: true });
  if (navigator.clipboard && navigator.clipboard.writeText) navigator.clipboard.writeText(s).then(done, () => fallbackCopy(s, done));
  else fallbackCopy(s, done);
}
function fallbackCopy(s, done) { const t = h("textarea", { style: "position:fixed;opacity:0" }); t.value = s; document.body.append(t); t.select(); try { document.execCommand("copy"); done(); } catch (_) { /* ignore */ } t.remove(); }

// ---------------- dialog ----------------
function confirmDialog(title, body, okLabel, danger) {
  return new Promise((resolve) => {
    const ret = document.activeElement;
    let scrim;
    const close = (v) => {
      document.removeEventListener("keydown", onKey, true);
      scrim.classList.add("out"); setTimeout(() => scrim.remove(), reduced() ? 0 : 140);
      if (ret && ret.isConnected) ret.focus(); resolve(v);
    };
    const onKey = (e) => { if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); close(false); } };
    const ok = h("button", { class: "btn " + (danger ? "danger solid" : "primary"), type: "button", onclick: () => close(true) }, okLabel);
    const cancel = h("button", { class: "btn", type: "button", onclick: () => close(false) }, "انصراف");
    scrim = h("div", { class: "dialog-scrim", onclick: (e) => { if (e.target === scrim) close(false); } },
      h("div", { class: "dialog", role: "alertdialog", "aria-modal": "true", "aria-labelledby": "dlg-t", "aria-describedby": "dlg-b" },
        h("h2", { id: "dlg-t" }, title), h("p", { id: "dlg-b" }, body), h("div", { class: "btns" }, cancel, ok)));
    document.body.append(scrim);
    document.addEventListener("keydown", onKey, true);
    ok.focus();
  });
}

// ---------------- snack ----------------
let snackTimer;
function snack(text, o) {
  o = o || {};
  const s = $("#snack");
  rc(s, 
    o.ok ? h("span", { class: "snack-ico ok" }, ico("check")) : o.err ? h("span", { class: "snack-ico err" }, ico("alert-circle")) : null,
    h("span", null, text),
    o.action ? h("button", { type: "button", onclick: () => { s.hidden = true; o.run(); } }, o.action) : null);
  s.classList.toggle("plain", !o.action);
  s.hidden = false; s.style.animation = "none"; void s.offsetWidth; s.style.animation = "";
  clearTimeout(snackTimer); snackTimer = setTimeout(() => (s.hidden = true), o.action ? 5000 : 3000);
}

// ---------------- quick view (new message while window is visible) ----------------
let quickTimer = 0, quickLeft = 0, quickStart = 0, quickAnim = null, quickItem = null;
const QUICK_MS = 6500;
function incoming(kind, key) {
  if (S.kind === kind && S.sel === key) return;
  const item = kind === "sms" ? S.threads.find((t) => t.key === key) : S.notifs.find((n) => n.key === key);
  if (!item) return;
  if (kind === "notif" && (isHidden(item) || snoozedUntil(key))) return;
  showQuick(kind, item);
}
function showQuick(kind, it) {
  const q = $("#quick");
  const wasOpen = !q.hidden && !q.classList.contains("out");
  quickItem = { kind, key: it.key };
  let face, title, sub, body, canReply;
  if (kind === "sms") {
    const name = it.name || displayAddr(it.addr), m = lastMsg(it);
    face = avatar(name); title = name; sub = ["پیامک", shortTime(m.time)]; body = m.body; canReply = true;
  } else {
    face = notifFace(it); title = it.conv || it.title || it.app; sub = [it.app, shortTime(it.time)];
    body = it.messages && it.messages.length ? (() => { const m = it.messages[it.messages.length - 1]; return (m.from && m.from !== title ? m.from + ": " : "") + m.text; })() : (it.text || it.big || "");
    canReply = !!it.reply;
  }
  const input = canReply ? h("input", { dir: "auto", placeholder: kind === "notif" && it.reply_label ? it.reply_label + "…" : "پاسخ سریع…", "aria-label": "پاسخ", autocomplete: "off" }) : null;
  const sendBtn = canReply ? h("button", { class: "send", type: "submit", "aria-label": "ارسال پاسخ", disabled: true }, ico("arrow-up")) : null;
  rc(q, 
    h("span", { class: "quick-timer", "aria-hidden": "true" }),
    h("div", { class: "quick-in" },
      h("div", { class: "quick-top" }, face,
        h("div", { class: "quick-meta" }, h("div", { class: "quick-title" }, bdi(title)), h("div", { class: "quick-sub" }, h("span", { dir: "auto" }, sub[0]), h("span", { "aria-hidden": "true" }, "·"), h("span", null, sub[1]))),
        h("button", { class: "icon-btn sm", type: "button", "aria-label": "بستن", title: "بستن", onclick: () => closeQuick() }, ico("x"))),
      h("p", { class: "quick-body", dir: "auto" }, body),
      canReply ? h("form", { class: "quick-reply", onsubmit: (e) => {
        e.preventDefault();
        const v = input.value.trim(); if (!v) return;
        if (kind === "sms") {
          withSim(it.key, it, sendBtn, (sim) => { send({ cmd: "send_sms", addr: it.addr, body: v, sim }); if (askMode()) delete S.simPick[it.key]; snack("پیامک فرستاده شد.", { ok: true }); closeQuick(); });
          return;
        }
        send({ cmd: "reply", key: it.key, text: v });
        snack("پاسخ رفت.", { ok: true });
        closeQuick();
      } }, input, sendBtn) : null,
      h("div", { class: "quick-foot" },
        h("button", { class: "btn primary", type: "button", onclick: () => { closeQuick(true); openItem(kind, it.key); } }, ico("external", "s18"), "باز کردن"),
        (kind === "sms" ? it.unread > 0 : canReadNotif(it)) ? h("button", { class: "btn", type: "button", onclick: () => { markRead(kind, it.key); closeQuick(); } }, ico("envelope-open", "s18"), "خوانده شد") : null,
        kind === "notif" && it.clearable ? h("button", { class: "btn", type: "button", onclick: () => { dismissNotif(it.key); closeQuick(); } }, ico("trash", "s18"), "حذف") : null)));
  if (input) input.addEventListener("input", () => { sendBtn.disabled = !input.value.trim() || !connected(); });
  q.hidden = false; q.classList.remove("out");
  if (wasOpen) anim(q.querySelector(".quick-in"), [{ opacity: 0 }, { opacity: 1 }], { duration: 160, easing: EASE });
  else { q.style.animation = "none"; void q.offsetWidth; q.style.animation = ""; }
  quickLeft = QUICK_MS; runQuickTimer();
}
function runQuickTimer() {
  clearTimeout(quickTimer); quickStart = Date.now();
  const bar = $("#quick .quick-timer");
  if (quickAnim) quickAnim.cancel();
  quickAnim = bar && bar.animate ? bar.animate([{ transform: `scaleX(${quickLeft / QUICK_MS})` }, { transform: "scaleX(0)" }], { duration: quickLeft, fill: "forwards" }) : null;
  quickTimer = setTimeout(() => closeQuick(), quickLeft);
}
function pauseQuick() { if ($("#quick").hidden || !quickStart) return; clearTimeout(quickTimer); quickLeft = Math.max(800, quickLeft - (Date.now() - quickStart)); quickStart = 0; if (quickAnim) quickAnim.pause(); }
function resumeQuick() { const q = $("#quick"); if (q.hidden || quickStart || q.matches(":hover") || q.contains(document.activeElement)) return; runQuickTimer(); }
function closeQuick(instant) {
  const q = $("#quick"); if (q.hidden) return;
  clearTimeout(quickTimer); quickStart = 0; quickItem = null;
  if (instant || reduced()) { q.hidden = true; return; }
  q.classList.add("out"); setTimeout(() => { if (q.classList.contains("out")) { q.hidden = true; q.classList.remove("out"); } }, 180);
}
$("#quick").addEventListener("pointerenter", pauseQuick);
$("#quick").addEventListener("pointerleave", resumeQuick);
$("#quick").addEventListener("focusin", pauseQuick);
$("#quick").addEventListener("focusout", () => setTimeout(resumeQuick, 0));

// ---------------- pairing ----------------
function otpInputs() { return $$("#otp input"); }
function otpValue() { return otpInputs().map((i) => i.value).join(""); }
function pairBtnState() { $("#pair-btn").disabled = otpValue().length !== 6 || S.pairBusy; }
otpInputs().forEach((inp, i, all) => {
  inp.addEventListener("input", () => {
    inp.value = normalizeDigits(inp.value).replace(/\D/g, "").slice(-1);
    inp.classList.toggle("filled", !!inp.value);
    $("#otp").removeAttribute("aria-invalid");
    if (inp.value && i < all.length - 1) all[i + 1].focus();
    pairBtnState(); $("#pair-error").hidden = true;
    if (otpValue().length === 6 && !S.pairBusy) $("#pair-form").requestSubmit();
  });
  inp.addEventListener("keydown", (e) => {
    if (e.key === "Backspace" && !inp.value && i > 0) { all[i - 1].value = ""; all[i - 1].focus(); pairBtnState(); }
    if (e.key === "ArrowLeft" && i < all.length - 1) all[i + 1].focus();
    if (e.key === "ArrowRight" && i > 0) all[i - 1].focus();
  });
  inp.addEventListener("paste", (e) => {
    e.preventDefault();
    const d = normalizeDigits(e.clipboardData.getData("text")).replace(/\D/g, "").slice(0, 6);
    d.split("").forEach((c, j) => { all[j].value = c; all[j].classList.add("filled"); });
    all[Math.min(d.length, 5)].focus();
    pairBtnState();
    if (d.length === 6) $("#pair-form").requestSubmit();
  });
});
$("#pair-form").addEventListener("submit", (e) => {
  e.preventDefault();
  const code = otpValue();
  if (code.length !== 6 || S.pairBusy) return;
  S.pairBusy = true; pairBtnState();
  $("#pair-btn .spinner").hidden = false; $("#pair-btn-text").textContent = "در حال جفت کردن…";
  send({ cmd: "pair", code });
});
function pairResult(e) {
  S.pairBusy = false;
  $("#pair-btn .spinner").hidden = true; $("#pair-btn-text").textContent = "جفت کردن";
  if (e.ok) { snack("به " + (e.phone || "گوشی") + " وصل شد.", { ok: true }); otpInputs().forEach((i) => { i.value = ""; i.classList.remove("filled"); }); return; }
  const msg = ({
    not_found: "گوشی پیدا نشد. لپ‌تاپ به هات‌اسپات گوشی وصل است؟",
    not_pairing: "روی گوشی «نمایش کد جفت‌سازی» را بزنید؛ هر کد یک بار مصرف دارد.",
    wrong_code: "کد درست نبود. یک کد تازه روی گوشی بگیرید.",
    io: "ذخیره‌ی اطلاعات جفت‌سازی نشد. دوباره تلاش کنید.",
  })[e.err] || "جفت‌سازی نشد. دوباره تلاش کنید.";
  $("#pair-error").textContent = msg; $("#pair-error").hidden = false;
  const otp = $("#otp"); otp.setAttribute("aria-invalid", "true"); otp.classList.remove("shake"); void otp.offsetWidth; otp.classList.add("shake");
  otpInputs().forEach((i) => { i.value = ""; i.classList.remove("filled"); }); otpInputs()[0].focus();
  pairBtnState();
}

// ---------------- new message page ----------------
function contactDigits(c) { return (c.nums || []).map((x) => normPhone(x.num)); }
function threadFor(num) { return S.threads.find((t) => samePhone(t.addr, num)) || null; }
function contactFor(num) { return (S.contacts || []).find((c) => (c.nums || []).some((x) => samePhone(x.num, num))) || null; }
const faColl = new Intl.Collator("fa");
function rankContacts(a, b) { return (!!b.starred - !!a.starred) || ((b.times || 0) - (a.times || 0)) || faColl.compare(a.name || "", b.name || ""); }
function phoneLike(a) { return /^[+\d\s()-]{3,}$/.test(normalizeDigits(a || "")); }
// What the typed text means as a number: null (not a number), {ok, num} or {ok:false, why}.
function rawNumber(q) {
  const t = normalizeDigits(q).trim();
  if (!t || !/^[+\d\s()\-.]+$/.test(t)) return null;
  const d = normPhone(t), digits = d.replace("+", "");
  if (digits.length < 3) return null;
  if (/^09/.test(d)) return d.length === 11 ? { ok: true, num: d } : { ok: false, num: d, why: d.length < 11 ? "short" : "long" };
  if (d.startsWith("+")) return digits.length >= 8 && digits.length <= 15 ? { ok: true, num: d } : { ok: false, num: d, why: digits.length < 8 ? "short" : "long" };
  return digits.length <= 13 ? { ok: true, num: d } : { ok: false, num: d, why: "long" };
}
// Highlight the matched part of a name (matching ignores ZWNJ and ی/ک variants).
function markName(name, qn) {
  if (!qn) return bdi(name);
  const map = []; let flat = "";
  [...name].forEach((ch, i) => { const n = norm(ch); for (const c of n) { flat += c; map.push(i); } });
  const at = flat.indexOf(qn);
  if (at < 0) return bdi(name);
  const chars = [...name], s0 = map[at], s1 = map[at + qn.length - 1] + 1;
  return h("bdi", null, chars.slice(0, s0).join(""), h("mark", null, chars.slice(s0, s1).join("")), chars.slice(s1).join(""));
}

function openNewMsg(pre) {
  if (!paired()) return;
  closeQuick(true); closeMenu(true);
  if (S.view !== "sms") { S.view = "sms"; S.q = ""; $("#search").value = ""; listSig = ""; }
  S.sel = null; S.kind = null; $("#inbox").classList.remove("has-sel"); paneSig = "";
  send({ cmd: "open", key: null, kind: null });
  S.nm = { open: true, q: "", to: null, active: 0, busy: false };
  if (S.contacts === null) { S.contactsBusy = true; send({ cmd: "contacts" }); }
  $("#nm-input").value = ""; $("#nm-input").dir = "rtl"; $("#nm-msg").value = ""; $("#nm-msg").style.height = "";
  render();
  if (pre && pre.num) nmPick({ name: pre.name || (contactFor(pre.num) || {}).name || "", num: pre.num, label: "" }, true);
  const el = $("#newmsg");
  el.classList.remove("leave", "enter"); void el.offsetWidth; if (!reduced()) el.classList.add("enter");
  (S.nm.to ? $("#nm-msg") : $("#nm-input")).focus({ preventScroll: true });
}
function closeNewMsg(instant) {
  if (!S.nm.open) return;
  clearTimeout(S.nm.timer);
  const el = $("#newmsg");
  const finish = () => { el.classList.remove("leave"); S.nm.open = false; render(); };
  if (instant || reduced()) { finish(); return; }
  el.classList.remove("enter"); el.classList.add("leave");
  setTimeout(() => { finish(); const ib = $("#inbox"); ib.classList.remove("enter"); void ib.offsetWidth; ib.classList.add("enter"); $("#new-sms").focus({ preventScroll: true }); }, 180);
}

function nmOptions() {
  const q = S.nm.q.trim(), qn = norm(q).replace(/[\s\-_.()]/g, ""), raw = rawNumber(q);
  const qPhone = raw ? raw.num.replace("+", "").replace(/^0/, "") : "";
  const sections = [];
  const contacts = (S.contacts || []).slice().sort(rankContacts);
  const seen = new Set();
  const numsOf = (c) => (c.nums || []).filter((x) => x.num);
  if (!q) {
    const recent = S.threads.filter((t) => t.msgs.length && phoneLike(t.addr)).slice(0, 5)
      .map((t) => { const c = contactFor(t.addr); return { kind: "recent", name: t.name || (c && c.name) || "", num: t.addr, label: "", thread: t, starred: c && c.starred }; });
    recent.forEach((o) => seen.add(normPhone(o.num)));
    if (recent.length) sections.push({ title: "گفتگوهای اخیر", icon: "clock", opts: recent });
    const all = [];
    for (const c of contacts) numsOf(c).forEach((x, i) => all.push({ kind: "contact", name: c.name, num: x.num, label: x.label, starred: c.starred, first: i === 0, multi: numsOf(c).length > 1 }));
    if (all.length) sections.push({ title: "مخاطبین", icon: "person", opts: all.slice(0, 300), more: all.length > 300 });
    return sections;
  }
  if (raw) {
    const known = contactFor(raw.num) || threadFor(raw.num);
    sections.push({ opts: [{ kind: "raw", num: raw.num, ok: raw.ok, why: raw.why, name: known ? known.name || "" : "" }] });
  }
  const hits = [];
  for (const c of contacts) {
    const nameHit = qn && (norm(c.name).replace(/[\s\-_.]/g, "").includes(qn));
    const ns = numsOf(c);
    const numHits = qPhone ? ns.filter((x) => normPhone(x.num).replace("+", "").includes(qPhone)) : [];
    const show = nameHit ? ns : numHits;
    show.forEach((x, i) => { hits.push({ kind: "contact", name: c.name, num: x.num, label: x.label, starred: c.starred, first: i === 0, multi: show.length > 1, mark: nameHit }); seen.add(normPhone(x.num)); });
  }
  if (hits.length) sections.push({ title: "مخاطبین", icon: "person", opts: hits });
  const th = S.threads.filter((t) => phoneLike(t.addr) && !seen.has(normPhone(t.addr)) && !contactFor(t.addr) &&
    ((qn && norm(t.name).replace(/[\s\-_.]/g, "").includes(qn)) || (qPhone && normPhone(t.addr).replace("+", "").includes(qPhone))))
    .map((t) => ({ kind: "recent", name: t.name || "", num: t.addr, label: "", thread: t, mark: !!t.name }));
  if (th.length) sections.push({ title: "گفتگوها", icon: "message-bubble", opts: th });
  return sections;
}

function renderNM() {
  if (!S.nm.open) return;
  const to = S.nm.to;
  $("#nm-input").hidden = !!to;
  const chip = $("#nm-chip");
  chip.hidden = !to;
  if (to) {
    const label = to.name || fmtPhone(to.num);
    rc(chip, avatar(label, "xs"), h("span", { class: "nm-chip-text" }, bdi(label)),
      h("button", { type: "button", class: "nm-chip-x", "aria-label": "برداشتن گیرنده", title: "برداشتن گیرنده", onclick: nmUnpick }, ico("x", "s16")));
    chip.tabIndex = 0;
    chip.setAttribute("aria-label", "گیرنده: " + label + (to.name ? "، " + fmtPhone(to.num) : ""));
  }
  $("#nm-list").hidden = !!to;
  $("#nm-conv").hidden = !to;
  $("#nm-composer").hidden = !to;
  const rf = $("#nm-refresh"); rf.disabled = S.contactsBusy; rf.classList.toggle("busy", S.contactsBusy);
  if (to) { renderNMConv(); renderNMComposer(); return; }
  renderNMList();
}
function renderNMList() {
  const list = $("#nm-list"), input = $("#nm-input");
  const sections = nmOptions();
  const qn = norm(S.nm.q.trim());
  const flat = [];
  const frag = document.createDocumentFragment();
  for (const sec of sections) {
    if (sec.title) frag.append(h("div", { class: "nm-sec", role: "presentation" }, ico(sec.icon, "s16"), h("span", null, sec.title)));
    for (const o of sec.opts) {
      if (o.kind === "raw" && !o.ok) {
        frag.append(h("div", { class: "nm-opt raw " + (o.why === "short" ? "pending" : "bad"), role: "presentation" },
          h("span", { class: "nm-av" }, ico(o.why === "short" ? "phone" : "alert-circle")),
          h("span", { class: "nm-text" }, h("b", null, h("bdi", { dir: "ltr" }, fmtPhone(o.num))),
            h("small", null, /^0?9/.test(o.num.replace("+", "")) && !o.num.startsWith("+") ? "شماره‌ی موبایل باید ۱۱ رقم باشد و با ۰۹ شروع شود." : o.why === "short" ? "شماره هنوز کامل نیست." : "شماره بیش از حد بلند است."))));
        continue;
      }
      const i = flat.length; flat.push(o);
      const name = o.name;
      let face, main, subline;
      if (o.kind === "raw") {
        face = h("span", { class: "nm-av send-av" }, ico("arrow-up"));
        main = h("b", null, "ارسال به ", h("bdi", { dir: "ltr" }, fmtPhone(o.num)));
        subline = h("small", null, name ? bdi(name) : "شماره‌ی تازه");
      } else {
        const showFace = o.kind === "recent" || o.first;
        face = showFace ? avatar(name || fmtPhone(o.num), "sm") : h("span", { class: "nm-av ph", "aria-hidden": "true" });
        main = showFace ? h("b", null, name ? (o.mark ? markName(name, qn) : bdi(name)) : h("bdi", { dir: "ltr" }, fmtPhone(o.num)), o.starred ? h("span", { class: "nm-star", role: "img", "aria-label": "ستاره‌دار" }, "★") : null) : null;
        const numEl = h("bdi", { dir: "ltr", class: "nm-num" }, fmtPhone(o.num));
        subline = h("small", null, name || o.kind !== "recent" ? numEl : null,
          o.label ? h("span", { class: "nm-label" }, bdi(o.label)) : null,
          o.kind === "recent" && o.thread ? h("span", { class: "nm-when" }, shortTime(lastMsg(o.thread).time)) : null);
      }
      frag.append(h("div", { class: "nm-opt" + (o.kind === "raw" ? " raw" : "") + (main ? "" : " more-num"), role: "option", id: "nm-o-" + i, "aria-selected": "false", "data-i": String(i),
        onpointerdown: (e) => e.preventDefault(), onclick: () => nmPick(o), onpointermove: () => nmSetActive(i, false) },
        face, h("span", { class: "nm-text" }, main, subline)));
    }
    if (sec.more) frag.append(h("div", { class: "nm-hint small" }, "برای دیدن بقیه‌ی مخاطبین، نام یا شماره را جست‌وجو کنید."));
  }
  if (S.contacts === null || S.contactsBusy) {
    if (!S.nm.q && !(S.contacts || []).length) frag.append(h("div", { class: "nm-sec", role: "presentation" }, ico("person", "s16"), h("span", null, "مخاطبین")), h("span", { class: "sr", role: "status" }, "در حال خواندن مخاطبین…"), ...skeletons(4));
  } else if (!S.contacts.length) {
    frag.append(h("div", { class: "nm-empty" }, h("span", { class: "nm-empty-ico" }, ico("person")),
      h("div", null, h("b", null, "برای دیدن مخاطبین، در گوشی دسترسی مخاطبین را به همگام بدهید"),
        h("small", null, "تا آن موقع می‌توانید شماره را مستقیم بنویسید."))));
  } else if (S.nm.q && !flat.length && !sections.length) {
    frag.append(h("div", { class: "nm-empty" }, h("span", { class: "nm-empty-ico" }, ico("magnifier")),
      h("div", null, h("b", null, "مخاطبی با این نام پیدا نشد"), h("small", null, "شماره را کامل بنویسید تا به آن پیام بدهید."))));
  }
  rc(list, frag);
  S.nm.flat = flat;
  S.nm.active = Math.min(S.nm.active, Math.max(0, flat.length - 1));
  input.setAttribute("aria-expanded", flat.length ? "true" : "false");
  nmSetActive(flat.length ? S.nm.active : -1, false);
}
function nmSetActive(i, scroll) {
  S.nm.active = i;
  $$("#nm-list .nm-opt[role=option]").forEach((el) => { const on = +el.dataset.i === i; el.classList.toggle("active", on); el.setAttribute("aria-selected", on ? "true" : "false"); if (on && scroll) el.scrollIntoView({ block: "nearest" }); });
  const input = $("#nm-input");
  if (i >= 0) input.setAttribute("aria-activedescendant", "nm-o-" + i); else input.removeAttribute("aria-activedescendant");
}
function nmPick(o, quiet) {
  S.nm.to = { name: o.name || (contactFor(o.num) || {}).name || (threadFor(o.num) || {}).name || "", num: o.num, label: o.label || "" };
  renderNM();
  if (!quiet) {
    anim($("#nm-chip"), [{ opacity: 0, transform: "scale(.96)" }, { opacity: 1, transform: "none" }], { duration: 180, easing: EASE });
    anim($("#nm-conv"), [{ opacity: 0, transform: "translateY(6px)" }, { opacity: 1, transform: "none" }], { duration: 240, easing: EASE });
    anim($("#nm-composer"), [{ opacity: 0, transform: "translateY(6px)" }, { opacity: 1, transform: "none" }], { duration: 240, delay: 40, easing: EASE, fill: "backwards" });
    $("#nm-msg").focus({ preventScroll: true });
  }
}
function nmUnpick() {
  S.nm.to = null; S.nm.busy = false;
  renderNM();
  const i = $("#nm-input"); i.focus(); i.select();
}
function nmKey(to) { const t = threadFor(to.num); return t ? t.key : "nm:" + normPhone(to.num); }
function renderNMConv() {
  const to = S.nm.to, t = threadFor(to.num);
  const label = to.name || fmtPhone(to.num);
  const box = $("#nm-conv");
  const kids = [avatar(label, "lg"), h("div", { class: "nm-conv-name" }, bdi(label))];
  if (to.name) kids.push(h("div", { class: "nm-conv-num" }, h("bdi", { dir: "ltr" }, fmtPhone(to.num)), to.label ? h("span", null, " · ", bdi(to.label)) : null));
  if (t && t.msgs.length) {
    kids.push(h("div", { class: "nm-conv-note" }, ico("message-bubble", "s16"), "پیام در گفتگوی قبلی‌تان ادامه پیدا می‌کند"));
    const recent = t.msgs.slice(-3);
    kids.push(h("div", { class: "nm-conv-peek", "aria-label": "آخرین پیام‌ها" }, recent.map((m) => h("div", { class: "bubble mini" + (m.out ? " out" : "") }, h("span", { dir: "auto" }, m.body), h("div", { class: "meta" }, shortTime(m.time))))));
  } else kids.push(h("div", { class: "nm-conv-note" }, ico("sparkles", "s16"), "اولین پیام این گفتگو"));
  rc(box, h("div", { class: "nm-conv-in" }, kids));
}
function renderNMComposer() {
  const to = S.nm.to; if (!to) return;
  const t = threadFor(to.num), key = nmKey(to);
  simChip($("#nm-sim"), key, t);
  const v = $("#nm-msg").value;
  const b = $("#nm-send");
  b.disabled = !v.trim() || !connected() || S.nm.busy;
  b.classList.toggle("busy", S.nm.busy);
  b.querySelector(".spinner").hidden = !S.nm.busy;
  b.querySelector(".i").style.visibility = S.nm.busy ? "hidden" : "";
  b.title = connected() ? "ارسال" : "گوشی وصل نیست";
  $("#nm-counter").textContent = smsParts(v);
  $("#nm-msg").placeholder = "پیامک به " + (to.name || fmtPhone(to.num)) + "…";
}
function nmSend() {
  const to = S.nm.to; if (!to || S.nm.busy) return;
  const body = $("#nm-msg").value.replace(/\s+$/, "");
  if (!body.trim() || !connected()) return;
  const t = threadFor(to.num), key = nmKey(to);
  withSim(key, t, $("#nm-send"), (sim) => {
    const addr = normalizeDigits(to.num).replace(/[\s()-]/g, "");
    send({ cmd: "send_sms", addr, body, open: true, sim });
    if (askMode()) delete S.simPick[key];
    S.nm.busy = true; renderNMComposer();
    const sb = $("#nm-send"); sb.classList.remove("fly"); void sb.offsetWidth; sb.classList.add("fly");
    // Rust answers with {type:"open"} and the thread opens; if that never comes, go back to the list.
    clearTimeout(S.nm.timer);
    S.nm.timer = setTimeout(() => { if (S.nm.open && S.nm.busy) { const th = threadFor(addr); if (th) openItem("sms", th.key); else { closeNewMsg(); snack("پیامک فرستاده شد.", { ok: true }); } } }, 5000);
  });
}
function wireNewMsg() {
  const input = $("#nm-input"), msg = $("#nm-msg");
  $("#nm-back").addEventListener("click", () => closeNewMsg());
  $("#nm-refresh").addEventListener("click", () => {
    S.contactsBusy = true; renderNM(); send({ cmd: "contacts", refresh: true });
    anim($("#nm-refresh .i"), [{ transform: "rotate(0)" }, { transform: "rotate(360deg)" }], { duration: 600, easing: "cubic-bezier(.65,0,.35,1)" });
  });
  input.addEventListener("input", () => { input.dir = /^[\s+\d۰-۹٠-٩()\-]+$/.test(input.value) ? "ltr" : "rtl"; S.nm.q = input.value; S.nm.active = 0; renderNMList(); $("#nm-list").scrollTop = 0; });
  input.addEventListener("keydown", (e) => {
    const n = (S.nm.flat || []).length;
    if (e.key === "ArrowDown" || e.key === "ArrowUp") { if (!n) return; e.preventDefault(); nmSetActive((S.nm.active + (e.key === "ArrowDown" ? 1 : -1) + n) % n, true); }
    else if (e.key === "Home" && n && !input.value) { e.preventDefault(); nmSetActive(0, true); }
    else if (e.key === "End" && n && !input.value) { e.preventDefault(); nmSetActive(n - 1, true); }
    else if (e.key === "Enter" && !e.isComposing) { e.preventDefault(); const o = S.nm.flat && S.nm.flat[S.nm.active]; if (o) nmPick(o); }
    else if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); if (input.value) { input.value = ""; input.dispatchEvent(new Event("input")); } else closeNewMsg(); }
  });
  $("#nm-chip").addEventListener("keydown", (e) => { if ((e.key === "Backspace" || e.key === "Delete") && e.target === e.currentTarget) { e.preventDefault(); nmUnpick(); } });
  msg.addEventListener("input", () => { msg.style.height = "auto"; msg.style.height = Math.min(msg.scrollHeight, 160) + "px"; renderNMComposer(); });
  msg.addEventListener("keydown", (e) => {
    if (e.key === "Enter" && !e.shiftKey && !e.isComposing) { e.preventDefault(); nmSend(); }
    else if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); closeNewMsg(); }
    else if (e.key === "Backspace" && !msg.value) { e.preventDefault(); $("#nm-chip").focus(); }
  });
  $("#nm-composer").addEventListener("submit", (e) => { e.preventDefault(); nmSend(); });
}

// ---------------- settings ----------------
function setSeg(sel, value) {
  const seg = typeof sel === "string" ? $(sel) : sel;
  let on = null;
  $$("button", seg).forEach((b) => { const v = b.dataset.v === String(value); b.classList.toggle("on", v); b.setAttribute("aria-checked", v ? "true" : "false"); b.tabIndex = v ? 0 : -1; if (v) on = b; });
  let th = seg.querySelector(".seg-thumb");
  if (!th) { th = h("span", { class: "seg-thumb", "aria-hidden": "true" }); seg.prepend(th); }
  if (!on || !seg.offsetWidth) { th._placed = false; return; }
  const w = seg.clientWidth - 6, l = on.offsetLeft - 3, r = Math.max(0, w - l - on.offsetWidth);
  const clip = `inset(0 ${r}px 0 ${l}px round 999px)`;
  if (!th._placed) { th.classList.add("instant"); th.style.clipPath = clip; void th.offsetWidth; th.classList.remove("instant"); th._placed = true; }
  else th.style.clipPath = clip;
}
function bindSeg(sel, apply) {
  const seg = typeof sel === "string" ? $(sel) : sel;
  seg.addEventListener("click", (e) => { const b = e.target.closest("button[data-v]"); if (b) apply(b.dataset.v, b); });
  seg.addEventListener("keydown", (e) => {
    const bs = $$("button[data-v]", seg), i = bs.findIndex((b) => b.classList.contains("on"));
    const d = e.key === "ArrowLeft" ? 1 : e.key === "ArrowRight" ? -1 : 0;
    if (d) { e.preventDefault(); const b = bs[(i + d + bs.length) % bs.length]; b.focus(); apply(b.dataset.v, b); }
  });
}
function renderSettings() {
  const st = S.settings;
  $("#s-toasts").checked = st.toasts;
  $("#s-silent").checked = st.toast_silent;
  $("#s-sound").checked = st.sound;
  $("#s-autostart").checked = st.autostart;
  $("#s-pinned").checked = st.sidebar_pinned;
  for (const id of ["#s-silent", "#s-sound"]) $(id).closest(".row").classList.toggle("dim", !st.toasts);
  $("#s-style").closest(".row").classList.toggle("dim", !st.toasts);
  $("#row-secs").classList.toggle("dim", !st.toasts || st.alert_style !== "popup");
  const secsBox = $("#s-secs");
  if (!secsBox.querySelector("button")) secsBox.append(...[5, 7, 10, 15].map((s) => h("button", { type: "button", role: "radio", "data-v": String(s) }, fa(s) + " ثانیه")));
  renderSimSettings();
  setSeg("#s-style", st.alert_style); setSeg("#s-secs", st.popup_secs); setSeg("#s-theme", st.theme); setSeg("#s-motion", st.motion);
  const c = S.conn || {};
  rc($("#s-phone-name"), bdi(c.phone || S.info.phone || "گوشی"));
  const sp = $("#s-phone"); rc(sp, c.state === "connected" ? "وصل است" : c.state === "searching" ? "در جست‌وجو…" : "وصل نیست");
  if (c.addr) sp.append(" · ", h("bdi", { dir: "ltr" }, faDigits(c.addr)));
  $("#s-fp").textContent = S.info.fp || "—";
  // muted / hidden apps
  const box = $("#s-apps");
  const apps = Object.entries(st.apps).filter(([, v]) => v.mute || v.hide);
  if (!apps.length) rc(box, h("div", { class: "card-empty" }, h("span", { class: "row-ico" }, ico("check")), h("span", null, "همه‌ی برنامه‌ها هشدار می‌دهند. از منوی هر اعلان می‌توانید برنامه‌ای را بی‌صدا یا پنهان کنید.")));
  else rc(box, ...apps.map(([pkg, v]) => {
    const name = S.appNames[pkg] || pkg;
    return h("div", { class: "row app-row" }, appIcon({ pkg, app: name, icon: (S.notifs.find((n) => n.pkg === pkg) || {}).icon }),
      h("span", { class: "row-text" }, h("b", null, bdi(name)),
        h("span", { class: "tags" }, v.mute ? h("span", { class: "tag" }, ico("bell-off", "s16"), "بی‌صدا") : null, v.hide ? h("span", { class: "tag" }, ico("eye-off", "s16"), "پنهان") : null)),
      v.hide ? h("button", { class: "btn", type: "button", onclick: () => setApp(pkg, { hide: false }) }, ico("eye", "s18"), "نمایش دوباره") : null,
      v.mute ? h("button", { class: "btn", type: "button", onclick: () => setApp(pkg, { mute: false }) }, ico("bell", "s18"), "صدادار کردن") : null);
  }));
}
function renderSimSettings() {
  const sec = $("#s-sim-sec");
  sec.hidden = !multiSim();
  if (sec.hidden) return;
  const cur = S.settings.sim === -1 ? -1 : simById(S.settings.sim) ? S.settings.sim : 0;
  const def = simById(S.simDefault);
  const opts = [
    { v: 0, face: h("span", { class: "ch-ico" }, ico("smartphone", "s18")), title: "پیش‌فرض گوشی", sub: def ? "الان " + simFull(def) : "همان سیم‌کارتی که گوشی برای پیامک انتخاب کرده" },
    ...S.sims.map((sm) => ({ v: sm.id, face: h("span", { class: "ch-ico sim", style: `--sc:${simColor(sm)}` }, ico("sim-card", "s18")), title: simName(sm), sub: simCarrier(sm) || "سیم‌کارت " + fa((sm.slot || 0) + 1) })),
    { v: -1, face: h("span", { class: "ch-ico" }, ico("circle-help", "s18")), title: "هر بار بپرس", sub: "پیش از هر ارسال، سیم‌کارت را انتخاب می‌کنید" },
  ];
  const box = $("#s-sim");
  const focused = box.contains(document.activeElement) ? document.activeElement.dataset.v : null;
  rc(box, opts.map((o) => h("button", { class: "choice" + (o.v === cur ? " on" : ""), type: "button", role: "radio", "aria-checked": o.v === cur ? "true" : "false", tabindex: o.v === cur ? "0" : "-1", "data-v": String(o.v),
    onclick: () => setSimSetting(o.v) },
    h("span", { class: "radio", "aria-hidden": "true" }), o.face, h("span", { class: "row-text" }, h("b", null, o.title), h("small", null, bdi(o.sub))))));
  if (focused != null) { const b = box.querySelector(`[data-v="${focused}"]`); if (b) b.focus(); }
}
function setSimSetting(v) {
  if (S.settings.sim === v) return;
  S.settings.sim = v; S.simPick = {};
  saveSettings(); renderSimSettings();
  const b = $(`#s-sim [data-v="${v}"]`); if (b) b.focus();
}
$("#s-sim").addEventListener("keydown", (e) => {
  const bs = $$("#s-sim .choice"), i = bs.indexOf(document.activeElement);
  const d = e.key === "ArrowDown" || e.key === "ArrowLeft" ? 1 : e.key === "ArrowUp" || e.key === "ArrowRight" ? -1 : 0;
  if (!d || i < 0) return;
  e.preventDefault(); setSimSetting(+bs[(i + d + bs.length) % bs.length].dataset.v);
});
const toggleBind = (id, key, after) => $(id).addEventListener("change", (e) => { S.settings[key] = e.target.checked; saveSettings(); renderSettings(); if (after) after(); });
toggleBind("#s-toasts", "toasts");
toggleBind("#s-silent", "toast_silent");
toggleBind("#s-sound", "sound");
toggleBind("#s-autostart", "autostart");
toggleBind("#s-pinned", "sidebar_pinned", applyPinned);
bindSeg("#s-style", (v) => { S.settings.alert_style = v; saveSettings(); renderSettings(); });
bindSeg("#s-secs", (v) => { S.settings.popup_secs = +v; saveSettings(); renderSettings(); });
bindSeg("#s-theme", (v) => { S.settings.theme = v; applyTheme(true); saveSettings(); renderSettings(); });
bindSeg("#s-motion", (v) => { S.settings.motion = v; applyMotion(); saveSettings(); renderSettings(); });
$("#s-unpair").addEventListener("click", async () => {
  if (await confirmDialog("جفت این گوشی برداشته شود؟", "برای اتصال دوباره باید یک کد تازه از گوشی وارد کنید.", "قطع جفت", true)) send({ cmd: "unpair" });
});
$("#s-fp-copy").addEventListener("click", () => copyText(S.info.fp || "", "شناسه کپی شد."));

// ---------------- theme / motion / rail ----------------
const darkQuery = matchMedia("(prefers-color-scheme: dark)");
const THEME_ICON = { system: "monitor", dark: "moon", light: "sun" };
const THEME_LABEL = { system: "تم سیستم", dark: "تم تیره", light: "تم روشن" };
function resolvedTheme() { return S.settings.theme === "system" ? (darkQuery.matches ? "dark" : "light") : S.settings.theme; }
function applyTheme(animated) {
  const t = resolvedTheme(), root = document.documentElement;
  const doIt = () => {
    root.dataset.theme = t;
    if (!IS_POPUP) { $("#theme-ico").firstChild.setAttribute("href", "#i-" + THEME_ICON[S.settings.theme]); $("#theme-label").textContent = THEME_LABEL[S.settings.theme]; }
  };
  const changed = root.dataset.theme !== t;
  if (animated && changed && document.startViewTransition && !reduced()) document.startViewTransition(doIt);
  else doIt();
  if (!IS_POPUP) { try { localStorage.setItem("hg-theme", t); } catch (_) { /* storage off */ } send({ cmd: "theme", dark: t === "dark" }); }
}
darkQuery.addEventListener("change", () => applyTheme(true));
function applyMotion() { document.documentElement.classList.toggle("reduced", S.settings.motion === "reduced"); }
reducedQuery.addEventListener("change", applyMotion);

const rail = $("#rail");
// Hover intent: open after 120 ms of resting on the rail, close 250 ms after leaving.
// The expanded drawer overlays the content (see .rail-panel), so nothing reflows.
let railT = 0;
const RAIL_OPEN_MS = 120, RAIL_CLOSE_MS = 250;
function railKeyFocus() { const a = document.activeElement; return !!a && rail.contains(a) && a.matches(":focus-visible"); }
function railSet(open) { rail.classList.toggle("open", !!open || !!S.settings.sidebar_pinned); }
function railLater(open, ms) { clearTimeout(railT); railT = setTimeout(() => { if (open || !railKeyFocus()) railSet(open); }, ms); }
function applyPinned() {
  if (IS_POPUP) return;
  const p = !!S.settings.sidebar_pinned;
  $("#app").classList.toggle("pinned", p);
  railSet(p || rail.matches(":hover"));
  const b = $("#rail-pin");
  b.classList.toggle("on", p); b.setAttribute("aria-pressed", p ? "true" : "false");
  const lbl = p ? "جمع کردن منو" : "باز نگه داشتن منو"; b.setAttribute("aria-label", lbl); b.title = lbl;
}
rail.addEventListener("pointerenter", (e) => { if (e.pointerType === "mouse" || e.pointerType === "pen") railLater(true, RAIL_OPEN_MS); });
rail.addEventListener("pointerleave", () => { if (!S.settings.sidebar_pinned) railLater(false, RAIL_CLOSE_MS); else clearTimeout(railT); });
rail.addEventListener("focusin", (e) => { if (e.target.matches(":focus-visible")) { clearTimeout(railT); railSet(true); } });
rail.addEventListener("focusout", () => setTimeout(() => { if (!railKeyFocus() && !rail.matches(":hover")) railLater(false, 0); }, 0));
// the pointer left the window (or the window lost focus): never leave the drawer stuck open
document.addEventListener("mouseout", (e) => { if (!e.relatedTarget && !S.settings.sidebar_pinned) railLater(false, RAIL_CLOSE_MS); });
window.addEventListener("blur", () => { if (!S.settings.sidebar_pinned && !railKeyFocus()) { clearTimeout(railT); railSet(false); } });
$("#rail-pin").addEventListener("click", () => { S.settings.sidebar_pinned = !S.settings.sidebar_pinned; applyPinned(); saveSettings(); if (S.view === "settings") renderSettings(); });

// ---------------- phone volume ----------------
const VOL = { music: ["رسانه", "music-notes"], ring: ["زنگ تماس", "bell-ringing"], notif: ["اعلان‌ها", "bell"], alarm: ["زنگ هشدار", "alarm"], call: ["مکالمه", "phone-call"] };
const VOL_ORDER = ["music", "ring", "notif", "alarm", "call"];
const RINGER = [["normal", "صدا", "bell-ringing"], ["vibrate", "لرزش", "vibrate"], ["silent", "بی‌صدا", "bell-off"]];
const V = { drag: {}, last: {}, timer: {}, sent: {}, pend: {}, hold: {}, rows: new Set() };
function volErr(e) {
  return ({
    dnd_access: "برای بی‌صدا کردن، روی گوشی به همگام دسترسی «مزاحم نشوید» بدهید.",
    not_applied: "گوشی این تغییر صدا را نپذیرفت.",
    unsupported: "این گوشی این تنظیم صدا را ندارد.",
    offline: "گوشی وصل نیست.",
    bad_stream: "این نوع صدا روی گوشی نیست.",
  })[e] || "تنظیم صدا انجام نشد. دوباره تلاش کنید.";
}
// A slider the user is holding keeps its own value (phone events echo earlier steps);
// right after release the sent value is held briefly so a late echo cannot snap it back.
// A refused change (result ok:false) drops the hold, so the real state snaps in.
function keepLocalVolume(vol) {
  if (!vol) return vol;
  const now = performance.now();
  for (const st of vol.streams || []) {
    const row = [...V.rows].find((r) => r._id === st.id && r.isConnected);
    const hold = V.hold[st.id];
    if (V.drag[st.id] && row) st.level = +row._input.value;
    else if (hold && now < hold.until && st.level !== hold.level) st.level = hold.level;
    else delete V.hold[st.id];
  }
  return vol;
}
function volStream(id) { return (S.volume && (S.volume.streams || []).find((x) => x.id === id)) || null; }
// Throttle: at most one send per 80 ms while dragging, and the final value always goes out.
function volQueue(id, level, final) {
  V.pend[id] = level;
  const flush = () => {
    clearTimeout(V.timer[id]); V.timer[id] = 0; V.last[id] = performance.now();
    const lv = V.pend[id];
    if (V.sent[id] !== lv) { V.sent[id] = lv; send({ cmd: "volume", stream: id, level: lv }); }
  };
  const wait = 80 - (performance.now() - (V.last[id] || 0));
  if (wait <= 0) flush();
  else if (final) { clearTimeout(V.timer[id]); V.timer[id] = setTimeout(flush, wait + 1); } // released: the last value still goes, on the 80 ms beat
  else if (!V.timer[id]) V.timer[id] = setTimeout(flush, wait + 1);
}
function volInput(id, level, final) {
  const st = volStream(id); if (!st) return;
  st.level = Math.max(0, Math.min(st.max || 0, level));
  if (st.level > 0 && st.muted) st.muted = false;
  paintVolume();
  volQueue(id, st.level, final);
}
function volRow(id, compact) {
  const [label] = VOL[id];
  const input = h("input", { class: "vslider", type: "range", min: "0", step: "1", "aria-label": "صدای " + label });
  const btn = h("button", { class: "vol-mute", type: "button" });
  const val = h("span", { class: "vol-val", "aria-hidden": "true" });
  const row = h("div", { class: compact ? "player-vol" : "vol-row", dir: compact ? "ltr" : null }, btn, compact ? null : h("span", { class: "vol-name" }, label), input, val);
  Object.assign(row, { _id: id, _input: input, _btn: btn, _val: val, _compact: !!compact });
  input.addEventListener("pointerdown", () => { V.drag[id] = true; });
  input.addEventListener("input", () => { V.drag[id] = V.drag[id] || false; volInput(id, +input.value, false); });
  input.addEventListener("change", () => { V.drag[id] = false; V.hold[id] = { level: +input.value, until: performance.now() + 600 }; volInput(id, +input.value, true); });
  input.addEventListener("lostpointercapture", () => { V.drag[id] = false; });
  btn.addEventListener("click", () => {
    const st = volStream(id); if (!st) return;
    st.muted = !st.muted; V.sent[id] = undefined;
    send({ cmd: "volume", stream: id, mute: st.muted });
    paintVolume();
  });
  V.rows.add(row); paintVolRow(row);
  return row;
}
function paintVolRow(row) {
  const st = volStream(row._id); if (!st) return;
  const id = row._id, inp = row._input, max = st.max || 0;
  if (inp.max !== String(max)) inp.max = String(max);
  if (!V.drag[id] && +inp.value !== st.level) inp.value = String(st.level);
  const lv = V.drag[id] ? +inp.value : st.level, pct = max ? Math.round((lv / max) * 100) : 0;
  inp.style.setProperty("--p", pct + "%");
  inp.setAttribute("aria-valuetext", fa(pct) + "٪" + (st.muted ? "، بی‌صدا" : ""));
  const txt = fa(pct) + "٪"; if (row._val.textContent !== txt) row._val.textContent = txt;
  row.classList.toggle("muted", !!st.muted);
  const label = VOL[id][0];
  const g = st.muted || !lv ? (id === "ring" || id === "notif" ? "bell-off" : "volume-mute") : row._compact ? (pct < 50 ? "volume-low" : "volume-high") : VOL[id][1];
  if (row._g !== g) { row._g = g; rc(row._btn, ico(g)); }
  row._btn.setAttribute("aria-pressed", st.muted ? "true" : "false");
  const bl = st.muted ? "صدادار کردن " + label : "بی‌صدا کردن " + label;
  if (row._btn.title !== bl) { row._btn.setAttribute("aria-label", bl); row._btn.title = bl; }
}
function paintVolume() {
  for (const row of V.rows) { if (!row.isConnected) V.rows.delete(row); else paintVolRow(row); }
  const b = $("#vol-btn"), r = S.volume && S.volume.ringer;
  const g = r === "vibrate" ? "vibrate" : r === "silent" ? "bell-off" : "volume-high";
  const u = $("#vol-ico").firstChild; if (u.getAttribute("href") !== "#i-" + g) u.setAttribute("href", "#i-" + g);
  b.setAttribute("aria-label", "صدای گوشی" + (r === "vibrate" ? "، لرزش" : r === "silent" ? "، بی‌صدا" : ""));
  const seg = $("#v-ringer"); if (seg && r) setSeg(seg, r);
}
// snapshot / {type:"volume"}: reconcile, but never yank a slider the user is holding
function volumeChanged() {
  if (IS_POPUP) return;
  for (const k of Object.keys(V.sent)) if (!V.drag[k]) V.sent[k] = undefined;
  const has = !!(S.volume && (S.volume.streams || []).length);
  $("#vol-btn").hidden = !has || !paired();
  if (!has) { closeVolume(true); V.rows.clear(); }
  else paintVolume();
  const n = S.kind === "notif" && S.notifs.find((x) => x.key === S.sel);
  if (n && isMedia(n) && !!$("#thread .player-vol") !== !!volStream("music")) renderPane(true);
}
function openVolume() {
  const pop = $("#vol-pop"), btn = $("#vol-btn");
  if (!pop.hidden && !pop.classList.contains("out")) { closeVolume(); return; }
  if (!S.volume) return;
  closeMenu(true);
  const seg = h("div", { class: "seg", id: "v-ringer", role: "radiogroup", "aria-label": "حالت زنگ گوشی" },
    RINGER.map(([v, l, i]) => h("button", { type: "button", role: "radio", "data-v": v }, ico(i, "s16"), l)));
  bindSeg(seg, (v) => { if (!S.volume || S.volume.ringer === v) return; S.volume.ringer = v; send({ cmd: "volume", ringer: v }); paintVolume(); });
  const c = S.conn || {};
  rc(pop, h("div", { class: "vol-head" }, h("b", null, "صدای گوشی"), h("small", null, bdi(c.phone || S.info.phone || ""))),
    seg, ...VOL_ORDER.filter(volStream).map((id) => volRow(id)));
  pop.hidden = false; pop.classList.remove("out");
  // beside the rail's visible edge, bottom-aligned with the button
  const ico_ = btn.querySelector(".nav-ico").getBoundingClientRect();
  const edge = S.settings.sidebar_pinned ? rail.getBoundingClientRect().left : ico_.left - 12;
  const ph = pop.offsetHeight, pw = pop.offsetWidth;
  pop.style.left = Math.max(8, edge - 8 - pw) + "px";
  pop.style.top = Math.max(8, Math.min(innerHeight - ph - 8, ico_.bottom - ph)) + "px";
  if (!S.settings.sidebar_pinned && !railKeyFocus()) { clearTimeout(railT); railSet(false); }
  btn.classList.add("on"); btn.setAttribute("aria-expanded", "true");
  paintVolume();
  const first = pop.querySelector(".seg button.on") || pop.querySelector("button");
  if (first) first.focus({ preventScroll: true });
}
function closeVolume(instant) {
  const pop = $("#vol-pop"); if (pop.hidden) return;
  const btn = $("#vol-btn"), had = pop.contains(document.activeElement);
  btn.classList.remove("on"); btn.setAttribute("aria-expanded", "false");
  if (instant || reduced()) pop.hidden = true;
  else { pop.classList.add("out"); setTimeout(() => { if (pop.classList.contains("out")) { pop.hidden = true; pop.classList.remove("out"); } }, 120); }
  if (had && !instant) btn.focus({ preventScroll: true });
}
$("#vol-btn").addEventListener("click", () => openVolume());
$("#vol-pop").addEventListener("keydown", (e) => { if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); closeVolume(); } });

// ---------------- view switching ----------------
function switchView(v, noAnim) {
  closeVolume(true);
  if (S.nm.open) { clearTimeout(S.nm.timer); S.nm.open = false; if (S.view === v) { render(); return; } }
  if (S.view === v) return;
  S.view = v; S.sel = null; S.kind = null; S.q = ""; $("#search").value = ""; listSig = ""; paneSig = "";
  $("#inbox").classList.remove("has-sel");
  send({ cmd: "open", key: null, kind: null });
  if (v === "notifs" && visibleNotifs().some((n) => n.unseen)) { /* badges clear when opened individually */ }
  render();
  const el = v === "settings" ? $("#settings") : $("#inbox");
  if (!noAnim && !reduced()) { el.classList.remove("enter"); void el.offsetWidth; el.classList.add("enter"); }
}

// ---------------- wiring ----------------
function wireMain() {
  wireNewMsg();
  $("#msg").addEventListener("input", () => { autoGrow(); updateSend(); });
  $("#msg").addEventListener("keydown", (e) => { if (e.key === "Enter" && !e.shiftKey && !e.isComposing) { e.preventDefault(); $("#composer").requestSubmit(); } });
  $("#composer").addEventListener("submit", (e) => {
    e.preventDefault();
    if ($("#send").disabled) return;
    const body = $("#msg").value.replace(/\s+$/, "");
    const done = () => { const sb = $("#send"); sb.classList.remove("fly"); void sb.offsetWidth; sb.classList.add("fly"); $("#msg").value = ""; autoGrow(); updateSend(); };
    if (S.kind === "sms") {
      const t = S.threads.find((x) => x.key === S.sel); if (!t) return;
      withSim(t.key, t, $("#send"), (sim) => {
        send({ cmd: "send_sms", addr: t.addr, body, sim });
        if (askMode()) delete S.simPick[t.key];
        done(); simChip($("#sim-chip"), t.key, t); setTimeout(() => $("#msg").focus(), 0);
      });
    } else if (S.kind === "notif") { send({ cmd: "reply", key: S.sel, text: body }); done(); }
  });
  $("#composer-plus").addEventListener("click", (e) => {
    const canned = ["باشه 👍", "الان نمی‌تونم صحبت کنم، بعداً زنگ می‌زنم.", "رسیدم.", "ممنون!", "چند دقیقه دیگه خبر می‌دم."];
    openMenu([{ head: "متن آماده" }, ...canned.map((c) => ({ icon: "message-bubble", label: c, run: () => insertText($("#msg"), c) }))], e.currentTarget);
  });
  const EMOJI = "😀 😂 😊 😍 🥰 😘 😉 😎 🤔 😅 😢 😭 😡 🙏 👍 👎 👏 🙌 💪 👌 ❤️ 💙 🔥 ✨ 🎉 🌹 ☕ 🍰 ✅ ❌ 👀 💯".split(" ");
  const pop = $("#emoji-pop");
  pop.append(...EMOJI.map((em) => h("button", { type: "button", role: "menuitem", "aria-label": em, onclick: () => insertText($("#msg"), em) }, em)));
  $("#emoji-btn").addEventListener("click", () => { pop.hidden = !pop.hidden; });
  $("#new-sms").addEventListener("click", () => openNewMsg());
  $("#seen-all").addEventListener("click", () => { S.notifs.forEach((n) => (n.unseen = false)); send({ cmd: "seen_all" }); renderSide(); renderHead(); renderList(); snack("همه دیده شد.", { ok: true }); });
  $("#clear-all").addEventListener("click", async () => {
    const keys = visibleNotifs().filter((n) => n.clearable).map((n) => n.key);
    if (!keys.length) return;
    if (!(await confirmDialog("همه‌ی اعلان‌ها پاک شود؟", "اعلان‌های پاک‌شدنی از روی گوشی هم پاک می‌شوند. اعلان‌های در جریان می‌مانند.", "پاک کردن همه", true))) return;
    send({ cmd: "clear_all" });
    const rows = keys.map((k) => $(`#list [data-key="n:${CSS.escape(k)}"]`)).filter(Boolean);
    const finish = () => { S.notifs = S.notifs.filter((n) => !keys.includes(n.key)); if (keys.includes(S.sel)) select(null); renderSide(); renderHead(); renderPills(); renderList(); };
    if (reduced() || !rows.length) { finish(); return; }
    rows.forEach((r, i) => anim(r, [{ transform: "none", opacity: 1 }, { transform: "translateX(-60%)", opacity: 0 }], { duration: 240, delay: Math.min(i, 10) * 35, easing: "cubic-bezier(.55,0,1,.45)", fill: "forwards" }));
    setTimeout(finish, 260 + Math.min(rows.length, 10) * 35);
  });
  $("#search").addEventListener("input", (e) => { S.q = e.target.value.trim(); renderList(); });
  $("#retry").addEventListener("click", () => { send({ cmd: "retry" }); const i = $("#retry .i"); anim(i, [{ transform: "rotate(0)" }, { transform: "rotate(360deg)" }], { duration: 600, easing: "cubic-bezier(.65,0,.35,1)" }); });
  $$(".nav-item[data-view]").forEach((b) => b.addEventListener("click", () => switchView(b.dataset.view)));
  $("#theme-btn").addEventListener("click", (e) => {
    const order = ["system", "light", "dark"];
    S.settings.theme = order[(order.indexOf(S.settings.theme) + 1) % 3];
    applyTheme(true); saveSettings(); if (S.view === "settings") renderSettings();
  });
  $("#list").addEventListener("keydown", (e) => {
    if (e.key !== "ArrowDown" && e.key !== "ArrowUp") return;
    const mains = $$("#list .item-main"), i = mains.indexOf(document.activeElement);
    if (i < 0) return;
    e.preventDefault();
    const nx = mains[i + (e.key === "ArrowDown" ? 1 : -1)]; if (nx) nx.focus();
  });
  document.addEventListener("keydown", (e) => {
    if (e.defaultPrevented) return;
    if (e.key === "Escape") {
      if (!$("#emoji-pop").hidden) { $("#emoji-pop").hidden = true; return; }
      if (!$("#quick").hidden) { closeQuick(); return; }
      if (S.nm.open) { closeNewMsg(); return; }
      if (S.sel || S.kind) select(null); else send({ cmd: "hide" });
    }
    const k = e.key.toLowerCase();
    if ((e.ctrlKey || e.metaKey) && (k === "f" || k === "ب")) { e.preventDefault(); if (S.view === "settings") switchView("sms"); $("#search").focus(); }
    if ((e.ctrlKey || e.metaKey) && (k === "n" || k === "د") && paired()) { e.preventDefault(); openNewMsg(); }
  });
  document.addEventListener("contextmenu", (e) => { if (!e.target.closest(".thread, input, textarea, .quick-body")) e.preventDefault(); });
  setInterval(() => { if (!document.hidden && S.view !== "settings") { renderList(); } }, 60000);
  window.addEventListener("resize", () => { if (!SHOT) { closeMenu(true); closeVolume(true); } if (S.view === "settings") renderSettings(); });
}

// ================================================================
//                         POPUP WINDOW
// ================================================================
const P = { item: null, count: 0, timer: 0, left: 0, start: 0, hover: false, closing: false, wave: null, timerAnim: null };
function popupOn(e) {
  switch (e.type) {
    case "full": if (e.settings) mergeSettings(e.settings); applyMotion(); break;
    case "settings": mergeSettings(e.settings); applyMotion(); break;
    case "popup": showPopup(e.item); break;
    case "icon": S.iconV[e.id] = (S.iconV[e.id] || 0) + 1; popupAvatar(); break;
    case "result": if (!e.ok && P.item) { $("#pop-body").textContent = errText(e.err); } break;
  }
}
function popupAvatar() {
  const it = P.item; if (!it) return;
  const box = $("#pop-avatar");
  const appId = it.icon || (it.pkg !== "sms" ? it.pkg : "");
  box.className = "pop-avatar"; box.style.background = ""; rc(box, );
  if (it.large && imgReady(it.large)) { box.append(h("img", { src: iconUrl(it.large), alt: "" })); return; }
  if (it.kind === "notif" && appId && imgReady(appId)) { box.classList.add("app"); box.append(h("img", { src: iconUrl(appId), alt: "" })); return; }
  box.style.background = argb(it.color) || grad(it.title || it.app);
  if (it.kind === "sms" && !/[\p{L}]/u.test(it.title || "")) box.append(ico("person"));
  else box.append(initial(it.title || it.app));
}
function showPopup(it) {
  const card = $("#pop-card"), root = $("#popup");
  const wasShown = P.item && !P.closing;
  P.count = wasShown ? P.count + 1 : 1;
  P.item = it; P.closing = false;
  root.hidden = false; root.classList.toggle("noreply", !it.reply);
  rc($("#pop-title"), bdi(it.title || it.app || "همگام"));
  $("#pop-app").textContent = it.app || "";
  $("#pop-time").textContent = shortTime(it.time || Date.now());
  $("#pop-body").textContent = it.body || "";
  const cnt = $("#pop-count");
  cnt.hidden = P.count < 2; cnt.textContent = "+" + fa(P.count - 1);
  if (P.count >= 2) { cnt.classList.remove("bump"); void cnt.offsetWidth; cnt.classList.add("bump"); }
  $("#pop-reply").hidden = !it.reply;
  $("#pop-read").hidden = !it.can_read;
  $("#pop-foot").classList.toggle("none", !it.reply && !it.can_read);
  $("#pop-input").value = ""; $("#pop-send").disabled = true;
  $("#pop-input").placeholder = it.kind === "sms" ? "پاسخ پیامکی…" : "پاسخ سریع…";
  const sent = $(".pop-sent", card); if (sent) sent.remove();
  popupAvatar();
  card.classList.remove("out", "in", "swap"); void card.offsetWidth;
  card.classList.add(wasShown ? "swap" : "in");
  $$(".pop-top, .pop-body", card).forEach((el) => el.classList.add("pop-swap"));
  startWave();
  P.left = (S.settings.popup_secs || 7) * 1000;
  if (!P.hover && !card.contains(document.activeElement)) popupRun(); else popupPause();
}
function popupRun() {
  clearTimeout(P.timer); P.start = Date.now();
  const bar = $("#pop-timer"), total = (S.settings.popup_secs || 7) * 1000;
  if (P.timerAnim) P.timerAnim.cancel();
  P.timerAnim = bar.animate ? bar.animate([{ transform: `scaleX(${P.left / total})` }, { transform: "scaleX(0)" }], { duration: P.left, fill: "forwards" }) : null;
  P.timer = setTimeout(() => popupClose(), P.left);
}
function popupPause() { clearTimeout(P.timer); if (P.start) P.left = Math.max(1500, P.left - (Date.now() - P.start)); P.start = 0; if (P.timerAnim) P.timerAnim.pause(); }
function popupClose(then) {
  if (!P.item || P.closing) return;
  P.closing = true; clearTimeout(P.timer);
  const card = $("#pop-card");
  const done = () => { $("#popup").hidden = true; stopWave(); P.item = null; P.count = 0; P.closing = false; (then || (() => send({ cmd: "popup_close" })))(); };
  if (reduced()) { done(); return; }
  card.classList.remove("in", "swap"); card.classList.add("out");
  setTimeout(done, 200);
}
function wirePopup() {
  const card = $("#pop-card");
  card.addEventListener("pointerenter", () => { P.hover = true; popupPause(); send({ cmd: "popup_hold", on: true }); });
  card.addEventListener("pointerleave", () => { P.hover = false; send({ cmd: "popup_hold", on: false }); if (!card.contains(document.activeElement) && P.item && !P.closing) popupRun(); });
  $("#pop-input").addEventListener("focus", popupPause);
  $("#pop-input").addEventListener("blur", () => { if (!P.hover && P.item && !P.closing) popupRun(); });
  $("#pop-input").addEventListener("input", (e) => { $("#pop-send").disabled = !e.target.value.trim(); });
  $("#pop-input").addEventListener("keydown", (e) => { if (e.key === "Escape") popupClose(); });
  $("#pop-close").addEventListener("click", () => popupClose());
  $("#pop-read").addEventListener("click", () => { const it = P.item; if (!it) return; send({ cmd: "mark_read", kind: it.kind, key: it.key }); popupClose(); });
  $("#pop-open").addEventListener("click", () => { const it = P.item; if (!it) return; popupClose(() => send({ cmd: "popup_open", kind: it.kind, key: it.key })); });
  $("#pop-body").addEventListener("click", () => { const it = P.item; if (!it) return; popupClose(() => send({ cmd: "popup_open", kind: it.kind, key: it.key })); });
  $("#pop-reply").addEventListener("submit", (e) => {
    e.preventDefault();
    const it = P.item, v = $("#pop-input").value.trim(); if (!it || !v) return;
    if (it.kind === "sms") send({ cmd: "send_sms", addr: it.addr, body: v }); else send({ cmd: "reply", key: it.key, text: v });
    card.append(h("div", { class: "pop-sent", role: "status" }, h("span", null, ico("check"), "فرستاده شد")));
    clearTimeout(P.timer);
    setTimeout(() => popupClose(), reduced() ? 300 : 650);
  });
  document.addEventListener("contextmenu", (e) => { if (!e.target.closest("input")) e.preventDefault(); });
}

// Pixel wave: a glowing multicolour dot field breathing along the bottom edge.
function startWave() {
  const cv = $("#pop-wave"); if (!cv.getContext) return;
  const ctx = cv.getContext("2d"), dpr = Math.min(2, devicePixelRatio || 1);
  const W = cv.clientWidth, H = cv.clientHeight;
  cv.width = Math.round(W * dpr); cv.height = Math.round(H * dpr); ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  const STEP = 4, SIZE = 2.6, cols = Math.ceil(W / STEP), rows = Math.ceil(H / STEP);
  const stops = [[255, 150, 60], [255, 210, 90], [60, 230, 190], [70, 170, 255], [90, 110, 255], [180, 105, 255], [255, 90, 170]];
  const colAt = (f) => { const x = f * (stops.length - 1), i = Math.min(stops.length - 2, Math.floor(x)), t = x - i, a = stops[i], b = stops[i + 1]; return [a[0] + (b[0] - a[0]) * t | 0, a[1] + (b[1] - a[1]) * t | 0, a[2] + (b[2] - a[2]) * t | 0]; };
  const palette = Array.from({ length: cols }, (_, c) => colAt(c / (cols - 1)));
  let last = 0, t0 = performance.now();
  stopWave();
  const draw = (now) => {
    P.wave = requestAnimationFrame(draw);
    if (now - last < 33) return; // ~30fps is plenty and keeps CPU low
    last = now;
    const t = Math.max(0, now - t0) / 1000;
    ctx.clearRect(0, 0, W, H);
    // soft glow under the dots
    const g = ctx.createLinearGradient(0, 0, W, 0), sh = ((Math.max(0, t) * 0.08) % 1 + 1) % 1;
    for (let k = 0; k < stops.length; k++) { const [r, gg, b] = stops[k]; g.addColorStop(Math.min(1, Math.max(0, (k / (stops.length - 1) + sh) % 1)), `rgba(${r},${gg},${b},.22)`); }
    const v = ctx.createLinearGradient(0, H, 0, H * 0.25);
    v.addColorStop(0, "rgba(0,0,0,1)"); v.addColorStop(1, "rgba(0,0,0,0)");
    ctx.fillStyle = g; ctx.fillRect(0, 0, W, H);
    ctx.globalCompositeOperation = "destination-in"; ctx.fillStyle = v; ctx.fillRect(0, 0, W, H);
    ctx.globalCompositeOperation = "source-over";
    for (let c = 0; c < cols; c++) {
      const x = c / cols;
      const env = Math.sin(Math.PI * x) ** 0.7;
      const amp = env * (0.5 + 0.28 * Math.sin(t * 1.7 + x * 9) + 0.18 * Math.sin(t * 2.9 - x * 17) + 0.1 * Math.sin(t * 5.3 + x * 31));
      const hgt = Math.max(0.06, Math.min(1, amp)) * rows;
      const [r, g, b] = palette[(c + Math.floor(t * 6)) % cols];
      for (let rr = 0; rr < hgt; rr++) {
        const fade = Math.sqrt(1 - rr / (hgt + 0.5));
        const tw = 0.65 + 0.35 * Math.sin(t * 6 + c * 1.3 + rr * 2.1);
        ctx.fillStyle = `rgba(${r},${g},${b},${(fade * fade * tw * 0.95).toFixed(3)})`;
        ctx.fillRect(c * STEP, H - (rr + 1) * STEP, SIZE, SIZE);
      }
      if (Math.sin(c * 12.9898 + Math.floor(t * 4) * 78.233) > 0.985) { // sparkle above the crest
        ctx.fillStyle = `rgba(${r},${g},${b},.8)`; ctx.fillRect(c * STEP, H - (hgt + 2) * STEP, SIZE, SIZE);
      }
    }
    if (reduced()) { cancelAnimationFrame(P.wave); P.wave = null; }
  };
  P.wave = requestAnimationFrame(draw);
}
function stopWave() { if (P.wave) cancelAnimationFrame(P.wave); P.wave = null; }

// ================================================================
//                            START
// ================================================================
if (IS_POPUP) {
  document.documentElement.classList.add("popup-mode");
  document.documentElement.dataset.theme = "dark";
  $("#app").hidden = true;
  wirePopup();
} else {
  wireMain();
  recallUi();
  applyMotion(); applyTheme(false); applyPinned();
  render();
}
if (DEMO) initDemo();
send({ cmd: "ready" });

// ================================================================
//   DEMO (only with ?demo=1 and no native bridge; never runs in the app)
// ================================================================
function initDemo() {
  const now = Date.now(), m = 6e4, hr = 36e5, day = 864e5;
  const scene = params.get("scene") || "";
  const theme = params.get("theme");
  const settings = { ...DEF_SETTINGS, theme: theme || "light", sidebar_pinned: params.get("rail") === "pinned", sim: scene === "new-ask" ? -1 : +(params.get("sim") || 0), pinned: ["n5"], apps: { "com.instagram.android": { mute: true, hide: false }, "com.digikala": { mute: false, hide: true } } };
  S.appNames["com.digikala"] = "دیجی‌کالا";
  const msgs = (arr, sim) => arr.map(([body, ago, out, state, s2], i) => ({ id: i, local: i, body, time: now - ago, out: !!out, state: state || "ok", err: state === "failed" ? "no_service" : "", sim: s2 || sim || 0 }));
  const sims = scene === "onesim" ? [] : [
    { id: 11, slot: 0, name: "همراه اول", carrier: "همراه اول", color: 0xff2f7cf6 },
    { id: 12, slot: 1, name: "ایرانسل", carrier: "Irancell", color: 0xfff2b705 },
  ];
  const contacts = [
    { name: "مریم احمدی", nums: [{ num: "+989121234567", label: "موبایل" }], starred: true, times: 40 },
    { name: "علی رضایی", nums: [{ num: "+989351112233", label: "موبایل" }, { num: "02188776655", label: "محل کار" }], starred: true, times: 25 },
    { name: "بابا", nums: [{ num: "+989101010101", label: "موبایل" }], starred: true, times: 60 },
    { name: "مامان", nums: [{ num: "09101010202", label: "موبایل" }], starred: true, times: 55 },
    { name: "سارا کریمی", nums: [{ num: "+989129876543", label: "موبایل" }], times: 18 },
    { name: "نگار حسینی", nums: [{ num: "0912 333 4455", label: "موبایل" }, { num: "0990-111-2233", label: "موبایل دوم" }], times: 12 },
    { name: "زهرا جعفری", nums: [{ num: "09133332211", label: "موبایل" }], times: 8 },
    { name: "رضا محمدی", nums: [{ num: "09377778888", label: "موبایل" }], times: 5 },
    { name: "امیرحسین موسوی", nums: [{ num: "09196667788", label: "موبایل" }], times: 3 },
    { name: "فاطمه نوری", nums: [{ num: "09124445566", label: "موبایل" }, { num: "03132223344", label: "خانه" }], times: 2 },
    { name: "محمد صادقی", nums: [{ num: "09381234000", label: "موبایل" }] },
    { name: "حسین کاظمی", nums: [{ num: "+98 915 555 6677", label: "موبایل" }] },
    { name: "الهام یزدانی", nums: [{ num: "09370001122", label: "موبایل" }] },
    { name: "کیان شریفی", nums: [{ num: "09211231234", label: "موبایل" }] },
    { name: "دکتر تهرانی", nums: [{ num: "02122334455", label: "مطب" }] },
  ];
  const threads = [
    { key: "t1", addr: "+989121234567", name: "مریم احمدی", unread: 2, msgs: msgs([
      ["سلام، فردا جلسه ساعت چنده؟", 26 * hr, 0, "", 12], ["سلام! ساعت ۱۰ صبح، دفتر مرکزی.", 25.9 * hr, 1, "", 12], ["عالیه، ممنون 🌹", 25.8 * hr, 0, "", 12],
      ["فایل گزارش رو برات ایمیل کردم.", 40 * m, 1], ["رسید، دارم نگاه می‌کنم", 12 * m, 0], ["فقط صفحه‌ی سه یه جدول کم داره، اگه وقت کردی اضافه کن 🙏", 2 * m, 0]], 11) },
    { key: "t2", addr: "+989351112233", name: "علی رضایی", unread: 0, msgs: msgs([["فردا فوتبال هستی؟", 3 * hr, 0], ["آره حتماً ⚽", 2.9 * hr, 1], ["پس ساعت ۶ می‌بینمت", 2.5 * hr, 0]], 12) },
    { key: "t3", addr: "+985000123", name: "", unread: 1, msgs: msgs([["کد تأیید ورود شما: ۴۸۲۹۱۳\nاین کد را به کسی ندهید.", 50 * m, 0]]) },
    { key: "t4", addr: "+989129876543", name: "سارا کریمی", unread: 0, msgs: msgs([["تولدت مبارک! 🎉🎂", 1 * day + 2 * hr, 0], ["مرسی سارا جان ❤️", 1 * day + 1 * hr, 1], ["فردا شب بیا خونه‌ی ما", 1 * day, 0, "failed"]], 12) },
    { key: "t5", addr: "+989101010101", name: "بابا", unread: 0, msgs: msgs([["رسیدی خبر بده", 3 * day, 0], ["رسیدم 👍", 3 * day - 20 * m, 1]]) },
    { key: "t6", addr: "+989377778888", name: "رضا محمدی", unread: 0, msgs: msgs([["قیمت رو برام بفرست لطفاً", 9 * day, 0]]) },
    { key: "t7", addr: "+98300099", name: "همراه اول", unread: 0, msgs: msgs([["بسته‌ی اینترنت شما تا ۳ روز دیگر تمام می‌شود.", 12 * day, 0]]) },
  ].map((t) => ({ ...t, last: t.msgs[t.msgs.length - 1].time }));
  const notifs = [
    { key: "n1", pkg: "com.spotify.music", app: "Spotify", title: "After Dark 2", text: "Ferovaal", time: now - 4 * m, style: "media", ongoing: true, clearable: false, unseen: false, color: 0,
      media: { title: "After Dark 2", artist: "Ferovaal", album: "After Dark 2 [Single]", art: "art1", state: "playing", pos: 74000, dur: 213000, speed: 1, next: true, prev: true, seek: true },
      actions: [{ idx: 0, title: "Previous", icon: "", sem: 0 }, { idx: 1, title: "Pause", icon: "", sem: 0 }, { idx: 2, title: "Next", icon: "", sem: 0 }, { idx: 3, title: "Toggle favorite", icon: "", sem: 0 }, { idx: 4, title: "Cancel", icon: "", sem: 0 }] },
    { key: "n2", pkg: "org.telegram.messenger", app: "Telegram", title: "گروه خانواده", conv: "گروه خانواده", text: "مامان: شام ساعت ۸ آماده‌ست", time: now - 6 * m, style: "messaging", reply: true, reply_label: "پاسخ", clearable: true, unseen: true,
      messages: [{ from: "مامان", text: "بچه‌ها کی میاین؟", time: now - 30 * m }, { from: "نگار", text: "من ساعت ۷ می‌رسم", time: now - 20 * m }, { from: "", text: "منم با نگار میام", time: now - 15 * m }, { from: "مامان", text: "شام ساعت ۸ آماده‌ست ❤️", time: now - 6 * m }],
      actions: [{ idx: 0, title: "پاسخ", icon: "", sem: 1 }, { idx: 1, title: "خوانده شد", icon: "", sem: 2 }, { idx: 2, title: "بی‌صدا", icon: "", sem: 6 }], large: "", color: 0 },
    { key: "n3", pkg: "com.instagram.android", app: "Instagram", title: "nima.photo", text: "یک عکس تازه گذاشت", big: "یک عکس تازه گذاشت: غروب در کویر مرنجاب 🌅", time: now - 22 * m, style: "bigpicture", picture: "pic1", clearable: true, unseen: true, actions: [{ idx: 0, title: "Like", icon: "", sem: 0 }, { idx: 1, title: "Reply", icon: "", sem: 0 }], color: 0 },
    { key: "n4", pkg: "com.android.providers.downloads", app: "دانلودها", title: "Hamgam-Android.apk", text: "در حال دانلود…", time: now - 2 * m, style: "progress", ongoing: true, clearable: false, progress: { max: 100, cur: 64, ind: false }, actions: [{ idx: 0, title: "توقف", icon: "", sem: 0 }, { idx: 1, title: "لغو", icon: "", sem: 0 }], color: 0 },
    { key: "n5", pkg: "com.google.android.gm", app: "Gmail", title: "دفتر فنی", sub: "info@example.com", text: "قرارداد پروژه برای امضا آماده است", big: "سلام،\nقرارداد پروژه‌ی همگام آماده‌ی امضاست. لطفاً تا پایان هفته نسخه‌ی امضاشده را بفرستید.\n\nبا سپاس", time: now - 2 * hr, style: "bigtext", clearable: true, unseen: false, actions: [{ idx: 0, title: "بایگانی", icon: "", sem: 5 }, { idx: 1, title: "پاسخ", icon: "", sem: 1 }], color: 0 },
    { key: "n6", pkg: "com.android.dialer", app: "تلفن", title: "علی رضایی", text: "تماس ورودی", time: now - 1 * m, style: "call", ongoing: true, clearable: false, unseen: true, actions: [{ idx: 0, title: "رد تماس", icon: "", sem: 0 }, { idx: 1, title: "پاسخ", icon: "", sem: 0 }], color: 0 },
    { key: "n7", pkg: "org.telegram.messenger", app: "Telegram", title: "کانال فناوری", text: "۳ پیام تازه", big: "اپل از نسل تازه‌ی تراشه‌ها رونمایی کرد\nگوگل نسخه‌ی تازه‌ی اندروید را منتشر کرد\nبررسی بهترین گوشی‌های میان‌رده", time: now - 3 * hr, style: "inbox", clearable: true, unseen: false, color: 0 },
    { key: "n8", pkg: "ir.mci.ecareapp", app: "همراه من", title: "شارژ هدیه", text: "۲ گیگ اینترنت هدیه برای شما فعال شد", time: now - 26 * hr, style: "", clearable: true, unseen: false, color: 0 },
  ];
  if (scene === "media-fallback") notifs.unshift({ key: "n9", pkg: "com.piyush.music", app: "Oto Music", title: "Beynemoon", text: "Various Artists", time: now - 1 * m, style: "", ongoing: true, clearable: false, unseen: true, color: 0, large: "",
    actions: [{ idx: 0, title: "Cancel", icon: "", sem: 0 }, { idx: 1, title: "Next", icon: "", sem: 0 }, { idx: 2, title: "Play/Pause", icon: "", sem: 0 }, { idx: 3, title: "Previous", icon: "", sem: 0 }, { idx: 4, title: "Toggle favorite", icon: "", sem: 0 }] });
  if (scene === "quick" || scene === "dark") notifs.splice(5, 1); // keep the call out of the way in these shots
  const conn = scene === "pair" ? { state: "unpaired" } : scene === "search" ? { state: "searching" } : { state: "connected", phone: "Galaxy A54", addr: "192.168.43.1" };
  const volume = scene === "novol" ? null : { ringer: "normal", streams: [
    { id: "music", level: 9, max: 15, muted: false }, { id: "ring", level: 5, max: 7, muted: false }, { id: "notif", level: 4, max: 7, muted: false },
    { id: "alarm", level: 6, max: 7, muted: false }, { id: "call", level: 3, max: 5, muted: false }] };
  const full = { type: "full", snapshot: { threads, notifs, battery: { level: 78, charging: true }, conn, synced: true, sims, sim_default: sims.length ? 11 : 0, volume }, settings, info: { fp: "8F:3A:91:C2:7D:44:0B:E1", ver: "", phone: "Galaxy A54", vpn: scene === "search" } };
  window.__demo = (cmd) => {
    console.log("→", JSON.stringify(cmd));
    if (cmd.cmd === "send_sms") setTimeout(() => {
      const t = S.threads.find((x) => samePhone(x.addr, cmd.addr)) || { key: "d" + normPhone(cmd.addr), addr: cmd.addr, name: (contactFor(cmd.addr) || {}).name || "", unread: 0, msgs: [] };
      const nt = { ...t, msgs: [...t.msgs, { id: Date.now(), local: Date.now(), body: cmd.body, time: Date.now(), out: true, state: "ok", sim: cmd.sim || 0 }], last: Date.now() };
      window.hg.on({ type: "thread", thread: nt });
      if (cmd.open) window.hg.on({ type: "open", kind: "sms", key: nt.key });
    }, 300);
    if (cmd.cmd === "contacts") setTimeout(() => window.hg.on({ type: "contacts", contacts: scene === "new-nocontacts" ? [] : contacts }), cmd.refresh ? 900 : 200);
    // the phone answers volume changes (debounced) with the full state; mark_read with the usual upsert
    if (cmd.cmd === "volume" && volume) {
      if (cmd.ringer) volume.ringer = cmd.ringer;
      const st = volume.streams.find((x) => x.id === cmd.stream);
      if (st && cmd.level != null) { st.level = Math.max(0, Math.min(st.max, cmd.level)); if (st.level) st.muted = false; }
      if (st && cmd.mute != null) st.muted = cmd.mute;
      clearTimeout(window.__volT); window.__volT = setTimeout(() => window.hg.on({ type: "volume", volume: JSON.parse(JSON.stringify(volume)) }), 150);
    }
    if (cmd.cmd === "mark_read") setTimeout(() => {
      if (cmd.kind === "sms") { const t = S.threads.find((x) => x.key === cmd.key); if (t) window.hg.on({ type: "thread", thread: { ...t, unread: 0 } }); }
      else { const n = S.notifs.find((x) => x.key === cmd.key); if (n) window.hg.on({ type: "notif", notif: { ...n, unseen: false } }); }
    }, 120);
    if (cmd.cmd === "pair") setTimeout(() => window.hg.on(cmd.code === "123456" ? { type: "pair", ok: true, phone: "Galaxy A54" } : { type: "pair", ok: false, err: "wrong_code" }), 700);
  };
  if (IS_POPUP) {
    if (params.has("shot")) document.documentElement.classList.add("shot");
    setTimeout(() => {
      window.hg.on({ type: "full", snapshot: { threads: [], notifs: [], battery: null, conn, synced: true }, settings: { ...settings, popup_secs: 600 }, info: full.info });
      const sms = params.get("kind") === "sms";
      window.hg.on({ type: "popup", item: sms
        ? { kind: "sms", key: "t1", title: "مریم احمدی", body: "فقط صفحه‌ی سه یه جدول کم داره، اگه وقت کردی اضافه کن 🙏", app: "پیامک", pkg: "sms", icon: "", large: "", time: Date.now(), reply: true, can_read: true, addr: "+989121234567", color: 0 }
        : { kind: "notif", key: "n2", title: "گروه خانواده", body: "مامان: بچه‌ها شام ساعت ۸ آماده‌ست، دیر نکنید ❤️ نان هم سر راه بگیرید.", app: "Telegram", pkg: "org.telegram.messenger", icon: "org.telegram.messenger", large: "", time: Date.now(), reply: params.get("reply") !== "0", can_read: true, color: 0 } });
    }, 100);
    return;
  }
  // Screenshots only: headless capture can freeze compositor animations mid-way, so jump finite ones to their end.
  if (params.has("shot")) document.documentElement.classList.add("shot");
  setTimeout(() => {
    window.hg.on(full);
    if (scene === "media") openItem("notif", "n1");
    else if (scene === "media-fallback") openItem("notif", "n9");
    else if (scene === "messaging") openItem("notif", "n2");
    else if (scene === "picture") openItem("notif", "n3");
    else if (scene === "progress") openItem("notif", "n4");
    else if (scene === "call") openItem("notif", "n6");
    else if (scene === "settings") { switchView("settings", true); if (params.get("scroll") === "sim") setTimeout(() => { const el = $("#s-sim-sec"); el.scrollIntoView({ block: "start" }); let p = el.parentElement; while (p && p.scrollHeight <= p.clientHeight) p = p.parentElement; if (p) p.scrollTop -= 20; }, 50); }
    else if (scene === "notifs") switchView("notifs", true);
    else if (scene.startsWith("new")) {
      openNewMsg();
      const typed = "سلام، ساعت چند می‌رسی؟";
      if (params.get("q")) setTimeout(() => { const i = $("#nm-input"); i.value = params.get("q"); i.dispatchEvent(new Event("input")); if (params.has("down")) nmSetActive(+params.get("down"), true); }, 400);
      if (scene === "new-pick") setTimeout(() => { nmPick({ name: "مریم احمدی", num: "+989121234567", label: "موبایل" }, true); const m = $("#nm-msg"); m.value = typed; m.dispatchEvent(new Event("input")); }, 400);
      if (scene === "new-send") setTimeout(() => { nmPick({ name: "نگار حسینی", num: "0912 333 4455", label: "موبایل" }, true); const m = $("#nm-msg"); m.value = "سلام نگار!"; m.dispatchEvent(new Event("input")); nmSend(); }, 400);
      if (scene === "new-ask") setTimeout(() => { nmPick({ name: "نگار حسینی", num: "0912 333 4455", label: "موبایل" }, true); const m = $("#nm-msg"); m.value = typed; m.dispatchEvent(new Event("input")); nmSend(); }, 400);
    }
    else if (scene !== "pair" && scene !== "empty") openItem("sms", "t1");
    if (scene === "dark") openItem("notif", "n1");
    if (params.get("rail") === "open") rail.classList.add("open");
    if (scene === "volume") setTimeout(() => openVolume(), 60);
    if (params.has("menu")) setTimeout(() => { const n = S.notifs.find((x) => x.key === "n2"), row = $('#list [data-key="n:n2"]'); notifMenu(n, row.querySelector('[data-f="more"]'), row); }, 300);
    if (scene === "quick") setTimeout(() => {
      const t = S.threads.find((x) => x.key === "t2");
      window.hg.on({ type: "thread", thread: { ...t, unread: 1, last: Date.now(), msgs: [...t.msgs, { id: 99, local: 99, body: "راستی توپ رو یادت نره! ساعت ۶ جلوی ورزشگاه منتظرم 😄", time: Date.now(), out: false, state: "ok" }] } });
      window.hg.on({ type: "incoming", kind: "sms", key: "t2" });
      pauseQuick();
    }, 400);
  }, 80);
}
