#!/bin/bash
# The Steam entry runs this (from GalaxyFrame's galaxyframe.sh). Everything the game keeps is in
# $DATA_DIR: game/ (copied separately), nand/ (saves), settings.toml, vr/ (VR settings, the
# library's log, shader caches), crashes/, launch.log (this output), vrtiming.log.
HERE=$(dirname "$(readlink -f "$0")")
. "$HERE/app-name.sh"
mkdir -p "$DATA_DIR/vr" "$DATA_DIR/nand"
exec > "$DATA_DIR/launch.log" 2>&1
echo "$(date '+%F %T') $APP_NAME, $(head -n 1 "$HERE/BUILD-INFO" 2> /dev/null), appid ${SteamAppId:-unset}"

# On the screen for two minutes, with what the system has for it.
tell() {
  if command -v zenity > /dev/null; then
    timeout 120 env -u LD_PRELOAD -u LD_LIBRARY_PATH zenity --error --width=900 --title="$APP_NAME" --text="<span size=\"x-large\">$1</span>" || true
  elif command -v kdialog > /dev/null; then timeout 120 kdialog --title "$APP_NAME" --error "$1" || true
  elif command -v notify-send > /dev/null; then notify-send "$APP_NAME" "$1" || true
  fi
}
# What stops the game before it has a picture: in the log, and on the screen.
stop() { # <exit code> <words>
  echo "not starting: $2"
  tell "$2"
  exit "$1"
}

# The game setup.sh built has to be the one these files are for.
if [ "$(cat "$HERE/kit.fingerprint" 2> /dev/null)" != "$(head -n 1 "$HERE/game.fingerprint" 2> /dev/null)" ]; then
  stop 78 "The game and the installed version don't match. Run setup.sh again."
fi

# Test settings for one launch (Steam passes no environment or arguments of its own): VAR=value
# lines in session.env. Used once, so a test that died cannot change the next launch.
if [ -f "$DATA_DIR/session.env" ]; then
  echo "session.env:"; cat "$DATA_DIR/session.env"
  set -a; . "$DATA_DIR/session.env"; set +a
  rm -f "$DATA_DIR/session.env"
fi

# SteamVR's per-app settings, every launch: SteamVR has dropped them before, and without them the
# display ran at 72 Hz with throttling and motion smoothing (GalaxyFrame).
# The panel's Refresh rate, in the [headset] part of settings.toml.
if [ -n "$FRAME" ]; then
HZ=${GQ_REFRESH_HZ:-$(awk -F= '/^\[/ { on = $0 ~ /^\[headset\]/ } on && $1 ~ /^[ \t]*refresh_rate[ \t]*$/ { print int($2) }' "$DATA_DIR/settings.toml" 2> /dev/null)}
case "$HZ" in 90 | 120) ;; *) HZ=120 ;; esac
echo "refresh rate asked of SteamVR: $HZ Hz"
VRCMD=${G2F_VRCMD:-/opt/steamvr/bin/linuxarm64/vrcmd}
if [ -n "$SteamAppId" ] && [ -x "$VRCMD" ]; then
  for kv in preferredRefreshRate=$HZ framesToThrottle=0 additionalFramesToPredict=0 motionSmoothingOverride=2; do
    "$VRCMD" --set-settings-int "steam.app.$SteamAppId.${kv%=*}" "${kv#*=}" > /dev/null 2>&1 || echo "could not set SteamVR's ${kv%=*}"
  done
fi
fi

GAME=${G2F_GAME:-$DATA_DIR/game}
NAND=${G2F_NAND:-$DATA_DIR/nand}
[ -f "$GAME/sys/main.dol" ] || stop 1 "The game files are missing. Run setup.sh with your disc image."
[ -f "$DATA_DIR/settings.toml" ] || : > "$DATA_DIR/settings.toml"
mkdir -p "$NAND"

# SteamVR's compositor timing, a line a second, and Steam's performance log (as GalaxyFrame).
VRT_PID=
touch "$DATA_DIR/.session-start" 2> /dev/null
if [ "${GQ_VRTIMING:-1}" != 0 ] && command -v python3 > /dev/null 2>&1 && [ -f /opt/steamvr/bin/linuxarm64/libopenvr_api.so ]; then
  [ -f "$DATA_DIR/vrtiming.log" ] && mv -f "$DATA_DIR/vrtiming.log" "$DATA_DIR/vrtiming.log.prev"
  env -u LD_LIBRARY_PATH python3 -I "$HERE/vrtiming.py" 86400 "$DATA_DIR/vrtiming.log" > /dev/null 2>&1 &
  VRT_PID=$!
fi

# Not exec: this stays to stop the logger. A signal (Steam stopping the app) goes on to the game,
# which ends the headset session and writes the save. G2F_ARGS: a test's options, split on spaces.
cd "$DATA_DIR" || exit 1
# shellcheck disable=SC2086
"$HERE/sb4-game" --vr --disc "$GAME" --nand "$NAND" --settings "$DATA_DIR/settings.toml" $G2F_ARGS "$@" &
GAME_PID=$!
trap 'kill -TERM "$GAME_PID" 2> /dev/null' TERM INT HUP
rc=0
while kill -0 "$GAME_PID" 2> /dev/null; do  # a signal interrupts wait before the game is gone
  wait "$GAME_PID"
  rc=$?
done
trap - TERM INT HUP
echo "$(date '+%F %T') game ended, status $rc"
if [ -z "$FRAME" ] && [ $rc != 0 ] && ! grep -q '^XR session state' "$DATA_DIR/launch.log"; then
  if grep -qE 'xr(CreateInstance|GetSystem|EnumerateInstanceExtensionProperties)[(].*failed' "$DATA_DIR/launch.log"; then
    tell "No headset was found. Start SteamVR or your headset's app, then start the game again."
  else
    tell "The game stopped before it reached the headset. What happened is in $DATA_DIR/launch.log"
  fi
fi

[ -n "$VRT_PID" ] && kill "$VRT_PID" 2> /dev/null
PERF=${GQ_PERFCRITERIA:-$HOME/.local/share/Steam/logs/perfcriteria.txt}
if [ -f "$PERF" ] && [ "$PERF" -nt "$DATA_DIR/.session-start" ]; then
  cp -f "$PERF" "$DATA_DIR/perfcriteria.txt" 2> /dev/null
fi
exit $rc
