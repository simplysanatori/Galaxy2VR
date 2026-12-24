# FaceShip

A static recompilation, in Rust, of a Wii game, Super Mario Galaxy 2, from your own copy of its
disc: the North American, European, Japanese or Asian version (see
[The game's versions](#the-games-versions)), with a Vulkan renderer and its own launcher. Every PowerPC function in the game's executable is
translated ahead of time into Rust and runs natively against a Rust reimplementation of the
console: no emulator core, no interpreter, no JIT.

**Version 1.1.4.** Windows is the main platform: the whole game has been played on it. The Linux
and macOS ports are experimental: contributors have played on Linux, on the monitor and in a VR
headset, and on a Mac the game has been run through most galaxies. The Android version is new in
1.1.4 and has not been tried on a device yet (see [Android](#android)). 1.1
is the first update with new features since 1.0: all four versions of the game, mods, a real Wii
Remote, two new ways to play in a VR headset (Immersive, and First person through Mario's eyes),
path tracing that lights surfaces by what they are made of and runs much faster, AMD FSR on every
system and Apple's MetalFX on a Mac, and many fixes (see [Status](#status)). From 1.1.2 on, a
copy the setup program made updates itself from its launcher (see [Updates](#updates)). 1.1.4
brings an app for Android and AMD FSR 4, reads the Steam Controller without Steam, and mends what
a reading of the whole code turned up.

## What it does

- **The whole game.** Every one of the 250 missions and the eight world maps has been visited on
  Windows, with the game's music and sound (the Wii Remote speaker's sounds come from the PC's
  speakers), its languages (the North American disc's English, French and Spanish; see
  [The game's versions](#the-games-versions) for the others) and its saves.
- **Any screen.** Any aspect ratio (16:9, 21:9, 32:9 or custom) with the 3D view widened, not
  stretched, and the menus covering the whole width. Windowed, borderless or exclusive
  fullscreen, on any screen.
- **Any frame rate.** The game keeps its own 60 ticks a second, and frames are drawn between them,
  uncapped or up to a cap (on Linux, the screen's refresh rate by default), so the picture moves
  at your screen's rate.
- **Graphics.** Vulkan, MSAA, a render resolution from 50% to 800% of the window's, native HDR (HDR10 and
  scRGB) with a calibration screen, and on Windows the upscalers NVIDIA DLSS (with Ray
  Reconstruction and frame generation), AMD FSR 3.1 (with frame generation), AMD FSR 4 (a neural
  network, on Radeon RX 6000 cards and newer) and Intel XeSS; on Linux
  NVIDIA DLSS with Ray Reconstruction, through NVIDIA's driver (x86-64), and on Linux and macOS
  the game's own FSR 3.1 upscaler. NVIDIA
  Reflex on Windows, and on Linux where NVIDIA's driver offers it. On macOS, HDR through EDR and a
  Low latency mode (experimental).
- **Path tracing.** The whole game can be path traced: light, shadows, light from around and
  reflections, on any GPU with Vulkan ray tracing. NVIDIA cards can use DLSS Ray Reconstruction
  as the denoiser; other cards use the port's own. With the HD texture pack built, surfaces are
  lit as what they are made of: relief, roughness, metal, and lava that gives light of its own.
- **HD textures.** An optional pack of the game's own textures upscaled 4x per side, made on your
  PC from your game files. Texture packs in the Dolphin emulator's format work too, and the
  game can dump its textures to make one.
- **Controls.** Keyboard and mouse, XInput gamepads, and PlayStation, Switch and Steam
  Controller pads through SDL 3 (pointing by turning the pad or by its touchpad, a shake for the
  spin, vibration). A Steam Controller is read as it is, wired or by its wireless puck, with no
  need to add the game to Steam: its gyro and right trackpad point, its back buttons jump (R4),
  spin (R5), crouch (L4) and put the camera behind Mario (L5) until they are bound to something
  else, and its right trackpad's click is A, where it points. Its trackpads tick and click
  under the thumb as Steam's do, the pointer glides on after a flick, and its grips play the
  vibration and the Wii Remote's speaker sounds, as the remote did in your hand. Its prompts
  are its own: A, B, X and Y, L1 to L5 and R1 to R5. On
  Windows, with Steam running, its desktop mouse and keyboard controls are switched off while the
  game runs, and back on when it ends. Every action
  can be rebound, with button prompts for the pad in use. A second player can join on a second
  pad, the mouse or a VR headset's controllers (Co-Star Mode). A real Wii Remote paired with the
  computer can be played as on the console, with its Nunchuk, its pointer by a sensor bar, its
  own shakes and tilts and its vibration (off until switched on; written to the remote's known
  protocol and tested against a simulated remote, and played with by players on Windows). While the game
  waits in a menu, the mouse's left button is A and its right one B.
- **In the game.** A settings menu (F2, a gamepad's View, or both sticks held in) with every option, a real pause, fast-forward, text speed,
  saves kept with backups, and crash reports that are kept. An optional Discord status shows the level,
  stars and lives you have (Game page; off with one switch; see PLAN.md for what it needs); it and
  the button prompts follow the game's language, in all seven of them.
- **VR.** Through OpenXR, three views: a theater mode (the game on a big screen in a room of its
  own), Immersive (the game's world all around you, from the game's own camera) and First person
  (you are Mario: you look round with your head, your hands hold his gloves, and you aim into the
  world in 3D), with snap or smooth turning, a comfort vignette and a World size. In First person
  a second player can play at the monitor, in third person.
- **Mods.** Mods made for Riivolution, as GameBanana's for the game are, replace the game's files
  without the disc's being changed. The launcher's Mods screen switches them on and off, and
  browses and installs GameBanana's with a click (see [Mods](#mods)).
- **The launcher.** Dressed in the game's own graphics, music and sounds (read from your files
  at run time), with every setting, the controls, the game files, the saves and updates.

Left out on purpose: the Wii Remote wrist-strap warning at boot and the HOME menu, which a PC game
has no use for.

## Platforms

| | Windows 10 and 11, x64 | Linux, x86-64 (experimental) | macOS, Apple Silicon (experimental) |
|---|---|---|---|
| Where it stands | played through | builds and passes its tests; played by contributors on an AMD card (the title screen and the intro) and an NVIDIA card (levels, on the monitor and in a headset) | the tools build; the game run through most galaxies on one Mac (an M5 Pro), and to the start of the first level on another (an M6 Mac mini) |
| Setup program | run from a disc's files to a built launcher | run up to the build, under WSL | built on GitHub; not yet run |
| Path tracing | yes | with the port's own denoiser; not yet seen on a Linux GPU | no (MoltenVK has no ray tracing) |
| FSR 3.1 upscaler | AMD's program, or the game's own passes | the game's own passes (run in the game on a Radeon 890M, an Xbox Ally X) | the game's own passes |
| FSR 4 upscaler | AMD's program, on a Radeon RX 6000 or newer | no (FSR 3.1 in its place) | no (FSR 3.1 in its place) |
| Apple MetalFX upscaler | no | no | yes |
| DLSS and Ray Reconstruction | yes | through NVIDIA's driver, on x86-64 (run by a contributor on an RTX 4080 SUPER) | no |
| XeSS, frame generation | yes | no | no |
| NVIDIA Reflex | yes | where NVIDIA's driver offers it | a Low latency mode in its place |
| HDR | yes | KDE Plasma 6 on Wayland, or gamescope | through EDR, on screens that have it |
| HD texture pack builder | yes | built by a contributor on an AMD card (RX 9070 XT: 3400 textures in 37 minutes) | through wgpu onto Metal; not yet run (Burn's own Metal kernels failed on an M4) |
| VR | yes | played in a Meta Quest 3 through WiVRn by a contributor | no |

The game needs a GPU with Vulkan 1.3: on macOS through MoltenVK. The launcher draws with Vulkan
on Windows and Linux, and with Metal on macOS.

Android 13 and newer, on 64-bit ARM, has an app of its own: see [Android](#android).

## Bring your own game

This repository and its releases hold no game code, data, assets or console keys. The game's
program is made on your PC from your own copy of the game, so it is never in a release. The
launcher's look and sound also come from your game files, read at run time.

You need your own copy of the game, of any of its versions, extracted to a folder: `extracted/` in
the checkout (a second version goes in `extracted-<game ID>/`, such as `extracted-SB4P01/`). Either
let the tools do it:

```
target/release/sb4 extract <disc image> --out extracted
```

or let the setup program do it (see [Installing](#installing)), or use the launcher's Extract
Disc, or Dolphin (right-click the game, Properties, Filesystem, Extract Entire Disc). WIA and RVZ
images need nothing else. WBFS, ISO and CISO images are encrypted: they also need the Wii's
common key, which you supply as a file with `--common-key <file>` (the setup program looks for a
small file with "key" in its name beside the image or itself, checks it against the disc, and
otherwise asks for it).

The recompiler reads the extracted folder and generates the game's code into `game/code`. That
folder, the extracted files, saves (`game/nand`), the HD pack and build output are all
git-ignored and stay on your machine.

## The game's versions

Four versions of the disc can be used. A disc image or an extracted folder of any of them is
found and named by the setup program, and the launcher.

| Version | Game ID | Languages |
|---|---|---|
| North America | `SB4E01` | English, French, Spanish |
| Europe | `SB4P01` | English, French, German, Italian, Spanish |
| Japan | `SB4J01` | Japanese |
| Asia (Taiwan and Hong Kong) | `SB4W01` | Traditional Chinese |

Korea's (`SB4K01`) is not supported yet: setup says so. Another game is refused, and a `.7z`
archive is not read (unpack it first, then give setup the disc image or folder that comes out).

- **The same in all four:** the levels, the art and the music, the controls, the graphics, the HD
  texture pack (one pack serves all four) and the saves: a save made in one version also loads in
  the others, though each version keeps its own.
- **What differs:** the game's own text and fonts, and so its languages (the table above; Japan's
  and Asia's have one, so the language setting cannot be changed there), about a hundred
  textures that have words in them (Europe's 165, Japan's 114, Asia's 103), and the game's
  program, which is built from your disc and is for one version at a time. The launcher's own
  words are in English, French and Spanish, and in English for the other languages. The button
  prompts and the Discord status are in the game's language, in all seven: English, French,
  German, Italian, Spanish, Japanese and Chinese.
- **Changing version:** run the setup program again with the other disc image or folder (it
  asks which one when it finds several). The copy is changed to that version: the first
  version's game files stay in `extracted/`, the next one's go in `extracted-<game ID>/`, no
  save is touched, and the game's program is built again for the new version, some minutes the
  first time for each. In the launcher, choose the other version's folder on the Game Files
  screen: Play then offers to put the right program in place, in a second where it was built
  before. In a checkout, `sb4 build <folder> --game-only` makes the game's program for that
  folder's version and nothing else.

## Installing

The simplest way is the setup program, one file that does everything. From the repository's
Releases page, download the one for your system:

- Windows 10 and 11: `FaceShip-Setup-v1.1.4-windows-x64.exe`
- Linux, x86-64 (experimental): `FaceShip-Setup-v1.1.4-linux-x86_64.AppImage`
- macOS, Apple Silicon (experimental): `FaceShip-Setup-v1.1.4-macos-arm64.zip`

For Android there is an app beside them, and a computer is needed too: see [Android](#android).

Put your disc image (or extracted game folder) beside it, or leave it in your Downloads, Desktop
or Documents folder, and start it:

- **Windows:** double-click it. It is not signed, so Windows may say "Windows protected your
  PC": choose More info, then Run anyway.
- **Linux:** allow it to run as a program (in the file manager's Properties, or
  `chmod +x FaceShip-Setup-v1.1.4-linux-x86_64.AppImage` in a terminal), then double-click it or
  start it from a terminal. Its window needs Vulkan; where none can open, it asks in a terminal
  instead. It is an AppImage, which runs in place through the system's FUSE; where there is none,
  start it from a terminal with `--appimage-extract-and-run` after its name.
  On a Steam Deck, do this in Desktop Mode (Steam button, Power, Switch to Desktop). Playing in
  Game Mode has not been tried.
- **macOS:** the download is a zip with one app in it, `FaceShip Setup`. Safari unpacks it by
  itself; otherwise double-click the zip. Then double-click `FaceShip Setup`. It is not signed
  with an Apple developer account, so the first time macOS says it could not verify it and
  does not open it: press Done, open System Settings, Privacy & Security, scroll down to
  "FaceShip Setup was blocked", press Open Anyway and confirm. (On macOS 14 and older:
  right-click the app, Open, Open.) After that a double-click starts it. The same from
  Terminal, in the folder it was downloaded to:
  `xattr -dr com.apple.quarantine "FaceShip Setup.app"`, then `open "FaceShip Setup.app"`.
  macOS asks whether it may look in your Downloads folder, then your Desktop, then your
  Documents: that is where it looks for your copy of the game. Keep the game in one of those
  three, or choose it with the button in the window: the first time, macOS starts a downloaded
  app from a place of its own, so a game put beside the app is not seen.

A small window opens, with everything on one page: your game (found by itself and named, with a
list to choose from where several versions are found; or chosen with a button or dropped on the
window), the Wii's common key if your image is encrypted, where FaceShip goes (a `FaceShip`
folder in your home folder, unless you choose another; a copy that version 1.0.0 put in a
`Starship` folder is found and updated where it is), the optional
parts (see [Building](#building)), on Windows the desktop and Start menu shortcuts, and where
Steam is found, adding FaceShip to it (for Big Picture and the Steam Deck; Steam has to be
closed when the setup ends, or run the setup again later). It says
what it installs first and how much room it needs. Press Install, and it works on its own,
showing how far it has got:

1. It installs what building needs where it is missing: Rust (from rust-lang.org, checked
   against its checksum, and added to your PATH); on Windows, Microsoft's C++ build tools
   (through winget, or by Microsoft's own installer where winget is not there, about 5 GB,
   and it waits until Microsoft's installer is done); on Linux, a C toolchain of its own (Zig,
   from ziglang.org, about 54 MB) and SDL 3 (Debian's build of it) where the system has none,
   downloaded into FaceShip's folder with no password; on macOS, Apple's command line tools (it
   starts their installer and waits for it), and MoltenVK and SDL 3 from their makers'
   releases. What it will install is said in the window before Install is pressed, with the
   sizes.
2. It unpacks FaceShip's source, which it carries, into its folder.
3. It extracts your game into `extracted/` there (or `extracted-<game ID>/` where another
   version is in `extracted/` already).
4. It builds the launcher and the game from your game's files, as `sb4 build` does.
5. It adds the shortcuts, and the Steam entry if you chose it. Then Play starts the launcher.

What it printed is kept in `setup-log.txt` in FaceShip's folder.

What each system needs first:

- **Windows:** nothing; the setup program installs the rest.
- **Linux:** a system with glibc 2.39 or newer for the setup program itself (Ubuntu 24.04,
  Debian 13, Fedora 40, a Steam Deck's SteamOS and newer ones; on an older system, build from a
  checkout with `sh sb4.sh build`), and the Vulkan loader (`libvulkan.so.1`), which comes with
  the graphics driver (a Steam Deck has it). Nothing else is needed to build: no compiler, no
  `pkg-config`, no development packages. Where there is no working C compiler (SteamOS has
  none), setup downloads its own, and where there is no SDL 3 (Ubuntu 24.04), it downloads
  that too, both into FaceShip's folder with no password. Only where the Vulkan loader or SDL 3
  is missing and the system's packages can give it (never on SteamOS) does setup offer to
  install it with your password, which you may decline.
- **macOS:** nothing. Setup starts Apple's command line tools' installer where they are
  missing, which macOS shows in a window of its own (press Install, agree, wait), and goes on
  by itself when it is done. (Where Xcode is installed and its licence was never agreed to,
  setup says so and stops: agree to it, then run setup again.) Homebrew's packages are used
  where they are installed.

If a Windows setup program is started on Linux through Wine or Proton, it says so at once and
tells where the Linux one is: use the Linux one.

The first time takes about 15 minutes on a recent PC: more when Rust or the build tools are
installed first, and about 50 minutes more on a fast GPU for the HD texture pack. Your game is
never downloaded; the internet is needed for Rust, the build's libraries and the optional parts.
If your image is encrypted and you have no key file, make an RVZ image of it with Dolphin (right-
click the game, Convert File), which needs none.

To update, choose Check for Updates on the launcher's Home (see [Updates](#updates)), or run a
newer setup program yourself: it offers the folder it used last, and keeps your game's
files, your choices and the HD pack. (Version 1.0.0 was called
Starship: a copy in a folder named Starship is updated where it is.) To add or leave out an optional part, run it again and
change them. `SHA256SUMS.txt` on the release lists the programs' checksums. The setup program is
`sb4` with the release's source in it, so it takes `sb4`'s commands too, from a terminal:
`FaceShip-Setup-v1.1.4-windows-x64.exe setup <disc image> --out <folder>` asks its questions
there instead (`--common-key <file>`, `--no-shortcuts`, `--no-steam`, `--no-start`, `--yes` to agree to the
installs beforehand, and `sb4 build`'s options also work). On Windows it is a windowed program,
so start it with `start /wait` in cmd, or `Start-Process -Wait -NoNewWindow` in PowerShell, for
the terminal to wait for it.

Or clone the repository with git (or take the source of a release from its page) and build it
as [Building](#building) says. In a checkout, `target/release/sb4 setup` does all of the above
but the unpacking, with the checkout's own source. In a git checkout the launcher's updates fetch the
new source and build it from your game files (see [Updates](#updates)).

### With RecompLauncher

FaceShip can also be installed with [RecompLauncher](https://recomplauncher.com). A release has a
file for it for each system, `FaceShip-<version>-windows-x64.zip`,
`FaceShip-<version>-linux-x64.tar.gz` and `FaceShip-<version>-macos-arm64.zip`: the setup
program, as `FaceShip`, with [`recomplauncher.json`](recomplauncher.json) beside it, the file that
tells RecompLauncher how to set FaceShip up and start it.

On RecompLauncher's setup screen, pick your copy of the game (and the Wii's common key for an
ISO, WBFS or CISO image), and tick Rust's licence and, on Windows, Microsoft's for its C++ build
tools, with the HD texture pack if you want it and, on Windows, any of the upscaler kits (each
with its maker's licence). It then builds FaceShip in the game's folder with `FaceShip prepare`,
its setup step: setup itself, with no window and no questions. What setup installs first where it
is missing (Rust; on Windows, Microsoft's C++ build tools) is installed only with its licence
ticked: where one is missing and not ticked, the step says which. (What else a system lacks,
setup installs as it does by itself: on Linux the desktop asks for your password where one of
the system's packages is missing, the Vulkan loader say; on macOS Apple's installer of its
command line tools opens.) Play starts the game itself
(`FaceShip play`), without FaceShip's launcher. Its settings, its saves and its log are in the
game's folder (`recompdata`), where RecompLauncher backs the saves up; RecompLauncher installs
each new release and builds it again, and the launcher's own updates are off there.

The two steps are as RecompLauncher's guide for developers describes them, and were tried as it
runs them, on Windows (a wrong file, a whole build, the same again, and a start), but not yet in
RecompLauncher itself, nor on Linux or macOS.

## Building

Windows (or macOS: see [macOS](#macos); or x86-64 Linux: see
[Building on Linux](#building-on-linux)), a Vulkan 1.3 GPU and a stable Rust of 1.99.1 or newer
([rustup](https://rustup.rs); on Windows with the Visual Studio Build Tools' C++ workload, which
rustup offers to install).

```
cargo build --release -p sb4                      # the tools
target/release/sb4 build                          # everything, from extracted/
```

`sb4 build` recompiles the game's code into `game/code`, builds the launcher
(`target/release/sb4-launcher.exe`) and the game (`game/target/release/sb4-game.exe`) with their
icons from your game's files (the ship for the launcher, the save file's icon for the game), and
fetches what you chose of the optional parts below. Each step skips what is already up to date,
and the launcher and the game build side by side (`--sequential` builds one at a time).
At the end it lists what was installed, what was not, and how to add it. The first build takes
a few minutes for the programs, and about 50 minutes more on a fast GPU if you choose the HD pack.

**Optional parts.** Each is your choice: `--hd` or `--no-hd` for the HD texture pack, `--dlss`,
`--fsr` and `--xess` (or `--no-...`) for the upscaler kits. The first build on a terminal asks
once what each is for, how long or how big, and its default (DLSS only where there is an NVIDIA
card); a build with no terminal asks nothing and takes the defaults. The choice is kept in
`hd/choices.txt` for the next build and for the launcher's updates, whose Updates screen has the
HD texture pack and NVIDIA DLSS as rows. Turning a part off never removes what is built or
fetched: a finished pack stays in use, and turning it on again goes on where it stopped. The
launcher also installs, rebuilds and uninstalls the pack itself (Graphics settings, HD textures; Updates, HD Pack):
it says what is there, what making it takes and the models it downloads, asks first, builds
in the background with a bar, and an uninstall frees the room and keeps updates from making it again.
The build uses the same graphics card as the game, so it stops when a game starts (what it made is
kept) and goes on by itself when the game ends.
`sb4 build --dry-run` says what would be built.

**Upscaler kits.** Each is its maker's own program, fetched from the maker's release page into
`hd/kits` (never into the repository), checked against a pinned hash, and optional: AMD FSR
(73 MB; FSR 3.1 upscaling and frame generation on any graphics card, and FSR 4 upscaling on a
Radeon RX 6000 or newer), Intel XeSS (77 MB; any graphics card),
and NVIDIA DLSS (276 MB; the Streamline kit with Ray Reconstruction, frame generation and Reflex;
GeForce RTX cards only). NVIDIA's programs come under NVIDIA's own licences, which are kept with
them in `hd/kits/dlss`, and while DLSS is on in the game, NVIDIA's driver updater runs at each
start and contacts NVIDIA. `sb4 kits --list` lists the kits; `sb4 kits <kit>` fetches one alone.

On Linux (x86-64) the DLSS kit is instead DLSS's own Linux programs from NVIDIA's DLSS SDK
310.9.16 (108 MB; super resolution and Ray Reconstruction, no frame generation), fetched from
`github.com/NVIDIA/DLSS` and pinned the same way. Streamline has no Linux release, so the game runs
them through NGX, which comes with NVIDIA's Linux driver (`libnvidia-ngx.so.1`;
`crates/render/src/kits/dlss_ngx.rs`). NGX starts the driver's updater (`nvidia-ngx-updater`)
too, which by the driver's README downloads newer DLSS from NVIDIA only where the system's NGX
configuration allows it (`allow_ngx_updater` in `nvidia-ngx-conf.json`). FSR 3's frame generation
and XeSS are Windows programs: on Linux they are neither offered nor fetched.

**AMD FSR 4.** Graphics, Upscaler offers "AMD FSR 4" beside "AMD FSR 3.1" on Windows when AMD's FSR kit was
fetched and a Radeon RX 6000 or newer (AMD's words) is among the graphics cards. It is FSR 4.1.2 of AMD's FidelityFX
SDK 2.4.0, a neural network, from the same kit as FSR 3.1 (nothing more
to fetch; it was not offered before only because the game asked the kit which versions it has without telling it the
graphics card). It runs through Vulkan, takes the same render resolutions and frame generation as FSR 3.1, and is the
anti-aliasing too. It has been run here on one Radeon RX 7900 XT and no other card. It costs the graphics card more: at a 3424x1346
window on that card the upscaler takes about 3 ms a picture at every render resolution from Ultra performance to Native
(FSR 3.1: 0.5 ms at Quality), so with path tracing fewer pictures between the game's own may fit. Where the card or its driver
has no FSR 4 or cannot start it, or the kit is not there, or the system is not Windows (Linux and macOS have the game's own
FSR 3.1 passes), FSR 3.1 runs in its place, and the settings page and the game's log say so. `upscaler = "fsr4"` is the
setting's word.

If the checkout is deep, the Windows linker can fail with `LNK1104` (paths over 260 characters):
`sb4 build` then points cargo's intermediate files at a short folder itself, and says when the
folder is too deep to build in at all. It also stops at once, saying what to do, when cargo or
the game files are missing, when the drive is too full, or when the launcher or the game is
still running.

**Gamepads.** Last, `sb4 build` puts `SDL3.dll` beside the game. It is from
[SDL](https://github.com/libsdl-org/SDL) 3.4.22, the official Windows release, downloaded once
into `sdl/` and checked against a pinned SHA-256, under the zlib licence. Through it, PlayStation,
Switch and Steam Controller pads point by turning and by their touchpad, spin with a shake, and
vibrate, a Steam Controller's back buttons and trackpad clicks are read, and its trackpads'
haptics and its grips (vibration and the Wii Remote's speaker) are played. If the
download fails, the build still finishes and those pads are read without these features;
`sb4 sdl` tries again on its own.

**HD texture pack** (optional, as above). Every texture stored in your game files (models, menus, HUD, fonts, effects)
upscaled 4x per side on your GPU by neural networks, with the game's own mipmaps rebuilt to
match, and compressed as BC7 into `hd/pack` (about 1.3 GB). The console's dither is taken out
of each texture first, so the networks do not redraw it as hatching; a copy takes strong lines
from one faithful network and finer detail only where every network draws it, so what one of
them invents (cells on stone, strokes on bark) does not get in; it may sharpen only where the
original has an edge or grain to sharpen, so glows and gradients stay soft; and colour the
networks shifted is put back. No texture is left out for a bad copy: one the networks cannot
draw well gets a gentler copy or a plain smooth enlargement. Only textures of one colour, ones
whose copy would be the same picture, and any the review's list marks to be left as they are
(one the game reads as numbers, where a changed texel would change the effect; the list names
none at present) have no copy in the pack. Nor do the parts of Mii faces: they are kept in the
Mii library's own file, which the builder does not read, and put together while the game runs.
In the game a few more still show their originals: the hundred or so textures whose smaller
mip levels are painted to change with distance (cloud layers, lava, some grass), whose copies
are not finished, and any texture while a draw reads it as numbers and not as a picture (warp
maps, depth). The first build takes about 50 minutes on a fast GPU; `sb4 hd-pack` makes or finishes it alone and picks up where an interrupted
run stopped. The models' weights are downloaded once into `hd/models` and checked against a pinned
SHA-256. The game and the launcher both draw from the pack by default; Settings, Graphics, HD
textures turns it off for both. Like the rest of your game's files, the pack is git-ignored. Four models share
the work:
[4x-PBRify_UpscalerV4](https://github.com/Kim2091/Kim2091-Models) by Kim2091 (CC0), made for
material surfaces (rock, soil, wood, metal), and three of Venomalia's
[HDcube](https://github.com/Venomalia/HDcube) models, trained on GameCube and Wii textures:
4xHDcube3, the faithful one that draws strong lines (outlines, lettering, faces and eyes),
4xHDcubeDigital-A, a second faithful one, and 4xHDcube-Alpha for transparency and font letter
shapes, which keeps cut-out edges and text outlines smooth. `sb4 hd-pack --model <name>` picks
another surface model; `sb4-hd-pack build` also takes `--drawn-model`, `--agreeing-model` and
`--alpha-model`, and `tools/hd-pack/target/release/sb4-hd-pack models` lists them all.

By hand, the same steps are:

```
target/release/sb4 recompile extracted            # generates game/code from your files
target/release/sb4 hd-pack                        # the HD texture pack: hd/pack (optional)
target/release/sb4 kits fsr xess dlss             # the upscaler kits: hd/kits (optional)
cargo build --release -p sb4-launcher             # the launcher: target/release/sb4-launcher.exe
target/release/sb4-launcher --write-game-icon extracted game/app/icon.ico
target/release/sb4-launcher --write-icon extracted launcher/icon.ico
cargo build --release -p sb4-launcher             # the launcher again, now with its icon
cd game && cargo build --release                  # the game: game/target/release/sb4-game.exe
target/release/sb4 sdl                            # SDL3.dll beside the game (from the checkout)
```

### macOS

The macOS port is new: the game has been run through most galaxies on one Mac (an M5 Pro) and to the
start of the first level on another (an M6 Mac mini), so expect rough edges. The app, HDR, Low latency,
fullscreen modes and the GPU load below were tried with small test programs and tests, not yet with
the full game.
It needs an Apple Silicon Mac, a recent stable Rust and Apple's command line tools. Homebrew is not
needed: setup starts the tools' installer where they are missing (macOS shows it in a window of
its own; setup waits for it and goes on by itself), and gets MoltenVK (which draws Vulkan through
Metal) from Khronos' release on GitHub and SDL 3 from SDL's own `.dmg`, checked against the
SHA-256 GitHub lists for each, into `sdl/`. Homebrew's own are used where they are installed. The
game loads MoltenVK itself where there is no Vulkan loader, so no loader is needed. SDL 3 is
optional, for gamepad motion, touchpad and vibration. By hand, with Homebrew:

```
brew install molten-vk sdl3
cargo build --release -p sb4                      # the tools
target/release/sb4 build                          # everything, from extracted/
```

`sb4 build` on a Mac ends by making `target/release/FaceShip.app`: one app with the launcher and
the game, which plays on a Mac without Homebrew, because MoltenVK and SDL (and the Vulkan
loader, where Homebrew has it) are copied into it. Start it by double-clicking it, or with
`open target/release/FaceShip.app`.
`sb4 app` makes it again alone from the programs already built. Its icon is the ship from your
game files. It is signed ad hoc and not notarized, so on another Mac the first start has to be
allowed: System Settings, Privacy & Security, Open Anyway (on macOS 14 and older: right-click,
Open). It asks for the macOS the copied libraries were built for (Homebrew's, on the
Mac that builds it). It says it is a game, which is what macOS gives Game Mode to in fullscreen;
whether it does for the game the launcher starts has not been tried yet. Run
from the app, the game keeps its saves in `~/Library/Application Support/sb4-recomp/nand`, not
inside the app, and the launcher uses that folder too. An app left inside the checkout finds the
checkout for updates and the game files, and an update makes the app again. An app moved to
Applications uses the game folder the settings name, and says that updates need a checkout. The
programs also run on their own as before: `target/release/sb4-launcher` and
`game/target/release/sb4-game`, with their saves in `game/nand`.

`sb4 build` leaves out what is for Windows: the upscaler kits, which are Windows libraries (it
does not ask about them), and the programs' `.ico` icons. For gamepads it copies Homebrew's
`libSDL3.dylib` beside the game (or SDL's own release, which setup downloads); without SDL it goes on,
and the pads are read without motion, touchpad and vibration. `sb4 sdl` does that step alone.
`SB4_SDL3_PATH` names another SDL 3 library, and `SB4_VULKAN_LIB` another Vulkan loader. The HD
texture pack is made on the Mac's GPU, through wgpu onto Metal with WGSL kernels, with the same
models and the same checks (not yet run there since that change).

**HDR** uses EDR, on a screen that can show it: a MacBook Pro's XDR display, a Pro Display XDR,
or an HDR monitor with High Dynamic Range turned on under System Settings, Displays. Elsewhere
the Display page says so and the game stays in SDR. The picture goes out as extended linear
sRGB, so there is no HDR format to choose. A Mac says no nits, so 203 nits stands for the white
of the Mac's own windows, which follows the brightness setting: an automatic paper white makes
the HUD as bright as that white, and 406 makes it twice as bright. In the game the peak is how
far above that white the screen reaches now, which is less the brighter the screen is set; the
launcher, which shows no HDR itself, says the most the screen can reach. Calibrate HDR works as
on Windows.

**Low latency** (Display, under Frame rate, off by default) is the Mac's counterpart of NVIDIA Reflex: the screen
holds two frames and no more, and each frame starts as the one before reaches the screen, so
what you do shows sooner. It is for when the Mac keeps up with the screen; a frame that takes
longer than a refresh drops the rate a step (to 60 on a 120 Hz screen). With VSync off it keeps
one frame ahead of the screen. It needs a MoltenVK that can wait for a present, as Homebrew's
and the app's can. A Boost chosen on Windows is On here.

**Fullscreen** switches the monitor to the resolution and refresh rate you choose together in
the Screen mode list, as exclusive fullscreen does on Windows (a ProMotion screen lists 120, 60,
50 and 48 Hz; a size "at the desktop's rate" keeps the current rate, or the nearest that size has). The monitor keeps that mode only while the game is in front: Cmd+Tab, Cmd+H,
leaving fullscreen (Ctrl+Cmd+F or the green button) and the game's end, even a crash, give the
desktop its mode back. Where the monitor lists no such mode the game plays borderless and says
so in its log. Borderless is the system's own fullscreen at the desktop's mode.

The performance overlay's GPU load on a Mac is the whole graphics card's, marked "GPU (all)"
(macOS keeps no figure for one program), so other apps using it raise it too. Where macOS gives
none, the overlay estimates the game's own, marked "GPU", as before.

**MetalFX** (Graphics, Upscaler) is Apple's own upscaler, part of macOS, and the Mac's
counterpart of DLSS and XeSS: nothing to download. It is given what the other upscalers are
(the picture drawn smaller, depth, motion and the jitter) and runs on the graphics card through
Metal, between the picture's Vulkan work before and after it. It needs a MoltenVK that hands over
its Metal objects (`VK_EXT_metal_objects`), as Homebrew's and the app's do. On a Mac it is the
faster upscaler by far: on an M5 Pro at 3024x1896 MetalFX took 2.2 ms a picture, the game's own
FSR 6.9 (and 13 before its picture was decoded once a pixel).

**Frame interpolation** (frames drawn between the game's) works on a Mac as elsewhere. Apple's
graphics card lowers its clock while it has little to do, so a picture costs two or three times
as much drawn alone at 60 a second as with frames between: the game tries frames between again
after a while whatever a picture seemed to cost, and keeps them where they fit (on that M5 Pro at
1080p, 145 to 160 pictures a second in most galaxies, the game at 60).

**VSync** on a Mac shows fewer pictures than the screen could (40 to 58 a second on that Mac, and
fewer with Low latency on); with it off, the picture keeps up. Not yet known why.

Not on macOS: path tracing (MoltenVK has no ray tracing), DLSS and XeSS and the frame
generation (Windows libraries), and VR. The FSR upscaler is the game's own passes. In the game, Cmd+, opens the settings menu as F2 does,
and Ctrl+Cmd+F switches fullscreen. The settings file is kept in
`~/Library/Application Support/sb4-recomp`.

## Android

There is an app for handhelds and phones (64-bit ARM, Android 13 or newer), begun by Brian Jr as
[FaceShip-Android](https://github.com/BrianJr03/FaceShip-Android). It is this launcher, laid out for a
small screen, with the mods and the settings, and the game can be played on the touch screen or a
gamepad. **It is new in 1.1.4 and has not been tried on a device yet**: the port was played on its
author's, before the app's screens and the touch controls were made anew.

1. Install `FaceShip-v1.1.4-android-arm64.apk` from the Releases page on the device. It holds nothing
   of the game.
2. On a computer with FaceShip installed, make a zip from your copy of the game: the setup program does
   it in a terminal, given the word `android`. It needs Android's NDK beside what setup installed.
3. Copy the zip to the device, and choose it in the app (Game Files, Import Game Bundle).

[android/README.md](android/README.md) says each step in full, and how to build the app yourself.

## Building on Linux

To try the Linux setup on your own PC or a Steam Deck and report back, see [tools/linux-test](tools/linux-test/README.md).

x86-64 Linux, on Wayland or X11, with a Vulkan 1.3 driver (Mesa's RADV or ANV, or NVIDIA's
own) and a stable Rust of 1.99.1 or newer (`sh sb4.sh` offers to install or update it). Building needs nothing from the system's packages: not `pkg-config`,
not libudev's development files (the launcher reads gamepads through SDL, as the game does), and
not a C compiler that works, which a Steam Deck lacks. Some crates the build uses compile C
(bzip2, lzma and the TLS library), so `sh sb4.sh` and the setup program test the system's `cc` by
compiling and linking a small program, and where it cannot, download Zig (ziglang.org, 0.15.2,
checked against its SHA-256) into `toolchain/` and point cargo at it, through `.cargo/config.toml`
(a block between two marked lines, which you may delete to build with the system's compiler
again). That needs no password and touches nothing of the system. The folder must allow programs
to run from it (an SD card mounted `noexec` does not). The game and the launcher need the Vulkan
loader and SDL 3.2 or newer at run time. SDL gives the game its window, sound and gamepads, and
the launcher its sound, its gamepads and the list of screens. Both programs load SDL as they
start, so no ALSA or PipeWire headers are needed: SDL plays through whatever the system uses.

```
sudo apt install libvulkan1 mesa-vulkan-drivers libsdl3-0    # Debian 13, Ubuntu 25.04 and newer
sudo dnf install vulkan-loader mesa-vulkan-drivers SDL3      # Fedora 42 and newer
sudo pacman -S --needed vulkan-icd-loader sdl3               # Arch, with vulkan-radeon, vulkan-intel or nvidia-utils
```

None of that is needed for the build, only to run, and the SDL package not at all: where the
system has no SDL 3 (Ubuntu 24.04), the build puts Debian 13's `libSDL3.so.0` (SDL
3.2.10, from deb.debian.org, checked against its SHA-256) beside the programs, where they look
first. That build of SDL needs `libsndio.so.7`, which Ubuntu, Fedora and Bazzite do not install
(where it does not load, the programs say so in their log and load the system's SDL 3 instead),
and glibc 2.38 or newer: on an older system (Ubuntu 22.04, Debian
12) it does not load, the build says so, and SDL 3 has to be built from its source. On SteamOS nothing is installed into the system at all: its files are read-only and an
update would wipe them.

```
sh sb4.sh build                                   # builds the tools, then everything, from extracted/
```

`sb4.sh` builds `sb4` (fetching the C toolchain first where the system has no working compiler) and runs it; `cargo build --release -p sb4` and `target/release/sb4 build` do
the same. On Linux, `sb4 build` fetches of the upscaler kits only NVIDIA DLSS's Linux programs (on
x86-64, where the player chooses it; FSR 3's, XeSS's and frame generation's kits are Windows
programs, and the FSR upscaler is the game's own) and leaves out SDL3.dll. Each program's icon is a PNG file beside it:
`target/release/sb4-launcher.png` and `game/target/release/sb4-game.png`. Last, the build puts
`sb4-launcher.desktop` and `sb4-game.desktop` in `~/.local/share/applications`, so the launcher
is in the desktop's app menu as FaceShip Launcher, and the game's window has its name and icon.
`--no-desktop` leaves them out. The build also says where the game's SDL 3 is, or that none was
found. The programs are `target/release/sb4-launcher` and `game/target/release/sb4-game`.

What is different from Windows:

- **Graphics.** The AMD FSR 3.1 upscaler is there: the game runs its own passes of it (AMD's
  source, MIT licence), with nothing to download. On an NVIDIA RTX card, DLSS with Ray
  Reconstruction is there where its kit was fetched (on x86-64, run by NVIDIA's driver: see
  *Upscaler kits*). The XeSS row and frame generation are not shown (their kits are Windows
  programs). Path tracing uses the port's own denoiser, or DLSS Ray Reconstruction. Reflex is offered where NVIDIA's driver has `VK_NV_low_latency2`.
- **AMD cards.** Mesa 26.3.0 and 26.3.1 have a driver crash at the title screen, which the game
  works around by itself (it says so in its log). Mesa 26.3.2 or newer does not have it.
- **HDR.** HDR10 works where the desktop offers it to games: KDE Plasma 6 on Wayland, or
  gamescope. Elsewhere the picture is SDR. Linux does not say whether a screen can show HDR, so
  the settings say so. The brightness comes from the settings and the HDR calibration.
- **Windows and screens.** SDL uses Wayland where there is one, else X11
  (`SDL_VIDEO_DRIVER=x11` picks X11). Screens are named as SDL names them.
- **Sound.** The game and the launcher play on the device chosen in the settings, or follow the
  desktop's default device. The console's surround goes to rear speakers where the device has
  them.
- **VR.** The VR server that runs is used: WiVRn, Monado or SteamVR (ALVR through it), a
  Flatpak's too, by its own runtime. Then the runtime the system names as active:
  `active_runtime.x86_64.json` or `active_runtime.json` in `~/.config/openxr/1/`, then in
  `/etc/xdg/openxr/1/`. The VR page's VR server row puts one first; `XR_RUNTIME_JSON` names one
  alone. A contributor has played with WiVRn from Flathub and a Meta Quest 3 (Wayland, an NVIDIA
  GTX 1650 Ti): the theater, Immersive through the title, the file select and levels, and First
  person in levels. Monado and SteamVR on Linux have not been tried.

## Playing

Start `target/release/sb4-launcher.exe` (on Linux and macOS `target/release/sb4-launcher`, which
`sb4 build` on Linux also puts in the desktop's app menu as FaceShip Launcher), pick your game
folder or disc image if it does not find it on its own, set your controls, and press Play. The
launcher stays open while you play. The game can also be started on its own: from `game/`, run
`target/release/sb4-game` (`.exe` on Windows). [PLAN.md](PLAN.md) lists its options.

To start it from Steam (Big Picture, or the Steam Deck's Game Mode), `target/release/sb4 steam`
adds the launcher to Steam as a non-Steam game, for every Steam user on the PC, on Windows and
Linux. Close Steam first (Steam > Exit): while it runs, it writes its own list over the one
added to. Running it again updates the entry instead of adding another, and keeps what you set
on it in Steam.

In the game, F2 opens the settings menu (on macOS also Cmd+,): graphics, sound, controls and the
game's own options, and Quit Game. On a gamepad, press View (Select, Create, −), or press both
sticks in and hold them a moment; on
a real Wii Remote, hold Home; in VR, press both controllers' sticks in and hold them (on Vive
wands and other controllers without sticks, both menu buttons). Settings are kept in one file the
launcher and the game share (on Windows in `%APPDATA%\sb4-recomp`, on Linux in
`~/.config/sb4-recomp`). Where the launcher does not find the game program (a launcher run in a
sandbox, say), `game_program = "<path to sb4-game>"` under `[game]` in that file tells it where
the program is. On a system where the launcher's first start cannot show its message box (on
Linux it needs zenity), `sb4-launcher --game-folder <extracted game folder>` gives it the game's
folder.

**A real Wii Remote.** Under Controls, switch on *Play with a real Wii Remote*, pair the remote
with the computer's Bluetooth and press a button on it. On Windows, as other programs that read
Wii Remotes describe it (not tried here): in Control Panel's Devices and Printers choose Add a
device, hold 1 and 2 on the remote so its lights blink, pick it (it is listed as Nintendo
RVL-CNT-01, a later remote as Nintendo RVL-CNT-01-TR), and when a code is asked for go on
without one (the remote has none that can be typed); a remote paired this way may want pairing
again each time it has been switched off. The remote's
buttons are the game's own, a Nunchuk plugged into it is read, and its shakes and tilts are
yours: the spin is a shake, and the Star Ball and Fluzzard are steered by holding the remote as
the game shows. It points by a sensor bar whose lights are on (the console's own bar with the
console on, a bar with its own power, or two candles a hand apart); say under Controls whether
the bar is above or below the screen. Without a bar the mouse keeps pointing. The keyboard, the
mouse and gamepads go on working beside it, its Home button held a moment opens the settings
menu, and a second remote can be the second player's (Second player, *Wii Remote 2*). To switch a
remote off, hold its power button. This was written to the remote's known protocol and tested
against a simulated remote; a player on Windows has since played with a real remote and Nunchuk
([issue 52](https://github.com/tangerineturtle1/Faceship/issues/52)), paired with a program of its
own for that, WiinUSoft ([PLAN.md](PLAN.md), "A real Wii Remote", says what is and is not checked).
If yours does not work, the game's log (its `[input]` lines) says how far it got: please send it
with your report. On Linux the system's own driver also talks
to a paired remote and the device needs to be readable by your user. On macOS the game finds
and connects the remote itself over Bluetooth, as the Dolphin emulator's macOS build does: it
need not be paired in System Settings. With the setting on, press 1 and 2 together (or the
red button under the battery cover) so its lights blink, and the game's Bluetooth search
should find it within a few seconds. The first time, macOS asks whether FaceShip may use Bluetooth: allow it
(Privacy & Security, Bluetooth). This needs the game run from FaceShip.app, whose Info.plist
says why it uses Bluetooth; a remote that macOS has connected as a HID device itself is read
through SDL instead. The macOS way has not been tried with a real remote at all: its
`[input] Bluetooth:` lines say how far it got (a search, a remote found, the connection, each
of its two channels, the first report).

A texture pack made for the game in the Dolphin emulator's format (a folder of `tex1_...` PNG or
DDS pictures) can be shown too: choose its folder under Graphics in the launcher. Its pictures
come before the HD pack's copies; a texture it has no picture for, or whose file cannot be read,
keeps the HD pack's copy (or the game's own). A pack laid out as Dolphin has it, a folder for
each game ID (`SB4E01`, `SB4P01`, `SB4J01`, `SB4W01`, or `SB4` for any version), is read whole,
as a texture is the same picture in every version: where two folders have a picture for the
same texture, the one of the version you play comes first, then `SB4`. To make one, turn on
Dump textures there (the game then writes each texture it shows to `texture-dump` beside the
settings file, in a folder named for the version, `SB4E01` for instance; a texture another
version dumped already is not dumped again), or write them all at once with
`sb4-hd-pack export <game-folder> <out-folder>`; [PLAN.md](PLAN.md), "Texture packs and texture
dumping", says what is read and what is not. Dumped pictures are game data: keep them out of the
repository.

## Mods

Mods made for Riivolution can be played, as GameBanana's mods for the game come: a folder laid
out as the root of an SD card for Riivolution (`riivolution/*.xml` and the files they name). In
the launcher, Home, Mods lists the mods in the `mods` folder beside the settings file, each
switched on or off for the game's next start (where two replace the same file, the one turned on
first wins), and browses GameBanana's mods for the game, with their pictures, descriptions and
credits. Install takes one with a click: only a file GameBanana's own scan calls clean, from
GameBanana's hosts, with its checksum checked; a zip is unpacked by the launcher, a 7z or rar by
a program of your system's (bsdtar, 7-Zip, unrar or unar), which must be there. The disc's files are never changed:
the game reads a mod's files in their place. A mod can replace the disc's files and add new
ones, change the game's code (its `<memory>` patches, run by a small interpreter) and keep a
save of its own; parts of a file, a whole `main.dol` and Ocarina hooks are not applied, and the
game's log says so (`[mods] not applied: …`). [PLAN.md](PLAN.md), "Mods", has the details.

## Updates

The launcher looks for a new version as it starts (Home, Check for Updates has the settings).

A copy made by the setup program follows releases. Its launcher asks GitHub which release is the
newest, and installs one as you would by hand, with that release's own setup program: it
downloads the program for your system, checks it against the release's `SHA256SUMS.txt`, and
runs it on the copy with its questions answered. It is built on your PC from your own game
files, you can keep playing meanwhile, and the launcher starts again when it is done. (Copies
of 1.1.1 and earlier have no such launcher yet: run a newer setup program once.) A copy
RecompLauncher installed is updated by RecompLauncher.

In a git checkout, the launcher
follows releases (`vMAJOR.MINOR.PATCH` tags on `main`, whose notes it shows), or every new commit
of `main` if you choose nightly. An update fetches the new source into the checkout and builds it
with `sb4 build` from your own game files, keeping your choices of the optional parts. The
launcher holds no password or token: it goes through the git program, signed in as you are.

Nothing about you is sent either way: only the question which versions exist.
See [launcher/README.md](launcher/README.md), "Updates".

## Is it safe?

Only what was checked is written here; [PLAN.md](PLAN.md), "Is it safe? The audit of 16 December
2026", has the numbers.

- **Which Rust.** The stable one from [rust-lang.org](https://www.rust-lang.org), never nightly: the
  code uses no unstable feature. Rust 1.99.1 is the oldest asked for, because 1.96.1, 1.97.1,
  1.98.1 and 1.99.1 are point releases that fixed bugs in the compiler (code it compiled wrongly),
  and the newer the stable release, the fewer such bugs are left in it. Setup, `sb4 build` and
  `sh sb4.sh` update an older Rust that came with rustup (`rustup update stable`) and say what to
  do for any other. The newest stable one is fine, and is what rustup gives. On Windows it is the
  one for Microsoft's tools (`x86_64-pc-windows-msvc`, rustup's default there): where the default
  Rust is for the GNU tools (`x86_64-pc-windows-gnu`), setup and `sb4 build` add rustup's stable
  Rust for Microsoft's tools beside it, and builds use that one.
- **What "unsafe" means.** Rust checks memory use for you, except in blocks marked `unsafe`, where
  the programmer promises it by hand. It is not a label for dangerous software, and not another
  version of Rust: it is part of the stable language, and every program that talks to a graphics
  card, a window system or a C library (Vulkan, SDL, Windows) has such blocks, as the libraries it
  uses do. This project has about 1,200 by hand, and three in ten say in a comment why they are sound.
  They are in the graphics, window, audio, gamepad and system-call code and in the memory the
  recompiled game runs in, and the code that translates the game has about 50,000 more
  (calls between its parts, written by `sb4 recompile`). The crates that read your game's disc
  image and files, the settings, the texture packs and the downloads have none, and the compiler is
  told to refuse any (`#![forbid(unsafe_code)]`); the readers are also tried with damaged and
  hostile files in the tests.
- **What it downloads, and from where.** All over https, from the maker's own page, and each file
  is compared with a fixed SHA-256 (a git object id for AMD's files) before it is used; one that
  does not match is deleted. Rust's installer (static.rust-lang.org, checked against the checksum
  rust-lang.org gives); the upscaler kits you choose, from AMD, Intel and NVIDIA's GitHub pages;
  SDL 3 (libsdl-org's GitHub on Windows and macOS, Debian's package archive on Linux); MoltenVK
  (Khronos' GitHub, macOS); Zig, a C compiler, on a Linux that has none (ziglang.org); the
  upscaling models for the HD pack, from their authors' GitHub pages; the Rust libraries
  (crates.io, locked to exact versions by `Cargo.lock`). For updates, a copy the setup program made asks
  GitHub (api.github.com) for the newest release and downloads its setup program from there, checked
  against the release's SHA-256 list; a git checkout goes through your own `git`. The launcher's Mods screen, while you use it, reads GameBanana's list of the
  game's mods and their pictures (gamebanana.com's API and image host), and Install downloads a
  mod's file from GameBanana's hosts only (after a redirect too), only when GameBanana's own scan
  calls it clean, and keeps it only when its MD5 is the one GameBanana gives: that catches a
  damaged download, but as the checksum comes from the same site as the file, it is no proof of
  who made it. On Linux and macOS setup asks before installing system packages (your system's
  package manager, Homebrew); on Windows, before installing Microsoft's build tools (winget).
- **What it sends.** Nothing but those requests, which carry no account, name or identifier of
  yours (the Mods screen's say they come from FaceShip's launcher, with this repository's
  address). The game has no network code of its own; the launcher's is the Mods screen's and the
  question for a new version, which it asks as it starts until you switch Check at Start off;
  and setup and the build tools fetch the files above. The Discord status is on until
  you switch "Discord status" off on the Game page. While it is on and the Discord app is open on
  the same computer, the game tells that app (over a local pipe or socket, not the internet) the
  level you are in, your stars and your lives, when you began playing, the game's name and the
  game's process number; Discord then shows it on your profile. Off, the game does not even connect
  to Discord.
- **How to check.** `rustc --version`; `git grep -n "https://"` lists every address in the source;
  `cargo tree --locked` lists every library; `git grep -nw unsafe -- crates launcher tools` lists
  every `unsafe` (more lines than there are blocks: functions and comments are among them); the pinned checksums are in `crates/kits/src/lib.rs`, `tools/hd-pack/src/models.rs`
  and `tools/sb4/src/sdl.rs`.

## Status

1.0.0 was the first release. 1.0.1 repaired its setup programs on all three systems, worked around
a crash of one graphics driver on Linux and gave the programs the name FaceShip;
[its release notes](https://github.com/tangerineturtle1/Faceship/releases/tag/v1.0.1) say how far
those repairs were tried.

1.1.4 brings an app for Android, AMD FSR 4 and evenly spaced pictures with path tracing on Radeon
cards on Windows with VSync off (a contributor's work, tried on one card), reads the Steam Controller
as it is, reads an Index controller's grips by how hard they are squeezed, mends a build stopped by a
damaged download by itself, and has the repairs from a reading of the whole code, Change Version from
the launcher among them
([its release notes](https://github.com/tangerineturtle1/Faceship/releases/tag/v1.1.4)).
1.1.3 makes Linux's setup program an AppImage, brings DLSS with Ray Reconstruction to Linux
through NVIDIA's driver, and has fixes for Linux's speed and pictures, gamepads in a VR headset,
the launcher on minimal Linux systems and the Mac's pack builder, and contributors' work for
Qualcomm's Adreno driver and a watch for the game's failures
([its release notes](https://github.com/tangerineturtle1/Faceship/releases/tag/v1.1.3)).
1.1.2 lets a copy the setup program made update itself from its launcher
([its release notes](https://github.com/tangerineturtle1/Faceship/releases/tag/v1.1.2)).
1.1.1 is the first update with new features since 1.0
([its release notes](https://github.com/tangerineturtle1/Faceship/releases/tag/v1.1.1) list them
all; 1.1.0 was tagged the same day and not published: 1.1.1 is that with its headset wipes and
fades and steadier pictures between Ray Reconstruction's):

- all four versions of the game, each in its own languages, and Language: Automatic;
- mods, GameBanana's among them, installed from the launcher;
- a real Wii Remote, and mouse clicks in the game's menus;
- the Immersive and First person views in a VR headset, with comfort settings, and two players
  with one headset;
- path tracing that lights surfaces by what they are made of and runs much faster, with Mario's
  shadow falling straight under him while he is in the air;
- AMD FSR 3.1 on every system, a steadier picture with DLSS and Ray Reconstruction (the stars stay
  in the sky), and many fixes;
- Discord status, and Add to Steam on Windows and Linux.

How far it was tried. On Windows the whole game plays: every mission and world map has been
visited, and each option above was tried in the game ([PLAN.md](PLAN.md) has the measurements).
On Linux, contributors have played with a GPU: on an AMD card to the title screen and the intro
(KDE Plasma 6, and inside gamescope), and on an NVIDIA card in levels, on the monitor and in a
Meta Quest 3 through WiVRn; several of this release's Linux changes are checked by builds and
tests only. On a Mac the game has been run through most galaxies on an M5 Pro, with MetalFX, the
game's own FSR passes and frames drawn between the game's, and by a contributor up to the start
of the first level on an M6 Mac mini. Not yet tried: FSR 4 on any card but a Radeon RX 7900 XT, the
path tracer's new passes for what is seen through on Intel cards and on Linux, the Android app on a
device, a real Wii Remote
on Linux or macOS (players have used one on Windows), Discord status with a real
Discord, Add to Steam with a real Steam client or in the Steam Deck's Game Mode, FaceShip
inside RecompLauncher itself (its two steps were run as it runs them, on Windows), the VR
servers Virtual Desktop, Meta Link, Monado and ALVR, and SteamVR on Linux, the fades and the
wipe over the whole view of the Immersive and First person views in a headset (they were
checked in pictures of what an eye is shown, drawn without one), and the switch to Rust for
Microsoft's tools on a PC whose default Rust is the GNU one.

Known gaps:

- In the HD pack, the textures whose smaller mip levels are painted to change with distance
  (cloud layers, lava, some grass) still show their originals.
- In the Immersive and First person views, some of the game's screen effects are not yet right
  in the headset: wipes the game draws in 3D, and effects it places by where they are on the
  screen.
- On Linux, the game's sound and pads have not been reported on; the HD texture pack builder has
  been run by one contributor (on an AMD card); and HDR needs KDE Plasma 6 on Wayland or
  gamescope.
- On macOS there is no path tracing, DLSS, XeSS or VR: the upscalers are Apple's MetalFX and the
  game's own FSR passes, a Low latency mode stands in for Reflex, and HDR goes through EDR. With
  VSync on, a Mac shows fewer pictures than its screen could (not yet known why: with it off the
  picture keeps up). `sb4 build` makes `FaceShip.app`, which has not yet been tried on another
  Mac.

[PLAN.md](PLAN.md) has the design, the measurements and what is open.

## Contributing

Pull requests are welcome: [CONTRIBUTING.md](CONTRIBUTING.md) says what one needs and how to
try the game without playing it.

## License

FaceShip's own code is free software under the GNU General Public License, version 3 or (at your
option) any later version; see [LICENSE](LICENSE). It covers this project's code only. The game,
its code and its assets belong to their owners and are not part of this repository or its
releases.
