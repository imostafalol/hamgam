<div dir="rtl">

# ساخت از سورس

همگام بدون Gradle و Visual Studio ساخته می‌شود: یک workspace کارگو، یک اسکریپت برای APK و یک اسکریپت برای نصب‌کنندهٔ ویندوز. هر دو اسکریپت برای لینوکس (یا WSL) نوشته شده‌اند و نسخهٔ ویندوز را cross-compile می‌کنند.

## ابزارها

| ابزار | نسخه | برای |
|---|---|---|
| [rustup](https://rustup.rs) و Rust stable | ۲۰۲۱ edition | همه |
| هدف‌های اندروید Rust | `aarch64-linux-android`، `armv7-linux-androideabi`، `x86_64-linux-android`، `i686-linux-android` | APK |
| [cargo-ndk](https://github.com/bbqsrc/cargo-ndk) (پیشنهادی) | ۳ به بالا | پیدا کردن NDK و لینکرها |
| Android NDK | r27 | APK |
| Android SDK | platform 34 و build-tools 34 (`aapt2`، `d8`، `zipalign`، `apksigner`) | APK |
| JDK | ۱۷ | `javac`، `keytool` |
| هدف ویندوز Rust | `x86_64-pc-windows-gnu` | نصب‌کنندهٔ ویندوز |
| mingw-w64 | `x86_64-w64-mingw32-gcc` | لینکر ویندوز |
| NSIS | `makensis` ۳ | نصب‌کننده |
| osslsigncode و openssl | — | امضای exe و نصب‌کننده |
| zip | — | بسته‌بندی APK |

نمونهٔ نصب روی Debian یا Ubuntu:

```bash
curl https://sh.rustup.rs -sSf | sh
rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android i686-linux-android x86_64-pc-windows-gnu
cargo install cargo-ndk
sudo apt install openjdk-17-jdk mingw-w64 nsis osslsigncode openssl zip
# Android SDK + NDK (Android Studio or sdkmanager)
sdkmanager "platforms;android-34" "build-tools;34.0.0" "ndk;27.2.12479018"
export ANDROID_HOME=$HOME/Android/Sdk
export ANDROID_NDK_HOME=$ANDROID_HOME/ndk/27.2.12479018
```

## آزمون‌ها

```bash
cargo test -p hamgam-proto -p hamgam-client -p hamgam-sim -p hamgam-desktop
```

آزمون‌های `crates/sim/tests/e2e.rs` هستهٔ واقعی گوشی و موتور واقعی لپ‌تاپ را روی TCP واقعی به هم وصل می‌کنند: جریان کامل جفت‌سازی و پیام‌ها، کد اشتباه و تلاش دوباره، اتصال دوباره پس از راه‌اندازی دوبارهٔ گوشی، و رد شدن دستگاه ناشناس. برای آزمایش دستی برنامهٔ ویندوز بدون گوشی، شبیه‌ساز را روی رایانه‌ای در همان شبکه اجرا کنید. روی درگاه‌های واقعی گوش می‌دهد، کد جفت‌سازی چاپ می‌کند و هر ۲۰ ثانیه یک اعلان و یک پیامک آزمایشی می‌فرستد:

```bash
cargo run -p hamgam-sim
```

هستهٔ گوشی روی رایانه (مثل شبیه‌ساز و آزمون‌ها) به‌طور پیش‌فرض فقط هشدارها را در `stderr` می‌نویسد. برای دیدن پیام‌های معمولی هم، متغیر محیطی `HAMGAM_LOG` را با هر مقداری تنظیم کنید:

```bash
HAMGAM_LOG=1 cargo run -p hamgam-sim
```

## کلیدهای امضا

کلیدها در مخزن نیستند. پیش از ساخت، کلیدهای خودتان را طبق [`keys/README.md`](../keys/README.md) بسازید:

```bash
mkdir -p keys
keytool -genkeypair -v -keystore keys/hamgam-release.jks -alias hamgam \
  -keyalg RSA -keysize 3072 -validity 10000 -dname "CN=Your Name, C=IR"
cat > keys/keystore.properties <<'EOF'
KEY_ALIAS=hamgam
STORE_PASS=...
KEY_PASS=...
EOF
chmod 600 keys/*
```

گواهی امضای ویندوز را `windows/build.sh` در اولین اجرا خودش می‌سازد. برای استفاده از مسیر دیگری برای کلیدها: `KEYS=/path/to/keys android/build.sh`.

## ساخت APK

```bash
android/build.sh
# output: dist/Hamgam.apk
```

مراحل: `cargo` (هستهٔ Rust برای ۴ معماری) ← `aapt2` (منابع و مانیفست، با نام بستهٔ `ir.hamgam.app`) ← `javac` ← `d8` ← zip ← `zipalign` ← `apksigner` (امضای v1، v2 و v3).

| متغیر | پیش‌فرض | کار |
|---|---|---|
| `SDK` | `$ANDROID_HOME` | مسیر Android SDK |
| `BUILD_TOOLS` | تازه‌ترین پوشهٔ `build-tools` | مسیر `aapt2`، `d8`، `zipalign`، `apksigner` |
| `ANDROID_JAR` | `$SDK/platforms/android-34/android.jar` | کتابخانهٔ اندروید |
| `D8_JAR` | خالی | اگر بدهید، `d8` با `java -cp` اجرا می‌شود |
| `KEYS` | `keys/` | پوشهٔ کلیدها |
| `VERSION_CODE` | `android/build-number` | versionCode؛ برای هر APK تازه یکی بالا ببرید |
| `BUILD_DIR` | `target/android-apk` | پوشهٔ موقت |

بدون cargo-ndk، لینکر هر هدف را در `.cargo/config.toml` (که در git نمی‌رود) تعیین کنید:

```toml
[target.aarch64-linux-android]
linker = "/path/to/ndk/toolchains/llvm/prebuilt/linux-x86_64/bin/aarch64-linux-android24-clang"
[target.armv7-linux-androideabi]
linker = "/path/to/ndk/toolchains/llvm/prebuilt/linux-x86_64/bin/armv7a-linux-androideabi24-clang"
[target.x86_64-linux-android]
linker = "/path/to/ndk/toolchains/llvm/prebuilt/linux-x86_64/bin/x86_64-linux-android24-clang"
[target.i686-linux-android]
linker = "/path/to/ndk/toolchains/llvm/prebuilt/linux-x86_64/bin/i686-linux-android24-clang"
[target.x86_64-pc-windows-gnu]
linker = "x86_64-w64-mingw32-gcc"
```

نسخهٔ عمومی (`versionName`) از `version` در `Cargo.toml` ریشه خوانده می‌شود.

## ساخت نصب‌کنندهٔ ویندوز

```bash
windows/build.sh
# output: dist/Hamgam-Setup.exe, dist/Hamgam-certificate.cer
```

مراحل: `cargo build --profile win --target x86_64-pc-windows-gnu` ← امضای `Hamgam.exe` با `osslsigncode` ← افزودن `WebView2Loader.dll` از crate `webview2-com-sys` ← `makensis` ← امضای نصب‌کننده.

پروفایل `win` بدون LTO کامل است؛ ساخت ویندوز با LTO کامل بیش از ۷ گیگابایت حافظه می‌خواهد. روی خود ویندوز هم می‌توانید با `cargo build --release -p hamgam-desktop` (هدف MSVC) برنامه را بسازید، ولی اسکریپت نصب‌کننده برای لینوکس نوشته شده است.

## کار روی رابط ویندوز

رابط در `crates/desktop/ui` است: HTML، CSS و JS خالص، بدون مرحلهٔ build. در مرورگر با دادهٔ نمایشی:

```bash
cd crates/desktop/ui && python3 -m http.server 8765
# http://localhost:8765/index.html?demo=1&scene=messaging&theme=dark
```

صحنه‌ها: خالی (گفتگوی پیامکی)، `notifs`، `media`، `media-fallback`، `messaging`، `call`، `picture`، `progress`، `quick`، `search`، `settings` (با `&scroll=sim`)، `pair`، `new`، `new-pick`، `new-ask`، `new-send`، `new-nocontacts`، `onesim`. پارامترهای دیگر: `&rail=open` یا `&rail=pinned`، `&menu=1`، `&q=…` و برای پنجرهٔ هشدار `index.html?popup=1&demo=1` (با `&kind=sms`).

```bash
python3 tools/demo-assets.py /tmp/hamgam-uiserve/icon   # fake app icons and album art
tools/shot.sh out.png "scene=media&theme=dark"          # headless Chromium screenshot
tools/shot.sh popup.png "popup=1" 392 212
python3 tools/inline-icons.py                           # after editing ui-icons/
```

## انتشار

1. `version` را در `Cargo.toml` ریشه عوض کنید و `android/build-number` را یکی بالا ببرید.
2. `cargo test` را اجرا کنید.
3. `android/build.sh` و `windows/build.sh` را با **همان** کلیدهای قبلی اجرا کنید تا APK روی نسخهٔ قبلی به‌روز شود.
4. فایل‌ها را در `release/vX.Y.Z/` بگذارید و `sha256sum * > SHA256SUMS.txt` را بسازید.
5. [CHANGELOG.md](../CHANGELOG.md) را به‌روز کنید.

</div>
