//! What makes the diorama feel right: walking, the laser pointer, billboards, wipes, launch stars, cutscenes.
//!
//! So far: holding A skips a cutscene or a dialogue, as in GalaxyFrame. Its
//! `cutscene_skip.cpp` (`vr/port/`) times the hold, presses A for the text boxes and draws the
//! ring; the game says here what is playing, and is run without its picture while a cutscene is
//! skipped. Galaxy 2 has no movies (no file of the kind on the disc), so none are skipped.
//!
//! And the pointing controller steers the Star Ball and Fluzzard as the Wii Remote did, by how
//! it is tilted ([`tilt`]). On the giant screen the right stick turns the game's own camera
//! ([`camera`]).

mod camera;

use std::ffi::{CStr, c_int};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

use sb4_input::button;
use sb4_input::tilt::Ride;
use sb4_runtime::Cpu;

unsafe extern "Rust" {
    /// `GameScene::update(this)`.
    safe fn orig_fn_80451890(c: &mut Cpu);
    /// `GameSceneScenarioOpeningCameraState::trySkipTrigger(this)`: A ends the galaxy's camera
    /// tour, on a visit after the first.
    safe fn orig_fn_80453390(c: &mut Cpu);
    /// `ScenarioStarter::trySkipTrigger(this)`: the same for Mario's flight into the galaxy.
    safe fn orig_fn_80143da0(c: &mut Cpu);
    /// `YesNoController::trySelect(this)`: every frame a yes/no question waits.
    safe fn orig_fn_804aa950(c: &mut Cpu);
    /// `GameScene::isExecScenarioOpeningCamera(this)`, `isExecScenarioStarter(this)`.
    safe fn fn_80451b50(c: &mut Cpu);
    safe fn fn_80451b60(c: &mut Cpu);
    /// `MR::isDemoActive()`, `MR::isSystemTalking()`.
    safe fn fn_80020b80(c: &mut Cpu);
    safe fn fn_80021190(c: &mut Cpu);
    /// `MR::isFirstStep(NerveExecutor*)`.
    safe fn fn_80047a90(c: &mut Cpu);
    /// `MR::isGreaterStep(LiveActor*, step)`, `isLessStep`.
    safe fn fn_80032bb0(c: &mut Cpu);
    safe fn fn_80032b30(c: &mut Cpu);
    /// `PeachCastleGalaxy`'s first scenario: the game never lets its flight be skipped.
    safe fn fn_80056610(c: &mut Cpu);
    /// `GameSystem::update(this)`, `GameSystem::calcAnim(this)`.
    safe fn fn_804b6ba0(c: &mut Cpu);
    safe fn fn_804b6d50(c: &mut Cpu);
    /// `Spine::getCurrentNerve(this)`.
    safe fn fn_802432a0(c: &mut Cpu);
    /// `MainLoopFramework::waitForRetrace(this)`.
    safe fn fn_804be280(c: &mut Cpu);
    /// `OSRestart(code)`, `OSReturnToMenu()`, `OSReturnToDataManager()`, `OSShutdownSystem()`.
    safe fn orig_fn_805bb4a0(c: &mut Cpu);
    safe fn orig_fn_805bb810(c: &mut Cpu);
    safe fn orig_fn_805bb850(c: &mut Cpu);
    safe fn orig_fn_805bb380(c: &mut Cpu);
    /// `GameSystemFunction::requestGoWiiMenu(bool)`.
    safe fn fn_804b8700(c: &mut Cpu);
}

/// What `cutscene_skip.cpp` calls the kinds (`PORT_SKIP_*` in `vr_compat.h`).
const NOTHING: c_int = 0;
const OPENING: c_int = 2;
const STARTER: c_int = 3;
const DEMO: c_int = 4;
const TALK: c_int = 5;

/// The library's side of it.
struct Skip {
    context: unsafe extern "C" fn(c_int),
    take: unsafe extern "C" fn(c_int) -> c_int,
    forwarding: unsafe extern "C" fn() -> c_int,
    interrupt: unsafe extern "C" fn() -> c_int,
    scene_change: unsafe extern "C" fn(),
    inject_a: unsafe extern "C" fn() -> c_int,
    set_real_a: unsafe extern "C" fn(c_int),
}

static SKIP: LazyLock<Option<Skip>> = LazyLock::new(|| {
    unsafe fn find<F: Copy>(name: &CStr) -> Option<F> {
        unsafe { super::function(name) }
    }
    unsafe {
        Some(Skip {
            context: find(c"port_skip_context")?,
            take: find(c"port_skip_take")?,
            forwarding: find(c"port_skip_fast_forwarding")?,
            interrupt: find(c"port_skip_interrupt")?,
            scene_change: find(c"port_skip_scene_change")?,
            inject_a: find(c"port_skip_inject_a")?,
            set_real_a: find(c"galaxy_vr_set_real_a")?,
        })
    }
});

/// Only in a headset.
fn skip() -> Option<&'static Skip> {
    if super::playing() { SKIP.as_ref() } else { None }
}

/// Calls a game function with its arguments in r3 and r4, and returns its r3.
fn call(c: &mut Cpu, f: fn(&mut Cpu), r3: u32, r4: u32) -> u32 {
    c.r[3] = r3;
    c.r[4] = r4;
    f(c);
    c.r[3]
}

#[unsafe(no_mangle)]
pub fn hle_vr_scene_update(c: &mut Cpu) {
    let this = c.r[3];
    camera::update();
    if let Some(skip) = skip() {
        let kind = if call(c, fn_80451b50, this, 0) != 0 {
            OPENING
        } else if call(c, fn_80451b60, this, 0) != 0 {
            STARTER
        } else if call(c, fn_80020b80, 0, 0) != 0 {
            DEMO
        } else if call(c, fn_80021190, 0, 0) != 0 {
            TALK
        } else {
            NOTHING
        };
        unsafe { (skip.context)(kind) };
        c.r[3] = this;
    }
    orig_fn_80451890(c);
}

/// Also on the first visit, once A has been held.
#[unsafe(no_mangle)]
pub fn hle_vr_skip_opening(c: &mut Cpu) {
    let this = c.r[3];
    orig_fn_80453390(c);
    let Some(skip) = skip().filter(|_| c.r[3] == 0) else { return };
    let first_step = call(c, fn_80047a90, this, 0) != 0;
    c.r[3] = (!first_step && unsafe { (skip.take)(OPENING) } != 0) as u32;
}

/// The same, with the game's own conditions but the one that it isn't the first visit.
#[unsafe(no_mangle)]
pub fn hle_vr_skip_starter(c: &mut Cpu) {
    /// In a `ScenarioStarter`: a flight the game never lets be skipped, and the step it ends at.
    const NOT_SKIPPABLE: u32 = 345;
    const LAST_STEP: u32 = 300;
    let this = c.r[3];
    orig_fn_80143da0(c);
    let Some(skip) = skip().filter(|_| c.r[3] == 0) else { return };
    let allowed = c.mem.r8(this + NOT_SKIPPABLE) == 0
        && call(c, fn_80056610, 0, 0) == 0
        && call(c, fn_80032bb0, this, 10) != 0
        && {
            let last = c.mem.r32(this + LAST_STEP);
            call(c, fn_80032b30, this, last) != 0
        };
    c.r[3] = (allowed && unsafe { (skip.take)(STARTER) } != 0) as u32;
}

/// The answer is the player's: skipping stops here, and the A it pressed doesn't choose.
#[unsafe(no_mangle)]
pub fn hle_vr_yes_no(c: &mut Cpu) {
    if skip().is_some_and(|skip| unsafe { (skip.interrupt)() } != 0) {
        c.r[3] = 0;
        return;
    }
    orig_fn_804aa950(c);
}

/// A scene makes way for the next (`isChangingScene` in GalaxyFrame's scene controller): a
/// state is asked for, or the current one isn't "normal".
fn changing_scene(c: &mut Cpu, system: u32) -> bool {
    const CONTROLLER: u32 = 0x24;
    const SPINE: u32 = 0x118;
    const NEXT_NERVE: u32 = 0x11c;
    /// As `isFirstUpdateSceneNerveNormal` (804ba570) has it.
    const NERVE_NORMAL: u32 = sb4_code::at(0x807d_5ca4);
    let controller = c.mem.r32(system + CONTROLLER);
    if c.mem.r32(controller + NEXT_NERVE) != 0 {
        return true;
    }
    let spine = c.mem.r32(controller + SPINE);
    call(c, fn_802432a0, spine, 0) != NERVE_NORMAL
}

/// The main loop's frame (`GameSystem::frameLoop(this)`) while a cutscene is skipped: nothing is
/// drawn, and the game's own part runs as often as fits. The wait for the retrace lets the other
/// threads have their turn. Not `true`: the frame is the game's to run.
pub fn fast_forward(c: &mut Cpu) -> bool {
    /// `MainLoopFramework::sManager`.
    const MAIN_LOOP: u32 = sb4_code::at(0x807d_5d28);
    const AS_LONG_AS: Duration = Duration::from_millis(12);
    ask_to_leave(c);
    let Some(skip) = skip() else { return false };
    let forwarding = || unsafe { (skip.forwarding)() } != 0;
    hush(forwarding());
    if !forwarding() {
        return false;
    }
    let (system, stack) = (c.r[3], c.r[1]);
    c.r[1] -= 32;
    let started = Instant::now();
    loop {
        call(c, fn_804b6ba0, system, 0);
        call(c, fn_804b6d50, system, 0);
        if changing_scene(c, system) {
            // At the normal pace, drawn: GalaxyFrame's game stopped for good otherwise.
            unsafe { (skip.scene_change)() };
            break;
        }
        if !forwarding() || started.elapsed() >= AS_LONG_AS {
            break;
        }
    }
    let main_loop = c.mem.r32(MAIN_LOOP);
    call(c, fn_804be280, main_loop, 0);
    c.r[1] = stack;
    c.r[3] = system;
    true
}

/// The sounds of a skipped cutscene would come out in a jumble.
fn hush(forwarding: bool) {
    use std::sync::atomic::AtomicBool;
    static HUSHED: AtomicBool = AtomicBool::new(false);
    if HUSHED.swap(forwarding, Ordering::Relaxed) != forwarding {
        if let Some(sound) = crate::SOUND.get() {
            sound.hush(forwarding);
        }
    }
}

/// The first player's buttons (`sb4_input::button`) as the game reads them: the skip is told
/// what the player holds, and presses or hides A.
pub fn buttons(held: u32) -> u32 {
    let Some(skip) = skip() else { return held };
    let inject = unsafe {
        (skip.set_real_a)((held & button::A != 0) as c_int);
        (skip.inject_a)()
    };
    with_a(held, inject)
}

/// `inject`: A as `port_skip_inject_a` has it, -1 as it is held.
fn with_a(held: u32, inject: c_int) -> u32 {
    match inject {
        0 => held & !button::A,
        1 => held | button::A,
        _ => held,
    }
}

/// Which way is down from the controller that tilts (its right, its up, where it aims): `None`
/// without one, while the headset doesn't know how it is held (its stick steers then), or while
/// a stick outside the headset steers.
static DOWN: Mutex<Option<[f32; 3]>> = Mutex::new(None);

/// The controllers as last read; `stick` is the one that isn't theirs (a gamepad, a script).
pub(super) fn hold(pad: &super::Pad, stick: [f32; 2]) {
    let down = (pad.connected != 0 && pad.tilted != 0 && stick == [0.0; 2]).then_some(pad.down);
    *DOWN.lock().unwrap_or_else(|e| e.into_inner()) = down;
}

/// What the game's `getCorePadAcceleration` gives for the controller while `ride` is steered.
pub fn tilt(ride: Ride) -> Option<[f32; 3]> {
    let down = (*DOWN.lock().unwrap_or_else(|e| e.into_inner()))?;
    Some(acceleration(ride, down))
}

/// `remoteGravity` in GalaxyFrame's `wpad.cpp`, with the game's own change of axes on top: the
/// remote is the controller pitched up by an angle, so that a level controller is the grip the
/// ride asks for. For the Star Ball that is upright, leaning 10 degrees to the screen. For
/// Fluzzard it is the remote held flat: his lesson says so ("Hold level! Keep it flat."), and
/// takes the nose within 0.45 g of level for it and 0.05 g down for the dive (80432dd0,
/// 80432e50). He glides downwards then. The stick has its rest with the nose at 0.42 g up,
/// where his flight code has its zero (80430808, `BIRD_LEVEL` in `sb4_input::tilt`).
fn acceleration(ride: Ride, down: [f32; 3]) -> [f32; 3] {
    let (sin, cos) = match ride {
        Ride::StarBall => 80.0f32.to_radians().sin_cos(),
        Ride::Fluzzard => (0.0, 1.0),
    };
    let [right, up, ahead] = down;
    [right, ahead * cos + up * sin, ahead * sin - up * cos]
}

/// The game leaves by itself (its Wii Menu, a reset after an error, power off). There is no
/// console to go back to, so the program ends, with the session closed first. Without a headset
/// it goes on as before.
fn leave(c: &mut Cpu, to: &str, original: fn(&mut Cpu)) {
    if super::playing() {
        eprintln!("[vr] the game leaves: {to}");
        super::exit(0);
    }
    original(c);
}

#[unsafe(no_mangle)]
pub fn hle_vr_os_restart(c: &mut Cpu) {
    leave(c, "OSRestart", |c| orig_fn_805bb4a0(c));
}

#[unsafe(no_mangle)]
pub fn hle_vr_os_menu(c: &mut Cpu) {
    leave(c, "OSReturnToMenu", |c| orig_fn_805bb810(c));
}

#[unsafe(no_mangle)]
pub fn hle_vr_os_data(c: &mut Cpu) {
    leave(c, "OSReturnToDataManager", |c| orig_fn_805bb850(c));
}

#[unsafe(no_mangle)]
pub fn hle_vr_os_shutdown(c: &mut Cpu) {
    leave(c, "OSShutdownSystem", |c| orig_fn_805bb380(c));
}

/// To test the above: `SB4_VR_LEAVE=<frame>` asks for the Wii Menu at that frame of the main
/// loop, as the game does after an error with its memory.
fn ask_to_leave(c: &mut Cpu) {
    static AT: LazyLock<Option<u32>> = LazyLock::new(|| std::env::var("SB4_VR_LEAVE").ok()?.parse().ok());
    static FRAME: AtomicU32 = AtomicU32::new(0);
    if AT.is_some_and(|at| FRAME.fetch_add(1, Ordering::Relaxed) == at) {
        let saved = (c.r[1], c.r[3], c.r[4]);
        c.r[1] -= 32;
        call(c, fn_804b8700, 0, 0);
        (c.r[1], c.r[3], c.r[4]) = saved;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Down from a controller tipped forwards, then rolled to the right (degrees).
    fn held(forwards: f32, right: f32) -> [f32; 3] {
        let ((fs, fc), (rs, rc)) = (forwards.to_radians().sin_cos(), right.to_radians().sin_cos());
        [fc * rs, -fc * rc, fs]
    }

    fn near(a: [f32; 3], b: [f32; 3]) -> bool {
        a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-3)
    }

    #[test]
    fn a_level_controller_is_the_grip_each_ride_asks_for() {
        let (hand, stick) = (acceleration(Ride::StarBall, held(0.0, 0.0)), sb4_input::tilt::acceleration(Ride::StarBall, [0.0; 2]));
        assert!(near(hand, stick), "{hand:?}, {stick:?}");
        assert!(near(acceleration(Ride::Fluzzard, held(0.0, 0.0)), [0.0, 0.0, 1.0]));
    }

    #[test]
    fn a_controller_passes_fluzzard_s_lessons_as_a_remote_does() {
        // The game's own limits for "level", "to the left" and "a gentle nosedive".
        let level = |a: [f32; 3]| a[0].abs() < 0.25 && a[1].abs() < 0.45;
        let left = |a: [f32; 3]| a[0] < -0.65 && a[1].abs() < 0.5;
        let dive = |a: [f32; 3]| a[0].abs() < 0.6 && a[1] > 0.05;
        let hand = |forwards, right| acceleration(Ride::Fluzzard, held(forwards, right));
        assert!(level(hand(0.0, 0.0)) && level(hand(20.0, 0.0)) && level(hand(-20.0, 0.0)));
        assert!(left(hand(0.0, -45.0)) && !left(hand(0.0, 45.0)));
        assert!(dive(hand(10.0, 0.0)) && !dive(hand(0.0, 0.0)));
    }

    #[test]
    fn a_tilted_controller_steers_the_way_the_stick_does() {
        // 25 degrees is the Star Ball's full tilt.
        let forwards = acceleration(Ride::StarBall, held(25.0, 0.0));
        assert!(near(forwards, sb4_input::tilt::acceleration(Ride::StarBall, [0.0, 1.0])), "{forwards:?}");
        let back = acceleration(Ride::StarBall, held(-25.0, 0.0));
        assert!(near(back, sb4_input::tilt::acceleration(Ride::StarBall, [0.0, -1.0])), "{back:?}");
        for ride in [Ride::StarBall, Ride::Fluzzard] {
            for right in [-25.0f32, 25.0] {
                let hand = acceleration(ride, held(0.0, right));
                let stick = sb4_input::tilt::acceleration(ride, [right.signum(), 0.0]);
                assert!(hand[0] * stick[0] > 0.1, "{ride:?} {right}: {hand:?}, {stick:?}");
            }
        }
        // Fluzzard: the nose down dives, up climbs.
        let nose = |by: f32| acceleration(Ride::Fluzzard, held(by, 0.0))[1];
        assert!(nose(30.0) > nose(0.0) && nose(0.0) > nose(-20.0));
    }

    #[test]
    fn a_stick_outside_the_headset_goes_first() {
        let pad = super::super::Pad { connected: 1, tilted: 1, down: held(25.0, 0.0), ..Default::default() };
        hold(&pad, [0.0; 2]);
        assert!(tilt(Ride::StarBall).is_some());
        hold(&pad, [0.5, 0.0]);
        assert!(tilt(Ride::StarBall).is_none());
        hold(&super::super::Pad { tilted: 0, ..pad }, [0.0; 2]);
        assert!(tilt(Ride::StarBall).is_none());
        hold(&super::super::Pad::default(), [0.0; 2]);
        assert!(tilt(Ride::StarBall).is_none());
    }

    #[test]
    fn skipping_presses_and_hides_only_a() {
        let held = button::A | button::B;
        assert_eq!(with_a(held, -1), held);
        assert_eq!(with_a(held, 0), button::B);
        assert_eq!(with_a(button::B, 1), held);
    }
}
