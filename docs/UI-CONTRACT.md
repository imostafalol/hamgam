# Desktop UI contract (crates/desktop/ui ⇄ crates/desktop/src/win)

The UI is static HTML/CSS/JS served from `http://hamgam.localhost/`.
- `index.html` = main window. `index.html?popup=1` = the popup window for a new message.
- Out: `window.ipc.postMessage(JSON.stringify({cmd, ...}))` (falls back to `window.__demo(cmd)` in demo).
- In: Rust calls `window.hg.on(event)`.
- Images: `icon/<safe_name(id)>.png` where safe_name maps every char not in `[A-Za-z0-9._-]` to `_`.
  An image may 404 until it arrives; an `{type:"icon", id}` event says it is now available (bust cache).
  Ids: app icon = package name; `large`, `picture`, `media.art`, `actions[].icon` are other ids.
  Action icons are monochrome white glyphs on transparent → render with CSS `mask-image` + `background: currentColor`.

## Events in (window.hg.on)
- `{type:"full", snapshot:{threads, notifs, battery, conn, synced}, settings, info}`
- `{type:"state", conn, info}` — conn `{state:"unpaired"|"searching"|"connected", phone?, addr?}`; info `{fp, ver, phone, vpn}`
- `{type:"notifs", notifs:[Notif]}` replace all · `{type:"notif", notif}` upsert · `{type:"notif_removed", key}`
- `{type:"thread", thread:{key, addr, name, unread, last, msgs:[{id, local, body, time, out, state:"ok"|"sending"|"failed", err}]}}`
- `{type:"icon", id}` · `{type:"battery", battery:{level, charging}}`
- `{type:"result", ok, err, kind:"sms"|"reply"|"action"|"media"}` · `{type:"pair", ok, phone|err}`
- `{type:"open", kind:"sms"|"notif", key}` — show that item.
- `{type:"incoming", kind:"sms"|"notif", key}` — a new message arrived while the main window is visible → show the in-window animated quick view sheet (unless that item is already open).
- popup page only: `{type:"popup", item:{kind, key, title, body, app, pkg, icon, large, time, reply:bool, addr?, color}}` — may arrive again while shown (replace content, stack/count).

## Notif object
`key, pkg, app, title, text, big, sub, time(ms), reply(bool), reply_label, actions:[{idx, title, icon, sem}], messages:[{from, text, time}], conv, ongoing, silent, clearable, icon, unseen,`
`style:"media"|"messaging"|"bigpicture"|"bigtext"|"inbox"|"progress"|"call"|"", category, color(0xAARRGGBB uint, 0=none), large, picture, progress:{max, cur, ind}?, media:{title, artist, album, art, state:"playing"|"paused"|"buffering"|"stopped"|"none", pos(ms at send), dur(ms), speed, next, prev, seek}?, quiet`
Media position: stamp `Date.now()` when the notif arrives; live pos = pos + (now - stamp) * speed while playing.
`sem`: 1 reply, 2 mark read, 3 mark unread, 4 delete, 5 archive, 6 mute, 7 unmute, 8 thumbs up, 9 thumbs down, 10 call.
When `sem` is 0, infer a glyph from the title (EN/FA/common): play, pause, next, previous, like/favorite/heart, dislike, close/cancel/stop, delete, archive, mark read, reply, call/answer, decline/reject, snooze, copy, open, share, download, retry, mute.

## Commands out
existing: `ready, pair{code}, unpair, retry, send_sms{addr, body, open}, retry_sms{key, local}, reply{key, text}, action{key, idx}, dismiss{key}, open{key|null}, seen_all, settings{settings}, theme{dark}, hide, quit`
new: `media{key, op:"play"|"pause"|"toggle"|"next"|"prev"|"seek"|"stop", pos}`, `clear_all` (dismiss every clearable), `popup_close`, `popup_open{kind, key}` (bring main window up on it), `popup_hold{on}` (hovered: Rust keeps it).

## Settings (full object sent back with `settings`)
`toasts, toast_silent, autostart, theme:"system"|"dark"|"light", alert_style:"popup"|"windows", popup_secs, sidebar_pinned, apps:{pkg:{mute, hide}}, snoozed:{key: untilMs}, pinned:[key], sound, motion:"full"|"reduced"`
Rust honors: alerts (toasts/popup) skip muted/hidden apps and snoozed keys. Hidden apps must not be listed in the UI.

## Dual SIM + contacts (added 2026-12-11 15:50)
- snapshot gains `sims:[{id, slot, name, carrier, color}]` (empty = phone sent none / single SIM / no permission) and `sim_default` (phone's default SMS subscription id).
- event `{type:"sims", sims, default}` — SIM list changed.
- event `{type:"contacts", contacts:[{name, nums:[{num, label}], starred?, times?}]}` — phone contacts (sent after ready if known, and after each `contacts` request).
- bubble gains `sim` (subscription id it went through; 0/absent = unknown).
- settings gains `sim`: 0 = phone's default, -1 = ask every time, >0 = that subscription id.
- `send_sms{addr, body, open, sim}` — `sim` = subscription id chosen in the UI (0 = phone default). Omit `sim` to let Rust choose (settings.sim>0, else the SIM of that thread's last message).
- new cmds: `contacts{refresh?:bool}` (ask for contacts; Rust answers with a contacts event, refetching from the phone when empty or refresh), `sims` (refetch SIM list).

## Volume + mark read (added 2026-12-12)
- cap `volume` (phone). snapshot gains `volume:{streams:[{id, level, max, muted}], ringer:"normal"|"vibrate"|"silent"}` or null when the phone can't (old APK).
  stream ids: `music`, `ring`, `notif`, `alarm`, `call`. Phone pushes on every change (debounced ~150 ms).
- event `{type:"volume", volume:{streams, ringer}}` — also `volume:null` when the session ends or the phone has no `volume` cap (hide the controls).
- a refused/impossible change answers `{type:"result", ok:false, err, kind:"volume"}` followed by a `volume` event with the real state (snap back). err: `dnd_access` (ringer silent / DND needs notification-policy access), `not_applied`, `unsupported`, `offline`, `bad_stream`, `failed`. Success sends no result, only the `volume` event.
- while a slider is being dragged, ignore `volume` events for that stream (they echo earlier values); apply the latest one on release.
- cmd `volume{stream, level}` (absolute, clamped 0..max) · `volume{stream, mute:bool}` · `volume{ringer}`. UI is optimistic: move the slider at once, throttle sends to ≤ 1 per 80 ms while dragging and always send the final value; later `volume` events reconcile.
- cmd `mark_read{kind:"sms"|"notif", key}`: sms → thread unread=0 locally (and on phone if possible); notif → fires the notif's `sem:2` action when it has one, else clears `unseen` locally (does NOT dismiss it). Rust answers with the usual `thread`/`notif` upsert. It never produces a `result` error (phone side is best effort). Firing `sem:2` usually makes the phone app remove the notification, so a `notif_removed` may follow.
- popup page: item gains `can_read:true`; UI shows a «خوانده شد» button that sends `mark_read` then `popup_close`.
- Windows toasts gain a «خوانده شد» button (Rust-only).
