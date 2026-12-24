#!/bin/bash
# install.sh, uninstall.sh, hs-run.sh and launch.sh against a pretend HOME, a stand-in for Steam
# (fake-steam.js), a shell script as the game and stand-ins for wpctl and vrcmd. Nothing real is
# touched: the script stops unless both the pretend HOME and the stand-in's port are in place.
#   steam-frame/test/test-install.sh [SCRATCH]   (SCRATCH: a new or empty folder; default mktemp)
HERE=$(cd "$(dirname "$0")" && pwd)
SF=$(cd "$HERE/.." && pwd)
T=${1:-$(mktemp -d "${TMPDIR:-/tmp}/g2f-test.XXXXXX")}
mkdir -p "$T"
[ -z "$(ls -A "$T")" ] || { echo "test: $T is not empty" >&2; exit 1; }
T=$(cd "$T" && pwd)
fails=0
ok() { echo "ok   $*"; }
bad() { echo "FAIL $*"; fails=$((fails + 1)); }
check() { local d=$1; shift; if "$@" > /dev/null 2>&1; then ok "$d"; else bad "$d"; fi; }

REALHOME=$HOME
export HOME=$T/home
mkdir -p "$HOME/Games/OtherApp" "$HOME/.local/share/Steam/userdata/1/config/grid" "$HOME/.local/share/Steam/steamapps/compatdata" \
  "$HOME/.config/openvr/config" "$HOME/.cache" "$T/bin"
echo '{"steamvr": {"x": 1}, "steam.app.111": {"preferredRefreshRate": 90}}' > "$HOME/.config/openvr/config/steamvr.vrsettings"
: > "$HOME/.local/share/Steam/userdata/1/config/grid/111p.png"
cat > "$T/steam.json" << 'J'
{"next": 3000000001, "apps": [
 {"appid": 111, "display_name": "OtherApp", "app_type": 1073741824, "exe": "\"/x/other\"", "dir": "/x"},
 {"appid": 222, "display_name": "Another VR", "app_type": 1073741824, "exe": "\"/x/release\"", "dir": "/x"}]}
J
# Stand-ins. pgrep answers the "is a game running" questions from files, so that nothing else
# running on this computer counts; the game's own processes are looked up for real, by its path.
cat > "$T/bin/pgrep" << P
#!/bin/sh
case "\$*" in
  *"$T"*) exec /usr/bin/pgrep "\$@" ;;
  *ppId=*) test -e "$T/appid-running" ;;
  *vrserver*) test -e "$T/vrserver" ;;
  *) test -e "$T/other-game" ;;
esac
P
cat > "$T/bin/wpctl" << P
#!/bin/sh
v="$T/volume"
[ -f "\$v" ] || echo "Volume: 0.55" > "\$v"
case \$1 in
  get-volume) cat "\$v" ;;
  set-volume) m=; grep -q MUTED "\$v" && m=" [MUTED]"; echo "Volume: \$3\$m" > "\$v" ;;
  set-mute) n=\$(awk '{print \$2}' "\$v"); if [ "\$3" = 1 ]; then echo "Volume: \$n [MUTED]" > "\$v"; else echo "Volume: \$n" > "\$v"; fi ;;
esac
P
cat > "$T/bin/vrcmd" << P
#!/bin/sh
echo "\$@" >> "$T/vrcmd.log"
python3 -I - "\$HOME/.config/openvr/config/steamvr.vrsettings" "\$2" "\$3" << 'PY'
import json, sys
path, key, value = sys.argv[1:]
section, name = key.rsplit('.', 1)
data = json.load(open(path))
data.setdefault(section, {})[name] = int(value)
json.dump(data, open(path, 'w'))
PY
P
printf '#!/bin/sh\necho "$@" >> "%s/messages"\n' "$T" > "$T/bin/zenity"   # no windows from a test
chmod +x "$T/bin/"*
export PATH=$T/bin:$PATH G2F_VRCMD=$T/bin/vrcmd G2F_ANY_ARCH=1 XDG_RUNTIME_DIR=$T

node "$HERE/fake-steam.js" "$T/steam.json" "$T/port" > "$T/steam.log" 2>&1 &
STEAM_PID=$!
trap 'kill $STEAM_PID 2> /dev/null' EXIT
for _ in $(seq 1 50); do [ -s "$T/port" ] && break; sleep 0.1; done
[ -s "$T/port" ] && [ "$(cat "$T/port")" != 8080 ] && [ "$HOME" != "$REALHOME" ] || { echo "test: no stand-in" >&2; exit 1; }
export G2F_CEF=127.0.0.1:$(cat "$T/port")

# A package with a shell script for the game.
PKG=$T/pkg
mkdir -p "$PKG"
for f in app-name.sh gate.sh launch.sh install.sh uninstall.sh steam-cef.py get-art.py hs-run.sh vrtiming.py; do cp "$SF/$f" "$PKG/"; done
cp -r "$SF/art" "$PKG/art"
for f in libgalaxyvr.so libgq_glsl.so libopenxr_loader.so.1 spirv.bin BUILD-INFO; do echo "stand-in $f" > "$PKG/$f"; done
cat > "$PKG/sb4-game" << 'G'
#!/bin/bash
echo "game args: $*"
echo "volume: $(wpctl get-volume x)"
trap 'echo "quit signal"; exit 0' TERM
while :; do sleep 0.2; done
G
chmod +x "$PKG/sb4-game" "$PKG"/*.sh

. "$PKG/app-name.sh"
apps() { python3 -I -c 'import json,sys; print(sorted((a["appid"], a["display_name"]) for a in json.load(open(sys.argv[1]))["apps"]))' "$T/steam.json"; }
tree() { (cd "$HOME" && find . -mindepth 1 | LC_ALL=C sort); }
APPS_BEFORE=$(apps)
tree > "$T/tree.before"

# ---- gates and refusals
touch "$HOME/.cache/headset-in-use"
check "install refuses with the hold file" bash -c "! '$PKG/install.sh'"
rm -f "${HOME:?}/.cache/headset-in-use"
touch "$T/appid-running"
check "install refuses with a game running" bash -c "! '$PKG/install.sh'"
rm -f "${T:?}/appid-running"
check "install refuses without Steam" bash -c "! G2F_CEF=127.0.0.1:1 '$PKG/install.sh'"
check "nothing was copied by the refusals" test ! -e "$APP_DIR"

# ---- install
export G2F_ART_CDN=file://$T/cdn SGDB_API_KEY=   # no network: nothing there, then a wrong picture
check "install" "$PKG/install.sh"
ID=$(cat "$APP_DIR/appid")
check "one new entry, under our name" test "$(apps)" = "[(111, 'OtherApp'), (222, 'Another VR'), ($ID, '$APP_NAME')]"
check "library pictures and icon" python3 -I -c 'import json,os,sys; a=next(a for a in json.load(open(sys.argv[1]))["apps"] if a["appid"]==int(sys.argv[2])); assert a["art"]=={"0":"600x900","1":"1920x620","2":"1400x440","3":"920x430"}, a["art"]; assert os.path.isfile(a["icon"])' "$T/steam.json" "$ID"
check "program in place" test -x "$APP_DIR/sb4-game"
check "no game files in the package or install" test ! -e "$DATA_DIR/game"
check "shader seed placed" test -f "$DATA_DIR/vr/spirv.bin"
check "SteamVR set to 120 Hz" grep -q "steam.app.$ID.preferredRefreshRate 120" "$T/vrcmd.log"
check "without SteamGridDB our own pictures are used" cmp "$PKG/art/portrait.png" "$APP_DIR/art/portrait.png"
mkdir -p "$T/cdn/hero"; cp "$PKG/art/icon.png" "$T/cdn/hero/$(sed -n "s/.*('hero', [0-9]*, '\([^']*\)'.*/\1/p" "$SF/get-art.py")"
check "install again" "$PKG/install.sh"
check "a wrong picture is not used" cmp "$PKG/art/hero.png" "$APP_DIR/art/hero.png"
check "still one entry" test "$(apps)" = "[(111, 'OtherApp'), (222, 'Another VR'), ($ID, '$APP_NAME')]"
check "another app with our name stops the install" bash -c "! APP_NAME=OtherApp HOME='$T/home2' '$PKG/install.sh'"

# ---- setup.sh's fingerprints: the kit's and the one the game was built from
mkdir -p "$DATA_DIR/game/sys"
echo dol > "$DATA_DIR/game/sys/main.dol"
starts() { timeout 2 "$APP_DIR/launch.sh"; grep -q 'game args' "$DATA_DIR/launch.log"; }
echo one > "$PKG/kit.fingerprint"; printf 'one\nSB4E01\nsum\n' > "$PKG/game.fingerprint"
check "install from a setup" "$PKG/install.sh"
check "a game of this kit starts" starts
echo two > "$APP_DIR/kit.fingerprint"
check "a game of another kit doesn't, and the log says to run setup again" bash -c "! '$APP_DIR/launch.sh' && grep -q 'Run setup.sh again' '$DATA_DIR/launch.log' && ! grep -q 'game args' '$DATA_DIR/launch.log'"
check "and it says so on the screen" grep -q 'Run setup.sh again' "$T/messages"
rm "$APP_DIR/kit.fingerprint"
check "nor one with half of the two" bash -c "! '$APP_DIR/launch.sh'"
rm "${PKG:?}/kit.fingerprint" "${PKG:?}/game.fingerprint"
check "my own build over it" "$PKG/install.sh"
check "takes the fingerprints away" bash -c "test ! -e '$APP_DIR/game.fingerprint'"
check "and starts" starts
mv "$DATA_DIR/game" "$DATA_DIR/away"
check "without the game files it says so on the screen" bash -c "! '$APP_DIR/launch.sh' && grep -q 'game files are missing' '$T/messages'"
mv "$DATA_DIR/away" "$DATA_DIR/game"
rm -rf "${DATA_DIR:?}/game"

# ---- a step
mkdir -p "$DATA_DIR/hs" "$DATA_DIR/game/sys" "$DATA_DIR/nand"
echo dol > "$DATA_DIR/game/sys/main.dol"
echo keep > "$DATA_DIR/nand/save"
printf '[headset]\ngiant_screen = 1\n' > "$DATA_DIR/settings.toml"; cp "$DATA_DIR/settings.toml" "$T/mine.toml"
printf '%s\n' "PETARI_PERFLOG=1" "G2F_ARGS='--sound --stage X:1@f3'" > "$DATA_DIR/hs/t.env"
printf '[headset]\ngiant_screen = 0\n' > "$DATA_DIR/hs/t.toml"
H=$APP_DIR/hs-run.sh
quiet() { test "$(cat "$T/volume")" = "Volume: 0.55" && test ! -e "$HOME/.cache/frame-test.lock" && ! /usr/bin/pgrep -f "$APP_DIR/sb4-game( |\$)"; }
check "start" "$H" start t 30
check "the game runs" /usr/bin/pgrep -f "$APP_DIR/sb4-game( |\$)"
sleep 1
check "muted during the step" grep -q 'volume: Volume: 0 \[MUTED\]' "$DATA_DIR/launch.log"
check "step's arguments reach the game" grep -q -- '--sound --stage X:1@f3' "$DATA_DIR/launch.log"
check "step's own save folder" grep -q -- "--nand $DATA_DIR/hs/t.nand" "$DATA_DIR/launch.log"
check "step's settings in" cmp -s "$DATA_DIR/hs/t.toml" "$DATA_DIR/settings.toml"
check "test lock held" grep -q 'headset step t until' "$HOME/.cache/frame-test.lock/who"
check "a second start refuses" bash -c "! '$H' start t 5"
check "uninstall refuses while the game runs" bash -c "! '$APP_DIR/uninstall.sh'"
check "stop" "$H" stop
check "after stop: volume, lock, processes" quiet
check "after stop: my settings back" cmp -s "$T/mine.toml" "$DATA_DIR/settings.toml"
check "the game got the signal" grep -q 'quit signal' "$DATA_DIR/launch.log"
check "session.env gone" test ! -e "$DATA_DIR/session.env"
check "start with a short timer" "$H" start t 3
sleep 8
check "stops itself" quiet
check "stop with nothing running" "$H" stop
check "start, then lose the step's script" "$H" start t 60
kill -KILL "$(cat "$DATA_DIR/hs/runner.pid")"
check "stop cleans up after a lost script" "$H" stop
check "after that: volume, lock, processes" quiet
mkdir "$HOME/.cache/frame-test.lock"
echo "someone else" > "$HOME/.cache/frame-test.lock/who"
check "another session's lock stops the start" bash -c "! '$H' start t 5"
check "stop leaves their lock" bash -c "'$H' stop && grep -q 'someone else' '$HOME/.cache/frame-test.lock/who'"
rm -f "${HOME:?}/.cache/frame-test.lock/who"
rmdir "$HOME/.cache/frame-test.lock"
touch "$T/other-game"
check "another game stops the start" bash -c "! '$H' start t 5"
rm -f "${T:?}/other-game"
check "the install's own save untouched" grep -q keep "$DATA_DIR/nand/save"
check "clean" "$H" clean t

# ---- uninstall
: > "$HOME/.local/share/Steam/userdata/1/config/grid/${ID}p.png"
mkdir -p "$HOME/.local/share/Steam/steamapps/compatdata/$ID" "$HOME/.local/share/Steam/steamapps/shadercache/$ID"
check "uninstall without Steam removes nothing" bash -c "! G2F_CEF=127.0.0.1:1 '$APP_DIR/uninstall.sh' && test -x '$APP_DIR/sb4-game' && test -d '$DATA_DIR'"
check "uninstall" "$APP_DIR/uninstall.sh"
check "the other entries are as before" test "$(apps)" = "$APPS_BEFORE"
rmdir "$HOME/.local/share/Steam/steamapps/shadercache" 2> /dev/null
tree > "$T/tree.after"
if diff "$T/tree.before" "$T/tree.after" > "$T/tree.diff"; then ok "HOME is as before"; else bad "left behind:"; cat "$T/tree.diff"; fi
check "SteamVR's file: our section gone, the others kept" python3 -I -c 'import json,sys; d=json.load(open(sys.argv[1])); assert set(d)=={"steamvr","steam.app.111"}' "$HOME/.config/openvr/config/steamvr.vrsettings"

# ---- entry removed by hand in Steam, and --keep-data
check "install once more" "$PKG/install.sh"
python3 -I -c 'import json,sys; p=sys.argv[1]; s=json.load(open(p)); s["apps"]=[a for a in s["apps"] if a["appid"] in (111,222)]; json.dump(s,open(p,"w"))' "$T/steam.json"
check "uninstall --keep-data with the entry already gone" "$APP_DIR/uninstall.sh" --keep-data
check "data kept, program gone" bash -c "test -d '$DATA_DIR' && test ! -e '$APP_DIR'"

# ---- the desktop side of the steps: ssh and scp stand-ins that work in the pretend HOME
cat > "$T/bin/ssh" << 'S'
#!/bin/bash
while [ "$1" = -o ]; do shift 2; done
shift
cd "$HOME" && exec bash -c "$*"
S
cat > "$T/bin/scp" << 'S'
#!/bin/bash
while case $1 in -q) true ;; -o) shift ;; *) false ;; esac; do shift; done
cp "$HOME/${1#*:}" "$2"
S
chmod +x "$T/bin/ssh" "$T/bin/scp"
"$PKG/install.sh" > /dev/null
mkdir -p "$DATA_DIR/game/sys" "$T/results"
echo dol > "$DATA_DIR/game/sys/main.dol"
export RESULTS=$T/results
S1=$SF/hs/01-title-screen S2=$SF/hs/02-level-screen
quiet() { test "$(cat "$T/volume")" = "Volume: 0.55" && test ! -e "$HOME/.cache/frame-test.lock" && ! /usr/bin/pgrep -f "$APP_DIR/sb4-game( |\$)"; }
printf '[display]\nrefresh_rate = 144\n\n[headset]\nrefresh_rate = 90.0\n' > "$DATA_DIR/settings.toml"
timeout 2 "$APP_DIR/launch.sh"
check "the panel's 90 Hz reaches SteamVR" grep -q 'asked of SteamVR: 90 Hz' "$DATA_DIR/launch.log"
rm "$DATA_DIR/settings.toml"
check "01 start.sh" "$S1/start.sh"
check "01 stop.sh" "$S1/stop.sh"
check "01 collect.sh" "$S1/collect.sh"
check "01 logs came over" test -s "$T/results/01-title-screen/launch.log"
check "01 restore.sh" "$S1/restore.sh"
check "02 start.sh" "$S2/start.sh"
sleep 1
check "02 arguments reach the game whole" grep -q -- '--point off@f1950.*--stage StarCreekGalaxy:1@f3400' "$DATA_DIR/launch.log"
check "02 stop.sh" "$S2/stop.sh"
check "02 restore.sh" "$S2/restore.sh"
check "after the steps: volume, lock, processes" quiet
touch "$HOME/.cache/headset-in-use"
check "the hold file stops a step" bash -c "! '$S1/start.sh'"
check "stop.sh still works with the hold file" "$S1/stop.sh"
rm -f "${HOME:?}/.cache/headset-in-use"

# Steam says nothing about any entry's program: the remembered id and the name decide.
python3 -I -c 'import json,sys; p=sys.argv[1]; s=json.load(open(p)); s["mute"]=1; json.dump(s,open(p,"w"))' "$T/steam.json"
MINE=$(apps)
check "install again without details" "$PKG/install.sh"
check "no second entry" test "$(apps)" = "$MINE"
check "uninstall without details" "$APP_DIR/uninstall.sh"
check "only ours removed" test "$(apps)" = "$APPS_BEFORE"

# A PC: an app menu entry, and nothing asked of Steam. Here the game is a script that finds no headset.
if [ "$(uname -m)" = x86_64 ]; then
  pc() { env -u G2F_ANY_ARCH G2F_CEF=127.0.0.1:1 "$@"; }
  ENTRY=$HOME/.local/share/applications/galaxy2vr.desktop
  printf '#!/bin/sh\nprintf "%%s\\n" "$@" > "%s/told"\n' "$T" > "$T/bin/zenity"; chmod +x "$T/bin/zenity"
  printf '#!/bin/sh\necho "FATAL: xrGetSystem(a.instance, &si, &a.system) failed: -35"\nexit 134\n' > "$PKG/sb4-game"
  touch "$T/appid-running"
  check "PC: installs without Steam, other games running" pc "$PKG/install.sh"
  rm -f "$T/appid-running"
  check "PC: the app menu entry" grep -qxF "Exec=\"$APP_DIR/launch.sh\"" "$ENTRY"
  check "PC: Steam's list is as it was" test "$(apps)" = "$APPS_BEFORE"
  mkdir -p "$DATA_DIR/game/sys"; : > "$DATA_DIR/game/sys/main.dol"
  check "PC: the game's exit comes back" bash -c "! env -u G2F_ANY_ARCH '$APP_DIR/launch.sh'"
  check "PC: it says there's no headset" grep -q 'No headset was found' "$T/told"
  check "PC: uninstall" pc "$APP_DIR/uninstall.sh"
  check "PC: nothing left" test ! -e "$ENTRY" -a ! -e "$APP_DIR" -a ! -e "$DATA_DIR"
fi

echo "$fails failed; scratch in $T"
[ "$fails" = 0 ]
