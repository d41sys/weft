#!/usr/bin/env bash
# App-level comparison on this Mac: Penta's `fast` build against /Applications/Tern.app.
#
#   bench/perf/app-compare.sh [--runs N] [--idle SECONDS] [--settle SECONDS] [--out DIR]
#
# Per run, one app: launch it, wait for its first window, let it settle, then read the process
# tree twice SECONDS apart (default 10). Reported per run:
#   window_ms     launch to the first on-screen window of >= 400x300 (polled every 2 ms through
#                 CGWindowList; the window exists, its content may still be painting)
#   cpu_ms_window CPU time of the process tree when that window showed
#   idle_cpu_pct  CPU of the tree over the idle seconds, % of one core
#   footprint_mib physical footprint of the tree at the end (what Activity Monitor calls Memory)
#   peak_mib      lifetime peak physical footprint, summed over the tree
#   time_peak_mib peak footprint of the root process as /usr/bin/time -l reports it
# One warmup run per app is discarded. Each app gets its own empty state directory
# (PENTA_HOME, TERN_CONFIG_DIR + TERN_DAEMON_SOCKET), so a second Tern never joins the running
# one and nothing of the user's data is read. Only processes this script started are stopped:
# the root, its descendants and, for Tern, daemons whose environment names this script's state.
# Do not touch the machine while it runs.
set -u

RUNS=3 IDLE=10 SETTLE=3
HERE=$(cd "$(dirname "$0")" && pwd)
OUT=$HERE/results/app-compare-$(date +%F)
while [ $# -gt 0 ]; do
  case $1 in
    --runs) RUNS=$2; shift 2 ;;
    --idle) IDLE=$2; shift 2 ;;
    --settle) SETTLE=$2; shift 2 ;;
    --out) OUT=$2; shift 2 ;;
    *) echo "unknown option $1" >&2; exit 2 ;;
  esac
done
PENTA_BIN=${PENTA_BIN:-$HOME/.cache/penta-run-target/fast/penta}
TERN_BIN=${TERN_BIN:-/Applications/Tern.app/Contents/MacOS/tern}
PROBE=${PROBE:-/tmp/app-probe}
WORK=$(mktemp -d /tmp/app-compare.XXXXXX)
mkdir -p "$OUT"
[ -x "$PROBE" ] && [ "$PROBE" -nt "$HERE/app-probe.swift" ] || swiftc -O "$HERE/app-probe.swift" -o "$PROBE" || exit 1

# The processes of one run: the root and its descendants, plus the new processes of the app that
# were started under this script's state (a daemon that detached from the root).
tree() { # root prefix marker before
  local root=$1 prefix=$2 marker=$3 before=$4
  ps -axo pid=,ppid=,command= | awk -v root="$root" -v prefix="$prefix" -v before=" $before " '
    { pid[NR]=$1; ppid[$1]=$2; cmd[$1]=substr($0, index($0,$3)) }
    END {
      print root
      for (p in ppid) {
        if (p == root) continue
        q = p; while (q > 1 && q != root) q = ppid[q]
        if (q == root) { print p; continue }
        if (index(before, " " p " ") == 0 && ppid[p] == 1 && index(cmd[p], prefix) == 1) print p
      }
    }' | while read -r p; do
      [ -n "$marker" ] && [ "$p" != "$root" ] && ! ps -wwE -p "$p" -o command= 2>/dev/null | grep -q "$marker" && continue
      echo "$p"
    done | paste -sd, -
}

stat() { "$PROBE" stat "$1"; }

run_one() { # app index warmup
  local app=$1 idx=$2 warm=$3 name wname bin prefix marker="" state="$WORK/$1-state"
  local -a envs
  mkdir -p "$state"
  case $app in
    penta) bin=$PENTA_BIN name=penta wname=penta prefix=$PENTA_BIN envs=(PENTA_HOME="$state") ;;
    tern) bin=$TERN_BIN name=tern wname=Tern prefix=/Applications/Tern.app/ marker="TERN_CONFIG_DIR=$state"
          envs=(TERN_CONFIG_DIR="$state" TERN_DAEMON_SOCKET="$state/daemon.sock") ;;
  esac
  local exclude before tfile=$WORK/time.$app.$idx
  exclude=$(pgrep -x "$name" | paste -sd, -)
  before=$(ps -axo pid= | tr -s ' \n' ' ')
  sleep 1 # let the machine settle after the last run
  local t0=$("$PROBE" now)
  /usr/bin/time -l -o "$tfile" env "${envs[@]}" "$bin" >/dev/null 2>"$WORK/$app.$idx.err" &
  local timepid=$!
  local seen root tw
  # The root is stopped with SIGTERM; what is left of this run's processes is killed.
  stop_run() {
    pkill -TERM -P "$timepid" 2>/dev/null; kill -TERM "${root:-$timepid}" 2>/dev/null
    for _ in $(seq 50); do kill -0 "${root:-$timepid}" 2>/dev/null || break; sleep 0.1; done
    [ -n "${root:-}" ] || return 0
    for p in $(tree "$root" "$prefix" "$marker" "$before" | tr ',' ' '); do
      [ "$p" = "$root" ] || kill -TERM "$p" 2>/dev/null
    done
    sleep 1
    for p in $(tree "$root" "$prefix" "$marker" "$before" | tr ',' ' '); do kill -KILL "$p" 2>/dev/null; done
  }
  seen=$("$PROBE" window "$wname" "${exclude:--}" 40) || { echo "$app: no window in 40 s" >&2; stop_run; wait "$timepid" 2>/dev/null; return 1; }
  tw=${seen% *} root=${seen#* }
  local pids cpu0 f1 s1 s2 t1 t2
  pids=$(tree "$root" "$prefix" "$marker" "$before")
  cpu0=$(stat "$pids" | cut -d' ' -f1)
  sleep "$SETTLE"
  pids=$(tree "$root" "$prefix" "$marker" "$before")
  s1=$(stat "$pids"); t1=$("$PROBE" now)
  sleep "$IDLE"
  pids=$(tree "$root" "$prefix" "$marker" "$before")
  s2=$(stat "$pids"); t2=$("$PROBE" now)
  local nproc=$(tr ',' '\n' <<<"$pids" | wc -l)
  stop_run
  wait "$timepid" 2>/dev/null
  local peak
  peak=$(awk '/peak memory footprint/ {print $1}' "$tfile")
  [ "$warm" = 1 ] && return 0
  awk -v app="$app" -v i="$idx" -v t0="$t0" -v tw="$tw" -v cpu0="$cpu0" -v s1="$s1" -v s2="$s2" \
      -v t1="$t1" -v t2="$t2" -v n="$nproc" -v peak="${peak:-0}" 'BEGIN {
    split(s1, a, " "); split(s2, b, " ")
    printf "%s\t%d\t%.0f\t%.0f\t%.2f\t%.1f\t%.1f\t%.1f\t%d\n", app, i, (tw - t0) * 1000, cpu0 / 1e6,
      (b[1] - a[1]) / 1e9 / (t2 - t1) * 100, b[2] / 1048576, b[3] / 1048576, peak / 1048576, n }'
}

RAW=$OUT/raw.tsv
printf 'app\trun\twindow_ms\tcpu_ms_window\tidle_cpu_pct\tfootprint_mib\tpeak_mib\ttime_peak_mib\tprocesses\n' >"$RAW"
for app in penta tern; do
  [ -x "$([ $app = penta ] && echo "$PENTA_BIN" || echo "$TERN_BIN")" ] || { echo "$app: binary not found" >&2; exit 1; }
done
for i in $(seq 0 "$RUNS"); do
  for app in penta tern; do
    if [ "$i" = 0 ]; then run_one $app 0 1; else run_one $app "$i" 0 >>"$RAW"; fi
  done
done

# Medians per app.
awk -F'\t' 'NR > 1 { n[$1]++; for (c = 3; c <= 9; c++) v[$1, c, n[$1]] = $c; apps[$1] = 1 }
  function med(app, c,   k, i, j, t, m) {
    k = n[app]; for (i = 1; i <= k; i++) a[i] = v[app, c, i]
    for (i = 1; i <= k; i++) for (j = i + 1; j <= k; j++) if (a[j] < a[i]) { t = a[i]; a[i] = a[j]; a[j] = t }
    return a[int((k + 1) / 2)] }
  END { print "| app | launch → window (ms) | CPU to window (ms) | idle CPU (% of a core) | footprint (MiB) | peak footprint (MiB) | root peak, time -l (MiB) | processes |"
        print "| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |"
        for (app in apps) printf "| %s | %.0f | %.0f | %.2f | %.1f | %.1f | %.1f | %d |\n", app, med(app,3), med(app,4), med(app,5), med(app,6), med(app,7), med(app,8), med(app,9) }' "$RAW" | tee "$OUT/summary.md"
rm -rf "$WORK"
