//! Headless game-thread frame timing (`--headless --frame-log <file.csv>`).
//!
//! Windowed runs already write `<file.csv>.thread.csv` and `<file.csv>.slow.csv` through
//! `sb4_render::stats::FrameLog` using `sb4_perf::Handover`. Headless runs have no renderer or
//! frame sink, so this hooks display copies without building a `Frame`, keeps the `shown` frame
//! counter advancing for scripted inputs, records `sb4_perf::Handover`, and flushes the exact
//! same `.thread.csv` and `.slow.csv` files on exit.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

struct HeadlessLog {
    path: PathBuf,
    start_us: u64,
}

static STATE: Mutex<Option<HeadlessLog>> = Mutex::new(None);
static FLUSHED: AtomicBool = AtomicBool::new(false);

/// Starts headless display-copy tracking and (when `frame_log` is given) game-thread timing.
pub fn start_headless(frame_log: Option<PathBuf>, shown: Arc<AtomicU64>) {
    let logging = if let Some(path) = frame_log {
        let start_us = sb4_perf::now_us();
        sb4_perf::set_logging(true);
        let _ = sb4_perf::take_log();
        FLUSHED.store(false, Ordering::Release);
        *STATE.lock().unwrap_or_else(|e| e.into_inner()) = Some(HeadlessLog { path, start_us });
        true
    } else {
        false
    };
    let mut handover = sb4_perf::Handover::default();
    sb4_hw::set_present_hook(Box::new(move |presents| {
        shown.store(presents, Ordering::Relaxed);
        if logging {
            handover.begin();
            handover.end(true);
        }
    }));
}

/// Writes `<file>.thread.csv` and `<file>.slow.csv` for a headless run, once.
pub fn flush_headless() {
    if FLUSHED.swap(true, Ordering::AcqRel) {
        return;
    }
    let Some(log) = STATE.lock().unwrap_or_else(|e| e.into_inner()).take() else {
        return;
    };
    sb4_perf::set_logging(false);
    let (handovers, slow) = sb4_perf::take_log();
    match write_files(&log.path, log.start_us, &handovers, &slow) {
        Ok(thread_path) => {
            eprintln!("[timing] headless game-thread log written to {}", thread_path.display());
            if let Some(summary) = summarize(&handovers) {
                eprintln!("[timing] {summary}");
            }
        }
        Err(e) => eprintln!("[timing] could not write headless frame log {}: {e}", log.path.display()),
    }
}

fn with_suffix(base: &Path, suffix: &str) -> PathBuf {
    let mut name = base.as_os_str().to_os_string();
    name.push(suffix);
    PathBuf::from(name)
}

fn write_files(
    base: &Path,
    start_us: u64,
    handovers: &[sb4_perf::HandoverRow],
    slow: &[sb4_perf::Slow],
) -> std::io::Result<PathBuf> {
    let at = |us: u64| us as i64 - start_us as i64;
    let thread_path = with_suffix(base, ".thread.csv");
    let mut t = std::io::BufWriter::new(std::fs::File::create(&thread_path)?);
    writeln!(t, "begin_us,end_us,busy_us,idle_us,shown")?;
    for h in handovers {
        writeln!(t, "{},{},{},{},{}", at(h.begin_us), at(h.end_us), h.busy_us, h.idle_us, h.shown as u8)?;
    }
    t.flush()?;

    let slow_path = with_suffix(base, ".slow.csv");
    let mut w = std::io::BufWriter::new(std::fs::File::create(&slow_path)?);
    writeln!(w, "end_us,took_us,what")?;
    for x in slow {
        writeln!(w, "{},{},{}", at(x.end_us), x.took_us, x.what)?;
    }
    w.flush()?;
    Ok(thread_path)
}

/// Summary of per-displayed-frame game-thread busy time in milliseconds.
pub fn summarize(handovers: &[sb4_perf::HandoverRow]) -> Option<String> {
    let mut busy_us: Vec<u64> = Vec::with_capacity(handovers.len());
    let mut carried = 0u64;
    for h in handovers {
        let total = carried + h.busy_us;
        if h.shown {
            busy_us.push(total);
            carried = 0;
        } else {
            carried = total;
        }
    }
    if busy_us.is_empty() {
        return None;
    }
    busy_us.sort_unstable();
    let pct = |p: f64| -> f64 {
        let idx = ((busy_us.len() - 1) as f64 * p).round() as usize;
        busy_us[idx] as f64 / 1000.0
    };
    let under_12 = busy_us.iter().filter(|&&u| u <= 12_000).count();
    let under_pct = 100.0 * under_12 as f64 / busy_us.len() as f64;
    let max_ms = *busy_us.last().unwrap() as f64 / 1000.0;
    Some(format!(
        "game thread: {} frames, median {:.2} ms, p95 {:.2} ms, p99 {:.2} ms, max {:.2} ms (<=12 ms: {:.1}%)",
        busy_us.len(),
        pct(0.50),
        pct(0.95),
        pct(0.99),
        max_ms,
        under_pct
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_thread_csv_and_summarizes_shown_frames() {
        let dir = std::env::temp_dir().join(format!("sb4-timing-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let base = dir.join("frames.csv");
        let rows = [
            sb4_perf::HandoverRow { begin_us: 1000, end_us: 1000, busy_us: 2000, idle_us: 0, shown: false },
            sb4_perf::HandoverRow { begin_us: 4000, end_us: 4000, busy_us: 3000, idle_us: 11000, shown: true },
            sb4_perf::HandoverRow { begin_us: 20000, end_us: 20000, busy_us: 14000, idle_us: 2000, shown: true },
        ];
        let thread_path = write_files(&base, 1000, &rows, &[]).unwrap();
        let csv = std::fs::read_to_string(&thread_path).unwrap();
        assert!(csv.starts_with("begin_us,end_us,busy_us,idle_us,shown\n"));
        assert!(csv.contains("3000,3000,3000,11000,1\n"));
        let summary = summarize(&rows).unwrap();
        assert!(summary.contains("2 frames"), "{summary}");
        assert!(summary.contains("max 14.00 ms"), "{summary}");
        assert!(summary.contains("<=12 ms: 50.0%"), "{summary}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
