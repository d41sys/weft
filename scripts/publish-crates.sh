#!/usr/bin/env bash
# Stage, package, verify, and (optionally) publish Weft's 13-crate library closure
# (`weft-ui` and twelve `weft-ui-*` internal crates) to crates.io without modifying any
# committed manifest in the repository.
#
# Usage:
#   scripts/publish-crates.sh --version 0.1.0-alpha.1 [--rev <git-ref>] [--stage-dir <dir>]
#                             [--target-dir <dir>] [--skip-verify] [--publish] [--wait]
#
# Dry run by default: never uploads unless --publish is explicitly passed.
set -euo pipefail

REPO_ROOT="$(git rev-parse --show-toplevel)"
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

usage() {
  cat <<'EOF'
Usage: scripts/publish-crates.sh --version <semver> [options]

Stages a clean git archive of <rev> outside the repository, rewrites only the
staged manifests for the 13-crate Weft library closure (`weft-ui` and twelve
`weft-ui-*` internal crates), scans for public-repo hygiene and secrets,
packages all 13 .crate archives in topological order, verifies an isolated
unpacked consumer build (including `kit`, `md`, and `weft-ui-text`), and
publishes only when --publish is explicitly passed.

Options:
  --version <semver>   Required. SemVer 2.0.0 version (e.g. 0.1.0-alpha.1).
  --rev <git-ref>      Git revision to export via git archive (default: HEAD).
  --stage-dir <path>   Staging directory outside the repo (default: temp dir).
  --target-dir <path>  Optional CARGO_TARGET_DIR for packaging and verification.
  --skip-verify        Package and inspect .crate archives without compiling the
                       isolated consumer smoke test.
  --publish            Upload packaged crates to crates.io in dependency order.
                       Uses CARGO_REGISTRY_TOKEN or cargo login credentials.
  --wait               Wait out crates.io HTTP 429 rate limits during --publish
                       (5-crate initial burst, then 1 new crate per 10 minutes).
  -h, --help           Show this help message and exit.
EOF
}

VERSION=""
REV="HEAD"
STAGE_DIR=""
TARGET_DIR=""
DO_PUBLISH=0
DO_WAIT=0
SKIP_VERIFY=0
AUTO_STAGE_DIR=0

while [ "$#" -gt 0 ]; do
  case "$1" in
    --version)
      [ "$#" -ge 2 ] || { echo "error: --version requires a value" >&2; exit 2; }
      VERSION="$2"
      shift 2
      ;;
    --rev)
      [ "$#" -ge 2 ] || { echo "error: --rev requires a value" >&2; exit 2; }
      REV="$2"
      shift 2
      ;;
    --stage-dir)
      [ "$#" -ge 2 ] || { echo "error: --stage-dir requires a value" >&2; exit 2; }
      STAGE_DIR="$2"
      shift 2
      ;;
    --target-dir)
      [ "$#" -ge 2 ] || { echo "error: --target-dir requires a value" >&2; exit 2; }
      TARGET_DIR="$2"
      shift 2
      ;;
    --skip-verify)
      SKIP_VERIFY=1
      shift
      ;;
    --publish)
      DO_PUBLISH=1
      shift
      ;;
    --wait)
      DO_WAIT=1
      shift
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    *)
      printf 'error: unknown option: %s\n\n' "$1" >&2
      usage >&2
      exit 2
      ;;
  esac
done

if [ -z "$VERSION" ]; then
  echo "error: --version is required (for example: --version 0.1.0-alpha.1)" >&2
  exit 2
fi

if ! printf '%s\n' "$VERSION" | grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z-]+(\.[0-9A-Za-z-]+)*)?$'; then
  printf 'error: invalid SemVer 2.0.0 version: %s\n' "$VERSION" >&2
  exit 2
fi

FULL_SHA="$(git -C "$REPO_ROOT" rev-parse --verify "${REV}^{commit}")"
SHORT_SHA="${FULL_SHA:0:12}"

if [ -z "$STAGE_DIR" ]; then
  STAGE_DIR="$(mktemp -d -t weft-publish-XXXXXX)"
  AUTO_STAGE_DIR=1
else
  mkdir -p "$STAGE_DIR"
fi
STAGE_DIR="$(cd "$STAGE_DIR" && pwd)"

REPO_CANON="$(cd "$REPO_ROOT" && pwd)"
case "$STAGE_DIR" in
  "$REPO_CANON"|"$REPO_CANON"/*)
    printf 'error: --stage-dir (%s) must be outside the repository (%s)\n' "$STAGE_DIR" "$REPO_CANON" >&2
    exit 2
    ;;
esac

if [ -n "$TARGET_DIR" ]; then
  mkdir -p "$TARGET_DIR"
  TARGET_DIR="$(cd "$TARGET_DIR" && pwd)"
else
  TARGET_DIR="$STAGE_DIR/target"
  mkdir -p "$TARGET_DIR"
fi

export CARGO_TARGET_DIR="$TARGET_DIR"

# 13-crate library closure in topological publish order:
#   folder|repo_package|published_name|lib_name|license|fallback_description
CRATES=(
  "base|weft-base|weft-ui-base|weft_base|Apache-2.0|Geometry, color, gamut, and development environment primitives."
  "tsp|weft-tsp|weft-ui-tsp|weft_tsp|Apache-2.0|Terminal Surface Protocol v1 parser, document model, VT100/ANSI screen, and replay tape."
  "genui|weft-genui|weft-ui-genui|weft_genui|Apache-2.0|Pure-Rust streaming generative UI DSL, schema registry, reactive store, prompt compiler, and JSON surface interop."
  "catalog|weft-catalog|weft-ui-catalog|weft_catalog|Apache-2.0|Message catalogs in JSON: reading them, and checking them when an app is built."
  "edit|weft-edit|weft-ui-edit|weft_edit|Apache-2.0|Grapheme-aware text editing buffer, undo history, selections, and marks."
  "anim|weft-anim|weft-ui-anim|weft_anim|Apache-2.0|Analytic springs, easings, and motion curves for Weft."
  "text|weft-text|weft-ui-text|weft_text|Apache-2.0 AND OFL-1.1|Text shaping, line breaking, and font fallback (CoreText and portable HarfBuzz/swash)."
  "gfx|weft-gfx|weft-ui-gfx|weft_gfx|Apache-2.0|GPU display lists, vector path rasterization, glyph atlas, and wgpu/Metal rendering."
  "platform|weft-platform|weft-ui-platform|weft_platform|Apache-2.0|Cross-platform windowing, input, clipboard, accessibility, and media host adapters."
  "core|weft-core|weft-ui-core|weft_core|Apache-2.0|Elements built in code, a runtime that lays them out and paints them."
  "md|weft-md|weft-ui-md|weft_md|Apache-2.0|Markdown as elements: finished blocks are kept, only the open one is parsed again."
  "kit|weft-kit|weft-ui-kit|weft_kit|Apache-2.0|Form controls, feedback and shell parts over weft's primitives: behaviour over theme tokens."
  "weft|weft|weft-ui|weft|Apache-2.0|Single-crate facade for Weft: core UI runtime, optional widget kit, Markdown, and media."
)
CRATE_COUNT="${#CRATES[@]}"

SRC="$STAGE_DIR/src"
CRATES_OUT="$STAGE_DIR/crates"
VERIFY_DIR="$STAGE_DIR/verify"
UNPACKED_DIR="$VERIFY_DIR/unpacked"
CONSUMER_DIR="$VERIFY_DIR/consumer"

printf '==> Staging weft-ui %s from %s (%s)\n' "$VERSION" "$REV" "$SHORT_SHA"
printf '    stage-dir:  %s\n' "$STAGE_DIR"
printf '    target-dir: %s\n' "$TARGET_DIR"
if [ "$DO_PUBLISH" -eq 1 ]; then
  echo "    mode:       PUBLISH (--publish)"
else
  echo "    mode:       DRY RUN (pass --publish to upload)"
fi

# 1. Clean export of <rev> via git archive so uncommitted files never enter .crate archives.
rm -rf "$SRC" "$CRATES_OUT" "$VERIFY_DIR"
mkdir -p "$SRC" "$CRATES_OUT" "$UNPACKED_DIR" "$CONSUMER_DIR/src"
git -C "$REPO_ROOT" archive --format=tar "$FULL_SHA" | tar -xf - -C "$SRC"
rm -f "$SRC/Cargo.lock"

# Locate the crates.io README template (prefer archived copy, fall back to script's sibling).
if [ -f "$SRC/scripts/publish-crates-readme.md" ]; then
  README_TEMPLATE="$SRC/scripts/publish-crates-readme.md"
elif [ -f "$SCRIPT_DIR/publish-crates-readme.md" ]; then
  README_TEMPLATE="$SCRIPT_DIR/publish-crates-readme.md"
else
  echo "error: missing scripts/publish-crates-readme.md template" >&2
  exit 1
fi

# Copy Apache-2.0 LICENSE and NOTICE into each crate folder so every .crate tarball includes them.
[ -f "$SRC/LICENSE" ] || { echo "error: missing root LICENSE file" >&2; exit 1; }
for entry in "${CRATES[@]}"; do
  IFS='|' read -r dir _ <<< "$entry"
  if [ ! -f "$SRC/$dir/LICENSE" ]; then
    cp "$SRC/LICENSE" "$SRC/$dir/LICENSE"
  fi
  if [ -f "$SRC/NOTICE" ] && [ ! -f "$SRC/$dir/NOTICE" ]; then
    cp "$SRC/NOTICE" "$SRC/$dir/NOTICE"
  fi
done

# Render crates.io README for weft-ui.
awk -v ver="$VERSION" -v rev="$FULL_SHA" '
  {
    sub(/\r$/, "")
    gsub(/[{][{]VERSION[}][}]/, ver)
    gsub(/[{][{]REV[}][}]/, rev)
    print
  }
' "$README_TEMPLATE" > "$SRC/weft/README.crates-io.md"

# 2. Rewrite staged root Cargo.toml to include only the staged CRATES members and map
#    internal [workspace.dependencies] entries to their published weft-ui* names with exact =<ver>.
echo "==> Rewriting staged manifests"
CRATES_SPEC="$(printf '%s\n' "${CRATES[@]}")"
CRATES_SPEC="$CRATES_SPEC" awk -v ver="$VERSION" '
  BEGIN {
    in_members = 0
    in_ws_deps = 0
    member_count = 0
    n = split(ENVIRON["CRATES_SPEC"], rows, "\n")
    for (i = 1; i <= n; i++) {
      if (rows[i] == "") continue
      split(rows[i], f, "|")
      member_dirs[++member_count] = f[1]
      map[f[2]] = f[3]
      expected_ws[f[2]] = 1
    }
  }
  function print_members(key,   i) {
    print key " = ["
    for (i = 1; i <= member_count; i++) {
      print "    \"" member_dirs[i] "\","
    }
    print "]"
  }
  {
    sub(/\r$/, "")
    if (in_members) {
      if ($0 ~ /^\]/) { in_members = 0 }
      next
    }
    if ($0 ~ /^\[/) {
      in_ws_deps = ($0 ~ /^\[workspace\.dependencies\][ \t]*$/)
    }
    if ($0 ~ /^members[ \t]*=[ \t]*\[/) {
      print_members("members")
      if ($0 !~ /\][ \t]*$/) { in_members = 1 }
      next
    }
    if (in_ws_deps) {
      for (k in map) {
        pat = "^" k "[ \t]*=[ \t]*[{]"
        if ($0 ~ pat) {
          line = $0
          sub(/version[ \t]*=[ \t]*"[^"]+"/, "version = \"=" ver "\"", line)
          sub(/[{][ \t]*/, "{ package = \"" map[k] "\", ", line)
          print line
          rewritten_ws[k] = 1
          next
        }
      }
    }
    print
  }
  END {
    missing = 0
    for (k in expected_ws) {
      if (!(k in rewritten_ws)) {
        printf "error: staged [workspace.dependencies] missing entry for %s\n", k > "/dev/stderr"
        missing = 1
      }
    }
    if (missing) exit 1
  }
' "$SRC/Cargo.toml" > "$SRC/Cargo.toml.tmp"
mv "$SRC/Cargo.toml.tmp" "$SRC/Cargo.toml"

# Rewrite each staged crate Cargo.toml manifest.
rewrite_crate_manifest() {
  local dir="$1"
  local pub_name="$2"
  local lib_name="$3"
  local lic="$4"
  local fallback_desc="$5"
  local manifest="$SRC/$dir/Cargo.toml"

  CRATES_SPEC="$CRATES_SPEC" awk \
    -v pub_name="$pub_name" \
    -v lib_name="$lib_name" \
    -v ver="$VERSION" \
    -v lic="$lic" \
    -v fallback_desc="$fallback_desc" '
    BEGIN {
      section = ""
      skip_section = 0
      pkg_flushed = 0
      has_desc = 0
      has_lib_section = 0
      n = split(ENVIRON["CRATES_SPEC"], rows, "\n")
      for (i = 1; i <= n; i++) {
        if (rows[i] == "") continue
        split(rows[i], f, "|")
        map[f[2]] = f[3]
      }
    }
    function flush_pkg() {
      if (pkg_flushed) return
      pkg_flushed = 1
      if (!has_desc) {
        if (pub_name == "weft-ui") {
          print "description = \"" fallback_desc "\""
        } else {
          print "description = \"Internal crate of weft-ui: " fallback_desc "\""
        }
      }
      print "repository = \"https://github.com/d41sys/weft\""
      print "homepage = \"https://github.com/d41sys/weft\""
      print "autobins = false"
      print "autotests = false"
      print "autoexamples = false"
      print "autobenches = false"
      if (pub_name == "weft-ui") {
        print "readme = \"README.crates-io.md\""
        print "keywords = [\"gui\", \"ui\", \"wgpu\", \"graphics\", \"toolkit\"]"
        print "categories = [\"gui\", \"graphics\"]"
        print "exclude = [\"tests/*\", \"examples/*\", \"benches/*\", \"scripts/*\"]"
      } else {
        print "readme = false"
        print "exclude = [\"tests/*\", \"examples/*\", \"benches/*\", \"scripts/*\", \"gallery/*\"]"
      }
    }
    function rewrite_inline_path_dep(line,   k, dep_pkg, target_pkg, out) {
      if (line !~ /path[ \t]*=[ \t]*"/) return line
      if (!match(line, /^[A-Za-z0-9_-]+[ \t]*=[ \t]*\{/)) return line
      k = substr(line, RSTART, RLENGTH)
      sub(/[ \t]*=[ \t]*\{$/, "", k)
      dep_pkg = ""
      if (match(line, /package[ \t]*=[ \t]*"[^"]+"/)) {
        dep_pkg = substr(line, RSTART, RLENGTH)
        sub(/^package[ \t]*=[ \t]*"/, "", dep_pkg)
        sub(/"$/, "", dep_pkg)
      }
      target_pkg = (dep_pkg != "") ? dep_pkg : k
      if (!(target_pkg in map)) return line
      out = line
      if (dep_pkg != "") {
        sub(/package[ \t]*=[ \t]*"[^"]+"/, "package = \"" map[target_pkg] "\"", out)
      } else {
        sub(/\{[ \t]*/, "{ package = \"" map[target_pkg] "\", ", out)
      }
      if (out ~ /version[ \t]*=[ \t]*"[^"]+"/) {
        sub(/version[ \t]*=[ \t]*"[^"]+"/, "version = \"=" ver "\"", out)
      } else {
        sub(/path[ \t]*=[ \t]*"/, "version = \"=" ver "\", path = \"", out)
      }
      return out
    }
    {
      sub(/\r$/, "")
      if ($0 ~ /^\[/) {
        if (section == "[package]") {
          flush_pkg()
          print ""
        }
        section = $0
        if ($0 ~ /^\[\[(bin|test|example|bench)\]\][ \t]*$/) {
          skip_section = 1
          next
        }
        if ($0 ~ /^\[lib\][ \t]*$/) {
          has_lib_section = 1
        }
        skip_section = 0
        print
        next
      }
      if (skip_section) { next }
      if (section == "[package]") {
        if ($0 ~ /^name[ \t]*=/) { print "name = \"" pub_name "\""; next }
        if ($0 ~ /^version(\.workspace)?[ \t]*=/) { print "version = \"" ver "\""; next }
        if ($0 ~ /^publish[ \t]*=/) { next }
        if ($0 ~ /^(autobins|autotests|autoexamples|autobenches)[ \t]*=/) { next }
        if ($0 ~ /^repository(\.workspace)?[ \t]*=|^homepage[ \t]*=|^documentation[ \t]*=|^readme[ \t]*=|^exclude[ \t]*=/) { next }
        if ($0 ~ /^license(\.workspace)?[ \t]*=/) {
          print "license = \"" lic "\""
          next
        }
        if ($0 ~ /^description[ \t]*=[ \t]*"/) {
          has_desc = 1
          desc = $0
          sub(/^description[ \t]*=[ \t]*"/, "", desc)
          sub(/"[ \t]*$/, "", desc)
          if (pub_name != "weft-ui" && desc !~ /^Internal crate of weft-ui:/) {
            desc = "Internal crate of weft-ui: " desc
          }
          print "description = \"" desc "\""
          next
        }
      }
      if (section == "[lib]" && $0 ~ /^name[ \t]*=/) {
        print "name = \"" lib_name "\""
        next
      }
      if (section ~ /^\[(target\..+\.)?(build-|dev-)?dependencies\]$/) {
        print rewrite_inline_path_dep($0)
        next
      }
      print
    }
    END {
      if (section == "[package]") {
        flush_pkg()
        print ""
      }
      if (!has_lib_section) {
        print ""
        print "[lib]"
        print "name = \"" lib_name "\""
      }
    }
  ' "$manifest" > "$manifest.tmp"
  mv "$manifest.tmp" "$manifest"
}

for entry in "${CRATES[@]}"; do
  IFS='|' read -r dir _repo_pkg pub_name lib_name lic fallback_desc <<< "$entry"
  rewrite_crate_manifest "$dir" "$pub_name" "$lib_name" "$lic" "$fallback_desc"
done

# 3. Verify every non-dev internal path dependency of every staged crate is rewritten with an
#    exact version and ordered strictly earlier in CRATES (topological publish closure).
STAGED_MANIFESTS=()
for entry in "${CRATES[@]}"; do
  IFS='|' read -r dir _ <<< "$entry"
  STAGED_MANIFESTS+=("$SRC/$dir/Cargo.toml")
done
CRATES_SPEC="$CRATES_SPEC" awk -v ver="$VERSION" -v src_root="$SRC" '
  BEGIN {
    n = split(ENVIRON["CRATES_SPEC"], rows, "\n")
    idx = 0
    for (i = 1; i <= n; i++) {
      if (rows[i] == "") continue
      split(rows[i], f, "|")
      idx++
      dir_order[src_root "/" f[1] "/Cargo.toml"] = idx
      dir_name[idx] = f[1]
      pkg_order[f[2]] = idx
      pub_order[f[3]] = idx
    }
    errors = 0
    in_ws_deps = 0
    in_dep_sec = 0
  }
  function extract_quoted(line, key,   s) {
    if (!match(line, key "[ \t]*=[ \t]*\"[^\"]+\"")) return ""
    s = substr(line, RSTART, RLENGTH)
    sub("^" key "[ \t]*=[ \t]*\"", "", s)
    sub("\"$", "", s)
    return s
  }
  FNR == 1 {
    is_root = (FILENAME == src_root "/Cargo.toml")
    cur_idx = is_root ? 0 : dir_order[FILENAME]
    in_ws_deps = 0
    in_dep_sec = 0
  }
  {
    line = $0
    sub(/\r$/, "")
    sub(/#.*/, "", line)
    gsub(/^[ \t]+|[ \t]+$/, "", line)
    if (line == "") next
    if (line ~ /^\[/) {
      if (is_root) {
        in_ws_deps = (line ~ /^\[workspace\.dependencies\]$/)
      } else {
        in_dep_sec = (line ~ /^\[(target\..+\.)?(build-|dev-)?dependencies\]$/)
      }
      next
    }
    if (is_root && in_ws_deps) {
      if (match(line, /^[A-Za-z0-9_-]+[ \t]*=[ \t]*\{/)) {
        k = substr(line, RSTART, RLENGTH)
        sub(/[ \t]*=[ \t]*\{$/, "", k)
        if (line ~ /path[ \t]*=[ \t]*"/) {
          ws_path[k] = 1
          ws_ver[k] = extract_quoted(line, "version")
          ws_pkg[k] = extract_quoted(line, "package")
          if (ws_pkg[k] == "") ws_pkg[k] = k
        }
      }
      next
    }
    if (!is_root && in_dep_sec) {
      if (match(line, /^[A-Za-z0-9_-]+\.workspace[ \t]*=[ \t]*true$/)) {
        k = line
        sub(/\.workspace.*/, "", k)
        if (k in ws_path) {
          if (ws_ver[k] != "=" ver) {
            printf "error: %s depends on unlisted workspace crate `%s`\n", dir_name[cur_idx], k > "/dev/stderr"
            errors = 1
          } else {
            dep_ord = (ws_pkg[k] in pub_order) ? pub_order[ws_pkg[k]] : pkg_order[k]
            if (dep_ord == "" || dep_ord >= cur_idx) {
              printf "error: %s depends on `%s`, which must appear earlier in CRATES\n", dir_name[cur_idx], k > "/dev/stderr"
              errors = 1
            }
          }
        }
        next
      }
      if (!match(line, /^[A-Za-z0-9_-]+[ \t]*=[ \t]*\{/)) next
      k = substr(line, RSTART, RLENGTH)
      sub(/[ \t]*=[ \t]*\{$/, "", k)
      dep_pkg = extract_quoted(line, "package")
      lookup = (dep_pkg != "") ? dep_pkg : k
      if (line ~ /workspace[ \t]*=[ \t]*true/ && (lookup in ws_path)) {
        if (ws_ver[lookup] != "=" ver) {
          printf "error: %s depends on unlisted workspace crate `%s`\n", dir_name[cur_idx], lookup > "/dev/stderr"
          errors = 1
        } else {
          dep_ord = (ws_pkg[lookup] in pub_order) ? pub_order[ws_pkg[lookup]] : pkg_order[lookup]
          if (dep_ord == "" || dep_ord >= cur_idx) {
            printf "error: %s depends on `%s`, which must appear earlier in CRATES\n", dir_name[cur_idx], lookup > "/dev/stderr"
            errors = 1
          }
        }
      } else if (line ~ /path[ \t]*=[ \t]*"/) {
        dv = extract_quoted(line, "version")
        if (dv != "=" ver) {
          printf "error: %s has unversioned path dependency `%s`\n", dir_name[cur_idx], lookup > "/dev/stderr"
          errors = 1
        } else {
          dep_ord = (lookup in pub_order) ? pub_order[lookup] : pkg_order[lookup]
          if (dep_ord == "" || dep_ord >= cur_idx) {
            printf "error: %s path-depends on `%s`, which must appear earlier in CRATES\n", dir_name[cur_idx], lookup > "/dev/stderr"
            errors = 1
          }
        }
      }
    }
  }
  END {
    if (errors) exit 1
  }
' "$SRC/Cargo.toml" "${STAGED_MANIFESTS[@]}"

# 4. Scan staged files (and later unpacked .crate files) for public-repo hygiene and secrets.
HYGIENE_RE='[/]Users[/]|[/]private[/]var[/]|\.ts\.net'
SECRET_RE='(^|[^A-Za-z0-9_])([c]io[A-Za-z0-9]{30,}|[g]hp_[A-Za-z0-9]{20,}|[g]ithub_pat_[A-Za-z0-9_]{20,}|[A]KIA[0-9A-Z]{16}|-----BEGIN (RSA |EC |OPENSSH )?PRIVATE [K]EY-----)'

scan_tree() {
  local label="$1"
  shift
  local hit_tmp
  hit_tmp="$(mktemp)"
  {
    find "$@" -type f \
        ! -path '*/tests/*' \
        ! -path '*/examples/*' \
        ! -path '*/benches/*' \
        ! -path '*/gallery/*' \
        ! -path '*/scripts/*' \
        ! -name '*.ttf' \
        ! -name '*.png' \
        ! -name '*.jpg' \
        ! -name '*.webp' \
        ! -name '*.bin' \
        ! -name '*.crate' \
        -print0 \
      | xargs -0 grep -HnE -- "$HYGIENE_RE" 2>/dev/null \
      | grep -Ev '(/Users/a(%20| )b/c|/C:/Users/a(\.txt|(%20| )b\.txt))' || true
    find "$@" -type f \
        ! -path '*/tests/*' \
        ! -path '*/examples/*' \
        ! -path '*/benches/*' \
        ! -path '*/gallery/*' \
        ! -path '*/scripts/*' \
        ! -name '*.ttf' \
        ! -name '*.png' \
        ! -name '*.jpg' \
        ! -name '*.webp' \
        ! -name '*.bin' \
        ! -name '*.crate' \
        -print0 \
      | xargs -0 grep -HnE -- "$SECRET_RE" 2>/dev/null || true
  } > "$hit_tmp"
  if [ -s "$hit_tmp" ]; then
    printf 'error: hygiene/secret scan failed (%s):\n' "$label" >&2
    cat "$hit_tmp" >&2
    rm -f "$hit_tmp"
    exit 1
  fi
  rm -f "$hit_tmp"
}

echo "==> Scanning staged crate trees for public-repo hygiene and secrets"
STAGED_SCAN_DIRS=()
for entry in "${CRATES[@]}"; do
  IFS='|' read -r dir _ <<< "$entry"
  STAGED_SCAN_DIRS+=("$SRC/$dir")
done
scan_tree "staged sources" "${STAGED_SCAN_DIRS[@]}"

# 5. Package all staged workspace crates with cargo package --workspace --no-verify --allow-dirty.
printf '==> Packaging %d crates (workspace topological order)\n' "$CRATE_COUNT"
cargo package --manifest-path "$SRC/Cargo.toml" --workspace --no-verify --allow-dirty

MAX_CRATE_BYTES=$((10 * 1024 * 1024))
WARN_CRATE_BYTES=$((5 * 1024 * 1024))

MANIFEST_ROWS=()
idx=0
for entry in "${CRATES[@]}"; do
  idx=$((idx + 1))
  IFS='|' read -r _dir _repo_pkg pub_name _lib_name lic _desc <<< "$entry"

  pkg_crate="$TARGET_DIR/package/${pub_name}-${VERSION}.crate"
  [ -f "$pkg_crate" ] || { printf 'error: expected packaged archive missing: %s\n' "$pkg_crate" >&2; exit 1; }
  cp "$pkg_crate" "$CRATES_OUT/${pub_name}-${VERSION}.crate"

  bytes="$(wc -c < "$pkg_crate" | tr -d ' ')"
  files="$(tar -tzf "$pkg_crate" | wc -l | tr -d ' ')"

  bad_paths="$(tar -tzf "$pkg_crate" | awk -v prefix="${pub_name}-${VERSION}/" '
    {
      if ($0 ~ /^\// || $0 ~ /(^|\/)\.\.(\/|$)/ || index($0, prefix) != 1) {
        print
      }
    }
  ')"
  if [ -n "$bad_paths" ]; then
    printf 'error: %s contains unsafe archive paths:\n%s\n' "$pub_name" "$bad_paths" >&2
    exit 1
  fi

  if [ "$bytes" -ge "$MAX_CRATE_BYTES" ]; then
    printf 'error: %s is %s bytes (exceeds crates.io 10 MiB limit)\n' "$pub_name" "$bytes" >&2
    exit 1
  elif [ "$bytes" -ge "$WARN_CRATE_BYTES" ]; then
    printf 'warning: %s is %s bytes (over 5 MiB)\n' "$pub_name" "$bytes" >&2
  fi

  mib="$(awk -v b="$bytes" 'BEGIN { printf "%.2f", b / 1048576 }')"
  MANIFEST_ROWS+=("$(printf '%2d  %-20s  %-16s  %5s  %10s  %6s MiB  %s' "$idx" "$pub_name" "$VERSION" "$files" "$bytes" "$mib" "$lic")")
done

printf '\n==> Packaged crates (%s @ %s)\n' "$VERSION" "$SHORT_SHA"
printf '%2s  %-20s  %-16s  %5s  %10s  %10s  %s\n' "#" "Package" "Version" "Files" "Size (B)" "Size" "License"
printf '%2s  %-20s  %-16s  %5s  %10s  %10s  %s\n' "--" "--------------------" "----------------" "-----" "----------" "----------" "--------------------"
for row in "${MANIFEST_ROWS[@]}"; do
  printf '%s\n' "$row"
done
printf '\nArchives written to: %s\n' "$CRATES_OUT"

# 6. Unpack all staged .crate archives, re-scan unpacked contents, and verify an isolated consumer crate.
echo "==> Unpacking .crate archives into isolated consumer workspace"
for entry in "${CRATES[@]}"; do
  IFS='|' read -r _dir _repo_pkg pub_name _ <<< "$entry"
  tar -xzf "$CRATES_OUT/${pub_name}-${VERSION}.crate" -C "$UNPACKED_DIR"
done
scan_tree "unpacked .crate archives" "$UNPACKED_DIR"

{
  cat <<EOF
[package]
name = "weft-ui-consumer-smoke"
version = "0.1.0"
edition = "2024"

[dependencies]
weft-ui = { version = "=$VERSION", features = ["kit", "md"] }
weft-ui-text = "=$VERSION"

[patch.crates-io]
EOF
  for entry in "${CRATES[@]}"; do
    IFS='|' read -r _dir _repo_pkg pub_name _ <<< "$entry"
    printf '%s = { path = "../unpacked/%s-%s" }\n' "$pub_name" "$pub_name" "$VERSION"
  done
} > "$CONSUMER_DIR/Cargo.toml"

cat > "$CONSUMER_DIR/src/main.rs" <<'EOF'
use weft::kit::{Button, TextInput};
use weft::md::Markdown;
use weft::{Cx, El, Runtime, Theme, col, text};
use weft_text::{FontSystem, LayoutOptions, TextRun, TextStyle};

struct State {
    value: String,
    md: Markdown<State>,
}

fn view(s: &State, cx: &Cx) -> El<State> {
    let c = &cx.theme().colors;
    col()
        .fill(c.page)
        .pad(12.0)
        .gap(8.0)
        .child(text("Hello, Weft").color(c.text_strong))
        .child(TextInput::new("input", "Name", &s.value).build(cx))
        .child(Button::new("go", "Go").build(cx))
        .child(s.md.view(cx))
}

fn run_smoke() -> usize {
    let mut md = Markdown::new().key("doc");
    md.set("Hello **world**");
    let mut rt = Runtime::new(
        State {
            value: "Ada".into(),
            md,
        },
        view,
        (320.0, 200.0),
        1.0,
        false,
    );
    rt.set_theme(Theme::penta_dark());
    let dl = rt.frame();
    assert!(!dl.cmds.is_empty(), "expected display list commands from Runtime::frame");

    let mut fonts = FontSystem::new();
    let run = TextRun {
        range: 0..5,
        style: TextStyle::default(),
    };
    let size = fonts.measure("Penta", &[run], &LayoutOptions::default());
    assert!(size.w > 0.0, "expected positive measured text width");
    dl.cmds.len()
}

fn main() {
    let cmds = run_smoke();
    println!("weft-ui consumer smoke ok: {cmds} draw commands");
}

#[cfg(test)]
mod tests {
    #[test]
    fn renders_headless_frame() {
        assert!(super::run_smoke() > 0);
    }
}
EOF

if [ "$SKIP_VERIFY" -eq 0 ]; then
  echo "==> Verifying isolated consumer crate (cargo check + headless test + run)"
  CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0 \
    cargo test --manifest-path "$CONSUMER_DIR/Cargo.toml" -- --nocapture
  CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0 \
    cargo run --manifest-path "$CONSUMER_DIR/Cargo.toml"
fi

# 7. Publish (ONLY when --publish is explicitly passed).
if [ "$DO_PUBLISH" -eq 0 ]; then
  printf '\n==> Dry run complete. Nothing was published to crates.io.\n'
  if [ "$AUTO_STAGE_DIR" -eq 1 ]; then
    printf '    Staged artifacts kept at: %s\n' "$STAGE_DIR"
  fi
  exit 0
fi

CARGO_HOME_DIR="${CARGO_HOME:-$HOME/.cargo}"
if [ -z "${CARGO_REGISTRY_TOKEN:-}" ] \
  && [ ! -f "$CARGO_HOME_DIR/credentials.toml" ] \
  && [ ! -f "$CARGO_HOME_DIR/credentials" ] \
  && [ ! -f "$HOME/.cargo/credentials.toml" ] \
  && [ ! -f "$HOME/.cargo/credentials" ]; then
  echo "warning: no local credentials file found; relying on Cargo credential provider" >&2
fi

UA="weft-publish-crates (https://github.com/d41sys/weft)"

crate_already_published() {
  local pkg="$1"
  local ver="$2"
  local code
  code="$(curl -sS -o /dev/null -w '%{http_code}' -A "$UA" "https://crates.io/api/v1/crates/${pkg}/${ver}" || echo "000")"
  [ "$code" = "200" ]
}

sparse_index_url() {
  local lower
  lower="$(printf '%s' "$1" | tr '[:upper:]' '[:lower:]')"
  local len="${#lower}"
  if [ "$len" -eq 1 ]; then
    printf 'https://index.crates.io/1/%s\n' "$lower"
  elif [ "$len" -eq 2 ]; then
    printf 'https://index.crates.io/2/%s\n' "$lower"
  elif [ "$len" -eq 3 ]; then
    printf 'https://index.crates.io/3/%s/%s\n' "${lower:0:1}" "$lower"
  else
    printf 'https://index.crates.io/%s/%s/%s\n' "${lower:0:2}" "${lower:2:2}" "$lower"
  fi
}

wait_for_index() {
  local pkg="$1"
  local ver="$2"
  local url
  url="$(sparse_index_url "$pkg")"
  local tries=0
  while [ "$tries" -lt 36 ]; do
    if curl -fsS -A "$UA" "$url" 2>/dev/null | grep -Fq "\"vers\":\"${ver}\""; then
      return 0
    fi
    tries=$((tries + 1))
    printf '    waiting for %s %s in crates.io index (%d/36)...\n' "$pkg" "$ver" "$tries"
    sleep 5
  done
  printf 'warning: %s %s not yet visible in sparse index after 180s; continuing\n' "$pkg" "$ver" >&2
}

compute_rate_limit_sleep() {
  local log_file="$1"
  local default_secs=615
  local after_str
  after_str="$(sed -n 's/.*Please try again after \([^.]*\).*/\1/p' "$log_file" | head -n 1 || true)"
  if [ -n "$after_str" ]; then
    local target_epoch now_epoch diff
    target_epoch="$(date -u -d "$after_str" +%s 2>/dev/null || date -u -j -f "%a, %d %b %Y %H:%M:%S %Z" "$after_str" +%s 2>/dev/null || echo "")"
    now_epoch="$(date -u +%s)"
    if [ -n "$target_epoch" ] && [ "$target_epoch" -gt "$now_epoch" ]; then
      diff=$((target_epoch - now_epoch + 15))
      if [ "$diff" -gt 0 ] && [ "$diff" -le 3600 ]; then
        printf '%s\n' "$diff"
        return 0
      fi
    fi
  fi
  printf '%s\n' "$default_secs"
}

printf '==> Publishing %d crates to crates.io in topological order\n' "$CRATE_COUNT"
idx=0
for entry in "${CRATES[@]}"; do
  idx=$((idx + 1))
  IFS='|' read -r _dir _repo_pkg pub_name _ <<< "$entry"

  if crate_already_published "$pub_name" "$VERSION"; then
    printf '  [%2d/%d] SKIP %s %s (already published on crates.io)\n' "$idx" "$CRATE_COUNT" "$pub_name" "$VERSION"
    continue
  fi

  attempt=0
  while :; do
    attempt=$((attempt + 1))
    pub_log="$(mktemp)"
    printf '  [%2d/%d] cargo publish -p %s (attempt %d)\n' "$idx" "$CRATE_COUNT" "$pub_name" "$attempt"
    rc=0
    cargo publish --manifest-path "$SRC/Cargo.toml" --no-verify --allow-dirty -p "$pub_name" >"$pub_log" 2>&1 || rc=$?
    cat "$pub_log"

    if [ "$rc" -eq 0 ]; then
      rm -f "$pub_log"
      wait_for_index "$pub_name" "$VERSION"
      break
    fi

    if grep -qi 'already uploaded\|already exists' "$pub_log"; then
      rm -f "$pub_log"
      printf '  [%2d/%d] SKIP %s %s (already uploaded)\n' "$idx" "$CRATE_COUNT" "$pub_name" "$VERSION"
      break
    fi

    if grep -qi '429\|Too Many Requests\|rate limit\|Please try again after' "$pub_log"; then
      if [ "$DO_WAIT" -eq 0 ]; then
        rm -f "$pub_log"
        echo "error: crates.io rate limit reached; re-run with --publish --wait (already-published crates are skipped)" >&2
        exit 1
      fi
      if [ "$attempt" -ge 20 ]; then
        rm -f "$pub_log"
        printf 'error: exceeded max rate-limit retries for %s\n' "$pub_name" >&2
        exit 1
      fi
      wait_secs="$(compute_rate_limit_sleep "$pub_log")"
      rm -f "$pub_log"
      printf '    rate limited by crates.io; sleeping %ss before retrying %s...\n' "$wait_secs" "$pub_name"
      sleep "$wait_secs"
      continue
    fi

    rm -f "$pub_log"
    printf 'error: cargo publish failed for %s (exit %d)\n' "$pub_name" "$rc" >&2
    exit "$rc"
  done
done

printf '\n==> Published all %d crates at %s (commit %s).\n' "$CRATE_COUNT" "$VERSION" "$SHORT_SHA"
