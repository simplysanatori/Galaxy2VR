//! The scene for the headset: the game's camera, and which draws are HUD, sky, player.
//!
//! What GalaxyFrame's `GameScene.cpp`, `SceneExecutor.cpp` and `GameSystem.cpp` do inside the
//! functions is done around whole functions here.

use std::ffi::{CStr, c_int, c_void};
use std::sync::{LazyLock, Mutex};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};

use sb4_runtime::Cpu;

use super::flights::{self, cutscene};

unsafe extern "Rust" {
    /// `GameScene::draw3D(this)`, `GameScene::draw2D(this)`.
    safe fn orig_fn_80452170(c: &mut Cpu);
    safe fn orig_fn_804524c0(c: &mut Cpu);
    /// `GameSystem::draw(this)`, and in it `GameSystemSceneController::drawScene(this)`.
    safe fn orig_fn_804b6ae0(c: &mut Cpu);
    safe fn orig_fn_804ba780(c: &mut Cpu);
    /// `GameSystemObjHolder::drawStarPointer(this)`: the pointer's 2D cursor.
    safe fn orig_fn_804b9060(c: &mut Cpu);
    /// `CategoryList::drawOpa(buffer)`, `drawXlu(buffer)`, `execute(draw type)`.
    safe fn orig_fn_80458f60(c: &mut Cpu);
    safe fn orig_fn_80458fa0(c: &mut Cpu);
    safe fn orig_fn_80458e30(c: &mut Cpu);
    /// The part of `MarioActor::draw` that draws his model.
    safe fn orig_fn_803c0390(c: &mut Cpu);
    /// In `LightFunction.cpp`: `loadLightDiffuse(GXColor, const TVec3f& pos, GXLightID)`.
    safe fn orig_fn_8025b100(c: &mut Cpu);
    /// `SceneFunction::executeDrawImageEffect()`.
    safe fn orig_fn_804587e0(c: &mut Cpu);

    /// `MR::getCameraViewMtx()`: 3x4, world to view.
    safe fn fn_8001cd10(c: &mut Cpu);
    /// `MR::getCameraWatchPos()`: inside the camera's pose ([`POSE_WATCH`]).
    safe fn fn_8001e7f0(c: &mut Cpu);
    /// `MR::getFovy()`, `MR::getAspect()`.
    safe fn fn_8001ce30(c: &mut Cpu);
    safe fn fn_8001cda0(c: &mut Cpu);
    /// `MR::isFirstPersonCamera()`, `MR::isEventCameraActive()`.
    safe fn fn_8001e540(c: &mut Cpu);
    safe fn fn_8001d390(c: &mut Cpu);
    /// `MR::isExistSceneObj(id)`, `MR::isExistMario()`.
    safe fn fn_8045a980(c: &mut Cpu);
    safe fn fn_80051240(c: &mut Cpu);
    /// `MR::getPlayerCenterPos()`, `MR::getPlayerGravity()`, `MR::isOnGroundPlayer()`.
    safe fn fn_8004f140(c: &mut Cpu);
    safe fn fn_8004f320(c: &mut Cpu);
    safe fn fn_8004efa0(c: &mut Cpu);
    /// `MR::isPlayerInRush()`: something carries him (a launch star, a pipe).
    safe fn fn_8004ff40(c: &mut Cpu);
    /// The scene's Mario actor.
    safe fn fn_803b7310(c: &mut Cpu);
    /// `MR::isDemoActive()`, `MR::getDemoDirector()`, `DemoDirector::getCurrentDemoName(this)`.
    safe fn fn_80020b80(c: &mut Cpu);
    safe fn fn_80138110(c: &mut Cpu);
    safe fn fn_80136230(c: &mut Cpu);
    /// `MR::isStageFileSelect()`, `isStageWorldMap()`, `isStageStoryBook()`, `isStageGlider()`.
    safe fn fn_80056830(c: &mut Cpu);
    safe fn fn_80056a30(c: &mut Cpu);
    safe fn fn_80056be0(c: &mut Cpu);
    safe fn fn_800570c0(c: &mut Cpu);
    /// `GameScene::isExecScenarioOpeningCamera(this)`, `isExecScenarioStarter(this)`.
    safe fn fn_80451b50(c: &mut Cpu);
    safe fn fn_80451b60(c: &mut Cpu);
    /// The controller of the pointer's modes.
    safe fn fn_8005bcb0(c: &mut Cpu);
    /// `MR::getFirstPolyOnLineToMap(TVec3* at, Triangle*, const TVec3& from, const TVec3& way)`.
    safe fn fn_80037e30(c: &mut Cpu);
}

/// What the library is told (`vr/include/port/vr_compat.h`, `vr/xr/vr_game.cpp`).
struct Library {
    marker: unsafe extern "C" fn(u32),
    camera: unsafe extern "C" fn(*const f32),
    cull_view: unsafe extern "C" fn(*mut f32, *mut f32, *mut f32) -> c_int,
    transit_host: unsafe extern "C" fn() -> *const c_void,
    transit_end: unsafe extern "C" fn(*const c_void),
    transit_on_screen: unsafe extern "C" fn() -> c_int,
    diorama_transitions: unsafe extern "C" fn() -> c_int,
    cutscene_diorama: unsafe extern "C" fn(c_int) -> c_int,
}

/// `None` without VR: the hooks then only call the original.
fn library() -> Option<&'static Library> {
    static FUNCTIONS: LazyLock<Option<Library>> = LazyLock::new(|| {
        // SAFETY: the types are those of the declarations.
        unsafe fn get<F: Copy>(name: &CStr) -> Option<F> {
            unsafe { super::function(name) }
        }
        unsafe {
            Some(Library {
                marker: get(c"port_gx_marker")?,
                camera: get(c"port_gx_camera")?,
                cull_view: get(c"port_vr_cull_view")?,
                transit_host: get(c"port_vr_transit_host")?,
                transit_end: get(c"port_vr_transit_end")?,
                transit_on_screen: get(c"port_vr_transit_shown_on_screen")?,
                diorama_transitions: get(c"port_vr_diorama_transitions")?,
                cutscene_diorama: get(c"port_vr_cutscene_diorama")?,
            })
        }
    });
    super::LIBRARY.get()?;
    FUNCTIONS.as_ref()
}

/// `PORT_GX_MARK_*`.
mod mark {
    pub const HUD: (u32, u32) = (1, 2);
    pub const SKY: (u32, u32) = (3, 4);
    pub const PLAYER: (u32, u32) = (5, 6);
    pub const SCENE_DEPTH: u32 = 7;
    pub const POINTER: (u32, u32) = (8, 9);
}

/// `PORT_GX_CAMERA_*`, and `kCameraTransit` (`vr_rig.h`).
mod flag {
    pub const DIORAMA: u32 = 1;
    pub const POINTER_UI: u32 = 2;
    pub const PLAYER: u32 = 4;
    pub const OCCLUDED: u32 = 8;
    pub const GROUNDED: u32 = 16;
    pub const CENTRE_PLAYER: u32 = 32;
    pub const TRANSIT: u32 = 64;
}

/// `MR::DrawBufferType`: skies are modelled around the camera; what Mario wears and carries.
const BUFFER_SKY: u32 = 2;
const BUFFER_PLAYER_DECORATION: u32 = 22;
/// `MR::DrawType`: the first thing `draw3D` draws, before it loads the camera's matrices.
const DRAW_BEFORE_CAMERA: u32 = 31;

/// `GameScene`: whether `draw3D` draws at all.
const SCENE_DRAWS_3D: u32 = 0x28;
/// The camera's pose from its watch point, which has a getter; the others have none here.
/// (`calcViewMtxFromPoseParam`, 80115720, and the pose's constructor, 80126f60.)
const POSE_WATCH: u32 = 12;
const POSE_WATCH_UP: u32 = 0;
const POSE_UP: u32 = 24;
const POSE_POS: u32 = 36;
/// `MarioActor`: the sensor that carries him, and in a sensor the actor it belongs to.
/// (`MarioAccess::isOnGround`, 803b4a70, reads both.)
const MARIO_RUSH_SENSOR: u32 = 0xe14;
const SENSOR_HOST: u32 = 0x24;
/// `StarPointerOnOffController`'s mode, and its modes for menus: up to "choose yes or no", and
/// the finger on the world maps.
const POINTER_MODE: u32 = 0xcc;
const POINTER_LAST_MENU: u32 = 8;
const POINTER_FINGER: u32 = 15;
/// `MR::isExistSceneObj` ids.
const OBJ_DEMO_DIRECTOR: u32 = 3;
const OBJ_STORY_BOOK_WARP: u32 = 0x89;

/// The `GameScene` whose `draw3D` runs, else 0.
static SCENE: AtomicU32 = AtomicU32::new(0);
/// `GameSystem::draw` has drawn the scene: the rest is 2D.
static AFTER_SCENE: AtomicBool = AtomicBool::new(false);

fn between(c: &mut Cpu, marks: (u32, u32), draw: fn(&mut Cpu)) {
    let Some(library) = library() else { return draw(c) };
    unsafe { (library.marker)(marks.0) };
    draw(c);
    unsafe { (library.marker)(marks.1) };
}

#[unsafe(no_mangle)]
pub fn hle_vr_draw_3d(c: &mut Cpu) {
    if library().is_some() && c.mem.r8(c.r[3] + SCENE_DRAWS_3D) != 0 {
        SCENE.store(c.r[3], Ordering::Relaxed);
    }
    orig_fn_80452170(c);
    SCENE.store(0, Ordering::Relaxed);
}

#[unsafe(no_mangle)]
pub fn hle_vr_draw_2d(c: &mut Cpu) {
    between(c, mark::HUD, |c| orig_fn_804524c0(c));
}

/// Everything drawn over the scene is 2D too: windows, the pointer, the system's wipe.
#[unsafe(no_mangle)]
pub fn hle_vr_system_draw(c: &mut Cpu) {
    flights::before_draw(c);
    orig_fn_804b6ae0(c);
    if let Some(library) = library()
        && AFTER_SCENE.swap(false, Ordering::Relaxed)
    {
        unsafe { (library.marker)(mark::HUD.1) };
    }
}

#[unsafe(no_mangle)]
pub fn hle_vr_draw_scene(c: &mut Cpu) {
    orig_fn_804ba780(c);
    if let Some(library) = library() {
        AFTER_SCENE.store(true, Ordering::Relaxed);
        unsafe { (library.marker)(mark::HUD.0) };
    }
}

#[unsafe(no_mangle)]
pub fn hle_vr_draw_pointer(c: &mut Cpu) {
    between(c, mark::POINTER, |c| super::pointer::draw(c, |c| orig_fn_804b9060(c)));
}

fn draw_buffer(c: &mut Cpu, group: debug::Group, draw: fn(&mut Cpu)) {
    let in_scene = SCENE.load(Ordering::Relaxed) != 0;
    let buffer = c.r[3];
    if library().is_some() && debug::left_out(group, buffer) {
        return;
    }
    match buffer {
        BUFFER_SKY if in_scene => between(c, mark::SKY, draw),
        BUFFER_PLAYER_DECORATION if in_scene => between(c, mark::PLAYER, draw),
        _ => draw(c),
    }
}

#[unsafe(no_mangle)]
pub fn hle_vr_draw_opa(c: &mut Cpu) {
    draw_buffer(c, debug::Group::Opa, |c| orig_fn_80458f60(c));
}

#[unsafe(no_mangle)]
pub fn hle_vr_draw_xlu(c: &mut Cpu) {
    draw_buffer(c, debug::Group::Xlu, |c| orig_fn_80458fa0(c));
}

#[unsafe(no_mangle)]
pub fn hle_vr_draw_execute(c: &mut Cpu) {
    let kind = c.r[3];
    let Some(library) = library() else { return orig_fn_80458e30(c) };
    if !debug::left_out(debug::Group::Execute, kind) {
        orig_fn_80458e30(c);
    }
    let scene = SCENE.load(Ordering::Relaxed);
    if scene != 0 && kind == DRAW_BEFORE_CAMERA {
        let camera = camera(c, library, scene);
        unsafe { (library.camera)(camera.as_ptr()) };
    }
}

#[unsafe(no_mangle)]
pub fn hle_vr_draw_mario(c: &mut Cpu) {
    if SCENE.load(Ordering::Relaxed) == 0 {
        return orig_fn_803c0390(c);
    }
    if !debug::left_out(debug::Group::Mario, 0) {
        between(c, mark::PLAYER, |c| orig_fn_803c0390(c));
    }
}

/// The scene's depth is complete; the image effects and a clear follow.
#[unsafe(no_mangle)]
pub fn hle_vr_draw_image_effect(c: &mut Cpu) {
    if let Some(library) = library() {
        unsafe { (library.marker)(mark::SCENE_DEPTH) };
        if debug::left_out(debug::Group::ImageEffect, 0) {
            return;
        }
    }
    orig_fn_804587e0(c);
}

/// `LightInfo`: colour, position, and whether the position is the camera's (view space).
const LIGHT_POSITION: u32 = 4;
const LIGHT_FOLLOWS_CAMERA: u32 = 16;
const LIGHT_SIZE: u32 = 20;
/// The rim light on the camera (`GX_LIGHT2`); nothing else uses it with `loadLightDiffuse`.
const LIGHT_RIM: u32 = 4;

/// In the diorama the lights on the game's camera are on the headset: lit from the game's camera,
/// a face seen from the front had the rim light across it. `position` is relative to the camera
/// (right, up, back); the answer is that place relative to the headset, in the game's view space.
fn on_headset(c: &mut Cpu, position: [f32; 3]) -> Option<[f32; 3]> {
    let head = head(library()?)?;
    if debug::left_out(debug::Group::Lights, 0) {
        return None;
    }
    let m = &head.matrix;
    let world: [f32; 3] = std::array::from_fn(|r| m[4 * r + 3] - m[4 * r] * position[0] + m[4 * r + 1] * position[1] - m[4 * r + 2] * position[2]);
    let view = call(c, fn_8001cd10, 0);
    Some([0, 1, 2].map(|r| {
        let row: [f32; 4] = [0, 1, 2, 3].map(|k| c.mem.rf32(view + 16 * r + 4 * k));
        row[0] * world[0] + row[1] * world[1] + row[2] * world[2] + row[3]
    }))
}

/// Calls `draw` with `size` bytes at `c.r[argument]` copied to the stack and the position in them
/// replaced.
fn with_position(c: &mut Cpu, argument: usize, size: u32, offset: u32, position: [f32; 3], draw: fn(&mut Cpu)) {
    let (from, copy) = (c.r[argument], c.r[1] - 48);
    for o in (0..size).step_by(4) {
        c.mem.w32(copy + o, c.mem.r32(from + o));
    }
    for (i, v) in position.into_iter().enumerate() {
        c.mem.wf32(copy + offset + 4 * i as u32, v);
    }
    let saved = c.r[1];
    c.r[argument] = copy;
    c.r[1] -= 64;
    draw(c);
    c.r[1] = saved;
}

/// `loadLightInfoDiffuse`: FaceShip hooks it too (`second_player.rs`), and calls this for the
/// game's own.
pub fn light_info(c: &mut Cpu, original: fn(&mut Cpu)) {
    let (info, id) = (c.r[3], c.r[4]);
    let place = if library().is_some() && c.mem.r8(info + LIGHT_FOLLOWS_CAMERA) != 0 {
        let position = vector(c, info + LIGHT_POSITION);
        on_headset(c, position)
    } else {
        None
    };
    (c.r[3], c.r[4]) = (info, id);
    match place {
        Some(position) => with_position(c, 3, LIGHT_SIZE, LIGHT_POSITION, position, original),
        None => original(c),
    }
}

#[unsafe(no_mangle)]
pub fn hle_vr_light(c: &mut Cpu) {
    let (color, at, id) = (c.r[3], c.r[4], c.r[5]);
    let place = if id == LIGHT_RIM { on_headset(c, [0.0; 3]) } else { None };
    (c.r[3], c.r[4], c.r[5]) = (color, at, id);
    match place {
        Some(position) => with_position(c, 4, 12, 0, position, |c| orig_fn_8025b100(c)),
        None => orig_fn_8025b100(c),
    }
}

fn call(c: &mut Cpu, f: fn(&mut Cpu), r3: u32) -> u32 {
    c.r[3] = r3;
    f(c);
    c.r[3]
}

fn is(c: &mut Cpu, f: fn(&mut Cpu)) -> bool {
    call(c, f, 0) != 0
}

fn vector(c: &Cpu, at: u32) -> [f32; 3] {
    [0, 4, 8].map(|o| c.mem.rf32(at + o))
}

fn distance(a: [f32; 3], b: [f32; 3]) -> f32 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f32>().sqrt()
}

/// The game's camera and what it shows (`GameScene::draw3D` in GalaxyFrame), as the 33 words of
/// `PORT_GX_CAMERA_WORDS`.
fn camera(c: &mut Cpu, library: &Library, scene: u32) -> [f32; 33] {
    let saved = c.r[1];
    // Room for the vectors handed to the game, under the caller's frame.
    c.r[1] -= 128;
    let (from, way) = (c.r[1] + 32, c.r[1] + 48);
    let mut words = [0.0; 33];

    let view = call(c, fn_8001cd10, 0);
    for (i, word) in words[..12].iter_mut().enumerate() {
        *word = c.mem.rf32(view + 4 * i as u32);
    }
    let pose = call(c, fn_8001e7f0, 0) - POSE_WATCH;
    let watch = vector(c, pose + POSE_WATCH);
    for (to, at) in [(12, POSE_POS), (15, POSE_WATCH), (18, POSE_UP), (21, POSE_WATCH_UP)] {
        words[to..to + 3].copy_from_slice(&vector(c, pose + at));
    }
    fn_8001ce30(c);
    words[24] = c.f[1].0 as f32;
    fn_8001cda0(c);
    words[26] = c.f[1].0 as f32;

    let mario = is(c, fn_80051240);
    let player = if mario {
        let at = call(c, fn_8004f140, 0);
        vector(c, at)
    } else {
        [0.0; 3]
    };

    // Something carries Mario along, and it has reported itself (`port_vr_transit_begin`, with
    // the actor's address in the game's memory as the host).
    let host = unsafe { (library.transit_host)() };
    let mut transit = false;
    if mario && !host.is_null() {
        if is(c, fn_8004ff40) {
            let actor = call(c, fn_803b7310, 0);
            let sensor = c.mem.r32(actor + MARIO_RUSH_SENSOR);
            transit = sensor != 0 && c.mem.r32(sensor + SENSOR_HOST) as usize == host as usize;
        } else {
            unsafe { (library.transit_end)(host) };
        }
    }
    // A galaxy's opening shots, and Mario's flight into it.
    let opening = call(c, fn_80451b50, scene) != 0;
    let arriving = opening || call(c, fn_80451b60, scene) != 0;
    // The camera shows something far from him: a door that opens elsewhere.
    static ELSEWHERE: AtomicBool = AtomicBool::new(false);
    if mario {
        let limit = if ELSEWHERE.load(Ordering::Relaxed) { 1500.0 } else { 2500.0 };
        let elsewhere = is(c, fn_8001d390) && distance(watch, player) > limit;
        ELSEWHERE.store(elsewhere, Ordering::Relaxed);
    }
    let elsewhere = ELSEWHERE.load(Ordering::Relaxed);
    let demo = call(c, fn_8045a980, OBJ_DEMO_DIRECTOR) != 0 && is(c, fn_80020b80);

    // The scene's name (Shift-JIS), which tells its kind.
    let mut name = Vec::new();
    if demo {
        let director = call(c, fn_80138110, 0);
        let at = call(c, fn_80136230, director);
        if at != 0 {
            name = (at..at + 64).map(|at| c.mem.r8(at)).take_while(|&b| b != 0).collect();
        }
    }
    let kind = flights::cutscene_kind(&name);
    // Whether the diorama keeps a scripted scene is the player's setting, by its kind.
    let (scripted, keep) = unsafe {
        if transit || arriving {
            (true, (library.diorama_transitions)() != 0 && !(transit && (library.transit_on_screen)() != 0))
        } else if demo {
            (true, (library.cutscene_diorama)(kind) != 0)
        } else if elsewhere {
            (true, (library.cutscene_diorama)(cutscene::EVENT_CAMERA) != 0)
        } else {
            (false, true)
        }
    };
    let controller = call(c, fn_8005bcb0, 0);
    let pointer = c.mem.r32(controller + POINTER_MODE);
    // What stays on the screen.
    let flat = if !mario {
        Some("no Mario")
    } else if is(c, fn_80056830) {
        Some("file select")
    } else if is(c, fn_80056a30) || pointer == POINTER_FINGER {
        Some("world map")
    } else if is(c, fn_80056be0) || call(c, fn_8045a980, OBJ_STORY_BOOK_WARP) != 0 {
        Some("storybook")
    } else if is(c, fn_800570c0) {
        Some("glider")
    } else if is(c, fn_8001e540) {
        Some("first person")
    } else if !keep {
        Some("scripted scene")
    } else {
        None
    };

    let mut flags = 0;
    if flat.is_none() {
        flags |= flag::DIORAMA;
        if scripted {
            flags |= flag::TRANSIT;
        }
    }
    if pointer <= POINTER_LAST_MENU || pointer == POINTER_FINGER {
        flags |= flag::POINTER_UI;
    }
    if mario {
        words[27..30].copy_from_slice(&player);
        let gravity = call(c, fn_8004f320, 0);
        words[30..33].copy_from_slice(&flights::mario_up(vector(c, gravity).map(|v| -v)));
        flags |= flag::PLAYER;
        if is(c, fn_8004efa0) {
            flags |= flag::GROUNDED;
        }
        if !elsewhere && !opening {
            flags |= flag::CENTRE_PLAYER;
        }
        // Level geometry between the headset and Mario is cut away. The line stops short of his
        // centre, so that the ground he stands on doesn't count.
        if let Some(head) = head(library) {
            let eye = head.position();
            let far = distance(player, eye);
            if far > 150.0 {
                for i in 0..3 {
                    c.mem.wf32(from + 4 * i as u32, eye[i]);
                    c.mem.wf32(way + 4 * i as u32, (player[i] - eye[i]) * (far - 100.0) / far);
                }
                (c.r[4], c.r[5], c.r[6]) = (0, from, way);
                if call(c, fn_80037e30, 0) != 0 {
                    flags |= flag::OCCLUDED;
                }
            }
        }
    }
    // The rig takes this as the up of a flight or a scene. The pose's own isn't the picture's: in
    // Mario's flight into a galaxy it turns with him, and in Cosmic Cove it's in another frame.
    if flags & flag::TRANSIT != 0 {
        words.copy_within(4..7, 21);
    }
    words[25] = f32::from_bits(flags);

    static LAST: AtomicU32 = AtomicU32::new(u32::MAX);
    let hints = flags & (flag::DIORAMA | flag::POINTER_UI | flag::TRANSIT) | (demo as u32) << 8 | pointer << 16;
    if LAST.swap(hints, Ordering::Relaxed) != hints {
        eprintln!(
            "[vr] frame {}: {}, pointer mode {pointer}{}{}{}{}",
            debug::frame_number(),
            flat.map_or("diorama".into(), |why| format!("screen ({why})")),
            if demo { format!(", cutscene {} of kind {kind}", name.iter().map(|b| format!("{b:02x}")).collect::<String>()) } else { String::new() },
            if arriving { ", arriving" } else { "" },
            if transit { ", carried" } else { "" },
            if elsewhere { ", camera elsewhere" } else { "" },
        );
    }
    debug::log_camera(&words, flags);
    if debug::DUMP.is_some() {
        debug::dump_camera(c, library, &words);
    }
    c.r[1] = saved;
    words
}

/// The headset in the game's world: columns left, up, forward and position, and the tangents of
/// half its field of view.
struct Head {
    matrix: [f32; 12],
    tangent: [f32; 2],
}

impl Head {
    fn position(&self) -> [f32; 3] {
        [self.matrix[3], self.matrix[7], self.matrix[11]]
    }
}

/// `None` while the diorama isn't shown.
fn head(library: &Library) -> Option<Head> {
    let mut head = Head { matrix: [0.0; 12], tangent: [0.0; 2] };
    let [x, y] = &mut head.tangent;
    (unsafe { (library.cull_view)(head.matrix.as_mut_ptr(), x, y) } != 0).then_some(head)
}

/// The nearest thing the diorama may show, in game units (GalaxyFrame's; the game has 500).
const CULL_NEAR: f32 = 20.0;

/// `ClippingJudge::calcViewingVolume`, after the game has filled the six planes at `planes` from
/// its own camera: in the diorama what the headset sees counts, up to the same distance `far`.
pub fn cull(c: &mut Cpu, planes: u32, far: f32) {
    let Some(library) = library() else { return };
    debug::check_planes(c, planes, far);
    if debug::left_out(debug::Group::Culling, 0) {
        return;
    }
    if let Some(head) = head(library) {
        for (i, plane) in view_planes(&head.matrix, head.tangent, CULL_NEAR, far).iter().enumerate() {
            for (k, &v) in plane.iter().enumerate() {
                c.mem.wf32(planes + 16 * i as u32 + 4 * k as u32, v);
            }
        }
    }
}

/// The planes in the game's order: +left's opposite, +left, bottom, top, near, far; for each the
/// way in and how far along it the plane is. `matrix` has the columns of [`Head::matrix`].
fn view_planes(matrix: &[f32; 12], tangent: [f32; 2], near: f32, far: f32) -> [[f32; 4]; 6] {
    let column = |i: usize| [matrix[i], matrix[4 + i], matrix[8 + i]];
    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let (left, up, forward, position) = (column(0), column(1), column(2), column(3));
    let side = |axis: [f32; 3], sign: f32, tangent: f32| {
        let scale = 1.0 / (1.0 + tangent * tangent).sqrt();
        let way = [0, 1, 2].map(|i| (forward[i] * tangent + axis[i] * sign) * scale);
        [way[0], way[1], way[2], dot(way, position)]
    };
    let along = dot(forward, position);
    [
        side(left, 1.0, tangent[0]),
        side(left, -1.0, tangent[0]),
        side(up, 1.0, tangent[1]),
        side(up, -1.0, tangent[1]),
        [forward[0], forward[1], forward[2], along + near],
        [-forward[0], -forward[1], -forward[2], -along - far],
    ]
}

/// For test runs: how straight the headset looks at `place` (1: at it, -1: away from it). `None`
/// on the giant screen.
pub fn looks_at(place: [f32; 3]) -> Option<f32> {
    let head = head(library()?)?;
    let m = &head.matrix;
    let to = [0, 1, 2].map(|i| place[i] - m[4 * i + 3]);
    let length = (to[0] * to[0] + to[1] * to[1] + to[2] * to[2]).sqrt();
    Some((0..3).map(|i| m[4 * i + 2] * to[i]).sum::<f32>() / length.max(1.0))
}

/// For test runs: the flags of the last camera record.
pub fn last_flags() -> u32 {
    debug::FLAGS.load(Ordering::Relaxed)
}

/// For test runs: from now on this group isn't drawn (`SB4_VR_LEAVE_OUT` has the names).
pub fn leave_out(group: &str) {
    *debug::NOW.lock().unwrap() = debug::group(group);
}

/// After every frame of the main loop.
pub fn frame() {
    debug::FRAME.fetch_add(1, Ordering::Relaxed);
}

/// Development aids.
/// - `SB4_VR_LEAVE_OUT="opa:2@5000-5100 mario@5200-5300"`: that group isn't drawn in those frames
///   of the main loop. Groups: `opa:N`, `xlu:N`, `exec:N`, `mario`, `effect`;
///   `cull` and `lights` go by the game's camera again.
/// - `SB4_VR_CAMERA_LOG=n`: the camera record, every nth frame, and how far [`view_planes`] is
///   from the game's own planes when it's given the game's camera.
/// - `SB4_VR_CAMERA_DUMP=file`: the record of every frame, for `vr/tools/rig_replay.cpp`.
mod debug {
    use super::*;

    pub static FRAME: AtomicU64 = AtomicU64::new(0);
    pub static FLAGS: AtomicU32 = AtomicU32::new(0);
    /// The group a test run leaves out now (`tour.rs`).
    pub static NOW: Mutex<Option<(Group, u32)>> = Mutex::new(None);

    #[derive(Clone, Copy, PartialEq, Debug)]
    pub enum Group {
        Opa,
        Xlu,
        Execute,
        Mario,
        ImageEffect,
        Culling,
        Lights,
    }

    pub fn frame_number() -> u64 {
        FRAME.load(Ordering::Relaxed)
    }

    fn parse(text: &str) -> Option<(Group, u32, u64, u64)> {
        let (what, frames) = text.split_once('@')?;
        let (from, to) = frames.split_once('-')?;
        let (group, number) = group(what)?;
        Some((group, number, from.parse().ok()?, to.parse().ok()?))
    }

    pub fn group(what: &str) -> Option<(Group, u32)> {
        let (group, number) = what.split_once(':').unwrap_or((what, "0"));
        let group = match group {
            "opa" => Group::Opa,
            "xlu" => Group::Xlu,
            "exec" => Group::Execute,
            "mario" => Group::Mario,
            "effect" => Group::ImageEffect,
            "cull" => Group::Culling,
            "lights" => Group::Lights,
            _ => return None,
        };
        Some((group, number.parse().ok()?))
    }

    pub fn left_out(group: Group, number: u32) -> bool {
        static LIST: LazyLock<Vec<(Group, u32, u64, u64)>> = LazyLock::new(|| {
            let text = std::env::var("SB4_VR_LEAVE_OUT").unwrap_or_default();
            text.split_whitespace()
                .filter_map(|part| parse(part).or_else(|| (eprintln!("[vr] SB4_VR_LEAVE_OUT: can't read {part}"), None).1))
                .collect()
        });
        if NOW.lock().unwrap().is_some_and(|now| now == (group, number)) {
            return true;
        }
        !LIST.is_empty() && LIST.iter().any(|&(g, n, from, to)| g == group && n == number && (from..to).contains(&frame_number()))
    }

    fn logs_camera() -> bool {
        static EVERY: LazyLock<u64> = LazyLock::new(|| std::env::var("SB4_VR_CAMERA_LOG").ok().and_then(|v| v.parse().ok()).unwrap_or(0));
        *EVERY != 0 && frame_number() % *EVERY == 0
    }

    pub fn check_planes(c: &mut Cpu, planes: u32, far: f32) {
        if !logs_camera() {
            return;
        }
        let game = [0, 1, 2, 3, 4, 5].map(|p| [0, 1, 2, 3].map(|k| c.mem.rf32(planes + 16 * p + 4 * k)));
        let view = call(c, fn_8001cd10, 0);
        let v: [f32; 12] = std::array::from_fn(|i| c.mem.rf32(view + 4 * i as u32));
        // World from view, with x and z turned round (left, forward).
        let mut matrix = [0.0; 12];
        for i in 0..3 {
            (matrix[4 * i], matrix[4 * i + 1], matrix[4 * i + 2]) = (-v[i], v[4 + i], -v[8 + i]);
            matrix[4 * i + 3] = -(v[i] * v[3] + v[4 + i] * v[7] + v[8 + i] * v[11]);
        }
        fn_8001ce30(c);
        let tan = (c.f[1].0 as f32 * std::f32::consts::PI / 360.0).tan();
        fn_8001cda0(c);
        let aspect = c.f[1].0 as f32;
        let ours = view_planes(&matrix, [tan * aspect, tan], 500.0, far);
        let most = |k: std::ops::Range<usize>| (0..6).flat_map(|p| k.clone().map(move |k| (p, k))).map(|(p, k)| (game[p][k] - ours[p][k]).abs()).fold(0.0, f32::max);
        eprintln!("[vr] culling planes at frame {}, far {far}: ways differ by {:.5}, distances by {:.2}", frame_number(), most(0..3), most(3..4));
    }

    pub static DUMP: LazyLock<Option<std::fs::File>> =
        LazyLock::new(|| std::fs::File::create(std::env::var_os("SB4_VR_CAMERA_DUMP")?).ok());

    /// The frame's number, the 33 words, where the headset is, and the first level polygon from
    /// there to Mario and from him to there (a polygon only counts from its front): how far along
    /// it is, 2 for none, -1 without the diorama.
    pub fn dump_camera(c: &mut Cpu, library: &Library, words: &[f32; 33]) {
        let (at, from, way) = (c.r[1] + 64, c.r[1] + 32, c.r[1] + 48);
        let player = [words[27], words[28], words[29]];
        let (mut eye, mut hits) = ([0.0; 3], [-1.0; 2]);
        if let Some(head) = head(library)
            && f32::to_bits(words[25]) & flag::PLAYER != 0
        {
            eye = head.position();
            for (hit, (a, b)) in hits.iter_mut().zip([(eye, player), (player, eye)]) {
                for i in 0..3 {
                    c.mem.wf32(from + 4 * i as u32, a[i]);
                    c.mem.wf32(way + 4 * i as u32, b[i] - a[i]);
                }
                (c.r[4], c.r[5], c.r[6]) = (0, from, way);
                *hit = if call(c, fn_80037e30, at) != 0 { distance(vector(c, at), a) / distance(a, b).max(1.0) } else { 2.0 };
            }
        }
        let record: Vec<u8> = std::iter::once((frame_number() as u32).to_le_bytes())
            .chain(words.iter().chain(&eye).chain(&hits).map(|v| v.to_le_bytes()))
            .flatten()
            .collect();
        if let Some(mut file) = DUMP.as_ref() {
            let _ = std::io::Write::write_all(&mut file, &record);
        }
    }

    pub fn log_camera(words: &[f32; 33], flags: u32) {
        FLAGS.store(flags, Ordering::Relaxed);
        if !logs_camera() {
            return;
        }
        eprintln!(
            "[vr] camera at frame {}: pos {:.0?} watch {:.0?} up {:.2?} watch up {:.2?} view up {:.2?} fovy {:.1} aspect {:.3} flags {flags:#x} mario {:.1?} up {:.2?}",
            frame_number(),
            &words[12..15],
            &words[15..18],
            &words[18..21],
            &words[21..24],
            &words[4..7],
            words[24],
            words[26],
            &words[27..30],
            &words[30..33],
        );
    }
}
