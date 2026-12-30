#!/bin/bash
# Build Wine from pinned sources: WineHQ release + Wine-Staging, then apply
# the giang17 patch layers (fetched by pinned commit) and package the result.
#
# Intended to run inside the Containerfile image with this repository
# mounted at /work/rust-gpui-windows-on-wine (see Containerfile header).
#
# Environment overrides:
#   WINE_VERSION            WineHQ release to build (default: 11.22)
#   GPUI_PATCH_LAYERS       patch numbers to apply, in order
#                           (default: "0003 0002 0004 0005 0006";
#                            add 0001 for the optional Direct2D layer)
#   JOBS                    parallel make jobs (default: 3)
#   MIN_FREE_GB             abort if free disk drops below this (default: 3)
set -euo pipefail

WINE_VERSION="${WINE_VERSION:-11.22}"
PATCH_LAYERS="${GPUI_PATCH_LAYERS-0003 0002 0004 0005 0006}"
JOBS="${JOBS:-3}"
MIN_FREE_GB="${MIN_FREE_GB:-3}"

# Pinned upstream revisions (see NOTICE.md for provenance).
SODA_REPO="https://github.com/HeapHeapHooray/soda-d2d1.git"
SODA_COMMIT="2076b8b1396baf1a6c2499f4ca02113adf2a50ab"
WINE_MAJOR="${WINE_VERSION%%.*}"
WINE_URL="https://dl.winehq.org/wine/source/${WINE_MAJOR}.x/wine-${WINE_VERSION}.tar.xz"
STAGING_URL="https://github.com/wine-staging/wine-staging/archive/refs/tags/v${WINE_VERSION}.tar.gz"

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
WORK_DIR="$REPO_ROOT/out/build"
SRC_DIR="$WORK_DIR/wine-src"
OUT_DIR="$REPO_ROOT/out"
STAGING_DIR="$OUT_DIR/staging"
PATCHES_DIR="$WORK_DIR/soda-patches"

check_disk() {
    local free_kb
    free_kb="$(df -Pk "$WORK_DIR" 2>/dev/null | awk 'NR==2 {print $4}')"
    if [ -n "$free_kb" ] && [ "$free_kb" -lt $((MIN_FREE_GB * 1024 * 1024)) ]; then
        echo "ERROR: free disk below ${MIN_FREE_GB} GB, aborting" >&2
        exit 1
    fi
}

mkdir -p "$WORK_DIR" "$OUT_DIR"
check_disk

# --- sources ---------------------------------------------------------------
TARBALL="$WORK_DIR/wine-${WINE_VERSION}.tar.xz"
if [ ! -f "$TARBALL" ]; then
    curl -fL -o "$TARBALL" "$WINE_URL"
fi
sha256sum "$TARBALL" >> "$OUT_DIR/SHA256SUMS.sources"

STAGING_TARBALL="$WORK_DIR/wine-staging-v${WINE_VERSION}.tar.gz"
if [ ! -f "$STAGING_TARBALL" ]; then
    curl -fL -o "$STAGING_TARBALL" "$STAGING_URL"
fi
sha256sum "$STAGING_TARBALL" >> "$OUT_DIR/SHA256SUMS.sources"

if [ ! -d "$SRC_DIR" ]; then
    tar -xf "$TARBALL" -C "$WORK_DIR"
    mv "$WORK_DIR/wine-${WINE_VERSION}" "$SRC_DIR"
fi
check_disk

# --- Wine-Staging patchset ---------------------------------------------------
if [ ! -d "$WORK_DIR/wine-staging-${WINE_VERSION}" ]; then
    tar -xzf "$STAGING_TARBALL" -C "$WORK_DIR"
fi
if [ ! -f "$SRC_DIR/.staging-applied" ]; then
    (
        cd "$SRC_DIR"
        python3 "$WORK_DIR/wine-staging-${WINE_VERSION}/staging/patchinstall.py" --all
    )
    touch "$SRC_DIR/.staging-applied"
fi

# --- giang17 patch layers (fetched by pinned commit, never vendored) -------
if [ ! -d "$PATCHES_DIR/.git" ]; then
    git clone --filter=blob:none "$SODA_REPO" "$PATCHES_DIR"
    git -C "$PATCHES_DIR" checkout "$SODA_COMMIT"
fi
for layer in $PATCH_LAYERS; do
    patch_file="$(ls "$PATCHES_DIR"/patches/${layer}-*.mypatch)"
    echo "== Applying ${patch_file}"
    patch -d "$SRC_DIR" -p1 < "$patch_file"
    check_disk
done

# --- configure + build (x86_64 only) -----------------------------------------
cd "$SRC_DIR"
if command -v autoreconf >/dev/null 2>&1; then
    autoreconf -f
fi
CFLAGS="-O2 -march=x86-64 -msse3" ./configure \
    --enable-archs=x86_64 \
    --disable-tests \
    --without-vkd3d \
    --without-wayland \
    ${EXTRA_CONFIGURE_FLAGS:-}

make -j"$JOBS"
check_disk
rm -rf "$STAGING_DIR"
make install DESTDIR="$STAGING_DIR"

# --- package -----------------------------------------------------------------
PACKAGE="wine-${WINE_VERSION}-gpui-x86_64.tar.xz"
tar -cJf "$OUT_DIR/$PACKAGE" -C "$STAGING_DIR" .
(
    cd "$OUT_DIR"
    sha256sum "$PACKAGE" > SHA256SUMS
    {
        echo "wine_version=$WINE_VERSION"
        echo "staging_tag=v$WINE_VERSION"
        echo "patch_layers=${GPUI_PATCH_LAYERS_APPLIED:-$PATCH_LAYERS}"
        echo "soda_commit=$SODA_COMMIT"
        echo "configure_flags=--enable-archs=x86_64 --disable-tests --without-vkd3d --without-wayland"
        echo "cflags=-O2 -march=x86-64 -msse3"
        echo "built_at=$(date -u +%Y-%m-%dT%H:%M:%SZ)"
    } > BUILDINFO.txt
)
echo "Built: $OUT_DIR/$PACKAGE"
