//! What the components share of the drawing: the modules as one path, the paper under them, the
//! check of an app's colours and the slot for a value that cannot be encoded.

use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::Hash;
use std::sync::LazyLock;

use weft::motion::{Motion, Transition};
use weft::{Builtin, Color, ColorExt, Cx, El, Path, Point, Rect, Role, Shader, col, icon};

use super::view::{FinderStyle, ModuleStyle};
use super::{CodeError, Matrix};

/// Entries the cache of drawn codes holds before it starts afresh.
const KEPT: usize = 64;

/// What `make` gives for `key`, kept so that a view run does not encode the same value again.
pub(crate) fn cached<K, V>(
    cache: &'static std::thread::LocalKey<RefCell<HashMap<K, V>>>,
    key: K,
    make: impl FnOnce(&K) -> V,
) -> V
where
    K: Eq + Hash,
    V: Clone,
{
    cache.with(|c| {
        if let Some(v) = c.borrow().get(&key) {
            return v.clone();
        }
        let v = make(&key);
        let mut c = c.borrow_mut();
        if c.len() >= KEPT {
            c.clear();
        }
        c.insert(key, v.clone());
        v
    })
}

/// The ink and paper a code is drawn in. A camera needs dark on light: an app's colours are
/// taken only when both are opaque, the paper is the lighter and they differ by 4.5 to 1;
/// otherwise the code is black on white, in either theme.
pub(crate) fn colors(wanted: Option<(Color, Color)>) -> (Color, Color) {
    match wanted {
        Some((ink, paper))
            if ink.a >= 1.0
                && paper.a >= 1.0
                && paper.luminance() > ink.luminance()
                && ink.contrast(paper) >= 4.5 =>
        {
            (ink, paper)
        }
        _ => (Color::BLACK, Color::WHITE),
    }
}

/// The finder patterns of a symbol with three of them, seven modules wide.
fn finders(m: &Matrix) -> [(usize, usize); 3] {
    let far = m.width().saturating_sub(7);
    [(0, 0), (far, 0), (0, far)]
}

/// A rectangle whose corners, from the top left clockwise, have the radii `r`.
fn shape(out: &mut Path, at: Rect, r: [f32; 4]) {
    let corners = [
        (at.x, at.y, 1.0, 1.0),
        (at.x + at.w, at.y, -1.0, 1.0),
        (at.x + at.w, at.y + at.h, -1.0, -1.0),
        (at.x, at.y + at.h, 1.0, -1.0),
    ];
    for (i, ((x, y, sx, sy), r)) in corners.into_iter().zip(r).enumerate() {
        let start = std::f32::consts::PI * (1.0 + 0.5 * i as f32);
        let enter = match i {
            0 => Point::new(x, y + r),
            1 => Point::new(x - r, y),
            2 => Point::new(x, y - r),
            _ => Point::new(x + r, y),
        };
        if i == 0 {
            out.move_to(enter);
        } else {
            out.line_to(enter);
        }
        if r > 0.0 {
            let centre = Point::new(x + sx * r, y + sy * r);
            out.arc(centre, r, r, start, std::f32::consts::FRAC_PI_2);
        }
    }
    out.close();
}

/// How the modules of a matrix are turned into one path, to be filled even-odd.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct Look {
    pub(crate) modules: ModuleStyle,
    /// The style of the three finders, or `None` for a code without them.
    pub(crate) finders: Option<FinderStyle>,
    /// Modules along the side of a square left clear in the middle.
    pub(crate) hole: usize,
    /// Units a row of the matrix is tall (PDF417 rows are three modules).
    pub(crate) row: usize,
}

/// The dark modules of `m` in module units.
pub(crate) fn modules(m: &Matrix, look: Look) -> Path {
    let row = look.row.max(1);
    let mut path = Path::new();
    let (lo_x, lo_y) = (
        m.width().saturating_sub(look.hole) / 2,
        m.height().saturating_sub(look.hole) / 2,
    );
    let in_finder = |x: usize, y: usize| {
        look.finders.is_some()
            && finders(m)
                .iter()
                .any(|&(fx, fy)| (fx..fx + 7).contains(&x) && (fy..fy + 7).contains(&y))
    };
    let dark = |x: usize, y: usize| {
        m.get(x, y)
            && !((lo_x..lo_x + look.hole).contains(&x) && (lo_y..lo_y + look.hole).contains(&y))
            && !in_finder(x, y)
    };
    for y in 0..m.height() {
        let top = (y * row) as f32;
        let mut x = 0;
        while x < m.width() {
            if !dark(x, y) {
                x += 1;
                continue;
            }
            match look.modules {
                ModuleStyle::Square => {
                    let start = x;
                    while x < m.width() && dark(x, y) {
                        x += 1;
                    }
                    let r = Rect::new(start as f32, top, (x - start) as f32, row as f32);
                    shape(&mut path, r, [0.0; 4]);
                }
                ModuleStyle::Dots => {
                    let cell = Rect::new(x as f32 + 0.04, top + 0.04, 0.92, 0.92);
                    shape(&mut path, cell, [0.46; 4]);
                    x += 1;
                }
                ModuleStyle::Rounded => {
                    let left = x > 0 && dark(x - 1, y);
                    let right = dark(x + 1, y);
                    let up = y > 0 && dark(x, y - 1);
                    let down = dark(x, y + 1);
                    // A corner rounds where neither of the sides that make it goes on.
                    let r = |a: bool, b: bool| if a || b { 0.0 } else { 0.5 };
                    let radii = [r(left, up), r(right, up), r(right, down), r(left, down)];
                    shape(&mut path, Rect::new(x as f32, top, 1.0, 1.0), radii);
                    x += 1;
                }
            }
        }
    }
    if let Some(style) = look.finders {
        for (fx, fy) in finders(m) {
            let at = |inset: f32| {
                Rect::new(
                    fx as f32 + inset,
                    fy as f32 + inset,
                    7.0 - 2.0 * inset,
                    7.0 - 2.0 * inset,
                )
            };
            // Outer edge, its hole one module in, and the three-module eye: even-odd.
            for (inset, round, circle) in [(0.0, 2.0, 3.5), (1.0, 1.2, 2.5), (2.0, 0.8, 1.5)] {
                let radius = match style {
                    FinderStyle::Square => 0.0,
                    FinderStyle::Rounded => round,
                    FinderStyle::Circle => circle,
                };
                shape(&mut path, at(inset), [radius; 4]);
            }
        }
    }
    path
}

/// The modules come in from the middle as `progress` falls from 1 to 0.
static REVEAL: LazyLock<Shader> = LazyLock::new(|| {
    Shader::effect(include_str!("reveal.wgsl")).expect("the reveal shader is right")
});

/// One fade of the modules outward from the middle, on the element's first appearance.
pub(crate) fn reveal<S>(el: El<S>) -> El<S> {
    el.effect(&REVEAL)
        .effect_only_away()
        .enter(Transition::new(Motion::ease(0.45)).effect(1.0))
}

/// The slot for a value that cannot be encoded: the app's own element, or else a quiet frame
/// with a warning mark, named `name`.
pub(crate) fn failed<S>(
    cx: &Cx,
    name: &str,
    error: CodeError,
    fallback: Option<Box<dyn FnOnce(CodeError) -> El<S>>>,
    (w, h): (f32, f32),
) -> El<S> {
    match fallback {
        Some(f) => f(error),
        None => {
            let t = cx.theme();
            col()
                .role(Role::Image)
                .label(name)
                .size(w, h)
                .shrink(0.0)
                .center()
                .radius(t.radii.medium)
                .border(1.0, t.colors.line_strong)
                .child(
                    icon(Builtin::Warning)
                        .size(t.spacing.s5)
                        .color(t.colors.text_muted)
                        .into(),
                )
        }
    }
}
