//! HD textures in the headset: the library's recorder hands over each texture the game draws
//! with, and this finds its larger copy, in FaceShip's HD pack or in the player's own texture
//! pack, and reads it on threads of its own. What the library does with them:
//! `vr/gx/hd_textures.h`.
//!
//! The rules for which copy a texture takes are `TextureCache::resolve`'s in `crates/gx`.
//!
//! `vr/tools/hd-lib` builds this file for `dff_render` too.

use sb4_hd::community::{Format, Limits, Pack, Picture};
use sb4_hw::gx::texture::PaintedMips;
use std::collections::{HashMap, HashSet};
use std::ffi::{CStr, c_int};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, LazyLock, Mutex, OnceLock, PoisonError};

/// Where the copies come from.
#[derive(Default)]
pub struct Packs {
    /// The finished HD pack's folder, and the keys of the textures in it.
    pub built: Option<(PathBuf, HashSet<u64>)>,
    /// The player's own, in Dolphin's format: it comes first.
    pub player: Option<Pack>,
}

/// `GalaxyVrTexture` in `galaxy_vr.h`.
#[repr(C)]
pub struct Texture {
    pub format: u32,
    pub width: u32,
    pub height: u32,
    pub levels: u32,
    pub mipmapped: c_int,
    data: *const u8,
    size: usize,
    palette: *const u8,
    palette_size: usize,
    rgba: *const u8,
    rgba_size: usize,
}

impl Texture {
    /// Its levels in texture memory, its palette and its levels decoded.
    pub fn bytes(&self) -> (&[u8], &[u8], &[u8]) {
        // SAFETY: the library's pointers are good for as long as the texture is.
        let bytes = |at: *const u8, size: usize| if at.is_null() { &[][..] } else { unsafe { std::slice::from_raw_parts(at, size) } };
        (bytes(self.data, self.size), bytes(self.palette, self.palette_size), bytes(self.rgba, self.rgba_size))
    }
}

const PAINTED: u32 = 1;
const ANY_FILTER: u32 = 2;

/// `GalaxyVrHdPicture` in `galaxy_vr.h`.
#[repr(C)]
struct HdPicture {
    format: u32,
    width: u32,
    height: u32,
    levels: u32,
    any_filter: c_int,
    data: *const *const u8,
    sizes: *const usize,
}

type Find = extern "C" fn(*const Texture, *mut u32) -> u64;
type Load = extern "C" fn(u64);

const SET_CALLBACKS: &CStr = c"galaxy_vr_set_hd_cbs";
const LOADED: &CStr = c"galaxy_vr_hd_loaded";
static HAND_OVER: LazyLock<Option<unsafe extern "C" fn(u64, *const HdPicture)>> = LazyLock::new(|| unsafe { super::function(LOADED) });

/// Lists the packs. Called once, by the settings panel or when a texture is first asked about.
type Source = Box<dyn FnOnce() -> Packs + Send>;
static SOURCE: Mutex<Option<Source>> = Mutex::new(None);
static PACKS: LazyLock<Packs> = LazyLock::new(|| {
    let source = lock(&SOURCE).take();
    let packs = source.map(|list| list()).unwrap_or_default();
    match &packs.built {
        Some((dir, keys)) => eprintln!("[vr] HD pack: {} textures in {}", keys.len(), dir.display()),
        None => eprintln!("[vr] HD pack: none built"),
    }
    if let Some(player) = &packs.player {
        eprintln!("[vr] texture pack: {} textures in {}", player.len(), player.folder().display());
    }
    packs
});

/// Whether there is a pack to take copies from, for the settings panel.
#[allow(dead_code)] // `hd-lib` has no panel.
pub fn found() -> bool {
    PACKS.built.is_some() || PACKS.player.as_ref().is_some_and(|pack| !pack.is_empty())
}

/// The copy a texture takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum HdCopy {
    /// The HD pack's, under this key.
    Built(u64),
    /// The player's: the file's number in the pack, the size of the texture it stands for, and
    /// the HD pack's key to fall back on.
    Player { file: u32, original: (u32, u32), built: Option<u64> },
}

/// The copies the library knows by number.
static COPIES: LazyLock<Mutex<HashMap<u64, HdCopy>>> = LazyLock::new(Mutex::default);
static REQUESTS: OnceLock<Sender<u64>> = OnceLock::new();

/// Threads reading copies: the headset's loop and the game need the other cores.
const THREADS: usize = 2;

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Gives the library its HD textures. Once it is loaded, and before the game starts.
pub fn attach(packs: impl FnOnce() -> Packs + Send + 'static) {
    let Some(set) = (unsafe { super::function::<unsafe extern "C" fn(Find, Load)>(SET_CALLBACKS) }) else { return };
    *lock(&SOURCE) = Some(Box::new(packs));
    let (requests, queue) = channel();
    let queue = Arc::new(Mutex::new(queue));
    for i in 0..THREADS {
        let queue = Arc::clone(&queue);
        if std::thread::Builder::new().name(format!("vr-hd-{i}")).spawn(move || read_copies(&queue)).is_err() {
            eprintln!("[vr] could not start a thread for HD textures");
            return;
        }
    }
    let _ = REQUESTS.set(requests);
    unsafe { set(find, load) };
}

/// The copy of a texture, if a pack has one, and whether its mip levels are painted.
fn choose(packs: &Packs, texture: &Texture, data: &[u8], palette: &[u8], rgba: &[u8]) -> Option<(HdCopy, bool)> {
    let &Texture { format, width, height, levels, .. } = texture;
    let base = data.get(..sb4_hw::gx::texture::level_size(format, width, height) as usize)?;
    let in_built = |key: &u64| packs.built.as_ref().is_some_and(|(_, keys)| keys.contains(key));
    // (The HD pack has no paletted textures.)
    let key = (packs.built.is_some() && !sb4_hw::gx::texture::is_paletted(format)).then(|| sb4_hd::texture_key(format, width, height, base, None));
    let painted_key = key.filter(|_| levels > 1 && sb4_hd::painted_switch()).map(|key| sb4_hd::painted_key(key, data));
    let file = packs.player.as_ref().and_then(|pack| {
        let name = sb4_hd::dolphin::texture_name(format, width, height, texture.mipmapped != 0, base, palette)?;
        pack.find(&name)
    });
    // Most textures without a copy end here.
    if file.is_none() && !key.iter().chain(&painted_key).any(in_built) {
        return None;
    }
    let painted = PaintedMips::of(rgba, width, height, levels).any();
    let built = if painted { painted_key } else { key }.filter(in_built);
    // A picture stands in for painted levels only if its maker painted each of them.
    let file = file.filter(|&file| {
        let made = packs.player.as_ref().and_then(|pack| pack.file(file)).map_or(0, |f| if f.arbitrary_mips { f.made_levels } else { 0 });
        !painted || made >= levels.max(1)
    });
    let copy = match file {
        Some(file) => HdCopy::Player { file, original: (width, height), built },
        None => HdCopy::Built(built?),
    };
    Some((copy, painted))
}

/// The number the library knows a copy by, never 0.
fn number(copy: HdCopy, painted: bool, levels: u32) -> u64 {
    match copy {
        HdCopy::Built(key) => key.max(1),
        HdCopy::Player { .. } => {
            let mut hasher = DefaultHasher::new();
            (copy, painted, if painted { levels } else { 0 }).hash(&mut hasher);
            hasher.finish().max(1)
        }
    }
}

extern "C" fn find(texture: *const Texture, flags: *mut u32) -> u64 {
    // SAFETY: the library's texture, its bytes and `flags` are good during the call.
    let texture = unsafe { &*texture };
    let (data, palette, rgba) = texture.bytes();
    let Some((copy, painted)) = choose(&PACKS, texture, data, palette, rgba) else { return 0 };
    let number = number(copy, painted, texture.levels);
    lock(&COPIES).insert(number, copy);
    let any_filter = matches!(copy, HdCopy::Player { .. });
    unsafe { *flags = if painted { PAINTED } else { 0 } | if any_filter { ANY_FILTER } else { 0 } };
    number
}

extern "C" fn load(number: u64) {
    if let Some(requests) = REQUESTS.get() {
        let _ = requests.send(number);
    }
}

/// A copy from its file; `true` for one that may stand in for a texture read without smoothing.
fn read(packs: &Packs, copy: HdCopy) -> Option<(Picture, bool)> {
    let read_built = |key: u64| {
        let path = packs.built.as_ref()?.0.join(sb4_hd::file_name(key));
        let picture = std::fs::read(&path).ok().and_then(|bytes| sb4_hd::dds::read(&bytes)).map(Picture::from);
        if picture.is_none() {
            eprintln!("[vr] could not read {}", path.display());
        }
        Some((picture?, false))
    };
    match copy {
        HdCopy::Built(key) => read_built(key),
        HdCopy::Player { file, original, built } => {
            let pack = packs.player.as_ref()?;
            match pack.load(file, &Limits { original: Some(original), ..Limits::ANY }) {
                Ok(picture) => Some((picture, true)),
                Err(why) => {
                    let path = pack.file(file).map(|f| f.path.display().to_string()).unwrap_or_default();
                    eprintln!("[vr] {path} is not used: {why}");
                    built.and_then(read_built)
                }
            }
        }
    }
}

fn read_copies(queue: &Mutex<Receiver<u64>>) {
    // Behind the game and the headset's loop.
    #[cfg(target_os = "linux")]
    unsafe {
        libc::setpriority(libc::PRIO_PROCESS, 0, 10);
    }
    loop {
        let Ok(number) = lock(queue).recv() else { return };
        let copy = lock(&COPIES).get(&number).copied();
        hand_over(number, copy.and_then(|copy| read(&PACKS, copy)));
    }
}

fn hand_over(number: u64, copy: Option<(Picture, bool)>) {
    let Some(loaded) = *HAND_OVER else { return };
    let Some((picture, any_filter)) = copy else {
        unsafe { loaded(number, std::ptr::null()) };
        return;
    };
    let data: Vec<*const u8> = picture.levels.iter().map(|level| level.as_ptr()).collect();
    let sizes: Vec<usize> = picture.levels.iter().map(Vec::len).collect();
    let format = match picture.format {
        Format::Rgba8 => 0,
        Format::Bc1 => 1,
        Format::Bc2 => 2,
        Format::Bc3 => 3,
        Format::Bc7 => 4,
        // Normal maps only, which aren't asked for here.
        Format::Bc5 => return unsafe { loaded(number, std::ptr::null()) },
    };
    let picture = HdPicture {
        format,
        width: picture.width,
        height: picture.height,
        levels: data.len() as u32,
        any_filter: any_filter as c_int,
        data: data.as_ptr(),
        sizes: sizes.as_ptr(),
    };
    unsafe { loaded(number, &picture) };
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An 8x4 I8 texture of `levels` levels, each of one grey, and its texels.
    fn texture(greys: &[u8]) -> (Texture, Vec<u8>, Vec<u8>) {
        let data: Vec<u8> = greys.iter().flat_map(|&g| [g; 32]).collect();
        let rgba = greys.iter().enumerate().flat_map(|(l, &g)| vec![g; (8usize >> l).max(1) * (4usize >> l).max(1) * 4]).collect();
        let texture = Texture {
            format: 1,
            width: 8,
            height: 4,
            levels: greys.len() as u32,
            mipmapped: (greys.len() > 1) as c_int,
            data: std::ptr::null(),
            size: 0,
            palette: std::ptr::null(),
            palette_size: 0,
            rgba: std::ptr::null(),
            rgba_size: 0,
        };
        (texture, data, rgba)
    }

    #[test]
    fn a_texture_takes_the_copy_faceship_would_give_it() {
        let (plain, data, rgba) = texture(&[90, 91]);
        let key = sb4_hd::texture_key(1, 8, 4, &data[..32], None);
        let packs = |keys: &[u64]| Packs { built: Some((PathBuf::new(), keys.iter().copied().collect())), player: None };
        assert_eq!(choose(&packs(&[key]), &plain, &data, &[], &rgba), Some((HdCopy::Built(key), false)));
        assert_eq!(choose(&packs(&[7]), &plain, &data, &[], &rgba), None);
        assert_eq!(choose(&Packs::default(), &plain, &data, &[], &rgba), None);
        // Painted levels: the usual copy will not do, the one for them will.
        let (painted, data, rgba) = texture(&[90, 200]);
        let painted_key = sb4_hd::painted_key(key, &data);
        assert_eq!(choose(&packs(&[key]), &painted, &data, &[], &rgba), None);
        assert_eq!(choose(&packs(&[key, painted_key]), &painted, &data, &[], &rgba), Some((HdCopy::Built(painted_key), true)));
    }

    #[test]
    fn the_players_picture_comes_first_and_falls_back() {
        let dir = std::env::temp_dir().join(format!("sb4-vr-hd-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (plain, data, rgba) = texture(&[90]);
        let key = sb4_hd::texture_key(1, 8, 4, &data, None);
        let name = sb4_hd::dolphin::texture_name(1, 8, 4, false, &data, &[]).unwrap();
        let file = dir.join(format!("{}.png", name.full()));
        sb4_hd::community::write_png(&file, 16, 8, &[9; 16 * 8 * 4]).unwrap();
        let bc7 = sb4_hd::dds::Texture { format: sb4_hd::dds::Format::Bc7, width: 4, height: 4, levels: vec![vec![0; 16]] };
        std::fs::write(dir.join(sb4_hd::file_name(key)), sb4_hd::dds::write(&bc7)).unwrap();
        let packs = Packs { built: Some((dir.clone(), HashSet::from([key]))), player: Some(Pack::scan(&dir)) };
        let (copy, painted) = choose(&packs, &plain, &data, &[], &rgba).unwrap();
        assert_eq!((copy, painted), (HdCopy::Player { file: 0, original: (8, 4), built: Some(key) }, false));
        let (picture, any_filter) = read(&packs, copy).unwrap();
        assert_eq!((picture.format, picture.width, picture.levels.len(), any_filter), (Format::Rgba8, 16, 5, true));
        // Damaged: the HD pack's copy, which must not show in a texture read without smoothing.
        std::fs::write(&file, b"no picture").unwrap();
        let (picture, any_filter) = read(&packs, copy).unwrap();
        assert_eq!((picture.format, any_filter), (Format::Bc7, false));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
