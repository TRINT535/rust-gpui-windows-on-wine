# rust-gpui-windows-on-wine

Running a Windows GPUI application under Wine on Debian — what blocks it,
what fixes it, and a reproducible way to build a Wine that can do it.

This is a community experiment report and toolkit. It is **not affiliated
with** Zed Industries (GPUI), WineHQ, Valve, or the authors of the patches
listed in [NOTICE.md](NOTICE.md).

**Languages:** [English](#tl-dr) · [Tiếng Việt](#tiếng-việt)

## TL;DR

- A GPUI 0.3.0 Windows window **renders, accepts mouse/keyboard input and
  opens native dialogs under Wine** — but only on a Wine build that has three
  missing pieces implemented (see [docs/FINDINGS.md](docs/FINDINGS.md)):
  DirectComposition, `IDWriteFontSet::GetMatchingFonts`, and a
  DirectManipulation implementation GPUI can initialise (a no-op stub
  suffices for GPUI 0.3.0; touchpad gestures remain unsupported).
- Stock Wine (WineHQ + Staging, e.g. Kron4ek builds) and stock Valve/Proton
  Wine fail at renderer/font initialisation. Verified by running and by
  reading the sources.
- The patch series by giang17 (created for JUCE 8 plugin GUIs) implements
  exactly those pieces. This repository ports it to pristine WineHQ 11.22
  as a captured patch series (`patches/wine-11.22-gpui.patch`), built from
  pinned sources and tested after every layer.
- This repository contains our own glue code (a DirectManipulation stub DLL,
  a clipboard probe, an `fxc` shim) and build recipes. It does **not**
  redistribute anyone else's Wine binaries.

## Trying the example

On a machine with a display:

```bash
# Native Linux build of the example
cargo run --manifest-path gpui-spike/Cargo.toml

# Windows build cross-compiled from Linux requires cargo-xwin and the
# shader directory produced by gpui-spike/gen-shaders.sh; see FINDINGS.md.
```

To run the Windows build under Wine, use a Wine with the patches applied
(see `scripts/build-wine.sh`), install `dm-stub` into the prefix with
`scripts/setup-prefix.sh`, then launch the executable. On a Wayland
session the build's Wayland driver is used when `DISPLAY` is unset —
no virtual desktop needed:

```bash
env -u DISPLAY WINEPREFIX=<prefix> \
  WINEDLLOVERRIDES="directmanipulation=n,mscoree,mshtml=" RUST_LOG=info \
  <wine-install>/usr/local/bin/wine <path-to-gpui-spike.exe>
```

With `DISPLAY` set, Wine falls back to the X11 driver instead.
`scripts/run-and-verify.sh` automates a headless launch plus screenshot
under Xvfb.

## Status

| Piece | State |
|---|---|
| GPUI example on Linux (native) | Works (verified 2026-12-29) |
| GPUI Windows cross-build from Linux | Works, incl. release via precompiled shaders (`GPUI_SHADERS_DIR`) |
| Windows shaders (`fxc-helper/`) | Generated via Wine's d3dcompiler shim; **not verified on real Windows** — use a real `fxc.exe` (e.g. a Windows CI runner) for shipped releases |
| GPUI on stock Wine (Kron4ek Staging 11.22) | Fails: DirectComposition / DirectManipulation / `GetMatchingFonts` stubs |
| GPUI on patched Wine (soda-d2d1 reference runner) | Works for window/text/mouse/scroll/dialogs; see matrix in FINDINGS |
| Self-built Wine from pinned sources | Works: upstream WineHQ 11.22 + the captured giang17 series (`patches/`), including the Wayland driver — GPUI runs directly on a Wayland session with no virtual desktop. Vietnamese glyphs need the `Tahoma = DejaVu Sans` substitution from `setup-prefix.sh`; Vietnamese IME still drops characters (see FINDINGS) |
| Vietnamese IME (UniKey) under Wine | Fails (characters dropped) — Wine IME limitation |
| Clipboard with apps outside Wine | Fails both directions on the soda runner; on the self-built Wine both directions work in isolation tests (see FINDINGS) |

Known provisional pieces and validation limits are listed in
[docs/FINDINGS.md](docs/FINDINGS.md).

## Repository layout

```
Containerfile          build environment (Debian trixie + Wine build deps)
scripts/
  build-wine.sh        build Wine from pinned sources inside the container
  setup-prefix.sh      init a prefix, install the DirectManipulation stub
  run-and-verify.sh    launch the example on Xvfb and capture a screenshot
patches/               captured patch series vs pristine WineHQ 11.22
                       (hand-merged giang17 layers; see patches/README.md)
dm-stub/               no-op directmanipulation.dll (Rust cdylib)
clip-test/             minimal Win32 clipboard probe (NULL vs HWND variants)
fxc-helper/            fxc.exe replacement running under Wine (D3DCompileFromFile)
gpui-spike/            minimal GPUI app used as the verification fixture
winprobe/              diagnostic snapshot of top-level window state
                       (visibility / iconic / placement / cloak)
docs/FINDINGS.md       full findings: blockers, dead ends, test matrix
NOTICE.md              attribution for every upstream project we rely on
```

## Licence

Code written for this repository is Apache-2.0 (see [LICENSE](LICENSE)).
Upstream components retain their own licences; see [NOTICE.md](NOTICE.md)
for the full attribution list, including the LGPL obligations that apply
when redistributing built Wine binaries.

## Tiếng Việt

Repo này ghi lại toàn bộ quá trình chạy một ứng dụng GPUI bản Windows dưới
Wine trên Debian: vì sao Wine gốc không chạy được (ba API còn thiếu:
DirectComposition, DirectManipulation, `GetMatchingFonts` của DirectWrite),
cách vá từng lớp, và cách tự build Wine từ nguồn đã pin để kiểm chứng.

Kết quả chính:

- GPUI trên Linux native chạy tốt (build, cửa sổ Wayland/X11, tương tác).
- Cross-build sang Windows từ Linux làm được cả bản release, nhờ cơ chế
  `GPUI_SHADERS_DIR` của chính GPUI (shader `.cso` sinh bằng Wine d3dcompiler
  qua shim `fxc` tự viết trong repo này) — lưu ý các shader này **chưa được
  kiểm chứng trên Windows thật**.
- Dưới Wine đã vá (patch series của giang17, vốn làm cho plugin JUCE), cửa sổ
  GPUI hiển thị, gõ phím, cuộn chuột, hộp thoại chọn file đều hoạt động;
  bản build kèm Wayland driver nên chạy trực tiếp trên phiên Wayland,
  không cần Virtual Desktop.
- Giới hạn còn lại: bộ gõ tiếng Việt UniKey mất ký tự dưới Wine; trên
  runner Soda clipboard không qua lại được với desktop Linux, còn trên
  bản tự build của repo này thì clipboard qua lại được cả hai chiều
  (kiểm chứng cô lập). Font tiếng Việt cần substitution
  `Tahoma = DejaVu Sans` (có sẵn trong `scripts/setup-prefix.sh`).

Repo này chỉ chứa code tự viết và công thức build từ nguồn đã pin (không
phân phối binary Wine của bất kỳ bên nào). Chi tiết xem `docs/FINDINGS.md`
(và bảng ghi công `NOTICE.md`).
