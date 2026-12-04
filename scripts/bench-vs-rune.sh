#!/usr/bin/env bash
# Reproducible head-to-head benchmark harness: d41sys/weft vs anomalyco/rune.
#
# Measures on the current machine:
#   1. Cold start time (process launch -> first completed GPU pixels, median of 5 runs)
#   2. 6,000-message scroll frame times (mean, p50, p95, p99, max CPU ms)
#   3. Steady & peak physical memory footprint (macOS phys_footprint / Linux VmRSS/VmHWM)
#   4. Release binary size (MB, stripped and unstripped)
#   5. Incremental compile time (touching app view source -> cargo check & cargo build)
#   6. Native release dependency closure & [patch.crates-io] count
#
# Usage:
#   bash scripts/bench-vs-rune.sh [/path/to/rune]

set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
RUNE_DIR="${1:-/tmp/rune-bench}"
RUNS="${BENCH_RUNS:-5}"

cd "$ROOT"

echo "=== Environment ==="
echo "Date: $(date -u +%Y-%m-%dT%H:%M:%SZ)"
echo "OS: $(sw_vers -productName 2>/dev/null || uname -s) $(sw_vers -productVersion 2>/dev/null || uname -r)"
echo "CPU: $(sysctl -n machdep.cpu.brand_string 2>/dev/null || lscpu | grep 'Model name' | sed 's/.*: *//')"
echo "RAM: $(( $(sysctl -n hw.memsize 2>/dev/null || echo 0) / 1024 / 1024 / 1024 )) GB"
echo "Rust: $(rustc --version)"
echo "Weft commit: $(git rev-parse --short HEAD) ($(git branch --show-current))"
if [ -d "$RUNE_DIR/.git" ]; then
    echo "Rune commit: $(git -C "$RUNE_DIR" rev-parse --short HEAD)"
fi

echo ""
echo "=== Building Weft release binaries ==="
cargo build --offline --release -p weft-hello
cargo build --offline --release -p weft-gallery --example bench_chat
cargo build --offline --release -p weft-gallery
cargo build --offline --release -p weft-core --example long

if [ -d "$RUNE_DIR" ]; then
    echo ""
    echo "=== Ensuring Rune release binaries ==="
    if [ ! -x "$RUNE_DIR/target/release/examples/scroll_bench" ]; then
        RUSTUP_TOOLCHAIN=stable CARGO_INCREMENTAL=0 cargo build \
            --manifest-path "$RUNE_DIR/Cargo.toml" --release \
            -p rune-kit --example scroll_bench --features "markdown frame-profile"
    fi
    if [ ! -x "$RUNE_DIR/target/release/hello" ]; then
        RUSTUP_TOOLCHAIN=stable CARGO_INCREMENTAL=0 cargo build \
            --manifest-path "$RUNE_DIR/Cargo.toml" --release -p hello
    fi
fi

echo ""
echo "=== 1. Cold Start -> First Pixels (median of $RUNS warm-cache process launches) ==="
python3 - "$ROOT" "$RUNE_DIR" "$RUNS" <<'PY'
import json, os, statistics, subprocess, sys, tempfile, time

root, rune_dir, runs = sys.argv[1], sys.argv[2], int(sys.argv[3])

def run_timed(cmd):
    t0 = time.perf_counter()
    p = subprocess.run(
        ["/usr/bin/time", "-l", *cmd],
        capture_output=True,
        text=True,
        check=True,
        timeout=15,
    )
    dt_ms = (time.perf_counter() - t0) * 1000.0
    rss = peak = 0
    for line in p.stderr.splitlines():
        if "maximum resident set size" in line:
            rss = int(line.strip().split()[0])
        elif "peak memory footprint" in line:
            peak = int(line.strip().split()[0])
    return dt_ms, rss / (1024 * 1024), peak / (1024 * 1024), p.stdout.strip()

def bench_launch(name, cmd_fn):
    # 1 warmup + N measured runs
    rows = []
    for i in range(runs + 1):
        with tempfile.NamedTemporaryFile(suffix=".png", delete=False) as tf:
            snap = tf.name
        try:
            dt, rss, peak, out = run_timed(cmd_fn(snap))
            if i > 0:
                rows.append((dt, rss, peak, out))
        except subprocess.TimeoutExpired:
            print(f"{name:36s} TIMEOUT (>15s; requires active interactive display)")
            return
        finally:
            if os.path.exists(snap):
                os.unlink(snap)
    med_dt = statistics.median(r[0] for r in rows)
    med_rss = statistics.median(r[1] for r in rows)
    med_peak = statistics.median(r[2] for r in rows)
    print(f"{name:36s} wall_ms={med_dt:7.1f}  rss_mib={med_rss:6.1f}  peak_foot_mib={med_peak:6.1f}")
    if rows and rows[0][3].startswith("{"):
        print(f"  sample json: {rows[0][3]}")

bench_launch("weft hello (47-line facade, snap)", lambda s: [f"{root}/target/release/weft-hello", "--snap", s])
bench_launch("weft bench_chat (6k md, 1520x1600)", lambda _: [f"{root}/target/release/examples/bench_chat", "--rows", "6000", "--first-pixels"])
bench_launch("weft examples/long (6k rows, snap)", lambda s: [f"{root}/target/release/examples/long", "--rows", "6000", "--snap", s])
bench_launch("weft gallery (full showcase, snap)", lambda s: [f"{root}/target/release/weft-gallery", "--snap", s])
if os.path.exists(f"{rune_dir}/target/release/hello"):
    bench_launch("rune hello (2 elems, 640x400, snap)", lambda s: [f"{rune_dir}/target/release/hello", "--snap", s, "--scene", "on"])
PY

echo ""
echo "=== 2. 6,000-Message Scroll Frame CPU & Physical Footprint ==="
echo "--- Weft bench_chat (6,000 rich Markdown messages, 12 px/frame @ 120 Hz, 480 frames) ---"
"$ROOT/target/release/examples/bench_chat" --rows 6000 --frames 480 --step 12
echo "--- Weft bench_chat (6,000 rich Markdown messages, 120 px/frame fast fling @ 120 Hz, 480 frames) ---"
"$ROOT/target/release/examples/bench_chat" --rows 6000 --frames 480 --step 120
echo "--- Weft examples/long (6,000 rows, full top-to-bottom-to-top + 200 streaming appends) ---"
"$ROOT/target/release/examples/long" --rows 6000 --bench

if [ -x "$RUNE_DIR/target/release/examples/scroll_bench" ]; then
    for wl in markdown list card; do
        echo "--- Rune scroll_bench --workload $wl (12 px/frame @ 120 Hz, 480 frames) ---"
        /usr/bin/time -l "$RUNE_DIR/target/release/examples/scroll_bench" --workload "$wl" --frames 480 --fps 120 2>&1 \
            | grep -E 'elements|rune-scroll-profile|maximum resident|peak memory footprint'
    done
fi

echo ""
echo "=== 3. Release Binary Sizes ==="
python3 - "$ROOT" "$RUNE_DIR" <<'PY'
import os, shutil, subprocess, sys, tempfile

root, rune_dir = sys.argv[1], sys.argv[2]
bins = [
    ("weft hello (47-line facade, stripped)", f"{root}/target/release/weft-hello", False),
    ("weft bench_chat (6k md, stripped)", f"{root}/target/release/examples/bench_chat", False),
    ("weft examples/long (stripped)", f"{root}/target/release/examples/long", False),
    ("weft-gallery (full kit+md, stripped)", f"{root}/target/release/weft-gallery", False),
]
if os.path.exists(f"{rune_dir}/target/release/examples/scroll_bench"):
    bins.append(("rune scroll_bench", f"{rune_dir}/target/release/examples/scroll_bench", True))
if os.path.exists(f"{rune_dir}/target/release/hello"):
    bins.append(("rune hello", f"{rune_dir}/target/release/hello", True))

for label, path, also_strip in bins:
    raw_mb = os.path.getsize(path) / (1024 * 1024)
    if also_strip:
        with tempfile.NamedTemporaryFile(delete=False) as tf:
            tmp = tf.name
        try:
            shutil.copyfile(path, tmp)
            subprocess.run(["strip", tmp], check=True)
            stripped_mb = os.path.getsize(tmp) / (1024 * 1024)
            print(f"{label:40s} raw={raw_mb:5.2f} MiB  stripped={stripped_mb:5.2f} MiB")
        finally:
            os.unlink(tmp)
    else:
        print(f"{label:40s} stripped={raw_mb:5.2f} MiB")
PY

echo ""
echo "=== 4. Incremental Compile Time (touch view source -> cargo check & release rebuild) ==="
python3 - "$ROOT" "$RUNE_DIR" <<'PY'
import os, subprocess, sys, time

root, rune_dir = sys.argv[1], sys.argv[2]

def time_cmd(cmd, env=None):
    t0 = time.perf_counter()
    subprocess.run(cmd, env=env, check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    return time.perf_counter() - t0

def touch_and_time(label, src_path, cmd, env=None):
    # Warmup build so only the leaf crate recompiles
    time_cmd(cmd, env)
    times = []
    for _ in range(3):
        os.utime(src_path, None)
        times.append(time_cmd(cmd, env))
    times.sort()
    print(f"{label:46s} median={times[1]:.2f}s  runs={[round(t, 2) for t in times]}")

env_weft = dict(os.environ)
env_weft["CARGO_PROFILE_DEV_DEBUG"] = "0"
touch_and_time(
    "weft hello (incremental cargo check)",
    f"{root}/examples/hello/src/main.rs",
    ["cargo", "check", "--offline", "-p", "weft-hello"],
    env_weft,
)
touch_and_time(
    "weft hello (incremental dev build)",
    f"{root}/examples/hello/src/main.rs",
    ["cargo", "build", "--offline", "-p", "weft-hello"],
    env_weft,
)
touch_and_time(
    "weft bench_chat (incremental cargo check)",
    f"{root}/gallery/examples/bench_chat.rs",
    ["cargo", "check", "--offline", "-p", "weft-gallery", "--example", "bench_chat"],
    env_weft,
)
touch_and_time(
    "weft bench_chat (incremental dev build)",
    f"{root}/gallery/examples/bench_chat.rs",
    ["cargo", "build", "--offline", "-p", "weft-gallery", "--example", "bench_chat"],
    env_weft,
)

if os.path.exists(f"{rune_dir}/examples/hello/src/main.rs") and not os.environ.get("BENCH_SKIP_RUNE_INC"):
    env_rune = dict(os.environ)
    env_rune["RUSTUP_TOOLCHAIN"] = "stable"
    env_rune["CARGO_PROFILE_DEV_DEBUG"] = "0"
    touch_and_time(
        "rune hello (incremental cargo check)",
        f"{rune_dir}/examples/hello/src/main.rs",
        ["cargo", "check", "--offline", "--manifest-path", f"{rune_dir}/Cargo.toml", "-p", "hello"],
        env_rune,
    )
    touch_and_time(
        "rune hello (incremental dev build)",
        f"{rune_dir}/examples/hello/src/main.rs",
        ["cargo", "build", "--offline", "--manifest-path", f"{rune_dir}/Cargo.toml", "-p", "hello"],
        env_rune,
    )
PY

echo ""
echo "=== 5. Dependency Closure & Zero-Patch Hygiene ==="
weft_hello_deps=$(cargo tree -p weft-hello -e normal --prefix none | awk '{print $1, $2}' | sort -u | wc -l | tr -d ' ')
weft_core_deps=$(cargo tree -p weft -e normal --prefix none | awk '{print $1, $2}' | sort -u | wc -l | tr -d ' ')
weft_gal_deps=$(cargo tree -p weft-gallery -e normal --prefix none | awk '{print $1, $2}' | sort -u | wc -l | tr -d ' ')
weft_patches=$(grep -c '^\[patch\.crates-io\]' "$ROOT/Cargo.toml" || true)
echo "Weft hello normal release deps:   $weft_hello_deps ([patch.crates-io] sections: $weft_patches)"
echo "Weft facade normal release deps:  $weft_core_deps ([patch.crates-io] sections: $weft_patches)"
echo "Weft gallery normal release deps: $weft_gal_deps ([patch.crates-io] sections: $weft_patches)"
if [ -d "$RUNE_DIR" ]; then
    rune_hello_deps=$(RUSTUP_TOOLCHAIN=stable cargo tree --manifest-path "$RUNE_DIR/Cargo.toml" -p hello -e normal --prefix none | awk '{print $1, $2}' | sort -u | wc -l | tr -d ' ')
    rune_patches=$(awk '/^\[patch\.crates-io\]/{flag=1;next}/^\[/{flag=0}flag && /^[a-zA-Z0-9_-]+[[:space:]]*=/{c++}END{print c+0}' "$RUNE_DIR/Cargo.toml")
    echo "Rune hello normal release deps:   $rune_hello_deps ([patch.crates-io] entries: $rune_patches)"
fi
