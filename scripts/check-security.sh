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

CRATES="$(cargo tree -p weft-gallery --edges normal --prefix none | awk '{print $1, $2}' | sort -u | wc -l | tr -d ' ')"
echo "Native release dependency closure (weft-gallery): ${CRATES} crates (limit: < 250)"
if [ "$CRATES" -ge 250 ]; then
    echo "ERROR: dependency closure (${CRATES}) reached or exceeded 250 crates" >&2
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
