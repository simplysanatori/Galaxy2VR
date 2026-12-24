#!/usr/bin/env bash
# Gate 1 benchmark script for Steam Frame (Linux arm64).
#
# Runs FaceShip (sb4-game) with framerate_cap=uncapped, vsync=off, and taskset -c 0-7:
#   1. headless        (--headless, game thread alone)
#   2. 720p_msaa1      (1280x720, msaa=1)
#   3. 2304x1296_msaa1 (1280x720 window * scale 1.8 = 2304x1296, msaa=1)
#   4. 2304x1296_msaa4 (1280x720 window * scale 1.8 = 2304x1296, msaa=4)
#   5. 2304x1296_hd    (only if HD_PACK_DIR is set and exists)
#
# Usage (on the Frame, from the copied folder):
#   ./gate1-bench.sh
#
# Optional environment variables:
#   BIN=...                 path to sb4-game (default: ./sb4-game)
#   DISC=...                path to extracted disc folder (default: ./extracted)
#   SAVE=...                path to a Starship GameData.bin save (default: ./save/GameData.bin if present)
#   STAGES=...              space-separated galaxies for SAVE mode (default: "IslandFleetGalaxy:1 StarCreekGalaxy:1")
#   HD_PACK_DIR=...         path to built HD texture pack folder (optional)
#   RUN_SECONDS=...         seconds per run (default: 95 for prologue, 90 for SAVE/--stage)
#   OUT_DIR=...             output folder (default: ./gate1-out)
#   BENCH_DISPLAY_WRAPPER=  override display wrapper (default: gamescope --backend headless -W 1280 -H 720 --)

set -uo pipefail

HERE="$(cd "$(dirname "$0")" && pwd)"
BIN="${BIN:-$HERE/sb4-game}"
DISC="${DISC:-$HERE/extracted}"
OUT_DIR="${OUT_DIR:-$HERE/gate1-out}"
LOG_FILE="$OUT_DIR/gate1-results.log"
SAVE="${SAVE:-}"
if [ -z "$SAVE" ] && [ -f "$HERE/save/GameData.bin" ]; then
    SAVE="$HERE/save/GameData.bin"
fi
STAGES="${STAGES:-IslandFleetGalaxy:1 StarCreekGalaxy:1}"
HD_PACK_DIR="${HD_PACK_DIR:-}"
if [ -z "$HD_PACK_DIR" ] && [ -d "$HERE/hd" ]; then
    HD_PACK_DIR="$HERE/hd"
fi

if [ ! -x "$BIN" ]; then
    echo "error: sb4-game not found or not executable at $BIN" >&2
    exit 1
fi
if [ ! -f "$DISC/sys/main.dol" ] && [ ! -f "$DISC/DATA/sys/main.dol" ]; then
    echo "error: extracted disc (sys/main.dol) not found at $DISC" >&2
    exit 1
fi

mkdir -p "$OUT_DIR"
: > "$LOG_FILE"

log() {
    printf '%s\n' "$*" | tee -a "$LOG_FILE"
}

log "=== Galaxy2Frame Gate 1 benchmark ==="
log "date: $(date -Iseconds)"
log "host: $(uname -a)"
log "bin:  $BIN"
log "disc: $DISC"
if command -v taskset >/dev/null 2>&1; then
    log "initial affinity: $(taskset -cp $$ 2>&1)"
    log "widened affinity: $(taskset -c 0-7 sh -c 'taskset -cp $$' 2>&1 || true)"
fi
if [ -n "$SAVE" ]; then
    log "mode: starship save ($SAVE), stages: $STAGES"
else
    log "mode: empty save + SB4_STAGE_ANYWHERE=1 -> stages: $STAGES"
fi
if [ -n "$HD_PACK_DIR" ]; then
    log "hd pack: $HD_PACK_DIR"
else
    log "hd pack: not provided (skipping HD pack run)"
fi
log ""

# Scripted inputs from an empty save through File Select + Peach's letter into the 3D prologue.
# Verified on desktop: frame 3200 is Peach's letter; frames 3700+ are live 3D Mushroom Kingdom (~645 draws/frame).
EMPTY_SAVE_ARGS=(
    --press A@f530 --press B@f530
    --press LEFT@f770 --press RIGHT@f830 --press A@f890
    --press RIGHT@f1070 --press A@f1130
    --point -0.55,-0.33@f1380 --press A@f1440
    --point 0.28,0.6@f1500 --press A@f1560
    --point 0.5,0.78@f1800 --press A@f1860
    --press A@f2300 --press A@f2600 --press A@f2900 --press A@f3200
)

# Scripted inputs from an existing Slot 1 Starship save: title A+B, select File 1, confirm Start.
SAVE_SLOT1_ARGS=(
    --press A@f530 --press B@f530
    --point -0.55,-0.33@f900 --press A@f960
    --point 0.5,0.78@f1140 --press A@f1200
)

write_settings() {
    local path="$1" msaa="$2" hd="$3"
    cat > "$path" <<EOF
[graphics]
framerate_cap = "uncapped"
vsync = "off"
msaa = $msaa
hd_textures = $hd
EOF
}

run_windowed() {
    local prefix=()
    if command -v taskset >/dev/null 2>&1; then
        prefix=(taskset -c 0-7)
    fi
    if [ -n "${BENCH_DISPLAY_WRAPPER:-}" ]; then
        "${prefix[@]}" $BENCH_DISPLAY_WRAPPER "$@"
    elif command -v gamescope >/dev/null 2>&1; then
        # Run a fresh headless gamescope instance on the Frame so SteamVR is not in the way.
        env -u DISPLAY -u WAYLAND_DISPLAY \
            XDG_RUNTIME_DIR="${XDG_RUNTIME_DIR:-/run/user/$(id -u)}" \
            "${prefix[@]}" gamescope --backend headless -W 1280 -H 720 -w 1280 -h 720 --framerate-limit 0 -- "$@"
    else
        log "WARNING: neither gamescope nor BENCH_DISPLAY_WRAPPER found; running directly on current display"
        "${prefix[@]}" "$@"
    fi
}

summarize_run() {
    local name="$1" run_dir="$2" expected_res="$3" min_frame="$4" is_headless="$5"
    python3 -I - "$name" "$run_dir" "$expected_res" "$min_frame" "$is_headless" <<'PY' | tee -a "$LOG_FILE"
import csv, os, re, sys

name, run_dir, expected_res, min_frame, is_headless = sys.argv[1], sys.argv[2], sys.argv[3], int(sys.argv[4]), sys.argv[5] == "1"
raw_log = os.path.join(run_dir, "run.log")
frame_csv = os.path.join(run_dir, "frames.csv")
thread_csv = os.path.join(run_dir, "frames.csv.thread.csv")

def pct(vals, p):
    if not vals:
        return None
    s = sorted(vals)
    idx = int(round((len(s) - 1) * p))
    return s[idx]

print(f"--- {name} ---")
if os.path.isfile(raw_log):
    txt = open(raw_log, errors="replace").read()
    m = re.search(r"\[render\] Vulkan on .*", txt)
    if m:
        line = m.group(0)
        print(f"  renderer: {line}")
        if expected_res and f"internal resolution {expected_res}" not in line:
            print(f"  WARNING: expected internal resolution {expected_res}!")
    elif not is_headless:
        print("  WARNING: no '[render] Vulkan on ...' line found in run.log")
    for pat in (r"(?m)^\[warp\] .*", r"(?m)^error: .*", r"(?m)^\[crash\] .*", r"(?m)^HD texture pack: .*"):
        for hit in re.findall(pat, txt):
            print(f"  log: {hit}")

if os.path.isfile(thread_csv):
    busy_all = []
    busy_steady = []
    carried = 0
    shown_idx = 0
    with open(thread_csv, newline="") as f:
        for row in csv.DictReader(f):
            b = int(row["busy_us"])
            if row["shown"] == "1":
                shown_idx += 1
                total = carried + b
                carried = 0
                busy_all.append(total / 1000.0)
                if shown_idx >= min_frame:
                    busy_steady.append(total / 1000.0)
            else:
                carried += b
    target = busy_steady if busy_steady else busy_all
    tag = f"frames>={min_frame}" if busy_steady else "all frames (did not reach steady window)"
    if target:
        under12 = 100.0 * sum(1 for x in target if x <= 12.0) / len(target)
        print(
            f"  game thread ({tag}, n={len(target)}/{len(busy_all)}): "
            f"median {pct(target, 0.50):.2f} ms, p95 {pct(target, 0.95):.2f} ms, "
            f"p99 {pct(target, 0.99):.2f} ms, max {max(target):.2f} ms (<=12ms: {under12:.1f}%)"
        )
    else:
        print("  game thread: no rows")
else:
    print(f"  WARNING: missing {thread_csv}")

if not is_headless:
    if os.path.isfile(frame_csv):
        gpu_all, gpu_steady, cpu_all, cpu_steady, draws_all, draws_steady = [], [], [], [], [], []
        with open(frame_csv, newline="") as f:
            for row in csv.DictReader(f):
                gf = int(row["game_frame"])
                g_str = row.get("gpu_us", "")
                p_made = int(row.get("pipelines_made", "0") or 0)
                if p_made == 0:
                    cpu_all.append(int(row["cpu_us"]) / 1000.0)
                    draws_all.append(int(row["draws"]))
                    if gf >= min_frame:
                        cpu_steady.append(int(row["cpu_us"]) / 1000.0)
                        draws_steady.append(int(row["draws"]))
                if g_str:
                    g_ms = int(g_str) / 1000.0
                    gpu_all.append(g_ms)
                    if gf >= min_frame and p_made == 0:
                        gpu_steady.append(g_ms)
        target_gpu = gpu_steady if gpu_steady else gpu_all
        tag = f"frames>={min_frame}, no pipe compiles" if gpu_steady else "all frames"
        if target_gpu:
            print(
                f"  GPU ({tag}, n={len(target_gpu)}/{len(gpu_all)}): "
                f"median {pct(target_gpu, 0.50):.2f} ms, p95 {pct(target_gpu, 0.95):.2f} ms, "
                f"p99 {pct(target_gpu, 0.99):.2f} ms, max {max(target_gpu):.2f} ms"
            )
        else:
            print("  GPU: no gpu_us timestamps recorded")
        target_cpu = cpu_steady if cpu_steady else cpu_all
        target_draws = draws_steady if draws_steady else draws_all
        if target_cpu:
            print(
                f"  render CPU (n={len(target_cpu)}): "
                f"median {pct(target_cpu, 0.50):.2f} ms, p95 {pct(target_cpu, 0.95):.2f} ms, "
                f"draws median {int(pct(target_draws, 0.50))}, max {max(target_draws)}"
            )
    else:
        print(f"  WARNING: missing {frame_csv}")
print()
PY
}

run_case() {
    local scene_tag="$1" mode_tag="$2" scale="$3" msaa="$4" hd="$5" expected_res="$6" min_frame="$7" stage_arg="$8"
    local name="${scene_tag}_${mode_tag}"
    local run_dir="$OUT_DIR/$name"
    rm -rf "$run_dir"
    mkdir -p "$run_dir/nand"
    if [ -n "$SAVE" ]; then
        mkdir -p "$run_dir/nand/title/00010000/53423445/data"
        cp "$SAVE" "$run_dir/nand/title/00010000/53423445/data/GameData.bin"
    fi
    write_settings "$run_dir/settings.toml" "$msaa" "$hd"

    local secs="${RUN_SECONDS:-105}"
    local args=(
        --disc "$DISC"
        --nand "$run_dir/nand"
        --settings "$run_dir/settings.toml"
        --mute
        --timeout "$secs"
        --frame-log "$run_dir/frames.csv"
    )
    unset SB4_STAGE_ANYWHERE
    if [ -n "$SAVE" ]; then
        args+=("${SAVE_SLOT1_ARGS[@]}" --stage "$stage_arg")
    else
        args+=("${EMPTY_SAVE_ARGS[@]}" --stage "${stage_arg}@f3700")
        export SB4_STAGE_ANYWHERE=1
    fi

    local is_headless=0
    local cmd_prefix=(taskset -c 0-7)
    if ! command -v taskset >/dev/null 2>&1; then
        cmd_prefix=()
    fi

    echo "[bench] running $name (${secs}s)..."
    if [ "$mode_tag" = "headless" ]; then
        is_headless=1
        args+=(--headless)
        "${cmd_prefix[@]}" "$BIN" "${args[@]}" > "$run_dir/run.log" 2>&1 || true
    else
        args+=(--background --window 1280x720 --aspect 16:9 --scale "$scale")
        if [ "$hd" = "true" ] && [ -n "$HD_PACK_DIR" ]; then
            SB4_HD_PACK="$HD_PACK_DIR" run_windowed "$BIN" "${args[@]}" > "$run_dir/run.log" 2>&1 || true
        else
            run_windowed "$BIN" "${args[@]}" > "$run_dir/run.log" 2>&1 || true
        fi
    fi

    summarize_run "$name" "$run_dir" "$expected_res" "$min_frame" "$is_headless"
}

run_scene() {
    local tag="$1" stage_arg="$2" min_frame="$3"
    run_case "$tag" "headless"        "1"   1 false ""          "$min_frame" "$stage_arg"
    run_case "$tag" "720p_msaa1"      "1"   1 false "1280x720"  "$min_frame" "$stage_arg"
    run_case "$tag" "2304x1296_msaa1" "1.8" 1 false "2304x1296" "$min_frame" "$stage_arg"
    run_case "$tag" "2304x1296_msaa4" "1.8" 4 false "2304x1296" "$min_frame" "$stage_arg"
    if [ -n "$HD_PACK_DIR" ] && [ -d "$HD_PACK_DIR" ]; then
        run_case "$tag" "2304x1296_msaa1_hd" "1.8" 1 true "2304x1296" "$min_frame" "$stage_arg"
    fi
}

if [ -n "$SAVE" ]; then
    for st in $STAGES; do
        tag="${st//:/_}"
        run_scene "$tag" "$st" 2000
    done
else
    for st in $STAGES; do
        tag="${st//:/_}"
        run_scene "$tag" "$st" 4800
    done
fi

log "=== Gate 1 benchmark complete ==="
log "Full log: $LOG_FILE"
