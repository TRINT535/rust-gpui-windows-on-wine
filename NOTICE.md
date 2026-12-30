# Attribution and upstream sources

This repository contains original glue code (the `dm-stub`, `clip-test`,
`fxc-helper` crates and the GPUI example). Everything below is somebody
else's work that this project builds on, tests against, or references from
its build scripts. Each entry lists the exact pinned revision used during
the investigation so the build remains reproducible.

## Patch series that makes GPUI work under Wine

### giang17/wine — branch `d2d1-dcomp-11.0` @ `aa0abd18c084b2a0e78c70a8ba30389f49051a01`

- URL: https://github.com/giang17/wine (branch `d2d1-dcomp-11.0`)
- Author: Giang Nguyen (with occasional contributions from others)
- Role: the original patch series implementing Direct2D 1.3 effects,
  DirectComposition (`dcomp.dll`), `IDWriteFontSet::GetMatchingFonts`,
  DXGI composition swapchains, wined3d composition presenting, and
  win32u/winex11 windowing fixes. Written for JUCE 8 / VST plugin GUIs
  that rendered black under stock Wine.
- Licence: part of the Wine codebase — LGPL-2.1-or-later applies to the
  patched Wine build produced from these patches (see the Wine licence
  notes below).

### HeapHeapHooray/soda-d2d1 @ `2076b8b1396baf1a6c2499f4ca02113adf2a50ab`

- URL: https://github.com/HeapHeapHooray/soda-d2d1
- Role: rebased/squashed port of the giang17 series onto the Valve
  bleeding-edge Wine tree, packaged as a Bottles "Soda" runner. This is
  the runner on which GPUI was first verified to work end-to-end.
- Note: **we do not redistribute their binary.** We compile Wine
  ourselves: `scripts/build-wine.sh` can fetch the patch files from
  this pinned commit at build time (`GPUI_PATCH_MODE=soda`), and the
  default build instead applies `patches/wine-11.22-gpui.patch`, the
  hand-merged series derived from these layers against WineHQ 11.22
  (see `patches/README.md`). Audit notes on this repository are
  summarised in `docs/FINDINGS.md`.

### mklnln/wine-d2d1-dcomp

- URL: https://github.com/mklnln/wine-d2d1-dcomp
- Role: first packaging of the giang17 series as a standalone Wine 11.0
  build (Arch-oriented PKGBUILDs, manually uploaded release tarball).
  Referenced for provenance comparison only.

## Wine bases and build systems

### WineHQ — wine 11.22 (build base); Wine-Staging v11.22 (opt-in experiment)

- URLs: https://dl.winehq.org/wine/source/11.x/wine-11.22.tar.xz ,
  https://github.com/wine-staging/wine-staging (tag `v11.22`)
- Role: the tested self-build targets pristine upstream 11.22.
  Wine-Staging was initially claimed (and a marker file created) but
  verification showed the Staging patchset was never effectively
  applied to the tested tree; `scripts/build-wine.sh` therefore
  defaults to `GPUI_APPLY_STAGING=0` (see `docs/FINDINGS.md`,
  "Correction: the base is upstream-only"). Wine itself is
  LGPL-2.1-or-later; see `COPYING.LIB` in the Wine sources, which we
  ship alongside any built tarball we publish.

### ValveSoftware/wine — tag `experimental-wine-bleeding-edge-11.0-406792-20260730-p6ed41e-w6eabc7-d6227b6-v651f17` (commit `6eabc775098aad00a293cb39772233560ea39d14`)

- URL: https://github.com/ValveSoftware/wine
- Role: the Wine base used by the soda-d2d1 runner and by Proton.
  Inspected to confirm which DirectWrite/DComp/DirectManipulation pieces
  are still stubs upstream (see FINDINGS).

### Frogging-Family/wine-tkg-git @ `6e1c41342a249e02b28b…` and bottlesdevs/build-tools @ `fcba104217…`

- URLs: https://github.com/Frogging-Family/wine-tkg-git ,
  https://github.com/bottlesdevs/build-tools
- Role: reference build system and Soda recipe configuration used by the
  runner we audited; our container build follows the same configure
  choices without depending on their scripts at runtime.

### Kron4ek/Wine-Builds

- URL: https://github.com/Kron4ek/Wine-Builds
- Role: source of the stock Wine Staging 11.22 build used as the
  "unpatched" baseline for all comparisons (their build scripts were
  audited; the copy on our test machine was verified byte-identical to
  the official release asset).

## Framework and libraries

### zed-industries/gpui and gpui_platform, version =0.3.0

- URL: https://github.com/zed-industries/gpui (Apache-2.0)
- Role: the UI framework under test. Includes the official
  `GPUI_DISABLE_DIRECT_COMPOSITION` escape hatch we rely on during
  intermediate build stages.

### doitsujin/dxvk

- URL: https://github.com/doitsujin/dxvk (zlib licence)
- Role: evaluated during the investigation (installed into a test prefix,
  then removed). Not used by the final configuration and not bundled.

## Test environment notes

- Fonts used during testing were Wine's bundled metric-compatible fonts
  and DejaVu (public-domain style licensing, shipped with Debian). No
  Microsoft core fonts are redistributed anywhere in this project.
- The DirectManipulation stub in `dm-stub/` is original code written for
  this repository, implementing the small set of COM interfaces GPUI
  calls, as no-ops.
