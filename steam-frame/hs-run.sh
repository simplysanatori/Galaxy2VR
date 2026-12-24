#!/bin/bash
# Frame side of the guided headset test (installed beside the game).
#   hs-run.sh start STEP SECONDS   gate, test lock, mute, start the Steam entry; returns once the
#                                  game is up. A detached copy of this script then keeps the time
#                                  and puts everything back.
#   hs-run.sh stop                 end the running step now (any moment)
#   hs-run.sh clean STEP           remove the step's files
# The step's settings are in $DATA_DIR/hs/STEP.env (session.env lines) and, if there is one,
# $DATA_DIR/hs/STEP.toml (the whole settings.toml, for this step only; mine comes back after).
# SOUND=1 leaves the volume alone (tests on the Frame are muted otherwise).
SELF=$(readlink -f "$0")
HERE=$(dirname "$SELF")
. "$HERE/app-name.sh"
. "$HERE/gate.sh"
CEF() { python3 -I "$HERE/steam-cef.py" "$@"; }
H=${DATA_DIR:?}/hs
LOCK=${HOME:?}/.cache/frame-test.lock
VOLFILE=$HOME/.cache/${FOLDER:?}-hs.volume
MARK="$FOLDER headset step"
export XDG_RUNTIME_DIR=${XDG_RUNTIME_DIR:-/run/user/$(id -u)}
step_ok() { case $1 in '' | *[!A-Za-z0-9_-]*) echo "hs-run: bad step name '$1'" >&2; exit 2 ;; esac; }
entry() { CEF ours "$APP_DIR/launch.sh" "$(cat "$APP_DIR/appid" 2> /dev/null || echo 0)" "$APP_NAME" | head -n 1; }

# The volume and mute state noted before the step, back as they were.
unmute() {
  [ -f "$VOLFILE" ] || return 0
  local was vol
  was=$(cat "$VOLFILE"); vol=$(printf '%s' "$was" | awk '{print $2}')
  if [ -n "$vol" ]; then
    wpctl set-volume @DEFAULT_AUDIO_SINK@ "$vol"
    case $was in *MUTED*) wpctl set-mute @DEFAULT_AUDIO_SINK@ 1 ;; *) wpctl set-mute @DEFAULT_AUDIO_SINK@ 0 ;; esac
  fi
  rm -f "${VOLFILE:?}"
}
unlock() {
  grep -q "^$MARK " "$LOCK/who" 2> /dev/null || return 0
  rm -f "${LOCK:?}/who"
  rmdir "$LOCK"
}
# Steam's Stop, then a kill of our own processes if that did not do it.
end_game() {
  local id=$1 i
  our_game > /dev/null || return 0
  CEF stop "$id"
  for i in $(seq 1 20); do our_game > /dev/null || return 0; sleep 1; done
  echo "the game did not end in 20 s: killed"
  # shellcheck disable=SC2046
  kill -KILL $(our_game) 2> /dev/null
  sleep 1
}
# Everything a step changed, back.
put_back() {
  rm -f "${DATA_DIR:?}/session.env" "${H:?}/runner.pid"
  if [ -f "$H/settings.bak" ]; then mv -f "$H/settings.bak" "$DATA_DIR/settings.toml"; fi
  unmute
  unlock
}
runner() { # the pid of the running step's script, if it is still that
  local p
  p=$(cat "$H/runner.pid" 2> /dev/null) || return 1
  tr '\0' ' ' < "/proc/$p/cmdline" 2> /dev/null | grep -q "hs-run.sh _run" && echo "$p"
}

[ "$(uname -m)" = aarch64 ] || [ -n "$G2F_ANY_ARCH" ] || { echo "hs-run: this runs on the Steam Frame (aarch64)" >&2; exit 1; }

case ${1:-} in
start)
  step_ok "$2"
  case $3 in '' | *[!0-9]*) echo "usage: $0 start STEP SECONDS" >&2; exit 2 ;; esac
  [ "$3" -le 450 ] || { echo "start: a step is 450 s at most (the test lock is 10 minutes)" >&2; exit 2; }
  [ -f "$H/$2.env" ] || { echo "start: no $H/$2.env" >&2; exit 1; }
  [ -x "$APP_DIR/launch.sh" ] || { echo "start: not installed" >&2; exit 1; }
  [ -f "$DATA_DIR/game/sys/main.dol" ] || { echo "start: no game files in $DATA_DIR/game" >&2; exit 1; }
  gate start || exit 1
  ! pgrep -x 'sb4-game|galaxyframe|halo|metroid_prime_p|PrimedGun|trl_vr|wineserver' > /dev/null || { echo "start: another game is running" >&2; exit 1; }
  CEF ping || { echo "start: Steam is not reachable" >&2; exit 1; }
  ID=$(entry)
  [ -n "$ID" ] || { echo "start: no Steam entry (install.sh)" >&2; exit 1; }
  mkdir -p "$HOME/.cache"
  mkdir "$LOCK" 2> /dev/null || { echo "start: test lock held: $(cat "$LOCK/who" 2> /dev/null)" >&2; exit 1; }
  echo "$MARK $2 until $(date -d "+$(($3 + 90)) sec" +%H:%M)" > "$LOCK/who"
  : > "$H/status"
  setsid nohup "$SELF" _run "$2" "$3" "$ID" > "$H/$2.run.log" 2>&1 < /dev/null &
  for _ in $(seq 1 90); do
    case $(cat "$H/status" 2> /dev/null) in
    up) echo "start: $2 is up; it stops itself after $3 s"; exit 0 ;;
    failed) echo "start: failed:"; cat "$H/$2.run.log"; exit 1 ;;
    esac
    sleep 1
  done
  echo "start: no answer in 90 s; run stop" >&2
  exit 1
  ;;
_run)
  STEP=$2 SECS=$3 ID=$4
  step_ok "$STEP"
  up=
  finish() {
    trap '' TERM INT HUP
    end_game "$ID"
    put_back
    echo "$(date +%T) step $STEP over"
    if [ -n "$up" ]; then echo done > "$H/status"; else echo failed > "$H/status"; fi
  }
  trap finish EXIT
  trap 'exit 130' TERM INT HUP
  echo $$ > "$H/runner.pid"
  if [ -z "$SOUND" ]; then
    wpctl get-volume @DEFAULT_AUDIO_SINK@ > "$VOLFILE" || { echo "cannot read the volume"; rm -f "${VOLFILE:?}"; exit 1; }
    wpctl set-mute @DEFAULT_AUDIO_SINK@ 1
    wpctl set-volume @DEFAULT_AUDIO_SINK@ 0
  fi
  # A step starts from an empty save of its own; the install's saves are not used.
  rm -rf "${H:?}/${STEP:?}.nand"
  mkdir -p "$H/$STEP.nand" "$DATA_DIR/vr"
  if [ -f "$H/$STEP.toml" ]; then
    touch "$DATA_DIR/settings.toml"
    # One left by a step that was lost is the real one.
    [ -f "$H/settings.bak" ] || cp "$DATA_DIR/settings.toml" "$H/settings.bak"
    cp "$H/$STEP.toml" "$DATA_DIR/settings.toml"
  fi
  { cat "$H/$STEP.env"; echo "G2F_NAND=$H/$STEP.nand"; } > "$DATA_DIR/session.env"
  CEF run "$ID" || exit 1
  for _ in $(seq 1 60); do our_game > /dev/null && break; sleep 1; done
  our_game > /dev/null || { echo "the game did not start in 60 s"; exit 1; }
  up=1
  echo up > "$H/status"
  echo "$(date +%T) game up"
  end=$((SECONDS + SECS))
  while [ "$SECONDS" -lt "$end" ]; do
    our_game > /dev/null || { echo "$(date +%T) the game ended by itself"; break; }
    sleep 1
  done
  ;;
stop)
  if P=$(runner); then
    kill -TERM "$P"
    for _ in $(seq 1 40); do kill -0 "$P" 2> /dev/null || break; sleep 1; done
    ! kill -0 "$P" 2> /dev/null || { echo "stop: the step's script is still running (pid $P)" >&2; exit 1; }
  elif [ -f "$VOLFILE" ] || grep -q "^$MARK " "$LOCK/who" 2> /dev/null; then
    # A step whose script was lost: put things back by hand.
    ID=$(entry)
    [ -z "$ID" ] || end_game "$ID"
    put_back
  else
    echo "stop: no step is running"
    exit 0
  fi
  ! our_game > /dev/null || { echo "stop: the game is still running" >&2; exit 1; }
  echo "stop: done"
  ;;
clean)
  step_ok "$2"
  s=$2
  ! runner > /dev/null || { echo "clean: a step is running; stop it first" >&2; exit 1; }
  rm -rf "${H:?}/${s:?}.nand"
  rm -f "${H:?}/${s:?}.env" "${H:?}/${s:?}.toml" "${H:?}/${s:?}.run.log" "${DATA_DIR:?}/session.env"
  echo "clean: $s"
  ;;
*) echo "usage: $0 start STEP SECONDS | stop | clean STEP" >&2; exit 2 ;;
esac
