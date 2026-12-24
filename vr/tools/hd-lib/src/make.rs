//! The marked test pack (see the crate's own note).

use crate::hd::Texture;
use sb4_hd::dds::{Format, Texture as Dds};
use sb4_hw::gx::texture::{PaintedMips, is_paletted, level_size};
use std::collections::HashSet;
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

struct Making {
    pack: Option<PathBuf>,
    player: Option<PathBuf>,
    /// The copies made, and the list.
    done: Mutex<(HashSet<u64>, std::fs::File)>,
}

static MAKING: OnceLock<Making> = OnceLock::new();

pub fn attach(pack: Option<PathBuf>, player: Option<PathBuf>) {
    type Set = unsafe extern "C" fn(extern "C" fn(*const Texture, *mut u32) -> u64, extern "C" fn(u64));
    let set: Set = unsafe { crate::function(c"galaxy_vr_set_hd_cbs") }.expect("libgalaxyvr has no HD textures");
    for dir in pack.iter().chain(&player) {
        std::fs::create_dir_all(dir).expect("the folder cannot be made");
    }
    if let Some(pack) = &pack {
        let manifest = sb4_hd::Manifest { version: sb4_hd::PACK_VERSION, model: "test marks".into(), textures: 0 };
        std::fs::write(pack.join(sb4_hd::MANIFEST), manifest.to_text()).expect("the manifest cannot be written");
        std::fs::write(pack.join(sb4_hd::BUILD_NOTE), format!("{}\n", sb4_hd::PAINTED_NOTE)).expect("the note cannot be written");
    }
    let list = pack.as_ref().or(player.as_ref()).unwrap().join("list.txt");
    let list = std::fs::File::create(list).expect("the list cannot be written");
    let _ = MAKING.set(Making { pack, player, done: Mutex::new((HashSet::new(), list)) });
    unsafe { set(make, no_load) };
}

extern "C" fn no_load(_: u64) {}

/// `rgba` enlarged to `to` by `to`, with a frame of `mark` an eighth of the short side wide. The
/// texture keeps its alpha.
fn marked(rgba: &[u8], (w, h): (u32, u32), (tw, th): (u32, u32), mark: [u8; 3]) -> Vec<u8> {
    let edge = (tw.min(th) / 8).max(1);
    let mut out = Vec::with_capacity((tw * th * 4) as usize);
    for y in 0..th {
        for x in 0..tw {
            let at = ((y * h / th * w + x * w / tw) * 4) as usize;
            let framed = x < edge || y < edge || x >= tw - edge || y >= th - edge;
            out.extend_from_slice(if framed { &mark } else { &rgba[at..at + 3] });
            out.push(rgba[at + 3]);
        }
    }
    out
}

fn bc7(rgba: &[u8], (w, h): (u32, u32)) -> Vec<u8> {
    let (pw, ph) = (w.div_ceil(4) * 4, h.div_ceil(4) * 4);
    let mut data = Vec::with_capacity((pw * ph * 4) as usize);
    for y in 0..ph {
        for x in 0..pw {
            data.extend_from_slice(&rgba[((y.min(h - 1) * w + x.min(w - 1)) * 4) as usize..][..4]);
        }
    }
    let surface = intel_tex_2::RgbaSurface { data: &data, width: pw, height: ph, stride: pw * 4 };
    intel_tex_2::bc7::compress_blocks(&intel_tex_2::bc7::alpha_ultra_fast_settings(), &surface)
}

const MAGENTA: [u8; 3] = [255, 0, 255];
const GREEN: [u8; 3] = [0, 255, 0];
const YELLOW: [u8; 3] = [255, 255, 0];

extern "C" fn make(texture: *const Texture, _: *mut u32) -> u64 {
    let making = MAKING.get().unwrap();
    // SAFETY: the library's texture and its bytes are good during the call.
    let t = unsafe { &*texture };
    let (data, palette, rgba) = t.bytes();
    let base = &data[..level_size(t.format, t.width, t.height) as usize];
    let key = sb4_hd::texture_key(t.format, t.width, t.height, base, None);
    let painted = PaintedMips::of(rgba, t.width, t.height, t.levels).any();
    let stored = if painted { sb4_hd::painted_key(key, data) } else { key };
    let mut done = making.done.lock().unwrap();
    if !done.0.insert(stored) {
        return 0;
    }
    let paletted = is_paletted(t.format);
    let name = if paletted { "-".to_string() } else { format!("{key:016x}") };
    writeln!(done.1, "{name} {} {} {} {}{}", t.format, t.width, t.height, t.levels, if painted { " painted" } else { "" }).unwrap();
    let game_level = |level: u32| {
        let at: usize = (0..level).map(|l| ((t.width >> l).max(1) * (t.height >> l).max(1) * 4) as usize).sum();
        (&rgba[at..], ((t.width >> level).max(1), (t.height >> level).max(1)))
    };
    let (width, height) = (t.width * 4, t.height * 4);
    let size = |level: u32| ((width >> level).max(1), (height >> level).max(1));
    if let (Some(pack), false) = (&making.pack, paletted) {
        let levels = if painted { t.levels } else { sb4_hd::mip_chain_length(width, height) };
        let levels = (0..levels)
            .map(|level| {
                // The game's level a level of the copy shows, as far as it has them.
                let (from, dims) = game_level(if painted { level } else { level.saturating_sub(2).min(t.levels - 1) });
                let mark = if !painted && level >= 2 { GREEN } else { MAGENTA };
                bc7(&marked(from, dims, size(level), mark), size(level))
            })
            .collect();
        let copy = Dds { format: Format::Bc7, width, height, levels };
        std::fs::write(pack.join(sb4_hd::file_name(stored)), sb4_hd::dds::write(&copy)).expect("a copy cannot be written");
    }
    if let (Some(player), false) = (&making.player, painted) {
        let name = sb4_hd::dolphin::texture_name(t.format, t.width, t.height, t.mipmapped != 0, base, palette).unwrap();
        let (from, dims) = game_level(0);
        sb4_hd::community::write_png(&player.join(format!("{}.png", name.full())), width, height, &marked(from, dims, (width, height), YELLOW))
            .expect("a picture cannot be written");
    }
    0
}
