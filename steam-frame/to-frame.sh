#!/bin/bash
# Desktop. Only with the owner's OK: it writes to the Frame.
#   steam-frame/to-frame.sh app    copy build.sh's folder over and run its install.sh
#   steam-frame/to-frame.sh game   copy the game files (about 1.3 GB)
# FRAME=<ssh name> (default frame), PACKAGE=<folder>, GAME=<extracted disc>.
set -e
HERE=$(cd "$(dirname "$0")" && pwd)
P=$(cd "$HERE/../../.." && pwd)
. "$HERE/app-name.sh"
. "$HERE/gate.sh"
FRAME=${FRAME:-frame}
PACKAGE=${PACKAGE:-$P/builds/ship-frame/$FOLDER}
GAME=${GAME:-$HERE/../extracted}
case ${1:-} in app | game) ;; *) echo "usage: $0 app|game" >&2; exit 2 ;; esac
[ ! -e "$HOME/.cache/headset-in-use" ] || { echo "to-frame: ~/.cache/headset-in-use exists; the Frame is not touched" >&2; exit 1; }
# The Frame's own gate, run there.
ssh -o ConnectTimeout=10 "$FRAME" bash -s << EOS || exit 1
$(declare -f gate)
gate to-frame
EOS

if [ "$1" = app ]; then
  [ -f "$PACKAGE/BUILD-INFO" ] || { echo "to-frame: no package in $PACKAGE (build.sh)" >&2; exit 1; }
  IN=.cache/$FOLDER-incoming
  ssh "$FRAME" "rm -rf ~/${IN:?} && mkdir -p ~/${IN:?}"
  scp -q -l 20000 -r "$PACKAGE/." "$FRAME:$IN/"
  rc=0
  ssh "$FRAME" "~/$IN/install.sh" || rc=$?
  ssh "$FRAME" "rm -rf ~/${IN:?}"
  exit $rc
fi
# What the game reads: the program and disc files, and the disc's ticket, TMD and header.
PARTS="sys files disc tmd.bin ticket.bin"
for p in $PARTS; do [ -e "$GAME/$p" ] || { echo "to-frame: no $p in $GAME" >&2; exit 1; }; done
D=.local/share/$FOLDER/game
ssh "$FRAME" "mkdir -p ~/$D && df -h /home | tail -1"
(cd "$GAME" && rsync -a --delete --bwlimit=2500 --info=progress2 $PARTS "$FRAME:$D/")
