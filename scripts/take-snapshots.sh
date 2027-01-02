#!/usr/bin/env bash
# Puts the snapshots a red run of CI drew in the place of the goldens they did not match.
#   scripts/take-snapshots.sh [RUN]
# RUN is the id of a run of `ci`; without it, the newest one of this branch. The run has to be of
# the commit that is checked out, and that commit has to have all of `main`: CI draws a pull
# request merged with `main`, so the changes of look there would be taken too.
# Read the diff afterwards: CODEBASE-FIRST.md, "Snapshots".
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"

run=${1:-$(gh run list --workflow ci --branch "$(git branch --show-current)" --limit 1 --json databaseId -q '.[0].databaseId')}
[ -n "$run" ] || { echo "no run of ci for this branch" >&2; exit 1; }
of=$(gh run view "$run" --json headSha -q .headSha)
[ "$of" = "$(git rev-parse HEAD)" ] || { echo "run $run is of $of, not of the commit checked out" >&2; exit 1; }
git fetch -q origin main
git merge-base --is-ancestor FETCH_HEAD HEAD || { echo "main has moved on: merge it, push, and take the snapshots of that run" >&2; exit 1; }

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
gh run download "$run" --name snapshots --dir "$tmp"
mkdir "$tmp/new"
tar -xzf "$tmp/snapshots.tar.gz" -C "$tmp/new"

taken=0
while IFS= read -r file; do
  mkdir -p "$(dirname "$file")"
  mv "$tmp/new/$file" "${file/.actual./.}"
  taken=$((taken + 1))
done < <(cd "$tmp/new" && find . -type f -name '*.actual.*')
echo "$taken taken from run $run"
