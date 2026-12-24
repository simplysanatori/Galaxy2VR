//! The right stick turns the game's own camera where the diorama doesn't turn: on the giant
//! screen, and with "Turn with the camera". As in GalaxyFrame's `CameraLocalUtil.cpp`: with
//! Smooth turning the follow, parallel and tower cameras turn a little each frame, where the
//! game would let them, and the others get one of their own steps each time the stick has turned
//! as far as a step. Without it a flick of the stick is the D-pad, as on the Wii.
//!
//! The library works out the turn (`cameraTurn` in `vr/xr/vr_game.cpp`). The functions have the
//! same names as in Galaxy 1, their objects are laid out differently.

use std::ffi::c_int;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{LazyLock, Mutex};

use sb4_runtime::{Cpu, Ps};

use super::call;

unsafe extern "Rust" {
    /// `CameraFollow::constrainAngleY(this, angle, front, distance)`: moves the angle the camera
    /// stands at behind Mario. Called for every frame the camera isn't in a step.
    safe fn orig_fn_801177a0(c: &mut Cpu);
    /// `CameraParallel::calcRound(this)`: the steps round Mario.
    safe fn orig_fn_80124950(c: &mut Cpu);
    /// `CameraTower::CameraTower(this, name)`, `CameraTower::arrangeRound(this)`.
    safe fn orig_fn_8012cfb0(c: &mut Cpu);
    safe fn orig_fn_8012dc30(c: &mut Cpu);
    /// `CameraLocalUtil::testCameraPadTriggerRoundLeft()`, `...RoundRight()`.
    safe fn orig_fn_8011e0e0(c: &mut Cpu);
    safe fn orig_fn_8011e130(c: &mut Cpu);
    /// `isUpsideDownByRoll(this)` of the follow, the parallel and the tower camera: the sides swap.
    safe fn fn_801182b0(c: &mut Cpu);
    safe fn fn_80124cb0(c: &mut Cpu);
    safe fn fn_8012dbc0(c: &mut Cpu);
    /// `CameraLocalUtil::tryCameraReset()`: C is held, and the camera may be reset.
    safe fn fn_8011df90(c: &mut Cpu);
    /// `CameraLocalUtil::getPos(camera)`, `getWatchPos(camera)`.
    safe fn fn_8011da30(c: &mut Cpu);
    safe fn fn_8011da20(c: &mut Cpu);
    /// `MR::crossToPolar(centre, pos, &distance, &angleX, &angleY)` and
    /// `MR::polarToCross(centre, &pos, distance, angleX, angleY)`.
    safe fn fn_8010fdf0(c: &mut Cpu);
    safe fn fn_8010fee0(c: &mut Cpu);
    /// `MR::isDemoActive()`, `MR::isFirstPersonCamera()`.
    safe fn fn_80020b80(c: &mut Cpu);
    safe fn fn_8001e540(c: &mut Cpu);
}

use std::f32::consts::{PI, TAU};

/// One step of the game's own, the eighth of a circle.
const STEP: f32 = PI / 4.0;

struct Turn {
    on: unsafe extern "C" fn() -> c_int,
    turn: unsafe extern "C" fn() -> f32,
    inverted: unsafe extern "C" fn() -> c_int,
}

static TURN: LazyLock<Option<Turn>> = LazyLock::new(|| unsafe {
    Some(Turn {
        on: super::super::function(c"port_input_camera_turn_on")?,
        turn: super::super::function(c"port_input_camera_turn")?,
        inverted: super::super::function(c"port_input_camera_inverted")?,
    })
});

/// Only in a headset.
fn turning() -> Option<&'static Turn> {
    if super::super::playing() { TURN.as_ref() } else { None }
}

/// Smooth turning has the game's camera.
fn smooth() -> bool {
    turning().is_some_and(|turn| unsafe { (turn.on)() } != 0)
}

/// Updates of the scene so far, and the last in which a camera turned smoothly.
static UPDATE: AtomicU64 = AtomicU64::new(10);
static SMOOTH_AT: AtomicU64 = AtomicU64::new(0);

/// Before each update of the scene.
pub fn update() {
    UPDATE.fetch_add(1, Ordering::Relaxed);
}

/// Nothing turns the camera in a cutscene or in first person.
fn held(c: &mut Cpu) -> bool {
    call(c, fn_80020b80, 0, 0) != 0 || call(c, fn_8001e540, 0, 0) != 0
}

/// What the stick turns `camera` by in this update, radians: to the game's right positive. For
/// a camera that turns smoothly.
fn smooth_turn(c: &mut Cpu, camera: u32, upside_down: fn(&mut Cpu)) -> f32 {
    let Some(turn) = turning().filter(|turn| unsafe { (turn.on)() } != 0) else { return 0.0 };
    SMOOTH_AT.store(UPDATE.load(Ordering::Relaxed), Ordering::Relaxed);
    if held(c) {
        return 0.0;
    }
    let by = unsafe { (turn.turn)() };
    if by != 0.0 && call(c, upside_down, camera, 0) != 0 { -by } else { by }
}

/// Runs `f` with room on the guest's stack, and puts the registers a caller of the game's own
/// function counts on back.
fn aside<R>(c: &mut Cpu, f: impl FnOnce(&mut Cpu, u32) -> R) -> R {
    let (stack, lr) = (c.r[1], c.lr);
    c.r[1] -= 96;
    let result = f(c, stack - 64);
    (c.r[1], c.lr) = (stack, lr);
    result
}

/// GalaxyFrame's `CameraFollow::calcIdealPos`: where a step that way is allowed (no wall within it).
#[unsafe(no_mangle)]
pub fn hle_vr_camera_follow(c: &mut Cpu) {
    const LEFT_FREE: u32 = 144;
    const RIGHT_FREE: u32 = 145;
    let (camera, angle) = (c.r[3], c.r[4]);
    orig_fn_801177a0(c);
    if !smooth() {
        return;
    }
    let by = aside(c, |c, _| smooth_turn(c, camera, fn_801182b0));
    if (by < 0.0 && c.mem.r8(camera + LEFT_FREE) != 0) || (by > 0.0 && c.mem.r8(camera + RIGHT_FREE) != 0) {
        c.mem.wf32(angle, c.mem.rf32(angle) + by);
        trace("follow", by);
    }
}

/// GalaxyFrame's `CameraParallel::calcRound`. In Galaxy 2 the camera has several sets of angles.
#[unsafe(no_mangle)]
pub fn hle_vr_camera_parallel(c: &mut Cpu) {
    const TURNS: u32 = 96;
    const SET: u32 = 204;
    /// By set: a step is on, and the angle.
    const STEPPING: u32 = 97;
    const ANGLE: u32 = 140;
    let camera = c.r[3];
    if smooth() && c.mem.r8(camera + TURNS) != 0 {
        let by = aside(c, |c, _| smooth_turn(c, camera, fn_80124cb0));
        c.r[3] = camera;
        let set = c.mem.r32(camera + SET);
        if by != 0.0 && c.mem.r8(camera + STEPPING + set) == 0 {
            let angle = camera + ANGLE + 4 * set;
            c.mem.wf32(angle, wrapped(c.mem.rf32(angle) + by));
            trace("parallel", by);
            return;
        }
    }
    orig_fn_80124950(c);
}

/// Within half a turn either way.
fn wrapped(angle: f32) -> f32 {
    if angle > PI {
        angle - TAU
    } else if angle < -PI {
        angle + TAU
    } else {
        angle
    }
}

/// The tower camera's own turn. Its steps are slots it eases into and holds, so the stick turns
/// the place it settles on instead, and its own state never sees it.
#[derive(Clone, Copy, Default)]
struct Tower {
    camera: u32,
    yaw: f32,
    /// C brings the turn back.
    back: bool,
}

/// One for each: a scene has a single tower camera, and the one before is gone by then.
static TOWER: Mutex<Tower> = Mutex::new(Tower { camera: 0, yaw: 0.0, back: false });

#[unsafe(no_mangle)]
pub fn hle_vr_camera_tower_new(c: &mut Cpu) {
    *TOWER.lock().unwrap_or_else(|e| e.into_inner()) = Tower { camera: c.r[3], ..Tower::default() };
    orig_fn_8012cfb0(c);
}

impl Tower {
    /// One update: `by` from the stick, `reset` while C is held, `range` as far as the game's
    /// own steps go either way.
    fn turn(&mut self, by: f32, reset: bool, range: f32) {
        self.back = (self.back || reset) && by == 0.0;
        if self.back {
            self.yaw *= 0.8;
            if self.yaw.abs() < 0.001 {
                (self.yaw, self.back) = (0.0, false);
            }
        }
        self.yaw = (self.yaw + by).clamp(-range, range);
    }
}

/// How far the tower camera's steps go for its limit (radians either way).
fn tower_range(limit: f32) -> f32 {
    ((limit + STEP / 2.0) / STEP).trunc().max(0.0) * STEP
}

/// GalaxyFrame's `CameraTower::portApplySmoothYaw`.
#[unsafe(no_mangle)]
pub fn hle_vr_camera_tower(c: &mut Cpu) {
    const LIMIT: u32 = 112;
    let camera = c.r[3];
    orig_fn_8012dc30(c);
    if turning().is_none() {
        return;
    }
    let mut tower = *TOWER.lock().unwrap_or_else(|e| e.into_inner());
    if tower.camera != camera || !smooth() {
        tower = Tower { camera, ..Tower::default() };
    }
    if smooth() {
        aside(c, |c, at| {
            let by = smooth_turn(c, camera, fn_8012dbc0);
            let reset = call(c, fn_8011df90, 0, 0) != 0;
            tower.turn(by, reset, tower_range(c.mem.rf32(camera + LIMIT)));
            if tower.yaw != 0.0 {
                turn_pos(c, at, camera, tower.yaw);
            }
            if by != 0.0 {
                trace("tower", by);
            }
        });
    }
    *TOWER.lock().unwrap_or_else(|e| e.into_inner()) = tower;
}

/// Turns where `camera` stands round what it looks at. `at`: 32 free bytes.
fn turn_pos(c: &mut Cpu, at: u32, camera: u32, yaw: f32) {
    let (distance, angle_x, angle_y, turned) = (at, at + 4, at + 8, at + 12);
    let pos = call(c, fn_8011da30, camera, 0);
    let centre = call(c, fn_8011da20, camera, 0);
    (c.r[5], c.r[6], c.r[7]) = (distance, angle_x, angle_y);
    call(c, fn_8010fdf0, centre, pos);
    let single = |v: f32| Ps(v as f64, v as f64);
    c.f[1] = single(c.mem.rf32(distance));
    c.f[2] = single(c.mem.rf32(angle_x));
    c.f[3] = single(c.mem.rf32(angle_y) + yaw);
    call(c, fn_8010fee0, centre, turned);
    // Its height stays.
    for axis in [0, 8] {
        c.mem.wf32(pos + axis, c.mem.rf32(turned + axis));
    }
}

/// The step the stick asks for in this update, for the cameras that only have steps: -1 left, 1
/// right. One as it is pushed, then another each time it has turned as far as one.
#[derive(Default)]
struct Steps {
    update: u64,
    step: i32,
    pushed: i32,
    turned: f32,
}

static STEPS: Mutex<Steps> = Mutex::new(Steps { update: 0, step: 0, pushed: 0, turned: 0.0 });

impl Steps {
    fn at(&mut self, update: u64, by: f32) -> i32 {
        if update != self.update {
            self.update = update;
            self.step = 0;
            let push = if by == 0.0 { 0 } else { by.signum() as i32 };
            if push != self.pushed {
                (self.pushed, self.step, self.turned) = (push, push, 0.0);
            } else if push != 0 {
                self.turned += by.abs();
                if self.turned >= STEP {
                    self.turned -= STEP;
                    self.step = push;
                }
            }
        }
        self.step
    }
}

/// Whether the game sees a press to `side` (-1 left, 1 right) for its camera.
fn pressed(c: &mut Cpu, side: i32, own: fn(&mut Cpu), other: fn(&mut Cpu)) {
    let Some(turn) = turning() else { return own(c) };
    if unsafe { (turn.on)() } == 0 {
        // Invert camera: the sides swapped.
        return if unsafe { (turn.inverted)() } != 0 { other(c) } else { own(c) };
    }
    let allowed = aside(c, |c, _| !held(c));
    let update = UPDATE.load(Ordering::Relaxed);
    let step = STEPS.lock().unwrap_or_else(|e| e.into_inner()).at(update, unsafe { (turn.turn)() });
    // A camera that turns smoothly has the stick.
    let taken = update - SMOOTH_AT.load(Ordering::Relaxed) <= 2;
    let yes = allowed && !taken && step == side;
    if yes {
        trace("stepping", side as f32 * STEP);
    }
    c.r[3] = yes as u32;
}

#[unsafe(no_mangle)]
pub fn hle_vr_camera_left(c: &mut Cpu) {
    pressed(c, -1, |c| orig_fn_8011e0e0(c), |c| orig_fn_8011e130(c));
}

#[unsafe(no_mangle)]
pub fn hle_vr_camera_right(c: &mut Cpu) {
    pressed(c, 1, |c| orig_fn_8011e130(c), |c| orig_fn_8011e0e0(c));
}

/// With `SB4_VR_PAD_LOG=1`: which camera the stick turns, every half a second of turning.
fn trace(camera: &str, by: f32) {
    static ON: LazyLock<bool> = LazyLock::new(|| std::env::var_os("SB4_VR_PAD_LOG").is_some_and(|v| v == "1"));
    static TURNS: AtomicU32 = AtomicU32::new(0);
    if *ON && TURNS.fetch_add(1, Ordering::Relaxed) % 30 == 0 {
        eprintln!("[vr] the stick turns the {camera} camera by {:.2} degrees", by.to_degrees());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pushed_stick_steps_at_once_and_again_after_a_step_s_turn() {
        let mut steps = Steps::default();
        let by = STEP / 10.0;
        let taken: Vec<i32> = (1..=22).map(|update| steps.at(update, by)).collect();
        assert_eq!(taken[0], 1);
        assert_eq!(taken.iter().sum::<i32>(), 3, "{taken:?}");
        // The same update asks for the left and the right.
        assert_eq!(steps.at(30, -by), -1);
        assert_eq!(steps.at(30, -by), -1);
        assert_eq!(steps.at(31, 0.0), 0);
        assert_eq!(steps.at(32, -by), -1);
    }

    #[test]
    fn the_tower_turns_as_far_as_its_own_steps() {
        assert_eq!(tower_range(0.0), 0.0);
        assert_eq!(tower_range(PI / 2.0), PI / 2.0);
        let mut tower = Tower::default();
        for _ in 0..200 {
            tower.turn(0.05, false, STEP);
        }
        assert_eq!(tower.yaw, STEP);
        // C brings it back, unless the stick turns on.
        tower.turn(0.0, true, STEP);
        assert!(tower.back && tower.yaw < STEP);
        for _ in 0..60 {
            tower.turn(0.0, false, STEP);
        }
        assert_eq!((tower.yaw, tower.back), (0.0, false));
    }

    #[test]
    fn angles_stay_within_half_a_turn() {
        assert!((wrapped(PI + 0.1) - (0.1 - PI)).abs() < 1e-6);
        assert!((wrapped(-PI - 0.1) - (PI - 0.1)).abs() < 1e-6);
        assert_eq!(wrapped(1.0), 1.0);
    }
}
