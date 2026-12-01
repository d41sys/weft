//! Overlays in the runtime: placing them against their anchors, the layer of focus they hold,
//! and what closes them.

use taffy::TaffyTree;
use taffy::geometry::Size as TSize;
use taffy::style::{self as tf, AvailableSpace};
use weft_base::{Rect, Size};

use super::{RowLimit, Runtime, build, collect, row_limits, solve};
use crate::el::{El, Key};
use crate::keep::{Node, NodeId};
use crate::overlay::{self, Anchor, OverlayAt};
use crate::place::{self, Placement};
use crate::shaping::TextCache;

/// An overlay that holds the focus: where the focus was before it opened, to give it back.
pub(super) struct Layer {
    pub(super) id: NodeId,
    pub(super) back: Option<NodeId>,
}

impl<S> Runtime<S> {
    /// Lifts the overlays out of the tree the view made to the end of its root, in the order
    /// they were written, and adds the tooltip the pointer has waited for.
    pub(super) fn add_overlays(&mut self, root: &mut El<S>) {
        if root.memo.is_some() || root.props.text.is_some() {
            return;
        }
        for (n, mut el) in overlay::lift(root).into_iter().enumerate() {
            if el.props.key.is_none() {
                el.props.key = Some(Key::from(format!("overlay#{n}")));
            }
            root.children.push(el);
        }
        if let Some(tip) = self.tip_el() {
            root.children.push(tip);
        }
    }

    /// The overlay on top that takes the pointer and the keys: the last of those on screen.
    pub(super) fn top_overlay(&self) -> Option<usize> {
        self.top_layer.and_then(|id| self.index_of(id))
    }

    /// Runs the `on_dismiss` of the overlay on top. False when there is none, or it has none.
    pub(super) fn dismiss_top(&mut self) -> bool {
        let Some(h) = self
            .top_overlay()
            .and_then(|i| self.nodes[i].props.overlay.as_deref())
            .and_then(|o| o.on_dismiss.clone())
        else {
            return false;
        };
        self.act(|s, a| h(s, a));
        true
    }

    /// Whether `n` is `ancestor` or in it.
    fn within(&self, mut n: usize, ancestor: usize) -> bool {
        loop {
            if n == ancestor {
                return true;
            }
            match self.nodes[n].parent {
                Some(p) => n = p,
                None => return false,
            }
        }
    }

    /// Brings the layers of focus up to date with the overlays the view has: the focus moves
    /// into one that opened, and goes back to where it was when one is gone, if nothing
    /// else has taken it by then.
    pub(super) fn sync_layers(&mut self) {
        let live: Vec<usize> = (0..self.nodes.len())
            .filter(|&i| self.nodes[i].props.takes_input() && !self.is_leaving(i))
            .collect();
        let ids: Vec<NodeId> = live.iter().map(|&i| self.nodes[i].id).collect();
        let mut gone: Option<Option<NodeId>> = None;
        let mut kept = Vec::new();
        for l in std::mem::take(&mut self.layers) {
            if ids.contains(&l.id) {
                kept.push(l);
            } else if gone.is_none() {
                // The first to close is the outermost: what had the focus before it is the
                // place to go back to.
                gone = Some(l.back);
            }
        }
        self.layers = kept;
        self.top_layer = ids.last().copied();
        if let Some(Some(back)) = gone
            && self.focus.is_none()
            && let Some(i) = self.index_of(back)
            && self.nodes[i].props.focusable
            && !self.is_disabled(i)
            && !self.is_leaving(i)
            && live.last().is_none_or(|&top| self.within(i, top))
        {
            self.set_focus(Some(back), self.keyboard);
        }
        for &i in &live {
            let id = self.nodes[i].id;
            if self.layers.iter().all(|l| l.id != id) {
                self.layers.push(Layer {
                    id,
                    back: self.focus,
                });
                self.focus_into(i);
            }
        }
    }

    /// Gives the focus to what an overlay that opened asks for, or the first thing in it that
    /// can take it.
    fn focus_into(&mut self, overlay: usize) {
        let wanted = self.nodes[overlay]
            .props
            .overlay
            .as_deref()
            .and_then(|o| o.focus.as_ref())
            .and_then(|k| self.find_key(k.as_str()))
            .filter(|&n| {
                self.within(n, overlay) && self.nodes[n].props.focusable && !self.is_disabled(n)
            });
        let target = wanted.or_else(|| self.focus_order_from(overlay).first().copied());
        if let Some(n) = target {
            let id = self.nodes[n].id;
            self.set_focus(Some(id), self.keyboard);
        }
    }

    /// What the overlay at `i` is placed against, in window space; `None` for the middle of
    /// the window (no anchor, or no element has the key).
    fn anchor_of(&self, i: usize) -> Option<Rect> {
        match &self.nodes[i].props.overlay.as_deref()?.anchor {
            Anchor::Window => None,
            Anchor::Rect(r) => Some(*r),
            Anchor::Key(k) => {
                let a = self.find_key(k.as_str())?;
                (!self.within(a, i)).then(|| self.on_screen(a))
            }
        }
    }

    /// Whether the element an overlay is placed against is not where the overlay was placed
    /// for: it was scrolled or moved since.
    pub(super) fn overlays_moved(&self) -> bool {
        (0..self.nodes.len()).any(|i| {
            let n = &self.nodes[i];
            n.props
                .overlay
                .as_deref()
                .is_some_and(|o| matches!(o.anchor, Anchor::Key(_)))
                && !n.leaving
                && n.placed.is_some_and(|p| p.anchor != self.anchor_of(i))
        })
    }

    /// Places every overlay that is on screen, in the order they were written (one against an
    /// element of another comes after it): lays its content out, puts it against its anchor
    /// and makes it fit the window, laying it out again at the size there is room for when it
    /// does not.
    pub(super) fn layout_overlays(&mut self) {
        self.overlays_stale = false;
        let list: Vec<usize> = (0..self.nodes.len())
            .filter(|&i| self.nodes[i].props.overlay.is_some() && !self.is_leaving(i))
            .collect();
        if list.is_empty() {
            return;
        }
        let window = Size::new(self.size.0, self.size.1);
        let limits = row_limits(&self.nodes, &mut self.fonts);
        let mut caches: Vec<TextCache> = self
            .nodes
            .iter_mut()
            .map(|n| std::mem::take(&mut n.cache))
            .collect();
        for i in list {
            let anchor = self.anchor_of(i);
            let Runtime {
                nodes,
                fonts,
                stats,
                theme,
                ..
            } = &mut *self;
            let mono = theme.text.family_mono;
            let placement = nodes[i]
                .props
                .overlay
                .as_deref()
                .map_or_else(Placement::default, |o| o.placement);
            let side = place_one(
                nodes,
                i,
                anchor,
                &placement,
                window,
                &limits,
                &mut caches,
                fonts,
                stats,
                mono,
            );
            nodes[i].placed = Some(OverlayAt { side, anchor });
        }
        for (n, c) in self.nodes.iter_mut().zip(caches) {
            n.cache = c;
        }
    }
}

/// Lays the overlay at `i` out, puts it against `anchor` (or in the middle of the window) and
/// writes the places into its nodes. Returns the side of the anchor it went on.
fn place_one<S>(
    nodes: &mut [Node<S>],
    i: usize,
    anchor: Option<Rect>,
    placement: &Placement,
    window: Size,
    limits: &[RowLimit],
    caches: &mut [TextCache],
    fonts: &mut weft_text::FontSystem,
    stats: &mut crate::shaping::Stats,
    mono: &'static str,
) -> Option<place::Side> {
    let cap = Size::new(
        (window.w - 2.0 * placement.margin).max(0.0),
        (window.h - 2.0 * placement.margin).max(0.0),
    );
    let mut max = cap;
    let mut pass = 0;
    loop {
        let mut tree: TaffyTree<usize> = TaffyTree::new();
        tree.disable_rounding();
        let mut ids = vec![taffy::NodeId::from(0u64); nodes.len()];
        let root = build(&mut tree, nodes, i, (window.w, window.h), &mut ids, limits);
        let mut style = tree.style(root).expect("the root has a style").clone();
        let own = &nodes[i].props;
        style.max_size = TSize {
            width: tf::LengthPercentageAuto::length(own.max_w.map_or(max.w, |w| w.min(max.w))),
            height: tf::LengthPercentageAuto::length(own.max_h.map_or(max.h, |h| h.min(max.h))),
        };
        if let (Some(a), true) = (
            anchor,
            own.overlay.as_deref().is_some_and(|o| o.match_width),
        ) {
            style.min_size.width = tf::LengthPercentageAuto::length(a.w.min(max.w));
        }
        tree.set_style(root, style).expect("the root is there");
        let open = TSize {
            width: AvailableSpace::MaxContent,
            height: AvailableSpace::MaxContent,
        };
        solve(&mut tree, root, open, nodes, caches, fonts, stats, mono);
        let l = tree.layout(root).expect("the root was placed");
        let size = Size::new(l.size.width, l.size.height);
        let (rect, side, fits, room) = match anchor {
            None => (
                place::centered(size, window, placement.margin),
                None,
                true,
                cap,
            ),
            Some(a) => {
                let p = place::place(a, size, window, placement);
                (p.rect, Some(p.side), p.fits, p.room)
            }
        };
        pass += 1;
        if fits || pass == 2 {
            collect(
                &tree,
                nodes,
                caches,
                fonts,
                stats,
                mono,
                i,
                rect.origin(),
                &ids,
            );
            return side;
        }
        // Cut to the room there is on that side: lay it out again at that size.
        max = room;
    }
}
