#!/usr/bin/env bash
# Screenshot the desktop UI in demo mode with headless Chromium.
# usage: tools/shot.sh out.png "scene=media&theme=dark" [width height]
#   env: SCALE (device scale factor, default 2), VT (virtual time budget ms, default 3000),
#        PORT (default 8765), SERVE (serve dir, default /tmp/hamgam-uiserve), EXTRA (more chromium flags)
# The demo needs fake app icons/album art: they are generated once with tools/demo-assets.py.
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
UI="$HERE/../crates/desktop/ui"
PORT=${PORT:-8765}; SERVE=${SERVE:-/tmp/hamgam-uiserve}; SCALE=${SCALE:-2}
CHROME=${CHROME:-$(command -v chromium || command -v chromium-browser || command -v google-chrome)}
mkdir -p "$SERVE"
for f in index.html app.css app.js Vazirmatn.woff2 icon.png; do ln -sf "$UI/$f" "$SERVE/$f"; done
[ -d "$SERVE/icon" ] || python3 "$HERE/demo-assets.py" "$SERVE/icon"
if ! curl -fs -o /dev/null "http://localhost:$PORT/index.html"; then
  ( cd "$SERVE" && nohup python3 -m http.server "$PORT" >/dev/null 2>&1 & ); sleep 1
fi
W=${3:-1280}; H=${4:-760}
case "$2" in *popup=1*) EXTRA="${EXTRA:-} --default-background-color=00000000";; esac
timeout 60 "$CHROME" --headless=new --no-sandbox --disable-gpu --hide-scrollbars ${EXTRA:-} \
  --force-device-scale-factor="$SCALE" --window-size="$W,$H" --virtual-time-budget="${VT:-3000}" \
  --screenshot="$1" "http://localhost:$PORT/index.html?demo=1&shot=1&$2" >/dev/null 2>&1
echo "$1"
