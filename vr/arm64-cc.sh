#!/bin/sh
# Cross-compiler and linker wrapper for Steam Frame (Linux aarch64, glibc 2.43).
# Used by game/.cargo/config.toml as both linker and CC_aarch64_unknown_linux_gnu.
set -e
SYSROOT="${FRAME_SYSROOT:-$HOME/frame-build/sysroot}"
if [ ! -d "$SYSROOT/usr/lib" ]; then
    echo "arm64-cc.sh: sysroot not found at $SYSROOT (set FRAME_SYSROOT)" >&2
    exit 1
fi
GCC_DIR=""
for d in "$SYSROOT"/usr/lib/gcc/aarch64-unknown-linux-gnu/*; do
    if [ -d "$d" ]; then
        GCC_DIR="$d"
        break
    fi
done
exec clang \
    --target=aarch64-unknown-linux-gnu \
    --sysroot="$SYSROOT" \
    ${GCC_DIR:+--gcc-install-dir="$GCC_DIR"} \
    -fuse-ld=lld \
    -Wno-unused-command-line-argument \
    "$@"
