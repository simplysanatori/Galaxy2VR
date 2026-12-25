# Upstream hook-ups

Small edits to FaceShip's files on branch `steam-frame`. Each edit is marked `// VR:` (or `# VR:` in TOML).

| File | Reason |
|---|---|
| `game/.cargo/config.toml` | Cross-compile and link `aarch64-unknown-linux-gnu` with clang + lld against the Steam Frame sysroot (`vr/arm64-cc.sh`). |
| `crates/gx/src/stream.rs` | Add `set_present_hook` invoked on display copy when no renderer sink is attached (headless timing and scripted frame counter). |
| `crates/hw/src/lib.rs` | Re-export `set_present_hook` for the game app. |
| `game/app/Cargo.toml` | Depend on `sb4-perf` for headless game-thread timing (`game/app/src/timing.rs`). |
| `game/app/src/main.rs` | Wire `timing::start_headless` / `timing::flush_headless` for `--headless --frame-log` and allow frame-based scripted inputs in `--headless`. |
| `crates/hw/src/bus.rs` | `GxTap`: the raw command pipe bytes also go to our recorder, handed over at DrawDone, tokens and the end of a frame. |
| `crates/hw/src/lib.rs` | `set_gx_tap`, `flush_gx_tap`; `retrace`: the headset's retrace starts the display's fields. |
| `game/app/src/main.rs` | The packs the headset's HD textures come from, given to `game/app/src/vr/hd.rs`. |
| `game/app/src/widescreen.rs` | `hle_cull_frustum`: in the diorama the planes come from the headset's view (`vr/scene.rs`). |
| `game/app/src/main.rs` | `--vr` (and `SB4_VR_RECORD=1` for the recorder alone): `game/app/src/vr.rs`. The two exits by themselves go through `vr::exit`. |
| `game/app/src/remote.rs` | The headset's controllers are added to player 1's remote; its rumble goes to them too, and their tilt steers the Star Ball and Fluzzard. |
| `game/app/src/warp.rs` | The main loop's frame hook also calls `vr::frame`, and `vr::fast_forward` runs in the frame's place while a cutscene is skipped. `ask` and `asked` are `--stage` while the game runs, for `vr/tour.rs`. |
| `game/app/src/warp.rs` | The frame hook also calls the test save tool (`vr/testsave.rs`, off without `SB4_TESTSAVE`); with its file loaded at the title, `--stage` does not wait for the Starship. |
| `game/sb4.cfg` | Our hooks, in the VR section at the end, one part for each file in `game/app/src/vr/`. |
| `crates/settings/src/lib.rs` | `Settings::headset`: the settings changed on the VR panel, by name. |
| `game/app/Cargo.toml`, `game/android/Cargo.toml` | Depend on `egui` for the VR panel's triangles. The Android package is built from the same source, so it has our dependencies too. |
| `crates/hw/src/boot.rs` | `VR_MEMORY`: the last 64 bytes of `PORT_MEMORY`, for the axes Mario's code reads (`vr/walk.rs`). |
| `game/app/src/second_player.rs` | `hle_character_light` (8025b190): the game's own goes through `vr::light_info`, for the lights on the headset in the diorama. |
| `game/app/src/vr_pointer.rs` | `hle_layout_draw` (8047a370): asks `vr::menu::hides_layout` first and leaves out a counter turned off on the VR panel. Then `vr::flights::draws_layout`: wipes, cinema bars, the comet's filter and the pause menu. |
| `game/app/src/main.rs` | `SB4_CTL` works with `--vr` too. |
| `game/app/src/ctl.rs` | `exit` ends through the headset's loop. |
| `game/app/src/main.rs` | Mesa's Anti-Lag layer isn't switched on with `--vr`. |
| `game/app/src/main.rs` | Start the VR settings panel (`vr::menu::start`) before the session. |
| `crates/look/src/ui/theme.rs` | `paint_logo_plain`: the logo without its light, for the VR panel. |
| `game/app/src/main.rs` | `--point off@f<frame>` lets go of a scripted pointer (guided headset steps: `steam-frame/hs`). |
| `tools/sb4/src/toolchain.rs` | `SB4_GLIBC`: the C library `zig-wrap` links for (`steam-frame/setup.sh`). With FaceShip's 2.17 our `vr/cores.rs` doesn't link. |
| `crates/input/src/lib.rs`, `crates/input/src/sdl.rs` | `headset_plays`: the gamepad Steam makes of the Frame's own controllers is left out while the headset plays. `scripted`: `vr.rs` asks it, so that a script's pointer stays before the controllers'. |
| `README.md`, `.github/` | FaceShip's README is `README.upstream.md` here, and its workflows and issue forms are out. `CONTRIBUTING.md` and `android/README.md` link to the new name. |

## Merges

Last: FaceShip 1.1.4 (`3aef365`), from `f1f2754`.

- FaceShip's own VR (`[vr]`, `full_dive.rs`, `vr_pointer.rs`, `second_player.rs`) starts with its window, which `--vr` never makes. `sb4_input::vr_view()` stays "theater", and all its hooks only call the game then. Never call `set_vr_view` from our side.
- One hook to an address: the recompiler takes the last line in `sb4.cfg` and says nothing about the first. Where FaceShip has the hook already, ours is a `// VR:` call inside theirs.
- Every hooked address needs its counterpart in all four `game/regions/*.map` (`cargo test -p sb4-recomp` says). Data addresses go through `sb4_code::at`.
- The dependencies in `game/app/Cargo.toml` and `game/android/Cargo.toml` have to be the same text, comments too (a test in `tools/sb4` compares them).
- `sb4 recompile` has to be the one from this tree: `cargo build --release -p sb4`, then `target/release/sb4`.
