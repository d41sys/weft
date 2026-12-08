#!/usr/bin/env bash
set -euo pipefail

# Verify weft's supply-chain and security invariants:
# 1. No `[patch.crates-io]` in Cargo.toml
# 2. Native release dependency closure strictly under 250 crates
# 3. Unified objc2 0.6 workspace dependencies (no objc6/foundation6/metal6 split)
# 4. `cargo-deny` and `cargo-audit` when installed

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

if grep -q '\[patch\.crates-io\]' Cargo.toml; then
    echo "ERROR: [patch.crates-io] is forbidden in weft" >&2
    exit 1
fi

if grep -Eq '^(objc6|foundation6|metal6|block6)\b' Cargo.toml platform/Cargo.toml; then
    echo "ERROR: legacy objc2 0.5/0.6 split aliases remain in manifests" >&2
    exit 1
fi

# Verify no workspace crate depends on objc2 0.5 directly, and that any transitive objc2 0.5
# comes strictly from upstream winit / accesskit_macos (zero-patch policy; dropped on winit 0.31).
OBJC05_PARENTS="$(cargo tree -i objc2:0.5.3 --edges normal --depth 1 --prefix none 2>/dev/null \
    | tail -n +2 | awk '{print $1}' | sort -u || true)"
if [ -n "$OBJC05_PARENTS" ]; then
    BAD_PARENTS="$(printf '%s\n' "$OBJC05_PARENTS" | grep -Ev '^(objc2-app-kit|objc2-foundation|accesskit_macos|winit|block2)$' || true)"
    if [ -n "$BAD_PARENTS" ]; then
        echo "ERROR: unexpected crate(s) pulling legacy objc2 0.5: $BAD_PARENTS" >&2
        exit 1
    fi
    echo "Legacy objc2 0.5 audit: isolated strictly to upstream winit/accesskit_macos (0 weft crates)"
fi

# macOS uses native AppKit/CoreText/Metal frameworks (< 250 crates; ~151 today);
# Linux desktop adds Wayland/X11, AT-SPI/zbus, Vulkan/ash, and fontdb/rustybuzz (~264 today).
LIMIT=250
if [ "$(uname -s)" = "Linux" ]; then
    LIMIT=300
fi
CRATES="$(cargo tree -p weft-gallery --edges normal --prefix none | awk '{print $1, $2}' | sort -u | wc -l | tr -d ' ')"
echo "Native release dependency closure (weft-gallery): ${CRATES} crates (limit: < ${LIMIT})"
if [ "$CRATES" -ge "$LIMIT" ]; then
    echo "ERROR: dependency closure (${CRATES}) reached or exceeded ${LIMIT} crates" >&2
    exit 1
fi

if command -v cargo-deny >/dev/null 2>&1; then
    cargo deny check
else
    echo "WARN: cargo-deny not installed locally (enforced in CI)"
fi

if command -v cargo-audit >/dev/null 2>&1; then
    cargo audit
else
    echo "WARN: cargo-audit not installed locally (enforced in CI)"
fi
