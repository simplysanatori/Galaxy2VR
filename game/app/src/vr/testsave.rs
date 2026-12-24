//! Test tool, off unless `SB4_TESTSAVE` is set. `load`: at the title, file 1 of the save is loaded and the game goes
//! straight to `--stage`, or to the Starship without one. `ship`: to the Starship, and `--stage` leaves from there as it
//! does in a normal run. `make`: file 1 is loaded, given some progress through the
//! game's own setters, taken to the Starship and saved by the game; then the program ends. `save`: `make` without
//! the setters, to see that a save still loads after the game has written it again.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use sb4_runtime::Cpu;

unsafe extern "Rust" {
    /// `MR::isStageFileSelect()`, `MR::isStageMarioFaceShip()`, `MR::isStageWorldMap()`.
    safe fn fn_80056830(c: &mut Cpu);
    safe fn fn_80056a20(c: &mut Cpu);
    safe fn fn_80056a30(c: &mut Cpu);
    /// `MR::getSceneController()` and `GameSystemSceneController::isExistRequest(this)`.
    safe fn fn_80056540(c: &mut Cpu);
    safe fn fn_804baf60(c: &mut Cpu);
    /// `MR::isDemoActive()`, `MR::isOnGroundPlayer()`.
    safe fn fn_80020b80(c: &mut Cpu);
    safe fn fn_8004efa0(c: &mut Cpu);
    /// Whether the loader of the archives that stay in memory is done: what the title asks before it goes on to the file
    /// select.
    safe fn fn_800602a0(c: &mut Cpu);
    /// The file selector's load of a chosen file `(number from 1)`.
    safe fn fn_804d5e70(c: &mut Cpu);
    /// `GameSequenceFunction::isActiveSaveDataHandleSequence()`, `isSuccessSaveDataHandleSequence()`.
    safe fn fn_804d6070(c: &mut Cpu);
    safe fn fn_804d60a0(c: &mut Cpu);
    /// `GameSequenceFunction::startGameDataSaveSequence(bool, bool, bool)`, as the pause menu's save does.
    safe fn fn_804d5da0(c: &mut Cpu);
    /// `GameDataFunction::setUserName(const wchar_t*)` and the call the file selector makes after it.
    safe fn fn_804d4380(c: &mut Cpu);
    safe fn fn_804d3df0(c: &mut Cpu);
    /// `GameSequenceFunction::requestChangeStageAfterFileSelect()`.
    safe fn fn_804d62c0(c: &mut Cpu);
    /// `GameSequenceProgress`: from the title to the running game.
    safe fn fn_804b3100(c: &mut Cpu);
    /// `GameSequenceFunction::resetPlayResultHolders()`.
    safe fn fn_804d7ba0(c: &mut Cpu);
    /// `GameDataFunction`: `setPowerStar(galaxy, scenario)`, `setGalaxyStateOpened(galaxy)`, `onGameEventFlag(name)`,
    /// `setCurrentWorldId(world)`, `getCurrentWorldId()`, `calcCurrentPowerStarNum()`, `calcCurrentGrandStarNum()`,
    /// `isGalaxyStateOpened(galaxy)`.
    safe fn fn_804d2520(c: &mut Cpu);
    safe fn fn_804d2ac0(c: &mut Cpu);
    safe fn fn_804d2cd0(c: &mut Cpu);
    safe fn fn_804d3f10(c: &mut Cpu);
    safe fn fn_804d3f50(c: &mut Cpu);
    safe fn fn_804d26e0(c: &mut Cpu);
    safe fn fn_804d2710(c: &mut Cpu);
    safe fn fn_804d2a60(c: &mut Cpu);
}

/// The game's table of event flag names (59 pointers).
const EVENT_FLAGS: u32 = sb4_code::at(0x8064_df48);
/// Opening seen, the first visits of worlds 1 and 2 and of the grand map, the first-time explanations.
const FLAGS: [u32; 21] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 33, 43, 44];
/// One star each: world 1 up to its grand star, and two galaxies of world 2.
const STARS: [&str; 9] = [
    "IslandFleetGalaxy",
    "YosshiHomeGalaxy",
    "DigMineGalaxy",
    "MokumokuValleyGalaxy",
    "RedBlueExGalaxy",
    "AbekobeGalaxy",
    "VsKoopaJrLv1Galaxy",
    "BigWaterFallGalaxy",
    "StarCreekGalaxy",
];
/// Open on the world map without a star.
const OPEN: [&str; 2] = ["FlowerHighlandGalaxy", "HomeCenterGalaxy"];
/// The world the Starship is left in.
const WORLD: u32 = 2;
/// Main loop frames on the title before the file is loaded, and on the Starship before the save.
const TITLE_SETTLE: u64 = 2;
const SHIP_SETTLE: u64 = 600;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    Title,
    Loading,
    Ship,
    Saving,
    Arriving,
    Done,
}

struct State {
    step: Step,
    frames: u64,
    settled: u64,
    start: Option<Instant>,
}

static STATE: Mutex<State> = Mutex::new(State { step: Step::Title, frames: 0, settled: 0, start: None });

/// The file is loaded: `--stage` need not wait for the Starship.
static LOADED: AtomicBool = AtomicBool::new(false);

pub fn loaded() -> bool {
    LOADED.load(Ordering::Relaxed)
}

fn mode() -> Option<&'static str> {
    static MODE: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    MODE.get_or_init(|| std::env::var("SB4_TESTSAVE").ok().filter(|m| ["load", "ship", "make", "save"].contains(&m.as_str()))).as_deref()
}

fn call(c: &mut Cpu, f: fn(&mut Cpu), args: &[u32]) -> u32 {
    for (k, &a) in args.iter().enumerate() {
        c.r[3 + k] = a;
    }
    f(c);
    c.r[3]
}

fn string(c: &mut Cpu, text: &str) -> u32 {
    let at = c.r[1] + 64;
    c.mem.write_bytes(at, text.as_bytes());
    c.mem.w8(at + text.len() as u32, 0);
    at
}

fn progress(c: &mut Cpu) {
    let opened = STARS.iter().chain(&OPEN).filter(|name| {
        let at = string(c, name);
        call(c, fn_804d2a60, &[at]) != 0
    });
    let opened = opened.count();
    let stars = call(c, fn_804d26e0, &[]);
    let grand = call(c, fn_804d2710, &[]);
    let world = call(c, fn_804d3f50, &[]) & 0xff;
    eprintln!("[testsave] progress: {stars} stars, {grand} grand, world {world}, {opened} of the listed galaxies opened");
}

fn give(c: &mut Cpu) {
    for index in FLAGS {
        let name = c.mem.r32(EVENT_FLAGS + 4 * index);
        call(c, fn_804d2cd0, &[name]);
    }
    for galaxy in STARS.iter().chain(&OPEN) {
        let at = string(c, galaxy);
        call(c, fn_804d2ac0, &[at]);
    }
    for galaxy in STARS {
        let at = string(c, galaxy);
        call(c, fn_804d2520, &[at, 1]);
    }
    call(c, fn_804d3f10, &[WORLD]);
}

/// Once per main loop frame, on the game's thread. `warping`: `--stage` was given.
pub fn frame(c: &mut Cpu, warping: bool, warped: bool) {
    let Some(mode) = mode() else { return };
    let mut state = STATE.lock().unwrap();
    let state = &mut *state;
    let start = *state.start.get_or_insert_with(Instant::now);
    state.frames += 1;
    if state.step == Step::Done {
        return;
    }
    let saved: [u32; 6] = [c.r[1], c.r[3], c.r[4], c.r[5], c.r[6], c.r[7]];
    c.r[1] -= 256;
    let controller = call(c, fn_80056540, &[]);
    let changing = call(c, fn_804baf60, &[controller]) != 0;
    let busy = call(c, fn_804d6070, &[]) & 0xff != 0;
    let at = |frames: u64| format!("frame {frames}, {:.1} s after the first frame", start.elapsed().as_secs_f64());
    match state.step {
        Step::Title => {
            // The stage is named FileSelect from the start, while the logo scene still loads what every scene needs:
            // the title is there once the running scene is the game's.
            let game = b"Game\0".iter().enumerate().all(|(k, &b)| c.mem.r8(controller + k as u32) == b);
            // The title is up while that loader still runs. Only when it is done is the next scene's heap 2.7 MB larger,
            // and a level like StarCreekGalaxy does not fit without that (the game stops at HeapMemoryWatcher.cpp:617).
            let title = game && !changing && !busy && call(c, fn_80056830, &[]) & 0xff != 0 && call(c, fn_800602a0, &[]) & 0xff != 0;
            state.settled = if title { state.settled + 1 } else { 0 };
            if state.settled >= TITLE_SETTLE {
                eprintln!("[testsave] title at {}: loading file 1", at(state.frames));
                call(c, fn_804d5e70, &[1]);
                state.step = Step::Loading;
            }
        }
        Step::Loading => {
            if !busy {
                let name = c.r[1] + 64;
                for (k, unit) in "Mario\0".encode_utf16().enumerate() {
                    c.mem.w16(name + 2 * k as u32, unit);
                }
                call(c, fn_804d4380, &[name]);
                call(c, fn_804d3df0, &[]);
                progress(c);
                if mode == "make" || mode == "save" {
                    if mode == "make" {
                        give(c);
                        progress(c);
                    }
                    call(c, fn_804d62c0, &[]);
                    state.step = Step::Ship;
                } else {
                    if warping && mode == "load" {
                        // As the two requests for a stage that follow the title begin.
                        let system = c.mem.r32(c.r[13].wrapping_sub(25980));
                        let holder = c.mem.r32(system + 12);
                        let progress = c.mem.r32(holder);
                        call(c, fn_804b3100, &[progress]);
                        call(c, fn_804d7ba0, &[]);
                        LOADED.store(true, Ordering::Relaxed);
                    } else {
                        call(c, fn_804d62c0, &[]);
                    }
                    state.step = Step::Arriving;
                }
                state.settled = 0;
            }
        }
        Step::Ship => {
            let ship = !changing && !busy && call(c, fn_80056a20, &[]) & 0xff != 0;
            let free = ship && call(c, fn_80020b80, &[]) & 0xff == 0;
            state.settled = if free { state.settled + 1 } else { 0 };
            if state.frames % 600 == 0 {
                eprintln!("[testsave] waiting for the Starship: on it {ship}, free {free}, {}", at(state.frames));
            }
            if state.settled >= SHIP_SETTLE {
                eprintln!("[testsave] on the Starship at {}: saving", at(state.frames));
                call(c, fn_804d5da0, &[0, 0, 0]);
                state.step = Step::Saving;
                state.settled = 0;
            }
        }
        Step::Saving => {
            state.settled += 1;
            if state.settled > 5 && !busy {
                let ok = call(c, fn_804d60a0, &[]) & 0xff != 0;
                progress(c);
                eprintln!("[testsave] save finished, success {ok}, {}", at(state.frames));
                sb4_hw::finish_saving();
                crate::vr::exit(if ok { 0 } else { 1 });
            }
            if state.frames % 600 == 0 {
                eprintln!("[testsave] still saving, {}", at(state.frames));
            }
        }
        Step::Arriving => {
            // The world maps have no Mario to wait for.
            let there = !changing && (!warping || warped) && call(c, fn_80056830, &[]) & 0xff == 0;
            let map = there && call(c, fn_80056a30, &[]) & 0xff != 0;
            let stands = there
                && !map
                && crate::warp::mario_is_there(c)
                && call(c, fn_8004efa0, &[]) & 0xff != 0
                && call(c, fn_80020b80, &[]) & 0xff == 0;
            state.settled = if stands || map { state.settled + 1 } else { 0 };
            if state.frames % 600 == 0 {
                let mario = there && crate::warp::mario_is_there(c);
                let ground = mario && call(c, fn_8004efa0, &[]) & 0xff != 0;
                let demo = there && call(c, fn_80020b80, &[]) & 0xff != 0;
                eprintln!("[testsave] arriving: there {there}, Mario {mario}, on ground {ground}, demo {demo}, {}", at(state.frames));
            }
            // A few frames on: between the warp's answer and the level's intro there is a gap.
            if state.settled == 30 {
                let what = if map { "on the world map" } else { "Mario stands, in control," };
                eprintln!("[testsave] {what} at {}", at(state.frames - 29));
                state.step = Step::Done;
            }
        }
        Step::Done => {}
    }
    [c.r[1], c.r[3], c.r[4], c.r[5], c.r[6], c.r[7]] = saved;
}
