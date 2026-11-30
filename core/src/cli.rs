//! The command line an example accepts:
//!
//! - `--snap out.png` draws one frame offscreen, writes it and exits.
//! - `--tree` prints the elements as JSON and exits.
//! - `--size WxH` the logical size of the window or picture.
//! - `--scale N` physical px per logical px of the picture (2 by default).
//! - `--dark` the dark appearance of a picture or tree.
//!
//! With neither `--snap` nor `--tree` the example opens a window.

use std::path::PathBuf;

use crate::{El, Runtime, run};

#[derive(Clone, Debug, PartialEq)]
pub struct Args {
    pub snap: Option<PathBuf>,
    pub tree: bool,
    pub size: Option<(f32, f32)>,
    pub scale: f32,
    pub dark: bool,
}

impl Default for Args {
    fn default() -> Args {
        Args {
            snap: None,
            tree: false,
            size: None,
            scale: 2.0,
            dark: false,
        }
    }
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
    pub fn from_env() -> Result<Args, String> {
        Args::parse(std::env::args().skip(1))
    }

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
                other => return Err(format!("unknown argument `{other}`")),
            }
        }
        Ok(out)
    }

    /// Whether the run draws and prints without a window.
    pub fn headless(&self) -> bool {
        self.snap.is_some() || self.tree
    }

    /// Does what the arguments ask: a picture and/or the tree with no window, or a window.
    /// `size` is used when `--size` is not given.
    pub fn launch<S: 'static>(
        &self,
        title: &str,
        size: (f32, f32),
        state: S,
        view: fn(&S) -> El<S>,
    ) -> Result<(), String> {
        let size = self.size.unwrap_or(size);
        if !self.headless() {
            return run(title, size, state, view);
        }
        let mut rt = Runtime::new(state, view, size, self.scale, self.dark);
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
            "--snap", "out.png", "--size", "640x420", "--dark", "--tree", "--scale", "1",
        ])
        .unwrap();
        assert_eq!(a.snap, Some(PathBuf::from("out.png")));
        assert_eq!(a.size, Some((640.0, 420.0)));
        assert!(a.dark && a.tree && a.headless());
        assert_eq!(a.scale, 1.0);
        assert!(!parse(&[]).unwrap().headless());
    }

    #[test]
    fn rejects_what_it_does_not_know() {
        assert!(parse(&["--size", "640"]).is_err());
        assert!(parse(&["--snap"]).is_err());
        assert!(parse(&["--bogus"]).is_err());
        assert!(parse(&["--scale", "0"]).is_err());
    }
}
