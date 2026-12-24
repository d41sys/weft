# Shared by the bundle-*.sh scripts, which source it: the folder everything is made in, the
# version, and the check that a release build leaves the environment variables of development
# alone. Not run by itself.

cd "$(dirname "$0")/.."

target="${CARGO_TARGET_DIR:-target}"
dist="${WEFT_DIST:-dist}"
version="$(awk '/^\[workspace.package\]/ { on = 1 } on && /^version/ { gsub(/[^0-9.]/, "", $3); print $3; exit }' Cargo.toml)"
app_id="dev.weft.gallery"
mkdir -p "$dist"

# A release build reads none of the variables that steer a debug one (WEFT_FRAME_TRACE,
# WEFT_FONTS, WEFT_SELF_DRIVE, ...): `weft_base::dev` turns them off unless the build has
# debug assertions or the `dev-env` feature. This runs the built program through a small script,
# with no window and no GPU, with one of them set, and says whether it was obeyed. `$1` is the
# program.
check_release_ignores_dev_env() {
  probe="$(mktemp -d)"
  echo "expect page-structure w > 600" > "$probe/probe.weft"
  if ! WEFT_FRAME_TRACE="$probe/trace" "$1" --script "$probe/probe.weft" >/dev/null; then
    echo "error: the built program does not run its own first page" >&2
    rm -rf "$probe"
    return 1
  fi
  if [ -s "$probe/trace" ]; then
    echo "error: the release build wrote a frame trace for WEFT_FRAME_TRACE" >&2
    rm -rf "$probe"
    return 1
  fi
  rm -rf "$probe"
  echo "checked: the release build runs a script headless and ignores WEFT_FRAME_TRACE"
}
