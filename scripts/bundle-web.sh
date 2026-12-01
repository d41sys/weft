#!/bin/sh
# Builds the gallery for the browser as a static folder, `dist/weft-gallery-<version>-web`, any
# file server can serve (the wasm file needs the type `application/wasm`, which every common
# server sends), from a release build. It needs what scripts/build-web.sh needs.
#
#   scripts/bundle-web.sh
#   python3 -m http.server -d dist/weft-gallery-0.1.0-web 8080
#
# A page has no environment: nothing of the WEFT_* variables of development is read.
set -eu

. "$(dirname "$0")/bundle-common.sh"

scripts/build-web.sh release
out="$dist/weft-gallery-$version-web"
rm -rf "$out"
mkdir -p "$dist"
cp -R "$target/web/gallery" "$out"
echo "built $out"
