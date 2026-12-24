#!/bin/bash
# Desktop: makes the folder that goes on the Frame, <project>/builds/ship-frame/<folder>.
#   steam-frame/build.sh [--no-compile]
# Environment: LIBS=<dir with the arm64 libraries> (default builds/phase2-arm64), OUT=<dir>,
# SEED=<spirv.bin> (default builds/ship-warm/vr/spirv.bin if warm-shaders.sh made one).
# The game program holds code made from the disc: the folder stays out of git and off the
# internet. The game files are never part of it.
set -e
HERE=$(cd "$(dirname "$0")" && pwd)
W=$(cd "$HERE/.." && pwd)
P=$(cd "$W/../.." && pwd)
. "$HERE/app-name.sh"
LIBS=${LIBS:-$P/builds/phase2-arm64}
OUT=${OUT:-$P/builds/ship-frame/$FOLDER}
SEED=${SEED:-$P/builds/ship-warm/vr/spirv.bin}
SB4=${SB4:-$P/builds/dev/sb4}  # the recompiler, from these sources
GAME=$W/game/target/aarch64-unknown-linux-gnu/release/sb4-game
B=$HOME/.local/share/af-bench/build.sh

if [ "${1:-}" != --no-compile ]; then
  (cd "$W" && "$SB4" recompile extracted --out game/code --config game/sb4.cfg)
  (cd "$W/game" && "$B" cargo build --release --offline -j4 --target aarch64-unknown-linux-gnu -p sb4-game)
fi
for f in "$GAME" "$LIBS/libgalaxyvr.so" "$LIBS/libgq_glsl.so" "$LIBS/libopenxr_loader.so.1"; do
  [ -f "$f" ] || { echo "build: missing $f" >&2; exit 1; }
  file -L "$f" | grep -q 'ARM aarch64' || { echo "build: $f is not arm64" >&2; exit 1; }
done

# Only a folder this script made is emptied.
if [ -e "$OUT" ] && [ ! -f "$OUT/BUILD-INFO" ]; then
  echo "build: $OUT exists and was not made by this script" >&2; exit 1
fi
rm -rf "${OUT:?}"
mkdir -p "$OUT"
: > "$OUT/BUILD-INFO"
cp "$GAME" "$LIBS/libgalaxyvr.so" "$LIBS/libgq_glsl.so" "$LIBS/libopenxr_loader.so.1" "$OUT/"
for f in app-name.sh gate.sh launch.sh install.sh uninstall.sh steam-cef.py get-art.py hs-run.sh vrtiming.py; do cp "$HERE/$f" "$OUT/"; done
mkdir -p "$OUT/art"
cp "$HERE"/art/*.png "$HERE/art/CREDITS.md" "$OUT/art/"
cp "$W/LICENSE" "$W/vr/THIRD_PARTY_NOTICES.md" "$OUT/"
[ ! -f "$SEED" ] || cp "$SEED" "$OUT/spirv.bin"
chmod +x "$OUT"/*.sh "$OUT/sb4-game"
{
  echo "commit $(git -C "$W" rev-parse --short HEAD)$([ -z "$(git -C "$W" status --porcelain)" ] || echo '+changes'), built $(date '+%F %H:%M')"
  echo "libraries from $LIBS"
  (cd "$OUT" && sha256sum sb4-game ./*.so ./*.so.1)
} > "$OUT/BUILD-INFO"
echo "build: $OUT ($(du -sh "$OUT" | cut -f1))"
[ -f "$OUT/spirv.bin" ] || echo "build: no shader cache seed (steam-frame/warm-shaders.sh makes one)"
