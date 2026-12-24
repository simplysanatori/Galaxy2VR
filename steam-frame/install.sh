#!/bin/bash
# Installs the folder this script is in (made by build.sh) on the Frame: the program into
# ~/Games/<folder>/app and one Steam library entry. Steam must be running. On a PC: an entry in the
# app menu, and Steam isn't asked. The game files are not
# part of it: they go to ~/.local/share/<folder>/game separately (to-frame.sh game).
set -e
HERE=$(cd "$(dirname "$0")" && pwd)
. "$HERE/app-name.sh"
. "$HERE/gate.sh"
CEF() { python3 -I "$HERE/steam-cef.py" "$@"; }

gate install
! our_game > /dev/null || { echo "install: the game is running; quit it first" >&2; exit 1; }
for f in sb4-game libgalaxyvr.so libgq_glsl.so libopenxr_loader.so.1 launch.sh; do
  [ -f "$HERE/$f" ] || { echo "install: $f is not in $HERE (run it from a folder build.sh made)" >&2; exit 1; }
done
EXE=$APP_DIR/launch.sh
if [ -n "$FRAME" ]; then
CEF ping || { echo "install: Steam is not reachable; start Steam and run this again" >&2; exit 1; }

# The entry is looked up first, so nothing is copied when the name is another app's.
OLD=$(cat "$APP_DIR/appid" 2> /dev/null || true)
IDS=$(CEF ours "$EXE" "${OLD:-0}" "$APP_NAME")
ID=$(printf '%s\n' "$IDS" | head -n 1)
if [ -z "$ID" ]; then
  TAKEN=$(CEF named "$APP_NAME")
  [ -z "$TAKEN" ] || { echo "install: Steam already has a \"$APP_NAME\" entry that runs something else; nothing done" >&2; exit 1; }
fi
fi

mkdir -p "$APP_DIR" "$DATA_DIR/vr"
# What setup.sh built the game from (launch.sh compares the two). The game's comes last: an install
# that stops half-way doesn't start. My own builds have neither.
rm -f "$APP_DIR/game.fingerprint" "$APP_DIR/kit.fingerprint"
# Each file is put in place in one step.
for f in kit.fingerprint sb4-game libgalaxyvr.so libgq_glsl.so libopenxr_loader.so.1 libSDL3.so.0 launch.sh app-name.sh gate.sh uninstall.sh \
         steam-cef.py hs-run.sh vrtiming.py BUILD-INFO LICENSE THIRD_PARTY_NOTICES.md game.fingerprint; do
  [ -f "$HERE/$f" ] || continue
  cp "$HERE/$f" "$APP_DIR/$f.new"
  mv -f "$APP_DIR/$f.new" "$APP_DIR/$f"
done
chmod +x "$APP_DIR/sb4-game" "$APP_DIR/launch.sh" "$APP_DIR/uninstall.sh"
[ ! -f "$APP_DIR/hs-run.sh" ] || chmod +x "$APP_DIR/hs-run.sh"
# A shader cache seed from the desktop (warm-shaders.sh), unless there is a cache already.
if [ -f "$HERE/spirv.bin" ] && [ ! -e "$DATA_DIR/vr/spirv.bin" ]; then
  cp "$HERE/spirv.bin" "$DATA_DIR/vr/spirv.bin"
  echo "placed the shader cache seed"
fi

if [ -z "$FRAME" ]; then
  mkdir -p "$APP_DIR/art" "${MENU_ENTRY%/*}"
  cp "$HERE/art/icon.png" "$APP_DIR/art/"
  printf '[Desktop Entry]\nType=Application\nName=%s\nExec="%s"\nIcon=%s\nCategories=Game;\nTerminal=false\n' \
    "$APP_NAME" "$EXE" "$APP_DIR/art/icon.png" > "$MENU_ENTRY"
  echo "added \"$APP_NAME\" to the app menu"
  echo "installed in $APP_DIR; game files go in $DATA_DIR/game"
  exit 0
fi

if [ -n "$ID" ]; then
  CEF set "$ID" "$EXE" "$APP_DIR"
  echo "updated the Steam entry (appid $ID)"
else
  ID=$(CEF add "$APP_NAME" "$EXE" "$APP_DIR")
  echo "added the Steam entry \"$APP_NAME\" (appid $ID)"
fi
printf '%s\n' "$ID" > "$APP_DIR/appid"
if [ -d "$HERE/art" ]; then
  mkdir -p "$APP_DIR/art"
  cp "$HERE"/art/*.png "$HERE/art/CREDITS.md" "$APP_DIR/art/"
  python3 -I "$HERE/get-art.py" "$APP_DIR/art" || true
  CEF art "$ID" "$APP_DIR/art" || echo "warning: could not set the library pictures"
fi

# 120 Hz, no throttling, no motion smoothing (launch.sh sets them again at each start).
VRCMD=${G2F_VRCMD:-/opt/steamvr/bin/linuxarm64/vrcmd}
if [ -x "$VRCMD" ]; then
  for kv in preferredRefreshRate=120 framesToThrottle=0 additionalFramesToPredict=0 motionSmoothingOverride=2; do
    "$VRCMD" --set-settings-int "steam.app.$ID.${kv%=*}" "${kv#*=}" > /dev/null 2>&1 || echo "warning: could not set SteamVR's ${kv%=*}"
  done
fi
echo "installed in $APP_DIR; game files go in $DATA_DIR/game"
