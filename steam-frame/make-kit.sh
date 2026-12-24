#!/bin/bash
# Desktop: makes what a player downloads, from the last commit. Nothing here reads the disc or the
# code made from it: the player's Frame does that (setup.sh).
#   steam-frame/make-kit.sh [--no-seed] [--no-compilers] [--arch x86_64]
# Into <project>/builds/setup: Galaxy2VR-Setup-<arch>/Galaxy2VR-Setup and its .tar.gz + .sha256.
#   kit/    what the game is built from and with; its fingerprint is what launch.sh compares
#     src/        the sources the game's program needs, with its crates.io crates
#     bin/sb4     the disc reader and code generator, built here
#     lib/        the headset libraries, built here
#     downloads.txt  the compilers: name, sha256, bytes, address
#     nodtool.txt    the same for nodtool, which setup.sh fetches for an encrypted disc image
#   downloads/  the compilers' own archives, unless --no-compilers: then setup.sh fetches them
#   app/    what install.sh puts in place besides (scripts, library pictures, shader seed)
#   source.tar.gz  the whole source tree of the commit (GPL)
# --arch x86_64 is a kit for this computer, only to test setup.sh. --no-seed leaves spirv.bin out.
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
    *) sed -n '2,20p' "$0" >&2; exit 2 ;;
  esac
  shift
done
case $ARCH in
  aarch64) LOADER=${LOADER:-$P/builds/phase2-arm64/libopenxr_loader.so.1} CMAKE_ARCH=(-DCMAKE_TOOLCHAIN_FILE="$W/vr/arm64-toolchain.cmake") ;;
  x86_64) LOADER=${LOADER:-$HOME/.local/share/Steam/steamapps/common/SteamVR/bin/linux64/libopenxr_loader.so} CMAKE_ARCH=() ;;
  *) echo "make-kit: --arch aarch64 or x86_64" >&2; exit 2 ;;
esac
OUT=${OUT:-$P/builds/setup}
T=$ARCH-unknown-linux-gnu
CACHE=$OUT/cache   # crates.io downloads, and the build folders of sb4 and the libraries
STAGE=$OUT/Galaxy2VR-Setup-$ARCH
K=$STAGE/Galaxy2VR-Setup
B=$HOME/.local/share/af-bench/build.sh
fail() { echo "make-kit: $*" >&2; exit 1; }
[ -z "$(git -C "$W" status --porcelain)" ] || fail "commit first: the kit is made from the last commit"
[ -f "$LOADER" ] || fail "missing $LOADER (LOADER=)"
[ -z "$SEED" ] || [ -f "$SEED" ] || fail "missing $SEED (warm-shaders.sh makes it; or --no-seed)"
COMMIT=$(git -C "$W" rev-parse --short HEAD) VERSION=$(cat "$HERE/VERSION")

# Only a folder this script made is emptied.
[ ! -e "$STAGE" ] || [ -f "$STAGE/.make-kit" ] || fail "$STAGE was not made by this script"
rm -rf "${STAGE:?}"
mkdir -p "$K/kit/src" "$K/kit/bin" "$K/kit/lib" "$K/app/art" "$K/licenses" "$CACHE"
: > "$STAGE/.make-kit"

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
echo "make-kit: sb4"
(cd "$W"
 export RUSTFLAGS="--remap-path-prefix=$W=/galaxy2vr --remap-path-prefix=$CACHE/cargo-home=/cargo"
 if [ "$ARCH" = aarch64 ]; then
   export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER=$W/vr/arm64-cc.sh CC_aarch64_unknown_linux_gnu=$W/vr/arm64-cc.sh AR_aarch64_unknown_linux_gnu=llvm-ar
 fi
 export CFLAGS="-ffile-prefix-map=$CACHE/cargo-home=/cargo"
 "$B" cargo build --release --locked -q -j4 -p sb4 --target "$T" --target-dir "$CACHE/target")
llvm-strip -o "$K/kit/bin/sb4" "$CACHE/target/$T/release/sb4"
chmod 755 "$K/kit/bin/sb4"
echo "make-kit: libraries"
MAP="-O2 -g -DNDEBUG -ffile-prefix-map=$W=/galaxy2vr"
cmake --fresh -S "$W/vr" -B "$CACHE/lib-$ARCH" -G Ninja "${CMAKE_ARCH[@]}" -DCMAKE_BUILD_TYPE=RelWithDebInfo \
  -DCMAKE_C_FLAGS_RELWITHDEBINFO="$MAP" -DCMAKE_CXX_FLAGS_RELWITHDEBINFO="$MAP" \
  -DOPENXR_LOADER="$LOADER" -DOPENXR_SONAME=libopenxr_loader.so.1 > "$CACHE/lib-$ARCH.log" || fail "cmake: $CACHE/lib-$ARCH.log"
"$B" ninja -j4 -C "$CACHE/lib-$ARCH" galaxyvr gq_glsl >> "$CACHE/lib-$ARCH.log" || fail "ninja: $CACHE/lib-$ARCH.log"
for f in "$CACHE/lib-$ARCH/libgalaxyvr.so" "$CACHE/lib-$ARCH/libgq_glsl.so"; do llvm-strip --strip-debug -o "$K/kit/lib/${f##*/}" "$f"; done
cp "$LOADER" "$K/kit/lib/libopenxr_loader.so.1"
chmod 755 "$K"/kit/lib/*

# ---- the compilers: official releases, by the checksums their makers list
RUST=1.100.1 ZIG=0.15.2
case $ARCH in
  aarch64) set -- 1c195c642704e29d908f784e4df6b3fd90bc792f8ac8a1b222b1dfa36c8f9e40 69853288 \
    c1996df187de68a3b637a211424ad17988c78eed483199067333081f38989ee9 10570804 \
    0d3133492cb063e54073458f05dc59d7ec05a944f6942f47854b6aef74b6ec26 31528640 \
    958ed7d1e00d0ea76590d27666efbf7a932281b3d7ba0c6b01b0ff26498f667f 49471996 ;;
  x86_64) set -- e8e8f0a79da23a7526aea34f2da59e96ea8f51e4ef5e5a3831f71f41e63a495e 84930740 \
    f0a81f7ea2e3238e85fadb3b9f5bc03111ed368697a04dd350567f6ed836d638 10932160 \
    27c6ff8ce7d6a968dc98c74e0c214a92a1e7b61d7c2b027189040bc649a4bdc1 31378852 \
    02aa270f183da276e5b5920b1dac44a63f1a49e55050ebde3aecc9eb82f93239 53733924 ;;
esac
cat > "$K/kit/downloads.txt" << TXT
rustc $1 $2 https://static.rust-lang.org/dist/rustc-$RUST-$T.tar.xz
cargo $3 $4 https://static.rust-lang.org/dist/cargo-$RUST-$T.tar.xz
rust-std $5 $6 https://static.rust-lang.org/dist/rust-std-$RUST-$T.tar.xz
zig $7 $8 https://ziglang.org/download/$ZIG/zig-$ARCH-linux-$ZIG.tar.xz
TXT
# The same release as KartFrame's.
case $ARCH in
  aarch64) set -- b0d94617ed2393334845669cc1f74f1e4fce0d6acb24e8be28c479689a1b907b 3160104 ;;
  x86_64) set -- f853b83268b9542faf0d28815bc3a23c090ae28ebf397e46f99cbb08122c8307 3570456 ;;
esac
echo "nodtool $1 $2 https://github.com/encounter/nod/releases/download/v2.0.0-alpha.10/nodtool-linux-$ARCH" > "$K/kit/nodtool.txt"
if [ -n "$COMPILERS" ]; then
  echo "make-kit: compilers"
  mkdir -p "$K/downloads" "$OUT/compilers"
  while read -r _ want _ url; do
    f=$OUT/compilers/${url##*/}
    [ -f "$f" ] || { curl -fsSL --proto '=https' --retry 3 -o "$f.part" "$url" && mv "$f.part" "$f"; } || fail "$url"
    [ "$(sha256sum "$f" | cut -d' ' -f1)" = "$want" ] || fail "$f is not the file listed"
    cp "$f" "$K/downloads/"
  done < "$K/kit/downloads.txt"
fi
# The newest C library any of the kit's programs asks for.
GLIBC=$(readelf --dyn-syms -W "$K/kit/bin/sb4" "$K"/kit/lib/* | grep -oE '@GLIBC_[0-9.]+' | sed 's/.*_//' | sort -Vu | tail -n 1)
printf 'arch=%s\nglibc=%s\ncrates=%s\n' "$ARCH" "$GLIBC" "$CRATES" > "$K/kit/kit.txt"

# ---- the fingerprint: of the list of every file in kit/
(cd "$K/kit" && find . -type f ! -name kit.sha256 ! -name fingerprint -print0 | LC_ALL=C sort -z | xargs -0 sha256sum > kit.sha256
 sha256sum kit.sha256 | cut -d' ' -f1 > fingerprint)

# ---- the rest
for f in app-name.sh gate.sh launch.sh install.sh uninstall.sh steam-cef.py get-art.py vrtiming.py; do cp "$HERE/$f" "$K/app/$f"; done
cp "$HERE"/art/*.png "$HERE/art/CREDITS.md" "$K/app/art/"
cp "$HERE/setup.sh" "$HERE/SETUP.md" "$W/LICENSE" "$W/vr/THIRD_PARTY_NOTICES.md" "$K/"
cp "$W/LICENSE" "$W/vr/THIRD_PARTY_NOTICES.md" "$K/app/"
[ -z "$SEED" ] || cp "$SEED" "$K/app/spirv.bin"
chmod 755 "$K/setup.sh" "$K"/app/*.sh
echo "$VERSION, commit $COMMIT, kit $(cut -c1-12 "$K/kit/fingerprint")" > "$K/app/BUILD-INFO"

# Same inputs, same tarball: fixed order, owner and times.
TAR=$OUT/galaxy2vr-setup-$VERSION-$ARCH.tar.gz
rm -f "$TAR" "$TAR.sha256"
(cd "$STAGE" && find Galaxy2VR-Setup -print0 | LC_ALL=C sort -z |
  tar --no-recursion --owner=0 --group=0 --numeric-owner --mtime='2026-01-01 00:00Z' --null -T - -c | gzip -9n > "$TAR.new")
[ "$ARCH" != aarch64 ] || python3 -I "$HERE/boundary-check.py" "$TAR.new" ${DISC:+--disc "$DISC"}
mv "$TAR.new" "$TAR"
(cd "$OUT" && sha256sum "${TAR##*/}" > "$TAR.sha256")
echo "make-kit: $TAR ($(du -h "$TAR" | cut -f1), $(du -sh "$K" | cut -f1) unpacked, $CRATES crates, glibc $GLIBC or newer)"
