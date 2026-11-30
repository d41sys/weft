//! weft-harness: drive a weft app by text commands, for scripts, CI and
//! (later) test cases. The platform runs it two ways: a control socket next
//! to a live window (`WEFT_CONTROL=<path>`), and headless (`WEFT_HEADLESS=1
//! WEFT_SCRIPT=<file>`), rendering offscreen.
//!
//! One command per line; `#` starts a comment. Selectors are CSS. Replies are
//! one line of JSON (`{"ok":...}` or `{"error":"..."}`).
//!
//! CONTRACT (fixed; other crates code against it): every `pub` item in this
//! file. The commands are implemented in `commands`.

use std::time::Duration;

use weft_base::{Point, Size};

use weft_gfx::{FrameStats, RgbaImage};
use weft_ui::Ui;

mod commands;

/// What the harness needs from the running app. The platform implements it
/// for both the windowed and the headless runner.
pub trait Host {
    fn ui(&mut self) -> &mut Ui;
    /// Delivers pending app work (events to the app, messages) and renders one
    /// frame, so geometry and pixels are current.
    fn pump(&mut self);
    /// The current frame at physical size.
    fn screenshot(&mut self) -> RgbaImage;
    /// Logical window size.
    fn resize(&mut self, size: Size);
    fn render_stats(&self) -> FrameStats;
    /// Keeps pumping (input, messages, animations) for `d` of real time.
    fn wait(&mut self, d: Duration);
}

/// Help text per command: (name, "args — effect").
pub const COMMANDS: &[(&str, &str)] = &[
    ("size", "W H — resize the window (logical px)"),
    ("ready", "— pump until no frame is pending (max 5 s)"),
    (
        "click",
        "SEL | X Y [count] — primary click at the element's centre or a point",
    ),
    ("rclick", "SEL | X Y — secondary click"),
    ("hover", "SEL | X Y — move the pointer there"),
    ("down", "X Y — pointer down"),
    ("up", "X Y — pointer up"),
    (
        "drag",
        "X1 Y1 X2 Y2 [steps] — press, move in steps, release",
    ),
    ("wheel", "SEL | X Y DX DY — scroll by px"),
    ("key", "COMBO — e.g. enter, escape, cmd+k, shift+tab, a"),
    (
        "type",
        "TEXT — rest of the line, typed into the focused element",
    ),
    ("focus", "SEL — focus an element"),
    (
        "shot",
        "PATH [SEL] — PNG of the window, or cropped to an element",
    ),
    ("tree", "[SEL] — the subtree dump"),
    ("info", "SEL — node info as JSON"),
    ("css", "SEL — computed style as JSON"),
    ("rules", "SEL — matched rules as JSON"),
    ("rect", "SEL — border box as JSON"),
    ("text", "SEL — text content"),
    ("value", "SEL — form value"),
    ("count", "SEL — number of matches"),
    ("layers", "— compositing layers as JSON"),
    ("stats", "— ui and render stats as JSON"),
    ("a11y", "— accessibility tree summary"),
    ("theme", "light | dark"),
    (
        "sheet",
        "NAME CSS — add an author sheet (CSS is the rest of the line)",
    ),
    ("wait", "MS — keep running for MS milliseconds"),
    ("freeze-anims", "on | off"),
    (
        "motion-at",
        "MS | off — show animations as at MS after their start",
    ),
    (
        "expect",
        "SEL exists | missing | count N | text TEXT | value TEXT | class NAME — fail unless true",
    ),
    ("help", "— list commands"),
];

/// The command interpreter. Holds the last pointer position between commands.
pub struct Harness {
    pub(crate) pointer: Point,
}

impl Default for Harness {
    fn default() -> Self {
        Harness::new()
    }
}

impl Harness {
    pub fn new() -> Harness {
        Harness {
            pointer: Point::ZERO,
        }
    }

    /// Runs one line. `Ok` holds the JSON reply; `Err` the error message.
    /// Blank and comment lines reply `Ok("null")`.
    pub fn run(&mut self, host: &mut dyn Host, line: &str) -> Result<String, String> {
        let line = line.trim_start();
        if line.trim().is_empty() || line.starts_with('#') {
            return Ok("null".to_string());
        }
        let (name, rest) = match line.find(char::is_whitespace) {
            Some(i) => (
                &line[..i],
                line[i..]
                    .strip_prefix(|c: char| c.is_whitespace())
                    .unwrap_or(""),
            ),
            None => (line, ""),
        };
        let rest = rest.trim_end_matches(['\r', '\n']);
        self.command(host, name, rest).map(|v| v.to_string())
    }

    /// Runs every line; stops at the first error and returns (1-based line, message).
    pub fn run_script(
        &mut self,
        host: &mut dyn Host,
        script: &str,
    ) -> Result<Vec<String>, (usize, String)> {
        let mut replies = Vec::new();
        for (index, line) in script.lines().enumerate() {
            replies.push(self.run(host, line).map_err(|e| (index + 1, e))?);
        }
        Ok(replies)
    }
}
