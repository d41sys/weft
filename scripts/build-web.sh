#!/bin/sh
# Builds the gallery for the browser into $TARGET/web/gallery (TARGET is CARGO_TARGET_DIR, or
# `target`), ready to be served by any static file server:
#
#   scripts/build-web.sh            # a release build
#   scripts/build-web.sh debug      # a debug build, which is large and slow
#   python3 -m http.server -d target/web/gallery 8080
#
# It needs the `wasm32-unknown-unknown` target (`rustup target add wasm32-unknown-unknown`) and
# the `wasm-bindgen` command line tool, of the same version as the `wasm-bindgen` crate in
# Cargo.lock (`cargo install wasm-bindgen-cli --version <that version> --locked`). Without the tool
# this prints the commands to run, and stops.
set -eu

cd "$(dirname "$0")/.."

profile="${1:-release}"
case "$profile" in
  release) flag="--release" ;;
  debug) flag="" ;;
  *) echo "usage: $0 [release|debug]" >&2; exit 2 ;;
esac

target="${CARGO_TARGET_DIR:-target}"
out="$target/web/gallery"
wasm="$target/wasm32-unknown-unknown/$profile/weft-gallery.wasm"
version="$(awk '/^name = "wasm-bindgen"$/ { getline; gsub(/[^0-9.]/, "", $3); print $3; exit }' Cargo.lock)"

cargo build -p weft-gallery --target wasm32-unknown-unknown $flag --locked

if ! command -v wasm-bindgen >/dev/null 2>&1 || [ "$(wasm-bindgen --version | awk '{ print $2 }')" != "$version" ]; then
  cat >&2 <<MSG

wasm-bindgen $version is not installed, so the page is not made. Install it, or run by hand:

  cargo install wasm-bindgen-cli --version $version --locked
  wasm-bindgen --target web --no-typescript --out-dir $out --out-name weft-gallery $wasm
  cp gallery/web/index.html gallery/assets/icon/weft-256.png $out/

MSG
  exit 1
fi

mkdir -p "$out"
wasm-bindgen --target web --no-typescript --out-dir "$out" --out-name weft-gallery "$wasm"
cp gallery/web/index.html gallery/assets/icon/weft-256.png "$out/"
# Binaryen's optimiser makes the file smaller when it is there; the page works without it.
if [ "$profile" = release ] && command -v wasm-opt >/dev/null 2>&1; then
  wasm-opt -O2 --all-features "$out/weft-gallery_bg.wasm" -o "$out/weft-gallery_bg.wasm"
fi
echo "built $out"
