# Galaxy 2 VR: setup

I can't give you the game, so the Frame builds it from your own disc image. You do this once, and again for some updates.

## What you need

- A Steam Frame that's up to date, plugged in, with Steam running and no game open.
- Your own disc image of Super Mario Galaxy 2, the American version (SB4E01), copied to the Frame. ISO, WBFS, CISO, RVZ and WIA all work.
- About 5 GB free besides the disc image, 6.5 GB for an ISO, WBFS or CISO. The game files and the program keep 1.4 GB of it.
- An internet connection for two small things: the library pictures from SteamGridDB, and for an ISO, WBFS or CISO the tool that reads it, [nodtool](https://github.com/encounter/nod) (3 MB). The compilers are in the download.

## Setting it up

Open a terminal on the Frame: Konsole in desktop mode, or SSH. Then:

```sh
cd ~/Downloads
tar xf galaxy2vr-setup-0.1.0-aarch64.tar.gz
Galaxy2VR-Setup/setup.sh "Super Mario Galaxy 2.rvz"
```

It says which of the six steps it's at. Step 5 is the long one, so leave the Frame awake. If it stops for any reason, run the same command again and it goes on from there.

At the end, Galaxy 2 VR is in your Steam library. You can delete the download, the `Galaxy2VR-Setup` folder and your copy of the disc image.

## Updating

Unpack the new download and run its `setup.sh` without a disc image. The game files that are there get used.

If the game doesn't start after an update, it says on the screen what to do. The same words are in `~/.local/share/Galaxy2VR/launch.log`.

## Other versions of the game

I only have the American disc. Setup refuses the European, Japanese and Asian ones unless you add `--untested-region`. I've never built or played those in VR. The Korean one doesn't work.

## If something goes wrong

- `setup.sh status` shows what's done.
- "ran out of memory": close other apps, then add `--jobs 1`.
- Everything setup did is in `~/.local/share/Galaxy2VR/setup.log`.

## Where things are

- `~/Games/Galaxy2VR/app`: the program
- `~/.local/share/Galaxy2VR`: game files, saves (`nand`), settings, logs

To remove all of it, saves too: `~/Games/Galaxy2VR/app/uninstall.sh`. With `--keep-data` it only removes the program.
