<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/img/logotype-dark.png">
    <img src="docs/assets/img/logotype-light.png" alt="Hamgam" width="320">
  </picture>
</p>

<h3 align="center">Your Android phone's notifications and SMS on your Windows laptop.<br>No internet, no cloud, no servers.</h3>

<p align="center">
  <img src="https://img.shields.io/badge/version-1.0.0-2F6BFF?style=for-the-badge" alt="1.0.0">
  <img src="https://img.shields.io/badge/License-MIT-13204A?style=for-the-badge" alt="MIT">
  <img src="https://img.shields.io/badge/Rust-core-B7410E?style=for-the-badge&logo=rust&logoColor=white" alt="Rust">
  <img src="https://img.shields.io/badge/Android-7%2B-16A974?style=for-the-badge&logo=android&logoColor=white" alt="Android 7+">
  <img src="https://img.shields.io/badge/Windows-10%20%7C%2011-2A52E8?style=for-the-badge&logo=windows&logoColor=white" alt="Windows 10/11">
  <img src="https://img.shields.io/badge/offline-LAN%20only-4C8DFF?style=for-the-badge" alt="Offline">
</p>

<p align="center">
  <a href="release/v1.0.0">Download 1.0.0</a> ·
  <a href="docs/ARCHITECTURE.md">Architecture</a> ·
  <a href="docs/EXTENDING.md">Extending</a> ·
  <a href="design-kit/README.md">Design kit</a> ·
  <a href="README.md">فارسی</a>
</p>

<p align="center"><img src="docs/assets/img/hamgam-banner.jpg" alt="Hamgam" width="100%"></p>

**Hamgam** (Persian for "in sync") mirrors an Android phone's notifications and SMS to a Windows laptop and lets you reply from the laptop. The two devices talk directly over the phone's Wi-Fi hotspot or any shared local network. Nothing leaves the LAN. The UI is Persian-first (RTL, Vazirmatn, Persian digits, Jalali dates).

## Features

- **SMS:** threads (last 60 days, up to 1500 messages), reply, unread filter, search, send status and retry; a new-message page that searches the phone's contacts.
- **Dual SIM:** phone default, ask every time, or a fixed SIM; per-message SIM choice and SIM badges.
- **Notifications:** inline reply, action buttons with icons, rich styles (messaging, call, big picture, big text, inbox, progress).
- **Media card:** album art, play/pause, next/previous and seek through MediaSession, with a fallback for players that use custom notification layouts.
- **Control:** pin, snooze, mute or hide per app, clear all, swipe to dismiss (also on the phone).
- **Alerts:** in-window quick view, Hamgam's own popup window with quick reply, or native Windows toasts with a reply box.
- **Windows app:** Rust tray app (`tao` + `wry`/WebView2), light/dark themes, autostart, per-user install without admin rights.
- **Android app:** Android 7+ (minSdk 24), arm64-v8a, armeabi-v7a, x86_64, x86; thin Java layer over a Rust core via JNI.

## Security

- **Discovery:** UDP probe on port `47311` from every interface; session over TCP `47310`.
- **Pairing:** a 6-digit code on the phone (valid 3 minutes, one attempt) → SPAKE2 (Ed25519) → `Noise_XXpsk3` exchanging static keys. A passive sniffer cannot brute-force the code offline.
- **Sessions:** `Noise_IK_25519_ChaChaPoly_BLAKE2s`, forward secrecy per connection; the phone accepts only paired laptop keys.
- **VPN-aware:** on Windows the TCP socket is bound to the hotspot adapter so VPN routes don't capture LAN traffic.
- **Extensible:** capability-based `hello`; unknown messages and fields are ignored, so phone and laptop can be upgraded independently.

See [SECURITY.md](SECURITY.md) for the threat model.

## Battery

Event-driven: no polling, timers or wake locks on the phone. The only periodic traffic is a laptop ping every 240 s (≈15 tiny packets per hour).

## Install

Files are in [`release/v1.0.0`](release/v1.0.0): `Hamgam.apk` (package `ir.hamgam.app`), `Hamgam-Setup.exe`, `Hamgam-certificate.cer` and `SHA256SUMS.txt`.

1. **Android:** install the APK and grant the permissions on the setup card. On Android 13+, if notification access is greyed out: App info → ⋮ → *Allow restricted settings*. Play Protect may block sideloaded apps that request SMS and notification-listener access ("enhanced fraud protection" in some regions): use *Install anyway* or `adb install`.
2. **Windows:** run the installer. If SmartScreen appears: *More info* → *Run anyway*. Optionally import the `.cer` into *Trusted Root* and *Trusted Publishers*.
3. Connect the laptop to the phone's hotspot, tap *Show pairing code* on the phone and type it on the laptop. Later connections are automatic.

**Tip:** if your VPN has a kill switch (e.g. Windscribe), turn on "Allow LAN Traffic".

## Build

```bash
cargo test -p hamgam-proto -p hamgam-client -p hamgam-sim -p hamgam-desktop
android/build.sh     # Android SDK 34, NDK r27 (cargo-ndk), JDK 17, your keys in keys/
windows/build.sh     # x86_64-pc-windows-gnu, mingw-w64, NSIS, osslsigncode
```

Signing keys are not in the repository; see [`keys/README.md`](keys/README.md). Full guide (Persian): [docs/build-from-source.md](docs/build-from-source.md).

## Repository

| Path | Contents |
|---|---|
| `crates/proto` | Wire protocol: messages, framing, Noise, SPAKE2, discovery |
| `crates/phone-core` | Phone core (`libhamgam.so`, loaded via JNI) |
| `crates/client-core` | Laptop engine, UI-agnostic |
| `crates/desktop` | Windows app; `ui/` web UI, `ui-icons/` icon set |
| `crates/sim` | Phone simulator and end-to-end tests |
| `android/`, `windows/` | Platform layers and build scripts |
| `docs/` | Documentation (Persian MD + PDF, English references) |
| `design-kit/` | Tokens, palette, icons, app icon, font |
| `release/v1.0.0/` | Signed binaries and checksums |

## Contributing

Bug reports, feature ideas, translations and code are welcome. Read [CONTRIBUTING.md](CONTRIBUTING.md) and the [Code of Conduct](CODE_OF_CONDUCT.md) first; the CONTRIBUTING guide is in Persian, and the commands in the Build section above are the same ones CI runs. Report security issues privately as described in [SECURITY.md](SECURITY.md), not in a public issue. To add a feature end to end, follow [docs/EXTENDING.md](docs/EXTENDING.md); the Windows UI rules are in [docs/UI-CONTRACT.md](docs/UI-CONTRACT.md). Release notes are in [CHANGELOG.md](CHANGELOG.md) (Persian).

## License

MIT, see [LICENSE](LICENSE). Vazirmatn is under the SIL OFL 1.1; third-party licenses are listed in [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).

<p align="center"><sub>Hamgam · version 1.0.0 · MIT</sub></p>
