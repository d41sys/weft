//! Minimal, zero-dependency CLI library for Weft projects (`new`, `dev`, `snap`, `check`).

#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitCode, Stdio};
use std::thread;
use std::time::{Duration, SystemTime};

/// Parsed CLI command.
#[derive(Debug, PartialEq, Eq)]
pub enum Cmd {
    /// Scaffold a new Weft application crate.
    New {
        /// Package and directory name.
        name: String,
        /// Target parent directory (defaults to current working directory).
        dir: Option<PathBuf>,
        /// Enable the `kit` feature in generated `Cargo.toml`.
        kit: bool,
        /// Enable the `md` feature in generated `Cargo.toml`.
        md: bool,
        /// Optional path to a local `weft` crate (useful inside workspaces / offline tests).
        weft_path: Option<PathBuf>,
    },
    /// Watch `src/` and rebuild/restart the target Weft application on changes (with live
    /// in-place theme reloading when `--theme` is given).
    Dev {
        /// Optional `--bin <name>` target.
        bin: Option<String>,
        /// Optional `--example <name>` target.
        example: Option<String>,
        /// Optional `--manifest-path <path>`.
        manifest_path: Option<PathBuf>,
        /// Optional `--theme <file>` watched live by the running app without restarting.
        theme: Option<PathBuf>,
        /// Run a single build+check pass and exit without watching (useful in CI/tests).
        once: bool,
        /// Extra arguments forwarded after `--`.
        extra: Vec<String>,
    },
    /// Render a headless PNG snapshot (and optional tree dump) of a Weft app.
    Snap {
        /// Output PNG path.
        out: PathBuf,
        /// Optional `--bin <name>` target.
        bin: Option<String>,
        /// Optional `--example <name>` target.
        example: Option<String>,
        /// Optional `-p <package>`.
        package: Option<String>,
        /// Optional `--size WxH`.
        size: Option<String>,
        /// Render in dark scheme (`--dark`).
        dark: bool,
        /// Also print the accessibility/layout tree (`--tree`).
        tree: bool,
        /// Build in release mode (`--release`).
        release: bool,
    },
    /// Run formatting, Clippy, tests, and Weft security/zero-patch checks.
    Check {
        /// Root directory of the project or workspace to check.
        root: Option<PathBuf>,
        /// Skip running tests (only check formatting, Clippy, and manifest hygiene).
        fast: bool,
    },
    /// Print CLI help text.
    Help,
    /// Print CLI version.
    Version,
}

/// Usage string displayed by `weft --help`.
pub const HELP: &str = "\
weft — minimal CLI for Weft applications

USAGE:
    weft <COMMAND> [OPTIONS]

COMMANDS:
    new <name> [--dir <path>] [--kit] [--md] [--weft-path <path>]
        Scaffold a new Weft application crate.

    dev [--bin <name> | --example <name>] [--manifest-path <path>] [--theme <file>] [--once] [-- <args>...]
        Watch src/, live-reload theme files in place, and build-before-swap on code edits.

    snap <out.png> [-p <pkg>] [--bin <name> | --example <name>] [--size WxH] [--dark] [--tree] [--release]
        Render a headless PNG snapshot of a Weft application.

    check [--root <path>] [--fast]
        Verify formatting, Clippy (-D warnings), zero [patch.crates-io], and tests.
";

/// Parses command-line arguments (excluding `argv[0]`) into a [`Cmd`].
pub fn parse_args<I, S>(args: I) -> Result<Cmd, String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut it = args.into_iter().map(|s| s.as_ref().to_string());
    let Some(sub) = it.next() else {
        return Ok(Cmd::Help);
    };
    match sub.as_str() {
        "-h" | "--help" | "help" => Ok(Cmd::Help),
        "-V" | "--version" | "version" => Ok(Cmd::Version),
        "new" => parse_new(&mut it),
        "dev" => parse_dev(&mut it),
        "snap" => parse_snap(&mut it),
        "check" => parse_check(&mut it),
        other => Err(format!("unknown command `{other}` (run `weft --help`)")),
    }
}

fn next_value(it: &mut impl Iterator<Item = String>, flag: &str) -> Result<String, String> {
    match it.next() {
        Some(v) if v.starts_with('-') => Err(format!("{flag} requires a value, got flag `{v}`")),
        Some(v) if !v.is_empty() => Ok(v),
        _ => Err(format!("{flag} requires a value")),
    }
}

fn parse_new(it: &mut impl Iterator<Item = String>) -> Result<Cmd, String> {
    let mut name: Option<String> = None;
    let mut dir = None;
    let mut kit = false;
    let mut md = false;
    let mut weft_path = None;
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--dir" => dir = Some(PathBuf::from(next_value(it, "--dir")?)),
            "--kit" => kit = true,
            "--md" => md = true,
            "--weft-path" => weft_path = Some(PathBuf::from(next_value(it, "--weft-path")?)),
            s if s.starts_with('-') => return Err(format!("unknown flag `{s}` for `weft new`")),
            s => {
                if name.is_some() {
                    return Err(format!("unexpected extra argument `{s}` for `weft new`"));
                }
                name = Some(s.to_string());
            }
        }
    }
    let raw_name = name.ok_or("`weft new` requires a project <name>")?;
    let trimmed = raw_name.trim_end_matches(std::path::is_separator);
    let (dir, name) = match dir {
        Some(d) => (Some(d), trimmed.to_owned()),
        None => {
            let p = Path::new(trimmed);
            match (p.parent(), p.file_name().and_then(|s| s.to_str())) {
                (Some(par), Some(leaf)) if !par.as_os_str().is_empty() => {
                    (Some(par.to_path_buf()), leaf.to_owned())
                }
                _ => (None, trimmed.to_owned()),
            }
        }
    };
    validate_crate_name(&name)?;
    Ok(Cmd::New {
        name,
        dir,
        kit,
        md,
        weft_path,
    })
}

const RUST_KEYWORDS: &[&str] = &[
    "Self", "abstract", "as", "async", "await", "become", "box", "break", "const", "continue",
    "crate", "do", "dyn", "else", "enum", "extern", "false", "final", "fn", "for", "gen", "if",
    "impl", "in", "let", "loop", "macro", "match", "mod", "move", "mut", "override", "priv", "pub",
    "ref", "return", "self", "static", "struct", "super", "trait", "true", "try", "type", "typeof",
    "unsafe", "unsized", "use", "virtual", "where", "while", "yield",
];

const WINDOWS_RESERVED_NAMES: &[&str] = &[
    "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8",
    "com9", "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
];

fn validate_crate_name(name: &str) -> Result<(), String> {
    if name.is_empty()
        || !name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        || name.starts_with('-')
        || name.starts_with(|c: char| c.is_ascii_digit())
    {
        return Err(format!(
            "invalid package name `{name}`: use ASCII letters, digits, `-`, or `_`, starting with a letter or `_`"
        ));
    }
    if name == "_" {
        return Err("invalid package name `_`: `_` cannot be used as a crate name".to_string());
    }
    if RUST_KEYWORDS.contains(&name) {
        return Err(format!(
            "invalid package name `{name}`: cannot be a Rust keyword"
        ));
    }
    let lower = name.to_ascii_lowercase();
    if WINDOWS_RESERVED_NAMES.contains(&lower.as_str()) {
        return Err(format!(
            "invalid package name `{name}`: reserved device name on Windows"
        ));
    }
    Ok(())
}

fn validate_size(s: &str) -> Result<(), String> {
    let bad = || format!("invalid `--size` value `{s}`: expected positive WxH (e.g. `800x600`)");
    let (w, h) = s.split_once('x').ok_or_else(bad)?;
    if w.is_empty()
        || h.is_empty()
        || !w.bytes().all(|b| b.is_ascii_digit())
        || !h.bytes().all(|b| b.is_ascii_digit())
    {
        return Err(bad());
    }
    let w: u32 = w.parse().map_err(|_| bad())?;
    let h: u32 = h.parse().map_err(|_| bad())?;
    if w == 0 || h == 0 {
        return Err(bad());
    }
    Ok(())
}

fn parse_dev(it: &mut impl Iterator<Item = String>) -> Result<Cmd, String> {
    let mut bin = None;
    let mut example = None;
    let mut manifest_path = None;
    let mut theme = None;
    let mut once = false;
    let mut extra = Vec::new();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--" => {
                extra.extend(it);
                break;
            }
            "--bin" => bin = Some(next_value(it, "--bin")?),
            "--example" => example = Some(next_value(it, "--example")?),
            "--manifest-path" => {
                manifest_path = Some(PathBuf::from(next_value(it, "--manifest-path")?))
            }
            "--theme" => theme = Some(PathBuf::from(next_value(it, "--theme")?)),
            "--once" => once = true,
            other => return Err(format!("unknown argument `{other}` for `weft dev`")),
        }
    }
    if bin.is_some() && example.is_some() {
        return Err("`--bin` and `--example` are mutually exclusive for `weft dev`".to_string());
    }
    Ok(Cmd::Dev {
        bin,
        example,
        manifest_path,
        theme,
        once,
        extra,
    })
}

fn parse_snap(it: &mut impl Iterator<Item = String>) -> Result<Cmd, String> {
    let mut out: Option<PathBuf> = None;
    let mut bin = None;
    let mut example = None;
    let mut package = None;
    let mut size = None;
    let mut dark = false;
    let mut tree = false;
    let mut release = false;
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--bin" => bin = Some(next_value(it, "--bin")?),
            "--example" => example = Some(next_value(it, "--example")?),
            "-p" | "--package" => package = Some(next_value(it, &arg)?),
            "--size" => {
                let raw = next_value(it, "--size")?;
                validate_size(&raw)?;
                size = Some(raw);
            }
            "--dark" => dark = true,
            "--tree" => tree = true,
            "--release" => release = true,
            s if s.starts_with('-') => return Err(format!("unknown flag `{s}` for `weft snap`")),
            s => {
                if out.is_some() {
                    return Err(format!("unexpected extra argument `{s}` for `weft snap`"));
                }
                out = Some(PathBuf::from(s));
            }
        }
    }
    if bin.is_some() && example.is_some() {
        return Err("`--bin` and `--example` are mutually exclusive for `weft snap`".to_string());
    }
    let out = out.ok_or("`weft snap` requires an output path (e.g. `out.png`)")?;
    Ok(Cmd::Snap {
        out,
        bin,
        example,
        package,
        size,
        dark,
        tree,
        release,
    })
}

fn parse_check(it: &mut impl Iterator<Item = String>) -> Result<Cmd, String> {
    let mut root = None;
    let mut fast = false;
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--root" => root = Some(PathBuf::from(next_value(it, "--root")?)),
            "--fast" => fast = true,
            other => return Err(format!("unknown argument `{other}` for `weft check`")),
        }
    }
    Ok(Cmd::Check { root, fast })
}

/// Executes a parsed [`Cmd`].
pub fn run(cmd: Cmd) -> Result<(), String> {
    match cmd {
        Cmd::Help => {
            print!("{HELP}");
            Ok(())
        }
        Cmd::Version => {
            println!("weft {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        Cmd::New {
            name,
            dir,
            kit,
            md,
            weft_path,
        } => {
            let parent = dir.unwrap_or_else(|| PathBuf::from("."));
            let created = scaffold_project(&parent, &name, kit, md, weft_path.as_deref())?;
            println!("Created Weft project at {}", created.display());
            Ok(())
        }
        Cmd::Dev {
            bin,
            example,
            manifest_path,
            theme,
            once,
            extra,
        } => run_dev(
            bin.as_deref(),
            example.as_deref(),
            manifest_path.as_deref(),
            theme.as_deref(),
            once,
            &extra,
        ),
        Cmd::Snap {
            out,
            bin,
            example,
            package,
            size,
            dark,
            tree,
            release,
        } => run_snap(
            &out,
            package.as_deref(),
            bin.as_deref(),
            example.as_deref(),
            size.as_deref(),
            dark,
            tree,
            release,
        ),
        Cmd::Check { root, fast } => run_check(root.as_deref(), fast),
    }
}

fn escape_toml_basic_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\u{0008}' => out.push_str("\\b"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\u{000C}' => out.push_str("\\f"),
            '\r' => out.push_str("\\r"),
            c if c.is_control() => {
                let code = c as u32;
                if code <= 0xFFFF {
                    let _ = write!(out, "\\u{code:04X}");
                } else {
                    let _ = write!(out, "\\U{code:08X}");
                }
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Scaffolds a minimal Weft project at `<parent>/<name>`.
pub fn scaffold_project(
    parent: &Path,
    name: &str,
    kit: bool,
    md: bool,
    weft_path: Option<&Path>,
) -> Result<PathBuf, String> {
    validate_crate_name(name)?;
    let root = parent.join(name);
    if root.exists() {
        return Err(format!(
            "target directory `{}` already exists",
            root.display()
        ));
    }
    let src = root.join("src");
    fs::create_dir_all(&src).map_err(|e| format!("cannot create {}: {e}", src.display()))?;

    let mut features = Vec::new();
    if kit {
        features.push("\"kit\"");
    }
    if md {
        features.push("\"md\"");
    }
    let dep = match (weft_path, features.is_empty()) {
        (Some(p), true) => format!(
            "weft = {{ path = {} }}",
            escape_toml_basic_string(&p.to_string_lossy())
        ),
        (Some(p), false) => format!(
            "weft = {{ path = {}, features = [{}] }}",
            escape_toml_basic_string(&p.to_string_lossy()),
            features.join(", ")
        ),
        (None, true) => "weft = \"0.1\"".to_string(),
        (None, false) => format!(
            "weft = {{ version = \"0.1\", features = [{}] }}",
            features.join(", ")
        ),
    };

    let cargo_toml = format!(
        "[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[dependencies]\n{dep}\n"
    );
    let main_rs = format!(
        "#![forbid(unsafe_code)]\n\n\
         use weft::prelude::*;\n\n\
         #[derive(Default)]\n\
         struct State {{\n\
             count: u32,\n\
         }}\n\n\
         fn view(s: &State, cx: &Cx) -> El<State> {{\n\
             let t = cx.theme();\n\
             let c = &t.colors;\n\
             col()\n\
                 .fill(c.page)\n\
                 .align(Align::Center)\n\
                 .justify(Justify::Center)\n\
                 .gap(12.0)\n\
                 .child(text(format!(\"{{}} presses\", s.count)).font_size(t.text.lg.size).color(c.text_strong))\n\
                 .child(\n\
                     el().key(\"inc\")\n\
                         .role(Role::Button)\n\
                         .label(\"Increment\")\n\
                         .focusable()\n\
                         .pad_xy(16.0, 8.0)\n\
                         .radius(t.radii.medium)\n\
                         .fill(c.accent)\n\
                         .on_press(|s: &mut State| s.count += 1)\n\
                         .child(text(\"Press me\").color(c.on_accent)),\n\
                 )\n\
         }}\n\n\
         fn main() -> Result<(), String> {{\n\
             Args::parse(std::env::args().skip(1))?.launch(\"{name}\", (360.0, 220.0), State::default(), view)\n\
         }}\n"
    );
    let gitignore = "/target\n*.actual.png\n*.actual.tree\n";

    fs::write(root.join("Cargo.toml"), cargo_toml)
        .map_err(|e| format!("cannot write Cargo.toml: {e}"))?;
    fs::write(src.join("main.rs"), main_rs)
        .map_err(|e| format!("cannot write src/main.rs: {e}"))?;
    fs::write(root.join(".gitignore"), gitignore)
        .map_err(|e| format!("cannot write .gitignore: {e}"))?;
    Ok(root)
}

const MAX_WATCH_DEPTH: usize = 64;

fn resolve_watch_root(manifest_path: Option<&Path>) -> PathBuf {
    let raw = manifest_path
        .and_then(Path::parent)
        .filter(|p| !p.as_os_str().is_empty())
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));
    fs::canonicalize(&raw).unwrap_or(raw)
}

fn snapshot_mtimes(dir: &Path, skip: Option<&Path>, out: &mut BTreeMap<PathBuf, SystemTime>) {
    let canonical_dir = fs::canonicalize(dir);
    let walk_dir = canonical_dir.as_deref().unwrap_or(dir);
    let canonical_skip = skip.map(|s| fs::canonicalize(s).unwrap_or_else(|_| s.to_path_buf()));
    snapshot_mtimes_bounded(walk_dir, canonical_skip.as_deref(), 0, out);
}

fn snapshot_mtimes_bounded(
    dir: &Path,
    skip: Option<&Path>,
    depth: usize,
    out: &mut BTreeMap<PathBuf, SystemTime>,
) {
    if depth > MAX_WATCH_DEPTH {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(ft) = entry.file_type() else {
            continue;
        };
        if skip.is_some_and(|s| {
            s == path || (ft.is_symlink() && fs::canonicalize(&path).ok().as_deref() == Some(s))
        }) {
            continue;
        }
        if ft.is_dir() {
            if path
                .file_name()
                .is_some_and(|n| n != "target" && n != ".git")
            {
                snapshot_mtimes_bounded(&path, skip, depth + 1, out);
            }
        } else if ft.is_file()
            && path
                .extension()
                .is_some_and(|e| e == "rs" || e == "toml" || e == "json")
            && let Ok(meta) = entry.metadata()
            && let Ok(mtime) = meta.modified()
        {
            out.insert(path, mtime);
        }
    }
}

fn build_app(
    bin: Option<&str>,
    example: Option<&str>,
    manifest_path: Option<&Path>,
) -> Result<bool, String> {
    let mut cmd = Command::new("cargo");
    cmd.arg("build");
    if let Some(m) = manifest_path {
        cmd.arg("--manifest-path").arg(m);
    }
    if let Some(b) = bin {
        cmd.arg("--bin").arg(b);
    }
    if let Some(e) = example {
        cmd.arg("--example").arg(e);
    }
    let status = cmd
        .status()
        .map_err(|e| format!("failed to run `cargo build`: {e}"))?;
    Ok(status.success())
}

fn spawn_app(
    bin: Option<&str>,
    example: Option<&str>,
    manifest_path: Option<&Path>,
    theme: Option<&Path>,
    extra: &[String],
) -> Result<Child, String> {
    let mut cmd = Command::new("cargo");
    cmd.arg("run");
    if let Some(m) = manifest_path {
        cmd.arg("--manifest-path").arg(m);
    }
    if let Some(b) = bin {
        cmd.arg("--bin").arg(b);
    }
    if let Some(e) = example {
        cmd.arg("--example").arg(e);
    }
    if theme.is_some() || !extra.is_empty() {
        cmd.arg("--");
        if let Some(t) = theme {
            cmd.arg("--theme").arg(t);
        }
        cmd.args(extra);
    }
    cmd.spawn()
        .map_err(|e| format!("failed to launch `cargo run`: {e}"))
}

fn run_dev(
    bin: Option<&str>,
    example: Option<&str>,
    manifest_path: Option<&Path>,
    theme: Option<&Path>,
    once: bool,
    extra: &[String],
) -> Result<(), String> {
    if once {
        let mut cmd = Command::new("cargo");
        cmd.arg("check");
        if let Some(m) = manifest_path {
            cmd.arg("--manifest-path").arg(m);
        }
        if let Some(b) = bin {
            cmd.arg("--bin").arg(b);
        }
        if let Some(e) = example {
            cmd.arg("--example").arg(e);
        }
        let status = cmd
            .status()
            .map_err(|e| format!("failed to run `cargo check`: {e}"))?;
        return if status.success() {
            Ok(())
        } else {
            Err(format!("`cargo check` exited with {status}"))
        };
    }

    let watch_root = resolve_watch_root(manifest_path);
    // Live-watched theme files reload inside the running window without restarting.
    let mut prev = BTreeMap::new();
    snapshot_mtimes(&watch_root, theme, &mut prev);
    if !build_app(bin, example, manifest_path)? {
        return Err("initial `cargo build` failed".to_string());
    }
    let mut child = spawn_app(bin, example, manifest_path, theme, extra)?;

    loop {
        thread::sleep(Duration::from_millis(250));
        let mut now = BTreeMap::new();
        snapshot_mtimes(&watch_root, theme, &mut now);
        if now != prev {
            prev = now;
            eprintln!("weft dev: change detected, compiling in background…");
            // Build BEFORE stopping the running window so the UI stays interactive while
            // compiling and remains alive if the edit introduces a compile error.
            if build_app(bin, example, manifest_path)? {
                let _ = child.kill();
                let _ = child.wait();
                child = spawn_app(bin, example, manifest_path, theme, extra)?;
            } else {
                eprintln!("weft dev: compile error — keeping running window alive.");
            }
        } else if let Ok(Some(status)) = child.try_wait() {
            return if status.success() {
                Ok(())
            } else {
                Err(format!("app exited with {status}"))
            };
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn run_snap(
    out: &Path,
    package: Option<&str>,
    bin: Option<&str>,
    example: Option<&str>,
    size: Option<&str>,
    dark: bool,
    tree: bool,
    release: bool,
) -> Result<(), String> {
    let mut cmd = Command::new("cargo");
    cmd.arg("run");
    if release {
        cmd.arg("--release");
    }
    if let Some(p) = package {
        cmd.arg("-p").arg(p);
    }
    if let Some(b) = bin {
        cmd.arg("--bin").arg(b);
    }
    if let Some(e) = example {
        cmd.arg("--example").arg(e);
    }
    cmd.arg("--").arg("--snap").arg(out);
    if let Some(s) = size {
        cmd.arg("--size").arg(s);
    }
    if dark {
        cmd.arg("--dark");
    }
    if tree {
        cmd.arg("--tree");
    }
    let status = cmd
        .status()
        .map_err(|e| format!("failed to run `cargo run`: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("`weft snap` failed with {status}"))
    }
}

const MAX_TOML_DEPTH: usize = 64;

fn is_crates_io_registry(segment: &str) -> bool {
    let trimmed = segment.trim_end_matches('/');
    trimmed == "crates-io"
        || trimmed.eq_ignore_ascii_case("https://github.com/rust-lang/crates.io-index")
        || trimmed.eq_ignore_ascii_case("https://github.com/rust-lang/crates.io-index.git")
        || trimmed.eq_ignore_ascii_case("sparse+https://index.crates.io")
}

fn is_forbidden_patch_path(path: &[String]) -> bool {
    path.len() >= 2 && path[0] == "patch" && is_crates_io_registry(&path[1])
}

struct TomlScanner<'a> {
    src: &'a str,
    pos: usize,
}

impl<'a> TomlScanner<'a> {
    fn new(src: &'a str) -> Self {
        let src = src.strip_prefix('\u{FEFF}').unwrap_or(src);
        Self { src, pos: 0 }
    }

    fn rest(&self) -> &'a str {
        &self.src[self.pos..]
    }

    fn peek(&self) -> Option<char> {
        self.rest().chars().next()
    }

    fn bump(&mut self) -> Option<char> {
        let ch = self.peek()?;
        self.pos += ch.len_utf8();
        Some(ch)
    }

    fn starts_with(&self, pat: &str) -> bool {
        self.rest().starts_with(pat)
    }

    fn skip_inline_ws(&mut self) {
        while let Some(' ' | '\t') = self.peek() {
            self.pos += 1;
        }
    }

    fn skip_to_eol(&mut self) {
        while let Some(ch) = self.bump() {
            if ch == '\n' {
                break;
            }
        }
    }

    fn skip_ws_and_comments(&mut self) {
        loop {
            match self.peek() {
                Some(' ' | '\t' | '\r' | '\n') => self.pos += 1,
                Some('#') => self.skip_to_eol(),
                _ => break,
            }
        }
    }

    fn take_ascii_hex(&mut self, n: usize) -> Option<&'a str> {
        let bytes = self.rest().as_bytes();
        if bytes.len() < n || !bytes[..n].iter().all(u8::is_ascii_hexdigit) {
            return None;
        }
        let slice = &self.src[self.pos..self.pos + n];
        self.pos += n;
        Some(slice)
    }

    fn parse_basic_string(&mut self) -> Option<String> {
        if self.bump() != Some('"') {
            return None;
        }
        let mut out = String::new();
        while let Some(ch) = self.bump() {
            match ch {
                '"' => return Some(out),
                '\n' | '\r' => return None,
                '\\' => {
                    let esc = self.bump()?;
                    match esc {
                        '"' => out.push('"'),
                        '\\' => out.push('\\'),
                        'b' => out.push('\u{0008}'),
                        'f' => out.push('\u{000C}'),
                        'n' => out.push('\n'),
                        'r' => out.push('\r'),
                        't' => out.push('\t'),
                        'u' => {
                            let hex = self.take_ascii_hex(4)?;
                            let cp = u32::from_str_radix(hex, 16).ok()?;
                            out.push(char::from_u32(cp)?);
                        }
                        'U' => {
                            let hex = self.take_ascii_hex(8)?;
                            let cp = u32::from_str_radix(hex, 16).ok()?;
                            out.push(char::from_u32(cp)?);
                        }
                        other => out.push(other),
                    }
                }
                c => out.push(c),
            }
        }
        None
    }

    fn parse_literal_string(&mut self) -> Option<String> {
        if self.bump() != Some('\'') {
            return None;
        }
        let start = self.pos;
        while let Some(ch) = self.bump() {
            match ch {
                '\'' => return Some(self.src[start..self.pos - 1].to_string()),
                '\n' | '\r' => return None,
                _ => {}
            }
        }
        None
    }

    fn skip_multiline_basic_string(&mut self) {
        self.pos += 3;
        while let Some(ch) = self.peek() {
            if ch == '\\' {
                self.pos += 1;
                let _ = self.bump();
            } else if self.starts_with("\"\"\"") {
                self.pos += 3;
                for _ in 0..2 {
                    if self.peek() == Some('"') {
                        self.pos += 1;
                    } else {
                        break;
                    }
                }
                return;
            } else {
                let _ = self.bump();
            }
        }
    }

    fn skip_multiline_literal_string(&mut self) {
        self.pos += 3;
        while self.pos < self.src.len() {
            if self.starts_with("'''") {
                self.pos += 3;
                for _ in 0..2 {
                    if self.peek() == Some('\'') {
                        self.pos += 1;
                    } else {
                        break;
                    }
                }
                return;
            }
            let _ = self.bump();
        }
    }

    fn parse_key(&mut self) -> Option<String> {
        match self.peek()? {
            '"' => self.parse_basic_string(),
            '\'' => self.parse_literal_string(),
            c if c.is_ascii_alphanumeric() || c == '-' || c == '_' => {
                let start = self.pos;
                while let Some(ch) = self.peek() {
                    if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' {
                        self.pos += 1;
                    } else {
                        break;
                    }
                }
                Some(self.src[start..self.pos].to_string())
            }
            _ => None,
        }
    }

    fn parse_key_path(&mut self) -> Option<Vec<String>> {
        self.skip_inline_ws();
        let first = self.parse_key()?;
        let mut path = vec![first];
        loop {
            self.skip_inline_ws();
            if self.peek() == Some('.') {
                self.pos += 1;
                self.skip_inline_ws();
                path.push(self.parse_key()?);
            } else {
                break;
            }
        }
        Some(path)
    }

    fn check_value(&mut self, prefix: &[String], depth: usize) -> bool {
        self.skip_inline_ws();
        if depth > MAX_TOML_DEPTH {
            self.skip_to_eol();
            return false;
        }
        if self.starts_with("\"\"\"") {
            self.skip_multiline_basic_string();
            false
        } else if self.starts_with("'''") {
            self.skip_multiline_literal_string();
            false
        } else if self.peek() == Some('"') {
            let _ = self.parse_basic_string();
            false
        } else if self.peek() == Some('\'') {
            let _ = self.parse_literal_string();
            false
        } else if self.peek() == Some('{') {
            self.check_inline_table(prefix, depth + 1)
        } else if self.peek() == Some('[') {
            self.skip_array(depth + 1);
            false
        } else {
            while let Some(ch) = self.peek() {
                if matches!(ch, ' ' | '\t' | '\r' | '\n' | '#' | ',' | ']' | '}') {
                    break;
                }
                let _ = self.bump();
            }
            false
        }
    }

    fn check_inline_table(&mut self, prefix: &[String], depth: usize) -> bool {
        if self.bump() != Some('{') {
            return false;
        }
        loop {
            self.skip_ws_and_comments();
            match self.peek() {
                None => return false,
                Some('}') => {
                    self.pos += 1;
                    return false;
                }
                Some(',') => self.pos += 1,
                _ => {
                    let iter_start = self.pos;
                    if let Some(keys) = self.parse_key_path() {
                        let mut full = prefix.to_vec();
                        full.extend(keys);
                        if is_forbidden_patch_path(&full) {
                            return true;
                        }
                        self.skip_inline_ws();
                        if self.peek() == Some('=') {
                            self.pos += 1;
                            if self.check_value(&full, depth) {
                                return true;
                            }
                        }
                    }
                    if self.pos == iter_start {
                        let _ = self.bump();
                    }
                }
            }
        }
    }

    fn skip_array(&mut self, depth: usize) {
        if self.bump() != Some('[') {
            return;
        }
        loop {
            self.skip_ws_and_comments();
            match self.peek() {
                None => return,
                Some(']') => {
                    self.pos += 1;
                    return;
                }
                Some(',') => self.pos += 1,
                _ => {
                    let iter_start = self.pos;
                    let _ = self.check_value(&[], depth);
                    if self.pos == iter_start {
                        let _ = self.bump();
                    }
                }
            }
        }
    }

    fn has_crates_io_patch(&mut self) -> bool {
        let mut current_table: Vec<String> = Vec::new();
        loop {
            self.skip_ws_and_comments();
            if self.pos >= self.src.len() {
                return false;
            }
            let start = self.pos;
            if self.peek() == Some('[') {
                let is_array_table = self.starts_with("[[");
                self.pos += if is_array_table { 2 } else { 1 };
                if let Some(path) = self.parse_key_path() {
                    self.skip_inline_ws();
                    let closed = if is_array_table {
                        self.starts_with("]]")
                    } else {
                        self.peek() == Some(']')
                    };
                    if closed {
                        self.pos += if is_array_table { 2 } else { 1 };
                        if is_forbidden_patch_path(&path) {
                            return true;
                        }
                        current_table = path;
                    } else {
                        self.skip_to_eol();
                    }
                } else {
                    self.skip_to_eol();
                }
            } else if let Some(keys) = self.parse_key_path() {
                let mut full = current_table.clone();
                full.extend(keys);
                self.skip_inline_ws();
                if self.peek() == Some('=') {
                    self.pos += 1;
                    if is_forbidden_patch_path(&full) {
                        return true;
                    }
                    if self.check_value(&full, 0) {
                        return true;
                    }
                } else {
                    self.skip_to_eol();
                }
            } else {
                self.skip_to_eol();
            }
            if self.pos == start {
                self.skip_to_eol();
            }
        }
    }
}

/// Verifies zero `[patch.crates-io]` hygiene in `Cargo.toml` at `root`.
pub fn check_manifest_hygiene(root: &Path) -> Result<(), String> {
    let manifest_path = root.join("Cargo.toml");
    let text = fs::read_to_string(&manifest_path)
        .map_err(|e| format!("cannot read {}: {e}", manifest_path.display()))?;
    if TomlScanner::new(&text).has_crates_io_patch() {
        return Err(format!(
            "{} contains `[patch.crates-io]`, which violates weft's zero-patch policy",
            manifest_path.display()
        ));
    }
    Ok(())
}

fn run_step(root: &Path, label: &str, program: &str, args: &[&str]) -> Result<(), String> {
    eprintln!("weft check: {label}…");
    let status = Command::new(program)
        .args(args)
        .current_dir(root)
        .stdin(Stdio::null())
        .status()
        .map_err(|e| format!("failed to run `{program}`: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{label} failed ({status})"))
    }
}

fn run_check(root: Option<&Path>, fast: bool) -> Result<(), String> {
    let root = root
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));
    check_manifest_hygiene(&root)?;
    run_step(
        &root,
        "cargo fmt --check",
        "cargo",
        &["fmt", "--all", "--check"],
    )?;
    run_step(
        &root,
        "cargo clippy",
        "cargo",
        &["clippy", "--all-targets", "--", "-D", "warnings"],
    )?;
    if !fast {
        run_step(&root, "cargo test", "cargo", &["test"])?;
    }
    eprintln!("weft check: all checks passed.");
    Ok(())
}

/// Entrypoint helper returning an [`ExitCode`].
pub fn main_entry() -> ExitCode {
    match parse_args(std::env::args().skip(1)).and_then(run) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("error: {err}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("weft-cli-unit-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[cfg(unix)]
    #[test]
    fn snapshot_mtimes_ignores_symlink_directory_cycles() {
        use std::os::unix::fs::symlink;

        let tmp = test_temp_dir("symlink-cycle");
        let src = tmp.join("src");
        fs::create_dir_all(&src).unwrap();
        let main_rs = src.join("main.rs");
        fs::write(&main_rs, "fn main() {}\n").unwrap();
        // Self/ancestor cycle and a directory symlink wearing a watched extension.
        symlink(&tmp, src.join("loop")).unwrap();
        symlink(&tmp, src.join("loop.json")).unwrap();

        let mut out = BTreeMap::new();
        snapshot_mtimes(&tmp, None, &mut out);

        let canonical_main = fs::canonicalize(&main_rs).unwrap();
        assert_eq!(out.len(), 1);
        assert!(out.contains_key(&canonical_main));
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn snapshot_mtimes_enforces_max_watch_depth() {
        let tmp = test_temp_dir("max-depth");
        let shallow = tmp.join("shallow.rs");
        fs::write(&shallow, "// shallow\n").unwrap();

        let mut deep_dir = tmp.clone();
        for i in 0..=MAX_WATCH_DEPTH + 4 {
            deep_dir.push(format!("d{i}"));
        }
        fs::create_dir_all(&deep_dir).unwrap();
        let deep = deep_dir.join("deep.rs");
        fs::write(&deep, "// deep\n").unwrap();

        let mut out = BTreeMap::new();
        snapshot_mtimes(&tmp, None, &mut out);

        let canonical_shallow = fs::canonicalize(&shallow).unwrap();
        let canonical_deep = fs::canonicalize(&deep).unwrap();
        assert!(out.contains_key(&canonical_shallow));
        assert!(!out.contains_key(&canonical_deep));
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn snapshot_mtimes_skips_theme_across_relative_and_canonical_paths() {
        let tmp = test_temp_dir("theme-skip");
        let sub = tmp.join("sub");
        fs::create_dir_all(&sub).unwrap();
        let main_rs = sub.join("main.rs");
        let theme_json = tmp.join("theme.json");
        fs::write(&main_rs, "fn main() {}\n").unwrap();
        fs::write(&theme_json, "{}\n").unwrap();

        let non_canonical_root = tmp.join("sub").join("..");
        let canonical_root = fs::canonicalize(&tmp).unwrap();
        let canonical_theme = fs::canonicalize(&theme_json).unwrap();
        let non_canonical_theme = tmp.join("sub").join("..").join("theme.json");

        // Non-canonical watch root + canonical skip path.
        let mut out_a = BTreeMap::new();
        snapshot_mtimes(&non_canonical_root, Some(&canonical_theme), &mut out_a);
        assert!(!out_a.contains_key(&canonical_theme));
        assert!(out_a.contains_key(&fs::canonicalize(&main_rs).unwrap()));

        // Canonical watch root + non-canonical skip path.
        let mut out_b = BTreeMap::new();
        snapshot_mtimes(&canonical_root, Some(&non_canonical_theme), &mut out_b);
        assert!(!out_b.contains_key(&canonical_theme));
        assert!(out_b.contains_key(&fs::canonicalize(&main_rs).unwrap()));

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn resolve_watch_root_handles_bare_manifest_filename() {
        let bare = resolve_watch_root(Some(Path::new("Cargo.toml")));
        let default = resolve_watch_root(None);
        assert!(!bare.as_os_str().is_empty());
        assert_eq!(bare, default);
        assert_eq!(bare, fs::canonicalize(".").unwrap());

        let tmp = test_temp_dir("watch-root");
        let resolved = resolve_watch_root(Some(&tmp.join("Cargo.toml")));
        assert_eq!(resolved, fs::canonicalize(&tmp).unwrap());
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn escape_toml_basic_string_follows_toml_v1_and_round_trips() {
        let raw = "C:\\weft\"dev\u{0008}\t\n\u{000C}\r\u{0000}\u{001B}\u{007F}café";
        let escaped = escape_toml_basic_string(raw);
        assert_eq!(
            escaped,
            "\"C:\\\\weft\\\"dev\\b\\t\\n\\f\\r\\u0000\\u001B\\u007Fcafé\""
        );
        assert!(!escaped.contains("\\u{"));
        let decoded = TomlScanner::new(&escaped).parse_basic_string().unwrap();
        assert_eq!(decoded, raw);
    }
}
