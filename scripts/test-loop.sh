#!/usr/bin/env bash
# Runs test binaries over and over to find a crash that shows up now and then.
#   scripts/test-loop.sh RUNS THREADS BINARY...
# THREADS is a number for `--test-threads`, or `default`. A run that fails has its output and, for
# a signal, a backtrace of the core dump printed. Exits 1 if any run failed.
set -u
runs=$1
threads=$2
shift 2
args=()
[ "$threads" = default ] || args=(--test-threads="$threads")
ulimit -c unlimited
sudo sysctl -q -w kernel.core_pattern=/tmp/core.%e.%p || true
failed=0
for bin in "$@"; do
  bad=0
  for i in $(seq 1 "$runs"); do
    "$bin" "${args[@]}" >/tmp/run.out 2>&1
    code=$?
    if [ $code -ne 0 ]; then
      bad=$((bad + 1))
      echo "::group::$(basename "$bin") run $i exit $code"
      tail -n 40 /tmp/run.out
      for core in /tmp/core.*; do
        [ -e "$core" ] || continue
        gdb -batch -ex "thread apply all bt 30" "$bin" "$core" 2>&1 | tail -n 150
        rm -f "$core"
      done
      echo "::endgroup::"
    fi
  done
  echo "$(basename "$bin"): $bad of $runs runs failed (test threads: $threads)"
  failed=$((failed + bad))
done
[ $failed -eq 0 ]
