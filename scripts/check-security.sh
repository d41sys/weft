#!/usr/bin/env bash
set -euo pipefail

# Verify weft's supply-chain and security invariants:
# 1. No `[patch.crates-io]` in Cargo.toml
# 2. Native release dependency closure strictly under 250 crates
# 3. Unified objc2 0.6 workspace dependencies (no objc6/foundation6/metal6 split)
# 4. Static source gates across all `#[cfg]` targets:
#    a. Every `unsafe {` and `unsafe impl` in workspace `src/` and `tests/` has a `// SAFETY:` comment
#    b. No raw `std::env::var` / `std::env::var_os` reads of `WEFT_*` outside `base/src/dev.rs` (non-test)
#    c. No unconditional `#[allow(...dead_code...)]` in workspace `src/` (non-test)
# 5. `cargo deny check`: advisories, yanked crates, bans, licences and sources (deny.toml)

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

STATIC_ONLY=0
STATIC_ROOT="$ROOT"
if [ "${1:-}" = "--static-only" ]; then
    STATIC_ONLY=1
    STATIC_ROOT="${2:-$ROOT}"
    if [ "$#" -gt 2 ]; then
        echo "Usage: $0 [--static-only [DIR]]" >&2
        exit 2
    fi
elif [ "$#" -gt 0 ]; then
    echo "Usage: $0 [--static-only [DIR]]" >&2
    exit 2
fi

run_static_gates() {
    local target_root="$1"
    if ! command -v python3 >/dev/null 2>&1; then
        echo "ERROR: python3 is required for static security gates" >&2
        exit 1
    fi
    python3 - "$target_root" <<'PY'
import re
import sys
from pathlib import Path

root = Path(sys.argv[1])


def workspace_members(base: Path) -> list[str]:
    manifest = base / "Cargo.toml"
    if not manifest.is_file():
        raise SystemExit(f"ERROR: Cargo.toml not found under {base}")
    toml = manifest.read_text(encoding="utf-8")
    m = re.search(r"\[workspace\].*?members\s*=\s*\[(.*?)\]", toml, re.S)
    if not m:
        raise SystemExit(f"ERROR: [workspace] members not found in {manifest}")
    return re.findall(r'"([^"]+)"', m.group(1))


# Single-pass Rust token scanner for comments, raw/byte/c strings, normal strings, and char literals.
TOKEN_RE = re.compile(
    r"(?P<line_comment>//[^\n]*)"
    r"|(?P<block_open>/\*)"
    r'|(?P<raw_str>(?<![A-Za-z0-9_])(?:[bc]?r)(?P<hashes>#*)")'
    r'|(?P<str>(?<![A-Za-z0-9_])[bc]?"[^"\\]*(?:\\.[^"\\]*)*")'
    r"|(?P<char>(?<![A-Za-z0-9_])b?'(?:\\(?:x[0-9a-fA-F]{2}|u\{[0-9a-fA-F_]+\}|.)|[^'\\\n])')"
)


def blank_keep_newlines(text: str) -> str:
    if "\n" not in text:
        return " " * len(text)
    return "".join("\n" if ch == "\n" else " " for ch in text)


def lex_rust(src: str) -> tuple[str, str, list[tuple[int, int, str]]]:
    n = len(src)
    nc_parts: list[str] = []
    co_parts: list[str] = []
    comments: list[tuple[int, int, str]] = []
    pos = 0
    while pos < n:
        m = TOKEN_RE.search(src, pos)
        if not m:
            tail = src[pos:]
            nc_parts.append(tail)
            co_parts.append(tail)
            break
        start, end = m.span()
        if start > pos:
            chunk = src[pos:start]
            nc_parts.append(chunk)
            co_parts.append(chunk)
        kind = m.lastgroup
        if kind == "line_comment":
            txt = m.group(0)
            comments.append((start, end, txt))
            bl = " " * len(txt)
            nc_parts.append(bl)
            co_parts.append(bl)
            pos = end
        elif kind == "block_open":
            depth = 1
            i = end
            while i < n and depth > 0:
                if src[i] == "/" and i + 1 < n and src[i + 1] == "*":
                    depth += 1
                    i += 2
                elif src[i] == "*" and i + 1 < n and src[i + 1] == "/":
                    depth -= 1
                    i += 2
                else:
                    i += 1
            txt = src[start:i]
            comments.append((start, i, txt))
            bl = blank_keep_newlines(txt)
            nc_parts.append(bl)
            co_parts.append(bl)
            pos = i
        elif kind == "raw_str":
            hashes = m.group("hashes")
            end_seq = '"' + hashes
            end_idx = src.find(end_seq, end)
            i = n if end_idx == -1 else end_idx + len(end_seq)
            txt = src[start:i]
            nc_parts.append(txt)
            co_parts.append(blank_keep_newlines(txt))
            pos = i
        else:
            txt = m.group(0)
            nc_parts.append(txt)
            co_parts.append(blank_keep_newlines(txt))
            pos = end
    return "".join(nc_parts), "".join(co_parts), comments


def is_safety_comment(comment: str) -> bool:
    if comment.startswith("//!") or (
        comment.startswith("///") and not comment.startswith("////")
    ):
        return False
    if comment.startswith("/*!") or (
        comment.startswith("/**") and not comment.startswith("/***")
    ):
        return False
    return re.search(r"\bSAFETY\s*:", comment) is not None


def is_test_cfg(attr: str) -> bool:
    attr = attr.strip()
    if attr == "test":
        return True
    m = re.fullmatch(r"cfg\s*\((.*)\)", attr, re.S)
    if not m:
        return False
    inner = m.group(1).strip()
    if inner == "test":
        return True
    m_all = re.fullmatch(r"all\s*\((.*)\)", inner, re.S)
    if not m_all:
        return False
    body = m_all.group(1)
    preds: list[str] = []
    depth = 0
    start = 0
    for idx, ch in enumerate(body):
        if ch == "(":
            depth += 1
        elif ch == ")":
            depth -= 1
        elif ch == "," and depth == 0:
            preds.append(body[start:idx].strip())
            start = idx + 1
    preds.append(body[start:].strip())
    return any(p == "test" for p in preds)


def read_bracketed(code_only: str, open_bracket: int) -> int:
    n = len(code_only)
    j = open_bracket + 1
    depth = 1
    while j < n and depth > 0:
        ch = code_only[j]
        if ch == "[":
            depth += 1
        elif ch == "]":
            depth -= 1
        j += 1
    return j


def match_attr_open(code_only: str, hash_pos: int, allow_inner: bool) -> int | None:
    n = len(code_only)
    k = hash_pos + 1
    while k < n and code_only[k].isspace():
        k += 1
    if allow_inner and k < n and code_only[k] == "!":
        k += 1
        while k < n and code_only[k].isspace():
            k += 1
    if k < n and code_only[k] == "[":
        return k
    return None


ITEM_OR_STMT_KEYWORDS = frozenset(
    {
        "fn",
        "impl",
        "mod",
        "struct",
        "enum",
        "union",
        "trait",
        "type",
        "const",
        "static",
        "use",
        "extern",
        "macro_rules",
        "async",
        "unsafe",
        "let",
        "if",
        "for",
        "while",
        "loop",
        "match",
        "return",
        "break",
        "continue",
    }
)


def starts_item_or_block(code_only: str, pos: int) -> bool:
    n = len(code_only)
    k = pos
    while k < n and code_only[k].isspace():
        k += 1
    if k >= n:
        return False
    if code_only[k] == "{":
        return True
    m = re.match(r"[A-Za-z_][A-Za-z0-9_]*", code_only[k:])
    if not m:
        return False
    word = m.group(0)
    if word == "pub":
        k += len(word)
        while k < n and code_only[k].isspace():
            k += 1
        if k < n and code_only[k] == "(":
            pdepth = 1
            k += 1
            while k < n and pdepth > 0:
                if code_only[k] == "(":
                    pdepth += 1
                elif code_only[k] == ")":
                    pdepth -= 1
                k += 1
            while k < n and code_only[k].isspace():
                k += 1
        m = re.match(r"[A-Za-z_][A-Za-z0-9_]*", code_only[k:])
        if not m:
            return False
        word = m.group(0)
    return word in ITEM_OR_STMT_KEYWORDS


def find_cfg_test_spans(code_only: str) -> list[tuple[int, int]]:
    spans: list[tuple[int, int]] = []
    n = len(code_only)
    i = 0
    while i < n:
        idx = code_only.find("#", i)
        if idx == -1:
            break
        open_b = match_attr_open(code_only, idx, allow_inner=False)
        if open_b is None:
            i = idx + 1
            continue
        end_attr = read_bracketed(code_only, open_b)
        attr = code_only[open_b + 1 : end_attr - 1]
        if not is_test_cfg(attr):
            i = end_attr
            continue
        k = end_attr
        while k < n:
            while k < n and code_only[k].isspace():
                k += 1
            if k < n and code_only[k] == "#":
                next_open = match_attr_open(code_only, k, allow_inner=False)
                if next_open is not None:
                    k = read_bracketed(code_only, next_open)
                    continue
            break
        item_mode = starts_item_or_block(code_only, k)
        bdepth = 0
        pdepth = 0
        sdepth = 0
        adepth = 0
        saw_brace = False
        while k < n:
            ch = code_only[k]
            if ch == "{":
                bdepth += 1
                saw_brace = True
            elif ch == "}":
                if bdepth == 0:
                    break
                bdepth -= 1
                if item_mode and saw_brace and bdepth == 0 and pdepth == 0 and sdepth == 0:
                    k += 1
                    rest = code_only[k:].lstrip()
                    if re.match(r"else\b", rest):
                        continue
                    break
            elif ch == "(":
                pdepth += 1
            elif ch == ")":
                if pdepth == 0:
                    break
                pdepth -= 1
            elif ch == "[":
                sdepth += 1
            elif ch == "]":
                if sdepth == 0:
                    break
                sdepth -= 1
            elif not item_mode and ch == "<" and bdepth == 0 and pdepth == 0 and sdepth == 0:
                prev_ch = code_only[k - 1] if k > 0 else " "
                next_ch = code_only[k + 1] if k + 1 < n else " "
                if not prev_ch.isspace() and prev_ch not in "<=" and next_ch not in "<=":
                    adepth += 1
            elif not item_mode and ch == ">" and bdepth == 0 and pdepth == 0 and sdepth == 0:
                prev_ch = code_only[k - 1] if k > 0 else " "
                next_ch = code_only[k + 1] if k + 1 < n else " "
                if adepth > 0 and prev_ch not in "-=" and next_ch != "=":
                    adepth -= 1
            elif ch == ";" and bdepth == 0 and pdepth == 0 and sdepth == 0:
                k += 1
                break
            elif (
                not item_mode
                and ch == ","
                and bdepth == 0
                and pdepth == 0
                and sdepth == 0
                and adepth == 0
            ):
                k += 1
                break
            k += 1
        spans.append((idx, k))
        i = k
    return spans


def in_spans(pos: int, spans: list[tuple[int, int]]) -> bool:
    return any(a <= pos < b for a, b in spans)


def line_of(src: str, pos: int) -> int:
    return src.count("\n", 0, pos) + 1


def statement_start(code_only: str, pos: int) -> int:
    j = pos - 1
    pdepth = 0
    bdepth = 0
    saw_fat_arrow = False
    while j >= 0:
        ch = code_only[j]
        if ch == ")":
            pdepth += 1
        elif ch == "(":
            if pdepth > 0:
                pdepth -= 1
        elif ch == "]":
            bdepth += 1
        elif ch == "[":
            if bdepth > 0:
                bdepth -= 1
        elif pdepth == 0 and bdepth == 0:
            if ch in (";", "{", "}"):
                return j + 1
            if ch == ">" and j > 0 and code_only[j - 1] == "=":
                saw_fat_arrow = True
                j -= 2
                continue
            if ch == "," and saw_fat_arrow:
                return j + 1
        j -= 1
    return 0


members = workspace_members(root)
safety_errors: list[str] = []
env_errors: list[str] = []
dead_code_errors: list[str] = []
files_checked = 0

for member in members:
    mdir = root / member
    for sub in ("src", "tests"):
        sdir = mdir / sub
        if not sdir.is_dir():
            continue
        for path in sorted(sdir.rglob("*.rs")):
            files_checked += 1
            src = path.read_text(encoding="utf-8")
            if "unsafe" not in src and "WEFT_" not in src and "dead_code" not in src:
                continue
            rel = path.relative_to(root).as_posix()
            no_comments, code_only, comments = lex_rust(src)
            test_spans = find_cfg_test_spans(code_only) if sub == "src" else []

            # Gate 1: every `unsafe {` and `unsafe impl` carries a `// SAFETY:` comment.
            if "unsafe" in src:
                for m in re.finditer(r"\bunsafe\s+(?:\{|impl\b)", code_only):
                    pos = m.start()
                    stmt_start = statement_start(code_only, pos)
                    has_safety = any(
                        cs >= stmt_start and ce <= pos and is_safety_comment(ct)
                        for cs, ce, ct in comments
                    )
                    if not has_safety:
                        kind = " ".join(m.group(0).split())
                        safety_errors.append(
                            f"{rel}:{line_of(src, pos)}: missing // SAFETY: comment on `{kind}`"
                        )

            if sub != "src":
                continue

            # Gate 2: library code reads WEFT_* vars only via weft_base::dev::var(_os).
            if "WEFT_" in src and rel != "base/src/dev.rs":
                imports_std_env = (
                    re.search(r"\buse\s+std\s*::\s*env\b", code_only) is not None
                )
                for m in re.finditer(
                    r'(?:std\s*::\s*)?env\s*::\s*var(?:_os)?\s*\(\s*(?:r#*)?"WEFT_[^"]*"',
                    no_comments,
                ):
                    if not in_spans(m.start(), test_spans):
                        env_errors.append(
                            f"{rel}:{line_of(src, m.start())}: raw env read `{m.group(0)}` (use weft_base::dev::var/var_os)"
                        )
                if imports_std_env:
                    for m in re.finditer(
                        r'(?<!::)\bvar(?:_os)?\s*\(\s*(?:r#*)?"WEFT_[^"]*"',
                        no_comments,
                    ):
                        if not in_spans(m.start(), test_spans):
                            env_errors.append(
                                f"{rel}:{line_of(src, m.start())}: raw env read `{m.group(0)}` (use weft_base::dev::var/var_os)"
                            )
                weft_consts: set[str] = set()
                for m in re.finditer(
                    r"\b(?:const|static)\s+([A-Z0-9_]+)\s*:\s*&(?:'static\s+)?str\s*=\s*(?:r#*)?\"WEFT_[^\"]*\"",
                    no_comments,
                ):
                    if not in_spans(m.start(), test_spans):
                        weft_consts.add(m.group(1))
                for cname in sorted(weft_consts):
                    for m in re.finditer(
                        rf"(?:std\s*::\s*)?env\s*::\s*var(?:_os)?\s*\(\s*{re.escape(cname)}\b",
                        no_comments,
                    ):
                        if not in_spans(m.start(), test_spans):
                            env_errors.append(
                                f"{rel}:{line_of(src, m.start())}: raw env read `{m.group(0)}` (use weft_base::dev::var/var_os)"
                            )
                    if imports_std_env:
                        for m in re.finditer(
                            rf"(?<!::)\bvar(?:_os)?\s*\(\s*{re.escape(cname)}\b",
                            no_comments,
                        ):
                            if not in_spans(m.start(), test_spans):
                                env_errors.append(
                                    f"{rel}:{line_of(src, m.start())}: raw env read `{m.group(0)}` (use weft_base::dev::var/var_os)"
                                )

            # Gate 3: zero unconditional #[allow(...dead_code...)] outside #[cfg(test)].
            if "dead_code" in src:
                idx = 0
                n = len(code_only)
                while idx < n:
                    hpos = code_only.find("#", idx)
                    if hpos == -1:
                        break
                    open_b = match_attr_open(code_only, hpos, allow_inner=True)
                    if open_b is None:
                        idx = hpos + 1
                        continue
                    end_attr = read_bracketed(code_only, open_b)
                    inner = code_only[open_b + 1 : end_attr - 1]
                    if re.match(r"^\s*allow\s*\(", inner) and re.search(
                        r"\bdead_code\b", inner
                    ):
                        if not in_spans(hpos, test_spans):
                            snippet = " ".join(src[hpos:end_attr].split())
                            dead_code_errors.append(
                                f"{rel}:{line_of(src, hpos)}: unconditional `{snippet}` (use cfg_attr or delete dead code)"
                            )
                    idx = end_attr

errors = safety_errors + env_errors + dead_code_errors
if errors:
    for err in errors:
        print(f"ERROR: {err}", file=sys.stderr)
    sys.exit(1)

print(
    f"Static source gates ({files_checked} files): 0 undocumented unsafe, 0 raw WEFT_* env reads, 0 unconditional allow(dead_code)"
)
PY
}

if [ "$STATIC_ONLY" -eq 1 ]; then
    run_static_gates "$STATIC_ROOT"
    exit 0
fi

if grep -q '\[patch\.crates-io\]' Cargo.toml; then
    echo "ERROR: [patch.crates-io] is forbidden in weft" >&2
    exit 1
fi

if grep -Eq '^(objc6|foundation6|metal6|block6)\b' Cargo.toml platform/Cargo.toml; then
    echo "ERROR: legacy objc2 0.5/0.6 split aliases remain in manifests" >&2
    exit 1
fi

run_static_gates "$ROOT"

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
