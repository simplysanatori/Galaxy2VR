//! Test tool, off unless `SB4_VR_TOUR` is set: one run through several galaxies, with pictures of
//! each. With the test save (`builds/dev/warp-run.sh`) and the mock headset.
//!
//! - `SB4_VR_TOUR="StarCreekGalaxy:1 WorldMap01Galaxy"`: the places, in this order. A is held on
//!   the way (that skips the opening, dialogues and cutscenes) until Mario stands.
//! - Pictures at each: `0` ahead, `1` with the head turned away (if the mock's pose script ever
//!   turns it), `2` after some steps forward. The mock takes them (`MOCK_XR_SHOT_REQ`) and
//!   writes them to `MOCK_XR_SHOT_DIR`.
//! - `SB4_VR_TOUR_LEAVE="mario lights | cull"`: more pictures, each without that group (see
//!   `SB4_VR_LEAVE_OUT`); behind the bar with the head turned.
//! - With each picture: how many actors are culled. `SB4_VR_TOUR_CULLED=1` names those the
//!   picture before still had.
//! - The texture copies of one frame, with who asks for each (return addresses, innermost first).

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{LazyLock, Mutex};

use sb4_input::button;
use sb4_runtime::Cpu;

use super::scene;

unsafe extern "Rust" {
    /// `MR::isStageFileSelect()`, `MR::isStageWorldMap()`.
    safe fn fn_80056830(c: &mut Cpu);
    safe fn fn_80056a30(c: &mut Cpu);
    /// `MR::getSceneController()` and `GameSystemSceneController::isExistRequest(this)`.
    safe fn fn_80056540(c: &mut Cpu);
    safe fn fn_804baf60(c: &mut Cpu);
    /// `MR::isDemoActive()`, `MR::isOnGroundPlayer()`, `MR::getPlayerCenterPos()`.
    safe fn fn_80020b80(c: &mut Cpu);
    safe fn fn_8004efa0(c: &mut Cpu);
    safe fn fn_8004f140(c: &mut Cpu);
    /// `MR::getClippingDirector()`, `MR::isClipped(const LiveActor*)`.
    safe fn fn_802307b0(c: &mut Cpu);
    safe fn fn_80031ae0(c: &mut Cpu);
    /// `GXCopyTex(void* to, GXBool clear)`.
    safe fn orig_fn_805cd430(c: &mut Cpu);
}

#[derive(Clone, Debug, PartialEq)]
struct Picture {
    name: String,
    /// The head ahead or turned away.
    away: bool,
    without: String,
    /// Steps forward first.
    walk: bool,
}

struct Plan {
    places: Vec<(String, u32)>,
    pictures: Vec<Picture>,
    request: Option<PathBuf>,
    folder: PathBuf,
}

static PLAN: LazyLock<Option<Plan>> = LazyLock::new(|| {
    let places = parse_places(&std::env::var("SB4_VR_TOUR").ok()?);
    let without = std::env::var("SB4_VR_TOUR_LEAVE").unwrap_or_default();
    Some(Plan {
        places,
        pictures: pictures(&without),
        request: std::env::var_os("MOCK_XR_SHOT_REQ").map(PathBuf::from),
        folder: std::env::var_os("MOCK_XR_SHOT_DIR").map(PathBuf::from).unwrap_or_default(),
    })
});

fn parse_places(text: &str) -> Vec<(String, u32)> {
    text.split_whitespace()
        .map(|place| match place.split_once(':') {
            Some((stage, scenario)) => (stage.to_string(), scenario.parse().unwrap_or(1)),
            None => (place.to_string(), 1),
        })
        .collect()
}

fn pictures(without: &str) -> Vec<Picture> {
    let (ahead, away) = without.split_once('|').unwrap_or((without, ""));
    let picture = |name: &str, away, without: &str, walk| Picture {
        name: if without.is_empty() { name.to_string() } else { format!("{name}-{}", without.replace(':', "")) },
        away,
        without: without.to_string(),
        walk,
    };
    let mut all = vec![picture("0", false, "", false)];
    all.extend(ahead.split_whitespace().map(|group| picture("0", false, group, false)));
    all.push(picture("1", true, "", false));
    all.extend(away.split_whitespace().map(|group| picture("1", true, group, false)));
    all.push(picture("2", false, "", true));
    all
}

/// What the tour presses.
static HOLD_A: AtomicBool = AtomicBool::new(false);
static FORWARD: AtomicBool = AtomicBool::new(false);

pub fn press(remote: &mut sb4_input::Remote) {
    if HOLD_A.load(Ordering::Relaxed) {
        remote.buttons |= button::A;
    }
    if FORWARD.load(Ordering::Relaxed) {
        remote.stick = [0.0, 1.0];
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Step {
    Ask,
    Arrive,
    Walk,
    Head,
    Settle,
    Taken,
}

struct State {
    step: Step,
    place: usize,
    picture: usize,
    /// Frames in this step, and frames in a row that what it waits for was so.
    frames: u32,
    held: u32,
    /// Frames since the head turned to where it looks now (`true`: at Mario).
    head: u32,
    ahead: Option<bool>,
}

static STATE: Mutex<State> = Mutex::new(State { step: Step::Ask, place: 0, picture: 0, frames: 0, held: 0, head: 0, ahead: None });

fn call(c: &mut Cpu, f: fn(&mut Cpu), r3: u32) -> u32 {
    c.r[3] = r3;
    f(c);
    c.r[3]
}

/// After every frame of the main loop, on the game's thread.
pub fn frame(c: &mut Cpu) {
    let Some(plan) = PLAN.as_ref() else { return };
    print_copies();
    let saved = (c.r[1], c.r[3], c.r[4]);
    c.r[1] -= 128;
    step(c, plan, &mut STATE.lock().unwrap());
    (c.r[1], c.r[3], c.r[4]) = saved;
}

/// Frames that must go by before Mario counts as standing, before a picture with a group left out
/// and after it was taken, and that he walks.
const STANDS: u32 = 60;
const BEFORE: u32 = 24;
const AFTER: u32 = 12;
const WALKS: u32 = 100;
/// The longest wait for Mario, and for the head.
const GIVE_UP: u32 = 60 * 60;
const HEAD_GIVES_UP: u32 = 60 * 15;

fn step(c: &mut Cpu, plan: &Plan, state: &mut State) {
    let go = |state: &mut State, step| (state.step, state.frames, state.held) = (step, 0, 0);
    state.frames += 1;
    // Ahead is where Mario is. On the giant screen there's no telling.
    let toward = if crate::warp::mario_is_there(c) {
        let at = call(c, fn_8004f140, 0);
        scene::looks_at([0, 4, 8].map(|o| c.mem.rf32(at + o)))
    } else {
        None
    };
    let ahead = toward.map(|toward| toward > 0.4);
    state.head = if ahead == state.ahead { state.head + 1 } else { 0 };
    state.ahead = ahead;
    let Some((stage, scenario)) = plan.places.get(state.place) else { return };
    match state.step {
        Step::Ask => {
            crate::warp::ask(stage, *scenario);
            HOLD_A.store(false, Ordering::Relaxed);
            go(state, Step::Arrive);
        }
        Step::Arrive => {
            let controller = call(c, fn_80056540, 0);
            let there = crate::warp::asked() && call(c, fn_804baf60, controller) == 0 && call(c, fn_80056830, 0) & 0xff == 0;
            let map = there && call(c, fn_80056a30, 0) & 0xff != 0;
            let mario = there && !map && crate::warp::mario_is_there(c);
            let stands = mario && call(c, fn_8004efa0, 0) & 0xff != 0 && call(c, fn_80020b80, 0) & 0xff == 0;
            state.held = if stands || map { state.held + 1 } else { 0 };
            HOLD_A.store(mario && !stands && state.frames < GIVE_UP / 2, Ordering::Relaxed);
            let late = state.frames >= GIVE_UP;
            if state.held >= STANDS || late {
                let how = if map { "a world map" } else if late { "Mario NOT in control" } else { "Mario stands" };
                eprintln!("[tour] {} {stage}:{scenario}: {how} after {} frames", state.place, state.frames);
                HOLD_A.store(false, Ordering::Relaxed);
                COLLECT.store(1, Ordering::Relaxed);
                state.picture = 0;
                go(state, Step::Head);
            }
        }
        Step::Walk => {
            FORWARD.store(state.frames < WALKS, Ordering::Relaxed);
            if state.frames >= WALKS + BEFORE {
                go(state, Step::Head);
            }
        }
        Step::Head => {
            let picture = &plan.pictures[state.picture];
            // Not shortly before it turns again: it looks ahead for 8 s and away for 4.
            let turns = if picture.away { 60 * 4 } else { 60 * 8 };
            let right = ahead.is_none_or(|ahead| ahead != picture.away && (BEFORE..turns - 90).contains(&state.head));
            if right {
                scene::leave_out(&picture.without);
                go(state, Step::Settle);
            } else if state.frames >= HEAD_GIVES_UP {
                eprintln!("[tour] {} {}: the head never turned there", state.place, picture.name);
                next(state, plan);
            }
        }
        Step::Settle => {
            if state.frames == BEFORE {
                let picture = &plan.pictures[state.picture];
                let prefix = plan.folder.join(format!("{:02}_{stage}_{}", state.place, picture.name));
                if let Some(request) = &plan.request {
                    // Whole at once: the mock reads it from another thread.
                    let new = request.with_extension("new");
                    let asked = std::fs::write(&new, format!("{}\n", prefix.display())).and_then(|()| std::fs::rename(&new, request));
                    let (culled, actors) = culled(c);
                    let flags = scene::last_flags();
                    eprintln!("[tour] picture {} {asked:?}; flags {flags:#x}; {culled} of {actors} actors culled", prefix.display());
                }
                go(state, Step::Taken);
            }
        }
        Step::Taken => {
            let waiting = plan.request.as_ref().is_some_and(|request| request.exists());
            state.held = if waiting { 0 } else { state.held + 1 };
            if state.held >= AFTER {
                scene::leave_out("");
                next(state, plan);
            }
        }
    }
}

/// `SB4_VR_TOUR_CULLED=1`: name what the picture before had and the next one hasn't.
static LIST_CULLED: LazyLock<Option<std::ffi::OsString>> = LazyLock::new(|| std::env::var_os("SB4_VR_TOUR_CULLED"));
/// By actor: whether it was culled at the last picture.
static BEFORE_THIS: Mutex<std::collections::BTreeMap<u32, bool>> = Mutex::new(std::collections::BTreeMap::new());

/// How many of the actors the game may cull are culled now.
fn culled(c: &mut Cpu) -> (usize, u32) {
    /// The director's `ClippingActorHolder`, known by its function table, and in that the list.
    const PARTS: [u32; 3] = [20, 24, 28];
    const HOLDER_TABLE: u32 = sb4_code::at(0x8069_4dcc);
    const LIST: u32 = 24;
    let director = call(c, fn_802307b0, 0);
    let Some(holder) = PARTS.iter().map(|part| c.mem.r32(director + part)).find(|&part| c.mem.r32(part) == HOLDER_TABLE) else { return (0, 0) };
    let list = c.mem.r32(holder + LIST);
    let (count, infos) = (c.mem.r32(list + 4), c.mem.r32(list + 8));
    /// In a `ClippingActorInfo`: the sphere, and which of the judge's distances is the farthest.
    const CENTRE: u32 = 4;
    const RADIUS: u32 = 8;
    const LEVEL: u32 = 16;
    /// In a `LiveActor`: its name.
    const NAME: u32 = 4;
    let judge = c.mem.r32(director + PARTS[0]);
    let at = call(c, fn_8004f140, 0);
    let mario = [0, 4, 8].map(|o| c.mem.rf32(at + o));
    let culled = (0..count).filter(|i| {
        let info = c.mem.r32(infos + 4 * i);
        let actor = c.mem.r32(info);
        let is = call(c, fn_80031ae0, actor) & 0xff != 0;
        let centre = c.mem.r32(info + CENTRE);
        let (centre, radius) = ([0, 4, 8].map(|o| c.mem.rf32(centre + o)), c.mem.rf32(info + RADIUS));
        // What the picture before had and this one hasn't: how far inside each plane it is.
        let shown = BEFORE_THIS.lock().unwrap().insert(actor, is) == Some(false);
        if is && shown && LIST_CULLED.is_some() {
            let away = (0..3).map(|k| (centre[k] - mario[k]).powi(2)).sum::<f32>().sqrt();
            let level = c.mem.r16(info + LEVEL) as u32;
            let planes = judge + 20 + 96 * level;
            let inside: Vec<i32> = (0..6)
                .map(|p| [0, 4, 8].map(|o| c.mem.rf32(planes + 16 * p + o)).iter().zip(centre).map(|(n, v)| n * v).sum::<f32>() - c.mem.rf32(planes + 16 * p + 12))
                .map(|d| (d + radius) as i32)
                .collect();
            let name = c.mem.r32(actor + NAME);
            let name: String = (0..24).map(|o| c.mem.r8(name + o)).take_while(|&b| b != 0).map(|b| format!("{b:02x}")).collect();
            eprintln!("[tour]   now culled: {away:.0} from Mario, radius {radius:.0}, level {level}, inside by {inside:?}, {name}");
        }
        is
    });
    (culled.count(), count)
}

fn next(state: &mut State, plan: &Plan) {
    state.picture += 1;
    (state.frames, state.held) = (0, 0);
    state.step = match plan.pictures.get(state.picture) {
        Some(picture) if picture.walk => Step::Walk,
        Some(_) => Step::Head,
        None => {
            state.place += 1;
            if state.place == plan.places.len() {
                eprintln!("[tour] done");
                super::exit(0);
            }
            Step::Ask
        }
    };
}

/// 1: the next frame's copies are noted. 2: this frame's are.
static COLLECT: AtomicU32 = AtomicU32::new(0);
static COPIES: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn print_copies() {
    match COLLECT.load(Ordering::Relaxed) {
        1 => COLLECT.store(2, Ordering::Relaxed),
        2 => {
            COLLECT.store(0, Ordering::Relaxed);
            for (i, copy) in COPIES.lock().unwrap().drain(..).enumerate() {
                eprintln!("[tour] copy {i}: {copy}");
            }
        }
        _ => {}
    }
}

#[unsafe(no_mangle)]
pub fn hle_vr_copy_tex(c: &mut Cpu) {
    if COLLECT.load(Ordering::Relaxed) == 2 {
        let mut text = format!("to {:08x}, from {:08x}", c.r[3], c.lr);
        // Each frame on the stack: the caller's frame, and the return address above that.
        let mut frame = c.r[1];
        for _ in 0..7 {
            frame = c.mem.r32(frame);
            if !(0x8000_0000..0x9800_0000).contains(&frame) {
                break;
            }
            text += &format!(" {:08x}", c.mem.r32(frame + 4));
        }
        COPIES.lock().unwrap().push(text);
    }
    orig_fn_805cd430(c);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tour_is_read_from_its_text() {
        assert_eq!(parse_places("StarCreekGalaxy:2 WorldMap01Galaxy"), [("StarCreekGalaxy".into(), 2), ("WorldMap01Galaxy".into(), 1)]);
        let names: Vec<_> = pictures("mario opa:2 | cull").into_iter().map(|p| (p.name, p.away, p.walk)).collect();
        let expect = [("0", false, false), ("0-mario", false, false), ("0-opa2", false, false), ("1", true, false), ("1-cull", true, false), ("2", false, true)];
        assert_eq!(names, expect.map(|(name, away, walk)| (name.to_string(), away, walk)));
    }
}
