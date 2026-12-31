# Build environment for scripts/build-wine.sh (Debian trixie, rootless-friendly).
# Build with podman/docker, run with the repository's parent directory mounted
# at /work so sources and outputs stay visible (and deletable) on the host:
#
#   podman build -t rust-gpui-wine-builder -f Containerfile .
#   podman run --rm -v "$PWD/..":/work -w /work/rust-gpui-windows-on-wine \
#       rust-gpui-wine-builder bash scripts/build-wine.sh
FROM debian:trixie-slim

RUN dpkg --add-architecture i386 \
 && apt-get update \
 && apt-get install -y --no-install-recommends \
        build-essential gcc-multilib flex bison pkg-config autoconf python3 perl \
        git ca-certificates curl xz-utils patch \
        libfreetype-dev libfontconfig1-dev zlib1g-dev libgnutls28-dev \
        libxml2-dev libxslt1-dev libicu-dev libzstd-dev \
        libx11-dev libxext-dev libxkbfile-dev libxcomposite-dev \
        libxcursor-dev libxrandr-dev libxrender-dev libxinerama-dev \
        libxxf86vm-dev libgl1-mesa-dev \
        libwayland-dev libxkbcommon-dev libxkbregistry-dev \
        libegl1-mesa-dev linux-libc-dev \
        xvfb \
        gcc-mingw-w64-x86-64 binutils-mingw-w64-x86-64 \
        gcc-mingw-w64-i686 binutils-mingw-w64-i686 \
        libc6-dev-i386 \
        libx11-dev:i386 libxext-dev:i386 libxkbfile-dev:i386 \
        libxcomposite-dev:i386 libxcursor-dev:i386 libxrandr-dev:i386 \
        libxrender-dev:i386 libxinerama-dev:i386 libxxf86vm-dev:i386 \
        libgl1-mesa-dev:i386 libfreetype-dev:i386 libfontconfig1-dev:i386 \
        zlib1g-dev:i386 libgnutls28-dev:i386 libxml2-dev:i386 \
        libxslt1-dev:i386 libzstd-dev:i386 \
        libwayland-dev:i386 libxkbcommon-dev:i386 libxkbregistry-dev:i386 \
        libegl1-mesa-dev:i386 \
 && rm -rf /var/lib/apt/lists/*

WORKDIR /work
