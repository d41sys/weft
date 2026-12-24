//! The inspector of elements: while it is on, the element under the pointer is outlined and a
//! panel says what it is, how it is laid out and which line of the source made it. A press copies
//! that line instead of doing what the element does.

use weft_base::{Color, Edges, Point, Radii, Rect};
use weft_gfx::{BorderKind, Cmd, DisplayList, Paint};

use super::RuntimeCore;
use crate::el::{KeyEvent, Props, RawEl, Role, col};
use crate::keep::NodeId;
use crate::overlay::overlay;
use crate::place::{Cross, Placement, Side};
use crate::rich::{rich, span};

const KEY: &str = "weft-inspector";
const WIDTH: f32 = 380.0;
/// The outline's blue: an app's accent can be the colour of what it is around.
const OUTLINE: Color = Color::new(0.18, 0.49, 0.96, 1.0);
/// How many of the elements around the one that is inspected the panel names.
const AROUND: usize = 6;

#[derive(Default)]
pub(super) struct Inspect {
    /// The deepest element under the pointer.
    under: Option<NodeId>,
    /// How many elements up from it the one that is shown is (Arrow Up and Down).
    up: usize,
    /// The place that was copied, until another element is shown.
    copied: Option<String>,
}

impl RuntimeCore {
    /// Turns the inspector of elements on or off. While it is on, the element under the pointer
    /// is outlined, a panel says its role, key, size, padding and the line of the source that made it,
    /// Arrow Up and Down go to the element around it and back, a press copies the line, and Escape
    /// turns it off. In a debug build Command Alt I (Ctrl Alt I off macOS) turns it on and off.
    /// A release build has no lines of the source to show.
    pub fn set_inspecting(&mut self, on: bool) {
        if on == self.inspect.is_some() {
            return;
        }
        self.inspect = on.then(Inspect::default);
        self.tip_hide();
        if let Some(p) = self.pointer {
            self.inspect_at(p);
        }
        self.view_asked();
    }

    /// Whether the inspector of elements is on.
    pub fn inspecting(&self) -> bool {
        self.inspect.is_some()
    }

    /// The pointer is at `p`.
    pub(super) fn inspect_at(&mut self, p: Point) {
        if self.inspect.is_none() {
            return;
        }
        let under = self.path_through(p).last().map(|&i| self.nodes[i].id);
        if let Some(inspect) = &mut self.inspect
            && inspect.under != under
        {
            *inspect = Inspect {
                under,
                ..Inspect::default()
            };
            self.view_asked();
        }
    }

    /// A key while the inspector is on, or the chord that turns it on. True when it was for it.
    pub(super) fn inspect_key(&mut self, ev: &KeyEvent) -> bool {
        let command = if cfg!(target_vendor = "apple") {
            ev.mods.cmd
        } else {
            ev.mods.ctrl
        };
        if cfg!(debug_assertions) && command && ev.mods.alt && ev.key.eq_ignore_ascii_case("i") {
            self.set_inspecting(self.inspect.is_none());
            return true;
        }
        let deepest = self.inspected_path().len().saturating_sub(1);
        let Some(inspect) = &mut self.inspect else {
            return false;
        };
        let up = inspect.up.min(deepest);
        match ev.key.as_str() {
            "Escape" => {
                self.set_inspecting(false);
                return true;
            }
            "ArrowUp" => inspect.up = (up + 1).min(deepest),
            "ArrowDown" => inspect.up = up.saturating_sub(1),
            _ => return false,
        }
        inspect.copied = None;
        self.view_asked();
        true
    }

    /// A press at `p` while the inspector is on: copies the line of the element. False when the
    /// inspector is off, and the press is for what is under it.
    pub(super) fn inspect_press(&mut self, p: Point) -> bool {
        if self.inspect.is_none() {
            return false;
        }
        self.inspect_at(p);
        let place = self
            .inspected()
            .and_then(|i| app_line(&self.nodes[i].props));
        if let Some(place) = place {
            self.copy(place.clone());
            if let Some(inspect) = &mut self.inspect {
                inspect.copied = Some(place);
            }
            self.view_asked();
        }
        true
    }

    /// The nodes from the root to the deepest one under the pointer.
    fn inspected_path(&self) -> Vec<usize> {
        let mut path = Vec::new();
        let mut at = self
            .inspect
            .as_ref()
            .and_then(|s| s.under)
            .and_then(|id| self.index_of(id));
        while let Some(i) = at {
            path.push(i);
            at = self.nodes[i].parent;
        }
        path.reverse();
        path
    }

    fn inspected(&self) -> Option<usize> {
        let up = self.inspect.as_ref()?.up;
        let path = self.inspected_path();
        path.get(path.len().checked_sub(1)?.saturating_sub(up))
            .copied()
    }

    /// The panel about the element that is inspected.
    pub(super) fn inspect_el(&self) -> Option<RawEl> {
        let inspect = self.inspect.as_ref()?;
        let th = &self.theme;
        let line = |words: String, strong: bool| {
            rich::<()>([span(words).mono()])
                .font_size(th.text.xs.size)
                .color(if strong {
                    th.colors.page
                } else {
                    th.colors.page.mul_alpha(0.7)
                })
        };
        let mut lines = col::<()>().gap(4.0);
        let path = self.inspected_path();
        match self.inspected() {
            None => lines = lines.child(line("Point at an element".into(), true)),
            Some(i) => {
                let n = &self.nodes[i];
                let (w, h) = (n.rect.w, n.rect.h);
                lines = lines
                    .child(line(format!("{}  {w:.0} × {h:.0}", name(&n.props)), true))
                    .child(line(layout(&n.props, n.padding), false));
                for (file, at) in n.props.site.lines() {
                    lines = lines.child(line(format!("{}:{at}", short(file)), true));
                }
                if let Some(copied) = &inspect.copied {
                    lines = lines.child(line(format!("Copied {copied}"), false));
                }
                let around = path.iter().rev().skip_while(|&&j| j != i).skip(1);
                for &j in around.take(AROUND) {
                    let p = &self.nodes[j].props;
                    let at = app_line(p).unwrap_or_default();
                    let at = short(&at);
                    lines = lines.child(line(format!("in {}  {at}", name(p)), false));
                }
            }
        }
        // The panel is in the corner the pointer is not in.
        let (w, h) = self.size;
        let left = self.pointer.is_some_and(|p| p.x > w / 2.0);
        let corner = Rect::new(if left { 0.0 } else { w }, h, 0.0, 0.0);
        let cross = if left { Cross::Start } else { Cross::End };
        Some(
            overlay::<()>()
                .key(KEY)
                .passive()
                .role(Role::Group)
                .label("Inspector")
                .anchor_rect(corner)
                .placement(Placement::default().side(Side::Top).cross(cross))
                .w(WIDTH.min(w))
                .pad(th.spacing.s3)
                .fill(th.colors.text_strong)
                .radius(th.radii.medium)
                .shadow(th.shadows.mid)
                .child(lines)
                .into_raw(),
        )
    }

    /// The outline of the element that is inspected, over everything: its box, and its padding.
    pub(super) fn inspect_paint(&self, list: &mut DisplayList) {
        let Some(i) = self.inspected() else { return };
        let n = &self.nodes[i];
        let rect = self.on_screen(i);
        let color = OUTLINE;
        let scale = if n.rect.w > 0.0 {
            rect.w / n.rect.w
        } else {
            1.0
        };
        // The padding is what is tinted: a border as wide as it is on each side.
        let [top, right, bottom, left] = n.padding.map(|v| v * scale);
        list.cmds.extend([
            Cmd::Rect {
                rect,
                radii: Radii::default(),
                paint: Paint::Solid(color.mul_alpha(0.12)),
            },
            Cmd::Border {
                rect,
                radii: Radii::default(),
                widths: Edges::new(top, right, bottom, left),
                colors: Edges::all(color.mul_alpha(0.25)),
                kind: BorderKind::Solid,
            },
            Cmd::Border {
                rect,
                radii: Radii::default(),
                widths: Edges::all(1.0),
                colors: Edges::all(color),
                kind: BorderKind::Solid,
            },
        ]);
    }
}

/// `button #save`: the role and the key.
fn name(p: &Props) -> String {
    let role = match (p.role, p.icon.is_some()) {
        (Some(role), _) => role.as_str(),
        (None, true) => "icon",
        (None, false) => "box",
    };
    match &p.key {
        Some(key) => format!("{role} #{}", key.as_str()),
        None => role.to_string(),
    }
}

/// What the layout made of it: the padding (top, right, bottom, left) and
/// the gap.
fn layout(p: &Props, padding: [f32; 4]) -> String {
    let [top, right, bottom, left] = padding;
    let mut out = format!("padding {top} {right} {bottom} {left}  gap {}", p.gap);
    if p.grow > 0.0 {
        out.push_str(&format!("  grow {}", p.grow));
    }
    out
}

/// The line of the app the element comes from: the innermost of its lines that is not in the
/// toolkit's own crates, else the line that made it.
fn app_line(p: &Props) -> Option<String> {
    let lines = || p.site.lines();
    lines()
        .find(|(file, _)| !of_toolkit(file))
        .or_else(|| lines().next())
        .map(|(file, line)| format!("{file}:{line}"))
}

/// The path of `file` in the toolkit when it is one of its own (`kit/src/button.rs`), else all
/// of it.
fn short(file: &str) -> &str {
    in_toolkit(file).unwrap_or(file)
}

/// Whether `file` is in one of the crates an app builds its elements with.
fn of_toolkit(file: &str) -> bool {
    in_toolkit(file).is_some()
}

fn in_toolkit(file: &str) -> Option<&str> {
    // A path is from the root of the workspace, or whole when the crate was built from another.
    let core = env!("CARGO_MANIFEST_DIR");
    let whole = core.strip_suffix("core").unwrap_or(core);
    let path = file.strip_prefix(whole).unwrap_or(file);
    let mut folders = path.split(['/', '\\']);
    let krate = folders.next()?;
    (["core", "kit", "md"].contains(&krate) && folders.next() == Some("src")).then_some(path)
}
