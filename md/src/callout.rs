//! Callouts (`> [!NOTE]`, `[!TIP]`, `[!IMPORTANT]`, `[!WARNING]`, `[!CAUTION]`): a tinted panel
//! whose title has a mark drawn from a path, and footnotes' text.

use weft::{Align, Cap, Color, El, Join, Path, Point, Rect, Role, Theme, col, path, row, text};

use crate::block::{Block, Callout, footnote_mark};
use crate::view::{Ctx, as_body, stack};

/// The side of the unit square the marks are drawn in.
const UNIT: f32 = 24.0;
/// How wide the mark is drawn, in px.
const MARK: f32 = 18.0;

fn p(x: f32, y: f32) -> Point {
    Point::new(x, y)
}

/// A short stroke that is only a round dot, as the dot of an exclamation mark is.
fn dot(path: &mut Path, x: f32, y: f32) {
    path.move_to(p(x, y)).line_to(p(x, y + 0.01));
}

/// The mark of a kind of callout in a square of 24 units, to be stroked with round ends.
pub(crate) fn mark_path(kind: Callout) -> Path {
    match kind {
        // A circle with an i.
        Callout::Note => {
            let mut m = Path::circle(p(12.0, 12.0), 9.0);
            m.move_to(p(12.0, 11.0)).line_to(p(12.0, 16.5));
            dot(&mut m, 12.0, 7.7);
            m
        }
        // A bulb on its base.
        Callout::Tip => {
            let mut m = Path::new();
            m.arc(
                p(12.0, 9.5),
                6.0,
                6.0,
                150f32.to_radians(),
                240f32.to_radians(),
            )
            .line_to(p(15.0, 15.5))
            .line_to(p(15.0, 18.0))
            .line_to(p(9.0, 18.0))
            .line_to(p(9.0, 15.5))
            .close();
            m.move_to(p(10.0, 21.0)).line_to(p(14.0, 21.0));
            m
        }
        // A speech bubble with an exclamation mark.
        Callout::Important => {
            let mut m = Path::new();
            m.move_to(p(5.0, 4.0))
                .line_to(p(19.0, 4.0))
                .quad_to(p(21.0, 4.0), p(21.0, 6.0))
                .line_to(p(21.0, 15.0))
                .quad_to(p(21.0, 17.0), p(19.0, 17.0))
                .line_to(p(11.0, 17.0))
                .line_to(p(7.0, 21.0))
                .line_to(p(7.0, 17.0))
                .line_to(p(5.0, 17.0))
                .quad_to(p(3.0, 17.0), p(3.0, 15.0))
                .line_to(p(3.0, 6.0))
                .quad_to(p(3.0, 4.0), p(5.0, 4.0))
                .close();
            m.move_to(p(12.0, 7.5)).line_to(p(12.0, 11.5));
            dot(&mut m, 12.0, 14.0);
            m
        }
        // A triangle with an exclamation mark.
        Callout::Warning => {
            let mut m = Path::polyline(&[p(12.0, 3.8), p(21.0, 19.5), p(3.0, 19.5)]);
            m.close();
            m.move_to(p(12.0, 10.0)).line_to(p(12.0, 14.5));
            dot(&mut m, 12.0, 17.0);
            m
        }
        // An octagon with an exclamation mark.
        Callout::Caution => {
            let mut m = Path::polyline(&[
                p(8.0, 3.0),
                p(16.0, 3.0),
                p(21.0, 8.0),
                p(21.0, 16.0),
                p(16.0, 21.0),
                p(8.0, 21.0),
                p(3.0, 16.0),
                p(3.0, 8.0),
            ]);
            m.close();
            m.move_to(p(12.0, 7.5)).line_to(p(12.0, 13.0));
            dot(&mut m, 12.0, 16.2);
            m
        }
    }
}

/// The colour of a kind of callout, from the theme.
pub(crate) fn tint(kind: Callout, t: &Theme) -> Color {
    match kind {
        Callout::Note => t.colors.accent,
        Callout::Tip => t.colors.success,
        Callout::Important => t.code.keyword,
        Callout::Warning => t.colors.warning,
        Callout::Caution => t.colors.danger,
    }
}

/// The mark as an element: a stroke of the colour, `MARK` px wide.
fn mark<S>(kind: Callout, color: Color, key: String) -> El<S> {
    path(mark_path(kind))
        .key(key)
        .view_box(Rect::new(0.0, 0.0, UNIT, UNIT))
        .size(MARK, MARK)
        .shrink(0.0)
        .path_stroke(color, 2.0)
        .stroke_cap(Cap::Round)
        .stroke_join(Join::Round)
}

/// A callout: the blocks of the quote under a title that names the kind, in a panel of the
/// kind's colour.
pub(crate) fn callout<S: 'static>(
    kind: Callout,
    blocks: &[Block],
    key: String,
    cx: &Ctx<S>,
) -> El<S> {
    let t = cx.t;
    let c = tint(kind, t);
    let name = cx.w.callout(kind);
    let inner = cx.nested(cx.ink);
    let title = row()
        .key(format!("{key}/head"))
        .gap(t.spacing.s2)
        .align(Align::Center)
        .child(mark(kind, c, format!("{key}/mark")))
        .child(
            text(name.to_string())
                .key(format!("{key}/title"))
                .font_size(t.text.md.size)
                .line_height(t.text.md.line)
                .weight(t.text.weight.semibold)
                .color(c)
                .unselectable(),
        );
    let mut panel = col()
        .key(key.clone())
        .role(Role::Group)
        .label(name.to_string())
        .fill(c.with_alpha(0.08))
        .border(1.0, c.with_alpha(0.35))
        .radius(t.radii.medium)
        .gap(t.spacing.s2)
        .pad_xy(t.prose.quote_pad_x, t.prose.quote_pad_y)
        .child(title);
    if !blocks.is_empty() {
        panel =
            panel.child(stack(blocks, &key, &inner, t.prose.gap, None).key(format!("{key}/body")));
    }
    panel
}

/// The text of a footnote: its mark in the margin, in the colour of a link, and its blocks.
pub(crate) fn footnote<S: 'static>(
    label: &str,
    blocks: &[Block],
    key: String,
    cx: &Ctx<S>,
) -> El<S> {
    let t = cx.t;
    let inner = cx.nested(t.colors.text_muted);
    let side = text(footnote_mark(label))
        .key(format!("{key}/mark"))
        .font_size(t.text.md.size)
        .line_height(t.text.md.line)
        .color(t.colors.accent)
        .unselectable();
    row()
        .key(key.clone())
        .gap(t.spacing.s2)
        .child(col().shrink(0.0).child(side))
        .child(as_body(
            stack(blocks, &key, &inner, t.prose.gap, None),
            &key,
        ))
}
