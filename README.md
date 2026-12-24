# Galaxy 2 VR

Super Mario Galaxy 2 in VR on the Valve Steam Frame.
Based on [FaceShip](https://github.com/tangerineturtle1/FaceShip) and [GalaxyFrame](https://github.com/simplysanatori/GalaxyFrame) ([GalaxyQuest](https://github.com/bigmak94/GalaxyQuest)). This is an early version.

PC VR (Windows and Linux) builds too, but has no installer yet.

## Features

- Diorama view, or a big screen
- 90 or 120 Hz
- Smooth turning, faster Star Bits, flick to spin, haptic feedback
- Cutscenes play in the diorama
- Comfort vignette for motion sickness

## How it works

The game runs on the Frame itself, in SteamVR. Setup builds it there from your own disc image.
Nothing is streamed from a PC.

## Requirements

- A Steam Frame with SteamVR and about 5 GB free (6.5 GB for an ISO, WBFS or CISO)
- Your own Super Mario Galaxy 2 disc image, American version (SB4E01): ISO, WBFS, CISO, RVZ or WIA
- A terminal on the Frame: SSH, or Konsole in desktop mode

## Install

1. Download `galaxy2vr-setup-0.1.0-aarch64.tar.gz` and its `.sha256` from [Releases](https://github.com/simplysanatori/Galaxy2VR/releases) into `~/Downloads`.
2. Copy your disc image to `~/Downloads` too.
3. With Steam running, no game open and the Frame plugged in:

   ```sh
   cd ~/Downloads
   sha256sum -c galaxy2vr-setup-0.1.0-aarch64.tar.gz.sha256
   tar xf galaxy2vr-setup-0.1.0-aarch64.tar.gz
   Galaxy2VR-Setup/setup.sh "Super Mario Galaxy 2.rvz"
   ```

   It took under 5 minutes on mine. If it stops, run the last command again.

4. Launch **Galaxy 2 VR** from your Steam library.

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

Every setting is in the [user guide](docs/USER_GUIDE.md).

## Update

Unpack the new download and run its `setup.sh` without a disc image.

## Uninstall

Quit the game first. This removes your saves too. Add `--keep-data` to keep them.

```sh
~/Games/Galaxy2VR/app/uninstall.sh
```

## Troubleshooting

- **The game doesn't start after an update.** Run the new `setup.sh`.
- **Setup runs out of memory.** Close other apps and add `--jobs 1`.
- **Heavy scenes stutter.** Lower **Lowest resolution** on the **Display** tab.

## Reporting a problem

Open an [issue](https://github.com/simplysanatori/Galaxy2VR/issues) and say where in the game it happened.
Check `setup.log` and `launch.log` in `~/.local/share/Galaxy2VR`, then attach them.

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
