//! Minimal, zero-dependency CLI library for Weft projects (`new`, `dev`, `snap`, `check`).

#![forbid(unsafe_code)]

use std::collections::BTreeMap;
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
    it.next().ok_or_else(|| format!("{flag} requires a value"))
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
    let (dir, name) = match dir {
        Some(d) => (Some(d), raw_name),
        None => {
            let p = Path::new(&raw_name);
            match (p.parent(), p.file_name().and_then(|s| s.to_str())) {
                (Some(par), Some(leaf)) if !par.as_os_str().is_empty() => {
                    (Some(par.to_path_buf()), leaf.to_owned())
                }
                _ => (None, raw_name),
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
            "--size" => size = Some(next_value(it, "--size")?),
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
        (Some(p), true) => format!("weft = {{ path = {:?} }}", p.display().to_string()),
        (Some(p), false) => format!(
            "weft = {{ path = {:?}, features = [{}] }}",
            p.display().to_string(),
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

fn snapshot_mtimes(dir: &Path, skip: Option<&Path>, out: &mut BTreeMap<PathBuf, SystemTime>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if skip.is_some_and(|s| s == path) {
            continue;
        }
        if path.is_dir() {
            if path
                .file_name()
                .is_some_and(|n| n != "target" && n != ".git")
            {
                snapshot_mtimes(&path, skip, out);
            }
        } else if path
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

    let watch_root = manifest_path
        .and_then(Path::parent)
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));
    // Live-watched theme files reload inside the running window without restarting.
    let live_theme = theme.and_then(|t| fs::canonicalize(t).ok().or_else(|| Some(t.to_path_buf())));
    let mut prev = BTreeMap::new();
    snapshot_mtimes(&watch_root, live_theme.as_deref(), &mut prev);
    if !build_app(bin, example, manifest_path)? {
        return Err("initial `cargo build` failed".to_string());
    }
    let mut child = spawn_app(bin, example, manifest_path, theme, extra)?;

    loop {
        thread::sleep(Duration::from_millis(250));
        let mut now = BTreeMap::new();
        snapshot_mtimes(&watch_root, live_theme.as_deref(), &mut now);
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

/// Verifies zero `[patch.crates-io]` hygiene in `Cargo.toml` at `root`.
pub fn check_manifest_hygiene(root: &Path) -> Result<(), String> {
    let manifest_path = root.join("Cargo.toml");
    let text = fs::read_to_string(&manifest_path)
        .map_err(|e| format!("cannot read {}: {e}", manifest_path.display()))?;
    if text.contains("[patch.crates-io]") {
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
