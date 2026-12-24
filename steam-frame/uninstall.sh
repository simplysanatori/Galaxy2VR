#!/bin/bash
# Removes this app and nothing else: its Steam entry (found by the program it runs), the program,
# its data folder (game files, saves, settings, logs), SteamVR's section for its app id and what
# Steam keeps under that id. Steam must be running; without it nothing is removed.
#   uninstall.sh [--keep-data]
set -e
HERE=$(cd "$(dirname "$0")" && pwd)
. "$HERE/app-name.sh"
. "$HERE/gate.sh"
CEF() { python3 -I "$HERE/steam-cef.py" "$@"; }
KEEP=
case "${1:-}" in --keep-data) KEEP=1 ;; "") ;; *) echo "usage: $0 [--keep-data]" >&2; exit 2 ;; esac
[ "$(uname -m)" = aarch64 ] || [ -n "$G2F_ANY_ARCH" ] || { echo "uninstall: this is for the Steam Frame (aarch64)" >&2; exit 1; }
gate uninstall
! our_game > /dev/null || { echo "uninstall: the game is running; quit it first" >&2; exit 1; }
CEF ping || { echo "uninstall: Steam is not reachable; start Steam and run this again (nothing removed)" >&2; exit 1; }

EXE=$APP_DIR/launch.sh
OLD=$(cat "$APP_DIR/appid" 2> /dev/null || true)
IDS=$(CEF ours "$EXE" "${OLD:-0}" "$APP_NAME")
for id in $IDS; do
  CEF remove "$id"
  echo "removed the Steam entry (appid $id)"
done
# The remembered id counts too if no entry has it any more (removed by hand in Steam).
if [ -n "$OLD" ] && ! printf '%s\n' "$IDS" | grep -qx "$OLD"; then
  GONE=$(CEF exists "$OLD")
  if [ "$GONE" = no ]; then IDS="$IDS $OLD"; else echo "appid $OLD now belongs to another entry; left alone"; fi
fi

STEAM=$HOME/.local/share/Steam
VRSETTINGS=$HOME/.config/openvr/config/steamvr.vrsettings
for id in $IDS; do
  case $id in '' | *[!0-9]*) continue ;; esac
  rm -rf "${STEAM:?}/steamapps/compatdata/${id:?}" "${STEAM:?}/steamapps/shadercache/${id:?}"
  for g in "$STEAM"/userdata/*/config/grid; do
    [ -d "$g" ] || continue
    for suffix in "" p _hero _logo _icon; do
      for art in png jpg jpeg ico json; do
        rm -f "${g:?}/${id:?}$suffix.$art"
      done
    done
  done
  if [ -f "$VRSETTINGS" ]; then
    python3 -I - "$VRSETTINGS" "steam.app.$id" << 'PY' || echo "warning: could not edit $VRSETTINGS"
import json, os, sys
path, key = sys.argv[1], sys.argv[2]
with open(path) as f:
    data = json.load(f)
if data.pop(key, None) is not None:
    with open(path + '.new', 'w') as f:
        json.dump(data, f, indent=3)
    os.replace(path + '.new', path)
    print("removed SteamVR's section " + key)
PY
    ! pgrep -x vrserver > /dev/null || echo "note: SteamVR is running and may write a section for $id back"
  fi
done

rm -f "${HOME:?}/.cache/${FOLDER:?}-hs.volume"
if [ -n "$KEEP" ]; then
  echo "kept $DATA_DIR"
else
  rm -rf "${DATA_DIR:?}"
  echo "removed $DATA_DIR"
fi
rm -rf "${APP_DIR:?}"
rmdir "$HOME/Games/$FOLDER" 2> /dev/null || true
echo "removed $APP_DIR"
