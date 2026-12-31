# Findings: running a Windows GPUI app under Wine (Debian trixie, 2026-12-29/30)

## Verdict in one paragraph

A GPUI 0.3.0 Windows executable renders, accepts mouse/keyboard input and
uses native dialogs under Wine — **only** on a Wine build where three
missing APIs are implemented: DirectComposition, DirectManipulation and
`IDWriteFontSet::GetMatchingFonts` (family-name overload). Stock Wine
(Kron4ek Staging 11.22 from WineHQ upstream) and stock Valve/Proton Wine
both lack all three. The patch series by giang17 (written for JUCE 8
plugin GUIs) implements them; the soda-d2d1 runner packages that series
on a Valve base and is the environment where the end-to-end success below
was recorded. Self-building that series onto current WineHQ,
testing after every patch layer, is this repository's main task.

## Environment

- Machine: i5-6300HQ (4 threads), 15 GiB RAM, Intel HD 530, Debian 13,
  Wayland desktop session, ~11 GB free disk at investigation time.
- GPUI: crates `gpui` + `gpui_platform` pinned `=0.3.0`.
- Example app: `gpui-spike/` (counter, text field, scrolling list,
  clipboard buttons, file dialog, second window).

## The three blockers, in the order they appear

### 1. DirectComposition (renderer creation)

GPUI's Windows renderer (`gpui_renderer_d3d11`) creates a composition
swapchain by default. Stock Wine has no usable `dcomp.dll`:
`DCompositionCreateDevice{,2,3}` return `E_NOTIMPL` (verified in
Valve's bleeding-edge tree, `dlls/dcomp/device.c`, and in WineHQ's).

GPUI ships an official escape hatch:
`GPUI_DISABLE_DIRECT_COMPOSITION=1` switches to `CreateSwapChainForHwnd`.
With the flag set on stock Wine the renderer gets further but still dies
at blocker 2/3. The patched runner implements DirectComposition, so the
final configuration needs no flag.

### 2. DirectManipulation (fatal, window creation)

`gpui_platform_windows` creates a `DirectManipulationHandler` while
building the window state and propagates failure with `?`
(`window.rs:162`, `"initializing Direct Manipulation"`). Wine's builtin
`directmanipulation.dll` returns `E_NOTIMPL` / `E_ACCESSDENIED` depending
on build. Workaround in this repo: `dm-stub/`, a no-op COM DLL
implementing exactly the manager/viewport/update-manager methods GPUI
calls. Placed in the prefix `system32`, it is loaded automatically;
removing it reproduces the failure immediately. Mouse/keyboard input does
not need DirectManipulation (it flows through the regular `WM_*` paths);
only touchpad gestures would.

### 3. DirectWrite font matching (panic)

GPUI resolves every font through `IDWriteFontSet::GetMatchingFonts`
(family-name overload), both for the primary font and for fallbacks
(`gpui_platform_windows/src/direct_write.rs`). In Wine this function is a
stub:

```c
static HRESULT WINAPI dwritefontset_GetMatchingFonts_(...) {
    FIXME(...);
    return E_NOTIMPL;
}
```

Verified in Valve's bleeding-edge tree (`dlls/dwrite/font.c`) and
empirically on Kron4ek Staging 11.22: GPUI panics with
`failed to resolve font '.SystemUIFont' or any of the fallbacks: …`
regardless of which fonts are installed in the prefix. This is the
decisive blocker; no configuration, font package or registry tweak in
stock Wine changes it.

Note the near-identical `IDWriteFontFamily::GetMatchingFonts` *is*
implemented in Wine — GPUI just never calls that overload.

## Dead ends that were tested and ruled out

- **Stock Wine (Kron4ek Staging 11.22)**: window is created (960×600
  default), renderer creation aborts (`WM_NCCREATE` abort in the Wine
  log, `GetDeviceRemovedReason` spin). The copy on the test machine was
  verified byte-identical to the official release asset (4,192 files),
  so this is not a corrupt download.
- **DXVK 3.2.1** (installed into the prefix, llvmpipe and Intel Vulkan):
  device creation succeeds (FL 11.1) but GPUI stops with
  `Creating DirectX renderer: Creating DirectX resources: 0x887A0004`
  (DXGI_ERROR_DEVICE_REMOVED). DXVK also logs two unknown-interface
  queries, one of which is `IID_ID3D12CommandQueue` — almost certainly
  Wine/DXVK-internal probing, not GPUI (GPUI 0.3 has no D3D12 path).
- **Proton / GE-Proton**: source audit of Valve's bleeding-edge Wine
  (the base of Proton 11 / GE-Proton11-20) shows the same three stubs;
  GE-Proton's patch directories contain no dwrite/dcomp/DirectManipulation
  fix. Stock Proton is therefore expected to fail identically at the
  font panic. (Not run empirically to save ~600 MB download.)

## What works: the patched runner

Runner used for the successful runs: `soda-d2d1-11.0-2` (HeapHeapHooray),
i.e. Valve bleeding-edge Wine 11.0 + wine-tkg `valve-exp-bleeding`
preset + giang17's six patches. An independent audit of that repository
found: the workflow genuinely builds the published tarball on GitHub
Actions, the asset digest matches, the patches touch only the advertised
subsystems (d2d1, dcomp, dwrite, dxgi/d3d11, wined3d, win32u/winex11),
and no network/exfiltration behaviour exists in the patches or workflow.
Caveats, recorded here deliberately:

- The runner is a personal, AI-assisted port (the author credits Kimi K3),
  published within ~28 hours of the repository's creation, with squashed
  patch files (per-commit history lost), unpinned actions/tooling in the
  workflow, no signing or attestation, and CI step logs not publicly
  inspectable.
- We therefore use it only as the *reference that the combination works*;
  the goal of this repository is a self-built equivalent from pinned
  sources (see `scripts/build-wine.sh` and the captured patch series in
  `patches/`).

Also required on that runner: `icuuc.dll`/`icuin.dll`/`icu.dll` copied
from a Kron4ek prefix (the soda build was compiled without ICU), plus our
`dm-stub` DLL (above). The runner's patched `GetMatchingFonts` resolves
Tahoma/Arial/DejaVu from the prefix font set; `.SystemUIFont` itself
still warns and GPUI falls back successfully.

## Component test matrix (GPUI example, patched runner)

Automated tests ran on Xvfb with `xdotool` input and `x11grab`
screenshots; manual tests ran on the real Wayland desktop.

| Component | Automated (Xvfb) | Manual (desktop) |
|---|---|---|
| Window, static text, hover, counter buttons | Pass | Pass |
| ASCII typing via `WM_CHAR` → `EntityInputHandler` | Pass (stats 14 chars/14 bytes) | — |
| Vietnamese precomposed glyphs via synthetic keys | Pass (32 chars/35 bytes, correct diacritics) | — |
| Vietnamese via real IME (ibus-unikey) | n/a | **Fail: many characters dropped** — Wine IME composition is weak; direct/backspace-based input methods untested |
| Backspace / Delete / Home / End | Pass | Pass |
| Arrow keys | Pass (cursor moves; deletes correct char) | Keys received; pipe moves 1 char (subtle). Clicking does not place the text cursor (stub in the example) and focus does not leave the text field on outside clicks (buttons are not focusable in the example) |
| Mouse-wheel scrolling list | Pass | Pass |
| Clipboard inside the app | Pass | Pass |
| Clipboard Wine ↔ desktop | Fail (see deep-dive) | Fail both directions |
| File dialog: open / select / cancel (Esc) | Pass all three | — |
| Second window | Created 320×200 but content black | Content appears only after move/click-titlebar/resize; both windows movable/resizable |
| Resize | No relayout via `xdotool windowsize` under Xvfb | Layout follows drag-resize (Xvfb artefact, no WM) |
| Clean shutdown via window close | n/a (killed by signal in automation) | Exit code 0 |

Example limitations at the time (not Wine/GPUI bugs): the text field had
no selection or horizontal scrolling (long text overflows),
click-to-position was stubbed, and buttons are not keyboard-focusable.
Selection, word jumps and click-to-position have since been implemented
in the synced spike and verified on the self-built Wine (matrix below);
horizontal scrolling is still absent.

## Clipboard deep-dive

In-app copy/paste works everywhere. Crossing the Wine boundary fails on
the patched runner in both directions, and isolation tests with the
standalone `clip-test/` program localise the causes:

| Test | Kron4ek stock | soda-d2d1 runner |
|---|---|---|
| Write `CF_UNICODETEXT` → read back with `xclip` (Xvfb) | **Pass** for both `OpenClipboard(NULL)` and `OpenClipboard(hwnd)` | **Fail for both variants** — Wine never claims the X11 CLIPBOARD selection |
| Set clipboard with `xclip` → read in Wine | Pass | Pass |
| GPUI Paste button after external set | n/a (GPUI cannot start) | Returns GPUI's own previously copied text (stale) |

Conclusions:

1. The outbound failure is a **regression specific to the patched
   runner** (its win32u/winex11 patch layer or a build without XFixes),
   not a GPUI property and not the `OpenClipboard(NULL)` pattern GPUI
   uses (both variants fail there, both work on stock Wine).
2. The inbound GPUI staleness is GPUI-side caching: GPUI refreshes its
   cached clipboard item on `WM_DRAWCLIPBOARD`, which Wine does not
   deliver for externally-originated changes. A direct reader without
   caching sees the new content fine. On real Windows the notification
   fires correctly, so this is a Wine-environment artefact.
3. The Wayland↔X11 bridge itself (Mutter/XWayland) was verified healthy
   in both directions with `wl-copy`/`xclip` markers; it is not involved
   in either failure above.

Practical guidance: do not contort application code for these cases.
Under Wine, exchange clipboard content with the outside world via files.

## GPUI cross-build shader story (for Windows release builds)

`gpui_renderer_d3d11`'s build script:

- On Windows: compiles `shaders.hlsl` with the SDK's `fxc.exe`
  (or `$GPUI_FXC_PATH`).
- Cross-building on Linux: `GPUI_FXC_PATH` is ignored (the compile code
  is `#[cfg(windows)]`). Release builds require `GPUI_SHADERS_DIR`
  pointing at prebuilt `.cso` files; debug cross-builds embed empty
  placeholders and cannot create a renderer at all.
- `fxc-helper/` + `fxc-wrapper.sh` + `gen-shaders.sh` generate those
  `.cso` files under Wine (16 shaders, ~10 s). The resulting blobs are
  accepted by Wine's d3dcompiler consumers; they have **not** been
  verified on real Windows. For shipped releases, generate shaders with
  a real `fxc.exe` (e.g. a Windows CI runner) instead.

## Self-built Wine (this repository, 2026-12-30)

Built inside a rootless Podman container (`Containerfile`,
`scripts/build-wine.sh`), x86_64-only, `--disable-tests --without-vkd3d
--without-wayland`, MinGW-w64 PE toolchain. Published artefact:
`wine-11.22-gpui-x86_64.tar.xz`, SHA-256
`f8c23de592ce8fb31b59ed37cec2e0359760ab1d61c670710978a87ad1499d1d`
(found in `out/SHA256SUMS` next to `BUILDINFO.txt` with the exact pins;
`staging=not-applied` — see the correction subsection below).

Porting was incremental, testing the GPUI example after every layer:

| Stage | Result |
|---|---|
| Base: WineHQ 11.22 (Wine-Staging was claimed via a `.staging-applied` marker but is verified **not** applied — see correction below) | Builds clean. GPUI fails exactly like Kron4ek stock (font panic at `text_system.rs:629`) — baseline equivalence confirmed |
| + 0003 (dwrite) | Applied cleanly. Fonts resolve; window renders with `GPUI_DISABLE_DIRECT_COMPOSITION=1` |
| + 0002 (DirectComposition) | Manual merge: `device.c` implementation spliced from the reject file (its main hunk no longer matches 11.22 stubs); `dcomp.idl` needed deduplication — upstream 11.22 already defines 15 of the interfaces the patch adds, byte-identical; only `IDCompositionDevice4/5`, `IDCompositionTexture`, `IDCompositionDynamicTexture` are genuinely new |
| + 0004 (dxgi/d3d11 composition) | Two hunks in `dlls/dxgi/swapchain.c` merged by hand. Upstream 11.22 already has a wined3d-level frame-latency waitable object, so the patch's dxgi-level event creation was *not* ported (present-side `SetEvent` kept, guarded) |
| + 0005 (wined3d present) | **Ported** (initially partial; the rejected hunks were ported in a follow-up pass: `texture_gl.c` blit-resolve rework, `adapter_gl.c` pixel-format cleanup, `context_gl.c` BO free-list recycling with cleanup sweep and retired-block bound, d3d11 fence wiring onto the existing `d3d11_fence_*` implementations). Deliberately skipped: `texture_vk.c` raw-blit optimisation (reverted to upstream; this build is `--without-vkd3d`, GL path) and one cosmetic TRACE-removal hunk. A duplicated `WINED3D_FORMAT_ATTR_UNSIGNED` define from the hand merges was also removed |
| + 0006 (win32u/winex11) | Applied with manual merges in `init.c` (dcomp-target offscreen skip, present guard), `bitblt.c` (black-flush suppression), `mouse.c` (null-hwnd release fallback; 11.22's refactored input helpers needed an explicit `INPUT` struct), `window.c` (focus-hint allowance, hand-merged: the Mutter `XSetInputFocus` reset line does not exist in 11.22 and was not reintroduced). `window.c` was temporarily reverted while diagnosing the Mutter mapping issue, then kept and re-merged by decision |

Verified on the self-built Wine (Xvfb automation + Wayland desktop):

- GPUI window renders with DirectComposition **enabled** (after GPUI's own
  device-invalidation recovery from the initial swapchain resize).
- Second window renders its content **immediately** (the soda runner showed
  black until move/resize).
- Clipboard works in **both directions** with the outside world: GPUI Copy
  publishes to the X11 selection, and external clipboard content pastes into
  GPUI (fresh process). The soda runner's outbound clipboard regression is
  **not** inherited by this build.
- Vietnamese glyph boxes — **root-caused**: Wine's bundled
  `tahoma.ttf` (the unit GPUI falls back to for UI text) lacks
  U+01B0/U+01B1, U+1EED, U+1ED9 and U+1EDF entirely (verified with
  `fc-query` charset parsing), while DejaVu Sans and Noto Sans cover
  them. Setting the prefix registry substitution
  `HKLM\...\FontSubstitutes "Tahoma"="DejaVu Sans"` (now done by
  `scripts/setup-prefix.sh`) renders all Vietnamese text correctly.
  Earlier suspicions of Wine-Staging dwrite interference were wrong:
  Staging is not in this build (see correction below).
- GPUI's clipboard cache-after-own-copy sequence (paste returning stale
  own-copy content on the soda runner) was retested end-to-end on this
  build: copy inside GPUI, change the X11 clipboard externally, then
  Paste reads the **new** external content. The soda staleness does not
  reproduce here.

Disk/timing notes from the build: peak free space dropped to ~3.4 GB
(build tree ≈ 2.3 GB + staging + tarball). The build tree is kept under
`out/` (git-ignored) for incremental patch work; delete it with
`rm -rf out/build` when only the tarball is needed.

### Correction: the base is upstream-only; captured patch series

Diffing the build tree against a pristine WineHQ 11.22 tarball shows
only **46 files** changed (8,087 insertions, 68 deletions) — exactly
the giang17 layers 0002–0006 as hand-merged, and **no Wine-Staging**:
the staging-added fonts (`fonts/arial.ttf`, …), `programs/winecfg/staging.c`,
the d3drm StarWars implementation and the Staging LICENSE exceptions
are all absent, although a `.staging-applied` marker file existed (the
in-container `patchinstall.py` run evidently applied none of the
Staging patches). Consequences:

- `BUILDINFO.txt` of earlier packages (`staging_tag=v11.22`) was
  inaccurate. The current package records `staging=not-applied`.
- Suspicions filed against "Staging" earlier (glyph fallback, Mutter
  mapping) are re-opened: neither can be a Staging interaction in this
  build. The Mutter mapping failure therefore belongs to the
  upstream + giang17 combination (the soda runner maps correctly on
  its Valve base).
- The full delta is now captured as `patches/wine-11.22-gpui.patch`
  (git diff against the pristine tarball, with provenance header).
  Verified: it applies cleanly to a fresh upstream extraction and
  reproduces all 46 build-tree files byte-for-byte (including the new
  `dlls/d3d11/fence.c`). The 0005 rejects
  have since been ported (see the layer table); `patches/rejected-0005/`
  keeps only the hand-merged 0006 `window.c` hunk 6 reject.
- `scripts/build-wine.sh` defaults to this captured series against
  upstream (`GPUI_PATCH_MODE=captured`); Wine-Staging is opt-in
  (`GPUI_APPLY_STAGING=1`, experimental, may reject), and the soda
  fetch mode remains for provenance. An incremental rebuild +
  repackaging after re-merging 0006 `window.c` produced a tarball
  whose PE DLLs and `winex11.so` all hash-match the staging install
  dir, and the GPUI example renders under Xvfb on it (smoke-tested).
- Follow-up fix (same day): giang17's swapchain flag values collide
  with upstream (`PREMULTIPLIED_ALPHA` = `FRAME_LATENCY_WAITABLE_OBJECT`
  = 0x00400000; `PREFER_GL_PRESENT` = `REPORT_OCCLUSION` = 0x00800000).
  The premultiplied collision made every `ResizeBuffers` on a
  composition swapchain fail, which GPUI handled as device loss —
  freezing the main window after any second window was created. The
  captured series now keeps giang17's values (the dcomp present paths
  depend on them) but normalises the dxgi resize check for
  premultiplied-alpha swapchains and preserves composition bits across
  resizes; the popup-mode wndproc also forwards `WM_PAINT` now. See
  the manual-test notes for the full story. A `winprobe/` diagnostic
  tool (top-level window visibility/iconic/placement/cloak snapshot)
  was added for this investigation.

### Provisional pieces (known shortcuts)

Parts of this build and its tooling are deliberate shortcuts taken to
keep moving during the investigation. They work for the tested GPUI
example; they are not all production-clean. Each entry states the risk
of leaving it and what a proper replacement would look like.

- **Swapchain flag-bit collisions kept.** giang17's
  `WINED3D_SWAPCHAIN_PREFER_GL_PRESENT` shares its bit with upstream
  `REPORT_OCCLUSION`, and `PREMULTIPLIED_ALPHA` shares with
  `FRAME_LATENCY_WAITABLE_OBJECT` (see above). Renumbering either broke
  popup-mode presentation in testing, so the values stay and dxgi
  compensates at the `ResizeBuffers` check. Risk: the bits are read
  cross-purpose by present paths that assume upstream semantics.
  Proper fix: re-port the popup present path so it does not rely on
  prefer-GL being set via the default flag mask, then renumber cleanly.
- **BO free-list recycling** (`context_gl.c`, ported from the 0005
  rejects) is validated only by GPUI-spike rendering over short
  sessions. A recycled buffer handed back with wrong fence/usage
  matching would corrupt frames under sustained load; no soak test has
  been run. Proper fix: a long-running render soak (e.g. an hour of
  animated GPUI frames) plus review against the patch's own warnings.
- **d3d11 fence wiring** (`Signal`/`Wait`/`CreateFence`/
  `OpenSharedFence`) is ported onto the existing `d3d11_fence_*`
  implementations but GPUI 0.3.0 does not call fences; validation is
  compile + GPUI still runs. Proper fix: a probe that actually
  exercises fence signal/wait completion ordering.
- **Popup-mode `WM_PAINT` forwarding** (dxgi factory) is validated
  against GPUI only. The popup subclass exists for JUCE plugin hosts
  (menus/tooltips); forwarding paint to the original proc could change
  behaviour there and has not been retested against a JUCE host.
- **`texture_vk.c` raw-blit optimisation skipped** and one cosmetic
  TRACE-removal hunk not ported. The build is `--without-vkd3d`, so the
  Vulkan path is inactive; revisit only if a Vulkan build is wanted.
- **Wine test suites run in CI (informational).** The `wine-tests` jobs
  build with tests enabled and run the dwrite/dxgi/d3d11 suites under
  Xvfb, each DLL in parallel in patched and pristine-11.22 variants.
  Baseline comparison: dwrite is byte-identical between variants (the
  same 3 `HitTestTextRange` failures — an upstream stub, not a 0003
  regression); d3d11 is clean in both. dxgi could not be compared yet:
  both legs died early from test-harness instability (explorer/Xvfb
  startup inside the container: `BadCursor` and "no driver could be
  loaded" on one leg, an execute-access page fault on the other)
  rather than reaching the suite body. Earlier single-job runs at
  1280x800 showed only environment failures in dxgi (refresh rate,
  window rects, screen-fit skips). dcomp has no test directory
  upstream. Logs are kept as `wine-tests-<dll>-<variant>` artifacts.
  The jobs do not gate yet: promoting them needs the dxgi harness
  startup hardened (server-ready wait) and the remaining environment
  noise triaged.
- **No i386 package.** A dual-arch build drops the x86_64 Wayland
  unixlib (upstream makedep only compiles it for i386), and a pure-i386
  build fails in winebuild's host import-lib rule for msvcr70
  (`-m64` against thiscall exports). Both were reproduced on GitHub
  Actions (runs 52955188225 / 52960134409); the release build therefore
  stays x86_64-only per-arch via `GPUI_ARCHS` until upstream fixes
  either path.
- **Build-environment shortcuts on the reference machine:** the
  builder image could not be rebuilt for the Wayland deps (disk
  space), so they were apt-installed into the container at build time
  instead — `Containerfile` is canonical, the local image is stale.
  Updated prefix DLLs are likewise copied into `system32` by hand
  after each rebuild (fresh prefixes from `setup-prefix.sh` do not
  need this). Proper fix: rebuild the image where disk allows and
  script the DLL sync.
- **`fxc-helper/` shaders are unverified on real Windows.** Cross-build
  release shaders are generated by a Wine-based `fxc` shim
  (`D3DCompileFromFile`); Wine's d3dcompiler accepts them, real Windows
  has never been tested. Shipped releases should generate shaders with
  a real `fxc.exe` (e.g. a Windows CI runner).
- **`dm-stub` is a no-op DirectManipulation.** GPUI works because it
  only calls manager/viewport/update-manager setup methods; touchpad
  gestures and DirectManipulation-driven scrolling do nothing under
  this Wine. Proper fix: a real DirectManipulation implementation
  (upstream Wine still stubs it).
- **Spike fixture shortcuts** (`gpui-spike/` is a test harness, not a
  sample app): `bounds_for_range` returns the whole element bounds
  (IME candidate placement is approximate); click-to-position assumes
  the spike's own 16px font and 8px padding; word jumps and cursor
  movement work per `char`, not per grapheme cluster; marked-text/IME
  composition is unimplemented (`marked_text_range` returns `None`),
  which compounds Wine's own IME weaknesses; the second window is
  created without `activate_window()` (a synchronous activate wedged
  creation inside a virtual desktop — the window shows unfocused
  instead); the stats line can overflow the window width.

### Manual test on the self-built Wine (Wayland desktop, virtual desktop)

Top-level windows do not map under Mutter from this shell-launched
context (GPUI stays Iconic/Unmapped), although the same build maps and
renders correctly under Xvfb/Xephyr and inside Wine's virtual-desktop
container. Follow-up isolation showed this is **not Wine-specific**:
plain Wine `notepad`, `xclock`, and an `xterm` launched via
`gtk-launch` from the same agent shell are all iconified by
Mutter/XWayland identically (trace: Wine requests `WM_STATE` Normal,
Mutter immediately rewrites it to Iconic). Direct-launch mapping from
a user terminal was not retested; treat this as a session/Mutter
activation behaviour, not a build defect. Manual testing therefore
ran inside `wine explorer /desktop=...` on the real desktop (its
frame maps and is clickable), and automated checks run under
Xvfb/Xephyr:

- **Fonts are inconsistent** (root-caused and fixed): Wine's bundled
  `tahoma.ttf` lacks U+01B0/U+01B1/U+1EED/U+1ED9/U+1EDF, so those
  codepoints boxed while others fell back successfully. The prefix
  substitution `Tahoma = DejaVu Sans` (now set by
  `scripts/setup-prefix.sh`) renders all Vietnamese text correctly;
  verified by screenshot.
- **Vietnamese IME (UniKey) still drops characters** — same Wine IME
  limitation as on the soda runner; synthetic precomposed keys work.
- **Shift+Left/Right selection and Ctrl+arrows** — initially missing
  from the spike app (no selection model; modifier chords unhandled),
  not a Wine limitation. The spike has since been synced from the main
  repository and extended with a selection model: Shift+arrows extend,
  Ctrl+arrows jump by word, Ctrl+Shift+arrows extend by word,
  click-to-position via measured glyph positions, typing over a
  selection replaces it. All verified under Xephyr (see the self-built
  matrix below).
- **Main window froze after the second window was opened/closed**
  (root-caused and fixed): creating a second GPUI window made
  `ResizeBuffers` fail with `E_INVALIDARG` for every premultiplied-alpha
  composition swapchain, because giang17's
  `WINED3D_SWAPCHAIN_PREMULTIPLIED_ALPHA` (0x00400000) collides with
  upstream `WINED3D_SWAPCHAIN_FRAME_LATENCY_WAITABLE_OBJECT` (same bit),
  so the desc carried the latency bit while GPUI resized with flags=0.
  GPUI treated the failure as device loss and recreated the shared
  device, after which the main window's surface was bound to the dead
  device: input still processed, but no new frame ever presented until
  a resize recreated the surface. Fixes: the dxgi `ResizeBuffers`
  flag-consistency check now accepts the mismatch when it is explained
  by premultiplied alpha, composition present-state bits are preserved
  across resizes, and the dcomp popup-mode wndproc now forwards
  `WM_PAINT` to the original proc before re-blitting (it previously
  swallowed the first-frame paint that GPUI needs in order to draw a
  popup-mode window at all). Verified: zero resize errors on window
  creation, second window renders immediately, main window stays
  responsive and scrollable through repeated open/close cycles.
  A minor unrelated artifact remains: after a scroll, the
  partially-clipped row at the top of the list repaints garbled (GPUI
  partial-damage redraw), worst on the first frame after scroll starts.
- The soda-runner instance left idle on the desktop eventually hung;
  the self-built instance did not show this during the session.
  Log check afterwards: the soda GPUI log shows a clean startup
  (11:57 UTC) and then silence — no panic or error lines, consistent
  with a present/vsync stall rather than a crash. The virtual-desktop
  session produced **no GPUI log at all**: launching through
  `wine explorer /desktop=...` detaches the child's stdout, so
  `env_logger` output is lost. For diagnosable runs, launch via
  `wine cmd /c ...` inside the virtual desktop (or run without the
  explorer shell and accept the mapping limitation). Update: the build
now includes the Wayland driver (see the Wayland subsection below), which
maps directly on the Wayland session like a native app; the virtual
desktop workaround is no longer needed for manual testing.

### Component matrix on the self-built Wine (Xephyr automation, 2026-12-30)

Same GPUI example (synced spike with selection support), self-built
Wine under Xephyr (`xdotool` input, `x11grab` screenshots). Differences
vs the soda-runner matrix above are the point of this table.

| Component | Self-built Wine | Notes |
|---|---|---|
| Window, static text, counter buttons | Pass | Counter 0→1 verified by screenshot |
| ASCII typing | Pass | Stats + clipboard export agree byte-for-byte |
| Vietnamese synthetic precomposed typing | Pass | `tiếng Việt có dấu` typed correctly; read back via `xclip` byte-identical |
| Vietnamese IME (UniKey) | Not tested here | No IME under Xephyr; desktop manual result above (drops chars) stands |
| Backspace/Delete/Home/End, arrows | Pass | incl. Home+Shift+End+Backspace clear-all |
| Shift+arrows selection, Ctrl+arrows word jump, Ctrl+Shift+arrows, click-to-position, type-over-selection | Pass | Selection highlighted and reported (`sel a..b` in stats); click placed cursor at measured glyph boundary |
| Mouse-wheel scrolling | Pass | Verified before, while, and after second-window open/close cycles (the earlier failure was the flag-bit collision described in the manual-test note); partial-row repaint artifact on first scroll frame remains |
| Clipboard in-app | Pass | |
| Clipboard Wine ↔ outside | **Pass both directions** | GPUI Copy → `xclip -o` exact string; external `xclip` set → GPUI Paste; cache sequence (own copy → external change → Paste) reads fresh content — the soda outbound breakage and inbound staleness are both absent |
| File dialog open / select / cancel | Pass all three | Select via typed `Z:\...` path in the filename field; cancel via Esc; forward slashes are rejected by the common dialog's filename validation (use backslashes) |
| Second window | Pass | Renders content immediately (soda: black until move/resize) |
| Resize | Inconclusive automated | `xdotool windowsize` has no effect without a WM (Xephyr/Xvfb artifact, same as soda matrix); drag-resize in the virtual desktop worked in manual testing |
| Clean shutdown via window close | Inconclusive automated | `_NET_CLOSE_WINDOW` is ignored without a WM to relay it; not a Wine/GPUI result |

### Wayland driver: direct launch without the virtual desktop (2026-12-31)

The build previously used `--without-wayland`, forcing the X11 driver
under XWayland — where shell-launched top-level windows are iconified by
Mutter (see above) and manual testing needed the virtual-desktop
workaround. The build now includes `winewayland.drv`
(`libwayland-dev`/`libwayland-scanner`, `libxkbcommon-dev`,
`libxkbregistry-dev`, `libegl1-mesa-dev`, `linux-libc-dev` in the
Containerfile; `--without-wayland` dropped from `scripts/build-wine.sh`).
On this disk-tight machine the image rebuild did not fit, so the Wayland
dev packages were apt-installed inside the existing builder container
for the build run; the Containerfile remains the canonical recipe.

Verified: launching the GPUI example directly with `WAYLAND_DISPLAY`
set (no `DISPLAY`, no virtual desktop) maps the window normally on the
Wayland session (probe: visible, foreground, no resize errors). Manual
test on the real desktop: both windows work, scrolling works, and
open/close cycles of the second window are normal — the flag-collision
fix and popup `WM_PAINT` forwarding hold up outside Xephyr too.
Vietnamese IME input still drops characters under the Wayland driver
(same limitation as X11). The virtual-desktop workaround is retired.

## Licensing notes for redistribution

- Wine is LGPL-2.1-or-later. Redistributing a built Wine tarball
  requires making the corresponding source available — satisfied by
  publishing the pinned source commits, the exact patch set, and the
  build script, plus Wine's `COPYING.LIB` inside the tarball.
- Do not bundle: Microsoft fonts, DXVK (not needed; GPUI uses the
  wined3d path here), or anyone's prebuilt Wine binaries (in particular
  not the soda-d2d1 release asset — fetch its patch files by pinned
  commit at build time instead).
- Do not brand a build "Proton" (Valve trademark). This project is
  unofficial and unaffiliated; see `NOTICE.md`.
