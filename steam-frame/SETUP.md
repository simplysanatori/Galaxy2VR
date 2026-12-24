# Galaxy 2 VR: setup

I can't give you the game, so setup builds it from your own disc image, on the Frame or on your PC. You do this once, and again for some updates.

## What you need

- One of these, with no game open:
  - a Steam Frame that's up to date, plugged in, with Steam running
  - a 64-bit Windows PC
  - a Linux PC on Ubuntu 24.04 or anything newer
- Your own disc image of Super Mario Galaxy 2, the American version (SB4E01), copied there. ISO, WBFS, CISO, RVZ and WIA all work.
- About 5 GB free besides the disc image, 6.5 GB for an ISO, WBFS or CISO. The game files and the program keep 1.4 GB of it.
- On the Frame and Linux, an internet connection for an ISO, WBFS or CISO: setup fetches the tool that reads it, [nodtool](https://github.com/encounter/nod) (3 MB). The Frame also gets its library pictures from SteamGridDB. The compilers are in the download.

## Steam Frame and Linux

Open a terminal. On the Frame that's Konsole in desktop mode, or SSH. Then, with the name of your download:

```sh
cd ~/Downloads
tar xf galaxy2vr-setup-0.1.0-aarch64.tar.gz
Galaxy2VR-Setup/setup.sh "Super Mario Galaxy 2.rvz"
```

It says which of the six steps it's at. Step 5 is the long one, so leave the Frame awake. If it stops for any reason, run the same command again and it goes on from there.

At the end, Galaxy 2 VR is in your Steam library, or in your app menu on a Linux PC. You can delete the download, the `Galaxy2VR-Setup` folder and your copy of the disc image.

## Windows

Right-click the zip and pick **Extract All**, then double-click `Setup.exe` in the `Galaxy2VR-Setup` folder and choose your disc image. I don't have a certificate for my programs, so Windows may say it doesn't know the app: **More info**, then **Run anyway**.

It has the same six steps, with a percentage for the long one. If it stops, start `Setup.exe` again. At the end, Galaxy 2 VR is on your desktop and in the Start menu.

## Updating

Unpack the new download and run its setup without a disc image. The game files that are there get used.

If the game doesn't start after an update, it says on the screen what to do.

## Other versions of the game

I only have the American disc. Setup refuses the European, Japanese and Asian ones unless you add `--untested-region`. I've never built or played those in VR. The Korean one doesn't work.

## If something goes wrong

- `setup.sh status` shows what's done.
- "ran out of memory": close other apps, then add `--jobs 1`. On Windows, start `Setup.exe` from a terminal for that.
- "No headset was found": start SteamVR or your headset's app before the game.
- Everything setup did is in `setup.log`, and what the game said in `launch.log`, both in the folder below.

## Where things are

- `~/Games/Galaxy2VR/app`: the program
- `~/.local/share/Galaxy2VR`: game files, saves (`nand`), settings, logs
- Windows: all of it in `%LOCALAPPDATA%\Galaxy2VR`

To remove all of it, saves too: `~/Games/Galaxy2VR/app/uninstall.sh`. With `--keep-data` it only removes the program. On Windows it's in Settings, Apps.
