#!/bin/bash
# Create a fresh Wine prefix from a built tarball, install the
# DirectManipulation stub required by GPUI, and apply the Tahoma ->
# DejaVu Sans substitution needed for Vietnamese glyph coverage.
#
# Usage: bash setup-prefix.sh <wine-install-dir> <prefix-dir> <dm-stub.dll>
#   <wine-install-dir>  extraction root of wine-*-gpui-x86_64.tar.xz (contains usr/local)
#   <prefix-dir>        new WINEPREFIX location (created if missing)
#   <dm-stub.dll>       built dm-stub directmanipulation.dll
set -euo pipefail

WINE_INSTALL="${1:?usage: setup-prefix.sh <wine-install-dir> <prefix-dir> <dm-stub.dll>}"
PREFIX_DIR="${2:?usage: setup-prefix.sh <wine-install-dir> <prefix-dir> <dm-stub.dll>}"
DM_STUB="${3:?usage: setup-prefix.sh <wine-install-dir> <prefix-dir> <dm-stub.dll>}"

WINE_BIN="$(find "$WINE_INSTALL" -name wine -type f -path '*/bin/*' | head -1)"
if [ -z "$WINE_BIN" ]; then
    echo "ERROR: no wine binary found under $WINE_INSTALL" >&2
    exit 1
fi

export WINEPREFIX="$PREFIX_DIR"
export WINEDEBUG="${WINEDEBUG:--all}"
export WINEDLLOVERRIDES="${WINEDLLOVERRIDES:-mscoree,mshtml=}"

"$WINE_BIN" --version
# Invoke wineboot/wineserver as sibling binaries when present: going
# through `wine wineboot` fails with "Application could not be started".
WINEBOOT_BIN="$(dirname "$WINE_BIN")/wineboot"
# Run wineboot without a display: with DISPLAY set (e.g. Xvfb in CI) the
# first-init Mono installer dialog appears and blocks forever waiting
# for a click; headless init via the null driver completes silently.
if [ -x "$WINEBOOT_BIN" ]; then
    timeout 180 env -u DISPLAY "$WINEBOOT_BIN" --init || true
else
    timeout 180 env -u DISPLAY "$WINE_BIN" wineboot --init || true
fi
WINESERVER_BIN="$(dirname "$WINE_BIN")/wineserver"
# Bounded wait: a leftover process (e.g. a mono-installer dialog from a
# timed-out wineboot) would otherwise keep the server alive forever.
if [ -x "$WINESERVER_BIN" ]; then
    timeout 60 "$WINESERVER_BIN" -w || true
else
    timeout 60 "$WINE_BIN" wineserver -w || true
fi

SYSTEM32="$PREFIX_DIR/drive_c/windows/system32"
mkdir -p "$SYSTEM32"
cp "$DM_STUB" "$SYSTEM32/directmanipulation.dll"
echo "Installed DirectManipulation stub -> $SYSTEM32/directmanipulation.dll"

# Vietnamese glyph coverage: Wine's bundled tahoma.ttf (the font GPUI
# falls back to for UI text) lacks the horn letters U+01B0/U+01B1 and
# U+1EED/U+1ED9/U+1EDF, so Vietnamese text renders with boxed glyphs.
# Substitute Tahoma with DejaVu Sans, which covers them, and copy the
# Debian DejaVu/Noto fonts into the prefix when available.
FONTS_DIR="$PREFIX_DIR/drive_c/windows/Fonts"
mkdir -p "$FONTS_DIR"
for f in /usr/share/fonts/truetype/dejavu/DejaVuSans.ttf \
         /usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf \
         /usr/share/fonts/truetype/noto/NotoSans-Regular.ttf \
         /usr/share/fonts/truetype/noto/NotoSans-Bold.ttf; do
    if [ -f "$f" ]; then
        cp "$f" "$FONTS_DIR/"
    fi
done
timeout 120 "$WINE_BIN" reg add \
    "HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\FontSubstitutes" \
    /v Tahoma /d "DejaVu Sans" /f \
    || echo "WARNING: could not set Tahoma font substitution" >&2

if [ -f "$SYSTEM32/icuuc.dll" ]; then
    echo "icuuc.dll present in prefix (built with ICU support)"
else
    echo "WARNING: icuuc.dll missing in prefix; GPUI binaries need it." >&2
    echo "Either rebuild with libicu-dev installed, or copy icu*.dll from" >&2
    echo "another Wine build's system32 into $SYSTEM32." >&2
fi

echo "Prefix ready: $PREFIX_DIR"
echo "Run example with:"
echo "  WINEPREFIX=$PREFIX_DIR $WINE_BIN /path/to/gpui-spike.exe"
