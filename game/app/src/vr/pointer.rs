//! The laser pointer in the diorama: the ray, what it touches, and where Star Bits go.
//!
//! GalaxyFrame's `StarPointerController.cpp`, `StarPointerTarget.cpp`, `StarPointerUtil.cpp`,
//! `StarPieceDirector.cpp` and `StarPiece.cpp`. The first player points with the controller's
//! own ray (`port_vr_pointer_ray`), which there only is in the diorama and not on menus. Without
//! one every hook calls the original and nothing else.
//!
//! The game has a second pointer (8049b2d0 says when it's in use): a cursor that the D-pad or the
//! stick moves from button to button. Only layouts with buttons turn it on, so not in the
//! diorama, and the first one is all there is to steer here.

use std::collections::BTreeMap;
use std::ffi::{CStr, c_int, c_uint, c_ulonglong};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

use sb4_runtime::{Cpu, Ps};

unsafe extern "Rust" {
    /// `StarPointerController::storeDataFromCallback(this, projection, viewport)`: once a frame.
    safe fn orig_fn_80499bf0(c: &mut Cpu);
    /// `StarPointerTarget::isPointing(this, const TVec2f&, z margin, radius margin)` and
    /// `calcPosition(this, TVec3f*)`.
    safe fn orig_fn_8049f3d0(c: &mut Cpu);
    safe fn fn_8049f4d0(c: &mut Cpu);
    /// `onReaction(u64 what, player, bool, bool, bool)`: something is pointed at.
    safe fn orig_fn_8005bcd0(c: &mut Cpu);

    /// `MR::calcStarPointerWorldPointingPos(TVec3f*, const TVec3f& depth of this, player)`.
    safe fn orig_fn_8005d510(c: &mut Cpu);
    /// `MR::calcStarPointerPosOnPlane(TVec3f*, const TVec3f& base, const TVec3f& normal, player, bool)`.
    safe fn orig_fn_8005d590(c: &mut Cpu);
    /// `MR::calcStarPointerWorldVelocityDirectionOnPlane(TVec3f*, base, normal, player)`.
    safe fn orig_fn_8005d7e0(c: &mut Cpu);
    /// `YoshiTargetMark::control(this)`, `LayoutManager::draw(this)`.
    safe fn orig_fn_804ab4e0(c: &mut Cpu);
    safe fn orig_fn_8047bbc0(c: &mut Cpu);
    /// `MR::setupDrawForNW4RLayout(f32)`, `GXSetProjection(const Mtx44, type)`,
    /// `MR::getCameraProjectionMtx()`.
    safe fn fn_80021640(c: &mut Cpu);
    safe fn fn_805d04b0(c: &mut Cpu);
    safe fn fn_8001cd70(c: &mut Cpu);
    /// `StarPieceDirector::calcPosCameraShoot(TVec3f*, this, player)`.
    safe fn orig_fn_803165c0(c: &mut Cpu);
    /// `StarPieceShooter::calcShootGoalUsingPointingDepth(this)`, `shoot(this)`.
    safe fn orig_fn_80316fa0(c: &mut Cpu);
    safe fn orig_fn_80316b00(c: &mut Cpu);
    /// `StarPiece::exeThrow(this)`, `exeThrowFall(this)`.
    safe fn orig_fn_80312ba0(c: &mut Cpu);
    safe fn orig_fn_80312fa0(c: &mut Cpu);

    /// `MR::getStarPieceDirector()`, `StarPieceDirector::getDeadStarPiece(this)`.
    safe fn fn_80315680(c: &mut Cpu);
    safe fn fn_80316540(c: &mut Cpu);
    /// `StarPiece::throwToTarget(this, HitSensor*, const TVec3f& from, const TVec3f& down, f32)`,
    /// `throwToTargetCore(this, const TVec3f& to, const TVec3f& from, const TVec3f& down, f32, bool)`.
    safe fn fn_803133e0(c: &mut Cpu);
    safe fn fn_80313460(c: &mut Cpu);
    /// `MR::onBind(LiveActor*)`, `MR::offBind(LiveActor*)`: whether the level stops it.
    safe fn fn_80034530(c: &mut Cpu);
    safe fn fn_80034540(c: &mut Cpu);
    /// `MR::getPlayerCenterPos()`.
    safe fn fn_8004f140(c: &mut Cpu);
    /// `MR::getStarPieceNum()`.
    safe fn fn_80023960(c: &mut Cpu);
    /// `MR::getFirstPolyOnLineToMap(TVec3* at, Triangle*, const TVec3& from, const TVec3& way)`.
    safe fn fn_80037e30(c: &mut Cpu);
    /// `MR::isExistMario()`, `MR::getPlayerPos()`.
    safe fn fn_80051240(c: &mut Cpu);
    safe fn fn_8004f0f0(c: &mut Cpu);
    /// `MR::getCameraViewMtx()`: 3x4, world to view. `MR::getFovy()`, `MR::getScreenHeight()`.
    safe fn fn_8001cd10(c: &mut Cpu);
    safe fn fn_8001ce30(c: &mut Cpu);
    safe fn fn_8001c5f0(c: &mut Cpu);
    /// `MR::getScreenWidth()`, `MR::calcScreenPosition(TVec2f*, const TVec3f&)`.
    safe fn fn_80058560(c: &mut Cpu);
    safe fn fn_8001c600(c: &mut Cpu);
    /// `StarPointerFunction::getStarPointerDirector()`, and whether the pointer that goes from
    /// button to button is in use.
    safe fn fn_8049af10(c: &mut Cpu);
    safe fn fn_8049b2d0(c: &mut Cpu);
}

/// What the library is asked and told (`vr/include/port/vr_compat.h`).
struct Library {
    ray: unsafe extern "C" fn(*mut f32, *mut f32) -> c_int,
    reach: unsafe extern "C" fn(f32),
    depth: unsafe extern "C" fn(f32),
    touched: unsafe extern "C" fn(c_ulonglong),
    in_world: unsafe extern "C" fn() -> c_int,
    star_bit_speed: unsafe extern "C" fn() -> f32,
    cull_view: unsafe extern "C" fn(*mut f32, *mut f32, *mut f32) -> c_int,
    diorama: unsafe extern "C" fn() -> c_int,
    marker: unsafe extern "C" fn(c_uint),
}

/// `None` without VR.
fn library() -> Option<&'static Library> {
    static FUNCTIONS: LazyLock<Option<Library>> = LazyLock::new(|| {
        // SAFETY: the types are those of the declarations.
        unsafe fn get<F: Copy>(name: &CStr) -> Option<F> {
            unsafe { super::function(name) }
        }
        unsafe {
            Some(Library {
                ray: get(c"port_vr_pointer_ray")?,
                reach: get(c"port_vr_pointer_reach")?,
                depth: get(c"port_vr_pointer_depth")?,
                touched: get(c"port_vr_pointer_touched")?,
                in_world: get(c"port_vr_pointer_in_world")?,
                star_bit_speed: get(c"port_vr_star_bit_speed")?,
                cull_view: get(c"port_vr_cull_view")?,
                diorama: get(c"port_vr_diorama")?,
                marker: get(c"port_gx_marker")?,
            })
        }
    });
    super::LIBRARY.get()?;
    FUNCTIONS.as_ref()
}

type Vec3 = [f32; 3];

fn sub(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

/// `a` and `t` times `b` more.
fn along(a: Vec3, b: Vec3, t: f32) -> Vec3 {
    [a[0] + b[0] * t, a[1] + b[1] * t, a[2] + b[2] * t]
}

fn dot(a: Vec3, b: Vec3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn length(a: Vec3) -> f32 {
    dot(a, a).sqrt()
}

/// The controller's ray in the game's world; `way` has length 1.
#[derive(Clone, Copy)]
struct Ray {
    from: Vec3,
    way: Vec3,
}

impl Ray {
    fn at(&self, distance: f32) -> Vec3 {
        along(self.from, self.way, distance)
    }
}

impl Ray {
    /// Where it crosses a plane, from either side; `None` along it or away from it.
    fn cross(&self, base: Vec3, normal: Vec3) -> Option<Vec3> {
        let along = dot(self.way, normal);
        let distance = dot(normal, sub(base, self.from)) / along;
        (along.abs() >= 0.001 && distance > 0.0).then(|| self.at(distance))
    }

    /// Its point as deep as `place` is seen from the controller. Aimed far to the side or away it
    /// never gets that deep, so not past 78 degrees.
    fn deep_as(&self, place: Vec3) -> Vec3 {
        let to = sub(place, self.from);
        let distance = length(to);
        let cosine = if distance > 0.0 { dot(to, self.way) / distance } else { 1.0 };
        self.at(distance / cosine.max(0.2))
    }
}

/// The first player's ray now: `None` outside the diorama and on menus.
fn ray() -> Option<Ray> {
    let library = library()?;
    let mut ray = Ray { from: [0.0; 3], way: [0.0; 3] };
    (unsafe { (library.ray)(ray.from.as_mut_ptr(), ray.way.as_mut_ptr()) } != 0).then_some(ray)
}

fn call(c: &mut Cpu, f: fn(&mut Cpu), r3: u32) -> u32 {
    c.r[3] = r3;
    f(c);
    c.r[3]
}

fn vector(c: &Cpu, at: u32) -> Vec3 {
    [0, 4, 8].map(|o| c.mem.rf32(at + o))
}

fn set_vector(c: &mut Cpu, at: u32, v: Vec3) {
    for (i, v) in v.into_iter().enumerate() {
        c.mem.wf32(at + 4 * i as u32, v);
    }
}

/// Runs `f` with 96 bytes of the game's stack for vectors handed to it.
fn with_stack<R>(c: &mut Cpu, f: impl FnOnce(&mut Cpu, u32) -> R) -> R {
    let saved = c.r[1];
    c.r[1] -= 128;
    let room = c.r[1] + 32;
    let result = f(c, room);
    c.r[1] = saved;
    result
}

/// Where the line first meets the level.
fn map_hit(c: &mut Cpu, from: Vec3, way: Vec3) -> Option<Vec3> {
    with_stack(c, |c, room| {
        set_vector(c, room + 16, from);
        set_vector(c, room + 32, way);
        (c.r[4], c.r[5], c.r[6]) = (0, room + 16, room + 32);
        (call(c, fn_80037e30, room) != 0).then(|| vector(c, room))
    })
}

fn mario_exists(c: &mut Cpu) -> bool {
    call(c, fn_80051240, 0) != 0
}

/// `StarPointerController`: the player, what's pointed at as the others read it, and the same
/// before it's handed to them.
const PLAYER: u32 = 8;
const SCREEN_POS: u32 = 12;
const DEPTH: u32 = 28;
const NEW_DEPTH: u32 = 48;
const WORLD_POS: u32 = 108;

/// The first player's `StarPointerController`.
static CONTROLLER: AtomicU32 = AtomicU32::new(0);

/// How far the ray is followed, and how far past Mario Star Bits fly where there's nothing.
const FAR: f32 = 30000.0;
const OPEN_SPACE: f32 = 3000.0;

/// Where the laser ends, which is where Star Bits fly, and how far away that is
/// (`calcVrPointerAimEnd`).
fn aim_end(c: &mut Cpu, ray: &Ray) -> (Vec3, f32) {
    let controller = CONTROLLER.load(Ordering::Relaxed);
    let hit = if controller == 0 { ray.at(FAR) } else { vector(c, controller + WORLD_POS) };
    let player = call(c, fn_8004f0f0, 0);
    let open = OPEN_SPACE + length(sub(vector(c, player), ray.from));
    let mut reach = dot(sub(hit, ray.from), ray.way);
    if !(reach > 0.0 && reach <= open) {
        reach = open;
    }
    (ray.at(reach), reach)
}

/// The game takes the depth under its cursor out of the picture, which it can't have here: what
/// the pointer is on is where the ray meets the level.
#[unsafe(no_mangle)]
pub fn hle_vr_pointer_update(c: &mut Cpu) {
    let this = c.r[3];
    orig_fn_80499bf0(c);
    if (library().is_none() && !debug::on()) || c.mem.r32(this + PLAYER) != 0 {
        return;
    }
    CONTROLLER.store(this, Ordering::Relaxed);
    let mut rays = RAYS.lock().unwrap_or_else(|e| e.into_inner());
    *rays = [rays[1], ray()];
    drop(rays);
    let ray = ray();
    if (ray.is_none() && !debug::on()) || !mario_exists(c) {
        return;
    }
    let Some(ray) = ray else { return debug::update(c, None, None, 0.0) };
    let hit = map_hit(c, ray.from, ray.way.map(|v| v * FAR));
    let at = hit.unwrap_or_else(|| ray.at(FAR));
    set_vector(c, this + WORLD_POS, at);
    let view = call(c, fn_8001cd10, 0);
    let depth = (dot(vector(c, view + 32), at) + c.mem.rf32(view + 44)).abs();
    c.mem.wf32(this + NEW_DEPTH, depth);
    c.mem.wf32(this + DEPTH, depth);
    let (_, reach) = aim_end(c, &ray);
    if let Some(library) = library() {
        unsafe {
            (library.reach)(reach);
            (library.depth)(depth);
        }
    }
    debug::update(c, Some(&ray), hit, reach);
}

/// The ray against the target's sphere. The cursor's own size, pixels of the game's picture, is
/// taken as an angle. The second player goes by the screen as before.
#[unsafe(no_mangle)]
pub fn hle_vr_pointer_target(c: &mut Cpu) {
    let (this, screen, margin) = (c.r[3], c.r[4], c.f[2].0 as f32);
    let first = CONTROLLER.load(Ordering::Relaxed);
    let ray = ray().filter(|_| first != 0 && screen == first + SCREEN_POS);
    if ray.is_none() && !debug::on() {
        return orig_fn_8049f3d0(c);
    }
    let (z_margin, radius_margin) = (c.f[1], c.f[2]);
    let place = with_stack(c, |c, room| {
        c.r[4] = room;
        call(c, fn_8049f4d0, this);
        vector(c, room)
    });
    let Some(ray) = ray else {
        (c.r[3], c.r[4], c.f[1], c.f[2]) = (this, screen, z_margin, radius_margin);
        orig_fn_8049f3d0(c);
        debug::target(this, place, c.mem.rf32(this), f32::NAN, c.r[3] != 0);
        return;
    };
    fn_8001ce30(c);
    let tangent = (c.f[1].0 as f32).to_radians() / 2.0;
    let pixels_per_radian = call(c, fn_8001c5f0, 0) as f32 / 2.0 / tangent.tan();
    let radius = c.mem.rf32(this);
    let to = sub(place, ray.from);
    let ahead = dot(to, ray.way);
    let off = length(sub(to, ray.way.map(|v| v * ahead)));
    let pointing = ahead > 0.0 && off < radius + ahead * margin / pixels_per_radian;
    debug::target(this, place, radius, off, pointing);
    c.r[3] = pointing as u32;
}

/// The ray in the last frame and in this one, for those who ask how the pointer moves.
static RAYS: Mutex<[Option<Ray>; 2]> = Mutex::new([None; 2]);

/// What's pointed at beside something in the world: the ray itself is asked, as what it is on the
/// game's screen says little about where it goes.
#[unsafe(no_mangle)]
pub fn hle_vr_pointer_beside(c: &mut Cpu) {
    let Some(ray) = ray().filter(|_| c.r[5] == 0) else { return orig_fn_8005d510(c) };
    let (out, place) = (c.r[3], vector(c, c.r[4]));
    set_vector(c, out, ray.deep_as(place));
}

/// The same on a plane: where Yoshi spits what's in his mouth (`YoshiArrow`), and spider webs.
/// Aimed along it or away from it: what's beside the base, brought onto it.
#[unsafe(no_mangle)]
pub fn hle_vr_pointer_plane(c: &mut Cpu) {
    let Some(ray) = ray().filter(|_| c.r[6] == 0) else { return orig_fn_8005d590(c) };
    let (out, base, normal) = (c.r[3], vector(c, c.r[4]), vector(c, c.r[5]));
    let at = ray.cross(base, normal).unwrap_or_else(|| {
        let at = ray.deep_as(base);
        along(at, normal, -dot(sub(at, base), normal))
    });
    set_vector(c, out, at);
    debug::plane(base, normal, at);
    c.r[3] = 1;
}

/// Which way it moves on a plane.
#[unsafe(no_mangle)]
pub fn hle_vr_pointer_plane_way(c: &mut Cpu) {
    let [Some(before), Some(now)] = *RAYS.lock().unwrap_or_else(|e| e.into_inner()) else {
        return orig_fn_8005d7e0(c);
    };
    if c.r[6] != 0 || ray().is_none() {
        return orig_fn_8005d7e0(c);
    }
    let (out, base, normal) = (c.r[3], vector(c, c.r[4]), vector(c, c.r[5]));
    let (Some(now), Some(before)) = (now.cross(base, normal), before.cross(base, normal)) else {
        c.r[3] = 0;
        return;
    };
    let way = sub(now, before);
    let size = length(way);
    set_vector(c, out, if size > 0.001 { way.map(|v| v / size) } else { [0.0; 3] });
    c.r[3] = 1;
}

/// What was pointed at lately, and when last.
static TOUCHED: Mutex<BTreeMap<u64, Instant>> = Mutex::new(BTreeMap::new());

/// The tick in the hand, once for each thing pointed at. The library ticks whenever it's told of
/// another thing than the last, and here two at a time (fruit behind fruit) are told every frame:
/// it only hears of one that wasn't pointed at in the last 0.2 s, its own time for a new touch.
#[unsafe(no_mangle)]
pub fn hle_vr_pointer_touch(c: &mut Cpu) {
    if let Some(library) = library()
        && c.r[5] == 0
    {
        let what = (c.r[3] as u64) << 32 | c.r[4] as u64;
        let now = Instant::now();
        let mut touched = TOUCHED.lock().unwrap_or_else(|e| e.into_inner());
        touched.retain(|_, last| now.duration_since(*last) < Duration::from_millis(200));
        if touched.insert(what, now).is_none() {
            debug::touch(what);
            unsafe { (library.touched)(what) };
        }
    }
    orig_fn_8005bcd0(c);
}

/// `StarPieceShooter`: where its shots go, the way down, and what it has locked on to, this frame
/// or the last.
const SHOOTER_GOAL: u32 = 20;
const SHOOTER_GRAVITY: u32 = 68;
const SHOOTER_ARC: u32 = 144;
const SHOOTER_LOCKED: u32 = 148;
const SHOOTER_WAS_LOCKED: u32 = 156;
const SHOOTER_PLAYER: u32 = 164;

/// `StarPiece` (a `LiveActor` first), and the step in its `Spine`.
const PIECE_POS: u32 = 20;
const PIECE_VELOCITY: u32 = 56;
const PIECE_GRAVITY: u32 = 68;
const PIECE_SPINE: u32 = 88;
const PIECE_FROM: u32 = 172;
const PIECE_TO: u32 = 184;
const PIECE_TARGET: u32 = 200;
const SPINE_NEXT: u32 = 8;
const SPINE_STEP: u32 = 12;
/// `HitSensor`: where it is.
const SENSOR_POS: u32 = 4;
/// The state a shot goes on in once it has flown its line, under r13.
const NERVE_THROW_FALL: u32 = 11860;

/// How far ahead of the controller a shot starts.
const MUZZLE: f32 = 40.0;
/// The steps a shot takes at the game's own speed.
const SHOT_STEPS: f32 = 30.0;

/// The shots fired from the controller, by actor: where from, and how many times the game's speed
/// they fly.
static SHOTS: Mutex<BTreeMap<u32, (Vec3, f32)>> = Mutex::new(BTreeMap::new());

/// The speed of a shot from the controller. An actor that has been thrown again since, from
/// beside the game's camera, isn't one.
fn shot(c: &Cpu, piece: u32) -> Option<f32> {
    let (from, rate) = *SHOTS.lock().unwrap_or_else(|e| e.into_inner()).get(&piece)?;
    (from == vector(c, piece + PIECE_FROM)).then_some(rate)
}

/// Star Bits leave from the controller, not from beside the game's camera. Also those given to
/// somebody who asks for them.
#[unsafe(no_mangle)]
pub fn hle_vr_star_bit_from(c: &mut Cpu) {
    match ray().filter(|_| c.r[5] == 0) {
        Some(ray) => {
            let out = c.r[3];
            set_vector(c, out, ray.at(MUZZLE));
        }
        None => orig_fn_803165c0(c),
    }
}

/// They fly to the end of the laser, near or far.
#[unsafe(no_mangle)]
pub fn hle_vr_star_bit_goal(c: &mut Cpu) {
    let this = c.r[3];
    orig_fn_80316fa0(c);
    if c.mem.r32(this + SHOOTER_PLAYER) == 0
        && let Some(ray) = ray()
    {
        let (end, _) = aim_end(c, &ray);
        set_vector(c, this + SHOOTER_GOAL, end);
    }
}

/// `StarPieceShooter::shoot`, with what may be in the shot's way seen from the controller instead
/// of the game's camera.
#[unsafe(no_mangle)]
pub fn hle_vr_star_bit_shoot(c: &mut Cpu) {
    let this = c.r[3];
    let Some(ray) = ray().filter(|_| c.mem.r32(this + SHOOTER_PLAYER) == 0) else {
        return orig_fn_80316b00(c);
    };
    let director = call(c, fn_80315680, 0);
    let piece = call(c, fn_80316540, director);
    if piece == 0 {
        c.r[3] = 0;
        return;
    }
    let locked = match c.mem.r32(this + SHOOTER_LOCKED) {
        0 => c.mem.r32(this + SHOOTER_WAS_LOCKED),
        sensor => sensor,
    };
    let from = ray.at(MUZZLE);
    let goal = vector(c, if locked != 0 { locked + SENSOR_POS } else { this + SHOOTER_GOAL });
    let way = sub(goal, from);
    let blocked = map_hit(c, from, way).filter(|&at| length(sub(at, from)) < length(way));
    with_stack(c, |c, room| {
        set_vector(c, room, blocked.unwrap_or(goal));
        set_vector(c, room + 16, from);
        c.f[1] = Ps::s(c.mem.rf32(this + SHOOTER_ARC) as f64);
        (c.r[5], c.r[6], c.r[7]) = (room + 16, this + SHOOTER_GRAVITY, 1);
        if blocked.is_none() && locked != 0 {
            c.r[4] = locked;
            call(c, fn_803133e0, piece);
        } else {
            c.r[4] = room;
            call(c, fn_80313460, piece);
        }
    });
    // Not so fast that a step is longer than what the sensors of a Star Bit and a small enemy
    // reach together: they are tested once a frame. And never slower than the game's.
    let step = length(sub(vector(c, piece + PIECE_TO), vector(c, piece + PIECE_FROM))) / SHOT_STEPS;
    let speed = library().map_or(1.0, |library| unsafe { (library.star_bit_speed)() });
    let rate = speed.min(100.0 / step).max(1.0);
    SHOTS.lock().unwrap_or_else(|e| e.into_inner()).insert(piece, (from, rate));
    debug::shot(piece, from, vector(c, piece + PIECE_TO), locked, rate);
    c.r[3] = 1;
}

/// Runs one step of a shot's state with the step counted `rate` times as fast. True while the
/// state goes on.
fn at_rate(c: &mut Cpu, piece: u32, rate: f32, state: fn(&mut Cpu)) -> bool {
    let at = c.mem.r32(piece + PIECE_SPINE) + SPINE_STEP;
    let step = c.mem.r32(at);
    let counted = (step as f32 * rate).ceil() as u32;
    c.mem.w32(at, counted);
    c.r[3] = piece;
    state(c);
    let goes_on = c.mem.r32(at) == counted;
    if goes_on {
        c.mem.w32(at, step);
    }
    goes_on
}

/// The shot's straight flight: 30 steps on the line, fewer at a higher speed. The level counts
/// once the Star Bit is past Mario on its own way; the game asks whether it's past him as its
/// camera sees them.
#[unsafe(no_mangle)]
pub fn hle_vr_star_bit_fly(c: &mut Cpu) {
    let piece = c.r[3];
    let Some(rate) = shot(c, piece) else { return orig_fn_80312ba0(c) };
    let spine = c.mem.r32(piece + PIECE_SPINE);
    let time = c.mem.r32(spine + SPINE_STEP) as f32 * rate;
    let at = vector(c, piece + PIECE_POS);
    let (from, to) = (vector(c, piece + PIECE_FROM), vector(c, piece + PIECE_TO));
    let way = sub(to, from);
    let player = call(c, fn_8004f140, 0);
    let mario = vector(c, player);
    let past = length(sub(at, from)) > 1500.0 || dot(way, sub(mario, from)) < dot(way, sub(at, from)) || time > 28.0;
    if past && time > 0.0 {
        call(c, fn_80034530, piece);
    }
    let goes_on = at_rate(c, piece, rate, |c| orig_fn_80312ba0(c));
    let falls = c.mem.r32(spine + SPINE_NEXT) == c.r[13].wrapping_sub(NERVE_THROW_FALL);
    if goes_on && !past {
        call(c, fn_80034540, piece);
    }
    // The state only knows whole steps.
    if goes_on || falls {
        let share = time / SHOT_STEPS;
        let mut next = along(from, way, share);
        let target = c.mem.r32(piece + PIECE_TARGET);
        if target != 0 {
            let place = vector(c, target + SENSOR_POS);
            next = along(next, sub(place, next), share.min(1.0));
        }
        set_vector(c, piece + PIECE_VELOCITY, sub(next, at));
        debug::flight(piece, time, length(sub(at, from)), length(sub(next, at)));
    }
}

/// And after it, the arc down: the same one in less time.
#[unsafe(no_mangle)]
pub fn hle_vr_star_bit_fall(c: &mut Cpu) {
    let piece = c.r[3];
    let Some(rate) = shot(c, piece) else { return orig_fn_80312fa0(c) };
    let before = vector(c, piece + PIECE_VELOCITY);
    if at_rate(c, piece, rate, |c| orig_fn_80312fa0(c)) {
        let down = vector(c, piece + PIECE_GRAVITY);
        set_vector(c, piece + PIECE_VELOCITY, along(before.map(|v| v * 0.97f32.powf(rate)), down, rate * rate));
    }
}

/// `StarPointerLayout` is not to be drawn while this is 0.
const LAYOUT_SHOWN: u32 = 111;

/// `GameSystemObjHolder::drawStarPointer`, called by `scene.rs`'s hook on it. The laser is the
/// pointer: without the game's flat cursor and the trail behind it, which the game leaves out by
/// itself when the first player's layout isn't shown.
pub fn draw(c: &mut Cpu, original: fn(&mut Cpu)) {
    let director = c.mem.r32(c.r[3] + 48);
    let layouts = if director == 0 { 0 } else { c.mem.r32(director + 8) };
    if library().is_none_or(|library| unsafe { (library.in_world)() } == 0) || layouts == 0 {
        return original(c);
    }
    let shown = c.mem.r8(layouts + LAYOUT_SHOWN);
    c.mem.w8(layouts + LAYOUT_SHOWN, 0);
    original(c);
    c.mem.w8(layouts + LAYOUT_SHOWN, shown);
}

/// `YoshiTargetMark`: its functions, its `LayoutManager`, and the place in the world it's over.
const MARK_FUNCTIONS: u32 = sb4_code::at(0x806f_a128);
const LAYOUT_MANAGER: u32 = 20;
const MARK_PLACE: u32 = 44;
/// `LayoutManager`: the layout, its view matrix while drawn (in its `DrawInfo`) and whether it's
/// drawn at all. In a layout, the outermost pane, and where that is.
const LAYOUT: u32 = 4;
const LAYOUT_DRAW_INFO: u32 = 12;
const LAYOUT_VIEW: u32 = 16;
const LAYOUT_OFF: u32 = 96;
const ROOT_PANE: u32 = 16;
const PANE_AT: u32 = 44;
/// `Layout::Draw(const DrawInfo&)` among its functions.
const LAYOUT_DRAW: u32 = 52;
/// `PORT_GX_MARK_HUD_BEGIN`, `_END`.
const HUD: (u32, u32) = (1, 2);

/// The marks over what Yoshi's tongue will catch, by their `LayoutManager`.
static MARKS: Mutex<BTreeMap<u32, u32>> = Mutex::new(BTreeMap::new());

#[unsafe(no_mangle)]
pub fn hle_vr_yoshi_mark(c: &mut Cpu) {
    let this = c.r[3];
    orig_fn_804ab4e0(c);
    if library().is_some() {
        MARKS.lock().unwrap_or_else(|e| e.into_inner()).insert(c.mem.r32(this + LAYOUT_MANAGER), this);
    }
}

/// The marks are 2D, where the game's camera sees the target: on the panel with the counters they
/// would be over nothing. In the diorama they're drawn at the target itself, turned to the
/// headset and as large as the game's camera would see them. (FaceShip 1.1 draws them in the
/// world too, by a mark its renderer knows: that they need it is its finding.)
#[unsafe(no_mangle)]
pub fn hle_vr_layout_draw(c: &mut Cpu) {
    let this = c.r[3];
    let mark = MARKS.lock().unwrap_or_else(|e| e.into_inner()).get(&this).copied();
    let Some(library) = library().filter(|library| unsafe { (library.diorama)() } != 0) else { return orig_fn_8047bbc0(c) };
    let Some(mark) = mark.filter(|&mark| c.mem.r32(mark) == MARK_FUNCTIONS && c.mem.r32(mark + LAYOUT_MANAGER) == this) else {
        return orig_fn_8047bbc0(c);
    };
    let (mut head, mut x, mut y) = ([0.0f32; 12], 0.0, 0.0);
    if c.mem.r8(this + LAYOUT_OFF) != 0 || unsafe { (library.cull_view)(head.as_mut_ptr(), &mut x, &mut y) } == 0 {
        return orig_fn_8047bbc0(c);
    }
    let place = vector(c, mark + MARK_PLACE);
    let layout = c.mem.r32(this + LAYOUT);
    let pane = vector(c, c.mem.r32(layout + ROOT_PANE) + PANE_AT);
    let view = call(c, fn_8001cd10, 0);
    let view: [[f32; 4]; 3] = [0, 1, 2].map(|r| [0, 1, 2, 3].map(|k| c.mem.rf32(view + 16 * r + 4 * k)));
    let depth = (dot([view[2][0], view[2][1], view[2][2]], place) + view[2][3]).abs();
    let projection = call(c, fn_8001cd70, 0);

    // One unit of the layout at the target's depth.
    c.f[1] = Ps::s(1.0);
    fn_80021640(c);
    let half_width = c.mem.rf32(c.r[2].wrapping_sub(32400)) * 0.5;
    let half_height = call(c, fn_8001c5f0, 0) as f32 * 0.5;
    let wide = depth / (c.mem.rf32(projection) * half_width);
    let high = depth / (c.mem.rf32(projection + 20) * half_height);
    let column = |i: usize| [head[i], head[4 + i], head[8 + i]];
    let (right, up, back) = (column(0).map(|v| -v * wide), column(1).map(|v| v * high), column(2).map(|v| -v));
    let corner = along(along(place, right, -pane[0]), up, -pane[1]);

    let room = this + LAYOUT_VIEW;
    let saved: [u32; 12] = std::array::from_fn(|i| c.mem.r32(room + 4 * i as u32));
    for (r, row) in view.iter().enumerate() {
        let turn = [row[0], row[1], row[2]];
        let line = [dot(turn, right), dot(turn, up), dot(turn, back), dot(turn, corner) + row[3]];
        for (k, v) in line.into_iter().enumerate() {
            c.mem.wf32(room + 16 * r as u32 + 4 * k as u32, v);
        }
    }
    unsafe { (library.marker)(HUD.1) };
    c.r[4] = 0;
    call(c, fn_805d04b0, projection);
    let functions = c.mem.r32(layout);
    (c.r[3], c.r[4]) = (layout, this + LAYOUT_DRAW_INFO);
    let draw = c.mem.r32(functions + LAYOUT_DRAW);
    c.call_indirect(draw);
    unsafe { (library.marker)(HUD.0) };
    for (i, word) in saved.into_iter().enumerate() {
        c.mem.w32(room + 4 * i as u32, word);
    }
    c.f[1] = Ps::s(1.0);
    fn_80021640(c);
    debug::mark(place, wide);
}

/// Development aid. `SB4_VR_POINTER_LOG=n`: every nth frame the ray, where it meets the level and
/// what the game asked about since then, each also as metres right, up and back from the headset,
/// for `MOCK_XR_AIM`. And everything pointed at, once it begins.
mod debug {
    use super::*;

    static EVERY: LazyLock<u32> = LazyLock::new(|| std::env::var("SB4_VR_POINTER_LOG").ok().and_then(|v| v.parse().ok()).unwrap_or(0));
    static FRAME: AtomicU32 = AtomicU32::new(0);
    static TARGETS: Mutex<BTreeMap<u32, (Vec3, f32, f32, bool)>> = Mutex::new(BTreeMap::new());

    /// Headset space, still in game units.
    fn from_head(at: Vec3) -> Vec3 {
        let (mut m, mut x, mut y) = ([0.0f32; 12], 0.0, 0.0);
        if library().is_none_or(|l| unsafe { (l.cull_view)(m.as_mut_ptr(), &mut x, &mut y) } == 0) {
            return [f32::NAN; 3];
        }
        let to = sub(at, [m[3], m[7], m[11]]);
        let column = |i: usize| dot([m[i], m[4 + i], m[8 + i]], to);
        [-column(0), column(1), -column(2)]
    }

    /// Right and down on the game's picture, -1 to 1.
    fn on_picture(c: &mut Cpu, at: Vec3) -> [f32; 2] {
        let size = [call(c, fn_80058560, 0), call(c, fn_8001c5f0, 0)].map(|size| size as f32);
        let screen = with_stack(c, |c, room| {
            set_vector(c, room + 16, at);
            c.r[4] = room + 16;
            call(c, fn_8001c600, room);
            vector(c, room)
        });
        [0, 1].map(|i| screen[i] / size[i] * 2.0 - 1.0)
    }

    pub fn on() -> bool {
        *EVERY != 0
    }

    pub fn update(c: &mut Cpu, ray: Option<&Ray>, hit: Option<Vec3>, reach: f32) {
        let frame = FRAME.fetch_add(1, Ordering::Relaxed);
        if *EVERY == 0 || !frame.is_multiple_of(*EVERY) {
            return;
        }
        let director = call(c, fn_8049af10, 0);
        let buttons = call(c, fn_8049b2d0, c.mem.r32(director + 24)) != 0;
        let star_bits = call(c, fn_80023960, 0);
        let player = call(c, fn_8004f0f0, 0);
        let player = vector(c, player);
        eprintln!(
            "[pointer] {frame}: Star Bits {star_bits}, Mario {player:.0?} ({:.0?}){}",
            from_head(player),
            if buttons { ", moves from button to button" } else { "" }
        );
        if let Some(ray) = ray {
            eprintln!("[pointer]   from {:.0?} ({:.0?}) way {:.3?} meets {hit:.0?}, laser {reach:.0}", ray.from, from_head(ray.from), ray.way);
        }
        for (this, (at, radius, off, pointing)) in std::mem::take(&mut *TARGETS.lock().unwrap()) {
            let seen = if ray.is_some() { format!("({:.0?}) radius {radius:.0}, ray passes {off:.0} off", from_head(at)) } else { format!("{:.3?} on the picture", on_picture(c, at)) };
            eprintln!("[pointer]   target {this:x} at {at:.0?} {seen}{}", if pointing { ", pointed at" } else { "" });
        }
    }

    pub fn target(this: u32, at: Vec3, radius: f32, off: f32, pointing: bool) {
        if *EVERY != 0 {
            TARGETS.lock().unwrap().insert(this, (at, radius, off, pointing));
        }
    }

    pub fn shot(piece: u32, from: Vec3, to: Vec3, locked: u32, rate: f32) {
        if on() {
            eprintln!("[pointer] {}: Star Bit {piece:x} from {from:.0?} to {to:.0?}, locked on {locked:x}, {rate:.2} times the speed", FRAME.load(Ordering::Relaxed));
        }
    }

    pub fn flight(piece: u32, time: f32, far: f32, step: f32) {
        if on() {
            eprintln!("[pointer] {}: Star Bit {piece:x} at step {time:.1} of 30, {far:.0} from its start, moves {step:.0}", FRAME.load(Ordering::Relaxed));
        }
    }

    pub fn plane(base: Vec3, normal: Vec3, at: Vec3) {
        let frame = FRAME.load(Ordering::Relaxed);
        if on() && frame.is_multiple_of(*EVERY) {
            eprintln!("[pointer] {frame}: on the plane through {base:.0?} facing {normal:.2?}: {at:.0?} ({:.0?})", from_head(at));
        }
    }

    pub fn mark(place: Vec3, size: f32) {
        let frame = FRAME.load(Ordering::Relaxed);
        if on() && frame.is_multiple_of(*EVERY) {
            eprintln!("[pointer] {frame}: Yoshi's mark at {place:.0?} ({:.0?}), {size:.2} a pixel", from_head(place));
        }
    }

    pub fn touch(what: u64) {
        if on() {
            eprintln!("[pointer] {}: touches {what:x}", FRAME.load(Ordering::Relaxed));
        }
    }
}
