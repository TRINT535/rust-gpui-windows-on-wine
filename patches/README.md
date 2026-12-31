# Captured patch series

`wine-11.22-gpui.patch` is the complete, tested delta between the
**pristine WineHQ 11.22 release tarball** and the tree this repository
builds and tests. It is a `git diff` against that baseline (46 files),
so `scripts/build-wine.sh` can reproduce the build from pinned sources
with one `patch -p1` (the script's default `captured` mode).

## Important: Wine-Staging is NOT part of this build

An earlier version of this repository claimed the base was
"WineHQ 11.22 + Wine-Staging". Verification against a pristine
upstream tree showed the actual build tree differs from upstream in
only those 46 files — none of them from Wine-Staging: the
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
- **0005 (wined3d present): ported**, including the hunks that
  initially rejected: `texture_gl.c` blit-resolve rework, `adapter_gl.c`
  pixel-format cleanup, `context_gl.c` BO free-list recycling
  (`push_free_bo`/`pop_free_bo`, cleanup eviction sweep, retired-block
  bound; adapted with an explicit `gl_info` local in `push_free_bo`)
  and the d3d11 fence wiring in `dlls/d3d11/device.c`
  (`Signal`/`Wait`/`CreateFence`/`OpenSharedFence` onto the
  `d3d11_fence_*` implementations in the new `dlls/d3d11/fence.c`
  file that this series adds). The one deliberate omission is
  `texture_vk.c`: the Vulkan raw-blit optimisation was reverted to
  upstream because this build is compiled `--without-vkd3d` and uses
  the GL path (the object compiles but the Vulkan backend stays
  inactive: "Wine was built without Vulkan support"). One cosmetic
  hunk (removing a TRACE in the allocator) was not ported.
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
- `rejected-0005/` — only the hand-merged 0006 `window.c` hunk 6
  reject remains; all 0005 rejects have since been ported.
