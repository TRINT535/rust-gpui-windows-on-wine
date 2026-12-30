# Captured patch series

`wine-11.22-gpui.patch` is the complete, tested delta between the
**pristine WineHQ 11.22 release tarball** and the tree this repository
builds and tests. It is a `git diff` against that baseline (44 files),
so `scripts/build-wine.sh` can reproduce the build from pinned sources
with one `patch -p1` (the script's default `captured` mode).

## Important: Wine-Staging is NOT part of this build

An earlier version of this repository claimed the base was
"WineHQ 11.22 + Wine-Staging". Verification against a pristine
upstream tree showed the actual build tree differs from upstream in
only those 44 files — none of them from Wine-Staging: the
`.staging-applied` marker existed, but the Staging patchset was never
effectively applied in the container (no staging fonts, no
`programs/winecfg/staging.c`, upstream d3drm stubs intact, …). The
build is therefore documented, and now packaged, as **upstream-only**.
Applying Wine-Staging on top remains an untested experiment (see
`GPUI_APPLY_STAGING=1` in `scripts/build-wine.sh`); the captured patch
was hand-merged against the upstream tree and may reject against a
Staging tree.

## Provenance

The delta derives from giang17's patch layers 0002–0006 as published
by HeapHeapHooray/soda-d2d1 at commit
`2076b8b1396baf1a6c2499f4ca02113adf2a50ab` (see `NOTICE.md`), applied
layer by layer onto Wine 11.22 with the GPUI example tested after each
layer. Layer 0001 (Direct2D) was never applied; GPUI does not need it.

Manual merges that differ from a plain `patch` application:

- **0002 (DirectComposition):** `dlls/dcomp/device.c` spliced from the
  reject file (its main hunk no longer matched the 11.22 stubs);
  `include/dcomp.idl` deduplicated — upstream 11.22 already defines 15
  of the interfaces byte-identically; only `IDCompositionDevice4/5`,
  `IDCompositionTexture` and `IDCompositionDynamicTexture` are new.
- **0004 (dxgi/d3d11 composition):** two hunks in
  `dlls/dxgi/swapchain.c` merged by hand. Upstream 11.22 already has a
  wined3d-level frame-latency waitable object, so the patch's
  dxgi-level event creation was not ported (present-side `SetEvent`
  kept, guarded).
- **0005 (wined3d present): partial.** Headers/spec/cs/swapchain and
  the device/stateblock/utils/directx hunks that applied are in.
  `texture_vk.c` was deliberately reverted to upstream (Vulkan
  raw-blit optimisation; this build uses the GL path and is compiled
  `--without-vkd3d`). `context_gl.c` BO recycling is **not** ported:
  `wined3d_context_gl_pop_free_bo` is a stub returning FALSE (callers
  allocate fresh buffers, matching upstream behaviour), marked with a
  port-note comment in the source. The remaining rejected hunks are
  preserved under `rejected-0005/` for a future porting pass.
- **0006 (win32u/winex11):** applied with manual merges in
  `init.c` (dcomp-target offscreen skip, present guard), `bitblt.c`
  (black-flush suppression) and `mouse.c` (null-hwnd release fallback;
  11.22's refactored input helpers needed an explicit `INPUT` struct).
  `window.c` is kept in full, including the `window_set_wm_state`
  focus-hint hunk hand-merged against 11.22: this tree has no
  `X11DRV_HasWindowManager("Mutter")` reset line (removed upstream), so
  that part of the giang17 hunk was deliberately not reintroduced
  (port-note in the source; the original reject is preserved as
  `rejected-0005/window.c-hunk6.rej`).

## Regenerating the captured patch

1. Extract the pinned `wine-11.22.tar.xz` into a scratch directory and
   `git init` + commit it as the baseline (no Staging).
2. Copy the corresponding source files from a built `wine-src` tree
   over the baseline (exclude generated files: `configure`,
   `aclocal.m4`, `include/config.h.in`, build outputs).
3. `git diff` produces the series; prepend a provenance header.

## Layout

- `wine-11.22-gpui.patch` — the captured series (apply with `patch -p1`).
- `rejected-0005/` — hunks of layer 0005 that were not ported, kept by
  path, plus the hand-merged 0006 `window.c` hunk 6 reject.
