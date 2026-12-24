//! HD textures for `dff_render --hd <this library>`, found by the game's own code:
//! `SB4_HD_PACK=<folder>` is a finished HD pack, `SB4_VR_PLAYER_PACK=<folder>` a texture pack in
//! Dolphin's format.
//!
//! `HD_LIB_MAKE=<folder>` makes a test pack instead: every texture the recordings draw, four
//! times the size, with a frame painted round it: magenta on the levels the game's texture does
//! not have, green from its own size down. `HD_LIB_MAKE_PLAYER=<folder>` writes the same as PNG
//! files under their Dolphin names, with a yellow frame. They hold the game's art: keep them out
//! of git. `list.txt` in the folder has a line for each texture, as `SB4_TEX_LOG`'s.

#[path = "../../../../game/app/src/vr/hd.rs"]
mod hd;
mod make;

use std::ffi::{CStr, c_void};
use std::path::PathBuf;

/// One of libgalaxyvr's functions: `dff_render` has it loaded.
unsafe fn function<F: Copy>(name: &CStr) -> Option<F> {
    const { assert!(size_of::<F>() == size_of::<*mut c_void>()) };
    let at = unsafe { libc::dlsym(libc::RTLD_DEFAULT, name.as_ptr()) };
    (!at.is_null()).then(|| unsafe { std::mem::transmute_copy(&at) })
}

// The BC7 encoder is C++.
#[link(name = "stdc++")]
unsafe extern "C" {}

fn folder(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).filter(|dir| !dir.is_empty()).map(PathBuf::from)
}

fn packs() -> hd::Packs {
    let built = folder("SB4_HD_PACK").filter(|dir| sb4_hd::is_complete(dir)).map(|dir| {
        let names = std::fs::read_dir(&dir).into_iter().flatten().flatten().filter_map(|entry| entry.file_name().into_string().ok());
        let keys = names.filter_map(|name| u64::from_str_radix(name.strip_suffix(".dds")?, 16).ok()).collect();
        (dir, keys)
    });
    hd::Packs { built, player: folder("SB4_VR_PLAYER_PACK").map(|dir| sb4_hd::community::Pack::scan(&dir)) }
}

#[unsafe(no_mangle)]
pub extern "C" fn hd_lib_attach() {
    let (pack, player) = (folder("HD_LIB_MAKE"), folder("HD_LIB_MAKE_PLAYER"));
    if pack.is_some() || player.is_some() {
        make::attach(pack, player);
    } else {
        hd::attach(packs);
    }
}
