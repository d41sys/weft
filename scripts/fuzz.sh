#!/usr/bin/env bash
# Runs every fuzz target of fuzz/ for a time: scripts/fuzz.sh [SECONDS]
# Goes on to the others when one fails, and fails at the end. What broke it is in fuzz/artifacts.
# Needs cargo-fuzz and the nightly toolchain below.
set -euo pipefail
cd "$(dirname "$0")/.."

seconds="${1:-60}"
nightly=nightly-2026-12-13
seeds="$(mktemp -d)"
trap 'rm -rf "$seeds"' EXIT

# Real files to start from: from nothing a run seldom gets past the first bytes of a format.
mkdir -p "$seeds"/{images,svg,markdown,clipboard}
cp core/tests/fixtures/*.{webp,heic,jpg} gallery/assets/swatch.* "$seeds/images"
cp kit/src/brand_marks/*.svg "$seeds/svg"
cp ./*.md docs/*.md "$seeds/markdown"
cp gallery/web/index.html "$seeds/clipboard"
printf '%s' '{\rtf1\ansi\deff0{\fonttbl{\f0 Times;}}\f0\fs24 Hello {\b world} \'"'"'e9 \u8364?\par}' > "$seeds/clipboard/hello.rtf"

# The versions the apps are built with, and not the newest there are.
cp Cargo.lock fuzz/Cargo.lock

failed=()
for target in $(cargo "+$nightly" fuzz list); do
  echo "== $target, $seconds s"
  mkdir -p "fuzz/corpus/$target"
  cargo "+$nightly" fuzz run "$target" "fuzz/corpus/$target" "$seeds/$target" -- \
    -max_total_time="$seconds" -max_len=65536 -timeout=10 -rss_limit_mb=2048 -print_final_stats=1 ||
    failed+=("$target")
done
if ((${#failed[@]})); then
  echo "failed: ${failed[*]}"
  exit 1
fi
