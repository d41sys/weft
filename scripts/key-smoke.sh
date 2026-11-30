#!/bin/sh
# Builds the gallery and plays keys and clicks into its real window, through the window's own
# `sendEvent:`, then checks the fields from the tree it writes. Needs a display; touches neither
# the keyboard, the pointer nor the pasteboard.
#
#   scripts/key-smoke.sh [test name filter]
set -eu
cd "$(dirname "$0")/.."
exec cargo test -p weft-gallery --test key_smoke --locked -- --ignored --test-threads=1 --nocapture "$@"
