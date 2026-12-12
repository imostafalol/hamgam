#!/usr/bin/env bash
# Cross-builds Hamgam.exe (x86_64-pc-windows-gnu), signs it with the
# self-signed code-signing certificate, wraps it in an NSIS installer and
# signs that too.
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$HERE/.." && pwd)"
# Signing keys are NOT in the repository. A self-signed code-signing certificate is
# created in $KEYS on the first run if none exists (see keys/README.md).
KEYS=${KEYS:-$ROOT/keys}
mkdir -p "$KEYS"
VERSION=$(grep -m1 '^version' "$ROOT/Cargo.toml" | sed -E 's/.*"(.*)".*/\1/')
OUT="$ROOT/dist"
STAGE="$OUT/win"
mkdir -p "$STAGE"

echo "==> Rust (x86_64-pc-windows-gnu)"
( cd "$ROOT" && cargo build --profile win -j 2 -p hamgam-desktop --target x86_64-pc-windows-gnu )
TARGET_DIR=$(cd "$ROOT" && cargo metadata --format-version 1 --no-deps | python3 -c 'import sys,json;print(json.load(sys.stdin)["target_directory"])')
cp "$TARGET_DIR/x86_64-pc-windows-gnu/win/Hamgam.exe" "$STAGE/Hamgam.unsigned.exe"

echo "==> Certificate"
if [ ! -f "$KEYS/hamgam-codesign.pfx" ]; then
  PASS=$(openssl rand -hex 16)
  openssl req -x509 -newkey rsa:3072 -sha256 -days 3650 -nodes \
    -keyout "$KEYS/hamgam-codesign.key" -out "$KEYS/hamgam-codesign.crt" \
    -subj "/CN=Hamgam/O=Hamgam/C=IR" \
    -addext "keyUsage=critical,digitalSignature" -addext "extendedKeyUsage=codeSigning" 2>/dev/null
  openssl pkcs12 -export -out "$KEYS/hamgam-codesign.pfx" -inkey "$KEYS/hamgam-codesign.key" \
    -in "$KEYS/hamgam-codesign.crt" -passout "pass:$PASS" -name "Hamgam Code Signing"
  echo "PFX_PASS=$PASS" > "$KEYS/codesign.properties"
  chmod 600 "$KEYS"/hamgam-codesign.* "$KEYS/codesign.properties"
fi
# shellcheck disable=SC1091
source "$KEYS/codesign.properties"
cp "$KEYS/hamgam-codesign.crt" "$OUT/Hamgam-certificate.cer"

sign() { # in out
  osslsigncode sign -pkcs12 "$KEYS/hamgam-codesign.pfx" -pass "$PFX_PASS" \
    -n "Hamgam" -i "https://hamgam.local" -h sha256 -in "$1" -out "$2"
}

echo "==> Sign exe"
rm -f "$STAGE/Hamgam.exe"
sign "$STAGE/Hamgam.unsigned.exe" "$STAGE/Hamgam.exe"
rm "$STAGE/Hamgam.unsigned.exe"
cp "$HERE/LICENSES.txt" "$STAGE/LICENSES.txt"
# Microsoft-signed WebView2 loader shipped by webview2-com-sys (gnu target links it dynamically).
cp "$(find "${CARGO_HOME:-$HOME/.cargo}/registry/src" -path '*webview2-com-sys*/x64/WebView2Loader.dll' | head -1)" "$STAGE/WebView2Loader.dll"

echo "==> Installer"
( cd "$HERE" && makensis -V2 -DVERSION="$VERSION" -DSRC="..\\dist\\win" installer.nsi )
mv "$OUT/Hamgam-Setup.exe" "$OUT/Hamgam-Setup.unsigned.exe"
sign "$OUT/Hamgam-Setup.unsigned.exe" "$OUT/Hamgam-Setup.exe"
rm "$OUT/Hamgam-Setup.unsigned.exe"
osslsigncode verify -CAfile "$KEYS/hamgam-codesign.crt" -in "$OUT/Hamgam-Setup.exe" | grep -E 'Signature verification|Message digest' || true
echo "OK: $OUT/Hamgam-Setup.exe"
