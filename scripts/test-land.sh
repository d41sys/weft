#!/usr/bin/env bash
# Tests scripts/land.sh on throwaway repositories, with a `gh` that answers from files.
# Neither GitHub nor this checkout is touched.
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
tmp=$(cd "$(mktemp -d)" && pwd -P)
trap 'rm -rf "$tmp"' EXIT
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_SYSTEM=/dev/null
export GIT_AUTHOR_NAME=t GIT_AUTHOR_EMAIL=t@t GIT_COMMITTER_NAME=t GIT_COMMITTER_EMAIL=t@t
unset GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE
export LAND_RETRY_SECONDS=0 FAKE="$tmp/gh" PATH="$tmp/bin:$PATH"
mkdir -p "$tmp/bin" "$FAKE"
failed=0

cat >"$tmp/bin/gh" <<'GH'
#!/usr/bin/env bash
case "$1 $2 $*" in
  "pr list "*"--state open"*) cat "$FAKE/open" ;;
  "pr list "*"--state merged"*) cat "$FAKE/merged" ;;
  "pr view "*) cat "$FAKE/view" ;;
  "pr checks "*--json*) jq -r "${@: -1}" "$FAKE/buckets" ;;
  "pr checks "*)
    if [ -s "$FAKE/drops" ]; then sed -i.bak 1d "$FAKE/drops"; exit 1; fi
    [ ! -x "$FAKE/while-waiting" ] || "$FAKE/while-waiting"; exit "$(cat "$FAKE/checks")" ;;
  "pr merge "*)
    want=$(sed 's/.*--match-head-commit \([0-9a-f]*\).*/\1/' <<<"$*")
    [ "$want" = "$(git ls-remote origin refs/pull/1/head | cut -f1)" ] || { echo "head changed" >&2; exit 1; }
    git update-ref refs/tmp/m "$(git commit-tree "$(git merge-tree --write-tree origin/main "$want" | head -1)" -p origin/main -p "$want" -m merge)"
    git push -q origin refs/tmp/m:refs/heads/main
    echo feat/a >>"$FAKE/merged" ;;
  *) echo "unexpected: gh $*" >&2; exit 1 ;;
esac
GH
chmod +x "$tmp/bin/gh"

# A repository with a main, and a pull request #1 of the branch feat/a in the worktree $wt.
fresh() {
  cd "$tmp"
  rm -rf "${tmp:?}/repo" "$tmp/origin" "$tmp/wt" "${FAKE:?}"/*
  repo="$tmp/repo" wt="$tmp/wt/a"
  git init -q --bare -b main "$tmp/origin"
  git init -q -b main "$repo"
  cd "$repo"
  git remote add origin "$tmp/origin"
  mkdir -p scripts core/src core/tests kit/src docs
  cp "$here/land.sh" scripts/
  printf '/target\n.env\n' >.gitignore
  printf 'fn a() {}\n' | tee core/src/list.rs core/src/theme.rs >kit/src/button.rs
  printf '#[test]\nfn t() {}\n#[test]\nfn u() {}\n' >core/tests/list.rs
  echo hello >docs/a.md
  echo '[package]' >Cargo.toml
  git add -A && git commit -qm base && git push -q origin main
  git worktree add -q -b feat/a "$wt"
  : >"$FAKE/open"; : >"$FAKE/merged"; echo '[{"name":"check","bucket":"pass"},{"name":"web","bucket":"pass"}]' >"$FAKE/buckets"; echo 0 >"$FAKE/checks"
}

# Commits what is in the worktree and makes it the head of the pull request.
push() {
  git -C "$wt" add -A
  git -C "$wt" commit -qm change
  git -C "$wt" push -q origin feat/a feat/a:refs/pull/1/head
  echo "OPEN main false false $(git -C "$wt" rev-parse HEAD)" >"$FAKE/view"
}

# land ARGS...: runs it, and leaves its output in $out and its exit status in $code.
land() { code=0; out=$(scripts/land.sh "$@" 2>&1) || code=$?; }

is() {
  if [ "$2" = "$3" ]; then return; fi
  echo "FAILED: $1: expected '$2', got '$3'"; echo "    ${out//$'\n'/$'\n'    }"; failed=1
}
says() { grep -qF -- "$2" <<<"$out" || { echo "FAILED: $1: no '$2' in"; echo "    ${out//$'\n'/$'\n'    }"; failed=1; }; }
there() { if git -C "$repo" rev-parse -q --verify "$1" >/dev/null; then echo yes; else echo no; fi; }
on_github() { git -C "$repo" ls-remote --heads origin feat/a | wc -l | tr -d ' '; }

# waits NAME REASON: the change in the worktree is one the owner decides on, for that reason alone.
waits() {
  push; land --check 1
  is "$1" 3 "$code"; says "$1" "$2"; is "$1: reasons" 1 "$(grep -c '^  - ' <<<"$out" || true)"
}

fresh; echo more >>"$wt/docs/a.md"; push; land --check 1; is "docs" 0 "$code"
fresh; echo 'fn b() {}' >>"$wt/core/src/list.rs"; push; land --check 1; is "small fix" 0 "$code"
fresh; printf '#[test]\nfn v() {}\n' >>"$wt/core/tests/list.rs"; push; land --check 1; is "new test" 0 "$code"
fresh; seq 300 | sed 's/.*/\/\/ &/' >>"$wt/core/tests/list.rs"; push; land --check 1; is "long test" 0 "$code"

fresh; mkdir "$wt/kit/tests"; echo 'fn b() {}' >"$wt/kit/tests/a.rs"; push; land --check 1; is "a test of a component" 0 "$code"

fresh; echo 'fn b() {}' >>"$wt/kit/src/button.rs"; waits "a component" "looks or moves"
fresh; echo 'fn b() {}' >>"$wt/core/src/theme.rs"; waits "the theme" "looks or moves"
fresh; mkdir -p "$wt/core/tests/snapshots"; echo x >"$wt/core/tests/snapshots/a.tree"; waits "a golden" "looks or moves"
fresh; git -C "$wt" mv kit/src/button.rs core/src/button.rs; waits "a file moved out of the kit" "looks or moves"
fresh; echo 'a = "1"' >>"$wt/Cargo.toml"; waits "a dependency" "dependencies"
fresh; echo '#' >>"$wt/scripts/land.sh"; waits "this script" "the gate"
fresh; echo 'fn b() { unsafe { c() } }' >>"$wt/core/src/list.rs"; waits "unsafe" "unsafe code"
fresh; echo 'fn b() { std::fs::remove_dir_all(p) }' >>"$wt/core/src/list.rs"; waits "deleting files" "deletes files"
fresh; seq 201 | sed 's/.*/\/\/ &/' >>"$wt/core/src/list.rs"; waits "a long change" "201 lines"
fresh; printf '#[test]\nfn t() {}\n' >"$wt/core/tests/list.rs"; waits "a test cut" "fewer tests"
fresh; rm "$wt/core/tests/list.rs"; waits "a test file deleted" "deletes a test"
fresh; printf '#[ignore]\n#[test]\nfn v() {}\n' >>"$wt/core/tests/list.rs"; waits "a test ignored" "ignores a test"

# Merged, and nothing of it left: started from its own worktree too, when no shell stands there.
fresh; echo more >>"$wt/docs/a.md"; push; mkdir "$wt/target"; echo x >"$wt/target/x"
code=0; out=$("$wt/scripts/land.sh" 1 2>&1) || code=$?
is "land" 0 "$code"; is "land: worktree" no "$([ -e "$wt" ] && echo yes || echo no)"
is "land: branch" no "$(there refs/heads/feat/a)"; is "land: on GitHub" 0 "$(on_github)"
is "land: main has it" more "$(git show origin/main:docs/a.md | tail -1)"

fresh; echo 'fn b() {}' >>"$wt/kit/src/button.rs"; push; base=$(git rev-parse origin/main)
land 1; is "no yes from the owner" 3 "$code"; git fetch -q; is "not merged" "$base" "$(git rev-parse origin/main)"
land 1 --owner-ok; is "owner said yes" 0 "$code"; is "owner: branch" no "$(there refs/heads/feat/a)"

fresh; echo more >>"$wt/docs/a.md"; push; echo 1 >"$FAKE/checks"; sed -i.bak 's/"web","bucket":"pass"/"web","bucket":"fail"/' "$FAKE/buckets"; base=$(git rev-parse origin/main)
land 1; is "red CI" 1 "$code"; says "red CI" "red in CI: web"; git fetch -q; is "red CI: not merged" "$base" "$(git rev-parse origin/main)"

# A check that is not red has not passed for that: one that was skipped or neutral is `skipping`.
for bucket in skipping cancel pending; do
  fresh; echo more >>"$wt/docs/a.md"; push; base=$(git rev-parse origin/main)
  sed -i.bak "s/\"check\",\"bucket\":\"pass\"/\"check\",\"bucket\":\"$bucket\"/" "$FAKE/buckets"
  land 1; is "$bucket in CI" 1 "$code"; says "$bucket in CI" "not passed in CI: check"
  git fetch -q; is "$bucket in CI: not merged" "$base" "$(git rev-parse origin/main)"
done

fresh; echo more >>"$wt/docs/a.md"; push; printf '1\n2\n' >"$FAKE/drops"; land 1; is "the network drops twice" 0 "$code"
fresh; echo more >>"$wt/docs/a.md"; push; echo 1 >"$FAKE/checks"; land 1; is "CI cannot be read" 1 "$code"; says "CI cannot be read" "cannot be read"

# A push while CI runs was never looked at.
fresh; echo more >>"$wt/docs/a.md"; push; base=$(git rev-parse origin/main)
printf '#!/bin/sh\ncd "%s" && echo x >>kit/src/button.rs && git commit -qam late && git push -q origin feat/a:refs/pull/1/head\n' "$wt" >"$FAKE/while-waiting"
chmod +x "$FAKE/while-waiting"; land 1; is "a late push" 1 "$code"; git fetch -q; is "late: not merged" "$base" "$(git rev-parse origin/main)"

for bad in "MERGED main false false" "OPEN other false false" "OPEN main true false"; do
  fresh; echo more >>"$wt/docs/a.md"; push; echo "$bad $(git -C "$wt" rev-parse HEAD)" >"$FAKE/view"
  land 1; is "$bad" 1 "$code"
done
fresh; echo more >>"$wt/docs/a.md"; push; echo "OPEN main false true $(git -C "$wt" rev-parse HEAD)" >"$FAKE/view"
land 1; is "a fork" 3 "$code"

# What the clearing up leaves alone. merged: feat/a is merged, and its worktree still here.
merged() {
  fresh; echo more >>"$wt/docs/a.md"; push
  git push -q origin feat/a:main; echo feat/a >"$FAKE/merged"
}
stays() { land --tidy; is "$1" 0 "$code"; is "$1: branch" yes "$(there refs/heads/feat/a)"; is "$1: worktree" yes "$([ -e "$wt" ] && echo yes || echo no)"; }
merged; echo x >"$wt/new.rs"; stays "a file not committed"; says "a file not committed" "new.rs"
merged; echo x >"$wt/.env"; stays "an ignored file that is not a build"; says "ignored file" ".env"
merged; echo x >>"$wt/docs/a.md"; git -C "$wt" commit -qam later; stays "a commit after the merge"; says "later commit" "not in main"
merged; echo feat/a >"$FAKE/open"; stays "a pull request open again"
merged; : >"$FAKE/merged"; stays "a branch just made from main"
merged; (cd "$wt" && exec /bin/sleep 60) & sleeper=$!; sleep 1; stays "a worktree in use"; says "in use" "is in use"
kill "$sleeper"; wait "$sleeper" 2>/dev/null || true
land --tidy; is "no longer in use" no "$(there refs/heads/feat/a)"
merged; git -C "$repo" worktree remove "$wt"; git checkout -q feat/a; land --tidy
is "the main checkout" yes "$(there refs/heads/feat/a)"; says "the main checkout" "is the main checkout"

[ "$failed" = 0 ] || exit 1
echo "land.sh: all cases pass"
