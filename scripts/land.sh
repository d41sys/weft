#!/usr/bin/env bash
# Merges a pull request into main once CI is green, and clears up what it leaves behind.
#   scripts/land.sh PR              merge it, unless it is of a kind the owner decides on
#   scripts/land.sh PR --owner-ok   merge it: the owner has said yes to this pull request
#   scripts/land.sh --check PR      only say which of the two it is
#   scripts/land.sh --tidy          only clear up after the pull requests already merged
# Exits 3 for a pull request that waits for the owner, 1 when something fails.
#
# The commit that was looked at is the one that is merged: a push after that stops it.
# Clearing up removes the worktree and the branch, here and on GitHub, of a merged pull request
# whose content is all in main. A worktree with work in it, or in use, stays, and so does its branch:
# start this from the main checkout, as a shell that stands in a worktree is using it.
set -euo pipefail

# What a pull request may change in the sources before the owner reads it.
MAX_LINES=200

# What draws: the goldens hold the look of a page at rest, not the pointer over it or its motion.
LOOKS='^(kit|gallery/(src|assets|locales)|examples|anim|gfx|mobile|md/src|text/fonts)/'
LOOKS+='|^core/src/(decoration|drawn|field|field_list|icon|menubar|motion|overlay|paint|popup|scroll|select|sticky|theme|themefile|vector|zoom)\.rs$'
LOOKS+='|^core/src/runtime/|^platform/src/(chrome|menu|panel|scene)'
# These count in a folder of tests too: a golden that changed is a look that changed.
PICTURES='\.(png|tree|wgsl|metal|svg|ttf|icns|ico)$'
GATE='^(\.github|\.cargo|scripts)/|(^|/)(Makefile|AGENTS\.md|CLAUDE\.md|CODEBASE-FIRST\.md|clippy\.toml|rustfmt\.toml|\.gitignore|build\.rs)$|^gallery/src/looks\.rs$'
DEPS='(^|/)(Cargo\.(toml|lock)|deny\.toml|rust-toolchain\.toml)$'
UNTRUSTED='^(core/src/(image|icon)|md/src/html|platform/src/.*clipboard|platform/src/heic|fuzz/)'
TESTS='(^|/)(tests|benches)/|(^|/)tests\.rs$|\.weft$'

die() { echo "land: $*" >&2; exit 1; }

# Why the change from $1 to $2 waits for the owner, a reason a line; nothing when it does not.
reasons() {
  local range="$1...$2" files patch lines gone
  files=$(git diff --no-renames --name-only "$range")
  [ -n "$files" ] || { echo "it changes nothing"; return; }
  patch=$(git diff --no-renames --unified=0 "$range" -- '*.rs' | grep -E '^[-+]' | grep -vE '^(\+\+\+|---) ' || true)
  first() { grep -E "$1" <<<"$files" | head -1 || true; }
  local f
  f=$(grep -vE "$TESTS" <<<"$files" | grep -E "$LOOKS" | head -1 || true)
  f=${f:-$(first "$PICTURES")}
  [ -z "$f" ] || echo "it can change how something looks or moves: $f"
  f=$(first "$DEPS");      [ -z "$f" ] || echo "it changes the dependencies or the manifests: $f"
  f=$(first "$GATE");      [ -z "$f" ] || echo "it changes the gate or the rules: $f"
  f=$(first "$UNTRUSTED"); [ -z "$f" ] || echo "it changes how untrusted input is read: $f"
  ! grep -qE '\bunsafe\b' <<<"$patch" || echo "it changes unsafe code"
  ! grep -qE '^\+.*\b(remove_file|remove_dir|remove_dir_all|set_len|truncate\(true\))' <<<"$patch" || echo "it adds code that deletes files"
  gone=$(git diff --no-renames --diff-filter=D --name-only "$range" | grep -E "$TESTS" | head -1 || true)
  if [ -n "$gone" ]; then
    echo "it deletes a test: $gone"
  elif [ "$(grep -cE '^-\s*#\[test\]' <<<"$patch" || true)" -gt "$(grep -cE '^\+\s*#\[test\]' <<<"$patch" || true)" ]; then
    echo "it has fewer tests than before"
  fi
  ! grep -qE '^\+\s*#!?\[(cfg_attr\(.*)?(ignore|allow|expect)\b' <<<"$patch" || echo "it ignores a test or allows a lint"
  lines=$(git diff --no-renames --numstat "$range" | awk -F'\t' -v t="$TESTS" '$3 !~ t && $3 !~ /\.md$/ { n += $1 + $2 } END { print n + 0 }')
  [ "$lines" -le "$MAX_LINES" ] || echo "it changes $lines lines of source, more than $MAX_LINES"
}

in_main() { [ "$(git merge-tree --write-tree origin/main "$1" 2>/dev/null | head -1)" = "$(git rev-parse 'origin/main^{tree}')" ]; }

# Why the worktree $1 stays; nothing when it can go.
kept() {
  local lost cwd
  lost=$(git -C "$1" status --porcelain --ignored | grep -vE '^!! (.*/)?(target/|dist/|\.DS_Store|[^/]*\.actual\.(png|tree))$' | head -1 || true)
  [ -z "$lost" ] || { echo "has files that are nowhere else: ${lost:3}"; return; }
  # lsof exits 1 for a process it may not look into.
  cwd=$( (lsof -w -d cwd -Fn 2>/dev/null || true) | sed -n 's/^n//p')
  ! awk -v d="$1" '$0 == d || index($0, d "/") == 1 { f = 1 } END { exit !f }' <<<"$cwd" || echo "is in use"
}

tidy() {
  local here merged open branch oid tree why main_tree
  git fetch -q --prune origin
  open=$(gh pr list --state open --limit 500 --json headRefName -q '.[].headRefName')
  here=$(git for-each-ref --format='%(refname)' refs/heads refs/remotes/origin | sed -E 's#^refs/(heads|remotes/origin)/##')
  merged=$(gh pr list --state merged --base main --limit 200 --json headRefName,isCrossRepository \
    -q '.[] | select(.isCrossRepository | not) | .headRefName' | sort -u)
  # Only what is still here: asking git about every old name takes minutes on a busy Mac.
  merged=$(grep -xF -- "$here" <<<"$merged" || true)
  main_tree=$(git worktree list --porcelain | sed -n '1s/^worktree //p')
  # The worktree this was started from may be the one that goes.
  cd "$main_tree"
  while IFS= read -r branch; do
    if [ -z "$branch" ] || [ "$branch" = main ] || grep -qxF -- "$branch" <<<"$open"; then continue; fi
    if oid=$(git rev-parse -q --verify "refs/heads/$branch"); then
      in_main "$oid" || { echo "kept    $branch: has commits that are not in main"; continue; }
      tree=$(git worktree list --porcelain | awk -v b="branch refs/heads/$branch" '/^worktree /{ w = substr($0, 10) } $0 == b { print w }')
      if [ -n "$tree" ]; then
        if [ "$tree" = "$main_tree" ]; then why="is the main checkout"; else why=$(kept "$tree"); fi
        [ -z "$why" ] || { echo "kept    $branch: $tree $why"; continue; }
        git worktree remove "$tree" || { echo "kept    $branch: $tree could not be removed"; continue; }
        echo "removed $tree"
      fi
      git update-ref -d "refs/heads/$branch" "$oid"
      echo "removed $branch"
    fi
    if oid=$(git rev-parse -q --verify "refs/remotes/origin/$branch") && in_main "$oid"; then
      # The lease refuses when someone pushed to it since the fetch.
      if git push -q --force-with-lease="refs/heads/$branch:$oid" origin ":refs/heads/$branch"; then
        echo "removed $branch on GitHub"
      else
        echo "kept    $branch on GitHub: it changed meanwhile"
      fi
    fi
  done <<<"$merged"
}

pr='' mode=land owner=no
for arg in "$@"; do
  case $arg in
    --tidy) mode=tidy ;;
    --check) mode=check ;;
    --owner-ok) owner=yes ;;
    *[!0-9]* | '') die "unknown argument '$arg'; see the top of $0" ;;
    *) pr=$arg ;;
  esac
done
cd "$(git -C "$(dirname "$0")" rev-parse --show-toplevel)"
if [ "$mode" = tidy ]; then tidy; exit; fi
[ -n "$pr" ] || die "which pull request? see the top of $0"

read -r state base draft fork oid < <(gh pr view "$pr" --json state,baseRefName,isDraft,isCrossRepository,headRefOid \
  -q '[.state, .baseRefName, .isDraft, .isCrossRepository, .headRefOid] | map(tostring) | join(" ")') || die "no pull request #$pr"
[ "$state" = OPEN ] || die "#$pr is $state"
[ "$base" = main ] || die "#$pr goes into $base, not main"
[ "$draft" = false ] || die "#$pr is a draft"
git fetch -q origin main "refs/pull/$pr/head"
git cat-file -e "$oid^{commit}" 2>/dev/null || die "#$pr changed meanwhile; run this again"

why=$(reasons origin/main "$oid")
[ "$fork" = false ] || why="it comes from a fork"$'\n'"$why"
if [ -n "$why" ]; then
  echo "#$pr waits for the owner:"
  sed '/^$/d; s/^/  - /' <<<"$why"
  if [ "$owner" = no ] || [ "$mode" = check ]; then exit 3; fi
  echo "The owner said yes."
else
  echo "#$pr can be merged when CI is green."
fi
[ "$mode" = land ] || exit 0

# The wait can be an hour: the network may drop, and a check may not have started yet.
tries=0
until gh pr checks "$pr" --required --watch --fail-fast --interval 30 >/dev/null; do
  red=$(gh pr checks "$pr" --required --json name,bucket \
    -q '[.[] | select(.bucket == "fail" or .bucket == "cancel") | .name] | join(", ")' || true)
  [ -z "$red" ] || die "#$pr: red in CI: $red"
  tries=$((tries + 1))
  [ "$tries" -lt 10 ] || die "#$pr: CI cannot be read (gh pr checks $pr)"
  sleep "${LAND_RETRY_SECONDS:-30}"
done
# Not failed is not passed: GitHub merges over a check that was skipped or ended with no verdict.
other=$(gh pr checks "$pr" --required --json name,bucket \
  -q '[.[] | select(.bucket != "pass") | .name] | join(", ")') || die "#$pr: CI cannot be read (gh pr checks $pr)"
[ -z "$other" ] || die "#$pr: not passed in CI: $other"
gh pr merge "$pr" --merge --match-head-commit "$oid" || die "#$pr was not merged"
echo "merged #$pr"
tidy
