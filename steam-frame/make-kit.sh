#!/bin/bash
# Desktop: makes what a player downloads, from the last commit. Nothing here reads the disc or the
# code made from it: the player's Frame does that (setup.sh).
#   steam-frame/make-kit.sh [--no-seed] [--no-compilers] [--arch aarch64|x86_64|windows]
# aarch64 is the Steam Frame, x86_64 a Linux PC, windows a Windows PC (its setup is vr/windows/setup).
# Into <project>/builds/setup: Galaxy2VR-Setup-<arch>/Galaxy2VR-Setup and its .tar.gz (.zip) + .sha256.
#   kit/    what the game is built from and with; its fingerprint is what launch.sh compares
#     src/        the sources the game's program needs, with its crates.io crates
#     bin/sb4     the disc reader and code generator, built here
#     lib/        the headset libraries, built here
#     downloads.txt  the compilers: name, sha256, bytes, address
#     nodtool.txt    the same for nodtool, which setup.sh fetches for an encrypted disc image
#   downloads/  the compilers' own archives, unless --no-compilers: then setup.sh fetches them
#   app/    what install.sh puts in place besides (scripts, library pictures, shader seed)
#   source.tar.gz  the whole source tree of the commit (GPL)
# On Windows kit/src is one archive, and nodtool comes along. --no-seed leaves spirv.bin out.
# Environment: LOADER=<libopenxr_loader.so.1>, SEED=<spirv.bin>, OUT=<dir>, DISC=<extracted disc>
# (boundary-check.py then also looks for pieces of its files).
set -eo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
W=$(cd "$HERE/.." && pwd)
P=$(cd "$W/../.." && pwd)
ARCH=aarch64 COMPILERS=1
SEED=${SEED-$P/builds/ship-warm/vr/spirv.bin}
while [ $# -gt 0 ]; do
  case $1 in
    --arch) ARCH=${2:?}; shift ;;
    --no-seed) SEED= ;;
    --no-compilers) COMPILERS= ;;
    *) sed -n '2,21p' "$0" >&2; exit 2 ;;
  esac
  shift
done
case $ARCH in
  aarch64) LOADER=${LOADER:-$P/builds/phase2-arm64/libopenxr_loader.so.1} CMAKE_ARCH=(-DCMAKE_TOOLCHAIN_FILE="$W/vr/arm64-toolchain.cmake") ;;
  x86_64 | windows) LOADER= ;;   # Khronos' own, below
  *) echo "make-kit: --arch aarch64, x86_64 or windows" >&2; exit 2 ;;
esac
OUT=${OUT:-$P/builds/setup}
T=$ARCH-unknown-linux-gnu
[ "$ARCH" != windows ] || { T=x86_64-pc-windows-gnu; COMPILERS=1; }
CACHE=$OUT/cache   # crates.io downloads, and the build folders of sb4 and the libraries
STAGE=$OUT/Galaxy2VR-Setup-$ARCH
K=$STAGE/Galaxy2VR-Setup
B=$HOME/.local/share/af-bench/build.sh
fail() { echo "make-kit: $*" >&2; exit 1; }
[ -z "$(git -C "$W" status --porcelain)" ] || fail "commit first: the kit is made from the last commit"
[ -z "$LOADER" ] || [ -f "$LOADER" ] || fail "missing $LOADER (LOADER=)"
[ -z "$SEED" ] || [ -f "$SEED" ] || fail "missing $SEED (warm-shaders.sh makes it; or --no-seed)"
COMMIT=$(git -C "$W" rev-parse --short HEAD) VERSION=$(cat "$HERE/VERSION")

# Only a folder this script made is emptied.
[ ! -e "$STAGE" ] || [ -f "$STAGE/.make-kit" ] || fail "$STAGE was not made by this script"
rm -rf "${STAGE:?}"
mkdir -p "$K/kit/src" "$K/kit/bin" "$K/kit/lib" "$K/app/art" "$K/licenses" "$CACHE"
: > "$STAGE/.make-kit"

# ---- downloads, by the checksums their makers list
fetch() { # <sha256> <address>: into FILE
  FILE=$OUT/compilers/${2##*/}
  mkdir -p "$OUT/compilers"
  [ -f "$FILE" ] || { curl -fsSL --proto '=https' --retry 3 -o "$FILE.part" "$2" && mv "$FILE.part" "$FILE"; } || fail "$2"
  [ "$(sha256sum "$FILE" | cut -d' ' -f1)" = "$1" ] || fail "$FILE is not the file listed"
}

# ---- the sources of the game's program, from git: nothing untracked can get in
echo "make-kit: sources of $COMMIT"
git -C "$W" archive --format=tar.gz -o "$K/source.tar.gz" --prefix=galaxy2vr-source/ HEAD
S=$K/kit/src
git -C "$W" archive HEAD Cargo.toml LICENSE crates game launcher/icon_resource.rs | tar -x -C "$S"
rm -rf "$S/game/android" "$S/game/stand-in" "$S/game/.cargo"
sed -i 's/^members = .*/members = ["app", "code\/*"]/' "$S/game/Cargo.toml"

# cargo wants to see the generated crates to work out the crates.io ones: empty ones by the same
# names, taken out again below.
C=$S/game/code
PARTS=$(sed -n 's/^name = "sb4-code-\(p[0-9]*\)"$/\1/p' "$S/game/Cargo.lock")
[ -n "$PARTS" ] || fail "no generated crates in game/Cargo.lock"
crate() { # <folder> <name> [part ...]
  mkdir -p "$C/$1/src"; : > "$C/$1/src/lib.rs"
  { printf '[package]\nname = "%s"\nversion = "0.1.0"\nedition = "2024"\n[dependencies]\nsb4-runtime = { path = "../../../crates/runtime" }\n' "$2"
    for p in "${@:3}"; do echo "sb4-code-$p = { path = \"../$p\" }"; done; } > "$C/$1/Cargo.toml"
}
for p in $PARTS; do crate "$p" "sb4-code-$p"; done
# shellcheck disable=SC2086
crate table sb4-code $PARTS

echo "make-kit: crates.io crates"
export CARGO_HOME=$CACHE/cargo-home
unset RUSTFLAGS CARGO_ENCODED_RUSTFLAGS CARGO_BUILD_RUSTFLAGS CARGO_TARGET_DIR
(cd "$S/game" && cargo vendor -q ../vendor > /dev/null)
# The cargo settings of the kit: the crates come from the folder beside, the network is never
# asked, and the compiler options are the ones of game/.cargo/config.toml. setup.sh names the linker.
flags() { git -C "$W" show HEAD:game/.cargo/config.toml | awk -v t="$1" '/^\[/ { on = index($0, t) } on && /^rustflags/'; }
case $ARCH in aarch64) FLAGS=$(flags "[target.$T]") ;; *) FLAGS=$(flags 'target_arch = "x86_64"') ;; esac
[ -n "$FLAGS" ] || fail "no rustflags for $ARCH in game/.cargo/config.toml"
[ "$ARCH" != windows ] || FLAGS='rustflags = ["-C", "target-cpu=x86-64-v3", "-C", "link-self-contained=yes"]'
mkdir -p "$S/game/.cargo"
cat > "$S/game/.cargo/config.toml" << TOML
[net]
offline = true
[source.crates-io]
replace-with = "vendor"
[source.vendor]
directory = "../vendor"
[target.$T]
$FLAGS
TOML
# The two C libraries come ready-made, so that a Windows PC needs no C compiler. Setup.exe fills in the folder.
[ "$ARCH" != windows ] || for l in bzip2:bz2 lzma:lzma; do
  printf '[target.%s.%s]\nrustc-link-search = ["native=@LIBS@"]\nrustc-link-lib = ["static=%s"]\n' "$T" "${l%:*}" "${l#*:}" >> "$S/game/.cargo/config.toml"
done
# Which crates this system's build uses. The others (Windows, macOS, Android) stay as a manifest
# and an empty library: cargo wants to read every one the lock file names.
ALL=$(cd "$S/game" && cargo tree --locked -p sb4-game --target "$T" -e normal,build --prefix none -f '{p}' | awk '{ print $1, substr($2, 2) }' | sort -u)
CRATES=$(printf '%s\n' "$ALL" | wc -l)
field() { awk -v k="$2" -F'"' '/^\[/ { on = $0 == "[package]" } on && $1 ~ "^" k " *= *$" { print $2; exit }' "$1"; }
for d in "$S"/vendor/*; do
  n=$(field "$d/Cargo.toml" name); v=$(field "$d/Cargo.toml" version)
  if printf '%s\n' "$ALL" | grep -qxF "$n $v"; then
    printf '%s %s: %s\n' "$n" "$v" "$(field "$d/Cargo.toml" license)" >> "$K/licenses/crates.txt"
    continue
  fi
  sum=$(sed -n 's/.*"package":"\([0-9a-f]*\)".*/\1/p' "$d/.cargo-checksum.json")
  find "$d" -mindepth 1 ! -path "$d/Cargo.toml" -delete
  mkdir "$d/src"; : > "$d/src/lib.rs"
  printf '{"files":{},"package":"%s"}\n' "$sum" > "$d/.cargo-checksum.json"
done
(cd "$S/game" && cargo metadata --locked --format-version 1 > /dev/null) || fail "cargo does not take the kit's sources"
rm -rf "${C:?}"

# ---- sb4 and the headset libraries for the player's system, without this computer's folders in them
MAP="-O2 -g -DNDEBUG -ffile-prefix-map=$W=/galaxy2vr"
RUST=1.100.1 ZIG=0.15.2
DIST=https://static.rust-lang.org/dist
XR=1.1.63 SDL=3.4.22   # Khronos' OpenXR loader for a PC, and SDL for Linux ones
frame_binaries() {
echo "make-kit: sb4"
(cd "$W"
 export RUSTFLAGS="--remap-path-prefix=$W=/galaxy2vr --remap-path-prefix=$CACHE/cargo-home=/cargo"
 export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER=$W/vr/arm64-cc.sh CC_aarch64_unknown_linux_gnu=$W/vr/arm64-cc.sh AR_aarch64_unknown_linux_gnu=llvm-ar
 export CFLAGS="-ffile-prefix-map=$CACHE/cargo-home=/cargo"
 "$B" cargo build --release --locked -q -j4 -p sb4 --target "$T" --target-dir "$CACHE/target")
llvm-strip -o "$K/kit/bin/sb4" "$CACHE/target/$T/release/sb4"
chmod 755 "$K/kit/bin/sb4"
echo "make-kit: libraries"
cmake --fresh -S "$W/vr" -B "$CACHE/lib-$ARCH" -G Ninja "${CMAKE_ARCH[@]}" -DCMAKE_BUILD_TYPE=RelWithDebInfo \
  -DCMAKE_C_FLAGS_RELWITHDEBINFO="$MAP" -DCMAKE_CXX_FLAGS_RELWITHDEBINFO="$MAP" \
  -DOPENXR_LOADER="$LOADER" -DOPENXR_SONAME=libopenxr_loader.so.1 > "$CACHE/lib-$ARCH.log" || fail "cmake: $CACHE/lib-$ARCH.log"
"$B" ninja -j4 -C "$CACHE/lib-$ARCH" galaxyvr gq_glsl >> "$CACHE/lib-$ARCH.log" || fail "ninja: $CACHE/lib-$ARCH.log"
for f in "$CACHE/lib-$ARCH/libgalaxyvr.so" "$CACHE/lib-$ARCH/libgq_glsl.so"; do llvm-strip --strip-debug -o "$K/kit/lib/${f##*/}" "$f"; done
cp "$LOADER" "$K/kit/lib/libopenxr_loader.so.1"
chmod 755 "$K"/kit/lib/*
}
# On Ubuntu 24.04 in a container, for its older C library. The compiler is the one in the kit.
linux_binaries() {
  local image=localhost/galaxy2-pc-linux:2 c=$CACHE/pc-linux g
  g=$(cd "$W" && cd "$(git rev-parse --git-common-dir)" && pwd)
  podman image exists "$image" || podman build -t "$image" "$W/vr/linux" || fail "the container"
  mkdir -p "$c"
  if [ ! -x "$c/rust-$RUST/bin/cargo" ]; then
    for p in rustc cargo rust-std; do
      mkdir -p "$c/rust-$RUST"
      tar -xJf "$OUT/compilers/$p-$RUST-$T.tar.xz" -C "$c/rust-$RUST" --strip-components=2 || fail "$p (run this once more after the compilers are fetched)"
    done
  fi
  fetch 5b8dac0608f49498fe8e95f562fe6bcf0bc781e561f137348a8c251d06a88b6f "https://github.com/KhronosGroup/OpenXR-SDK/archive/refs/tags/release-$XR.tar.gz"
  tar -xzf "$FILE" -C "$c"
  # Sound. Not every system has SDL 3, and this one only loads what the system does have.
  fetch 60311d7eb782ba4db8dcf29c01c25e04071973a464a31dd96016dcdbe3ec9427 "https://github.com/libsdl-org/SDL/releases/download/release-$SDL/SDL3-$SDL.tar.gz"
  tar -xzf "$FILE" -C "$c"
  in_linux() { "$B" podman run --rm --security-opt label=disable -v "$g:$g:ro" -v "$W:$W:ro" -v "$CACHE:$CACHE" -w "$W" \
    -e CARGO_HOME="$CACHE/cargo-home" -e PATH="$c/rust-$RUST/bin:/usr/bin:/bin" -e CFLAGS="-ffile-prefix-map=$CACHE/cargo-home=/cargo" \
    -e RUSTFLAGS="--remap-path-prefix=$W=/galaxy2vr --remap-path-prefix=$CACHE/cargo-home=/cargo" "$image" "$@"; }
  local alone="-static-libstdc++ -static-libgcc"   # a PC's own C++ library can be older
  echo "make-kit: sb4"
  in_linux cargo build --release --locked -q -j4 -p sb4 --target "$T" --target-dir "$c/target" || fail "sb4"
  echo "make-kit: libraries"
  { in_linux cmake --fresh -G Ninja -S "$c/OpenXR-SDK-release-$XR" -B "$c/xr" -DCMAKE_BUILD_TYPE=Release -DBUILD_TESTS=OFF -DDYNAMIC_LOADER=ON \
      -DCMAKE_CXX_FLAGS="-ffile-prefix-map=$c=/build" -DCMAKE_C_FLAGS="-ffile-prefix-map=$c=/build" -DCMAKE_SHARED_LINKER_FLAGS="$alone" &&
    in_linux ninja -j4 -C "$c/xr" openxr_loader &&
    in_linux cmake --fresh -G Ninja -S "$c/SDL3-$SDL" -B "$c/sdl" -DCMAKE_BUILD_TYPE=Release -DSDL_UNIX_CONSOLE_BUILD=ON -DSDL_X11=OFF -DSDL_WAYLAND=OFF -DSDL_STATIC=OFF -DSDL_TEST_LIBRARY=OFF \
      -DCMAKE_C_FLAGS="-ffile-prefix-map=$c=/build" &&
    in_linux ninja -j4 -C "$c/sdl" &&
    in_linux cmake --fresh -G Ninja -S "$W/vr" -B "$c/lib" -DCMAKE_BUILD_TYPE=RelWithDebInfo -DCMAKE_SHARED_LINKER_FLAGS="$alone" \
      -DCMAKE_C_FLAGS_RELWITHDEBINFO="$MAP" -DCMAKE_CXX_FLAGS_RELWITHDEBINFO="$MAP" -DGQ_GLSLANG_LIB_DIR=/usr/lib/x86_64-linux-gnu \
      -DOPENXR_LOADER="$c/xr/src/loader/libopenxr_loader.so" -DOPENXR_SONAME=libopenxr_loader.so.1 &&
    in_linux ninja -j4 -C "$c/lib" galaxyvr gq_glsl; } > "$CACHE/lib-$ARCH.log" 2>&1 || fail "$CACHE/lib-$ARCH.log"
  llvm-strip -o "$K/kit/bin/sb4" "$c/target/$T/release/sb4"
  for f in "$c/lib/libgalaxyvr.so" "$c/lib/libgq_glsl.so"; do llvm-strip --strip-debug -o "$K/kit/lib/${f##*/}" "$f"; done
  llvm-strip --strip-debug -o "$K/kit/lib/libopenxr_loader.so.1" "$c/xr/src/loader/libopenxr_loader.so.$XR"
  cp "$c/OpenXR-SDK-release-$XR/LICENSE" "$K/licenses/openxr_loader.txt"
  llvm-strip --strip-debug -o "$K/kit/lib/libSDL3.so.0" "$c/sdl/libSDL3.so.0"
  cp "$c/SDL3-$SDL/LICENSE.txt" "$K/licenses/SDL3.txt"
  chmod 755 "$K/kit/bin/sb4" "$K"/kit/lib/*
}
windows_binaries() {
  local w=$CACHE/windows
  echo "make-kit: sb4, setup and libraries"
  { "$B" "$W/vr/windows/build.sh" "$w" tools && "$B" "$W/vr/windows/build.sh" "$w" library; } > "$CACHE/lib-$ARCH.log" 2>&1 || fail "$CACHE/lib-$ARCH.log"
  cp "$w"/tools/{sb4,dlltool}.exe "$K/kit/bin/"
  cp "$w/tools/Setup.exe" "$K/"
  cp "$w/tools/Galaxy2VR.exe" "$HERE/art/icon.ico" "$K/app/"
  cp "$w"/player/{galaxyvr,gq_glsl,openxr_loader}.dll "$K/kit/lib/"
  cp "$w/player/openxr_loader-LICENSE.txt" "$K/licenses/openxr_loader.txt"
  mkdir "$S/libs"; cp "$w"/tools/lib{bz2,lzma,avrt}.a "$S/libs/"
  # What setup.exe itself is made of.
  (cd "$W/vr/windows/setup" && cargo tree --locked --target "$T" -e normal,build --prefix none -f '{p}: {l}' | sed 's/ (.*)//' | sort -u) > "$K/licenses/setup-crates.txt"
}

# ---- the compilers: official releases
case $ARCH in
  aarch64) set -- 1c195c642704e29d908f784e4df6b3fd90bc792f8ac8a1b222b1dfa36c8f9e40 69853288 \
    c1996df187de68a3b637a211424ad17988c78eed483199067333081f38989ee9 10570804 \
    0d3133492cb063e54073458f05dc59d7ec05a944f6942f47854b6aef74b6ec26 31528640 \
    958ed7d1e00d0ea76590d27666efbf7a932281b3d7ba0c6b01b0ff26498f667f 49471996 ;;
  x86_64) set -- e8e8f0a79da23a7526aea34f2da59e96ea8f51e4ef5e5a3831f71f41e63a495e 84930740 \
    f0a81f7ea2e3238e85fadb3b9f5bc03111ed368697a04dd350567f6ed836d638 10932160 \
    27c6ff8ce7d6a968dc98c74e0c214a92a1e7b61d7c2b027189040bc649a4bdc1 31378852 \
    02aa270f183da276e5b5920b1dac44a63f1a49e55050ebde3aecc9eb82f93239 53733924 ;;
  windows) set -- d22d212fae56034ed225dc690816add8c5c66e79ef9b1bf2099487abec7a7e35 104204148 bd14749fe374b07fec634468ca97030abe0fbe881ac5bbee4b526ece1a17d09c 12164792 3a0f58898d137dd68c8cfc3533989914420d7f4135cde62fbefec2d9a83058d6 28129876 57952de9d26e918229a67875aac81729e18932592af6c21a2de1224594da63a6 5486912 ;;
esac
cat > "$K/kit/downloads.txt" << TXT
rustc $1 $2 $DIST/rustc-$RUST-$T.tar.xz
cargo $3 $4 $DIST/cargo-$RUST-$T.tar.xz
rust-std $5 $6 $DIST/rust-std-$RUST-$T.tar.xz
$([ "$ARCH" = windows ] && echo "rust-mingw $7 $8 $DIST/rust-mingw-$RUST-$T.tar.xz" || echo "zig $7 $8 https://ziglang.org/download/$ZIG/zig-$ARCH-linux-$ZIG.tar.xz")
TXT
# The same release as KartFrame's.
case $ARCH in
  aarch64) set -- b0d94617ed2393334845669cc1f74f1e4fce0d6acb24e8be28c479689a1b907b 3160104 ;;
  x86_64) set -- f853b83268b9542faf0d28815bc3a23c090ae28ebf397e46f99cbb08122c8307 3570456 ;;
  windows) set -- 1e150e33b88157527f96caea89ad12267aed8b117180c9ebaa89ebe89c1d948d 3347968 ;;
esac
NOD=https://github.com/encounter/nod/releases/download/v2.0.0-alpha.10
if [ "$ARCH" = windows ]; then
  fetch "$1" "$NOD/nodtool-windows-x86_64.exe"
  cp "$FILE" "$K/kit/bin/nodtool.exe"
  fetch 544ffe9befaefa6b59ab1fdde58789069ba7c1b65432bdea273a16b2117909b7 https://raw.githubusercontent.com/encounter/nod/v2.0.0-alpha.10/LICENSE-MIT
  cp "$FILE" "$K/licenses/nodtool.txt"
else
  echo "nodtool $1 $2 $NOD/nodtool-linux-$ARCH" > "$K/kit/nodtool.txt"
fi
if [ -n "$COMPILERS" ]; then
  echo "make-kit: compilers"
  mkdir -p "$K/downloads"
  while read -r _ want _ url; do
    fetch "$want" "$url"
    cp "$FILE" "$K/downloads/"
  done < "$K/kit/downloads.txt"
fi
case $ARCH in aarch64) frame_binaries ;; x86_64) linux_binaries ;; windows) windows_binaries ;; esac
# The newest C library any of the kit's programs asks for.
LINK=2.42
if [ "$ARCH" = windows ]; then
  GLIBC=
  { printf 'arch=x86_64\nversion=%s\ncrates=%s\n' "$VERSION" "$CRATES"
    for m in "$S"/game/regions/*.map; do n=${m##*/}; echo "dol.${n%.map}=$(sed -n 's/^sha256 //p' "$m")"; done; } > "$K/kit/kit.txt"
  # One archive: thousands of small files take Windows long to unpack.
  tar --sort=name --owner=0 --group=0 --numeric-owner --mtime='2026-01-01 00:00Z' -C "$K/kit" -c src | xz -T4 -6 > "$K/kit/src.tar.xz"
  rm -rf "${S:?}"
else
GLIBC=$(readelf --dyn-syms -W "$K/kit/bin/sb4" "$K"/kit/lib/* | grep -oE '@GLIBC_[0-9.]+' | sed 's/.*_//' | sort -Vu | tail -n 1)
# `link`: the C library the player's game is linked for.
[ "$ARCH" != x86_64 ] || LINK=$GLIBC
printf 'arch=%s\nglibc=%s\nlink=%s\ncrates=%s\n' "$ARCH" "$GLIBC" "$LINK" "$CRATES" > "$K/kit/kit.txt"
fi

# ---- the fingerprint: of the list of every file in kit/
(cd "$K/kit" && find . -type f ! -name kit.sha256 ! -name fingerprint -print0 | LC_ALL=C sort -z | xargs -0 sha256sum > kit.sha256
 sha256sum kit.sha256 | cut -d' ' -f1 > fingerprint)

# ---- the rest
if [ "$ARCH" = windows ]; then
  cp "$HERE/SETUP.md" "$W/LICENSE" "$W/vr/THIRD_PARTY_NOTICES.md" "$K/"
else
for f in app-name.sh gate.sh launch.sh install.sh uninstall.sh steam-cef.py get-art.py vrtiming.py; do cp "$HERE/$f" "$K/app/$f"; done
cp "$HERE"/art/*.png "$HERE/art/CREDITS.md" "$K/app/art/"
cp "$HERE/setup.sh" "$HERE/SETUP.md" "$W/LICENSE" "$W/vr/THIRD_PARTY_NOTICES.md" "$K/"
fi
cp "$W/LICENSE" "$W/vr/THIRD_PARTY_NOTICES.md" "$K/app/"
[ -z "$SEED" ] || cp "$SEED" "$K/app/spirv.bin"
[ "$ARCH" = windows ] || chmod 755 "$K/setup.sh" "$K"/app/*.sh
echo "$VERSION, commit $COMMIT, kit $(cut -c1-12 "$K/kit/fingerprint")" > "$K/app/BUILD-INFO"

# Same inputs, same tarball: fixed order, owner and times.
TAR=$OUT/galaxy2vr-setup-$VERSION-$ARCH.tar.gz
case $ARCH in x86_64) TAR=${TAR/-x86_64/-linux-x86_64} ;; windows) TAR=$OUT/galaxy2vr-setup-$VERSION-windows-x64.zip ;; esac
rm -f "$TAR" "$TAR.sha256"
if [ "$ARCH" = windows ]; then
python3 -I - "$STAGE" "$TAR.new" << 'PY'
import os, sys, zipfile
stage, out = sys.argv[1:]
names = sorted(os.path.relpath(os.path.join(d, n), stage) for d, _, ns in os.walk(os.path.join(stage, 'Galaxy2VR-Setup')) for n in ns)
with zipfile.ZipFile(out, 'w') as z:
    for n in names:
        i = zipfile.ZipInfo(n, (2026, 1, 1, 0, 0, 0))
        i.compress_type = zipfile.ZIP_STORED if n.endswith(('.xz', '.gz')) else zipfile.ZIP_DEFLATED
        with open(os.path.join(stage, n), 'rb') as f: z.writestr(i, f.read())
PY
else
(cd "$STAGE" && find Galaxy2VR-Setup -print0 | LC_ALL=C sort -z |
  tar --no-recursion --owner=0 --group=0 --numeric-owner --mtime='2026-01-01 00:00Z' --null -T - -c | gzip -9n > "$TAR.new")
fi
python3 -I "$HERE/boundary-check.py" "$TAR.new" ${DISC:+--disc "$DISC"}
mv "$TAR.new" "$TAR"
(cd "$OUT" && sha256sum "${TAR##*/}" > "$TAR.sha256")
echo "make-kit: $TAR ($(du -h "$TAR" | cut -f1), $(du -sh "$K" | cut -f1) unpacked, $CRATES crates${GLIBC:+, glibc $GLIBC or newer})"
