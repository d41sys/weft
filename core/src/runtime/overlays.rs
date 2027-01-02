//! Overlays in the runtime: placing them against their anchors, the layer of focus they hold,
//! and what closes them.

use taffy::TaffyTree;
use taffy::geometry::Size as TSize;
use taffy::style::{self as tf, AvailableSpace};
use weft_base::{Rect, Size};

use super::easing::Part;
use super::{ReqKind, RowLimit, RuntimeCore, build, collect, row_limits, solve};
use crate::el::{Handler, Key, RawEl};
use crate::keep::{Node, NodeId};
use crate::overlay::{self, Anchor, OverlayAt};
use crate::place::{self, Placement};
use crate::shaping::TextCache;

/// An overlay that holds the focus: where the focus was before it opened, to give it back.
pub(super) struct Layer {
    pub(super) id: NodeId,
    pub(super) back: Option<NodeId>,
    /// The row of a list the overlay was written in, if it was: the overlay goes when the row
    /// is not built any more.
    row: Option<NodeId>,
    /// What closes it, as of the last view.
    dismiss: Option<Handler>,
}

impl RuntimeCore {
    /// Lifts the overlays out of the tree the view made to the end of its root, in the order
    /// they were written, and adds the tooltip the pointer has waited for.
    pub(super) fn add_overlays(&mut self, root: &mut RawEl) {
        if root.stand.is_some() || root.props.text.is_some() {
            return;
        }
        let open = |k: &Key| self.is_sub_open(k);
        for (n, mut el) in overlay::lift(root, &open).into_iter().enumerate() {
            if el.props.key.is_none() {
                el.props.key = Some(Key::from(format!("overlay#{n}")));
            }
            root.children.push(el);
        }
        if let Some(mut menu) = self.auto_menu_el() {
            let subs = overlay::lift(&mut menu, &open);
            root.children.push(menu);
            root.children.extend(subs);
        }
        if let Some(tip) = self.tip_el() {
            root.children.push(tip);
        }
        if let Some(panel) = self.inspect_el() {
            root.children.push(panel);
        }
    }

    /// The overlay on top that takes the pointer and the keys: the last of those on screen.
    pub(super) fn top_overlay(&self) -> Option<usize> {
        self.top_layer.and_then(|id| self.index_of(id))
    }

    /// Runs the `on_dismiss` of the overlay on top, or, when no overlay holds the focus, of the
    /// last one that keeps it where it was. False when there is none, or it has none.
    pub(super) fn dismiss_top(&mut self) -> bool {
        let top = self.top_overlay().or_else(|| {
            self.quiet_overlays().into_iter().rev().find(|&i| {
                self.nodes[i]
                    .props
                    .overlay
                    .as_deref()
                    .is_some_and(|o| o.on_dismiss.is_some())
            })
        });
        let Some(h) = top
            .and_then(|i| self.nodes[i].props.overlay.as_deref())
            .and_then(|o| o.on_dismiss.clone())
        else {
            return false;
        };
        self.act(|s, a| h(s, a));
        true
    }

    /// Whether a path is in the overlay `top`, or in a submenu belonging to it.
    pub(super) fn in_top(&self, path: &[usize], top: usize) -> bool {
        path.contains(&top) || path.iter().any(|&i| self.submenu_in(i, top))
    }

    /// The nearest overlay ancestor of `n`, or `n` itself when it is an overlay.
    fn enclosing_overlay(&self, mut n: usize) -> Option<usize> {
        loop {
            if self.nodes[n].props.overlay.is_some() {
                return Some(n);
            }
            n = self.nodes[n].parent?;
        }
    }

    /// Whether `i` is a submenu overlay whose ownership chain reaches `top`.
    fn submenu_in(&self, mut i: usize, top: usize) -> bool {
        for _ in 0..self.nodes.len() {
            let Some(item) = self.nodes[i]
                .props
                .overlay
                .as_deref()
                .and_then(|o| o.submenu.as_ref())
                .and_then(|k| self.find_key(k.as_str()))
            else {
                return false;
            };
            if self.within(item, top) {
                return true;
            }
            let Some(owner) = self.enclosing_overlay(item) else {
                return false;
            };
            i = owner;
        }
        false
    }

    /// `path` is in the element the overlay `top` lets the pointer's hover through to.
    pub(super) fn hovers_through(&self, path: &[usize], top: usize) -> bool {
        self.nodes[top]
            .props
            .overlay
            .as_deref()
            .and_then(|o| o.hover_through.as_ref())
            .and_then(|k| self.find_key(k.as_str()))
            .is_some_and(|i| path.contains(&i))
    }

    /// A press at `p` is outside the overlay on top: closes it. True when the press then goes on
    /// to what is under the overlay: the overlay lets it through (`press_through`) and it is not
    /// on the element the overlay opens from, which it only closes.
    pub(super) fn dismiss_outside(&mut self, p: weft_base::Point) -> bool {
        let Some(o) = self.top_overlay() else {
            return false;
        };
        let through = self.nodes[o].props.overlay.as_deref().is_some_and(|spec| {
            let on_anchor = match &spec.anchor {
                Anchor::Key(k) => self
                    .find_key(k.as_str())
                    .is_some_and(|a| self.path_through(p).contains(&a)),
                _ => false,
            };
            spec.press_through && !on_anchor
        });
        self.dismiss_top() && through
    }

    /// The overlays that answer the pointer and leave the focus where it is (`no_focus`), the
    /// ones on screen, in the order they are drawn.
    pub(super) fn quiet_overlays(&self) -> Vec<usize> {
        (1..self.nodes.len())
            .filter(|&i| {
                self.nodes[i]
                    .props
                    .overlay
                    .as_deref()
                    .is_some_and(|o| o.keep_focus)
                    && !self.is_leaving(i)
            })
            .collect()
    }

    /// The press at `path` closes the overlays that keep the focus where it is, those it is not
    /// on and that it is not on the anchor of; it goes on to what it is on.
    pub(super) fn dismiss_quiet(&mut self, path: &[usize]) {
        let mut handlers = Vec::new();
        for i in self.quiet_overlays() {
            if path.contains(&i) {
                continue;
            }
            let Some(o) = self.nodes[i].props.overlay.as_deref() else {
                continue;
            };
            let on_anchor = match &o.anchor {
                Anchor::Key(k) => self.find_key(k.as_str()).is_some_and(|a| path.contains(&a)),
                _ => false,
            };
            if let (false, Some(h)) = (on_anchor, o.on_dismiss.clone()) {
                handlers.push(h);
            }
        }
        for h in handlers {
            self.act(|s, a| h(s, a));
        }
    }

    /// Whether `n` is `ancestor` or in it.
    pub(super) fn within(&self, mut n: usize, ancestor: usize) -> bool {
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
    /// else has taken it by then. `after_rows` is for the call that follows the building of
    /// rows: an overlay written in a row of a list that is not built any more is gone with it,
    /// and gets its `on_dismiss` so the app learns that it closed.
    pub(super) fn sync_layers(&mut self, after_rows: bool) {
        let live: Vec<usize> = self
            .lively
            .iter()
            .copied()
            .filter(|&i| self.nodes[i].props.takes_input() && !self.is_leaving(i))
            .collect();
        let ids: Vec<NodeId> = live.iter().map(|&i| self.nodes[i].id).collect();
        let mut gone: Option<Option<NodeId>> = None;
        let mut closed = Vec::new();
        let mut kept = Vec::new();
        for mut l in std::mem::take(&mut self.layers) {
            if let Some(k) = ids.iter().position(|&id| id == l.id) {
                l.dismiss = self.nodes[live[k]]
                    .props
                    .overlay
                    .as_deref()
                    .and_then(|o| o.on_dismiss.clone());
                kept.push(l);
            } else {
                if after_rows
                    && l.row.is_some_and(|r| self.row_unbuilt(r))
                    && let Some(h) = l.dismiss.clone()
                {
                    closed.push(h);
                }
                if gone.is_none() {
                    // The first to close is the outermost: what had the focus before it is the
                    // place to go back to.
                    gone = Some(l.back);
                }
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
                let layer = Layer {
                    id,
                    back: self.focus,
                    row: self.list_row_of(i),
                    dismiss: self.nodes[i]
                        .props
                        .overlay
                        .as_deref()
                        .and_then(|o| o.on_dismiss.clone()),
                };
                self.layers.push(layer);
                self.focus_into(i);
            }
        }
        for h in closed {
            self.act(|s, a| h(s, a));
        }
    }

    /// The row of a list that node `i` is in, the nearest one.
    fn list_row_of(&self, i: usize) -> Option<NodeId> {
        let mut at = i;
        while let Some(p) = self.nodes[at].parent {
            if self.nodes[p].list.is_some() {
                return Some(self.nodes[at].id);
            }
            at = p;
        }
        None
    }

    /// The row is not in its list any more, or is a placeholder there.
    fn row_unbuilt(&self, row: NodeId) -> bool {
        let Some(i) = self.index_of(row) else {
            return true;
        };
        let Some(li) = self.nodes[i].parent else {
            return true;
        };
        let Some(l) = self.nodes[li].list.as_deref() else {
            return true;
        };
        self.nodes[li]
            .children
            .iter()
            .position(|&c| c == i)
            .and_then(|k| l.idx.get(k))
            .is_none_or(|r| l.placeholders.contains(r))
    }

    /// Gives the focus to what an overlay that opened asks for, or the first thing in it that
    /// can take it; clears focus when the overlay has no focusable element so background controls
    /// do not keep focus behind it.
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
        if let Some(n) = wanted {
            // It may be far down a list that scrolls.
            self.request_scroll(ReqKind::IntoNode(self.nodes[n].id));
        }
        let target = wanted.or_else(|| self.focus_order_from(overlay).first().copied());
        self.set_focus(target.map(|n| self.nodes[n].id), self.keyboard);
    }

    /// What the overlay at `i` is placed against, in window space; `None` for the middle of
    /// the window (no anchor, no element with the key, or a non-finite anchor rect).
    fn anchor_of(&self, i: usize) -> Option<Rect> {
        let rect = match &self.nodes[i].props.overlay.as_deref()?.anchor {
            Anchor::Window => None,
            Anchor::Rect(r) => Some(*r),
            Anchor::Key(k) => {
                let a = self.find_key(k.as_str())?;
                (!self.within(a, i)).then(|| self.on_screen_settled(a))
            }
            Anchor::Caret(k) => {
                let f = self.find_key(k.as_str())?;
                self.caret_screen_rect(f)
            }
        }?;
        finite_rect(rect)
    }

    /// Whether the element an overlay is placed against is not where the overlay was placed
    /// for: it was scrolled or moved since.
    pub(super) fn overlays_moved(&self) -> bool {
        self.lively.iter().any(|&i| {
            let n = &self.nodes[i];
            n.props
                .overlay
                .as_deref()
                .is_some_and(|o| matches!(o.anchor, Anchor::Key(_) | Anchor::Caret(_)))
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
        self.probe_widths(Part::Overlays);
        self.layout_eased(Part::Overlays);
    }

    /// One layout of the overlays, for [`layout_overlays`](Self::layout_overlays).
    pub(super) fn place_overlays(&mut self) {
        let list: Vec<usize> = self
            .lively
            .iter()
            .copied()
            .filter(|&i| self.nodes[i].props.overlay.is_some() && !self.is_leaving(i))
            .collect();
        if list.is_empty() {
            return;
        }
        self.placed += 1;
        let window = Size::new(self.size.0, self.size.1);
        let limits = {
            let fonts = self.fonts.get_or_insert_with(weft_text::FontSystem::new);
            row_limits(&self.nodes, fonts)
        };
        let mut caches: Vec<TextCache> = self
            .nodes
            .iter_mut()
            .map(|n| std::mem::take(&mut n.cache))
            .collect();
        for i in list {
            let anchor = self.anchor_of(i);
            let RuntimeCore {
                nodes,
                fonts,
                stats,
                theme,
                ..
            } = &mut *self;
            let fonts = fonts.get_or_insert_with(weft_text::FontSystem::new);
            let mono = crate::rich::Families::of(&theme.text);
            let placement = nodes[i]
                .props
                .overlay
                .as_deref()
                .map_or_else(Placement::default, |o| o.placement)
                .rtl(nodes[i].rtl);
            let mut env = super::ShapeEnv {
                caches: &mut caches,
                fonts,
                stats,
                mono,
            };
            let side = place_one(nodes, i, anchor, &placement, window, &limits, &mut env);
            nodes[i].placed = Some(OverlayAt { side, anchor });
        }
        for (n, c) in self.nodes.iter_mut().zip(caches) {
            n.cache = c;
        }
    }
}

/// Returns `r` with non-negative size when all components are finite, else `None`.
fn finite_rect(r: Rect) -> Option<Rect> {
    (r.x.is_finite() && r.y.is_finite() && r.w.is_finite() && r.h.is_finite())
        .then(|| Rect::new(r.x, r.y, r.w.max(0.0), r.h.max(0.0)))
}

/// Clamps an optional finite bound to `[0.0, cap]`, ignoring non-finite values.
fn clamp_max(limit: Option<f32>, cap: f32) -> f32 {
    match limit {
        Some(v) if v.is_finite() => v.max(0.0).min(cap),
        _ => cap,
    }
}

/// Lays the overlay at `i` out, puts it against `anchor` (or in the middle of the window) and
/// writes the places into its nodes. Returns the side of the anchor it went on.
fn place_one(
    nodes: &mut [Node],
    i: usize,
    anchor: Option<Rect>,
    placement: &Placement,
    window: Size,
    limits: &[RowLimit],
    env: &mut super::ShapeEnv<'_>,
) -> Option<place::Side> {
    let mut placement = *placement;
    placement.margin = if placement.margin.is_finite() {
        placement.margin.max(0.0)
    } else {
        0.0
    };
    if !placement.gap.is_finite() {
        placement.gap = 0.0;
    }
    let cap = Size::new(
        (window.w - 2.0 * placement.margin).max(0.0),
        (window.h - 2.0 * placement.margin).max(0.0),
    );
    // Over its anchor: the box is the anchor's, and neither the window nor its content bounds it.
    let over = nodes[i]
        .props
        .overlay
        .as_deref()
        .and_then(|o| o.over)
        .map(|outset| {
            let middle = Rect::new(window.w * 0.5, window.h * 0.5, 0.0, 0.0);
            let outset = if outset.is_finite() { outset } else { 0.0 };
            let r = anchor.unwrap_or(middle).outset(outset);
            Rect::new(r.x, r.y, r.w.max(0.0), r.h.max(0.0))
        });
    let mut max = cap;
    let mut pass = 0;
    let texts = super::trailing_texts(nodes, i);
    loop {
        let mut tree: TaffyTree<usize> = TaffyTree::new();
        tree.disable_rounding();
        let mut ids = vec![taffy::NodeId::from(0u64); nodes.len()];
        let root = build(
            &mut tree,
            nodes,
            i,
            (window.w, window.h),
            &mut ids,
            limits,
            false,
        );
        let trails = super::lay_trails(nodes, &texts, env, limits, (window.w, window.h));
        let mut style = tree.style(root).expect("the root has a style").clone();
        if let Some(r) = over {
            style.size = TSize {
                width: tf::Dimension::length(r.w),
                height: tf::Dimension::length(r.h),
            };
            tree.set_style(root, style).expect("the root is there");
            let room = TSize {
                width: AvailableSpace::Definite(r.w),
                height: AvailableSpace::Definite(r.h),
            };
            solve(&mut tree, root, room, nodes, env, None);
            let ct = super::CollectTree {
                tree: &tree,
                ids: &ids,
                touched: None,
                trails: &trails,
            };
            collect(&ct, nodes, env, i, r.origin(), None);
            return None;
        }
        let own = &nodes[i].props;
        let max_w = clamp_max(own.max_w, max.w);
        let max_h = clamp_max(own.max_h, max.h);
        style.max_size = TSize {
            width: tf::LengthPercentageAuto::length(max_w),
            height: tf::LengthPercentageAuto::length(max_h),
        };
        if let (Some(a), true) = (
            anchor,
            own.overlay.as_deref().is_some_and(|o| o.match_width),
        ) && a.w.is_finite()
        {
            style.min_size.width = tf::LengthPercentageAuto::length(a.w.max(0.0).min(max.w));
        }
        tree.set_style(root, style).expect("the root is there");
        let open = TSize {
            width: AvailableSpace::MaxContent,
            height: AvailableSpace::MaxContent,
        };
        solve(&mut tree, root, open, nodes, env, None);
        if tree.layout(root).expect("the root was placed").size.width >= max_w - 0.01 {
            // Held to its most width: its text was measured on one line and the height that
            // came of it is too small. Taffy sizes a box from its content before it clamps, so
            // lay it out again at the width it was held to, now definite.
            let mut style = tree.style(root).expect("the root has a style").clone();
            style.size.width = tf::Dimension::length(max_w);
            tree.set_style(root, style).expect("the root is there");
            solve(&mut tree, root, open, nodes, env, None);
        }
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
                let p = place::place(a, size, window, &placement);
                (p.rect, Some(p.side), p.fits, p.room)
            }
        };
        pass += 1;
        if fits || pass == 2 {
            let ct = super::CollectTree {
                tree: &tree,
                ids: &ids,
                touched: None,
                trails: &trails,
            };
            collect(&ct, nodes, env, i, rect.origin(), None);
            return side;
        }
        // Cut to the room there is on that side: lay it out again at that size.
        max = room;
    }
}

#[cfg(test)]
mod tests {
    use weft_base::Rect;

    use crate::{Cx, El, Placement, Runtime, col, el, overlay};

    #[test]
    fn non_finite_anchor_rect_falls_back_centered_and_settles_overlays_moved() {
        fn view(_: &(), _: &Cx) -> El<()> {
            col().size(400.0, 300.0).child(
                overlay()
                    .key("bad")
                    .anchor_rect(Rect::new(f32::NAN, 10.0, 80.0, 24.0))
                    .placement(Placement::default().margin(f32::NAN).gap(f32::NAN))
                    .size(100.0, 60.0),
            )
        }
        let mut rt = Runtime::new((), view, (400.0, 300.0), 1.0, false);
        let r = rt.rect_of("bad").expect("overlay is placed");
        assert_eq!(r, Rect::new(150.0, 120.0, 100.0, 60.0));
        assert!(!rt.core.overlays_moved());
    }

    #[test]
    fn an_overlay_over_its_anchor_is_its_box_and_more_wherever_that_is() {
        fn view(s: &f32, _: &Cx) -> El<f32> {
            col()
                .size(400.0, 300.0)
                .child(el().key("anchor").size(80.0, 24.0).translate(*s, 0.0))
                .child(
                    overlay()
                        .key("ring")
                        .passive()
                        .anchor("anchor")
                        .over_anchor(500.0)
                        .border(490.0, crate::Color::BLACK),
                )
                .child(
                    overlay()
                        .key("lost")
                        .passive()
                        .anchor("nowhere")
                        .over_anchor(10.0),
                )
        }
        let mut rt = Runtime::new(0.0, view, (400.0, 300.0), 1.0, false);
        // Neither the window nor the line of the box holds it back.
        assert_eq!(
            rt.rect_of("ring"),
            Some(Rect::new(-500.0, -500.0, 1080.0, 1024.0))
        );
        assert_eq!(
            rt.rect_of("lost"),
            Some(Rect::new(190.0, 140.0, 20.0, 20.0))
        );
        rt.update(|s, _| *s = 30.0);
        rt.advance(0.0);
        assert_eq!(rt.rect_of("ring").map(|r| r.x), Some(-470.0));
    }

    #[test]
    fn non_finite_key_anchor_transform_settles_overlays_moved() {
        fn view(_: &(), _: &Cx) -> El<()> {
            col()
                .size(400.0, 300.0)
                .child(el().key("anchor").size(80.0, 24.0).translate(f32::NAN, 0.0))
                .child(overlay().key("pop").anchor("anchor").size(100.0, 60.0))
        }
        let mut rt = Runtime::new((), view, (400.0, 300.0), 1.0, false);
        let r = rt.rect_of("pop").expect("overlay is placed");
        assert!(r.x.is_finite() && r.y.is_finite() && r.w.is_finite() && r.h.is_finite());
        assert!(!rt.core.overlays_moved());
    }

    #[test]
    fn in_top_walks_submenu_ownership_chain_and_blocks_foreign_or_cyclic_submenus() {
        #[derive(Default)]
        struct State {
            modal: bool,
            clicks: u32,
        }
        fn view(s: &State, _: &Cx) -> El<State> {
            let mut root = col().size(500.0, 400.0).child(
                overlay()
                    .key("menu-a")
                    .anchor_rect(Rect::new(10.0, 10.0, 40.0, 20.0))
                    .size(100.0, 60.0)
                    .child(
                        el().key("a:0").size(80.0, 24.0).child(
                            overlay()
                                .key("a:0:sub")
                                .submenu_of("a:0")
                                .anchor_rect(Rect::new(120.0, 10.0, 40.0, 20.0))
                                .size(100.0, 60.0)
                                .child(
                                    el().key("a:0:sub:0").size(80.0, 24.0).child(
                                        overlay()
                                            .key("a:0:sub:0:sub")
                                            .submenu_of("a:0:sub:0")
                                            .anchor_rect(Rect::new(240.0, 10.0, 40.0, 20.0))
                                            .size(100.0, 60.0)
                                            .child(
                                                el().key("a:0:sub:0:sub:0")
                                                    .size(80.0, 24.0)
                                                    .on_press(|s: &mut State| s.clicks += 1),
                                            ),
                                    ),
                                ),
                        ),
                    ),
            );
            if s.modal {
                root = root.child(
                    overlay()
                        .key("modal")
                        .anchor_rect(Rect::new(10.0, 200.0, 40.0, 20.0))
                        .size(120.0, 60.0)
                        .child(el().key("modal-ok").size(80.0, 24.0).focusable()),
                );
            }
            root
        }

        let mut rt = Runtime::new(State::default(), view, (500.0, 400.0), 1.0, false);
        rt.frame();
        rt.update(|_, a| a.menu_open("a:0", None));
        rt.frame();
        rt.update(|_, a| a.menu_open("a:0:sub:0", None));
        rt.frame();

        // While menu-a is top, its 2-level nested submenu belongs to top and accepts presses.
        let top_menu = rt.core.top_overlay().expect("menu-a is top");
        let leaf = rt
            .rect_of("a:0:sub:0:sub:0")
            .expect("nested submenu shown")
            .center();
        let path = rt.core.path_through(leaf);
        assert!(rt.core.in_top(&path, top_menu));
        rt.press_at(leaf.x, leaf.y);
        assert_eq!(rt.state().clicks, 1);

        // Open modal on top, then have menu-a's submenus present in the tree under modal:
        // in_top must reject them and pressing the foreign submenu must NOT pierce through.
        rt.update(|s, _| s.modal = true);
        rt.frame();
        rt.update(|_, a| a.menu_open("a:0", None));
        rt.frame();
        rt.update(|_, a| a.menu_open("a:0:sub:0", None));
        rt.frame();
        let top_modal = rt.core.top_overlay().expect("modal is top");
        assert_eq!(
            rt.core.nodes[top_modal]
                .props
                .key
                .as_ref()
                .map(|k| k.as_str()),
            Some("modal")
        );
        let leaf = rt
            .rect_of("a:0:sub:0:sub:0")
            .expect("foreign submenu still in tree")
            .center();
        let path = rt.core.path_through(leaf);
        assert!(
            !rt.core.in_top(&path, top_modal),
            "submenu owned by menu-a must not be considered in_top of modal"
        );
        rt.press_at(leaf.x, leaf.y);
        assert_eq!(
            rt.state().clicks,
            1,
            "pressing foreign submenu must not pierce through modal"
        );

        // Cycle safety: a submenu referencing its own descendant terminates cleanly with false.
        let sub1_idx = rt.core.find_key("a:0:sub").unwrap();
        let sub2_idx = rt.core.find_key("a:0:sub:0:sub").unwrap();
        rt.core.nodes[sub1_idx]
            .props
            .overlay
            .as_deref_mut()
            .unwrap()
            .submenu = Some(crate::Key::from("a:0:sub:0:sub:0"));
        assert!(!rt.core.in_top(&[0, sub2_idx], top_modal));
    }
}
