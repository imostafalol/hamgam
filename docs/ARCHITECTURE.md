# Hamgam — architecture & protocol (v1)

```
Android phone (hotspot, usually the gateway)            Windows laptop
┌──────────────────────────────────────────┐            ┌─────────────────────────────────┐
│ Java (thin): NotifListener, SmsReceiver, │            │ Hamgam.exe (Rust)               │
│ SMS observer, HamgamService (FGS),       │            │  tao window + WebView2 UI (RTL) │
│ MainActivity, Bridge                     │            │  tray-icon, WinRT toasts        │
│        │ JNI (JSON strings)              │            │        │                        │
│ libhamgam.so (Rust, crates/phone-core)   │◀── TCP ───▶│ crates/client-core (engine)     │
│  TCP :47310  UDP :47311 (discovery)      │  Noise IK  │  discovery, reconnect, ping     │
└──────────────────────────────────────────┘            └─────────────────────────────────┘
```

## Transport
1. Laptop finds the phone: UDP probe `HGM1?` broadcast to every interface → phone answers `HGM1!{name,port,fp,pairing}`. Also tries the last known IP and the default gateway directly.
2. TCP to port 47310. 5-byte preface: `HGM1S` (session) or `HGM1P` (pairing).
3. Frames: `u32 BE length` + bytes (≤ 65535).
4. Session crypto: `Noise_IK_25519_ChaChaPoly_BLAKE2s`, prologue `hamgam/1`. The laptop knows the phone's static key; the phone accepts only paired laptop keys. Forward secrecy per connection. Every frame is one Noise message; plaintext = `[more-flag][chunk]`, so large messages (SMS history, icons) are split transparently (max 8 MB).
5. Pairing: 6-digit code shown on the phone, valid 3 min, **one attempt** per code. SPAKE2 (Ed25519) on the code → 32-byte K → `Noise_XXpsk3` with psk=K exchanges static keys and device names → phone confirms with encrypted `ok`. A passive sniffer cannot brute-force the code offline.

## Messages (JSON, tag `t`)
| t | direction | fields |
|---|---|---|
| hello | both | ver, app, name, caps[] |
| ping / pong | both | id |
| bye | both | reason (`unpaired`, `stopped`) |
| notif | phone→ | key, pkg, app, title, text, big, sub, time, reply, reply_label, actions[{idx,title}], messages[{from,text,time}], conv, ongoing, silent, clearable, icon |
| notif_removed | phone→ | key |
| notif_snapshot | phone→ | items[] (sent right after hello) |
| notif_reply | →phone | req, key, text |
| notif_action | →phone | req, key, idx |
| notif_dismiss | →phone | key |
| media_cmd | →phone | req, key, cmd (`play`, `pause`, `toggle`, `next`, `prev`, `seek`, `stop`), pos? (ms, for `seek`) → result (cap `media`) |
| icon_req / icon | ↔ | id / id, png(base64) |
| sms_new | phone→ | id, thread, addr, name, body, time, out |
| sms_sync_req / sms_sync | ↔ | since, limit / items[] |
| sms_send | →phone | req, addr, body, sim? (subscription id, 0 = phone default) |
| sims_req / sims | ↔ | — / items[{id,slot,name,…}], default (cap `sims`) |
| contacts_req / contacts | ↔ | — / items[] (cap `contacts`) |
| sms_read | →phone | req, addr, name — best effort mark-read (cap `sms.read`) |
| volume_req / volume | ↔ | — / streams[{id,level,max,muted}], ringer (cap `volume`; pushed after hello and on change) |
| volume_set | →phone | req, stream, level?, mute?, ringer? → result, then a fresh `volume` |
| battery | phone→ | level, charging |
| result | phone→ | req, ok, err |

Unknown `t` values decode as `Unknown` and are ignored; unknown fields are ignored.

## Power budget (phone)
- No polling, no timers, no wake locks. Threads block in `accept`, `recv`, channel `recv`.
- Only periodic traffic: laptop `ping` every 240 s (≈15 tiny packets/hour); phone closes a session silent for 11 min. TCP keepalive (240 s) is OS-level.
- Battery broadcast forwarded only on whole-percent/plug changes; SMS observer only on provider change.
- Volume (`VolumeWatch`): Settings.System observer (volume_*/ringer keys only) + VOLUME_CHANGED / STREAM_MUTE_CHANGED / RINGER_MODE_CHANGED receivers, debounced 150 ms, registered only while ≥1 laptop is connected (armed/disarmed from `Bridge.stateChanged`).
- Mark read on the phone: non-default SMS apps cannot write the provider since 4.4, so `sms_read` also fires the default SMS app's own "mark as read" notification action (semantic action 2, or a title match).

## Windows shell
- Single instance: `Local\Hamgam.Desktop.Instance` mutex + `…Show` auto-reset event (DACL: authenticated users, low-integrity label, so a normal launch can wake an elevated copy). A second launch (Start menu, taskbar pin, installer "run") calls `AllowSetForegroundWindow(ASFW_ANY)`, signals the event and exits; `--hidden` launches only exit.
- Showing: a WebView dropped on hide is rebuilt with the theme's page color as background; the window appears on the page's `ready` (≤ 900 ms), then `force_foreground` (restore, AttachThreadInput + SetForegroundWindow, else topmost bump + taskbar flash).
- Tray: left click toggles (a focus loss < 600 ms before the click counts as "in front"; the 2nd click of a double click never hides), double click opens.
- The main window carries AUMID `Hamgam.Desktop` + a relaunch command; on start the Start-menu shortcut and taskbar pins that target Hamgam.exe get the same AUMID so pin and window share one button.
- Foreground service type `connectedDevice`, notification channel importance MIN.

## Files
- Phone: `files/identity.json` (X25519 key), `files/peers.json` (≤5 laptops).
- Laptop: `%APPDATA%\Hamgam\identity.json`, `phone.json`, `settings.json`, `icons\*.png`. SMS/notifications live only in memory and are re-synced on connect (60 days, ≤1500 messages).
