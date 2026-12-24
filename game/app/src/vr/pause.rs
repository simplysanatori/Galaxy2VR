//! The pause menu, for the headset: the settings panel shows while its buttons take input.
//!
//! The game holds still, without sound, while the player is in SteamVR's menu or has taken the
//! headset off. Its pause menu is open when they come back.

use std::ffi::{c_int, CStr};
use std::sync::LazyLock;
use std::sync::atomic::{AtomicBool, Ordering};

use sb4_runtime::Cpu;

unsafe extern "Rust" {
    /// `PauseMenu::exeSelecting(this)`: every frame the menu's buttons take input.
    safe fn orig_fn_804876f0(c: &mut Cpu);
    /// `PauseButtonCheckerInGame::isPermitToPlusPause(this)`, and the same for -.
    safe fn orig_fn_804c8760(c: &mut Cpu);
    safe fn orig_fn_804c87c0(c: &mut Cpu);
}

const REPORT: &CStr = c"port_vr_pause_menu";
static REPORT_SELECTING: LazyLock<Option<unsafe extern "C" fn(c_int)>> = LazyLock::new(|| unsafe { super::function(REPORT) });

const TAKE: &CStr = c"galaxy_vr_take_pause_request";
static TAKE_REQUEST: LazyLock<Option<unsafe extern "C" fn() -> c_int>> = LazyLock::new(|| unsafe { super::function(TAKE) });
const DISCARD: &CStr = c"galaxy_vr_discard_pause_request";
static DISCARD_REQUEST: LazyLock<Option<unsafe extern "C" fn()>> = LazyLock::new(|| unsafe { super::function(DISCARD) });

/// The player left for SteamVR's menu or took the headset off (1), or is back (0).
pub(super) extern "C" fn away(away: c_int) {
    let away = away != 0;
    if away != sb4_hw::is_held() {
        eprintln!("[vr] the game {}", if away { "holds still" } else { "goes on" });
    }
    if let Some(sound) = crate::SOUND.get() {
        sound.hush(away);
    }
    sb4_hw::set_held(away);
}

/// The buttons took input in this frame, and in the one before it.
static SELECTING: AtomicBool = AtomicBool::new(false);
static WAS_SELECTING: AtomicBool = AtomicBool::new(false);

#[unsafe(no_mangle)]
pub fn hle_vr_pause_selecting(c: &mut Cpu) {
    SELECTING.store(true, Ordering::Relaxed);
    orig_fn_804876f0(c);
}

/// + or - pauses with one press. The Wii needs it held for 12 frames, without A, B or a shake.
/// `held` is where the checker counts the frames; it doesn't count while the menu is open, so a
/// press that closes the menu goes on from the count that opened it.
fn one_press(c: &mut Cpu, held: u32) -> bool {
    super::playing() && c.mem.r32(c.r[3] + held) == 1
}

#[unsafe(no_mangle)]
pub fn hle_vr_pause_plus(c: &mut Cpu) {
    // Only asked while the scene allows the menu.
    if one_press(c, 0) || TAKE_REQUEST.is_some_and(|take| unsafe { take() } != 0) {
        c.r[3] = 1;
    } else {
        orig_fn_804c8760(c);
    }
}

#[unsafe(no_mangle)]
pub fn hle_vr_pause_minus(c: &mut Cpu) {
    if one_press(c, 4) {
        c.r[3] = 1;
    } else {
        orig_fn_804c87c0(c);
    }
}

/// Galaxy 1's menu reports from its own update. Here a frame without `exeSelecting` ends it.
pub fn frame() {
    let now = SELECTING.swap(false, Ordering::Relaxed);
    let was = WAS_SELECTING.swap(now, Ordering::Relaxed);
    if now || was {
        if let Some(report) = *REPORT_SELECTING {
            unsafe { report(now as c_int) };
        }
        if now != was {
            eprintln!("[vr] pause menu {}", if now { "open" } else { "closed" });
            // Whatever closed the menu doesn't open it again.
            if !now && let Some(discard) = *DISCARD_REQUEST {
                unsafe { discard() };
            }
        }
    }
}
