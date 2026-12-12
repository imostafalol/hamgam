#!/usr/bin/env bash
# Builds and signs app-release.apk without Gradle:
# cargo (Rust core) -> aapt2 (resources, manifest) -> javac -> d8 -> zip -> zipalign -> apksigner.
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$HERE/.." && pwd)"
# Android SDK (platform 34 + build-tools). Override any of these from the environment.
SDK=${SDK:-${ANDROID_HOME:-${ANDROID_SDK_ROOT:-$HOME/Android/Sdk}}}
BUILD_TOOLS=${BUILD_TOOLS:-$(ls -d "$SDK"/build-tools/* 2>/dev/null | sort -V | tail -1)}
[ -n "$BUILD_TOOLS" ] && export PATH="$BUILD_TOOLS:$PATH"
ANDROID_JAR=${ANDROID_JAR:-$SDK/platforms/android-34/android.jar}
D8_JAR=${D8_JAR:-}   # optional: path to r8.jar/d8.jar; otherwise the `d8` tool from build-tools is used
# Signing keys are NOT in the repository. See keys/README.md to create your own.
KEYS=${KEYS:-$ROOT/keys}
[ -f "$KEYS/keystore.properties" ] || { echo "Missing $KEYS/keystore.properties (see keys/README.md)" >&2; exit 1; }
VERSION_NAME=$(grep -m1 '^version' "$ROOT/Cargo.toml" | sed -E 's/.*"(.*)".*/\1/')
# Public version stays 1.0.0; Android updates need a rising versionCode,
# kept in android/build-number (bump it for every APK you ship).
VERSION_CODE=${VERSION_CODE:-$(cat "$HERE/build-number")}
OUT="$ROOT/dist"
B="${BUILD_DIR:-$ROOT/target/android-apk}"
rm -rf "$B" && mkdir -p "$B"/{compiled,gen,classes,dex,apk/lib/arm64-v8a,apk/lib/armeabi-v7a,apk/lib/x86_64,apk/lib/x86} "$OUT"

echo "==> Rust core (arm64-v8a, armeabi-v7a, x86_64, x86)"
# With cargo-ndk installed it finds the NDK (ANDROID_NDK_HOME) and linkers itself;
# otherwise set target linkers in .cargo/config.toml (see docs/build-from-source.md).
if command -v cargo-ndk >/dev/null 2>&1; then
  ( cd "$ROOT" && cargo ndk -t arm64-v8a -t armeabi-v7a -t x86_64 -t x86 --platform 24 build --release -p hamgam-phone )
else
  ( cd "$ROOT" && for t in aarch64-linux-android armv7-linux-androideabi x86_64-linux-android i686-linux-android; do cargo build --release -p hamgam-phone --target $t; done )
fi
TARGET_DIR=$(cd "$ROOT" && cargo metadata --format-version 1 --no-deps | python3 -c 'import sys,json;print(json.load(sys.stdin)["target_directory"])')
cp "$TARGET_DIR/aarch64-linux-android/release/libhamgam.so" "$B/apk/lib/arm64-v8a/"
cp "$TARGET_DIR/armv7-linux-androideabi/release/libhamgam.so" "$B/apk/lib/armeabi-v7a/"
cp "$TARGET_DIR/x86_64-linux-android/release/libhamgam.so" "$B/apk/lib/x86_64/"
cp "$TARGET_DIR/i686-linux-android/release/libhamgam.so" "$B/apk/lib/x86/"

echo "==> Resources"
aapt2 compile --dir "$HERE/res" -o "$B/compiled/res.zip"
aapt2 link -o "$B/base.apk" -I "$ANDROID_JAR" \
  --manifest "$HERE/AndroidManifest.xml" \
  --min-sdk-version 24 --target-sdk-version 34 \
  --version-code "$VERSION_CODE" --version-name "$VERSION_NAME" \
  -A "$HERE/assets" --java "$B/gen" --auto-add-overlay --rename-manifest-package ir.hamgam.app \
  "$B/compiled/res.zip"

echo "==> Java"
find "$HERE/src" "$B/gen" -name '*.java' > "$B/sources.txt"
javac -source 17 -target 17 -encoding UTF-8 -XDstringConcat=inline -Xlint:-options -Xlint:deprecation \
  -classpath "$ANDROID_JAR" -d "$B/classes" @"$B/sources.txt"
if [ -n "$D8_JAR" ]; then D8=(java -cp "$D8_JAR" com.android.tools.r8.D8); else D8=(d8); fi
"${D8[@]}" --release --min-api 24 \
  --lib "$ANDROID_JAR" --output "$B/dex" $(find "$B/classes" -name '*.class')

echo "==> Package"
cp "$B/base.apk" "$B/unsigned.apk"
( cd "$B/dex" && zip -q -X "$B/unsigned.apk" classes.dex )
( cd "$B/apk" && zip -q -X -r "$B/unsigned.apk" lib )
zipalign -p -f 4 "$B/unsigned.apk" "$B/aligned.apk"

echo "==> Sign"
# shellcheck disable=SC1091
source "$KEYS/keystore.properties"
apksigner sign --ks "$KEYS/hamgam-release.jks" --ks-key-alias "$KEY_ALIAS" \
  --ks-pass "pass:$STORE_PASS" --key-pass "pass:$KEY_PASS" \
  --min-sdk-version 24 --v1-signing-enabled true --v2-signing-enabled true --v3-signing-enabled true \
  --out "$OUT/Hamgam.apk" "$B/aligned.apk"
apksigner verify --verbose "$OUT/Hamgam.apk" | head -5
echo "OK: $OUT/Hamgam.apk ($VERSION_NAME, versionCode $VERSION_CODE)"
