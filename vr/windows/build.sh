#!/bin/bash
# build.sh OUT [library|game|tools|all]: Galaxy 2 VR for 64-bit Windows, built on Linux in a container
# (podman), into the folder OUT:
#   OUT/player   what goes beside each other on a PC: sb4-game.exe, galaxyvr.dll, gq_glsl.dll,
#                openxr_loader.dll, and dff_render.exe for tests
#   OUT/tools    (only with `tools`) what the Windows download has besides: sb4.exe, Setup.exe,
#                Galaxy2VR.exe, dlltool.exe (vr/windows/setup), and the libraries the game links
#   OUT/library, OUT/game, OUT/cargo   the builds themselves, to go on from
#   OUT/openxr   the OpenXR loader: Khronos' own release, checked by its sum
# The game needs game/code (docs in the FaceShip repo) made first. BASE=<image> is what the
# container starts from, IMAGE its name, JOBS the number of compilers at once (4).
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd); tree=$(cd "$here/../.." && pwd)
[ $# -ge 1 ] || { sed -n '2,13s/^# \{0,1\}//p' "$0"; exit 2; }
mkdir -p "$1"; out=$(cd "$1" && pwd); what=${2:-all}
image=${IMAGE:-localhost/galaxy2-mingw64} jobs=${JOBS:-4}
target=x86_64-pc-windows-gnu

podman image exists "$image" || podman build ${BASE:+--build-arg "BASE=$BASE"} -t "$image" "$here"

# No folder of this computer in what comes out.
map="-ffile-prefix-map=$tree=/galaxy2vr -ffile-prefix-map=$out=/build"
git=$(cd "$tree" && cd "$(git rev-parse --git-common-dir)" && pwd)
run() { # in the container, with the sources read-only (and the clone's .git: the game's build notes its commit)
  podman run --rm --security-opt label=disable -v "$git:$git:ro" -v "$tree:$tree:ro" -v "$out:$out" -w "$1" \
    -e CARGO_HOME="$out/cargo" -e CARGO_TARGET_DIR="$out/game" \
    -e CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc \
    -e CC_x86_64_pc_windows_gnu=x86_64-w64-mingw32-gcc -e AR_x86_64_pc_windows_gnu=x86_64-w64-mingw32-ar \
    -e CFLAGS="$map" -e "CARGO_TARGET_X86_64_PC_WINDOWS_GNU_RUSTFLAGS=$rust" "$image" "${@:2}"
}
rust="--remap-path-prefix=$tree=/galaxy2vr --remap-path-prefix=$out=/build"
mkdir -p "$out/player"

if [ "$what" = library ] || [ "$what" = all ]; then
  version=1.1.63 sum=01c631aeabbfe0879540f77ef833416c532a20746285b494630160c23588b771
  zip=openxr_loader_windows-$version.zip
  if ! echo "$sum  $out/$zip" | sha256sum -c --status 2>/dev/null; then
    curl -fL --no-progress-meter -o "$out/$zip" "https://github.com/KhronosGroup/OpenXR-SDK-Source/releases/download/release-$version/$zip"
    echo "$sum  $out/$zip" | sha256sum -c -
  fi
  rm -rf "$out/openxr"; mkdir "$out/openxr"
  unzip -q "$out/$zip" -d "$out/openxr"
  run "$out" cmake -G Ninja -S "$tree/vr" -B "$out/library" -DCMAKE_BUILD_TYPE=RelWithDebInfo \
    -DCMAKE_C_FLAGS="$map" -DCMAKE_CXX_FLAGS="$map" \
    -DCMAKE_TOOLCHAIN_FILE="$here/toolchain.cmake" \
    -DGQ_GLSLANG_LIB_DIR=/usr/x86_64-w64-mingw32/sys-root/mingw/lib \
    -DOPENXR_LOADER="$out/openxr/x64/bin/openxr_loader.dll"
  run "$out" ninja -C "$out/library" -j "$jobs"
  cp "$out"/library/{galaxyvr.dll,gq_glsl.dll,dff_render.exe} "$out/openxr/x64/bin/openxr_loader.dll" "$out/player/"
  cp "$out/openxr/share/doc/openxr/LICENSE" "$out/player/openxr_loader-LICENSE.txt"
  # Without the symbols, which stay in OUT/library.
  run "$out/player" x86_64-w64-mingw32-strip --strip-debug galaxyvr.dll gq_glsl.dll dff_render.exe
fi
if [ "$what" = tools ]; then
  rust+=" -C strip=symbols"
  mkdir -p "$out/tools"
  run "$tree" cargo build --release --locked -j "$jobs" --target $target -p sb4
  run "$here/setup" cargo build --release --locked -j "$jobs" --target $target
  cp "$out/game/$target/release"/{sb4,Setup,Galaxy2VR,dlltool}.exe "$out/tools/"
  for lib in liblzma libbz2; do
    cp "$(find "$out/game/$target/release/build" -name $lib.a -printf '%T@ %p\n' | sort -n | tail -n 1 | cut -d' ' -f2-)" "$out/tools/"
  done
  # The import library of avrt.dll, which Rust's own set doesn't have.
  run "$out" cp /usr/x86_64-w64-mingw32/sys-root/mingw/lib/libavrt.a "$out/tools/"
  ls -l "$out/tools"
fi
if [ "$what" = game ] || [ "$what" = all ]; then
  rust+=" -C target-cpu=x86-64-v3"   # a variable for cargo replaces the ones in game/.cargo
  run "$tree/game" cargo build --release --locked -j "$jobs" --target $target -p sb4-game
  cp "$out/game/$target/release/sb4-game.exe" "$out/player/"
fi
[ "$what" = tools ] || ls -l "$out/player"
