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
//!   for `Material::Glass` on macOS 26+), Windows 11 renders whole-window Mica/Acrylic/Mica Alt
//!   via DWM; elsewhere the scene fills the region with a colour.
//! - `Limits` are the least and most size, and a shape to keep. They may change while the window
//!   runs.
//! - A window with a name is saved where it was left, on which display, and put back there when
//!   it opens, if that display is still there.

use std::path::{Path, PathBuf};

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
    /// Liquid Glass (`NSGlassEffectView` on macOS 26+, falling back to `Popover` on older macOS
    /// and Mica Alt on Windows 11).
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
        let mut size = size;
        if let Some(aspect) = self.aspect.filter(|a| *a > 0.0) {
            size.h = size.w / aspect;
        }
        if let Some(min) = self.min {
            size.w = size.w.max(min.w);
            size.h = size.h.max(min.h);
        }
        if let Some(max) = self.max {
            size.w = size.w.min(max.w);
            size.h = size.h.min(max.h);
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
    /// Whether the window is zoomed or maximized.
    pub zoomed: bool,
    /// Whether the window is minimized.
    pub minimised: bool,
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
    let scale = display.scale.max(0.1);
    let (width, height) = (
        f64::from(display.size.0) / scale,
        f64::from(display.size.1) / scale,
    );
    // The size is kept inside the display too: a window saved on a larger one must not be larger
    // than this.
    let w = f64::from(saved.w).min(width).max(1.0);
    let h = f64::from(saved.h).min(height).max(1.0);
    let x = f64::from(saved.x).clamp(0.0, (width - REACH).max(0.0));
    let y = f64::from(saved.y).clamp(0.0, (height - REACH).max(0.0));
    Some(Placement {
        position: (
            display.origin.0 + (x * scale).round() as i32,
            display.origin.1 + (y * scale).round() as i32,
        ),
        size: (w as f32, h as f32),
        zoomed: saved.zoomed,
    })
}

/// The tab separated lines of `saved` for a file.
pub fn encode(saved: &[Saved]) -> String {
    let clean = |s: &str| s.replace(['\t', '\n', '\r'], " ");
    saved
        .iter()
        .map(|s| {
            format!(
                "{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
                clean(&s.name),
                clean(&s.display),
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

/// Where the saved places of the application's windows are kept.
pub fn store_path(app: &str) -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    let base = std::env::var_os("HOME").map(|h| Path::new(&h).join("Library/Application Support"));
    #[cfg(target_os = "windows")]
    let base = std::env::var_os("APPDATA").map(PathBuf::from);
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let base = std::env::var_os("XDG_STATE_HOME")
        .filter(|d| !d.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| Path::new(&h).join(".local/state")));
    base.map(|b| b.join(app).join("windows.tsv"))
}

/// The saved place of the window `name`, from the file at `path`.
pub fn load(path: &Path, name: &str) -> Option<Saved> {
    decode(&std::fs::read_to_string(path).ok()?)
        .into_iter()
        .find(|s| s.name == name)
}

/// Saves `saved` in the file at `path`, replacing what the window of its name had.
pub fn store(path: &Path, saved: Saved) -> Result<(), String> {
    let mut all = std::fs::read_to_string(path)
        .map(|t| decode(&t))
        .unwrap_or_default();
    all.retain(|s| s.name != saved.name);
    all.push(saved);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("cannot make {}: {e}", dir.display()))?;
    }
    std::fs::write(path, encode(&all)).map_err(|e| format!("cannot write {}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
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
}
