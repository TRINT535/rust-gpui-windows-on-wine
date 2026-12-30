#!/bin/bash
# Launch the GPUI example under Wine on an Xvfb display and capture a
# screenshot for a first smoke check. Full interaction matrix: see
# docs/FINDINGS.md (the xdotool sequences used there are documented inline
# in that file's test-matrix section).
#
# Usage: bash run-and-verify.sh <gpui-exe> [wine-prefix] [wine-bin]
set -euo pipefail

EXE="${1:?usage: run-and-verify.sh <gpui-exe> [wine-prefix] [wine-bin]}"
PREFIX_DIR="${2:-$HOME/.local/gpui-spike/wineprefix-self}"
WINE_BIN="${3:-wine}"

mkdir -p out
export WINEPREFIX="$PREFIX_DIR"
export WINEDEBUG="${WINEDEBUG:--all}"
export WINEDLLOVERRIDES="${WINEDLLOVERRIDES:-mscoree,mshtml=}"
export DISPLAY="${DISPLAY:-:99}"

XVFB_PID=""
if ! xdpyinfo -display "$DISPLAY" >/dev/null 2>&1; then
    Xvfb "$DISPLAY" -screen 0 1280x800x24 >out/xvfb.log 2>&1 &
    XVFB_PID=$!
    sleep 2
fi

"$WINE_BIN" "$EXE" >out/run.log 2>&1 &
APP_PID=$!
sleep 14

ffmpeg -y -loglevel error -f x11grab -i "$DISPLAY" -frames:v 1 out/verify-initial.png
echo "Screenshot: out/verify-initial.png (inspect manually; see FINDINGS for the full matrix)"

kill "$APP_PID" 2>/dev/null || true
if [ -n "$XVFB_PID" ]; then
    kill "$XVFB_PID" 2>/dev/null || true
fi
