//! Which core the game's thread runs on: the Steam Frame has one that is faster than the rest,
//! and the game needs it (`notes/GATES.md`). Everything else keeps off it.
//!
//! GalaxyFrame raises the priority of its game threads and leaves the cores to the system. Its
//! `port_boost_thread_realtime` does that here too (`vr/port/thread_prio.cpp`).
//!
//! `SB4_VR_CPU_AFFINITY=keep` leaves every thread where the system puts it; a number is that
//! core on any computer (for tests).

use std::ffi::CStr;
use std::sync::{LazyLock, Once};

const BOOST: &CStr = c"port_boost_thread_realtime";
const TICK: &CStr = c"port_thread_prio_tick";
type Call = unsafe extern "C" fn();
static TICK_PRIORITY: LazyLock<Option<Call>> = LazyLock::new(|| unsafe { super::function(TICK) });

/// The one core faster than all others, by the kernel's `cpu_capacity` of each. Only arm64 has
/// that, so there is none on a PC. A tie is no answer.
fn fastest(capacities: &[(usize, u32)]) -> Option<usize> {
    let &(core, most) = capacities.iter().max_by_key(|(_, capacity)| *capacity)?;
    (capacities.iter().filter(|(_, capacity)| *capacity == most).count() == 1 && capacities.len() > 1).then_some(core)
}

/// What `SB4_VR_CPU_AFFINITY` says, else the fastest core.
fn choose(setting: Option<&str>, capacities: &[(usize, u32)]) -> Option<usize> {
    match setting {
        Some("keep") => None,
        Some(core) if core.parse::<usize>().is_ok() => core.parse().ok(),
        _ => fastest(capacities),
    }
}

/// The game's core.
static CORE: LazyLock<Option<usize>> = LazyLock::new(|| {
    let capacity = |core: usize| {
        let text = std::fs::read_to_string(format!("/sys/devices/system/cpu/cpu{core}/cpu_capacity")).ok()?;
        Some((core, text.trim().parse().ok()?))
    };
    let capacities: Vec<_> = (0..64).filter_map(capacity).collect();
    choose(std::env::var("SB4_VR_CPU_AFFINITY").ok().as_deref(), &capacities)
});

#[cfg(target_os = "linux")]
mod system {
    use std::io::Error;
    use std::mem::{size_of, zeroed};

    const MOST: usize = libc::CPU_SETSIZE as usize;

    /// The cores the calling thread may run on.
    pub fn allowed() -> Result<Vec<usize>, Error> {
        // SAFETY: a `cpu_set_t` is plain bits, and the call is given its size.
        unsafe {
            let mut set: libc::cpu_set_t = zeroed();
            if libc::sched_getaffinity(0, size_of::<libc::cpu_set_t>(), &mut set) != 0 {
                return Err(Error::last_os_error());
            }
            Ok((0..MOST).filter(|&core| libc::CPU_ISSET(core, &set)).collect())
        }
    }

    fn set_of(cores: &[usize]) -> libc::cpu_set_t {
        // SAFETY: as above; cores past the set's end are left out.
        unsafe {
            let mut set: libc::cpu_set_t = zeroed();
            cores.iter().filter(|&&core| core < MOST).for_each(|&core| libc::CPU_SET(core, &mut set));
            set
        }
    }

    /// Keeps the calling thread, and the threads it starts, on `cores`.
    pub fn keep_to(cores: &[usize]) -> Result<(), Error> {
        let set = set_of(cores);
        // SAFETY: the set is whole, and the call is given its size.
        match unsafe { libc::sched_setaffinity(0, size_of::<libc::cpu_set_t>(), &set) } {
            0 => Ok(()),
            _ => Err(Error::last_os_error()),
        }
    }

    unsafe extern "C" {
        fn pthread_getattr_default_np(attr: *mut libc::pthread_attr_t) -> libc::c_int;
        fn pthread_setattr_default_np(attr: *const libc::pthread_attr_t) -> libc::c_int;
    }

    /// Threads the library starts from now on go to `cores`, whichever thread starts them. (A
    /// thread is otherwise born on the core of the one that starts it: the texture decoders,
    /// started by the game's thread, would share its core.)
    pub fn library_threads_to(cores: &[usize]) -> Result<(), Error> {
        let set = set_of(cores);
        // SAFETY: the attributes are made by the first call and given back after use.
        unsafe {
            let mut attr: libc::pthread_attr_t = zeroed();
            let mut result = pthread_getattr_default_np(&mut attr);
            if result == 0 {
                result = libc::pthread_attr_setaffinity_np(&mut attr, size_of::<libc::cpu_set_t>(), &set);
                if result == 0 {
                    result = pthread_setattr_default_np(&attr);
                }
                libc::pthread_attr_destroy(&mut attr);
            }
            if result == 0 { Ok(()) } else { Err(Error::from_raw_os_error(result)) }
        }
    }

    pub fn thread() -> i64 {
        // SAFETY: no arguments.
        unsafe { libc::syscall(libc::SYS_gettid) as i64 }
    }
}

/// On the headset's loop, before it starts: that thread and all it starts leave the game's core
/// alone.
#[cfg(target_os = "linux")]
pub fn leave_the_games() {
    let Some(core) = *CORE else { return };
    let Ok(allowed) = system::allowed() else { return };
    let others: Vec<usize> = allowed.iter().copied().filter(|&c| c != core).collect();
    if others.is_empty() || others.len() == allowed.len() {
        return;
    }
    match system::keep_to(&others).and_then(|()| system::library_threads_to(&others)) {
        Ok(()) => eprintln!("[vr] cores: the headset's loop is thread {}, on {others:?}", system::thread()),
        Err(e) => eprintln!("[vr] cores: the headset's loop stays on {allowed:?} ({e})"),
    }
}

/// On the game's main thread, every frame: puts it on its core the first time. A core that isn't
/// allowed leaves it where it is.
#[cfg(target_os = "linux")]
pub fn game_thread() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let Some(core) = *CORE else { return };
        match system::keep_to(&[core]) {
            Ok(()) => eprintln!("[vr] cores: the game is thread {}, on core {core}", system::thread()),
            Err(e) => eprintln!("[vr] cores: the game can't have core {core} ({e}), it stays on {:?}", system::allowed().unwrap_or_default()),
        }
        if let Some(boost) = unsafe { super::function::<Call>(BOOST) } {
            unsafe { boost() };
        }
    });
    if let (Some(_), Some(tick)) = (*CORE, *TICK_PRIORITY) {
        unsafe { tick() };
    }
}

#[cfg(not(target_os = "linux"))]
pub fn leave_the_games() {}
#[cfg(not(target_os = "linux"))]
pub fn game_thread() {}

#[cfg(test)]
mod tests {
    use super::*;

    /// The Steam Frame's (`platform-quirks.md`).
    const FRAME: [(usize, u32); 8] = [(0, 216), (1, 216), (2, 855), (3, 855), (4, 855), (5, 803), (6, 803), (7, 1024)];

    #[test]
    fn the_game_gets_the_frames_one_fast_core() {
        assert_eq!(choose(None, &FRAME), Some(7));
        assert_eq!(choose(Some(""), &FRAME), Some(7));
        assert_eq!(choose(Some("keep"), &FRAME), None);
        assert_eq!(choose(Some("5"), &FRAME), Some(5));
    }

    #[test]
    fn a_pc_has_no_such_core() {
        assert_eq!(choose(None, &[]), None);
        assert_eq!(choose(None, &[(0, 1024)]), None);
        assert_eq!(choose(None, &[(0, 1024), (1, 1024)]), None);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_core_that_is_not_there_changes_nothing() {
        std::thread::spawn(|| {
            let before = system::allowed().unwrap();
            assert!(system::keep_to(&[1000]).is_err());
            assert_eq!(system::allowed().unwrap(), before);
            system::keep_to(&before[..1]).unwrap();
            assert_eq!(system::allowed().unwrap(), before[..1]);
        })
        .join()
        .unwrap();
    }
}
