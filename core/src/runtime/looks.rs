//! What the elements look like, as data: for a test that holds every component of an app to a
//! rule of its design ("the room after a button is the room above it").

use weft_base::{Color, Rect};

use super::RuntimeCore;

/// One element as it is drawn and as it answers the pointer ([`RuntimeCore::looks`]).
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct Look {
    /// The element's key.
    pub key: Option<String>,
    /// Where in the list the element around it is. That one always comes first.
    pub parent: Option<usize>,
    /// Whether other elements are in it.
    pub holds: bool,
    /// Where it is drawn, in window space.
    pub rect: Rect,
    /// The part of `rect` that nothing around it cuts off.
    pub shown: Rect,
    /// Its fill at rest.
    pub fill: Option<Color>,
    /// Its fill under the pointer.
    pub hover_fill: Option<Color>,
    /// A light can slide to it and from it ([`RuntimeCore::light_crosses`] says between which two):
    /// it has a motion, and nothing of its own that would cover the light.
    pub slides: bool,
    /// Its line, when it has one that is seen: how wide, and its colour.
    pub border: Option<(f32, Color)>,
    /// The radius of its corners as drawn: top left, top right, bottom right, bottom left.
    pub radius: [f32; 4],
    /// It or something around it is disabled.
    pub disabled: bool,
    /// It is a button for a popup (`El::popup`) that is closed, and takes a press.
    pub opens: bool,
    /// It is a button for something that folds in place (`El::expanded` with no `El::popup`), and
    /// takes a press: whether that is open.
    pub folds: Option<bool>,
    /// It is a text that ends in "…", and no tooltip on it or around it says the rest.
    pub cut: bool,
    /// It is on its way out.
    pub leaving: bool,
    /// It is dragged to give what is beside it more room or less (`Role::Splitter`).
    pub handle: bool,
}

/// The part of `r` that is in `to`; where none is, it has no size.
fn cut_to(r: Rect, to: Rect) -> Rect {
    let (x, y) = (r.x.clamp(to.x, to.right()), r.y.clamp(to.y, to.bottom()));
    let w = (r.right().min(to.right()) - x).max(0.0);
    Rect::new(x, y, w, (r.bottom().min(to.bottom()) - y).max(0.0))
}

impl RuntimeCore {
    /// Every element, the ones around others first.
    pub fn looks(&mut self) -> Vec<Look> {
        self.run_proxied();
        self.ensure_layout();
        let seen = |c: &Color| c.a > 0.0;
        // What is around each element, handed down: whether it is disabled, and has a tooltip.
        let mut around: Vec<(bool, bool)> = Vec::with_capacity(self.nodes.len());
        // What of the window is left for the elements in each.
        let mut room: Vec<Option<Rect>> = Vec::with_capacity(self.nodes.len());
        (0..self.nodes.len())
            .map(|i| {
                let n = &self.nodes[i];
                let p = &n.props;
                let (off, tip) = n.parent.map_or((false, false), |up| around[up]);
                let (off, tip) = (off || p.disabled, tip || self.has_tip_words(i));
                around.push((off, tip));
                let rect = self.on_screen(i);
                let left = self.frame_parent(i).and_then(|up| room[up]);
                let shown = left.map_or(rect, |left| cut_to(rect, left));
                room.push(if n.clips() { Some(shown) } else { left });
                Look {
                    key: p.key.as_ref().map(|k| k.as_str().to_string()),
                    parent: n.parent,
                    holds: !n.children.is_empty(),
                    rect,
                    shown,
                    fill: p.fill.filter(seen),
                    hover_fill: p.hover_fill.filter(seen),
                    slides: super::lighting::slides(n),
                    border: p.border.filter(|(w, c)| *w > 0.0 && seen(c)),
                    radius: p.radii,
                    disabled: off,
                    opens: !off && p.a11y.popup.is_some() && p.a11y.expanded == Some(false),
                    folds: p.a11y.expanded.filter(|_| !off && p.a11y.popup.is_none()),
                    cut: !tip && n.text.as_ref().is_some_and(|t| t.truncated),
                    leaving: self.is_leaving(i),
                    handle: p.role == Some(crate::el::Role::Splitter),
                }
            })
            .collect()
    }
}
