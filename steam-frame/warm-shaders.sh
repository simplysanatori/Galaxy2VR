#!/bin/bash
# Desktop: makes a shader cache seed (spirv.bin) for the package by playing levels on the mock
# headset. GalaxyFrame's warm-shaders.sh runs a headless player on the Frame, which this build
# does not have; the seed is the part that carries over: the Vulkan renderer builds every program
# in it at start.
#   steam-frame/warm-shaders.sh [Galaxy[:scenario] ...]     about 2 minutes of a mock slot each
# Needs the x86 build (game/target/release) and libraries (LIB=, default builds/phase2-x86).
# Only what these runs drew is in it; run it again after the diorama or the renderer changes.
set -e
HERE=$(cd "$(dirname "$0")" && pwd)
W=$(cd "$HERE/.." && pwd)
P=$(cd "$W/../.." && pwd)
. "$HERE/hs/presses.sh"
OUT=${OUT:-$P/builds/ship-warm}
LIB=${LIB:-$P/builds/phase2-x86/libgalaxyvr.so}
MOCK=$P/builds/smoke/xrmock/runtime.json
[ -f "$LIB" ] && [ -f "$MOCK" ] && [ -x "$W/game/target/release/sb4-game" ] || { echo "warm: missing the x86 build, library or mock" >&2; exit 1; }
[ $# -gt 0 ] || set -- StarCreekGalaxy:1 YosshiHomeGalaxy:1 CloudGardenGalaxy:1
mkdir -p "$OUT"
for stage in "$@"; do
  # The diorama draws with programs of its own; title and storybook are on the screen anyway.
  printf '[headset]\ngiant_screen = 0\n' > "$OUT/settings.toml"
  rm -rf "${OUT:?}/nand"
  mkdir "$OUT/nand"
  echo "warm: $stage"
  # shellcheck disable=SC2086
  (cd "$W" && AF_MOCK=1 "$HOME/.local/share/af-bench/test.sh" 130 env \
    SB4_VR_LIB="$LIB" SB4_STAGE_ANYWHERE=1 XR_RUNTIME_JSON="$MOCK" MOCK_XR_TRACE="$OUT/xr.trace" MOCK_XR_PROFILE=frame \
    MOCK_XR_SECONDS=0 MOCK_XR_EYE_SIZE=1728x1728 \
    game/target/release/sb4-game --vr --disc extracted --nand "$OUT/nand" --settings "$OUT/settings.toml" --mute --timeout 110 \
    $TO_LEVEL --stage "$stage@f3400" > "$OUT/${stage%%:*}.log" 2>&1) || true
  grep -a 'SPIR-V cache' "$OUT/vr/petari_log.txt" 2> /dev/null | tail -n 1 || true
done
[ -f "$OUT/vr/spirv.bin" ] || { echo "warm: no spirv.bin was made; see $OUT" >&2; exit 1; }
echo "warm: $(du -h "$OUT/vr/spirv.bin" | cut -f1) in $OUT/vr/spirv.bin"
