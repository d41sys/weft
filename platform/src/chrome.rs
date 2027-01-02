//! A window's chrome: the title bar, the material under a part of it, the size it may have, and
//! where it was left.
//!
//! The options a scene gives are values (`TitleBar`, `Material`, `Limits`); this module holds what
//! is arithmetic on them (where a saved window goes on the screens there are now, what is kept
//! of it) apart from the system, so that it can be checked without a display, and the parts that
//! speak to the system's windows.
//!
//! - A title bar is `Standard`, `Transparent` (it takes the colour of the content, and the title
//!   is not drawn) or `FullSize` (the content runs under it, and the window's buttons float over
//!   the content: `Inset` says how much room they take). Only macOS lays a window out this way;
//!   other systems keep the frame they have and the inset is nothing.
//! - A `Material` is the system's translucent surface (what a sidebar is made of), drawn under
//!   a region of the window that the scene says (`Scene::materials`) and left transparent in the
//!   scene's own picture. macOS renders them with `NSVisualEffectView` (and `NSGlassEffectView`
//!   for `Material::Glass` on macOS 26+); elsewhere the scene fills the region with a colour.
//! - `Limits` are the least and most size, and a shape to keep. They may change while the window
//!   runs.
//! - A window with a name is saved where it was left, on which display, and put back there when
//!   it opens, if that display is still there.

use std::path::{Component, Path, PathBuf};

use web_time::{Duration, Instant};
use weft_base::{Point, Rect, Size};

/// The system's translucent surfaces.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Material {
    /// What the sidebar of a document or mail window is made of.
    Sidebar,
    /// The background of a window's content.
    Content,
    /// A popover's.
    Popover,
    /// Liquid Glass (`NSGlassEffectView` on macOS 26+, falling back to `Popover` on older macOS).
    Glass,
}

/// How the window's title bar is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TitleBar {
    /// The system's.
    #[default]
    Standard,
    /// Of the colour of the content, with no title: the window looks like one piece.
    Transparent,
    /// `Transparent`, and the content runs under it: the scene leaves room for the buttons
    /// (`Inset`).
    FullSize,
}

impl TitleBar {
    /// Whether the content runs under the title bar.
    pub fn is_full_size(self) -> bool {
        self == TitleBar::FullSize
    }
}

/// The least and most size of a window's content, and the shape it keeps, in logical px.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Limits {
    /// Minimum content size in logical px.
    pub min: Option<Size>,
    /// Maximum content size in logical px.
    pub max: Option<Size>,
    /// Width over height.
    pub aspect: Option<f32>,
}

impl Limits {
    /// A size held to the limits: its aspect first (the height follows the width), then the least
    /// and the most.
    pub fn fit(&self, size: Size) -> Size {
        let mut size = Size::new(
            if size.w.is_finite() { size.w } else { 0.0 },
            if size.h.is_finite() { size.h } else { 0.0 },
        );
        if let Some(aspect) = self.aspect.filter(|a| a.is_finite() && *a > 0.0) {
            let h = size.w / aspect;
            if h.is_finite() {
                size.h = h;
            }
        }
        if let Some(min) = self.min {
            if min.w.is_finite() {
                size.w = size.w.max(min.w);
            }
            if min.h.is_finite() {
                size.h = size.h.max(min.h);
            }
        }
        if let Some(max) = self.max {
            if max.w.is_finite() {
                size.w = size.w.min(max.w);
            }
            if max.h.is_finite() {
                size.h = size.h.min(max.h);
            }
        }
        size
    }
}

/// The room the window's own controls take over a full-size content, in logical px: the buttons
/// at the leading edge, the title bar's height. Nothing where the window has no such controls.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Inset {
    /// Width reserved for controls at the leading edge, in logical px.
    pub leading: f32,
    /// Width reserved for controls at the trailing edge, in logical px.
    pub trailing: f32,
    /// Height of the title bar area, in logical px.
    pub height: f32,
}

/// What the window is, as the system says, for the scene to show and tell the app.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WindowInfo {
    /// Whether the window is in fullscreen mode.
    pub fullscreen: bool,
    /// Whether the window is zoomed or maximized. Never on macOS for a window without a frame.
    pub zoomed: bool,
    /// Whether the window is minimized.
    pub minimised: bool,
    /// The window has the keys: it is the one the person types in, of the application that is in
    /// front. False too where no system says (a scene drawn without a window).
    pub focused: bool,
    /// Title bar control insets for full-size content windows.
    pub inset: Inset,
    /// On a phone: the room the status bar, the cutout, the rounded corners and the gesture bar
    /// take at the window's edges, logical px. Nothing on a desktop.
    pub safe_area: crate::insets::Insets,
    /// On a phone: the height of the soft keyboard over the window's bottom, logical px; 0 when
    /// it is not shown.
    pub keyboard: f32,
    /// The content's logical size.
    pub size: Size,
    /// The window's top left corner, in logical px from the top left of the display it is on;
    /// `None` where the system does not say (Wayland).
    pub position: Option<Point>,
    /// The name of the display it is on.
    pub display: Option<String>,
}

/// A part of the window that is a material, in logical px from its top left.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MaterialRegion {
    /// Region bounds in logical px from the window's top left.
    pub rect: Rect,
    /// Translucent surface material drawn behind the region.
    pub material: Material,
}

/// The inset a full-size title bar takes when the system does not say: the three buttons of
/// macOS with the room around them, in a title bar of its height.
pub const DEFAULT_INSET: Inset = Inset {
    leading: 78.0,
    trailing: 0.0,
    height: 28.0,
};

// ---- Where a window was left ----

/// A display, as the window library names it: its name, where its top left is in physical px,
/// its size in physical px and its scale.
#[derive(Clone, Debug, PartialEq)]
pub struct Display {
    /// Display name reported by the system.
    pub name: String,
    /// Top-left corner of the display in physical px.
    pub origin: (i32, i32),
    /// Display dimensions in physical px.
    pub size: (u32, u32),
    /// Scale factor from logical px to physical px.
    pub scale: f64,
}

/// Where a window was left, relative to its display so that it survives a change of the
/// displays' arrangement.
#[derive(Clone, Debug, PartialEq)]
pub struct Saved {
    /// Identifier of the saved window.
    pub name: String,
    /// Name of the display the window was last on.
    pub display: String,
    /// The outer top left x from the display's top left, in logical px.
    pub x: f32,
    /// The outer top left y from the display's top left, in logical px.
    pub y: f32,
    /// The content's logical width.
    pub w: f32,
    /// The content's logical height.
    pub h: f32,
    /// Whether the window was zoomed or maximized.
    pub zoomed: bool,
}

/// Where a saved window goes now: the physical position of its outer top left and the logical
/// size of its content.
#[derive(Clone, Debug, PartialEq)]
pub struct Placement {
    /// Outer top-left position in physical px.
    pub position: (i32, i32),
    /// Content size in logical px.
    pub size: (f32, f32),
    /// Whether to restore the window zoomed or maximized.
    pub zoomed: bool,
    /// The scale of the display `position` is on.
    pub(crate) scale: f64,
}

#[cfg(not(target_family = "wasm"))]
impl Placement {
    /// The top left of the window's frame, for the window library. With `points` it is in the
    /// logical units of the display the window goes to: macOS places windows in one space of
    /// points over all displays, and a physical position would be divided by the scale of the
    /// display the window is on now, which may be another. Other systems place in physical px.
    pub(crate) fn corner(&self, points: bool) -> winit::dpi::Position {
        let (x, y) = self.position;
        if points {
            winit::dpi::LogicalPosition::new(f64::from(x) / self.scale, f64::from(y) / self.scale)
                .into()
        } else {
            winit::dpi::PhysicalPosition::new(x, y).into()
        }
    }
}

/// What is kept of an open window for the next time it opens: the frame it had while it was an
/// ordinary window, and not the one of full screen or of a zoom, which is as large as the screen.
#[derive(Debug, Default)]
pub(crate) struct Kept {
    /// The frame it has now, while it is ordinary, and since when.
    now: Option<(WindowInfo, Instant)>,
    /// The ordinary frame it had before it was zoomed or in full screen.
    before: Option<WindowInfo>,
    /// Its content's size and whether it was zoomed, as last seen out of full screen.
    size: Option<Size>,
    zoomed: bool,
}

/// How long a frame stands to be one the person gave the window. The system moves a window to
/// its zoomed frame in steps, and says that it is zoomed only after the last.
const STANDS: Duration = Duration::from_millis(300);

impl Kept {
    /// The window is `info` at the time `at`.
    pub(crate) fn see(&mut self, info: &WindowInfo, at: Instant) {
        // A minimised window has no frame of its own on some systems.
        if info.minimised {
            return;
        }
        let same = self.now.as_ref().is_some_and(|(now, _)| {
            (now.position, now.size) == (info.position, info.size) && now.display == info.display
        });
        let ordinary = !info.fullscreen && !info.zoomed;
        if !(ordinary && same)
            && let Some((now, since)) = self.now.take()
            && (self.before.is_none() || at.saturating_duration_since(since) >= STANDS)
        {
            self.before = Some(now);
        }
        if info.fullscreen {
            return;
        }
        (self.size, self.zoomed) = (Some(info.size), info.zoomed);
        if ordinary && !same {
            self.now = Some((info.clone(), at));
        } else if !ordinary && self.before.is_none() {
            // It was never seen as an ordinary window.
            self.before = Some(info.clone());
        }
    }

    /// The size of its content, as last seen out of full screen.
    pub(crate) fn size(&self) -> Option<Size> {
        self.size
    }

    /// The place to save for the window under `name`; `None` when the system did not say where
    /// it was.
    pub(crate) fn saved(&self, name: &str) -> Option<Saved> {
        let frame = match &self.now {
            Some((now, _)) => now,
            None => self.before.as_ref()?,
        };
        let at = frame.position?;
        Some(Saved {
            name: name.to_string(),
            display: frame.display.clone().unwrap_or_default(),
            x: at.x,
            y: at.y,
            w: frame.size.w,
            h: frame.size.h,
            zoomed: self.zoomed,
        })
    }
}

/// How much of a window must be on its display for it to be found there: its top left corner
/// is held this far inside, in logical px.
const REACH: f64 = 64.0;

/// Where `saved` goes on `displays`: on the display it was left on when that is still there, else
/// on the first; its top left kept inside the display so that it can be reached. `None` when
/// there are no displays.
pub fn place_saved(saved: &Saved, displays: &[Display]) -> Option<Placement> {
    let display = displays
        .iter()
        .find(|d| d.name == saved.display)
        .or_else(|| displays.first())?;
    let scale = if display.scale.is_finite() && display.scale > 0.0 {
        display.scale.max(0.1)
    } else {
        1.0
    };
    let (width, height) = (
        f64::from(display.size.0) / scale,
        f64::from(display.size.1) / scale,
    );
    // The size is kept inside the display too: a window saved on a larger one must not be larger
    // than this.
    let clamp_dim = |v: f32, limit: f64| -> f32 {
        let v = f64::from(v);
        if v.is_finite() && v > 0.0 {
            v.min(limit).max(1.0) as f32
        } else {
            1.0
        }
    };
    let clamp_pos = |v: f32, limit: f64| -> f64 {
        let v = f64::from(v);
        let max = (limit - REACH).max(0.0);
        if v.is_finite() {
            v.clamp(0.0, max)
        } else {
            0.0
        }
    };
    let offset = |logical: f64| -> i32 {
        let px = (logical * scale).round();
        if px.is_finite() {
            px.clamp(f64::from(i32::MIN), f64::from(i32::MAX)) as i32
        } else {
            0
        }
    };
    let w = clamp_dim(saved.w, width);
    let h = clamp_dim(saved.h, height);
    let x = clamp_pos(saved.x, width);
    let y = clamp_pos(saved.y, height);
    Some(Placement {
        position: (
            display.origin.0.saturating_add(offset(x)),
            display.origin.1.saturating_add(offset(y)),
        ),
        size: (w, h),
        zoomed: saved.zoomed,
        scale,
    })
}

fn clean_field(s: &str) -> String {
    s.replace(['\t', '\n', '\r'], " ")
}

/// The tab separated lines of `saved` for a file.
pub fn encode(saved: &[Saved]) -> String {
    saved
        .iter()
        .map(|s| {
            format!(
                "{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
                clean_field(&s.name),
                clean_field(&s.display),
                s.x,
                s.y,
                s.w,
                s.h,
                u8::from(s.zoomed)
            )
        })
        .collect()
}

/// What `encode` wrote; a line that is not well formed is left out.
pub fn decode(text: &str) -> Vec<Saved> {
    text.lines()
        .filter_map(|line| {
            let mut f = line.split('\t');
            let name = f.next()?.to_string();
            let display = f.next()?.to_string();
            let mut num = || f.next()?.parse::<f32>().ok().filter(|v| v.is_finite());
            let (x, y, w, h) = (num()?, num()?, num()?, num()?);
            let zoomed = f.next()? == "1";
            (!name.is_empty() && w > 0.0 && h > 0.0).then_some(Saved {
                name,
                display,
                x,
                y,
                w,
                h,
                zoomed,
            })
        })
        .collect()
}

fn is_valid_app_name(app: &str) -> bool {
    if app.is_empty()
        || app == "."
        || app == ".."
        || app
            .chars()
            .any(|c| matches!(c, '/' | '\\' | '\0') || c.is_control())
    {
        return false;
    }
    let mut components = Path::new(app).components();
    matches!(
        (components.next(), components.next()),
        (Some(Component::Normal(_)), None)
    )
}

/// The folder the application named `app` keeps its own files in, which may not be there yet:
/// under Application Support (macOS) or `$XDG_STATE_HOME` (elsewhere).
/// `None` when the system names no such place or `app` cannot be the name of a folder.
pub fn app_folder(app: &str) -> Option<PathBuf> {
    if !is_valid_app_name(app) {
        return None;
    }
    #[cfg(target_os = "macos")]
    let base = std::env::var_os("HOME").map(|h| Path::new(&h).join("Library/Application Support"));
    #[cfg(not(target_os = "macos"))]
    let base = std::env::var_os("XDG_STATE_HOME")
        .filter(|d| !d.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| Path::new(&h).join(".local/state")));
    base.map(|b| b.join(app))
}

/// Where the saved places of the application's windows are kept.
pub fn store_path(app: &str) -> Option<PathBuf> {
    Some(app_folder(app)?.join("windows.tsv"))
}

/// The saved place of the window `name`, from the file at `path`.
pub fn load(path: &Path, name: &str) -> Option<Saved> {
    let name = clean_field(name);
    decode(&std::fs::read_to_string(path).ok()?)
        .into_iter()
        .find(|s| s.name == name)
}

/// Saves `saved` in the file at `path`, replacing what the window of its name had.
pub fn store(path: &Path, mut saved: Saved) -> Result<(), String> {
    saved.name = clean_field(&saved.name);
    saved.display = clean_field(&saved.display);
    let mut all = std::fs::read_to_string(path)
        .map(|t| decode(&t))
        .unwrap_or_default();
    all.retain(|s| s.name != saved.name);
    all.push(saved);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("cannot make {}: {e}", dir.display()))?;
    }
    // Written beside and put in its place whole: a write that is cut off must not lose the places
    // of the other windows.
    let beside = path.with_extension(format!("{}.tmp", std::process::id()));
    std::fs::write(&beside, encode(&all))
        .and_then(|()| std::fs::rename(&beside, path))
        .map_err(|e| {
            std::fs::remove_file(&beside).ok();
            format!("cannot write {}: {e}", path.display())
        })
}

#[cfg(test)]
mod tests {
    use winit::dpi::{LogicalPosition, PhysicalPosition, Position};

    use super::*;

    fn display(name: &str, x: i32, w: u32, h: u32, scale: f64) -> Display {
        Display {
            name: name.into(),
            origin: (x, 0),
            size: (w, h),
            scale,
        }
    }

    fn saved(display: &str, x: f32, y: f32) -> Saved {
        Saved {
            name: "main".into(),
            display: display.into(),
            x,
            y,
            w: 900.0,
            h: 600.0,
            zoomed: false,
        }
    }

    #[test]
    fn a_saved_window_goes_back_to_its_display() {
        let displays = [
            display("Built-in", 0, 2880, 1800, 2.0),
            display("External", 2880, 3840, 2160, 2.0),
        ];
        let p = place_saved(&saved("External", 100.0, 50.0), &displays).unwrap();
        // 100 logical px on a display of scale 2, from the display's own left.
        assert_eq!(p.position, (2880 + 200, 100));
        assert_eq!(p.size, (900.0, 600.0));
    }

    #[test]
    fn a_saved_window_is_placed_in_the_points_of_its_own_display() {
        // A display of scale 2, 1512 points wide, and one of scale 1 to its right.
        let displays = [
            display("Built-in", 0, 3024, 1964, 2.0),
            display("External", 1512, 1920, 1080, 1.0),
        ];
        let p = place_saved(&saved("External", 100.0, 50.0), &displays).unwrap();
        assert_eq!(
            p.corner(true),
            Position::from(LogicalPosition::new(1612.0, 50.0))
        );
        assert_eq!(
            p.corner(false),
            Position::from(PhysicalPosition::new(1612, 50))
        );
        // On the display of scale 2 the points are half the physical px.
        let p = place_saved(&saved("Built-in", 100.0, 50.0), &displays).unwrap();
        assert_eq!(
            p.corner(true),
            Position::from(LogicalPosition::new(100.0, 50.0))
        );
        assert_eq!(
            p.corner(false),
            Position::from(PhysicalPosition::new(200, 100))
        );
    }

    fn window(x: f32, w: f32) -> WindowInfo {
        WindowInfo {
            size: Size::new(w, 600.0),
            position: Some(Point::new(x, 50.0)),
            display: Some("A".into()),
            ..WindowInfo::default()
        }
    }

    #[test]
    fn a_window_closed_in_full_screen_or_zoomed_is_saved_with_its_ordinary_frame() {
        let start = Instant::now();
        let at = |ms: u64| start + Duration::from_millis(ms);
        let full = WindowInfo {
            fullscreen: true,
            ..window(0.0, 1920.0)
        };
        let zoomed = WindowInfo {
            zoomed: true,
            ..window(0.0, 1900.0)
        };

        let mut kept = Kept::default();
        kept.see(&window(100.0, 900.0), at(0));
        kept.see(&full, at(5000));
        let saved = kept.saved("main").unwrap();
        assert_eq!((saved.x, saved.w, saved.zoomed), (100.0, 900.0, false));
        assert_eq!(kept.size(), Some(Size::new(900.0, 600.0)));

        // Out of full screen and moved: the new frame counts, also right after.
        kept.see(&window(300.0, 800.0), at(6000));
        let saved = kept.saved("main").unwrap();
        assert_eq!((saved.x, saved.w), (300.0, 800.0));

        // Zoomed in steps, which are not frames of its own; then in full screen from there.
        kept.see(&window(200.0, 1200.0), at(9000));
        kept.see(&window(100.0, 1600.0), at(9016));
        kept.see(&zoomed, at(9032));
        kept.see(&full, at(12_000));
        let saved = kept.saved("main").unwrap();
        assert_eq!((saved.x, saved.w, saved.zoomed), (300.0, 800.0, true));
    }

    #[test]
    fn a_window_that_opens_zoomed_or_is_minimised_keeps_its_frame() {
        let start = Instant::now();
        let mut kept = Kept::default();
        assert_eq!(kept.saved("main"), None);
        kept.see(&window(100.0, 900.0), start);
        let zoomed = WindowInfo {
            zoomed: true,
            ..window(0.0, 1900.0)
        };
        kept.see(&zoomed, start);
        let away = WindowInfo {
            minimised: true,
            ..window(-32_000.0, 0.0)
        };
        kept.see(&away, start + Duration::from_secs(1));
        let saved = kept.saved("main").unwrap();
        assert_eq!((saved.x, saved.w, saved.zoomed), (100.0, 900.0, true));
    }

    #[test]
    #[cfg(unix)]
    fn the_places_are_replaced_whole() {
        use std::io::Read;
        let dir = std::env::temp_dir().join(format!("weft-chrome-whole-{}", std::process::id()));
        let path = dir.join("windows.tsv");
        store(&path, saved("A", 10.0, 20.0)).unwrap();
        let old = std::fs::read_to_string(&path).unwrap();
        // Who reads the file while it is saved again gets all of the one before.
        let mut reader = std::fs::File::open(&path).unwrap();
        store(&path, saved("A", 55.0, 66.0)).unwrap();
        let mut seen = String::new();
        reader.read_to_string(&mut seen).unwrap();
        assert_eq!(seen, old);
        assert_eq!(load(&path, "main").unwrap().x, 55.0);
        // Nothing is left beside it.
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn a_window_whose_display_is_gone_goes_to_the_first_and_is_kept_reachable() {
        let displays = [display("Built-in", 0, 1440, 900, 1.0)];
        // It was far to the right of a large display.
        let p = place_saved(&saved("External", 3000.0, 2000.0), &displays).unwrap();
        assert_eq!(p.position, (1440 - 64, 900 - 64));
        // And it is not larger than the display it is now on.
        let mut big = saved("External", 0.0, 0.0);
        big.w = 4000.0;
        big.h = 3000.0;
        assert_eq!(place_saved(&big, &displays).unwrap().size, (1440.0, 900.0));
        assert_eq!(place_saved(&big, &[]), None);
    }

    #[test]
    fn a_window_saved_above_or_left_of_its_display_is_brought_in() {
        let displays = [display("A", 0, 1000, 800, 1.0)];
        let p = place_saved(&saved("A", -300.0, -50.0), &displays).unwrap();
        assert_eq!(p.position, (0, 0));
    }

    #[test]
    fn places_are_written_and_read_back_by_name() {
        let dir = std::env::temp_dir().join(format!("weft-chrome-{}", std::process::id()));
        let path = dir.join("app/windows.tsv");
        let a = saved("A", 10.5, 20.0);
        let mut b = saved("B", 1.0, 2.0);
        b.name = "settings".into();
        b.zoomed = true;
        store(&path, a.clone()).unwrap();
        store(&path, b.clone()).unwrap();
        assert_eq!(load(&path, "main"), Some(a));
        assert_eq!(load(&path, "settings"), Some(b));
        assert_eq!(load(&path, "other"), None);
        // Saving again replaces.
        let mut moved = saved("A", 99.0, 20.0);
        moved.w = 500.0;
        store(&path, moved.clone()).unwrap();
        assert_eq!(load(&path, "main"), Some(moved));
        assert_eq!(decode(&std::fs::read_to_string(&path).unwrap()).len(), 2);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn a_line_that_is_not_well_formed_is_left_out() {
        let text = "main\tA\t1\t2\t3\t4\t0\nbroken\tA\tx\t2\t3\t4\t0\nshort\tA\t1\nzero\tA\t1\t2\t0\t4\t0\n";
        let got = decode(text);
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].name, "main");
    }

    #[test]
    fn limits_hold_a_size_to_the_shape_then_to_the_least_and_the_most() {
        let limits = Limits {
            min: Some(Size::new(400.0, 300.0)),
            max: Some(Size::new(1200.0, 800.0)),
            aspect: Some(2.0),
        };
        // Width 1000, so height 500.
        assert_eq!(
            limits.fit(Size::new(1000.0, 900.0)),
            Size::new(1000.0, 500.0)
        );
        // Too small: the least wins over the shape.
        assert_eq!(limits.fit(Size::new(100.0, 100.0)), Size::new(400.0, 300.0));
        // Too large.
        assert_eq!(
            limits.fit(Size::new(5000.0, 5000.0)),
            Size::new(1200.0, 800.0)
        );
        assert_eq!(
            Limits::default().fit(Size::new(7.0, 9.0)),
            Size::new(7.0, 9.0)
        );
    }

    #[test]
    fn store_path_rejects_traversal_and_control_chars_and_keeps_valid_names() {
        for bad in [
            "",
            ".",
            "..",
            "../evil",
            "../../evil",
            "a/b",
            "a\\b",
            "..\\evil",
            "/tmp/pwn",
            "\\tmp\\pwn",
            "weft\0evil",
            "weft\nevil",
            "weft\revil",
            "weft\tevil",
            "weft\x7f",
        ] {
            assert_eq!(store_path(bad), None, "expected None for {bad:?}");
        }
        for good in ["weft", "My App", "com.example.weft"] {
            assert!(is_valid_app_name(good), "expected valid for {good:?}");
            if let Some(path) = store_path(good) {
                assert!(
                    path.ends_with(Path::new(good).join("windows.tsv")),
                    "unexpected path {path:?} for {good:?}"
                );
            }
        }
    }

    #[test]
    fn place_saved_handles_origin_overflow_and_non_finite_inputs() {
        let overflow_display = [Display {
            name: "Edge".into(),
            origin: (i32::MAX, i32::MAX),
            size: (1920, 1080),
            scale: 2.0,
        }];
        let p = place_saved(&saved("Edge", 200.0, 100.0), &overflow_display).unwrap();
        assert_eq!(p.position, (i32::MAX, i32::MAX));
        assert!(p.size.0.is_finite() && p.size.1.is_finite());

        // Huge display where (x * scale).round() exceeds i32::MAX.
        let huge_display = [Display {
            name: "Huge".into(),
            origin: (100, -100),
            size: (u32::MAX, u32::MAX),
            scale: 1.0,
        }];
        let far = saved("Huge", 3_000_000_000.0, 3_000_000_000.0);
        let p = place_saved(&far, &huge_display).unwrap();
        assert_eq!(p.position, (i32::MAX, i32::MAX - 100));

        // Non-finite / non-positive display scale falls back to 1.0 (no 0.0 * inf = NaN).
        for bad_scale in [f64::INFINITY, f64::NEG_INFINITY, f64::NAN, 0.0, -2.0] {
            let d = [display("BadScale", 10, 1000, 800, bad_scale)];
            let p = place_saved(&saved("BadScale", 50.0, 40.0), &d).unwrap();
            assert_eq!(p.position, (60, 40));
            assert_eq!(p.size, (900.0, 600.0));
        }

        // Non-finite or non-positive saved geometry never panics or yields NaN.
        let d = [display("A", 10, 1000, 800, 2.0)];
        let bad_saved = Saved {
            name: "main".into(),
            display: "A".into(),
            x: f32::NAN,
            y: f32::INFINITY,
            w: f32::NAN,
            h: -10.0,
            zoomed: false,
        };
        let p = place_saved(&bad_saved, &d).unwrap();
        assert_eq!(p.position, (10, 0));
        assert_eq!(p.size, (1.0, 1.0));
    }

    #[test]
    fn limits_fit_ignores_non_finite_aspect_and_bounds() {
        let inf_aspect = Limits {
            min: None,
            max: None,
            aspect: Some(f32::INFINITY),
        };
        assert_eq!(
            inf_aspect.fit(Size::new(1000.0, 600.0)),
            Size::new(1000.0, 600.0)
        );
        let nan_aspect = Limits {
            min: None,
            max: None,
            aspect: Some(f32::NAN),
        };
        assert_eq!(
            nan_aspect.fit(Size::new(1000.0, 600.0)),
            Size::new(1000.0, 600.0)
        );
        let overflow_aspect = Limits {
            min: None,
            max: None,
            aspect: Some(f32::MIN_POSITIVE),
        };
        let fitted = overflow_aspect.fit(Size::new(f32::MAX, 600.0));
        assert!(fitted.w.is_finite() && fitted.h.is_finite());

        let non_finite_bounds = Limits {
            min: Some(Size::new(f32::INFINITY, f32::NAN)),
            max: Some(Size::new(f32::NEG_INFINITY, f32::NAN)),
            aspect: Some(2.0),
        };
        assert_eq!(
            non_finite_bounds.fit(Size::new(800.0, 600.0)),
            Size::new(800.0, 400.0)
        );

        let finite_bounds = Limits {
            min: Some(Size::new(400.0, 300.0)),
            max: Some(Size::new(1200.0, 800.0)),
            aspect: Some(2.0),
        };
        let from_nan = finite_bounds.fit(Size::new(f32::NAN, f32::INFINITY));
        assert_eq!(from_nan, Size::new(400.0, 300.0));
    }

    #[test]
    fn store_and_load_normalize_control_whitespace_without_duplicating_rows() {
        let dir = std::env::temp_dir().join(format!("weft-chrome-clean-{}", std::process::id()));
        let path = dir.join("app/windows.tsv");
        let mut first = saved("disp\t1\nline", 10.0, 20.0);
        first.name = "a\tb\nc\rd".into();
        store(&path, first).unwrap();

        let mut second = saved("disp\t1\nline", 55.0, 66.0);
        second.name = "a\tb\nc\rd".into();
        second.w = 700.0;
        store(&path, second).unwrap();

        let rows = decode(&std::fs::read_to_string(&path).unwrap());
        assert_eq!(rows.len(), 1);
        let loaded = load(&path, "a\tb\nc\rd").unwrap();
        assert_eq!(loaded.name, "a b c d");
        assert_eq!(loaded.display, "disp 1 line");
        assert_eq!((loaded.x, loaded.y, loaded.w), (55.0, 66.0, 700.0));
        std::fs::remove_dir_all(dir).ok();
    }
}
