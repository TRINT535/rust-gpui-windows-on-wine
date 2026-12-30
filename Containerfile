# Build environment for scripts/build-wine.sh (Debian trixie, rootless-friendly).
# Build with podman/docker, run with the repository's parent directory mounted
# at /work so sources and outputs stay visible (and deletable) on the host:
#
#   podman build -t rust-gpui-wine-builder -f Containerfile .
#   podman run --rm -v "$PWD/..":/work -w /work/rust-gpui-windows-on-wine \
#       rust-gpui-wine-builder bash scripts/build-wine.sh
FROM debian:trixie-slim

RUN apt-get update \
 && apt-get install -y --no-install-recommends \
        build-essential flex bison pkg-config autoconf python3 perl \
        git ca-certificates curl xz-utils patch \
        libfreetype-dev libfontconfig1-dev zlib1g-dev libgnutls28-dev \
        libxml2-dev libxslt1-dev libicu-dev libzstd-dev \
        libx11-dev libxext-dev libxkbfile-dev libxcomposite-dev \
        libxcursor-dev libxrandr-dev libxrender-dev libxinerama-dev \
        libxxf86vm-dev libgl1-mesa-dev \
        libwayland-dev libxkbcommon-dev libxkbregistry-dev \
        libegl1-mesa-dev linux-libc-dev \
        gcc-mingw-w64-x86-64 binutils-mingw-w64-x86-64 \
 && rm -rf /var/lib/apt/lists/*

WORKDIR /work
