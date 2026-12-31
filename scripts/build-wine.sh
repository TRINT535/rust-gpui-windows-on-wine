#!/bin/bash
# Build Wine from pinned sources: WineHQ release (Wine-Staging is opt-in
# and NOT part of the tested build), then apply the patch series from
# patches/ (captured, hand-merged) and package the result.
#
# Intended to run inside the Containerfile image with this repository
# mounted at /work/rust-gpui-windows-on-wine (see Containerfile header).
#
# Environment overrides:
#   WINE_VERSION            WineHQ release to build (default: 11.22)
#   GPUI_PATCH_MODE         captured | soda | none (default: captured)
#                             captured: apply patches/wine-11.22-gpui.patch,
#                               the hand-merged series captured against the
#                               pristine upstream tarball (see patches/README.md)
#                             soda:     fetch the giang17 layers by pinned
#                               commit and apply them (upstream application
#                               rejects; manual merges not included)
#                             none:     apply nothing (incremental rebuild of
#                               an already-patched tree)
#   GPUI_APPLY_STAGING      also apply Wine-Staging (default: 0 = off)
#                           The published build is upstream-only; Staging
#                           was verified NOT to be in the tested tree.
#                           Enabling it is an experiment: the captured
#                           patch may reject against a Staging tree.
#   GPUI_ARCHS              architectures to build (default: x86_64)
#                           One arch per package: in a dual-arch build
#                           upstream Wine only compiles the Wayland
#                           driver's unixlib for i386, leaving x86_64
#                           without a Wayland driver.
#   GPUI_PATCH_LAYERS       soda mode only: layer numbers, in order
#                           (default: "0003 0002 0004 0005 0006";
#                            add 0001 for the optional Direct2D layer)
#   GPUI_ENABLE_TESTS       build Wine's test programs too (default: 0 =
#                           --disable-tests, as in the release build)
#   JOBS                    parallel make jobs (default: 3)
#   MIN_FREE_GB             abort if free disk drops below this (default: 3)
set -euo pipefail

WINE_VERSION="${WINE_VERSION:-11.22}"
PATCH_MODE="${GPUI_PATCH_MODE:-captured}"
APPLY_STAGING="${GPUI_APPLY_STAGING:-0}"
ARCHS="${GPUI_ARCHS:-x86_64}"
if [ "${GPUI_ENABLE_TESTS:-0}" = "1" ]; then
    TESTS_FLAG=""
else
    TESTS_FLAG="--disable-tests"
fi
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
if [ "$APPLY_STAGING" = "1" ]; then
    if [ ! -f "$STAGING_TARBALL" ]; then
        curl -fL -o "$STAGING_TARBALL" "$STAGING_URL"
    fi
    sha256sum "$STAGING_TARBALL" >> "$OUT_DIR/SHA256SUMS.sources"
fi

if [ ! -d "$SRC_DIR" ]; then
    tar -xf "$TARBALL" -C "$WORK_DIR"
    mv "$WORK_DIR/wine-${WINE_VERSION}" "$SRC_DIR"
fi
check_disk

# --- Wine-Staging patchset (opt-in; the tested build is upstream-only) -----
if [ "$APPLY_STAGING" = "1" ]; then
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
fi

# --- patch series ------------------------------------------------------------
PATCH_REF="none"
CAPTURED_PATCH_SHA256="none"
CAPTURED_PATCH="$REPO_ROOT/patches/wine-${WINE_VERSION}-gpui.patch"
case "$PATCH_MODE" in
    captured)
        if [ ! -f "$CAPTURED_PATCH" ]; then
            echo "ERROR: captured patch not found: $CAPTURED_PATCH" >&2
            exit 1
        fi
        CAPTURED_PATCH_SHA256="$(sha256sum "$CAPTURED_PATCH" | awk '{print $1}')"
        PATCH_REF="captured:patches/wine-${WINE_VERSION}-gpui.patch"
        # Cache restore (CI) may bring back an already-patched tree:
        # detect via marker file and skip re-applying (every hunk would
        # reject). The marker records the patch digest it was made with.
        PATCH_MARKER="$SRC_DIR/.gpui-patch-applied"
        if [ -f "$PATCH_MARKER" ] && [ "$(cat "$PATCH_MARKER")" = "$CAPTURED_PATCH_SHA256" ]; then
            echo "== Captured patch already applied (marker matches sha256 $CAPTURED_PATCH_SHA256), skipping"
        else
            echo "== Applying captured patch series (sha256 $CAPTURED_PATCH_SHA256)"
            patch -d "$SRC_DIR" -p1 < "$CAPTURED_PATCH"
            echo "$CAPTURED_PATCH_SHA256" > "$PATCH_MARKER"
        fi
        check_disk
        ;;
    soda)
        # Original giang17 layers, fetched by pinned commit (never vendored).
        # NOTE: these reject against 11.22 in places; the tested tree needs
        # the hand merges that only the captured series contains.
        if [ ! -d "$PATCHES_DIR/.git" ]; then
            git clone --filter=blob:none "$SODA_REPO" "$PATCHES_DIR"
            git -C "$PATCHES_DIR" checkout "$SODA_COMMIT"
        fi
        PATCH_REF="soda:$PATCH_LAYERS"
        for layer in $PATCH_LAYERS; do
            patch_file="$(ls "$PATCHES_DIR"/patches/${layer}-*.mypatch)"
            echo "== Applying ${patch_file}"
            patch -d "$SRC_DIR" -p1 < "$patch_file"
            check_disk
        done
        ;;
    none)
        # Incremental rebuild: nothing is applied in this run, but the
        # resulting tree still contains a patch series from an earlier
        # run. Record the captured series if present so BUILDINFO
        # describes the tree contents, not just this invocation.
        echo "== GPUI_PATCH_MODE=none: keeping the existing tree as-is"
        PATCH_REF="none-incremental-existing-tree"
        if [ -f "$CAPTURED_PATCH" ]; then
            CAPTURED_PATCH_SHA256="$(sha256sum "$CAPTURED_PATCH" | awk '{print $1}')"
        fi
        ;;
    *)
        echo "ERROR: unknown GPUI_PATCH_MODE='$PATCH_MODE' (captured|soda|none)" >&2
        exit 1
        ;;
esac

# --- configure + build -------------------------------------------------------
cd "$SRC_DIR"
if command -v autoreconf >/dev/null 2>&1; then
    autoreconf -f
fi
CFLAGS="-O2 -msse3" ./configure \
    --enable-archs="$ARCHS" \
    $TESTS_FLAG \
    --without-vkd3d \
    ${EXTRA_CONFIGURE_FLAGS:-}

make -j"$JOBS"
check_disk
rm -rf "$STAGING_DIR"
make install DESTDIR="$STAGING_DIR"

# --- package -----------------------------------------------------------------
PACKAGE="wine-${WINE_VERSION}-gpui-${ARCHS}.tar.xz"
tar -cJf "$OUT_DIR/$PACKAGE" -C "$STAGING_DIR" .
(
    cd "$OUT_DIR"
    sha256sum "$PACKAGE" > SHA256SUMS
    {
        echo "wine_version=$WINE_VERSION"
        if [ "$APPLY_STAGING" = "1" ]; then
            echo "staging=applied (tag v$WINE_VERSION)"
        else
            echo "staging=not-applied"
        fi
        echo "patch_mode=$PATCH_MODE"
        echo "patch_ref=$PATCH_REF"
        echo "captured_patch_sha256=$CAPTURED_PATCH_SHA256"
        echo "soda_commit=$SODA_COMMIT"
        echo "configure_flags=--enable-archs=$ARCHS ${TESTS_FLAG:-tests-enabled} --without-vkd3d"
        echo "cflags=-O2 -msse3"
        echo "built_at=$(date -u +%Y-%m-%dT%H:%M:%SZ)"
    } > BUILDINFO.txt
)
echo "Built: $OUT_DIR/$PACKAGE"
