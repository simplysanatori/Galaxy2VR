//! Walking follows the diorama, and the things that face the camera face the headset.
//!
//! GalaxyFrame changes `MarioModule.cpp`, `J3DMtxBuffer.cpp`, `J3DShapeMtx.cpp`, `JPABaseShape.cpp`
//! and `Overwrite.cpp` for this. Here it's done around the functions. Its change to `MarioMove2D.cpp`
//! isn't needed: that code is for round side-view areas, and this game has none.

use std::ffi::{CStr, c_int};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{LazyLock, Mutex};

use sb4_runtime::Cpu;

unsafe extern "Rust" {
    /// `SceneFunction::executeCalcViewAndEntryList()`: every model's matrices for this frame's view.
    safe fn orig_fn_80458160(c: &mut Cpu);
    /// `MarioActor`'s copy of the camera (this), and `MarioModule::getCamDirX`, `Y`, `Z` (this),
    /// which hand it to Mario's code.
    safe fn orig_fn_803c6330(c: &mut Cpu);
    safe fn orig_fn_803ef580(c: &mut Cpu);
    safe fn orig_fn_803ef590(c: &mut Cpu);
    safe fn orig_fn_803ef5a0(c: &mut Cpu);
    /// `J3DModel::calcBBoardMtx(this)`: the matrices of a model's joints that face the camera, if
    /// it has any. (It goes on into `J3DMtxBuffer::calcBBoardMtx`, 8052a760, with a jump.)
    safe fn orig_fn_8052b8b0(c: &mut Cpu);
    /// `J3DShapeMtxBBoardConcatView::load(this)`, `J3DShapeMtxYBBoardConcatView::load(this)`: the
    /// same for models whose matrices are made as they are drawn.
    safe fn orig_fn_8051d170(c: &mut Cpu);
    safe fn orig_fn_8051d2a0(c: &mut Cpu);
    /// `J3DFifoLoadPosMtxImm(matrix, slot)`, `J3DFifoLoadNrmMtxImm(3x4, slot)`,
    /// `J3DFifoLoadNrmMtxImm3x3(3x3, slot)`.
    safe fn orig_fn_805192b0(c: &mut Cpu);
    safe fn orig_fn_80519330(c: &mut Cpu);
    safe fn orig_fn_805193a0(c: &mut Cpu);
    /// `JPADrawBillboard(work, particle)`, `JPADrawRotBillboard`, `JPADrawYBillboard`,
    /// `JPADrawRotYBillboard`, `JPADrawDBillboard`.
    safe fn orig_fn_8053ed00(c: &mut Cpu);
    safe fn orig_fn_8053edf0(c: &mut Cpu);
    safe fn orig_fn_804c7500(c: &mut Cpu);
    safe fn orig_fn_804c7630(c: &mut Cpu);
    safe fn orig_fn_804c6300(c: &mut Cpu);
    /// `GXLoadPosMtxImm(matrix, slot)`.
    safe fn orig_fn_805d05b0(c: &mut Cpu);

    /// `MR::getCameraViewMtx()`: 3x4, world to view.
    safe fn fn_8001cd10(c: &mut Cpu);
    /// `J3DMtxBuffer::getDrawMtx(this, index)`: 3x4; `getNrmMtx(this, index)`: 3x3.
    safe fn fn_80384930(c: &mut Cpu);
    safe fn fn_8052a740(c: &mut Cpu);
}

/// What the library is told and asked (`vr/include/port/vr_compat.h`, `vr/xr/vr_game.cpp`).
struct Library {
    main_view: unsafe extern "C" fn(*const f32),
    move_axes: unsafe extern "C" fn(*mut f32, *mut f32, *mut f32) -> c_int,
    diorama: unsafe extern "C" fn() -> c_int,
    billboard_rot: unsafe extern "C" fn(*const f32, *const f32, *mut f32) -> c_int,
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
                main_view: get(c"port_vr_main_view")?,
                move_axes: get(c"port_vr_move_axes")?,
                diorama: get(c"port_vr_diorama")?,
                billboard_rot: get(c"port_vr_billboard_rot")?,
            })
        }
    });
    super::LIBRARY.get()?;
    FUNCTIONS.as_ref()
}

fn floats<const N: usize>(c: &Cpu, at: u32) -> [f32; N] {
    std::array::from_fn(|i| c.mem.rf32(at + 4 * i as u32))
}

fn write(c: &mut Cpu, at: u32, values: &[f32]) {
    for (i, &v) in values.iter().enumerate() {
        c.mem.wf32(at + 4 * i as u32, v);
    }
}

/// Billboards are turned from this frame's view: before the models' matrices are made.
#[unsafe(no_mangle)]
pub fn hle_vr_calc_view(c: &mut Cpu) {
    if let Some(library) = library() {
        fn_8001cd10(c);
        let view: [f32; 12] = floats(c, c.r[3]);
        unsafe { (library.main_view)(view.as_ptr()) };
    }
    orig_fn_80458160(c);
}

// --- Walking ---------------------------------------------------------------------------------
// In the diorama Mario's "screen" is the diorama: its right, up and away from the player stand in
// for the camera's wherever his code works from the screen. What reads the camera from his actor
// itself keeps it.

/// The three axes in memory the game is never told of and mods don't load into, kept for us.
/// (`SB4_VR_WALK_LOG` watches it.)
const AXES: u32 = sb4_hw::boot::VR_MEMORY.0;
/// They are the diorama's, and count.
static AXES_SET: AtomicBool = AtomicBool::new(false);

/// Every frame, before Mario's code asks for the axes.
#[unsafe(no_mangle)]
pub fn hle_vr_mario_camera(c: &mut Cpu) {
    let actor = c.r[3];
    orig_fn_803c6330(c);
    let Some(library) = library() else { return };
    let mut axes = [0.0f32; 9];
    let at = axes.as_mut_ptr();
    let set = unsafe { (library.move_axes)(at, at.add(3), at.add(6)) } != 0;
    debug::before_axes(c, actor, set, &axes);
    if set {
        write(c, AXES, &axes);
    }
    AXES_SET.store(set, Ordering::Relaxed);
}

fn axis(c: &mut Cpu, index: u32, camera: fn(&mut Cpu)) {
    if AXES_SET.load(Ordering::Relaxed) {
        c.r[3] = AXES + 12 * index;
    } else {
        camera(c);
    }
}

#[unsafe(no_mangle)]
pub fn hle_vr_mario_right(c: &mut Cpu) {
    axis(c, 0, |c| orig_fn_803ef580(c));
}

#[unsafe(no_mangle)]
pub fn hle_vr_mario_up(c: &mut Cpu) {
    axis(c, 1, |c| orig_fn_803ef590(c));
}

#[unsafe(no_mangle)]
pub fn hle_vr_mario_away(c: &mut Cpu) {
    axis(c, 2, |c| orig_fn_803ef5a0(c));
}

// --- Billboards ------------------------------------------------------------------------------
// The game has made them face its own camera, in that camera's view space. There they are turned
// round where they stand, to the headset's eye.

/// `j3dSys`, which begins with the view matrix models are drawn with.
const J3D_VIEW: u32 = sb4_code::at(0x8072_c240);
/// `J3DModel`: its data, in which 1 stands for joints that face the camera; and its matrices.
const MODEL_DATA: u32 = 4;
const DATA_BILLBOARDS: u32 = 14;
const MODEL_BUFFER: u32 = 132;
/// `J3DMtxBuffer`: its joint tree. In that, the number of draw matrices, for each whether it's of
/// several joints, else the number of its joint, and the joints. In a joint, its kind (upper half).
const BUFFER_TREE: u32 = 0;
const TREE_JOINTS: u32 = 24;
const TREE_MATRICES: u32 = 52;
const TREE_WEIGHTED: u32 = 56;
const TREE_JOINT_OF: u32 = 60;
const JOINT_KIND: u32 = 22;
/// The view matrix in a particle draw's `JPAEmitterWorkData`.
const WORK_VIEW: u32 = 388;

type Turn = [f32; 9];

/// The turn (3x3) from the game's camera to the eye, for the billboard whose matrix is at `matrix`.
/// `None` for what the main camera doesn't draw: the HUD's particles, the mirror.
fn turn_to_eye(c: &Cpu, library: &Library, view: u32, matrix: u32) -> Option<Turn> {
    let (view, matrix): ([f32; 12], [f32; 12]) = (floats(c, view), floats(c, matrix));
    let mut turn: Turn = [0.0; 9];
    (unsafe { (library.billboard_rot)(view.as_ptr(), matrix.as_ptr(), turn.as_mut_ptr()) } != 0).then_some(turn)
}

/// `turn` in front of the first three columns of `matrix`, which has `stride` numbers to a row.
fn turned<const N: usize>(turn: &Turn, matrix: [f32; N], stride: usize) -> [f32; N] {
    let mut out = matrix;
    for row in 0..3 {
        for column in 0..3 {
            out[row * stride + column] = (0..3).map(|k| turn[3 * row + k] * matrix[k * stride + column]).sum();
        }
    }
    out
}

/// The library, while the diorama is shown.
fn in_diorama() -> Option<&'static Library> {
    library().filter(|library| unsafe { (library.diorama)() } != 0)
}

#[unsafe(no_mangle)]
pub fn hle_vr_model_billboards(c: &mut Cpu) {
    let model = c.r[3];
    orig_fn_8052b8b0(c);
    let Some(library) = in_diorama() else { return };
    if c.mem.r16(c.mem.r32(model + MODEL_DATA) + DATA_BILLBOARDS) != 1 {
        return;
    }
    let buffer = c.mem.r32(model + MODEL_BUFFER);
    let tree = c.mem.r32(buffer + BUFFER_TREE);
    for i in 0..c.mem.r16(tree + TREE_MATRICES) as u32 {
        if c.mem.r8(c.mem.r32(tree + TREE_WEIGHTED) + i) != 0 {
            continue;
        }
        let joint = c.mem.r16(c.mem.r32(tree + TREE_JOINT_OF) + 2 * i) as u32;
        let joint = c.mem.r32(c.mem.r32(tree + TREE_JOINTS) + 4 * joint);
        // 1 faces the camera, 2 turns round its own upright axis only.
        if !matches!(c.mem.r8(joint + JOINT_KIND) >> 4, 1 | 2) {
            continue;
        }
        let mut at = |f: fn(&mut Cpu)| {
            (c.r[3], c.r[4]) = (buffer, i);
            f(c);
            c.r[3]
        };
        let (draw, normal) = (at(|c| fn_80384930(c)), at(|c| fn_8052a740(c)));
        if let Some(turn) = turn_to_eye(c, library, J3D_VIEW, draw) {
            debug::TURNED[0].fetch_add(1, Ordering::Relaxed);
            write(c, draw, &turned::<12>(&turn, floats(c, draw), 4));
            write(c, normal, &turned::<9>(&turn, floats(c, normal), 3));
        }
    }
}

/// A billboard's shape is loading its matrices; and the turn its position matrix had, for the
/// normals' matrix after it.
static SHAPE_LOADS: AtomicBool = AtomicBool::new(false);
static SHAPE_TURN: Mutex<Option<Turn>> = Mutex::new(None);

fn load_shape(c: &mut Cpu, load: fn(&mut Cpu)) {
    if in_diorama().is_none() {
        return load(c);
    }
    SHAPE_LOADS.store(true, Ordering::Relaxed);
    load(c);
    SHAPE_LOADS.store(false, Ordering::Relaxed);
    *SHAPE_TURN.lock().unwrap() = None;
}

#[unsafe(no_mangle)]
pub fn hle_vr_shape_billboard(c: &mut Cpu) {
    load_shape(c, |c| orig_fn_8051d170(c));
}

#[unsafe(no_mangle)]
pub fn hle_vr_shape_billboard_y(c: &mut Cpu) {
    load_shape(c, |c| orig_fn_8051d2a0(c));
}

/// Loads the matrix at r3 turned. It's put back after: the normals' matrix is made from it.
fn load_turned<const N: usize>(c: &mut Cpu, turn: &Turn, stride: usize, load: fn(&mut Cpu)) {
    let at = c.r[3];
    let matrix: [f32; N] = floats(c, at);
    write(c, at, &turned(turn, matrix, stride));
    load(c);
    write(c, at, &matrix);
}

#[unsafe(no_mangle)]
pub fn hle_vr_j3d_position(c: &mut Cpu) {
    if SHAPE_LOADS.load(Ordering::Relaxed)
        && let Some(library) = library()
        && let Some(turn) = turn_to_eye(c, library, J3D_VIEW, c.r[3])
    {
        debug::TURNED[1].fetch_add(1, Ordering::Relaxed);
        *SHAPE_TURN.lock().unwrap() = Some(turn);
        return load_turned::<12>(c, &turn, 4, |c| orig_fn_805192b0(c));
    }
    orig_fn_805192b0(c);
}

fn shape_turn() -> Option<Turn> {
    if SHAPE_LOADS.load(Ordering::Relaxed) { *SHAPE_TURN.lock().unwrap() } else { None }
}

#[unsafe(no_mangle)]
pub fn hle_vr_j3d_normal(c: &mut Cpu) {
    match shape_turn() {
        Some(turn) => load_turned::<12>(c, &turn, 4, |c| orig_fn_80519330(c)),
        None => orig_fn_80519330(c),
    }
}

#[unsafe(no_mangle)]
pub fn hle_vr_j3d_normal_3x3(c: &mut Cpu) {
    match shape_turn() {
        Some(turn) => load_turned::<9>(c, &turn, 3, |c| orig_fn_805193a0(c)),
        None => orig_fn_805193a0(c),
    }
}

/// The view matrix of the billboard particle that's being drawn, else 0.
static PARTICLE_VIEW: AtomicU32 = AtomicU32::new(0);

fn particle(c: &mut Cpu, draw: fn(&mut Cpu)) {
    if in_diorama().is_some() {
        PARTICLE_VIEW.store(c.r[3] + WORK_VIEW, Ordering::Relaxed);
    }
    draw(c);
    PARTICLE_VIEW.store(0, Ordering::Relaxed);
}

#[unsafe(no_mangle)]
pub fn hle_vr_particle(c: &mut Cpu) {
    particle(c, |c| orig_fn_8053ed00(c));
}

#[unsafe(no_mangle)]
pub fn hle_vr_particle_rot(c: &mut Cpu) {
    particle(c, |c| orig_fn_8053edf0(c));
}

#[unsafe(no_mangle)]
pub fn hle_vr_particle_y(c: &mut Cpu) {
    particle(c, |c| orig_fn_804c7500(c));
}

#[unsafe(no_mangle)]
pub fn hle_vr_particle_rot_y(c: &mut Cpu) {
    particle(c, |c| orig_fn_804c7630(c));
}

#[unsafe(no_mangle)]
pub fn hle_vr_particle_direction(c: &mut Cpu) {
    particle(c, |c| orig_fn_804c6300(c));
}

/// Called for everything the game draws: one look at the flag, and on.
/// The particle's matrix stays turned: its texture projection is worked out from it next.
#[unsafe(no_mangle)]
pub fn hle_vr_gx_position(c: &mut Cpu) {
    let view = PARTICLE_VIEW.load(Ordering::Relaxed);
    if view != 0
        && let Some(library) = library()
        && let Some(turn) = turn_to_eye(c, library, view, c.r[3])
    {
        debug::TURNED[2].fetch_add(1, Ordering::Relaxed);
        let matrix: [f32; 12] = floats(c, c.r[3]);
        write(c, c.r[3], &turned(&turn, matrix, 4));
    }
    orig_fn_805d05b0(c);
}

/// Development aid. `SB4_VR_WALK_LOG=n`: every nth frame the axes, the camera's own way, and where
/// Mario is; and at once when anything but us has written to [`AXES`]'s memory.
mod debug {
    use super::*;

    unsafe extern "Rust" {
        /// `MR::getPlayerPos()`, `MR::getPlayerGravity()`.
        safe fn fn_8004f0f0(c: &mut Cpu);
        safe fn fn_8004f320(c: &mut Cpu);
    }

    /// `MarioActor`: the camera's way as it copies it.
    const CAMERA_AWAY: u32 = 4152;
    /// Billboards turned since the last line: model joints, shapes, particles.
    pub static TURNED: [AtomicU32; 3] = [const { AtomicU32::new(0) }; 3];
    const UNUSED: std::ops::Range<u32> = AXES..sb4_hw::boot::VR_MEMORY.1;

    pub fn before_axes(c: &mut Cpu, actor: u32, set: bool, axes: &[f32; 9]) {
        static EVERY: LazyLock<u32> = LazyLock::new(|| std::env::var("SB4_VR_WALK_LOG").ok().and_then(|v| v.parse().ok()).unwrap_or(0));
        static FRAME: AtomicU32 = AtomicU32::new(0);
        /// What was there last; nothing, to begin with.
        static LAST: [AtomicU32; 16] = [const { AtomicU32::new(0) }; 16];
        if *EVERY == 0 {
            return;
        }
        let frame = FRAME.fetch_add(1, Ordering::Relaxed);
        for (at, last) in UNUSED.step_by(4).zip(&LAST) {
            let there = c.mem.r32(at);
            let was = last.swap(there, Ordering::Relaxed);
            if there != was {
                eprintln!("[vr] walk {frame}: somebody wrote {there:08x} to {at:08x}, it was {was:08x}");
            }
        }
        if set {
            for (last, v) in LAST.iter().zip(axes) {
                last.store(v.to_bits(), Ordering::Relaxed);
            }
        }
        if frame % *EVERY == 0 {
            fn_8004f0f0(c);
            let at: [f32; 3] = floats(c, c.r[3]);
            fn_8004f320(c);
            let gravity: [f32; 3] = floats(c, c.r[3]);
            let camera: [f32; 3] = floats(c, actor + CAMERA_AWAY);
            eprintln!(
                "[vr] walk {frame}: mario {at:.1?} gravity {gravity:.3?} camera away {camera:.3?} diorama {set} right {:.3?} up {:.3?} away {:.3?} turned {:?}",
                &axes[..3],
                &axes[3..6],
                &axes[6..],
                TURNED.each_ref().map(|n| n.swap(0, Ordering::Relaxed))
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_turn_goes_in_front_of_a_matrix_and_leaves_its_place_alone() {
        // A quarter turn round y: x becomes -z, z becomes x.
        let turn = [0.0, 0.0, 1.0, 0.0, 1.0, 0.0, -1.0, 0.0, 0.0];
        let matrix = [2.0, 0.0, 0.0, 10.0, 0.0, 3.0, 0.0, 20.0, 0.0, 0.0, 4.0, 30.0];
        assert_eq!(turned::<12>(&turn, matrix, 4), [0.0, 0.0, 4.0, 10.0, 0.0, 3.0, 0.0, 20.0, -2.0, 0.0, 0.0, 30.0]);
        assert_eq!(turned::<9>(&turn, [2.0, 0.0, 0.0, 0.0, 3.0, 0.0, 0.0, 0.0, 4.0], 3), [0.0, 0.0, 4.0, 0.0, 3.0, 0.0, -2.0, 0.0, 0.0]);
    }
}
