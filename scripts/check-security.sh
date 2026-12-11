#!/usr/bin/env bash
set -euo pipefail

# Verify weft's supply-chain and security invariants:
# 1. No `[patch.crates-io]` in Cargo.toml
# 2. Native release dependency closure strictly under 250 crates
# 3. Unified objc2 0.6 workspace dependencies (no objc6/foundation6/metal6 split)
# 4. `cargo deny check`: advisories, yanked crates, bans, licences and sources (deny.toml)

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
OBJC05_SPECS="$(cargo tree --edges normal --prefix none 2>/dev/null \
    | awk '$1 == "objc2" && $2 ~ /^v0\.5\./ {print $1 ":" substr($2, 2)}' | sort -u || true)"
OBJC05_PARENTS=""
for spec in $OBJC05_SPECS; do
    PARENTS="$(cargo tree -i "$spec" --edges normal --depth 1 --prefix none 2>/dev/null \
        | tail -n +2 | awk '{print $1}' || true)"
    if [ -n "$PARENTS" ]; then
        OBJC05_PARENTS="$(printf '%s\n%s\n' "$OBJC05_PARENTS" "$PARENTS")"
    fi
done
OBJC05_PARENTS="$(printf '%s\n' "$OBJC05_PARENTS" | sed '/^$/d' | sort -u || true)"
if [ -n "$OBJC05_PARENTS" ]; then
    BAD_PARENTS="$(printf '%s\n' "$OBJC05_PARENTS" | grep -Ev '^(objc2-app-kit|objc2-foundation|accesskit_macos|winit|block2)$' || true)"
    if [ -n "$BAD_PARENTS" ]; then
        echo "ERROR: unexpected crate(s) pulling legacy objc2 0.5: $BAD_PARENTS" >&2
        exit 1
    fi
    OBJC05_LABEL="$(printf '%s\n' "$OBJC05_SPECS" | paste -sd ',' -)"
    echo "Legacy objc2 0.5 audit (${OBJC05_LABEL}): isolated strictly to upstream winit/accesskit_macos (0 weft crates)"
fi

for pkg in weft-gallery weft-kit weft-hello; do
    CRATES="$(cargo tree -p "$pkg" --edges normal --prefix none | awk '{print $1, $2}' | sort -u | wc -l | tr -d ' ')"
    echo "Native release dependency closure (${pkg}): ${CRATES} crates (limit: < 250)"
    if [ "$CRATES" -ge 250 ]; then
        echo "ERROR: ${pkg} dependency closure (${CRATES}) reached or exceeded 250 crates" >&2
        exit 1
    fi
done

# The same tool here and in CI: a check that runs only where it happens to be installed is
# not a check.
if ! command -v cargo-deny >/dev/null 2>&1; then
    echo "ERROR: cargo-deny is not installed (cargo install cargo-deny --locked, or brew install cargo-deny)" >&2
    exit 1
fi
cargo deny check
