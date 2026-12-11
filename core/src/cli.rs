//! The command line an example accepts:
//!
//! - `--snap out.png` draws one frame offscreen, writes it and exits.
//! - `--tree` prints the elements as JSON and exits.
//! - `--size WxH` the logical size of the window or picture.
//! - `--scale N` physical px per logical px of the picture (2 by default).
//! - `--dark` the dark appearance of a picture or tree.
//! - `--script file.weft` runs a script (see `script`) with no window and exits with 0 when it
//!   passes and 1 when a line fails, after printing `file:line: message`. `--snap` and `--tree`
//!   then show the state the script left.
//! - `--snapshots dir` where the script's `snapshot` goldens are: by default `tests/snapshots`
//!   next to the folder the script is in (`core/scripts/a.weft` uses `core/tests/snapshots`).
//!   `WEFT_UPDATE_SNAPSHOTS=1` writes them instead of comparing.
//!
//! - `--trace out.json` records the frames the run draws, with the work each did, why it was
//!   drawn and what kept the loop awake, and the memory by owner at the end, in one JSON document
//!   (see `Runtime::trace_document`). In a window the document is closed when the window is.
//! - `--film path` with `--script` makes a picture of the window after each step: a folder of
//!   PNG files, or, for a name that ends in `.png` or `.apng`, one animated picture (see
//!   `script::Options::film`). It needs a GPU.
//! - `--theme file` reads the tokens and values of a theme file (see `Runtime::watch_theme_file`);
//!   in a debug build a window applies each change saved to it, with no rebuild.
//!
//! With none of `--snap`, `--tree` and `--script` the example opens a window. An argument that is
//! not an option (it does not begin with `-`) and not the value of one is a link or a file the
//! launch hands the app, which a window's launch gives to `on_open` (see `Runtime::claim_scheme`).

use std::path::{Path, PathBuf};

use crate::script::{self, Options};
use crate::{Cx, El, Runtime, run_opening};

/// Parsed command-line arguments accepted by examples and headless runs.
#[derive(Clone, Debug, PartialEq)]
pub struct Args {
    /// Offscreen snapshot output path (`--snap`).
    pub snap: Option<PathBuf>,
    /// Print the element tree as JSON and exit (`--tree`).
    pub tree: bool,
    /// Logical window or picture size in px (`--size WxH`).
    pub size: Option<(f32, f32)>,
    /// Physical px per logical px (`--scale N`).
    pub scale: f32,
    /// Use the dark appearance (`--dark`).
    pub dark: bool,
    /// Headless script path to execute (`--script`).
    pub script: Option<PathBuf>,
    /// Directory containing script snapshot goldens (`--snapshots`).
    pub snapshots: Option<PathBuf>,
    /// Frame and memory trace JSON output path (`--trace`).
    pub trace: Option<PathBuf>,
    /// Output directory or animated PNG path for script frames (`--film`).
    pub film: Option<PathBuf>,
    /// Theme file path to load and watch (`--theme`).
    pub theme: Option<PathBuf>,
    /// Links and files the launch hands the app: the arguments that are neither options nor
    /// their values.
    pub targets: Vec<String>,
}

impl Default for Args {
    fn default() -> Args {
        Args {
            snap: None,
            tree: false,
            size: None,
            scale: 2.0,
            dark: false,
            script: None,
            snapshots: None,
            trace: None,
            film: None,
            theme: None,
            targets: Vec::new(),
        }
    }
}

/// `tests/snapshots` beside the folder the script is in.
fn default_snapshots(script: &Path) -> PathBuf {
    let dir = script.parent().unwrap_or(Path::new(""));
    let up = match dir.file_name() {
        Some(name) if name != ".." => dir.parent().unwrap_or(Path::new("")).to_path_buf(),
        _ => dir.join(".."),
    };
    up.join("tests").join("snapshots")
}

fn parse_size(s: &str) -> Result<(f32, f32), String> {
    let bad = || format!("--size wants WIDTHxHEIGHT, got `{s}`");
    let (w, h) = s.split_once('x').ok_or_else(bad)?;
    let w: f32 = w.parse().map_err(|_| bad())?;
    let h: f32 = h.parse().map_err(|_| bad())?;
    if w >= 1.0 && h >= 1.0 && w.is_finite() && h.is_finite() {
        Ok((w, h))
    } else {
        Err(bad())
    }
}

impl Args {
    /// Parses command-line arguments from the current process environment.
    pub fn from_env() -> Result<Args, String> {
        Args::parse(std::env::args().skip(1))
    }

    /// Parses command-line arguments from an iterator of argument strings.
    pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Args, String> {
        let mut out = Args::default();
        let mut it = args.into_iter();
        while let Some(a) = it.next() {
            let mut value = |flag: &str| it.next().ok_or_else(|| format!("{flag} needs a value"));
            match a.as_str() {
                "--snap" => out.snap = Some(PathBuf::from(value("--snap")?)),
                "--size" => out.size = Some(parse_size(&value("--size")?)?),
                "--scale" => {
                    let v = value("--scale")?;
                    out.scale = v
                        .parse::<f32>()
                        .ok()
                        .filter(|s| *s > 0.0 && s.is_finite())
                        .ok_or_else(|| format!("--scale wants a positive number, got `{v}`"))?;
                }
                "--tree" => out.tree = true,
                "--dark" => out.dark = true,
                "--script" => out.script = Some(PathBuf::from(value("--script")?)),
                "--snapshots" => out.snapshots = Some(PathBuf::from(value("--snapshots")?)),
                "--trace" => out.trace = Some(PathBuf::from(value("--trace")?)),
                "--film" => out.film = Some(PathBuf::from(value("--film")?)),
                "--theme" => out.theme = Some(PathBuf::from(value("--theme")?)),
                // A link or a file: the window's launch hands it to `on_open`.
                other if !other.starts_with('-') => out.targets.push(other.to_owned()),
                other => return Err(format!("unknown argument `{other}`")),
            }
        }
        if out.film.is_some() && out.script.is_none() {
            return Err("--film is the film of a script: it needs --script".to_string());
        }
        Ok(out)
    }

    /// Whether the run draws and prints without a window.
    pub fn headless(&self) -> bool {
        self.snap.is_some() || self.tree || self.script.is_some()
    }

    /// Does what the arguments ask: a script, a picture and/or the tree with no window, or a
    /// window. `size` is used when `--size` is not given. A script that fails prints
    /// `file:line: message` on stderr and ends the process with exit code 1.
    pub fn launch<S: 'static>(
        &self,
        title: &str,
        size: (f32, f32),
        state: S,
        view: fn(&S, &Cx) -> El<S>,
    ) -> Result<(), String> {
        self.launch_with(title, size, state, view, |_| {})
    }

    /// `launch`, with the runtime handed to `setup` once it is made, in a window and in a
    /// headless run alike (see `run_with`): the app's shortcuts (`set_shortcuts`), its themes,
    /// the handler of file panels (`on_file_choice`).
    pub fn launch_with<S: 'static>(
        &self,
        title: &str,
        size: (f32, f32),
        state: S,
        view: fn(&S, &Cx) -> El<S>,
        setup: impl FnOnce(&mut Runtime<S>),
    ) -> Result<(), String> {
        let size = self.size.unwrap_or(size);
        let trace = match &self.trace {
            Some(path) => {
                let file = std::fs::File::create(path)
                    .map_err(|e| format!("cannot write {}: {e}", path.display()))?;
                Some(std::io::BufWriter::new(file))
            }
            None => None,
        };
        let theme = self.theme.clone();
        let windowed = !self.headless();
        let setup = move |rt: &mut Runtime<S>| {
            if let Some(file) = trace {
                rt.trace_document(Box::new(file));
            }
            setup(rt);
            if let Some(path) = &theme {
                // A window keeps watching a file that has an error and takes it when it is
                // mended; a run with no window has no use for one it cannot read.
                if let Err(e) = rt.watch_theme_file(path) {
                    eprintln!("weft: {}: {e}", path.display());
                    if !windowed {
                        std::process::exit(2);
                    }
                }
            }
        };
        if windowed {
            return run_opening(title, size, state, view, setup, &self.targets);
        }
        let mut rt = Runtime::new(state, view, size, self.scale, self.dark);
        setup(&mut rt);
        if let Some(path) = &self.script {
            let source = std::fs::read_to_string(path)
                .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
            let snapshots = self
                .snapshots
                .clone()
                .unwrap_or_else(|| default_snapshots(path));
            let mut opts = Options::from_env(path.display().to_string(), snapshots);
            opts.film = self.film.clone();
            if let Err(e) = script::run(&mut rt, &source, &opts) {
                rt.finish_trace();
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        if self.tree {
            let text = serde_json::to_string_pretty(&rt.tree())
                .map_err(|e| format!("cannot print the tree: {e}"))?;
            println!("{text}");
        }
        if let Some(path) = &self.snap {
            let image = rt.snapshot()?;
            std::fs::write(path, weft_gfx::encode_png(&image))
                .map_err(|e| format!("cannot write {}: {e}", path.display()))?;
        }
        rt.finish_trace();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Result<Args, String> {
        Args::parse(args.iter().map(|s| s.to_string()))
    }

    #[test]
    fn reads_every_flag() {
        let a = parse(&[
            "--snap",
            "out.png",
            "--size",
            "640x420",
            "--dark",
            "--tree",
            "--scale",
            "1",
            "--script",
            "a/b.weft",
            "--snapshots",
            "goldens",
            "--trace",
            "frames.json",
            "--film",
            "film.png",
            "--theme",
            "look.theme",
        ])
        .unwrap();
        assert_eq!(a.trace, Some(PathBuf::from("frames.json")));
        assert_eq!(a.film, Some(PathBuf::from("film.png")));
        assert_eq!(a.theme, Some(PathBuf::from("look.theme")));
        assert_eq!(a.script, Some(PathBuf::from("a/b.weft")));
        assert_eq!(a.snapshots, Some(PathBuf::from("goldens")));
        assert_eq!(a.snap, Some(PathBuf::from("out.png")));
        assert_eq!(a.size, Some((640.0, 420.0)));
        assert!(a.dark && a.tree && a.headless());
        assert_eq!(a.scale, 1.0);
        assert!(!parse(&[]).unwrap().headless());
        assert!(parse(&["--script", "a.weft"]).unwrap().headless());
    }

    #[test]
    fn goldens_are_beside_the_scripts_folder() {
        let d = |p: &str| default_snapshots(Path::new(p));
        assert_eq!(d("core/scripts/a.weft"), Path::new("core/tests/snapshots"));
        assert_eq!(d("scripts/a.weft"), Path::new("tests/snapshots"));
        assert_eq!(d("a.weft"), Path::new("../tests/snapshots"));
        assert_eq!(d("../a.weft"), Path::new("../../tests/snapshots"));
    }

    #[test]
    fn leaves_links_and_files_to_the_launch() {
        let a = parse(&["notes://new", "--dark", "draft.txt"]).unwrap();
        assert_eq!(
            a,
            Args {
                dark: true,
                targets: vec!["notes://new".into(), "draft.txt".into()],
                ..Args::default()
            }
        );
    }

    #[test]
    fn the_value_of_an_option_is_not_a_file_to_open() {
        let dir = std::env::temp_dir().join(format!("weft-cli-theme-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let theme = dir.join("look.theme");
        std::fs::write(&theme, "").unwrap();
        let a = parse(&["--theme", theme.to_str().unwrap(), "weft-gallery://x"]).unwrap();
        let targets =
            weft_platform::launch::targets_from_args(&a.targets, &["weft-gallery".into()]);
        std::fs::remove_dir_all(&dir).ok();
        assert_eq!(targets, [crate::OpenTarget::Url("weft-gallery://x".into())]);
    }

    #[test]
    fn rejects_what_it_does_not_know() {
        assert!(parse(&["--size", "640"]).is_err());
        assert!(parse(&["--snap"]).is_err());
        assert!(parse(&["--bogus"]).is_err());
        assert!(parse(&["-x"]).is_err());
        assert!(parse(&["--scale", "0"]).is_err());
        assert!(parse(&["--script"]).is_err());
        assert!(parse(&["--trace"]).is_err());
        assert!(
            parse(&["--film", "out"]).is_err(),
            "a film is the film of a script"
        );
    }
}
