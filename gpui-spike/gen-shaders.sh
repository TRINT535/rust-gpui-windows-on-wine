#!/bin/bash
# Generate the 16 .cso files for gpui_renderer_d3d11 0.3.0 via fxc-wrapper
# (Wine + d3dcompiler), with the exact stage/entry/profile names GPUI's
# build.rs expects.
# Usage: bash gen-shaders.sh <output-dir> [optimisation: O3|Od]
set -eu

OUT="${1:?missing output directory}"
OPT="${2:-O3}"
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
HLSL="$(echo "$HOME"/.cargo/registry/src/index.crates.io-*/gpui_renderer_d3d11-0.3.0/src/shaders.hlsl)"

mkdir -p "$OUT"
for module in quad opaque_quad shadow path_tile underline monochrome_sprite subpixel_sprite polychrome_sprite; do
    for stage in "vertex vs" "fragment ps"; do
        set -- $stage
        entry="${module}_$1"
        profile="$2_4_1"
        out="$OUT/${module}_$2.cso"
        echo "== $entry ($profile) -> $out"
        "$SCRIPT_DIR/fxc-wrapper.sh" /nologo /T "$profile" /E "$entry" /Fo "$out" "/$OPT" "$HLSL"
    done
done
echo "Done: $(ls "$OUT"/*.cso | wc -l) .cso files in $OUT"
