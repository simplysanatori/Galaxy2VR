#!/bin/bash
# Sets up Galaxy 2 VR on the Steam Frame, or a Linux PC, from my download and your own disc image.
#   ./setup.sh "Super Mario Galaxy 2.rvz"    the first time
#   ./setup.sh                               to go on after a stop, or with a newer download
#   ./setup.sh status                        what's done
# Options:
#   --common-key FILE   the Wii's common key, if you have it: then an ISO, WBFS or CISO isn't converted first
#   --untested-region   build a version of the game I haven't tried (I only have the American disc)
#   --jobs N            how many compilers at once (I pick it from the free memory)
#   --keep              leave the build folder and the compilers there afterwards
# Everything stays in ~/.local/share/Galaxy2VR (game files, saves, settings, setup.log) and
# ~/Games/Galaxy2VR (the program). Saves, settings and game files that are there already stay.
set -eo pipefail
export LC_ALL=C
HERE=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
KIT=$HERE/kit
[ -f "$HERE/app/app-name.sh" ] && [ -f "$KIT/kit.txt" ] || { echo "setup: files are missing beside setup.sh. Unpack the download again." >&2; exit 1; }
. "$HERE/app/app-name.sh"
. "$HERE/app/gate.sh"
WORK=$DATA_DIR/setup       # compilers, sources, build: gone at the end
GAME=$DATA_DIR/game
LOG=$DATA_DIR/setup.log
SRC=$WORK/src
TOOLS=$WORK/tools

# MB each step needs on the drive, and MB of memory for one compiler (both with some room).
MB_GAME=1400 MB_DISC=1700 MB_TOOLS=1300 MB_BUILD=1100 MB_JOB=900 MB_MIN=2000

say() { printf '[setup] %s\n' "$*"; [ ! -f "$LOG" ] || printf '%s %s\n' "$(date '+%F %T')" "$*" >> "$LOG"; }
fail() { say "stopped: $1"; shift; for l in "$@"; do say "  $l"; done; exit 1; }
sum() { sha256sum "$1" | cut -d' ' -f1; }
kit() { sed -n "s/^$1=//p" "$KIT/kit.txt"; }
free_disk() { df -Pm "$1" | awk 'NR == 2 { print $4 }'; }
free_memory() { awk '/^MemAvailable:/ { print int($2 / 1024) }' /proc/meminfo; }

# ---- what each step took: seconds, the least free memory and disk meanwhile
WATCH=
watch_start() {
  STEP_AT=$SECONDS
  (exec 9>&-; while :; do echo "$(free_memory) $(free_disk "$DATA_DIR")"; sleep 2; done > "$WORK/watch" 2> /dev/null) &
  WATCH=$!
}
watch_stop() { [ -z "$WATCH" ] || { kill "$WATCH" 2> /dev/null; wait "$WATCH" 2> /dev/null; WATCH=; } || true; }
watch_end() { # <what>
  watch_stop
  say "$1: $((SECONDS - STEP_AT)) s, at least $(awk 'NR == 1 { m = $1; d = $2 } { if ($1 < m) m = $1; if ($2 < d) d = $2 } END { print m " MB of memory and " d " MB on the drive" }' "$WORK/watch") left free"
}
trap watch_stop EXIT

# ---- step 1: the checks, before anything is written
check_kit() {
  local want got
  want=$(cat "$KIT/fingerprint" 2> /dev/null || true)
  got=$(sum "$KIT/kit.sha256" 2> /dev/null || true)
  { [ -n "$want" ] && [ "$got" = "$want" ] && (cd "$KIT" && sha256sum -c --quiet kit.sha256 > /dev/null 2>&1); } ||
    fail "the download is damaged or was changed. Download and unpack it again."
  FP=$want
}
check_system() {
  local t have want
  [ "$(id -u)" != 0 ] || fail "run this as your normal user, not with sudo."
  [ "$(uname -m)" = "$(kit arch)" ] || fail "this download is for $(kit arch), and this computer is $(uname -m). The aarch64 download is for the Steam Frame, x86_64 for a Linux PC."
  [ "$(uname -m)" != x86_64 ] || [ "$(grep -m 1 '^flags' /proc/cpuinfo | tr ' ' '\n' | grep -cxE 'avx2|bmi2|fma|movbe')" = 4 ] ||
    fail "this PC's processor is too old. It needs AVX2 (Intel from 2013, AMD from 2017)."
  for t in tar xz awk sed find flock python3 sha256sum; do
    command -v $t > /dev/null || fail "$t is missing. $([ -n "$FRAME" ] && echo "SteamOS has it, so is this a Steam Frame?" || echo "Install it and run this again.")"
  done
  have=$(getconf GNU_LIBC_VERSION 2> /dev/null | awk '{ print $2 }'); want=$(kit glibc)
  [ "$(printf '%s\n%s\n' "$want" "$have" | sort -V | head -n 1)" = "$want" ] ||
    fail "this system is too old (its C library is ${have:-unknown}, I need $want). Update $MACHINE first."
  gate setup || fail "quit the game and run this again."
  ! our_game > /dev/null || fail "the game is running. Quit it and run this again."
  [ -z "$FRAME" ] || python3 -I "$HERE/app/steam-cef.py" ping 2> /dev/null || fail "Steam doesn't answer. Start Steam and run this again."
}

SB4=$KIT/bin/sb4
# game.fingerprint: the kit the game was built from, the version of the game, the program's sha256.
right_game() { # <folder>: its game is this kit's, for the game files there are, and whole
  [ -x "$1/sb4-game" ] && [ "$(cat "$1/game.fingerprint" 2> /dev/null)" = "$(game_record "$1")" ]
}
game_record() { printf '%s\n%s\n%s\n' "$FP" "${DISC_ID:-$(game_id)}" "$(sum "$1/sb4-game")"; }
built() { right_game "$APP_DIR"; }
packed() { right_game "$WORK/package"; }
game_id() { sed -n 's/^game=//p' "$GAME/.complete" 2> /dev/null; }
map_sum() { sed -n 's/^sha256 //p' "$KIT/src/game/regions/$1.map" 2> /dev/null; }
count_files() { find "$1/files" -type f -printf '%s\n' | awk '{ b += $1 } END { printf "%d files, %.1f MiB\n", NR, b / 1048576 }'; }

region_ok() { # <game id> <what>
  case $1 in
    SB4E01) return ;;
    SB4P01 | SB4J01 | SB4W01)
      [ -n "$UNTESTED" ] || fail "$2 is $1. I've only played the American version (SB4E01) in VR." \
        "The others may build and may not work. To try anyway, add --untested-region."
      say "$1 is a version I haven't tried. It may not work." ;;
    SB4*) fail "$2 is $1, a version this can't build. It needs the American one (SB4E01)." ;;
    *) fail "$2 is another game (${1:-no game ID}), not Super Mario Galaxy 2." ;;
  esac
}
check_disc() {
  local info
  [ -f "$ISO" ] && [ -r "$ISO" ] || fail "I can't read $ISO"
  info=$("$SB4" info "$ISO" ${KEY:+--common-key "$KEY"} 2>&1) || fail "that isn't a disc image I can read:" "$(printf '%s\n' "$info" | tail -n 1)"
  DISC_ID=$(printf '%s\n' "$info" | sed -n 's/^Game ID: *//p')
  region_ok "$DISC_ID" "that disc"
  DISC_FILES=$(printf '%s\n' "$info" | sed -n 's/^\([0-9]* files\) in [0-9]* folders\(, .*\)$/\1\2/p')
  [ -n "$DISC_FILES" ] || ENCRYPTED=1   # an ISO, WBFS or CISO as they come: extract() converts it
  say "disc: $DISC_ID, ${DISC_FILES:-encrypted}"
}
# Game files that are there: ours, or a copy made some other way that matches the disc.
check_game() {
  HAVE_GAME=
  [ -e "$GAME" ] || return 0
  if [ -n "$(game_id)" ]; then
    [ -z "$ISO" ] || [ "$DISC_ID" = "$(game_id)" ] || fail "the game files in $GAME are $(game_id), and that disc is $DISC_ID." "Move that folder somewhere else to change versions."
    region_ok "$(game_id)" "the game in $GAME"
    [ "$(sum "$GAME/sys/main.dol" 2> /dev/null)" = "$(map_sum "$(game_id)")" ] || fail "the game files in $GAME have changed since they were set up." "Move that folder somewhere else and run this again with your disc image."
    HAVE_GAME=1
    return 0
  fi
  [ -n "$ISO" ] || fail "there are game files in $GAME, and I can't tell if they're complete." "Run this again with your disc image."
  [ -z "$ENCRYPTED" ] || fail "there are game files in $GAME that I didn't put there, and I can't compare them with an encrypted image." "Move that folder somewhere else and run this again."
  if [ "$(sum "$GAME/sys/main.dol" 2> /dev/null)" = "$(map_sum "$DISC_ID")" ] && [ "$(count_files "$GAME" 2> /dev/null)" = "$DISC_FILES" ] &&
     [ -f "$GAME/tmd.bin" ] && [ -f "$GAME/ticket.bin" ] && [ -f "$GAME/disc/header.bin" ]; then
    say "the game files in $GAME are complete, I'll use them"
    ADOPT=1 HAVE_GAME=1
    return 0
  fi
  fail "the game files in $GAME don't match your disc. They may be incomplete, or changed by a mod." "Move that folder somewhere else and run this again."
}
check_room() {
  local need=0 have at=$DATA_DIR memory most
  while [ ! -d "$at" ]; do at=$(dirname "$at"); done
  [ -w "$at" ] || fail "I can't write to $at"
  [ -n "$HAVE_GAME" ] || need=$((need + MB_GAME + ${ENCRYPTED:-0} * MB_DISC))
  if [ -z "$READY" ]; then
    [ -f "$TOOLS/.done" ] || need=$((need + MB_TOOLS))
    [ -d "$WORK/target" ] || need=$((need + MB_BUILD))
  fi
  have=$(free_disk "$at")
  [ "$have" -ge $((need + 300)) ] || fail "not enough room: this needs $((need + 300)) MB free, and there's $have MB." "Most of it is free again at the end. The game files stay (1.3 GB)."
  [ -z "$READY" ] || return 0
  memory=$(free_memory)
  [ "$memory" -ge $MB_MIN ] || fail "not enough free memory: $memory MB, and I need $MB_MIN MB. Close other apps, or restart $MACHINE, and run this again."
  most=$((memory / MB_JOB)); [ "$most" -ge 1 ] || most=1
  [ -n "$JOBS" ] || { JOBS=$(nproc); [ "$JOBS" -le "$most" ] || JOBS=$most; }
}

# ---- files from the internet, by their checksum
get() { # <name> <sha256> <bytes> <address>: into FILE
  local name=$1 want=$2 bytes=$3 url=$4
  FILE=$HERE/downloads/${url##*/}   # the ones that came with the download
  if [ -f "$FILE" ] && [ "$(sum "$FILE")" = "$want" ]; then return 0; fi
  FILE=$WORK/downloads/${url##*/}
  [ ! -f "$FILE" ] || return 0
  command -v curl > /dev/null || fail "curl is missing, and I need it to fetch $name. Install it and run this again."
  mkdir -p "$WORK/downloads"
  say "    fetching $name, $((bytes / 1000000)) MB"
  curl -fsSL --proto '=https' --proto-redir '=https' --retry 5 -C - -o "$FILE.part" "$url" 2>> "$LOG" ||
    [ "$(stat -c %s "$FILE.part" 2> /dev/null || echo 0)" = "$bytes" ] || fail "the download from ${url%/*} stopped. Check the internet connection and run this again, it goes on from there."
  [ "$(sum "$FILE.part")" = "$want" ] || { rm -f "$FILE.part"; fail "what came from $url isn't the file I expect, so I didn't use it. Run this again."; }
  mv "$FILE.part" "$FILE"
}

# ---- step 2: the game files
# nodtool reads encrypted images. KartFrame uses the same one, from its author's releases.
convert() {
  local name want bytes url
  read -r name want bytes url < "$KIT/nodtool.txt"
  say "    that image is encrypted, converting it first"
  get "$name" "$want" "$bytes" "$url"
  cp "$FILE" "$WORK/nodtool" && chmod 755 "$WORK/nodtool"
  rm -f "$WORK/disc.rvz"
  "$WORK/nodtool" --no-color -L warn convert -c zstd:1 "$ISO" "$WORK/disc.rvz" >> "$LOG" 2>&1 || { rm -f "$WORK/disc.rvz"; fail "the disc image couldn't be converted. It may be damaged." "$(tail -n 1 "$LOG")"; }
  ISO=$WORK/disc.rvz
}
extract() {
  if [ -n "$HAVE_GAME" ]; then
    [ -z "$ADOPT" ] || printf 'game=%s\n' "$DISC_ID" > "$GAME/.complete"
    say "2/6 game files: already there"
    return 0
  fi
  say "2/6 reading the game files from your disc image"
  watch_start
  rm -rf "${WORK:?}/game"
  [ -z "$ENCRYPTED" ] || convert
  "$SB4" extract "$ISO" --out "$WORK/game" ${KEY:+--common-key "$KEY"} >> "$LOG" 2>&1 || fail "the disc image couldn't be read to the end. It may be damaged." "$(tail -n 1 "$LOG")"
  if [ "$(sum "$WORK/game/sys/main.dol")" != "$(map_sum "$DISC_ID")" ]; then
    rm -rf "${WORK:?}/game"
    fail "the game's program on that disc isn't the one that was sold (a mod, or another revision)." "I need an unchanged disc."
  fi
  rm -f "$WORK/disc.rvz"
  printf 'game=%s\n' "$DISC_ID" > "$WORK/game/.complete"
  mv "$WORK/game" "$GAME"
  watch_end "game files"
}

# ---- step 3: the compilers. SteamOS has none, and a PC's own aren't used; nothing of the system is touched.
tools() {
  local name want bytes url key
  key=$(sum "$KIT/downloads.txt")
  if [ "$(cat "$TOOLS/.done" 2> /dev/null)" = "$key" ]; then say "3/6 compilers: already there"; try_tools; return 0; fi
  say "3/6 unpacking the compilers"
  watch_start
  rm -rf "${TOOLS:?}"
  mkdir -p "$TOOLS/rust" "$TOOLS/zig" "$TOOLS/bin"
  while read -r name want bytes url; do
    get "$name" "$want" "$bytes" "$url"
    case $name in
      zig) tar -xJf "$FILE" -C "$TOOLS/zig" --strip-components=1 ;;
      # <package>/<component>/... : the component's folders make up one Rust.
      *) tar -xJf "$FILE" -C "$TOOLS/rust" --strip-components=2 --exclude='*/share/doc' --exclude='*/manifest.in' ;;
    esac || fail "$name couldn't be unpacked. Is the drive full?"
  done < "$KIT/downloads.txt"
  try_tools
  printf '%s\n' "$key" > "$TOOLS/.done"
  rm -rf "${WORK:?}/downloads"
  watch_end "compilers"
}
# Zig is the C compiler and linker, with its own C library files. sb4 translates the options.
try_tools() {
  local t
  for t in cc ar; do
    printf '#!/bin/sh\nSB4_GLIBC=%s exec "%s" zig-wrap "%s" %s "$@"\n' "$(kit link)" "$WORK/sb4" "$TOOLS/zig/zig" $t > "$TOOLS/bin/$t"
    chmod 755 "$TOOLS/bin/$t"
  done
  cp "$SB4" "$WORK/sb4.new" && mv "$WORK/sb4.new" "$WORK/sb4"
  "$TOOLS/rust/bin/rustc" --version >> "$LOG" 2>&1 || fail "the compiler doesn't start here: $(tail -n 1 "$LOG")"
  printf 'int main(void) { return 0; }\n' > "$TOOLS/try.c"
  { "$TOOLS/bin/cc" "$TOOLS/try.c" -o "$TOOLS/try" && "$TOOLS/try"; } >> "$LOG" 2>&1 || fail "the C compiler doesn't work here: $(tail -n 1 "$LOG")"
}

# ---- step 4: the game's code, from its program
generate() {
  say "4/6 turning the game's program into code"
  if [ "$(cat "$WORK/src.fingerprint" 2> /dev/null)" != "$FP" ]; then
    rm -rf "${SRC:?}" "${WORK:?}/target" "$WORK/src.fingerprint"
    cp -r "$KIT/src" "$SRC"
    printf '%s\n' "$FP" > "$WORK/src.fingerprint"
  fi
  # Files that come out the same aren't written again, so a stopped build goes on.
  (cd "$SRC" && "$SB4" recompile "$GAME" --out game/code --config game/sb4.cfg) >> "$LOG" 2>&1 || fail "that didn't work: $(tail -n 1 "$LOG")"
}

# ---- step 5: compile and link
progress() { # <how many parts>: cargo's lines in, every tenth part out. Not awk: some hold lines back.
  local i=0 what rest
  while read -r what rest; do
    case $what in Compiling | Fresh) i=$((i + 1)) ;; *) continue ;; esac
    [ $((i % 10)) != 0 ] && [ $i != "$1" ] || say "    $(date +%H:%M)  part $i of $1"
  done
  return 0
}
build() {
  local t rc=0 log=$WORK/build.log n
  t=$(kit arch)_unknown_linux_gnu
  n=$(kit crates)
  say "5/6 building the game ($JOBS at once, $(free_memory) MB of memory free). This is the long one."
  watch_start
  mkdir -p "$WORK/tmp"
  # Nothing of this account's own Rust or C settings gets in.
  (cd "$SRC/game" && exec env -i HOME="$WORK/home" PATH="$TOOLS/rust/bin:/usr/bin:/bin" TMPDIR="$WORK/tmp" LC_ALL=C \
    CARGO_HOME="$WORK/cargo" CARGO_TARGET_DIR="$WORK/target" CARGO_TERM_COLOR=never RUSTC_WRAPPER= SB4_COMMIT="kit ${FP:0:12}" \
    "CARGO_TARGET_${t^^}_LINKER=$TOOLS/bin/cc" "CC_$t=$TOOLS/bin/cc" "AR_$t=$TOOLS/bin/ar" \
    nice -n 5 cargo build --release --locked --offline -v -j "$JOBS" -p sb4-game 2>&1) | tee "$log" |
    progress "$n" || rc=$?
  if [ $rc != 0 ]; then
    grep -v '^ *Running `' "$log" > "$log.short" || true   # without the compilers' long command lines
    cat "$log.short" >> "$LOG"
    ! grep -q 'signal: 9' "$log" || fail "$MACHINE ran out of memory." "Close other apps and run this again with --jobs $((JOBS > 1 ? JOBS - 1 : 1)). It goes on from here."
    [ "$(free_disk "$WORK")" -ge 50 ] || fail "the drive is full. Make some room and run this again, it goes on from here."
    fail "the build stopped: $(grep -m 1 '^error' "$log.short" || tail -n 1 "$log.short")" "The whole story is in $LOG. Running this again goes on from here."
  fi
  watch_end "build"
  # The package install.sh wants: what's in app/, the libraries, the game, and what it was built from.
  rm -rf "${WORK:?}/package"
  mkdir "$WORK/package"
  cp "$WORK/target/release/sb4-game" "$WORK/package/sb4-game"
  game_record "$WORK/package" > "$WORK/package/game.fingerprint"
}

# ---- step 6: put it in place
install_game() {
  say "6/6 installing"
  mkdir -p "$WORK/package"
  if ! packed; then # built by an earlier run and still right: only what's around it is new
    cp "$APP_DIR/sb4-game" "$APP_DIR/game.fingerprint" "$WORK/package/"
  fi
  cp -r "$HERE"/app/. "$KIT"/lib/. "$WORK/package/"
  cp "$KIT/fingerprint" "$WORK/package/kit.fingerprint"
  "$WORK/package/install.sh" 2>&1 | tee -a "$LOG" || fail "the install didn't finish (see above). The game is built, so run this again and it goes on from here."
  [ -n "$KEEP" ] || rm -rf "${WORK:?}"
  say "done. $APP_NAME is in your $([ -n "$FRAME" ] && echo "Steam library" || echo "app menu")."
  [ -n "$KEEP" ] || say "You can delete $HERE and the download."
}

status() {
  local id; id=$(game_id)
  echo "game files  ${id:-not there, or not by setup} ($GAME)"
  if built; then echo "game        built and installed"; elif packed; then echo "game        built, not installed yet"; else echo "game        not built with this download"; fi
  [ ! -d "$WORK" ] || echo "build folder $WORK, $(du -sm "$WORK" | cut -f1) MB"
}

main() {
  local arg
  ISO='' KEY='' UNTESTED='' JOBS='' KEEP='' ADOPT='' READY='' DISC_ID='' DISC_FILES='' ENCRYPTED=''
  while [ $# -gt 0 ]; do
    arg=$1
    case $arg in
      --common-key) KEY=${2:-}; [ -f "$KEY" ] || fail "--common-key needs a file"; KEY=$(realpath "$KEY"); shift ;;
      --untested-region) UNTESTED=1 ;;
      --jobs) JOBS=${2:-}; case $JOBS in '' | *[!0-9]* | 0*) fail "--jobs needs a number" ;; esac; shift ;;
      --keep) KEEP=1 ;;
      -h | --help) sed -n '2,13p' "$HERE/setup.sh" | sed 's/^# \{0,1\}//'; exit 0 ;;
      status) check_kit; status; exit 0 ;;
      -*) fail "I don't know the option $arg. ./setup.sh --help lists them." ;;
      *) [ -z "$ISO" ] || fail "one disc image at a time. Put quotes around a name with spaces."; ISO=$arg ;;
    esac
    shift
  done
  [ -z "$ISO" ] || [ ! -e "$ISO" ] || ISO=$(realpath "$ISO")

  say "1/6 checking the download, $MACHINE and the disc"
  check_system
  check_kit
  [ -z "$ISO" ] || check_disc
  [ -n "$ISO" ] || [ -d "$GAME" ] || fail "which disc image? For example:" "./setup.sh \"$HOME/Downloads/Super Mario Galaxy 2.rvz\""
  check_game
  ! { built || packed; } || READY=1
  check_room

  mkdir -p "$WORK/home"
  exec 9> "$WORK/lock"
  flock -n 9 || fail "setup is already running."
  : > "$LOG"
  say "$APP_NAME, $(cat "$HERE/app/BUILD-INFO")"
  extract
  if [ -n "$READY" ]; then
    say "the game is already built with this download"
  else
    tools
    generate
    build
  fi
  install_game
  say "all of it took $((SECONDS / 60)) min $((SECONDS % 60)) s"
}
main "$@"
