#!/bin/bash
# Create a fresh Wine prefix from a built tarball and install the
# DirectManipulation stub required by GPUI.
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
timeout 180 "$WINE_BIN" wineboot --init || true
"$WINE_BIN" wineserver -w || true

SYSTEM32="$PREFIX_DIR/drive_c/windows/system32"
mkdir -p "$SYSTEM32"
cp "$DM_STUB" "$SYSTEM32/directmanipulation.dll"
echo "Installed DirectManipulation stub -> $SYSTEM32/directmanipulation.dll"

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
