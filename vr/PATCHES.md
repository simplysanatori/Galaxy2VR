# Patches to copied GalaxyFrame files in `vr/`

Base GalaxyFrame commit: `13d7bb5b716846af7e1f093055b593a8c6934c1b` (see [MANIFEST](MANIFEST)).

## `vr/gx/gpu_cp.cpp`
- `memPtr(u32 addr)`: route all addresses (physical, `0x8`/`0x9` cached, `0xC`/`0xD` uncached) through `port_phys_to_host(addr)` instead of casting `>= 0x80000000` directly to a host pointer. FaceShip's guest RAM is a flat 1 GiB allocation at an arbitrary host base, not mapped at `0x80000000`.
- `loadIndexed(int array, u32 cmd)`: read indexed XF matrix words big-endian (`be32`) instead of host little-endian (`memcpy`). FaceShip keeps Wii RAM in console big-endian byte order.

## `vr/gx/gx_recorder.cpp`
- `loadVerticesT`: read indexed vertex array components (position, normal, color, texcoord) big-endian (`bigEndian = true`) instead of host little-endian (`false`). FaceShip keeps Wii RAM in console big-endian byte order.
- `recorderResetFromState(const u8* tmem, size_t tmemLen, bool clearTexCache)`: helper to reset recorder state, TMEM palette memory, and frame snapshot from a `.dff` recording header (used by the Gate 2 / Gate 3 replay tool).

## `vr/gx/gl_shadergen.cpp`
- `genVertexShader`: add `gxAttn(vec3 k, float c)` so zero attenuation terms skip `0.0 * Inf/NaN` when Galaxy 2 leaves unused light direction vectors uninitialized (fixes unlit fern bushes in `IslandFleetGalaxy` and lights 0/1 in `StarCreekGalaxy`). Guard zero-length light direction normalization and zero attenuation denominator.
- `genFragmentShader`:
  - Support indirect texture coordinate wrapping (`wrapS`/`wrapT` including `ITW_0` = 6), indirect format shifts (`indFmt`), and `addPrev` accumulation (required by Peach's Letter depth-of-field LUT draw in `island_003200`).
  - Apply constant `dstAlpha` override via unused `fogRange.x` when `BP 0x42` is enabled and RGB blend does not read `SrcAlpha` (fixes Mario's shadow volumes, which write alpha-only with `outc.a = 0` and `dstAlpha = 0x90`/`0x40`).
- `kCopyFsBody`: split Z-copy packing by format (`u_mode` 11..15: `Z24X8`, `Z16`/`RG8`, `Z16L`/`GB8`, `Z8H`, `Z_IA8`) using exact 24-bit integer bytes so `RG8` depth copies (`fmt=0xB`) put the high byte in RGB and the middle byte in A.

## `vr/gx/gpu_prepare.cpp`
- `Builder::fillPix`: fix indirect matrix scale bit 5 (`((rc >> 22) & 3) << 4` instead of `& 1`); populate `fogRange[0]` with constant `dstAlpha` when `BP 0x42` is active and RGB blend does not read `SrcAlpha`; invalidate `pixBase` on BP `0x41`, `0x42`, `0x43` writes.
- `blendState`: when `dstAlpha` is enabled, use `Zero/Zero` for `dstAlphaValue == 0.0` and `One/Zero` (with shader-written `outc.a`) when RGB blend does not read `SrcAlpha`.
- `logCopies` (`PETARI_COPYLOG=n`): each texture copy of a frame, what draws with it and how those draws get their coordinates, for tests.
- `screenTexGens`: a draw that reads the screen enlarged around its middle (Boulder Bowl) counts as reading the screen, so each eye gets its own place. The zoom is dropped in VR.
- `screenTexGens` (`PETARI_COPYLOG` too): names draws that read a copy with coordinates that aren't their place on the screen, with the numbers.
- `decodeCopy` & `kCopyFsBody`: map Z-copy formats (`0xB`, `0xC`, `0x0`/`0x1`/`0x8`, `0x3`, default) to `mode` 12/13/14/15/11.

## `vr/gx/vk_renderer.cpp`
- `buildDeadItems` & `doCopy`: treat all Z-copy modes (`op.mode >= 11`, not only `== 11`) as depth reads so the depth attachment transitions to `SHADER_READ_ONLY_OPTIMAL` for `Z16`/`Z16L`/`Z8H` copies.

## HD textures (`vr/gx/hd_textures.*`, new files)
- `gx_record.h`: `TexImage::hd` (its larger copy) and `rawMipmapped`.
- `gx_recorder.cpp`: `capture` notes whether the texture is drawn with a mipmap filter; `endFrame` lets go of every texture when the HD settings change.
- `tex_decode.cpp`: `decodeRaw` hands each texture to `hd::decoded` before its raw bytes go.
- `vk_device.*`: enable `textureCompressionBC` when the GPU has it (`PETARI_VKNOBC` leaves it out, for testing), and say so in the device line.
- `vk_renderer.cpp`: `flushDeletes` calls `hd::update`; `execute` takes the copy for the units a draw reads as pictures; `sampler` has one more argument, for a copy's levels.
- `vr/xr/vr_game.cpp`: the settings `hd_textures`, `hd_texture_size` and `hd_texture_memory`; `vr/xr/vr_renderer.h` describes them.

## `vr/xr/xr_app.cpp`
- `port_linux_main`: with a host game (`port_has_host_game`, set by `galaxy_vr_run`) the game folder is taken as given (FaceShip reads the disc's own files, not GalaxyFrame's converted ones), and `port_host_game_ending` is called before the process ends, so the save is finished. `port_xr_quit` ends the loop as SIGTERM does.

- `requestRefreshRate`: on x86-64 the rate is left alone, a PC headset has it set in its own software. The Refresh rate row is hidden there too.
- `updateInput`: the settings panel takes clicks from A and the trigger only, and it has the view stick while the laser is on it. While the panel shows, B is sent as +, which closes it and the pause menu.

## `vr/xr/vr_rig.cpp`, `vr/xr/vr_rig.h`
- `updateRig`, where a flight or a scene hands the view back to play (`handBack`): the last view is taken apart about Mario's up and goes on. If it's rolled (`landMaxRoll`), below his horizon or from high above (`landMaxElevation`), he's shown the usual way at once, behind a cut's blink. The game camera's own view decides, not the rig's blended one (`landMaxLag`), so a stall doesn't turn the landing. GalaxyFrame turns the world back there, up to 3 s; Galaxy 2's flights end up to 172 degrees off, and the eye went through the hill.
- `RigState::scenePitch`: the tilt a scene left is dropped at the next such cut, not kept as the player's own from galaxy to galaxy.
- `turnRate` from the chord between two updates, not `acosf`: its rounding made the vignette flicker while the world stood still.
- `vr/tools/rig_replay.cpp` (new): the rig over a recorded camera, without a headset or a game.

## `vr/xr/vr_settings.cpp`
- Left out. `vr/xr/vr_panel.cpp` has the same functions: placement, laser and layer as there, the picture from the game program (`game/app/src/vr/menu/`), drawn by `vr/xr/vr_panel_vk.cpp`.

## `vr/xr/vr_renderer.h`, `vr/xr/vr_game.cpp`
- `openSettings`: `loadSettings` reads the settings the game program keeps in `settings.toml`, in the file's own form.
- `settingsRender`, at the start of `beginFrame`: the panel's new picture, drawn before the frame's passes. `settingsScroll`: the view stick for the panel.

## `vr/tools/glsl/gq_glsl_nospvtools.cpp`
- Add the glslang 16 overloads: `MapToSpirvToolsEnv(const TIntermediate&, ...)` (16.2, the Frame's sysroot) and `SpirvToolsTransform(..., const SpvOptions*, bool)` (16.6, Arch). `libgq_glsl.so` then links without SPIRV-Tools on both.

## Windows (`vr/include/port/platform.h`, `vr/port/platform.cpp`, `vr/port/no_gles.cpp`, new files)
- What the sources need from the system is in `port/platform.h`, with Linux's calls (the ones the files had) and Windows'. On Windows it is included first in every source (`CMakeLists.txt`) and gives `fopen`, `rename`, `unlink`, `mkdir`, `stat`, `truncate` and `setenv` for UTF-8 paths under those names, so those calls are unchanged in the copied files.
- `gx/gx_recorder.cpp`: the display list cache's chunks through `plat::mapPages`, `plat::populatePages` for `madvise`.
- `gx/vk_device.cpp`: the Vulkan loader through `plat::openLibrary`, `plat::symbol`; `libraryOf` and `loadedLayerLibraries` through `plat::libraryPathOf` and `plat::mappedFiles`.
- `gx/vk_spirv.cpp`: `gq_glsl` through the same, by `plat::libraryFile`.
- `gx/headless_render.cpp`, `gx/gl_renderer.h`: no EGL and GLES with `GQ_NO_GLES` (Windows).
- `xr/xr_app.cpp`: `plat::onQuitRequest` for the two `signal` calls, `plat::endProcess` for `_exit`.
- `xr/vr_setup.cpp`: `plat::subfolders` for `opendir`. `xr/vr_panel.cpp`: `plat::openMemory` for `fmemopen`.
- `tools/dff_render.cpp`: the guest's memory, the HD library and the ending through `plat`.
- `tools/glsl/gq_glsl.c`: `EXPORT` can come from the build.
- Left out on Windows: `gx/gl_renderer.cpp`, `xr/xr_gfx_gl.cpp`, `xr/vr_draw_gl.cpp` (Vulkan only) and `port/thread_prio.cpp`.
- `gx/vk_mem.cpp` is unchanged: `checkReservedWindow` returns without `/proc/self/maps`.

## PC controllers (`vr/xr/xr_app.cpp`)
- `suggestPcControllers`: bindings for the Index, Vive and Windows Mixed Reality controllers. The Index grips are read by `squeeze/force` (`updateGrips`), as FaceShip 1.1.4 has it, with `squeeze/value` where a runtime refuses that.
- `updateInput`: the left grip is the diorama's modifier only while the controllers in the hands have a D-pad (`hasInput`), not whenever the runtime knows the Frame's.

- `createInstance`: the application is called Galaxy 2 VR.

## The beam on the big screen (`vr/xr/vr_game.cpp`)
- `laserShown`, `drawLaser`: on the big screen the game's menus have the beam, as in the diorama. In play there is only the game's cursor, as in GalaxyFrame, and with the screen in 3D too.

## Even steps for the in-between frames (`vr/xr/frame_clock.h` new, `vr/xr/vr_game.cpp`)
- Mario's in-between place is counted from when his game frame was due (`FrameClock`), not from the refresh that first showed it, with the average time between frames and not the last one. On recorded arrivals the steps within a tenth of even went from none to all at 90 Hz and from half to all at 120.
- The log line of the in-between frames says how many steps were even.
