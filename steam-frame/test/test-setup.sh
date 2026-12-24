#!/bin/bash
# setup.sh from a kit make-kit.sh made, in a pretend HOME with a stand-in for Steam.
#   steam-frame/test/test-setup.sh KIT IMAGE SCRATCH [quick|full]
# KIT: the Galaxy2VR-Setup folder for this processor. IMAGE: my disc image. SCRATCH: a new or empty folder.
# quick: everything it refuses, and the game files. full: then the whole build, stopped once
# in the middle (4 GB, and the time of a build).
# IMAGE can be an encrypted ISO: then nodtool is fetched. OTHER=<image of another game> adds its
# refusal. SETUP_ARGS: more options for the build. ONLINE=1: without the compilers that came along.
SF=$(cd "$(dirname "$0")/.." && pwd)
[ $# -ge 3 ] && [ -f "$1/setup.sh" ] && [ -f "$2" ] || { sed -n '2,9p' "$0" >&2; exit 2; }
IMAGE=$(realpath "$2") T=$3 MODE=${4:-quick}
mkdir -p "$T" && [ -z "$(ls -A "$T")" ] || { echo "test: $T is not empty" >&2; exit 1; }
T=$(cd "$T" && pwd)
cp -r "$1" "$T/kit folder"   # a space in the path, on purpose
K="$T/kit folder"
fails=0
ok() { echo "ok   $*"; }
bad() { echo "FAIL $*"; fails=$((fails + 1)); }
check() { local d=$1; shift; if "$@" > /dev/null 2>&1; then ok "$d"; else bad "$d"; fi; }
REALHOME=$HOME
export HOME=$T/home
mkdir -p "$HOME" "$T/bin"
echo '{"next": 3000000001, "apps": []}' > "$T/steam.json"
cat > "$T/bin/pgrep" << P
#!/bin/sh
case "\$*" in
  *"$T"*) exec /usr/bin/pgrep "\$@" ;;
  *ppId=*) test -e "$T/appid-running" ;;
  *) false ;;
esac
P
chmod +x "$T/bin/pgrep"
export PATH=$T/bin:$PATH G2F_VRCMD=/nonexistent G2F_ANY_ARCH=1 GQ_NO_SGDB=1
node "$SF/test/fake-steam.js" "$T/steam.json" "$T/port" > "$T/steam.log" 2>&1 &
STEAM_PID=$!
trap 'kill $STEAM_PID 2> /dev/null' EXIT
for _ in $(seq 1 100); do [ -s "$T/port" ] && break; sleep 0.1; done
[ -s "$T/port" ] && [ "$(cat "$T/port")" != 8080 ] && [ "$HOME" != "$REALHOME" ] || { echo "test: no stand-in" >&2; exit 1; }
export G2F_CEF=127.0.0.1:$(cat "$T/port")
[ -z "$ONLINE" ] || rm -rf "${K:?}/downloads"
. "$K/app/app-name.sh"
WORK=$DATA_DIR/setup

refuses() { # <what> <words it says> <setup.sh options...>
  local what=$1 words=$2; shift 2
  if "$K/setup.sh" "$@" > "$T/said" 2>&1; then bad "$what: it went on"; return; fi
  if grep -q -- "$words" "$T/said"; then ok "$what: $(grep -m 1 'stopped:' "$T/said" | cut -d: -f2-)"; else bad "$what"; cat "$T/said"; fi
}
refuses "no disc image" "which disc image"
refuses "a file that isn't there" "can't read" "$T/none.rvz"
echo hello > "$T/text.rvz"
refuses "a file that isn't a disc" "isn't a disc image" "$T/text.rvz"
[ -z "$OTHER" ] || refuses "another game" "is another game" "$OTHER"
refuses "an option it doesn't know" "don't know the option" --fast "$IMAGE"
mkdir -p "$HOME/.cache"; touch "$HOME/.cache/headset-in-use"
refuses "the headset on hold" "nothing done" "$IMAGE"
rm "${HOME:?}/.cache/headset-in-use"; touch "$T/appid-running"
refuses "a game running" "quit the game" "$IMAGE"
rm "${T:?}/appid-running"
G2F_CEF=127.0.0.1:1 refuses "no Steam" "Start Steam" "$IMAGE"
cp "$K/setup.sh" "$T/setup.sh"
sed -i 's/MB_MIN=[0-9]*/MB_MIN=99999999/' "$K/setup.sh"; refuses "too little memory" "not enough free memory" "$IMAGE"
sed 's/MB_GAME=[0-9]*/MB_GAME=99999999/' "$T/setup.sh" > "$K/setup.sh"; refuses "too little room" "not enough room" "$IMAGE"
cp "$T/setup.sh" "$K/setup.sh"
cp "$K/kit/kit.txt" "$T/kit.txt"
echo >> "$K/kit/src/game/sb4.cfg"; refuses "a damaged download" "damaged" "$IMAGE"
sed -i '$d' "$K/kit/src/game/sb4.cfg"
sed -i 's/^arch=.*/arch=other/' "$K/kit/kit.txt"; refuses "another processor" "this download is for other" "$IMAGE"
sed 's/^glibc=.*/glibc=99.1/' "$T/kit.txt" > "$K/kit/kit.txt"; refuses "an old SteamOS" "this system is too old" "$IMAGE"
cp "$T/kit.txt" "$K/kit/kit.txt"
check "the refusals left nothing behind" test ! -e "$DATA_DIR" -a ! -e "$APP_DIR"
mkdir -p "$DATA_DIR/game/sys"
echo mine > "$DATA_DIR/game/sys/main.dol"
refuses "game files that aren't the disc's" "don't match your disc\|I can't compare them" "$IMAGE"
refuses "game files and no disc" "can't tell" 
check "they're still there" grep -q mine "$DATA_DIR/game/sys/main.dol"
echo game=SB4P01 > "$DATA_DIR/game/.complete"
refuses "the European version" "only played the American version"
rm -rf "${DATA_DIR:?}"

# An install that's there already: saves, settings and the headset's own files stay.
mkdir -p "$DATA_DIR/nand" "$DATA_DIR/vr"
echo save > "$DATA_DIR/nand/save"; echo '[headset]' > "$DATA_DIR/settings.toml"; echo cache > "$DATA_DIR/vr/spirv.bin"
kept() { grep -qx save "$DATA_DIR/nand/save" && grep -qx '\[headset\]' "$DATA_DIR/settings.toml" && grep -qx cache "$DATA_DIR/vr/spirv.bin"; }

if [ "$MODE" = full ]; then
  # Its compilers are killed once a part of the build is done.
  # shellcheck disable=SC2086
  "$K/setup.sh" $SETUP_ARGS "$IMAGE" > "$T/first.log" 2>&1 &
  PID=$!
  while kill -0 $PID 2> /dev/null && ! grep -q 'part 60 of' "$T/first.log"; do sleep 1; done
  refuses "a second setup beside it" "already running" "$IMAGE"
  /usr/bin/pkill -KILL -f "$WORK/tools/rust/bin/"; /usr/bin/pkill -KILL -x cargo -P "$(/usr/bin/pgrep -d, -f "$WORK|$K/setup.sh")"
  wait $PID; check "says the build stopped" test $? != 0
  cat "$T/first.log"
  check "stopped in the build" test -d "$WORK/target" -a ! -e "$APP_DIR"
  # What was compiling may still be finishing: setup says it's running until then.
  for _ in $(seq 1 120); do flock -n "$WORK/lock" true && break; sleep 1; done
  # shellcheck disable=SC2086
  "$K/setup.sh" $SETUP_ARGS --keep 2>&1 | tee "$T/second.log"
  check "goes on without the disc image" grep -q 'done. Galaxy 2 VR' "$T/second.log"
  check "with the parts it had" test "$(grep -c '^ *Fresh' "$WORK/build.log")" -ge 40
  # Without a picture or sound. It prints what it did when the time is up.
  : > "$T/settings.toml"
  "$APP_DIR/sb4-game" --headless --mute --disc "$DATA_DIR/game" --nand "$T/nand" --settings "$T/settings.toml" --timeout "${RUN:-20}" > "$T/game.log" 2>&1
  check "the program runs: $(grep -o '[0-9]* frames finished' "$T/game.log")" test "$(sed -n 's/.*graphics: \([0-9]*\) frames.*/\1/p' "$T/game.log")" -gt 100
  check "the converted image is gone" test ! -e "$WORK/disc.rvz"
  check "the compilers weren't downloaded" bash -c "[ -n '$ONLINE' ] || ! grep -q 'fetching rust\|fetching zig\|fetching cargo' '$T/first.log' '$T/second.log'"
  check "the fingerprints agree" test "$(cat "$APP_DIR/kit.fingerprint")" = "$(head -n 1 "$APP_DIR/game.fingerprint")"
  check "one entry in Steam" test "$(grep -o '"display_name"' "$T/steam.json" | wc -l)" = 1
  check "the save, settings and cache are the ones from before" kept
  du -sm "$WORK"/* "$DATA_DIR/game" "$APP_DIR"
  "$K/setup.sh" > "$T/third.log" 2>&1
  check "again: nothing to build, and it tidies up" bash -c "grep -q 'already built' '$T/third.log' && test ! -e '$WORK'"
  check "status" bash -c "'$K/setup.sh' status | grep -q 'built and installed'"
  check "still the save, settings and cache from before" kept
  cat "$DATA_DIR/setup.log"
fi
echo "$fails failed; scratch in $T"
[ $fails = 0 ]
