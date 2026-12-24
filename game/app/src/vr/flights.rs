//! Wipes, cinema bars, depth of field, launch stars, pipes and cutscene kinds.
//!
//! What GalaxyFrame does in `Screen/WipeRing.cpp`, `WipeFade.cpp`, `LogoFader.cpp`,
//! `CinemaFrame.cpp`, `GalaxyCometScreenFilter.cpp` and `DepthOfFieldBlur.cpp`, in its launch
//! stars, pipes and cannons, and in the word lists of `GameScene.cpp`. In the diorama the library
//! darkens the whole view for a wipe; the game's own would only cover the panel its 2D is on.

use std::collections::BTreeMap;
use std::ffi::{CStr, c_int, c_void};
use std::sync::{LazyLock, Mutex};

use sb4_runtime::Cpu;

unsafe extern "Rust" {
    /// `LayoutActor::draw(this)`. The bars, the wipes made of layouts, the comet's filter and the
    /// pause menu have no `draw` of their own: the object's table tells them apart.
    safe fn orig_fn_8047a370(c: &mut Cpu);
    /// `WipeFade::draw(this)`, `LogoFader::draw(this)`.
    safe fn orig_fn_804a6550(c: &mut Cpu);
    safe fn orig_fn_804800a0(c: &mut Cpu);
    /// `SystemWipeHolder::drawGameScreenCapture(this)`: a still of the last scene.
    safe fn orig_fn_804a3560(c: &mut Cpu);
    /// `DepthOfFieldBlur::draw(this)`, `PauseBlur::draw(this)`.
    safe fn orig_fn_8046ac10(c: &mut Cpu);
    safe fn orig_fn_80486830(c: &mut Cpu);
    /// `ModelWipeScene`: starts one of its three models `(this, model)`.
    safe fn orig_fn_80454610(c: &mut Cpu);
    /// `SpinDriver` (sling star): `exeShootStart`, `tryEndShoot`, `cancelBind`.
    safe fn orig_fn_8030c940(c: &mut Cpu);
    safe fn orig_fn_8030c3c0(c: &mut Cpu);
    safe fn orig_fn_8030d060(c: &mut Cpu);
    /// `SuperSpinDriver` (launch star): `exeShootStart`, `endBind`, `cancelBind`.
    safe fn orig_fn_8031fd10(c: &mut Cpu);
    safe fn orig_fn_803203d0(c: &mut Cpu);
    safe fn orig_fn_80320380(c: &mut Cpu);
    /// `EarthenPipe`: `exeReady`, `launchPlayer`.
    safe fn orig_fn_80297440(c: &mut Cpu);
    safe fn orig_fn_80297eb0(c: &mut Cpu);
    /// `MarioLauncher` (cannon): `doAim`, `doEject`, `doReject`, `doLanding(this, message)`.
    safe fn orig_fn_802ced30(c: &mut Cpu);
    safe fn orig_fn_802cef80(c: &mut Cpu);
    safe fn orig_fn_802cee60(c: &mut Cpu);
    safe fn orig_fn_802cf3d0(c: &mut Cpu);

    /// `LayoutActor::isNerve(this, nerve)`, `MR::isDead(layout actor)`.
    safe fn fn_8047a430(c: &mut Cpu);
    safe fn fn_800308a0(c: &mut Cpu);
    /// `MR::getAnimCtrl(layout actor, 0)`, `MR::getPane(layout actor, name)`.
    safe fn fn_80030040(c: &mut Cpu);
    safe fn fn_80030b10(c: &mut Cpu);
    /// `WipeRing::isClose`, `isWipeOut`, `calcRadius`, `calcMaxRadius` (all `(this)`).
    safe fn fn_804a8150(c: &mut Cpu);
    safe fn fn_804a8170(c: &mut Cpu);
    safe fn fn_804a8460(c: &mut Cpu);
    safe fn fn_804a85e0(c: &mut Cpu);
    /// `MR::isFirstStep(actor)`.
    safe fn fn_80032b20(c: &mut Cpu);
    /// `GameSequenceFunction::isActiveSaveDataHandleSequence()`,
    /// `GameSystemErrorWatcher::isWarning(this)`.
    safe fn fn_804d6070(c: &mut Cpu);
    safe fn fn_804b75c0(c: &mut Cpu);
}

/// What the library is told (`vr/xr/vr_game.cpp`).
struct Library {
    diorama: unsafe extern "C" fn() -> c_int,
    wipe: unsafe extern "C" fn(c_int, f32, u32),
    system_window: unsafe extern "C" fn(c_int),
    transit_begin: unsafe extern "C" fn(*const c_void),
    transit_end: unsafe extern "C" fn(*const c_void),
    transit_on_screen: unsafe extern "C" fn(c_int),
}

/// `None` without VR: the hooks then only call the original.
fn library() -> Option<&'static Library> {
    static FUNCTIONS: LazyLock<Option<Library>> = LazyLock::new(|| {
        // SAFETY: the types are those of the definitions.
        unsafe fn get<F: Copy>(name: &CStr) -> Option<F> {
            unsafe { super::function(name) }
        }
        unsafe {
            Some(Library {
                diorama: get(c"port_vr_diorama")?,
                wipe: get(c"port_vr_wipe")?,
                system_window: get(c"port_vr_system_window")?,
                transit_begin: get(c"port_vr_transit_begin")?,
                transit_end: get(c"port_vr_transit_end")?,
                transit_on_screen: get(c"port_vr_transit_on_screen")?,
            })
        }
    });
    super::LIBRARY.get()?;
    FUNCTIONS.as_ref()
}

/// The diorama is on show.
fn diorama() -> bool {
    library().is_some_and(|library| unsafe { (library.diorama)() } != 0)
}

/// Function tables.
mod table {
    use sb4_code::at;

    pub const CINEMA_FRAME: u32 = at(0x806f_1ec0);
    pub const COMET_FILTER: u32 = at(0x806f_37e8);
    pub const PAUSE_MENU: u32 = at(0x806f_6020);
    pub const WIPE_KOOPA: u32 = at(0x806f_9934);
    pub const WIPE_MARIO: u32 = at(0x806f_99dc);
    pub const WIPE_RING: u32 = at(0x806f_9a94);
}

/// Nerves (the game compares their addresses).
mod nerve {
    use sb4_code::at;

    pub const BARS_BLANK: u32 = at(0x807d_5458);
    pub const BARS_CLOSING: u32 = at(0x807d_5460);
    pub const BARS_OPENING: u32 = at(0x807d_5464);
    pub const KOOPA_CLOSING: u32 = at(0x807d_5aa4);
    pub const KOOPA_CLOSED: u32 = at(0x807d_5aa8);
    pub const MARIO_CLOSING: u32 = at(0x807d_5ab4);
    pub const MARIO_CLOSED: u32 = at(0x807d_5ab8);
    pub const MARIO_OPENING: u32 = at(0x807d_5abc);
}

/// `J3DFrameCtrl`: the last frame (16 bits) and the current one.
const ANIM_END: u32 = 8;
const ANIM_FRAME: u32 = 16;
/// `WipeRing`: the ring follows Mario (`updatePlayerPos` asks both).
const RING_ON_MARIO: [u32; 2] = [64, 65];
/// `WipeFade`: whether it opens, its length and step in frames, its colour.
const FADE_OPENS: u32 = 44;
const FADE_LENGTH: u32 = 48;
const FADE_STEP: u32 = 52;
const FADE_COLOR: u32 = 56;
/// `LogoFader`: how black it is.
const LOGO_RATE: u32 = 52;
/// `PauseBlur`: the tile of the still to make (past the last: it's drawn), how many there are, and
/// whether it's on.
const PAUSE_TILE: u32 = 0x20;
const PAUSE_TILES: u32 = 0x2c;
const PAUSE_ACTIVE: u32 = 0x34;
/// `nw4r::lyt::Pane`: the byte with "is drawn".
const PANE_FLAGS: u32 = 0xbb;
const PANE_VISIBLE: u8 = 1;
/// `SpinDriver`, `SuperSpinDriver`: the actor it carries.
const DRIVER_CARRIES: u32 = 144;
/// `GameSystem`: its error watcher.
const ERROR_WATCHER: u32 = 20;

/// `port_vr_wipe`'s kinds.
const WHOLE_VIEW: c_int = 0;
const RING_MARIO: c_int = 1;
const RING_MIDDLE: c_int = 2;

fn call(c: &mut Cpu, f: fn(&mut Cpu), r3: u32) -> u32 {
    c.r[3] = r3;
    f(c);
    c.r[3]
}

fn is(c: &mut Cpu, layout: u32, nerve: u32) -> bool {
    c.r[4] = nerve;
    call(c, fn_8047a430, layout) != 0
}

fn is_dead(c: &mut Cpu, layout: u32) -> bool {
    call(c, fn_800308a0, layout) != 0
}

/// How far a layout's animation is, 0 to 1.
fn animated(c: &mut Cpu, layout: u32) -> f32 {
    c.r[4] = 0;
    let control = call(c, fn_80030040, layout);
    let end = c.mem.r16(control + ANIM_END) as i16;
    if end > 0 { (c.mem.rf32(control + ANIM_FRAME) / f32::from(end)).clamp(0.0, 1.0) } else { 1.0 }
}

/// Hands a wipe to the library, and logs when it moves, is closed and is open.
fn wipe(library: &Library, name: &'static str, kind: c_int, closed: f32, rgb: u32) {
    unsafe { (library.wipe)(kind, closed, rgb) };
    static SHOWN: Mutex<BTreeMap<&str, usize>> = Mutex::new(BTreeMap::new());
    let state = if closed <= 0.0 {
        0
    } else if closed < 1.0 {
        1
    } else {
        2
    };
    let last = SHOWN.lock().unwrap_or_else(|e| e.into_inner()).insert(name, state).unwrap_or(0);
    if last != state {
        let place = if diorama() { "diorama" } else { "screen" };
        eprintln!("[vr] wipe {name}: {} (kind {kind}, {closed:.2}, colour {rgb:06x}, {place})", ["open", "moving", "closed"][state]);
    }
}

/// Logs what isn't drawn in the diorama, once each.
fn left_out(what: &'static str) {
    static SAID: Mutex<Vec<&str>> = Mutex::new(Vec::new());
    let mut said = SAID.lock().unwrap_or_else(|e| e.into_inner());
    if !said.contains(&what) {
        said.push(what);
        eprintln!("[vr] left out of the diorama: {what}");
    }
}

/// In place of `LayoutActor::draw(this)`; `false`: not one of ours, it's to draw as usual. The hook
/// is `vr_pointer.rs`'s. (FaceShip leaves the bars out of its own views all round by their panes,
/// `widescreen.rs`; here they also close to black.)
pub fn draws_layout(c: &mut Cpu) -> bool {
    use table::*;
    let this = c.r[3];
    let class = c.mem.r32(this);
    if ![CINEMA_FRAME, COMET_FILTER, PAUSE_MENU, WIPE_KOOPA, WIPE_MARIO, WIPE_RING].contains(&class) {
        return false;
    }
    let Some(library) = library() else { return false };
    let diorama = diorama();
    // Whether the game's own is drawn too.
    let mut own = !diorama;
    match class {
        // No bars, in the diorama or on the screen: only the black they close to.
        CINEMA_FRAME => {
            let black = bars_black(c, this);
            if black > 0.0 && diorama {
                wipe(library, "cinema bars", WHOLE_VIEW, black, 0);
            }
            own &= black > 0.0;
        }
        COMET_FILTER if diorama => left_out("the comet's filter"),
        PAUSE_MENU if diorama => without_pane(c, this, b"BG\0"),
        WIPE_RING if !is_dead(c, this) => {
            let on_mario = RING_ON_MARIO.iter().any(|&o| c.mem.r8(this + o) != 0);
            let closed = ring_closed(c, this);
            wipe(library, "ring", if on_mario { RING_MARIO } else { RING_MIDDLE }, closed, 0);
        }
        // Shapes that close in on the middle. The library has no shapes: a ring.
        WIPE_KOOPA if !is_dead(c, this) => {
            let closed = shape_closed(c, this, nerve::KOOPA_CLOSED, nerve::KOOPA_CLOSING, None);
            wipe(library, "Koopa", RING_MIDDLE, closed, 0);
        }
        WIPE_MARIO if !is_dead(c, this) => {
            let closed = shape_closed(c, this, nerve::MARIO_CLOSED, nerve::MARIO_CLOSING, Some(nerve::MARIO_OPENING));
            wipe(library, "Mario", RING_MIDDLE, closed, 0);
        }
        _ => {}
    }
    c.r[3] = this;
    !own
}

/// How far the cinema bars have closed to black: 1 blank, 0 bars or less.
fn bars_black(c: &mut Cpu, bars: u32) -> f32 {
    if is_dead(c, bars) {
        0.0
    } else if is(c, bars, nerve::BARS_BLANK) {
        1.0
    } else if is(c, bars, nerve::BARS_CLOSING) {
        animated(c, bars)
    } else if is(c, bars, nerve::BARS_OPENING) {
        1.0 - animated(c, bars)
    } else {
        0.0
    }
}

/// How far the ring has closed. Its "Out" animation closes from 0 to its end, "In" opens from 0;
/// it's open once the ring reaches the corner furthest from its middle.
fn ring_closed(c: &mut Cpu, ring: u32) -> f32 {
    if call(c, fn_804a8150, ring) != 0 {
        return 1.0;
    }
    let t = animated(c, ring);
    let radius = if call(c, fn_804a8170, ring) != 0 { 1.0 - t } else { t };
    call(c, fn_804a8460, ring);
    let open = c.f[1].0 as f32;
    call(c, fn_804a85e0, ring);
    let open = open / c.f[1].0 as f32;
    1.0 - (if open > 0.0 { radius / open } else { 1.0 }).clamp(0.0, 1.0)
}

fn shape_closed(c: &mut Cpu, shape: u32, closed: u32, closing: u32, opening: Option<u32>) -> f32 {
    if is(c, shape, closed) {
        1.0
    } else if is(c, shape, closing) {
        animated(c, shape)
    } else if opening.is_some_and(|opening| is(c, shape, opening)) {
        1.0 - animated(c, shape)
    } else {
        0.0
    }
}

/// Draws a layout without one of its panes.
fn without_pane(c: &mut Cpu, layout: u32, name: &[u8]) {
    let saved = c.r[1];
    let text = saved - 32;
    c.mem.write_bytes(text, name);
    c.r[1] -= 64;
    c.r[4] = text;
    let pane = call(c, fn_80030b10, layout);
    c.r[1] = saved;
    c.r[3] = layout;
    if pane == 0 {
        return orig_fn_8047a370(c);
    }
    let flags = c.mem.r8(pane + PANE_FLAGS);
    c.mem.w8(pane + PANE_FLAGS, flags & !PANE_VISIBLE);
    orig_fn_8047a370(c);
    c.mem.w8(pane + PANE_FLAGS, flags);
}

#[unsafe(no_mangle)]
pub fn hle_vr_fade_draw(c: &mut Cpu) {
    let this = c.r[3];
    if let Some(library) = library()
        && !is_dead(c, this)
    {
        let (step, length) = (c.mem.r32(this + FADE_STEP) as i32, c.mem.r32(this + FADE_LENGTH) as i32);
        let rate = (step as f32 / length.max(1) as f32).clamp(0.0, 1.0);
        let closed = if c.mem.r8(this + FADE_OPENS) != 0 { 1.0 - rate } else { rate };
        wipe(library, "fade", WHOLE_VIEW, closed, c.mem.r32(this + FADE_COLOR) >> 8);
        if diorama() {
            return;
        }
    }
    c.r[3] = this;
    orig_fn_804a6550(c);
}

/// The black over the title: around the screen too.
#[unsafe(no_mangle)]
pub fn hle_vr_logo_fade_draw(c: &mut Cpu) {
    let rate = c.mem.rf32(c.r[3] + LOGO_RATE);
    if let Some(library) = library()
        && rate > 0.0
    {
        wipe(library, "logo", WHOLE_VIEW, rate, 0);
    }
    orig_fn_804800a0(c);
}

/// A still of the scene before: one flat picture, out of place in the diorama.
#[unsafe(no_mangle)]
pub fn hle_vr_captured_draw(c: &mut Cpu) {
    if diorama() {
        return left_out("the still of the scene before");
    }
    orig_fn_804a3560(c);
}

/// Blurs by the screen's depth, which is an eye's in the diorama.
#[unsafe(no_mangle)]
pub fn hle_vr_depth_of_field(c: &mut Cpu) {
    if diorama() {
        return left_out("depth of field");
    }
    orig_fn_8046ac10(c);
}

/// The pause menu's blurred still of the game. FaceShip's own VR (1.1) leaves it out of its views
/// all round as well, by its copy of the picture; here by its class.
#[unsafe(no_mangle)]
pub fn hle_vr_pause_blur(c: &mut Cpu) {
    if diorama() {
        return left_out("the pause menu's still");
    }
    // The game makes the still as the menu opens, a tile a frame, and then draws it for as long as
    // the menu is up. The headset shows the newest frame: one it skips leaves a hole in the still,
    // and the renderer forgets a picture after eight frames, which left it black. The scene goes
    // on being drawn, so here each frame makes all the tiles.
    let this = c.r[3];
    let (shown, tiles) = (c.mem.r32(this + PAUSE_TILE), c.mem.r32(this + PAUSE_TILES));
    if library().is_some() && c.mem.r8(this + PAUSE_ACTIVE) != 0 && (1..=16).contains(&tiles) {
        for tile in 1..=tiles {
            c.mem.w32(this + PAUSE_TILE, tile);
            c.r[3] = this;
            orig_fn_80486830(c);
        }
        c.mem.w32(this + PAUSE_TILE, shown);
        if shown <= tiles {
            return;
        }
        c.r[3] = this;
    }
    orig_fn_80486830(c);
}

/// Mario's up, each frame. The game turning it far at once is a flip, which the rig answers with
/// one blink ("rig snapped" with PETARI_RIGLOG=1).
pub fn mario_up(up: [f32; 3]) -> [f32; 3] {
    static LAST: Mutex<[f32; 3]> = Mutex::new([0.0; 3]);
    let last = std::mem::replace(&mut *LAST.lock().unwrap(), up);
    let dot: f32 = last.iter().zip(&up).map(|(a, b)| a * b).sum();
    if last != [0.0; 3] && dot < 0.7 {
        eprintln!("[vr] gravity flips: up {last:.2?} to {up:.2?}");
    }
    up
}

/// The wipe made of a 3D model: which one starts.
#[unsafe(no_mangle)]
pub fn hle_vr_model_wipe(c: &mut Cpu) {
    if library().is_some() {
        let (this, model) = (c.r[3], c.r[4]);
        let names = [(0x2c, "clouds"), (0x30, "galaxy"), (0x34, "space")];
        let name = names.iter().find(|&&(field, _)| c.mem.r32(this + field) == model).map_or("?", |&(_, name)| name);
        eprintln!("[vr] model wipe: {name}, {}", if diorama() { "diorama" } else { "screen" });
    }
    orig_fn_80454610(c);
}

/// Before `GameSystem::draw(this)`: a save (1) or error (2) window stays lit over a closed wipe.
pub fn before_draw(c: &mut Cpu) {
    let Some(library) = library() else { return };
    let this = c.r[3];
    let watcher = c.mem.r32(this + ERROR_WATCHER);
    let saves = call(c, fn_804d6070, 0) != 0;
    let warns = call(c, fn_804b75c0, watcher) != 0;
    unsafe { (library.system_window)(c_int::from(saves) | c_int::from(warns) << 1) };
    c.r[3] = this;
}

/// Something carries Mario: `actor`'s address in the game's memory is the host (see `scene.rs`).
fn begin(actor: u32, what: &str) {
    if let Some(library) = library() {
        unsafe { (library.transit_begin)(actor as usize as *const c_void) };
        eprintln!("[vr] {what} {actor:08x} carries Mario");
    }
}

fn end(actor: u32, what: &str) {
    if let Some(library) = library() {
        unsafe { (library.transit_end)(actor as usize as *const c_void) };
        eprintln!("[vr] {what} {actor:08x} lets him go");
    }
}

/// `exeShootStart` of both stars: on its first step, unless it gave up at once.
fn shoot_start(c: &mut Cpu, original: fn(&mut Cpu), what: &str) {
    let this = c.r[3];
    let first = library().is_some() && call(c, fn_80032b20, this) != 0;
    c.r[3] = this;
    original(c);
    if first && c.mem.r32(this + DRIVER_CARRIES) != 0 {
        begin(this, what);
    }
}

#[unsafe(no_mangle)]
pub fn hle_vr_sling_start(c: &mut Cpu) {
    shoot_start(c, |c| orig_fn_8030c940(c), "sling star");
}

#[unsafe(no_mangle)]
pub fn hle_vr_sling_end(c: &mut Cpu) {
    let this = c.r[3];
    orig_fn_8030c3c0(c);
    if c.r[3] != 0 {
        end(this, "sling star");
    }
}

#[unsafe(no_mangle)]
pub fn hle_vr_sling_cancel(c: &mut Cpu) {
    end(c.r[3], "sling star");
    orig_fn_8030d060(c);
}

#[unsafe(no_mangle)]
pub fn hle_vr_launch_start(c: &mut Cpu) {
    shoot_start(c, |c| orig_fn_8031fd10(c), "launch star");
}

#[unsafe(no_mangle)]
pub fn hle_vr_launch_end(c: &mut Cpu) {
    end(c.r[3], "launch star");
    orig_fn_803203d0(c);
}

#[unsafe(no_mangle)]
pub fn hle_vr_launch_cancel(c: &mut Cpu) {
    end(c.r[3], "launch star");
    orig_fn_80320380(c);
}

#[unsafe(no_mangle)]
pub fn hle_vr_pipe_ready(c: &mut Cpu) {
    let this = c.r[3];
    if library().is_some() && call(c, fn_80032b20, this) != 0 {
        begin(this, "pipe");
    }
    c.r[3] = this;
    orig_fn_80297440(c);
}

/// (A pipe left another way: `scene.rs` ends a transit whose host no longer carries him.)
#[unsafe(no_mangle)]
pub fn hle_vr_pipe_out(c: &mut Cpu) {
    end(c.r[3], "pipe");
    orig_fn_80297eb0(c);
}

/// The cannon is aimed through its own view, by pointing at the screen: on the screen whatever
/// `diorama_transitions` says, until the shot.
#[unsafe(no_mangle)]
pub fn hle_vr_cannon_aim(c: &mut Cpu) {
    let this = c.r[3];
    orig_fn_802ced30(c);
    begin(this, "cannon");
    cannon_on_screen(true);
}

fn cannon_on_screen(on: bool) {
    if let Some(library) = library() {
        unsafe { (library.transit_on_screen)(c_int::from(on)) };
    }
}

#[unsafe(no_mangle)]
pub fn hle_vr_cannon_shot(c: &mut Cpu) {
    orig_fn_802cef80(c);
    if c.r[3] != 0 {
        cannon_on_screen(false);
    }
}

#[unsafe(no_mangle)]
pub fn hle_vr_cannon_reject(c: &mut Cpu) {
    end(c.r[3], "cannon");
    orig_fn_802cee60(c);
}

#[unsafe(no_mangle)]
pub fn hle_vr_cannon_landing(c: &mut Cpu) {
    let this = c.r[3];
    orig_fn_802cf3d0(c);
    if c.r[3] != 0 {
        end(this, "cannon");
    }
}

/// GalaxyFrame's kinds of cutscene, in the order of `cutscene_*` in the settings.
pub mod cutscene {
    use std::ffi::c_int;

    pub const STARS: c_int = 0;
    pub const BOSSES: c_int = 1;
    /// Starship Mario here.
    pub const OBSERVATORY: c_int = 2;
    pub const STORYBOOK: c_int = 3;
    pub const FRIENDS: c_int = 4;
    pub const MARIO: c_int = 5;
    pub const OTHER: c_int = 6;
    pub const EVENT_CAMERA: c_int = 7;
}

/// Words in the scenes' names (Shift-JIS). The first group with one of its words in the name says
/// the kind: Galaxy 2's groups, then GalaxyFrame's own.
type Words = [(c_int, &'static [&'static [u8]])];

#[rustfmt::skip]
const GALAXY_2: &Words = &[
    (cutscene::OTHER, &[
        b"\x83Q\x81[\x83g\x83I\x81[\x83v\x83\x93", // ゲートオープン
        b"\x83X\x83s\x83\x93\x83h\x83\x89\x83C\x83o", // スピンドライバ
    ]),
    (cutscene::OBSERVATORY, &[
        b"\x8a\xe7\x98f\x90\xaf", // 顔惑星
        b"\x94\xad\x90i", // 発進
        b"\x82\xa9\x82\xe7\x82\xcc\x8aJ\x8en", // からの開始
        b"\x82\xa9\x82\xe7\x83X\x83^\x81[\x83g", // からスタート
        b"\x83Q\x81[\x83\x80\x83X\x83^\x81[\x83g", // ゲームスタート
        b"\x83A\x83C\x83e\x83\x80\x95\x94\x89\xae", // アイテム部屋
        b"\x83G\x83\x93\x83f\x83B\x83\x93\x83O\x8c\xe3", // エンディング後
        b"\x83Q\x81[\x83\x80\x83I\x81[\x83o\x81[\x8c\xe3", // ゲームオーバー後
    ]),
    (cutscene::STORYBOOK, &[
        b"\x83s\x81[\x83`", // ピーチ
        b"\x83G\x83\x93\x83f\x83B\x83\x93\x83O", // エンディング
        b"\x83x\x83r\x83`\x83R\x8fo\x89\xef\x82\xa2", // ベビチコ出会い
    ]),
    (cutscene::BOSSES, &[
        b"\x83o\x83b\x83^\x83\x93\x83L\x83\x93\x83O", // バッタンキング
        b"\x83J\x83\x81\x83\x80\x83V", // カメムシ
        b"\x83T\x83\x93\x83f\x83B\x81[", // サンディー
    ]),
    (cutscene::FRIENDS, &[
        b"\x83\x88\x83b\x83V\x81[", // ヨッシー
        b"\x97X\x95\xd6\x89\xae\x82\xb3\x82\xf1", // 郵便屋さん
        b"\x83\x8b\x83C\x81[\x83W", // ルイージ
    ]),
];

#[rustfmt::skip]
const GALAXY_1: &Words = &[
    (cutscene::STORYBOOK, &[
        b"\x8aG\x96{", // 絵本
        b"\x98N\x93\xc7", // 朗読
    ]),
    (cutscene::BOSSES, &[
        b"\x83{\x83X", // ボス
        b"\x83h\x83h\x83\x8a\x83\x85\x83E", // ドドリュウ
        b"\x83f\x83B\x83m\x83p\x83b\x83N\x83\x93", // ディノパックン
        b"\x83N\x83b\x83p", // クッパ
        b"\x83\x81\x83\x89\x83L\x83\x93", // メラキン
        b"\x83J\x83\x81\x83b\x83N", // カメック
        b"\x83g\x83D\x81[\x83\x80\x83X\x83p\x83C\x83_\x81[", // トゥームスパイダー
        b"\x83`\x83\x83\x83\x93\x83X", // チャンス
        b"\x83_\x83\x81\x81[\x83W", // ダメージ
        b"\x93{\x82\xe8", // 怒り
        b"\x83p\x83\x8f\x81[\x83A\x83b\x83v", // パワーアップ
        b"\x8aK\x92i\x82\xcc\x90\xed\x82\xa2", // 階段の戦い
        b"\x83A\x83C\x83r\x81[\x83}\x81[", // アイビーマー
        b"\x83I\x83I\x83\x80\x83C\x83\x80\x83C", // オオムイムイ
        b"\x90\xf9\x89\xf4", // 旋廻
        b"\x8e\x80\x96S", // 死亡
        b"\x89\xf1\x90\xed\x8fI\x97\xb9", // 回戦終了
        b"\x83Q\x81[\x83g\x83I\x81[\x83v\x83\x93", // ゲートオープン
        b"\x8a\xae\x91S\x94j\x89\xf3", // 完全破壊
        b"\x83J\x83v\x83Z\x83\x8b\x94j\x89\xf3", // カプセル破壊
    ]),
    (cutscene::STARS, &[
        b"\x83p\x83\x8f\x81[\x83X\x83^\x81[", // パワースター
        b"\x83O\x83\x89\x83\x93\x83h\x83X\x83^\x81[", // グランドスター
        b"\x83X\x83^\x81[\x8fo\x8c\xbb", // スター出現
        b"\x83X\x83^\x81[\x8bA\x8a\xd2", // スター帰還
        b"\x83X\x83^\x81[\x95\x9c\x8a\x88", // スター復活
        b"\x83~\x83j\x91\xbe\x97z", // ミニ太陽
    ]),
    (cutscene::OBSERVATORY, &[
        b"\x83\x8d\x83[\x83b\x83^", // ロゼッタ
        b"\x83h\x81[\x83\x80", // ドーム
        b"\x8f\xf3\x8b\xb5\x90\xe0\x96\xbe", // 状況説明
        b"\x89\xf0\x90\xe0", // 解説
        b"\x83\x8c\x83N\x83`\x83\x83\x81[", // レクチャー
        b"\x83o\x83g\x83\x89\x81[", // バトラー
        b"\x83\x8b\x83C\x81[\x83W", // ルイージ
        b"\x83G\x83s\x83\x8d\x81[\x83O", // エピローグ
        b"\x93V\x95\xb6", // 天文
        b"\x83M\x83\x83\x83\x89\x83N\x83V\x81[\x88\xda\x93\xae", // ギャラクシー移動
        b"\x83}\x83b\x83v\x95\x5c\x8e\xa6", // マップ表示
        b"\x8d\x82\x98O", // 高楼
        b"\x83Z\x81[\x83u", // セーブ
        b"\x83X\x83s\x83\x93\x83h\x83\x89\x83C\x83o", // スピンドライバ
        b"\x94\xf2\x82\xd1\x8fo", // 飛び出
        b"\x83L\x83\x83\x83X\x83g\x93\xfc\x82\xea\x8a\xb7\x82\xa6", // キャスト入れ換え
    ]),
    (cutscene::MARIO, &[
        b"\x83}\x83\x8a\x83I", // マリオ
    ]),
    (cutscene::FRIENDS, &[
        b"\x83`\x83R", // チコ
        b"\x83E\x83T\x83M", // ウサギ
        b"\x83y\x83\x93\x83M\x83\x93", // ペンギン
        b"\x89\xef\x98b", // 会話
        b"\x82\xda\x82\xe2\x82\xab", // ぼやき
        b"\x89y\x8c\xa9", // 謁見
        b"\x8d\xc4\x92\xa7\x90\xed", // 再挑戦
        b"\x83\x8c\x81[\x83X", // レース
        b"\x95\xdf\x82\xdc\x82\xe8", // 捕まり
        b"\x93\xa6\x91\x96", // 逃走
        b"\x95\xcf\x90g", // 変身
        b"\x8f\x89\x8fo\x95\x5c\x8e\xa6", // 初出表示
        b"\x83S\x83~\x91|\x8f\x9c", // ゴミ掃除
        b"\x83X\x83s\x83\x93\x83Q\x83b\x83g", // スピンゲット
        b"\x83L\x83m\x83s\x83I", // キノピオ
    ]),
];

/// The kind of the scene called `name`.
pub fn cutscene_kind(name: &[u8]) -> c_int {
    GALAXY_2.iter().chain(GALAXY_1).find(|(_, words)| words.iter().any(|word| has(name, word))).map_or(cutscene::OTHER, |&(kind, _)| kind)
}

/// Whether the Shift-JIS text has the word in it, by whole characters: the second half of one and
/// the first of the next can look like another.
fn has(text: &[u8], word: &[u8]) -> bool {
    let mut at = 0;
    while at < text.len() {
        if text[at..].starts_with(word) {
            return true;
        }
        at += if matches!(text[at], 0x81..=0x9f | 0xe0..=0xfc) { 2 } else { 1 };
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The names of the scenes in the levels' data and in the game's code.
    #[test]
    fn every_scene_of_the_game_has_its_kind() {
        #[rustfmt::skip]
        const SCENES: &[(&[u8], c_int)] = &[
            (b"\x83N\x83b\x83pJr\x83L\x83\x83\x83b\x83X\x83\x8b\x93o\x8f\xea", cutscene::BOSSES), // クッパJrキャッスル登場
            (b"\x83N\x83b\x83pJr\x83\x8d\x83{\x83b\x83g\x83f\x83\x82", cutscene::BOSSES), // クッパJrロボットデモ
            (b"\x83N\x83b\x83p\x83I\x81[\x83v\x83j\x83\x93\x83O\x83f\x83\x82", cutscene::BOSSES), // クッパオープニングデモ
            (b"\x83N\x83b\x83p\x83_\x83E\x83\x93\x83f\x83\x82", cutscene::BOSSES), // クッパダウンデモ
            (b"\x83N\x83b\x83p\x8d\xc5\x8fI\x90\xed\x8aJ\x8en\x83f\x83\x82", cutscene::BOSSES), // クッパ最終戦開始デモ
            (b"\x83N\x83b\x83p\x8d\xc5\x8fI\x90\xed\x8fI\x97\xb9\x83f\x83\x82", cutscene::BOSSES), // クッパ最終戦終了デモ
            (b"\x83N\x83b\x83p\x8d\xc5\x8fI\x90\xed\x93\xcb\x93\xfc", cutscene::BOSSES), // クッパ最終戦突入
            (b"\x83T\x83\x93\x83f\x83B\x81[\x83_\x83E\x83\x93\x83f\x83\x82", cutscene::BOSSES), // サンディーダウンデモ
            (b"\x83o\x83b\x83^\x83\x93\x83L\x83\x93\x83O\x83_\x83E\x83\x93", cutscene::BOSSES), // バッタンキングダウン
            (b"\x83o\x83b\x83^\x83\x93\x83L\x83\x93\x83O\x93o\x8f\xea", cutscene::BOSSES), // バッタンキング登場
            (b"\x83x\x83\x8a\x81[\x83h\x83\x89\x83S\x83\x93\x83f\x83\x82\x81i\x83N\x83b\x83p\x82i\x82\x92\x93o\x8f\xea\x81j", cutscene::BOSSES), // ベリードラゴンデモ（クッパＪｒ登場）
            (b"\x83{\x83X\x83J\x83\x81\x83\x80\x83V\x8fI\x97\xb9\x83f\x83\x82", cutscene::BOSSES), // ボスカメムシ終了デモ
            (b"\x8eq\x98A\x82\xea\x83J\x83\x81\x83\x80\x83V\x83f\x83\x82", cutscene::BOSSES), // 子連れカメムシデモ
            (b"\x82\xc5\x82\xb5\x82\xe1\x82\xce\x82\xe8\x83\x8b\x83C\x81[\x83W\x8fI\x97\xb9", cutscene::FRIENDS), // でしゃばりルイージ終了
            (b"\x83S\x83~\x91|\x8f\x9c\x83^\x83C\x83\x80\x83A\x83^\x83b\x83N", cutscene::FRIENDS), // ゴミ掃除タイムアタック
            (b"\x83`\x83R\x8fW\x82\xdf\x83R\x83\x93\x83v\x83\x8a\x81[\x83g", cutscene::FRIENDS), // チコ集めコンプリート
            (b"\x83n\x83\x89\x83y\x83R\x83X\x83^\x81[\x83s\x81[\x83X\x83`\x83R\x8f\xd0\x89\xee", cutscene::FRIENDS), // ハラペコスターピースチコ紹介
            (b"\x83\x88\x83b\x83V\x81[\x8b~\x8fo\x83f\x83\x82", cutscene::FRIENDS), // ヨッシー救出デモ
            (b"\x83\x88\x83b\x83V\x81[\x8fo\x89\xef\x82\xa2\x83f\x83\x82", cutscene::FRIENDS), // ヨッシー出会いデモ
            (b"\x83\x8c\x81[\x83X", cutscene::FRIENDS), // レース
            (b"\x89\xef\x98b", cutscene::FRIENDS), // 会話
            (b"\x89\xef\x98b\x83f\x83\x82", cutscene::FRIENDS), // 会話デモ
            (b"\x8f\x89\x8fo\x95\x5c\x8e\xa6", cutscene::FRIENDS), // 初出表示
            (b"\x92\x8d\x96\xda\x89\xef\x98b\x83f\x83\x82", cutscene::FRIENDS), // 注目会話デモ
            (b"\x95\xcf\x90g", cutscene::FRIENDS), // 変身
            (b"\x97X\x95\xd6\x89\xae\x82\xb3\x82\xf1\x83C\x83x\x83\x93\x83g[\x83^\x83X\x83N]", cutscene::FRIENDS), // 郵便屋さんイベント[タスク]
            (b"\x97X\x95\xd6\x89\xae\x82\xb3\x82\xf1\x83C\x83x\x83\x93\x83g[\x83\x8d\x83[\x83b\x83^]", cutscene::FRIENDS), // 郵便屋さんイベント[ロゼッタ]
            (b"\x83}\x83\x8a\x83I\x83X\x81[\x83p\x81[\x89\xbb", cutscene::MARIO), // マリオスーパー化
            (b"\x83}\x83\x8a\x83I\x95\xcf\x90g", cutscene::MARIO), // マリオ変身
            (b"\x83A\x83C\x83e\x83\x80\x95\x94\x89\xae\x82\xa9\x82\xe7\x82\xcc\x91\xde\x8e\xba", cutscene::OBSERVATORY), // アイテム部屋からの退室
            (b"\x83A\x83C\x83e\x83\x80\x95\x94\x89\xae\x82\xd6\x82\xcc\x93\xfc\x8e\xba", cutscene::OBSERVATORY), // アイテム部屋への入室
            (b"\x83O\x83\x89\x83\x93\x83h\x83X\x83^\x81[\x8c\xe3\x94\xad\x90i\x83f\x83\x82", cutscene::OBSERVATORY), // グランドスター後発進デモ
            (b"\x83Q\x81[\x83\x80\x83I\x81[\x83o\x81[\x8c\xe3\x82\xcc\x83f\x83\x82", cutscene::OBSERVATORY), // ゲームオーバー後のデモ
            (b"\x83X\x83^\x81[120\x8c\xc2\x83G\x83\x93\x83f\x83B\x83\x93\x83O\x8c\xe3\x83f\x83\x82", cutscene::OBSERVATORY), // スター120個エンディング後デモ
            (b"\x83X\x83^\x81[\x82P\x8c\xc2\x96\xda\x92\xbc\x8c\xe3\x82\xcc\x83Q\x81[\x83\x80\x83X\x83^\x81[\x83g", cutscene::OBSERVATORY), // スター１個目直後のゲームスタート
            (b"\x83`\x83F\x83\x93\x83W\x83\x8b\x81[\x83\x80\x82\xa9\x82\xe7\x83X\x83^\x81[\x83g", cutscene::OBSERVATORY), // チェンジルームからスタート
            (b"\x83m\x81[\x83}\x83\x8b\x83G\x83\x93\x83f\x83B\x83\x93\x83O\x8c\xe3\x83f\x83\x82", cutscene::OBSERVATORY), // ノーマルエンディング後デモ
            (b"\x83t\x83@\x83C\x83\x8b\x83Z\x83\x8c\x83N\x83g\x82\xa9\x82\xe7\x82\xcc\x8aJ\x8en", cutscene::OBSERVATORY), // ファイルセレクトからの開始
            (b"\x83}\x83\x8a\x83I\x8a\xe7\x98f\x90\xaf\x94\xad\x90i\x83f\x83\x82", cutscene::OBSERVATORY), // マリオ顔惑星発進デモ
            (b"\x83}\x83\x8a\x83I\x8a\xe7\x98f\x90\xaf\x95\xcf\x89\xbb", cutscene::OBSERVATORY), // マリオ顔惑星変化
            (b"\x83\x8f\x81[\x83\x8b\x83h\x83}\x83b\x83v\x82\xa9\x82\xe7\x82\xcc\x8aJ\x8en", cutscene::OBSERVATORY), // ワールドマップからの開始
            (b"\x8a\xe7\x98f\x90\xaf\x92\x8d\x96\xda\x89\xef\x98b\x83C\x83x\x83\x93\x83g100", cutscene::OBSERVATORY), // 顔惑星注目会話イベント100
            (b"\x8a\xe7\x98f\x90\xaf\x92\x8d\x96\xda\x89\xef\x98b\x83C\x83x\x83\x93\x83g301", cutscene::OBSERVATORY), // 顔惑星注目会話イベント301
            (b"\x82\xed\x82\xbd\x82\xb0\x8fo\x8c\xbb", cutscene::OTHER), // わたげ出現
            (b"\x83J\x83v\x83Z\x83\x8b\x83P\x81[\x83W\x8aJ\x82\xad", cutscene::OTHER), // カプセルケージ開く
            (b"\x83Q\x81[\x83g\x83I\x81[\x83v\x83\x93", cutscene::OTHER), // ゲートオープン
            (b"\x83T\x83|\x81[\x83g\x83v\x83\x8c\x83C\x83K\x83C\x83_\x83\x93\x83X\x83f\x83\x82", cutscene::OTHER), // サポートプレイガイダンスデモ
            (b"\x83X\x83C\x83b\x83`\x83\x93\x83O\x89\xe6\x96\xca\x83G\x83t\x83F\x83N\x83g\x83f\x83\x82", cutscene::OTHER), // スイッチング画面エフェクトデモ
            (b"\x83X\x83s\x83\x93\x83h\x83\x89\x83C\x83o\x8f\x89\x8fo", cutscene::OTHER), // スピンドライバ初出
            (b"\x83`\x83b\x83v\x83R\x83\x93\x83v\x83\x8a\x81[\x83g", cutscene::OTHER), // チップコンプリート
            (b"\x83\x8a\x83U\x83\x8b\x83g\x89\xe6\x96\xca", cutscene::OTHER), // リザルト画面
            (b"\x88\xe2\x90\xd5\x91\xab\x8f\xea\x8fo\x8c\xbb", cutscene::OTHER), // 遺跡足場出現
            (b"\x89\x9f\x82\xb5\x8fo\x82\xb5\x95\xc7\x95\xf6\x89\xf3", cutscene::OTHER), // 押し出し壁崩壊
            (b"\x89\xd4\x8d\xe7\x82\xa2\x82\xbd", cutscene::OTHER), // 花咲いた
            (b"\x8fo\x8c\xbb", cutscene::OTHER), // 出現
            (b"\x8fo\x8c\xbb\x83f\x83\x82", cutscene::OTHER), // 出現デモ
            (b"\x90L\x82\xd1\x90A\x95\xa8\x81i\x90\xac\x92\xb7\x81j", cutscene::OTHER), // 伸び植物（成長）
            (b"\x90\xaf\x82\xcc\x93\xfc\x82\xe8\x8d]\x98f\x90\xaf\x95X\x89\xbb", cutscene::OTHER), // 星の入り江惑星氷化
            (b"\x94j\x89\xf3", cutscene::OTHER), // 破壊
            (b"\x94\x9a\x94\xad", cutscene::OTHER), // 爆発
            (b"\x94\xe0\x83C\x83\x93", cutscene::OTHER), // 扉イン
            (b"\x97N\x82\xab\x90\x85", cutscene::OTHER), // 湧き水
            (b"\x83O\x83\x89\x83\x93\x83h\x83X\x83^\x81[\x8bA\x8a\xd2", cutscene::STARS), // グランドスター帰還
            (b"\x83O\x83\x89\x83\x93\x83h\x83X\x83^\x81[\x8bA\x8a\xd2[\x82Q\x89\xf1\x96\xda\x88\xc8\x8d~]", cutscene::STARS), // グランドスター帰還[２回目以降]
            (b"\x83O\x83\x89\x83\x93\x83h\x83X\x83^\x81[\x8bA\x8a\xd2[\x83\x8f\x81[\x83\x8b\x83h\x82Q\x88\xc8\x8d~]", cutscene::STARS), // グランドスター帰還[ワールド２以降]
            (b"\x83O\x83\x89\x83\x93\x83h\x83X\x83^\x81[\x8bA\x8a\xd2\x8c\xe3\x81i\x83\x8f\x81[\x83\x8b\x83h\x82P\x81j", cutscene::STARS), // グランドスター帰還後（ワールド１）
            (b"\x83O\x83\x89\x83\x93\x83h\x83X\x83^\x81[\x8bA\x8a\xd2\x8c\xe3\x81i\x83\x8f\x81[\x83\x8b\x83h\x82Q\x81j", cutscene::STARS), // グランドスター帰還後（ワールド２）
            (b"\x83O\x83\x89\x83\x93\x83h\x83X\x83^\x81[\x8bA\x8a\xd2\x8c\xe3\x81i\x83\x8f\x81[\x83\x8b\x83h\x82R\x81j", cutscene::STARS), // グランドスター帰還後（ワールド３）
            (b"\x83O\x83\x89\x83\x93\x83h\x83X\x83^\x81[\x8bA\x8a\xd2\x8c\xe3\x81i\x83\x8f\x81[\x83\x8b\x83h\x82S\x81j", cutscene::STARS), // グランドスター帰還後（ワールド４）
            (b"\x83O\x83\x89\x83\x93\x83h\x83X\x83^\x81[\x8bA\x8a\xd2\x8c\xe3\x81i\x83\x8f\x81[\x83\x8b\x83h\x82T\x81j", cutscene::STARS), // グランドスター帰還後（ワールド５）
            (b"\x83p\x83\x8f\x81[\x83X\x83^\x81[\x8bA\x8a\xd2", cutscene::STARS), // パワースター帰還
            (b"\x83p\x83\x8f\x81[\x83X\x83^\x81[\x8bA\x8a\xd2[NPC\x8f\xd0\x89\xee]", cutscene::STARS), // パワースター帰還[NPC紹介]
            (b"\x83p\x83\x8f\x81[\x83X\x83^\x81[\x8bA\x8a\xd2[\x83A\x83C\x83e\x83\x80\x98f\x90\xaf]", cutscene::STARS), // パワースター帰還[アイテム惑星]
            (b"\x83p\x83\x8f\x81[\x83X\x83^\x81[\x8bA\x8a\xd2[\x8f\x89\x89\xf1]", cutscene::STARS), // パワースター帰還[初回]
            (b"\x83R\x83\x93\x83v\x83\x8a\x81[\x83g\x83G\x83\x93\x83f\x83B\x83\x93\x83O", cutscene::STORYBOOK), // コンプリートエンディング
            (b"\x83m\x81[\x83}\x83\x8b\x83G\x83\x93\x83f\x83B\x83\x93\x83O\x82P", cutscene::STORYBOOK), // ノーマルエンディング１
            (b"\x83m\x81[\x83}\x83\x8b\x83G\x83\x93\x83f\x83B\x83\x93\x83O\x82Q", cutscene::STORYBOOK), // ノーマルエンディング２
            (b"\x83m\x81[\x83}\x83\x8b\x83G\x83\x93\x83f\x83B\x83\x93\x83O\x82R", cutscene::STORYBOOK), // ノーマルエンディング３
            (b"\x83m\x81[\x83}\x83\x8b\x83G\x83\x93\x83f\x83B\x83\x93\x83O\x82S", cutscene::STORYBOOK), // ノーマルエンディング４
            (b"\x83s\x81[\x83`\x82\xa9\x82\xe7\x82\xcc\x8e\xe8\x8e\x86", cutscene::STORYBOOK), // ピーチからの手紙
            (b"\x83s\x81[\x83`\x97U\x89\xfb", cutscene::STORYBOOK), // ピーチ誘拐
            (b"\x83x\x83r\x83`\x83R\x8fo\x89\xef\x82\xa2", cutscene::STORYBOOK), // ベビチコ出会い
        ];
        for (name, kind) in SCENES {
            assert_eq!(cutscene_kind(name), *kind, "{name:x?}");
        }
    }

    #[test]
    fn a_word_is_found_by_whole_characters() {
        assert!(has(b"\x83\x41\x83\x42", b"\x83\x42"));
        // The halves of two characters: 42 83.
        assert!(!has(b"\x83\x42\x83\x41", b"\x42\x83"));
        assert!(has(b"a\x83\x41", b"\x83\x41"));
        assert_eq!(cutscene_kind(b""), cutscene::OTHER);
    }
}
