//! `--vr`: the game in a headset, drawn by GalaxyFrame's renderer (`vr/`, `libgalaxyvr.so`).
//!
//! FaceShip runs the game without its own window and renderer. The graphics commands the game
//! writes go, as raw bytes, to the library's recorder ([`sb4_hw::set_gx_tap`]); the library owns
//! the main thread and the OpenXR loop, and starts the game through a callback. The headset's
//! controllers come back as one pad state, merged with scripted input ([`merge`]).
//!
//! `SB4_VR_RECORD=1` with `--headless` attaches the recorder alone, for its timing.
//!
//! The library is loaded when asked for, so that a build without it is still the whole game.

mod cores;
mod feel;
pub mod flights;
pub mod hd;
mod library;
pub mod menu;
mod pause;
mod pointer;
mod scene;
pub mod testsave;
mod textures;
pub mod tour;
mod walk;

use sb4_input::kpad::bits;
use sb4_input::{Remote, button};
use sb4_runtime::Mem;
use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::path::Path;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};

/// The guest's address space as the library is given it (see `galaxy_vr.h`).
const GUEST_SPACE: usize = 0x4000_0000;

/// `GalaxyVrPad` in `galaxy_vr.h`. Button bits are the Wii Remote library's ([`bits`]), which
/// are not `sb4_input`'s own ([`buttons`]).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Pad {
    connected: c_int,
    buttons: u32,
    stick: [f32; 2],
    shake: c_int,
    pointer_valid: c_int,
    pointer: [f32; 2],
    tilted: c_int,
    down: [f32; 3],
}

struct Library {
    set_guest_mem: unsafe extern "C" fn(*const c_void, usize),
    use_recorder: unsafe extern "C" fn(),
    process_gx: unsafe extern "C" fn(*const u8, usize, c_int) -> usize,
    end_frame: unsafe extern "C" fn(),
    set_fifo_flush: unsafe extern "C" fn(Option<extern "C" fn()>),
    get_pad: unsafe extern "C" fn(c_int, *mut Pad),
    set_rumble: unsafe extern "C" fn(c_int, c_int),
    set_retrace: unsafe extern "C" fn(Option<extern "C" fn()>),
    set_pause: unsafe extern "C" fn(Option<extern "C" fn(c_int)>),
    quit: unsafe extern "C" fn(),
    run: unsafe extern "C" fn(*const c_char, *const c_char, extern "C" fn(*mut c_void), *mut c_void, extern "C" fn()) -> c_int,
}

static LIBRARY: OnceLock<Library> = OnceLock::new();
/// The library itself, for [`function`].
static HANDLE: OnceLock<usize> = OnceLock::new();
/// The headset's controllers are in use (`--vr`, not the recorder alone).
static PLAYING: OnceLock<()> = OnceLock::new();

fn load(path: &Path) -> Result<Library, String> {
    let handle = library::open(path)?;
    // Each function has the type its declaration in `galaxy_vr.h` has.
    macro_rules! symbol {
        ($name:literal) => {{
            let at = library::symbol(handle, $name);
            if at.is_null() {
                return Err(format!("it has no {}", $name.to_string_lossy()));
            }
            unsafe { std::mem::transmute(at) }
        }};
    }
    let _ = HANDLE.set(handle);
    Ok(Library {
        set_guest_mem: symbol!(c"galaxy_vr_set_guest_mem"),
        use_recorder: symbol!(c"galaxy_vr_use_recorder_backend"),
        process_gx: symbol!(c"galaxy_vr_process_gx"),
        end_frame: symbol!(c"galaxy_vr_end_frame"),
        set_fifo_flush: symbol!(c"galaxy_vr_set_fifo_flush_cb"),
        get_pad: symbol!(c"galaxy_vr_get_pad"),
        set_rumble: symbol!(c"galaxy_vr_set_rumble"),
        set_retrace: symbol!(c"galaxy_vr_set_retrace_cb"),
        set_pause: symbol!(c"galaxy_vr_set_pause_cb"),
        quit: symbol!(c"galaxy_vr_quit"),
        run: symbol!(c"galaxy_vr_run"),
    })
}

/// One of the library's functions by name, for the hooks in `vr/`: `None` without the library.
/// Keep the answer (`LazyLock`), and only ask once the library is loaded.
///
/// # Safety
/// `F` must be the `extern "C"` function type its declaration in `vr/include` has.
unsafe fn function<F: Copy>(name: &CStr) -> Option<F> {
    const { assert!(size_of::<F>() == size_of::<*mut c_void>()) };
    let at = library::symbol(*HANDLE.get()?, name);
    if at.is_null() {
        eprintln!("[vr] the library has no {}", name.to_string_lossy());
        return None;
    }
    Some(unsafe { std::mem::transmute_copy(&at) })
}

/// The planes the game culls by, filled from its own camera (see [`scene::cull`]).
pub fn cull(c: &mut sb4_runtime::Cpu, planes: u32, far: f32) {
    scene::cull(c, planes, far);
}

/// One of a character's two lights (see [`scene::light_info`]); `original` is the game's own.
pub fn light_info(c: &mut sb4_runtime::Cpu, original: fn(&mut sb4_runtime::Cpu)) {
    scene::light_info(c, original);
}

/// After every frame of the game's main loop, on its thread.
pub fn frame() {
    if LIBRARY.get().is_some() {
        pause::frame();
        scene::frame();
    }
    if playing() {
        cores::game_thread();
    }
}

/// In place of a frame of the game's main loop: `true` while a cutscene is skipped.
pub fn fast_forward(c: &mut sb4_runtime::Cpu) -> bool {
    feel::fast_forward(c)
}

/// The headset's controller as the remote the game steers `ride` with (see `feel.rs`).
pub fn tilt(ride: sb4_input::tilt::Ride) -> Option<[f32; 3]> {
    feel::tilt(ride)
}

/// Time spent in the library's recorder, for [`report`]: nanoseconds, and frames ended.
static RECORD_NANOS: AtomicU64 = AtomicU64::new(0);
static RECORD_THIS_FRAME: AtomicU64 = AtomicU64::new(0);
static FRAMES: std::sync::Mutex<Vec<u32>> = std::sync::Mutex::new(Vec::new());

struct Tap;

impl sb4_hw::GxTap for Tap {
    fn commands(&mut self, bytes: &[u8]) -> usize {
        let Some(library) = LIBRARY.get() else { return bytes.len() };
        let started = std::time::Instant::now();
        let used = unsafe { (library.process_gx)(bytes.as_ptr(), bytes.len(), 0) };
        let nanos = started.elapsed().as_nanos() as u64;
        RECORD_NANOS.fetch_add(nanos, Ordering::Relaxed);
        RECORD_THIS_FRAME.fetch_add(nanos, Ordering::Relaxed);
        used
    }

    fn end_frame(&mut self) {
        let Some(library) = LIBRARY.get() else { return };
        let started = std::time::Instant::now();
        unsafe { (library.end_frame)() };
        let nanos = started.elapsed().as_nanos() as u64 + RECORD_THIS_FRAME.swap(0, Ordering::Relaxed);
        FRAMES.lock().unwrap_or_else(|e| e.into_inner()).push((nanos / 1000) as u32);
    }
}

extern "C" fn flush_commands() {
    sb4_hw::flush_gx_tap();
}

/// The headset picks up the game's next picture (see `port_vi_retrace` in `xr_app.cpp`).
extern "C" fn retrace() {
    // Held still (`pause::away`) the clock stands, but a retrace would still be a frame.
    if !sb4_hw::is_held() {
        sb4_hw::retrace();
    }
}

/// Ends the program from any thread: with a session running, through the headset's loop, which
/// has the graphics driver in use.
pub fn exit(code: i32) -> ! {
    if let (Some(library), Some(())) = (LIBRARY.get(), PLAYING.get()) {
        unsafe { (library.quit)() };
        // The loop ends the process. Should it be stuck:
        std::thread::sleep(std::time::Duration::from_secs(8));
        eprintln!("[vr] the session did not end by itself");
    }
    // The library's threads are still at work, and `exit` would run its destructors under them:
    // it hung there with the recorder alone.
    if LIBRARY.get().is_some() {
        library::end_process(code);
    }
    sb4_render::exit(code)
}

/// Loads the library and has it record what the game draws. Before the game starts.
pub fn attach(mem: Mem) -> Result<(), String> {
    let path = library::path();
    let library = load(&path).map_err(|e| format!("VR library {}: {e}", path.display()))?;
    let base = mem.bytes(0x8000_0000, 1).ok_or("no guest memory")?.as_ptr();
    unsafe {
        (library.set_guest_mem)(base.cast(), GUEST_SPACE);
        (library.use_recorder)();
        (library.set_fifo_flush)(Some(flush_commands));
    }
    let _ = LIBRARY.set(library);
    sb4_hw::set_gx_tap(Box::new(Tap));
    eprintln!("[vr] {} records the game's graphics commands", path.display());
    Ok(())
}

/// Runs the OpenXR loop on this thread until the session ends; `start` starts the game once the
/// session is made. `home` keeps the VR settings, log and shader cache.
pub fn run(home: &Path, game: &Path, start: impl FnOnce()) -> Result<(), String> {
    extern "C" fn boot<F: FnOnce()>(data: *mut c_void) {
        // SAFETY: `data` is the `Option<F>` below, which outlives the call to `run`.
        if let Some(start) = unsafe { &mut *data.cast::<Option<F>>() }.take() {
            start();
        }
    }
    /// The session is over and the library ends the process: the save first.
    extern "C" fn ending() {
        sb4_hw::finish_saving();
        crate::timing::flush_headless();
        report();
    }
    fn go<F: FnOnce()>(library: &Library, home: &CStr, game: &CStr, start: F) -> c_int {
        let mut start = Some(start);
        unsafe { (library.run)(home.as_ptr(), game.as_ptr(), boot::<F>, (&raw mut start).cast(), ending) }
    }
    let library = LIBRARY.get().ok_or("the VR library is not loaded")?;
    std::fs::create_dir_all(home).map_err(|e| format!("{}: {e}", home.display()))?;
    let text = |path: &Path| CString::new(path.as_os_str().as_encoded_bytes()).map_err(|e| e.to_string());
    unsafe {
        (library.set_retrace)(Some(retrace));
        (library.set_pause)(Some(pause::away));
    }
    let _ = PLAYING.set(());
    sb4_input::headset_plays();
    cores::leave_the_games();
    match go(library, &text(home)?, &text(game)?, start) {
        0 => Ok(()),
        code => Err(format!("the VR session could not run ({code})")),
    }
}

/// The first player's remote with the headset's controllers added. A scripted pointer or stick
/// goes before the controllers', and their pointer before a gamepad's or the mouse's: a gamepad
/// lying there points at the middle of the picture all the while.
pub fn merge(mut remote: Remote) -> Remote {
    let (Some(library), Some(())) = (LIBRARY.get(), PLAYING.get()) else { return remote };
    let mut pad = Pad::default();
    unsafe { (library.get_pad)(0, &mut pad) };
    trace(&pad);
    feel::hold(&pad, remote.stick);
    add(&mut remote, &pad, sb4_input::scripted());
    tour::press(&mut remote);
    remote.buttons = feel::buttons(remote.buttons);
    remote
}

/// (`SB4_VR_PAD_LOG=1`: development aid, the controllers' buttons and pointer as they change.)
fn trace(pad: &Pad) {
    static ON: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| std::env::var_os("SB4_VR_PAD_LOG").is_some_and(|v| v == "1"));
    static LAST: std::sync::Mutex<Option<(c_int, u32, c_int, c_int)>> = std::sync::Mutex::new(None);
    if !*ON {
        return;
    }
    let now = (pad.connected, pad.buttons, pad.shake, pad.pointer_valid);
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if *last != Some(now) {
        *last = Some(now);
        eprintln!("[vr] pad {pad:x?}");
    }
}

/// The library's button bits as `sb4_input` has them.
fn buttons(pad: u32) -> u32 {
    const SAME: [(u32, u32); 12] = [
        (bits::A, button::A),
        (bits::B, button::B),
        (bits::ONE, button::ONE),
        (bits::TWO, button::TWO),
        (bits::PLUS, button::PLUS),
        (bits::MINUS, button::MINUS),
        (bits::UP, button::UP),
        (bits::DOWN, button::DOWN),
        (bits::LEFT, button::LEFT),
        (bits::RIGHT, button::RIGHT),
        (bits::Z, button::Z),
        (bits::C, button::C),
    ];
    SAME.iter().filter(|(theirs, _)| pad & theirs != 0).fold(0, |all, (_, ours)| all | ours)
}

fn add(remote: &mut Remote, pad: &Pad, scripted: bool) {
    if pad.connected == 0 {
        return;
    }
    remote.buttons |= buttons(pad.buttons);
    remote.shake |= pad.shake != 0;
    if remote.stick == [0.0; 2] {
        remote.stick = pad.stick;
    }
    if pad.pointer_valid != 0 && !(scripted && remote.pointer.is_some()) {
        remote.pointer = Some(pad.pointer);
    }
}

/// The game runs in a headset.
pub fn playing() -> bool {
    PLAYING.get().is_some()
}

/// The first player's motor, for the controllers.
pub fn rumble(on: bool) {
    if let Some(library) = LIBRARY.get() {
        unsafe { (library.set_rumble)(0, on as c_int) };
    }
}

/// Prints what recording cost, by frame, once the run is over.
pub fn report() {
    let mut frames = std::mem::take(&mut *FRAMES.lock().unwrap_or_else(|e| e.into_inner()));
    if frames.is_empty() {
        return;
    }
    // The last 600 frames (ten seconds) are the scene a test ends in.
    let last = frames.split_off(frames.len().saturating_sub(600));
    let mut last = last;
    last.sort_unstable();
    let at = |p: f64| last[((last.len() - 1) as f64 * p).round() as usize] as f64 / 1000.0;
    eprintln!(
        "[vr] recording, last {} frames: median {:.2} ms, p95 {:.2} ms, p99 {:.2} ms, max {:.2} ms",
        last.len(),
        at(0.5),
        at(0.95),
        at(0.99),
        at(1.0)
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use sb4_input::kpad::{Repeat, Synth};

    const PAD: Pad = Pad { connected: 1, buttons: 0, stick: [0.5, -0.5], shake: 1, pointer_valid: 1, pointer: [0.25, 0.75], tilted: 0, down: [0.0; 3] };

    #[test]
    fn every_button_of_the_controllers_reaches_the_game_as_itself() {
        for bit in [bits::A, bits::B, bits::ONE, bits::TWO, bits::PLUS, bits::MINUS, bits::UP, bits::DOWN, bits::LEFT, bits::RIGHT, bits::Z, bits::C] {
            let mut remote = Remote::default();
            add(&mut remote, &Pad { buttons: bit, ..PAD }, false);
            // What the game's controller read is given.
            let read = Synth::new().read(&remote, 0.0, 1, &mut Repeat::default());
            assert_eq!(read[0].hold, bit, "{bit:#x}");
        }
    }

    #[test]
    fn controllers_add_to_scripted_input_and_do_not_replace_it() {
        let pad = Pad { buttons: bits::A, ..PAD };
        let mut idle = Remote::default();
        add(&mut idle, &pad, true);
        assert_eq!((idle.buttons, idle.stick, idle.shake, idle.pointer), (button::A, [0.5, -0.5], true, Some([0.25, 0.75])));
        let mut scripted = Remote { buttons: button::B, stick: [1.0, 0.0], pointer: Some([0.0, 0.0]), ..Remote::default() };
        add(&mut scripted, &pad, true);
        assert_eq!((scripted.buttons, scripted.stick, scripted.pointer), (button::A | button::B, [1.0, 0.0], Some([0.0, 0.0])));
        let mut away = Remote::default();
        add(&mut away, &Pad { connected: 0, ..pad }, false);
        assert_eq!((away.buttons, away.shake, away.pointer), (0, false, None));
    }

    #[test]
    fn a_gamepad_lying_there_does_not_hold_the_controllers_pointer() {
        let resting = Remote { pointer: Some([0.0, 0.0]), ..Remote::default() };
        let mut remote = resting;
        add(&mut remote, &PAD, false);
        assert_eq!(remote.pointer, Some([0.25, 0.75]));
        // Aimed past the screen, the gamepad can still point.
        let mut past = resting;
        add(&mut past, &Pad { pointer_valid: 0, ..PAD }, false);
        assert_eq!(past.pointer, Some([0.0, 0.0]));
    }
}
