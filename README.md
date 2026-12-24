# Galaxy 2 VR

Super Mario Galaxy 2 in VR on the Valve Steam Frame and PC VR (Windows and Linux).
Based on [FaceShip](https://github.com/tangerineturtle1/FaceShip) and [GalaxyFrame](https://github.com/simplysanatori/GalaxyFrame) ([GalaxyQuest](https://github.com/bigmak94/GalaxyQuest)). This is an early version.

The PC versions are new. I haven't tried them with a real headset yet.

## Features

- Diorama view, or a big screen
- 90 or 120 Hz on the Frame
- Smooth turning, faster Star Bits, flick to spin, haptic feedback
- Cutscenes play in the diorama
- Comfort vignette for motion sickness

## How it works

The game runs on the Frame itself, or on your PC for a PC headset. Setup builds it there from your own disc image.
On the Frame, nothing is streamed from a PC.

## Requirements

- Your own Super Mario Galaxy 2 disc image, American version (SB4E01): ISO, WBFS, CISO, RVZ or WIA
- About 5 GB free, 6.5 GB for an ISO, WBFS or CISO
- One of these:
  - a Steam Frame with SteamVR
  - a 64-bit Windows PC with SteamVR or another OpenXR headset app
  - a Linux PC with SteamVR, on Ubuntu 24.04 or anything newer

A PC needs a processor with AVX2 (Intel from 2013, AMD from 2017) and a graphics card with a current Vulkan driver.

## Install

Everything is on [Releases](https://github.com/simplysanatori/Galaxy2VR/releases).

### Steam Frame

1. Download `galaxy2vr-setup-0.1.0-aarch64.tar.gz` and its `.sha256` into `~/Downloads`.
2. Copy your disc image to `~/Downloads` too.
3. With Steam running, no game open and the Frame plugged in, open a terminal (SSH, or Konsole in desktop mode):

   ```sh
   cd ~/Downloads
   sha256sum -c galaxy2vr-setup-0.1.0-aarch64.tar.gz.sha256
   tar xf galaxy2vr-setup-0.1.0-aarch64.tar.gz
   Galaxy2VR-Setup/setup.sh "Super Mario Galaxy 2.rvz"
   ```

   It took under 5 minutes on mine. If it stops, run the last command again.

4. Launch **Galaxy 2 VR** from your Steam library.

### Windows

1. Download `galaxy2vr-setup-0.1.0-windows-x64.zip`, right-click it and pick **Extract All**.
2. Open the `Galaxy2VR-Setup` folder, double-click `Setup.exe` and choose your disc image. If Windows doesn't know the app, pick **More info**, then **Run anyway**.
3. Start SteamVR or your headset's app, then **Galaxy 2 VR** from the desktop or the Start menu.

### Linux PC

1. Download `galaxy2vr-setup-0.1.0-linux-x86_64.tar.gz` into the folder with your disc image.
2. Open a terminal there:

   ```sh
   tar xf galaxy2vr-setup-0.1.0-linux-x86_64.tar.gz
   Galaxy2VR-Setup/setup.sh "Super Mario Galaxy 2.rvz"
   ```

3. Start SteamVR, then **Galaxy 2 VR** from your app menu.

## First run

The game starts on the big screen. For the diorama:

1. Press **Menu** and aim at the VR settings panel.
2. On the **Screen** tab, turn off **Big screen**.

## Controls

| Steam Frame | In the game |
|---|---|
| Left stick | Move |
| **A** | Jump. Hold to skip a cutscene |
| **B** or right trigger | Shoot Star Bits |
| **X**, **Y**, right bumper, or flick | Spin |
| Left trigger | Crouch, ground pound |
| **Menu** or **View** | Pause menu and VR settings |
| Right stick | Turn the diorama |
| Right controller aim | Collect Star Bits, point at menus |

Every setting, and the buttons of [PC controllers](docs/USER_GUIDE.md#pc-controllers), is in the [user guide](docs/USER_GUIDE.md).

## Update

Unpack the new download and run its `setup.sh` or `Setup.exe` without a disc image.

## Uninstall

Quit the game first. On the Frame and Linux this removes your saves too. Add `--keep-data` to keep them.

```sh
~/Games/Galaxy2VR/app/uninstall.sh
```

On Windows it's in **Settings**, **Apps**, and it asks about your saves.

## Troubleshooting

- **The game doesn't start after an update.** Run the new setup.
- **No headset was found.** Start SteamVR or your headset's app first.
- **Setup runs out of memory.** Close other apps and add `--jobs 1`.
- **Heavy scenes stutter.** Lower **Lowest resolution** on the **Display** tab.

## Reporting a problem

Open an [issue](https://github.com/simplysanatori/Galaxy2VR/issues) and say where in the game it happened.
Check `setup.log` and `launch.log`, then attach them. They're in `~/.local/share/Galaxy2VR`, or `%LOCALAPPDATA%\Galaxy2VR` on Windows.

## More

- [User guide](docs/USER_GUIDE.md): all controls and settings
- [Setup guide](steam-frame/SETUP.md)
- [FaceShip's README](README.upstream.md) and [what I changed in FaceShip](vr/UPSTREAM.md), for developers

## Support

Star [FaceShip](https://github.com/tangerineturtle1/FaceShip) first, the game runs on their work.
For more Steam Frame ports: [buy me a coffee](https://ko-fi.com/sana748653).

## Credits

- [simplysanatori](https://github.com/simplysanatori): built Galaxy 2 VR
- [FaceShip](https://github.com/tangerineturtle1/FaceShip): the recompiled game
- [GalaxyQuest](https://github.com/bigmak94/GalaxyQuest) by bigmak94: the VR port GalaxyFrame is based on
- [nod](https://github.com/encounter/nod) by encounter: disc conversion
- [SteamGridDB](https://www.steamgriddb.com/) artists: library art

Unofficial fan project, not affiliated with Nintendo, Valve or the FaceShip authors.

## Licence

[GPL-3.0 or later](LICENSE). Third-party parts keep their own licences: [THIRD_PARTY_NOTICES.md](vr/THIRD_PARTY_NOTICES.md).

## How this was made

I started this project and used AI (Claude) to speed up development. I write, review and fix code by hand all the way through, keep the AI's work checked and reined in, and aim to keep the port as lightweight as possible. I test it on my own Steam Frame.
