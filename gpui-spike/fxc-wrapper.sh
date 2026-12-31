#!/bin/bash
# fxc.exe stand-in for build scripts: GPUI passes absolute Linux paths, while
# the helper running under Wine needs Windows paths (Z:\...). This script
# converts path arguments (the value after /Fo and the .hlsl file) and then
# invokes the helper through Wine.
set -u

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
WINE_HOME="$SCRIPT_DIR/../../../winePortable"
export WINEPREFIX="${WINEPREFIX:-$WINE_HOME/prefix}"
WINE="${WINE_BIN:-$WINE_HOME/wine-11.22-staging-amd64-wow64/bin/wine}"
WINEPATH="${WINEPATH_BIN:-$WINE_HOME/wine-11.22-staging-amd64-wow64/bin/winepath}"
HELPER="${FXC_HELPER:-$HOME/.local/gpui-spike/artifacts/fxc-helper.exe}"
export WINEDEBUG="${WINEDEBUG:--all}"

args=()
prev=""
for a in "$@"; do
    if [ "$prev" = "/Fo" ] || case "$a" in *.hlsl|*.HLSL) true;; *) false;; esac; then
        args+=("$("$WINEPATH" -w "$a")")
    else
        args+=("$a")
    fi
    prev="$a"
done

exec "$WINE" "$HELPER" "${args[@]}"
