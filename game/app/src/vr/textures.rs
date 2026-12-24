//! A model's textures go to the headset's renderer as the model loads, so a new area's first
//! frame finds them decoded and uploaded (GalaxyFrame's `J3DModelLoader.cpp`).

use std::ffi::CStr;
use std::sync::LazyLock;

use sb4_runtime::Cpu;

unsafe extern "Rust" {
    /// `J3DModelLoader::readTexture(this, const J3DTextureBlock*)`.
    safe fn orig_fn_80537350(c: &mut Cpu);
}

const PRELOAD: &CStr = c"port_gx_preload_texture";
/// Address, format, width, height, smaller picture's filter, last level.
type Preload = unsafe extern "C" fn(u32, u32, u32, u32, u32, u32);
static PRELOAD_TEXTURE: LazyLock<Option<Preload>> = LazyLock::new(|| unsafe { super::function(PRELOAD) });

/// `J3DTextureBlock`: how many textures, and where their headers (`ResTIMG`) are from its start.
const COUNT: u32 = 0x8;
const HEADERS: u32 = 0xC;
const HEADER_SIZE: u32 = 0x20;

/// The game's numbers for a texture's filter, as the registers have them (`GX2HWFiltConv`).
const FILTER: [u32; 6] = [0, 4, 1, 5, 2, 6];

/// The last level a header's `mMaxLod` (eighths) leads to, in the registers' sixteenths.
fn last_level(max_lod: i8) -> u32 {
    max_lod.max(0) as u32 * 2
}

#[unsafe(no_mangle)]
pub fn hle_vr_read_texture(c: &mut Cpu) {
    let block = c.r[4];
    orig_fn_80537350(c);
    if super::LIBRARY.get().is_none() {
        return;
    }
    let Some(preload) = *PRELOAD_TEXTURE else { return };
    let headers = block + c.mem.r32(block + HEADERS);
    for header in (0..c.mem.r16(block + COUNT) as u32).map(|i| headers + i * HEADER_SIZE) {
        let image = c.mem.r32(header + 0x1C);
        if image == 0 {
            continue;
        }
        // As `loadTexNo` writes them to the registers: the recorder knows a texture by these.
        let size = |at: u32| (c.mem.r16(header + at) as u32).wrapping_sub(1) & 0x3FF;
        let filter = FILTER.get(c.mem.r8(header + 0x14) as usize).copied().unwrap_or(0);
        let address = header.wrapping_add(image) & 0x1FFF_FFE0;
        let format = c.mem.r8(header) as u32 & 0xF;
        unsafe { preload(address, format, size(2) + 1, size(4) + 1, filter, last_level(c.mem.r8(header + 0x17) as i8)) };
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn levels_are_as_the_registers_have_them() {
        // `16 * (mMaxLod * 0.125)`, and none below zero.
        assert_eq!([-8, 0, 8, 24, 40].map(super::last_level), [0, 0, 16, 48, 80]);
    }
}
