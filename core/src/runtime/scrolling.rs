//! Scroll views in the runtime: what the wheel, the keys and the bars do to them, what the
//! requests of a handler ask of them, and how their offsets are settled after a layout (clamped
//! to the content, held at the end, kept on what the person was reading).

use weft_base::Point;

use super::{Press, RuntimeCore};
use crate::el::{Align, Key, KeyEvent};
use crate::keep::{Node, NodeId};
use crate::scroll::{
    Anchor, Axis, BAR_EXPAND_SECS, LINE, OVERSCROLL_HOLD_SECS, PAGE, SNAP_HOLD_SECS, STICK_SLOP,
    ScrollState, bars, into_view, rubber_band, snap_offset, unrubber_band,
};

/// What a handler asked of the scroll views, waiting for a layout that has what it names.
pub(crate) struct ScrollReq {
    pub kind: ReqKind,
}

pub(crate) enum ReqKind {
    /// Bring the element with this key into view, gliding when `.1`.
    Into(Key, bool),
    /// Bring this node into view (the focus moved to it).
    IntoNode(NodeId),
    /// Take the scroll view with this key to its end; `.1` is how many layouts it has had to get
    /// there, and `.2` how far the end was the last time.
    End(Key, u8, f64),
    /// Bring row `.1` of the list with this key into view, placed as `.2` says; `.3` is how many
    /// layouts it has had to find the row built.
    Row(Key, usize, Align, u8),
    /// Bring the current match of the search to the middle of the views around it; `.0` is how
    /// many layouts it has had to get there.
    Match(u8),
    /// Glide to bring this to the middle of its view.
    Centre(super::gliding::Centre),
}

/// A thumb held by the pointer.
#[derive(Clone, Copy)]
pub(crate) struct Grab {
    id: NodeId,
    axis: Axis,
    /// Where the pointer was along the axis when it took hold, and the offset then.
    start: f32,
    from: f64,
    /// How far the content moves for a px the thumb does.
    ratio: f64,
}

/// A scroll view settles in at most this many layouts that ask for the next.
const ROW_TRIES: u8 = 8;

pub(super) fn finite_non_neg(v: f64) -> f64 {
    if v.is_finite() && v > 0.0 { v } else { 0.0 }
}

fn finite_non_neg_f32(v: f32) -> f32 {
    if v.is_finite() && v > 0.0 { v } else { 0.0 }
}

impl RuntimeCore {
    // ---- What there is ----

    /// The nearest node at or above `i` that scrolls.
    pub(super) fn scroller_at_or_above(&self, mut i: usize) -> Option<usize> {
        loop {
            if self.nodes[i].scroll.is_some() {
                return Some(i);
            }
            i = self.frame_parent(i)?;
        }
    }

    /// The top left of what scrolls in a view: inside its border, in layout space.
    pub(super) fn origin_of(&self, si: usize) -> (f64, f64) {
        let n = &self.nodes[si];
        (
            f64::from(n.rect.x) + f64::from(n.border[3]),
            f64::from(n.rect.y) + f64::from(n.border[0]),
        )
    }

    /// Where the top left of node `c` is in the content of the scroll view `si` around it: from
    /// the top left of what scrolls, whatever the offset. A list between shifts its rows to where
    /// they belong in its length, and so does a view inside the one.
    pub(super) fn content_pos(&self, c: usize, si: usize) -> (f64, f64) {
        let r = self.nodes[c].rect;
        let (mut x, mut y) = (f64::from(r.x), f64::from(r.y));
        let mut at = self.nodes[c].parent;
        while let Some(p) = at {
            if p == si {
                if let Some(l) = &self.nodes[p].list {
                    y += l.shift;
                }
                break;
            }
            x += self.nodes[p].shift.0;
            y += self.nodes[p].shift.1;
            at = self.nodes[p].parent;
        }
        let (ox, oy) = self.origin_of(si);
        (x - ox, y - oy)
    }

    /// Makes the shift of node `i` what its offset, rubber-band overscroll, and list say.
    pub(super) fn refresh_shift(&mut self, i: usize) {
        let n = &mut self.nodes[i];
        let (mut x, mut y) = (0.0, 0.0);
        if let Some(sc) = &n.scroll {
            x = -(sc.x + sc.overscroll.0);
            y = -(sc.y + sc.overscroll.1);
        }
        if let Some(l) = &n.list {
            y += l.shift;
        }
        if n.shift != (x, y) {
            n.shift = (x, y);
            crate::keep::invalidate_shifted(&mut self.nodes, i);
        }
    }

    // ---- Moving ----

    /// Moves the view `si` to `(x, y)`, held to its content. True when that is not where it was.
    /// A move shows the bars, and lets a view that sticks to its end go, or take hold when the
    /// end is where it lands.
    pub(super) fn set_offset(&mut self, si: usize, x: f64, y: f64) -> bool {
        let n = &mut self.nodes[si];
        let stick = n.props.scroll.stick;
        let Some(sc) = n.scroll.as_mut() else {
            return false;
        };
        // An offset that is no number keeps the one there is.
        let nx = if x.is_finite() { x } else { sc.x }.clamp(0.0, sc.max_x);
        let ny = if y.is_finite() { y } else { sc.y }.clamp(0.0, sc.max_y);
        if (nx - sc.x).abs() < 1e-9 && (ny - sc.y).abs() < 1e-9 {
            return false;
        }
        sc.x = nx;
        sc.y = ny;
        // Whatever moved the view other than the glide itself takes it over.
        if !self.gliding {
            sc.glide = None;
            self.centres.clear();
        }
        if !self.theme.scrollbar.on_scroll_only || sc.grab.is_some() {
            sc.wake();
        }
        if stick {
            sc.stuck = sc.max_y - sc.y <= STICK_SLOP;
        }
        sc.arriving = false;
        self.bars_fading = true;
        self.refresh_shift(si);
        self.list = None;
        self.settle_stale = true;
        true
    }

    /// The wheel scrolled by `(dx, dy)` over the view `i`: along the axes it scrolls, as far as
    /// it can. False when it could not move at all, so the wheel goes to the view around it.
    pub(super) fn wheel_scroll(&mut self, i: usize, dx: f32, dy: f32, smooth: bool) -> bool {
        let dx = if dx.is_finite() { f64::from(dx) } else { 0.0 };
        let dy = if dy.is_finite() { f64::from(dy) } else { 0.0 };
        let props = self.nodes[i].props.scroll;
        let Some(sc) = self.nodes[i].scroll.as_deref() else {
            return false;
        };
        let bounce = props.bounce && !self.reduced;
        let (max_x, max_y) = (sc.max_x, sc.max_y);
        let (view_w, view_h) = (f64::from(sc.view.0), f64::from(sc.view.1));
        let (ov_x, ov_y) = sc.overscroll;
        // A view that glides goes on from where it is going, so that notches add up.
        let (bx, by) = match sc.glide.filter(|_| smooth) {
            Some(g) => g.to,
            None => (sc.x, sc.y),
        };
        // The wheel counts in how far the content moves; the offset goes the other way.
        let (delta_x, delta_y) = (
            if props.x { -dx } else { 0.0 },
            if props.y { -dy } else { 0.0 },
        );
        if smooth {
            let mut x = (bx + delta_x).clamp(0.0, max_x);
            let mut y = (by + delta_y).clamp(0.0, max_y);
            if props.snap_x_tenths > 0 && delta_x != 0.0 {
                let step = props.snap_x();
                let snapped = snap_offset(x, step, max_x);
                x = if (snapped - bx).abs() < 1e-6 {
                    snap_offset(bx + delta_x.signum() * step, step, max_x)
                } else {
                    snapped
                };
            }
            if props.snap_y_tenths > 0 && delta_y != 0.0 {
                let step = props.snap_y();
                let snapped = snap_offset(y, step, max_y);
                y = if (snapped - by).abs() < 1e-6 {
                    snap_offset(by + delta_y.signum() * step, step, max_y)
                } else {
                    snapped
                };
            }
            if (x - bx).abs() < 1e-9 && (y - by).abs() < 1e-9 {
                return false;
            }
            self.glide_to(i, x, y);
            if let Some(sc) = self.nodes[i].scroll.as_deref_mut() {
                sc.wake();
                self.bars_fading = true;
            }
            return true;
        }
        let step_axis = |cur: f64, ov: f64, delta: f64, max: f64, dim: f64, can: bool| {
            if !can || delta == 0.0 {
                return (cur, ov, false);
            }
            let mut rem = delta;
            if ov != 0.0 {
                let raw = unrubber_band(ov, dim) + rem;
                if raw.signum() == ov.signum() && raw.abs() > 1e-6 {
                    return (cur, rubber_band(raw, dim), true);
                }
                rem = raw;
            }
            let target = cur + rem;
            if target < 0.0 {
                if bounce && max > 0.0 {
                    return (0.0, rubber_band(target, dim), true);
                }
                return (0.0, 0.0, cur > 1e-9 || ov != 0.0);
            }
            if target > max {
                if bounce && max > 0.0 {
                    return (max, rubber_band(target - max, dim), true);
                }
                return (max, 0.0, (max - cur).abs() > 1e-9 || ov != 0.0);
            }
            (target, 0.0, (target - cur).abs() > 1e-9 || ov != 0.0)
        };
        let (nx, new_ov_x, moved_x) = step_axis(bx, ov_x, delta_x, max_x, view_w, props.x);
        let (ny, new_ov_y, moved_y) = step_axis(by, ov_y, delta_y, max_y, view_h, props.y);
        if !moved_x && !moved_y {
            return false;
        }
        let off_moved = self.set_offset(i, nx, ny);
        let ov_changed = (new_ov_x - ov_x).abs() > 1e-9 || (new_ov_y - ov_y).abs() > 1e-9;
        let has_ov = new_ov_x != 0.0 || new_ov_y != 0.0;
        let has_snap = (props.snap_x_tenths > 0 && moved_x) || (props.snap_y_tenths > 0 && moved_y);
        if let Some(sc) = self.nodes[i].scroll.as_deref_mut() {
            sc.wake();
            if ov_changed || has_ov {
                sc.overscroll = (new_ov_x, new_ov_y);
                sc.overscroll_vel = (0.0, 0.0);
                sc.overscroll_hold = if has_ov { OVERSCROLL_HOLD_SECS } else { 0.0 };
                sc.glide = None;
                self.bars_fading = true;
            }
            if has_snap && !has_ov {
                sc.snap_hold = SNAP_HOLD_SECS;
            } else {
                sc.snap_hold = 0.0;
            }
        }
        if ov_changed {
            self.refresh_shift(i);
            self.list = None;
        }
        if has_ov || has_snap {
            self.glides = true;
        }
        off_moved || ov_changed || has_ov
    }

    /// Brings the layout up to date after something moved a view, and tests again what the
    /// pointer is over, as the content under it has moved.
    pub(super) fn after_scroll(&mut self) {
        self.ensure_layout();
        if let Some(p) = self.pointer {
            let path = self.hover_path_at(p);
            self.follow(&path);
            self.tell_pointer(&path, p, false);
        }
    }

    /// A key that scrolls, with the focus at `from`: the nearest view around it that can move
    /// that way does.
    pub(super) fn scroll_key(&mut self, from: usize, ev: &KeyEvent) -> bool {
        let page = |view: f32| f64::from(view) * PAGE;
        let key = match ev.key.as_str() {
            " " => "Space",
            k => k,
        };
        let mut at = Some(from);
        while let Some(i) = at {
            at = self.frame_parent(i);
            let props = self.nodes[i].props.scroll;
            let Some(sc) = self.nodes[i].scroll.as_deref() else {
                continue;
            };
            let smooth = props.smooth && !self.reduced;
            let (x, y) = match sc.glide.filter(|_| smooth) {
                Some(g) => g.to,
                None => (sc.x, sc.y),
            };
            let step_x = if props.snap_x_tenths > 0 {
                props.snap_x()
            } else {
                LINE
            };
            let step_y = if props.snap_y_tenths > 0 {
                props.snap_y()
            } else {
                LINE
            };
            let to = match (key, ev.mods.shift) {
                ("ArrowDown", _) if props.y => (x, y + step_y),
                ("ArrowUp", _) if props.y => (x, y - step_y),
                ("ArrowRight", _) if props.x => (x + step_x, y),
                ("ArrowLeft", _) if props.x => (x - step_x, y),
                ("PageDown", _) | ("Space", false) if props.y => (x, y + page(sc.view.1)),
                ("PageUp", _) | ("Space", true) if props.y => (x, y - page(sc.view.1)),
                ("Home", _) if props.y => (x, 0.0),
                ("End", _) if props.y => (x, sc.max_y),
                ("Home", _) if props.x => (0.0, y),
                ("End", _) if props.x => (sc.max_x, y),
                _ => continue,
            };
            let tx = snap_offset(to.0, props.snap_x(), sc.max_x);
            let ty = snap_offset(to.1, props.snap_y(), sc.max_y);
            if smooth {
                if (tx - x).abs() < 1e-9 && (ty - y).abs() < 1e-9 {
                    continue;
                }
                self.glide_to(i, tx, ty);
                self.after_scroll();
                return true;
            }
            if self.set_offset(i, tx, ty) {
                self.after_scroll();
                return true;
            }
        }
        false
    }

    /// Moves the scroll view with this key by `(dx, dy)` px, positive going further into its
    /// content (down, and right), as the wheel and the keys do. False when there is no such view
    /// or it could not move.
    pub fn scroll_by(&mut self, key: &str, dx: f32, dy: f32) -> bool {
        self.ensure_layout();
        let Some(i) = self
            .find_key(key)
            .filter(|&i| self.nodes[i].scroll.is_some())
        else {
            return false;
        };
        let dx = if dx.is_finite() { f64::from(dx) } else { 0.0 };
        let dy = if dy.is_finite() { f64::from(dy) } else { 0.0 };
        let sc = self.nodes[i].scroll.as_deref().expect("a view");
        let moved = self.set_offset(i, sc.x + dx, sc.y + dy);
        self.after_scroll();
        moved
    }

    /// Takes the scroll view with this key to its end, and, if it sticks to it, makes it hold on
    /// again. False when there is no such view.
    pub fn scroll_to_end(&mut self, key: &str) -> bool {
        self.ensure_layout();
        let Some(i) = self
            .find_key(key)
            .filter(|&i| self.nodes[i].scroll.is_some())
        else {
            return false;
        };
        self.scroll_node_to_end(i);
        self.request_scroll(ReqKind::End(Key::from(key), 0, f64::NAN));
        self.after_scroll();
        true
    }

    fn scroll_node_to_end(&mut self, i: usize) {
        let sc = self.nodes[i].scroll.as_deref().expect("a view");
        let (x, end) = (sc.x, sc.max_y);
        self.set_offset(i, x, end);
        if self.nodes[i].props.scroll.stick
            && let Some(sc) = self.nodes[i].scroll.as_mut()
        {
            sc.stuck = true;
            sc.arriving = true;
        }
    }

    /// What the scroll view with this key shows: its offset, the size of its content and of its
    /// view, and whether it is at its end.
    pub fn scroll_state(&mut self, key: &str) -> Option<ScrollState> {
        self.ensure_layout();
        let i = self.find_key(key)?;
        let sc = self.nodes[i].scroll.as_deref()?;
        Some(sc.state(self.nodes[i].props.scroll))
    }

    /// What the keyed scroll views show now, for a view to ask about (`Cx::scroll`).
    pub(super) fn scroll_snapshot(&self) -> Vec<(Key, ScrollState, bool)> {
        self.nodes
            .iter()
            .filter(|n| !n.leaving)
            .filter_map(|n| {
                let key = n.props.key.clone()?;
                let sc = n.scroll.as_deref()?;
                Some((key, sc.state(n.props.scroll), n.rtl))
            })
            .collect()
    }

    /// Tells `on_scroll` what a scroll view shows now, where that is not what it was last told,
    /// and the view that asked about a scroll view (`Cx::scroll`) that its answer has changed.
    /// True when a handler ran or the view is to run again, which asks for another pass.
    pub(super) fn report_scrolls(&mut self) -> bool {
        let mut told = Vec::new();
        for &i in &self.stateful {
            let n = &mut *self.nodes[i];
            if n.leaving {
                continue;
            }
            let (Some(h), Some(sc)) = (n.props.on_scroll.clone(), n.scroll.as_deref_mut()) else {
                continue;
            };
            let now = sc.state(n.props.scroll);
            if sc.reported != Some(now) {
                sc.reported = Some(now);
                told.push((h, now));
            }
        }
        let mut changed = !told.is_empty();
        for (h, now) in told {
            self.act(|s, a| h(s, a, now));
        }
        changed |= self.report_rows();
        if !self.scroll_asks.is_empty() {
            let now = self.scroll_snapshot();
            let moved = self.scroll_asks.iter().any(|a| {
                let found = now.iter().find(|(k, ..)| k.as_str() == a.key);
                a.answer.read(found) != a.answer
            });
            if moved {
                self.view_asked();
                changed = true;
            }
        }
        changed
    }

    /// Tells `on_visible_rows` which rows its list has built, and `on_rows_in_view` which rows
    /// show in its view, where that is not what it was last told. A list whose rows are not
    /// built yet, or whose view is not laid out yet, is not told. True when a handler ran.
    fn report_rows(&mut self) -> bool {
        let mut told = Vec::new();
        for &li in &self.stateful {
            let n = &self.nodes[li];
            if n.leaving {
                continue;
            }
            let (Some(spec), Some(st)) = (n.props.list.as_ref(), n.list.as_deref()) else {
                continue;
            };
            if spec.on_rows.is_none() && spec.on_shown.is_none() {
                continue;
            }
            let (built, shown) = if spec.count == 0 {
                ((0, 0), Some((0, 0)))
            } else if st.idx.is_empty() {
                continue;
            } else {
                let shown = spec.on_shown.as_ref().and_then(|_| self.rows_shown(li));
                ((st.first, st.last.min(spec.count)), shown)
            };
            let (on_rows, on_shown) = (spec.on_rows.clone(), spec.on_shown.clone());
            let st = self.nodes[li].list.as_deref_mut().expect("a list");
            if let Some(h) = on_rows
                && st.told != Some(built)
            {
                st.told = Some(built);
                told.push((h, built));
            }
            if let (Some(h), Some(now)) = (on_shown, shown)
                && st.shown_told != Some(now)
            {
                st.shown_told = Some(now);
                told.push((h, now));
            }
        }
        let changed = !told.is_empty();
        for (h, (first, last)) in told {
            self.act(|s, a| h(s, a, first..last));
        }
        changed
    }

    /// The rows of the list `li` that intersect its view, by where they are laid
    /// out; `None` while the scroll view it is in has no height yet.
    fn rows_shown(&self, li: usize) -> Option<(usize, usize)> {
        if let Some(si) = self.scroller_at_or_above(li) {
            let sc = self.nodes[si].scroll.as_deref()?;
            if sc.view.1 <= 0.0 {
                return None;
            }
        }
        let st = self.nodes[li].list.as_deref()?;
        let h = &st.heights;
        let (v0, v1) = self.view_span(li);
        if v1 <= 0.0 || v0 >= h.total() {
            return Some((0, 0));
        }
        let mut first = h.row_at(v0);
        if h.offset(first) + h.height(first) <= v0 {
            first += 1;
        }
        let edge = h.row_at(v1);
        let last = edge + usize::from(h.offset(edge) < v1);
        Some(if first < last { (first, last) } else { (0, 0) })
    }

    /// Where the scroll view with this key is, `(x, y)` from the top left of its content.
    pub fn scroll_offset(&mut self, key: &str) -> Option<(f32, f32)> {
        self.ensure_layout();
        let i = self.find_key(key)?;
        let sc = self.nodes[i].scroll.as_deref()?;
        Some((sc.x as f32, sc.y as f32))
    }

    /// How far the scroll view with this key can go: `(x, y)` past the top left.
    pub fn scroll_extent(&mut self, key: &str) -> Option<(f32, f32)> {
        self.ensure_layout();
        let i = self.find_key(key)?;
        let sc = self.nodes[i].scroll.as_deref()?;
        Some((sc.max_x as f32, sc.max_y as f32))
    }

    // ---- Requests ----

    /// Asks for a scroll to be done once the layout has what it names.
    pub(super) fn request_scroll(&mut self, kind: ReqKind) {
        self.scroll_reqs.push(ScrollReq { kind });
        self.settle_stale = true;
    }

    /// Scrolls every view around node `i` as little as it takes to bring it into view, with a
    /// margin of the theme's `s2` at the edge it comes in by. With `glide` the views glide there
    /// (`glide_to`); an outer view aims at where the node will be once the views inside it
    /// have arrived.
    pub(super) fn bring_into_view(&mut self, i: usize, glide: bool) {
        // Under reduced motion a glide is a jump (`glide_to`), already seen by the views out.
        let glide = glide && !self.reduced;
        let margin = f64::from(self.theme.spacing.s2);
        let (w, h) = (
            f64::from(self.nodes[i].rect.w),
            f64::from(self.nodes[i].rect.h),
        );
        // How far the node will still move in the content of the next view out, as the views
        // inside it glide to where they are going.
        let mut ahead = (0.0, 0.0);
        let mut at = self.frame_parent(i);
        while let Some(si) = at {
            at = self.frame_parent(si);
            let props = self.nodes[si].props.scroll;
            let Some(sc) = self.nodes[si].scroll.as_deref() else {
                continue;
            };
            let (cx, cy) = self.content_pos(i, si);
            let (cx, cy) = (cx + ahead.0, cy + ahead.1);
            let x = if props.x {
                into_view(sc.x, f64::from(sc.view.0), cx, w, margin)
            } else {
                sc.x
            };
            let y = if props.y {
                into_view(sc.y, f64::from(sc.view.1), cy, h, margin)
            } else {
                sc.y
            };
            if glide {
                let (x, y) = (x.clamp(0.0, sc.max_x), y.clamp(0.0, sc.max_y));
                ahead.0 -= x - sc.x;
                ahead.1 -= y - sc.y;
                self.glide_to(si, x, y);
            } else {
                self.set_offset(si, x, y);
            }
        }
    }

    /// Does what the handlers asked, now that there is a layout. True when it needs another
    /// (a row to be found built).
    fn resolve_requests(&mut self) -> bool {
        if self.scroll_reqs.is_empty() {
            return false;
        }
        let mut waiting = Vec::new();
        let mut again = false;
        for req in std::mem::take(&mut self.scroll_reqs) {
            match req.kind {
                ReqKind::Into(key, glide) => {
                    // The view has run since the request: an element it has not is not coming.
                    if let Some(i) = self.find_key(key.as_str()) {
                        self.bring_into_view(i, glide);
                    }
                }
                ReqKind::IntoNode(id) => {
                    if let Some(i) = self.index_of(id) {
                        self.bring_into_view(i, false);
                    }
                }
                ReqKind::End(key, tries, seen) => {
                    // What is not measured yet is guessed, so the end moves as rows are built:
                    // it is asked for again until the view is at an end that held still.
                    if let Some(i) = self.find_key(key.as_str())
                        && let Some(sc) = self.nodes[i].scroll.as_deref()
                    {
                        let max = sc.max_y;
                        if !(sc.at_end() && max == seen) && tries < ROW_TRIES {
                            self.scroll_node_to_end(i);
                            waiting.push(ScrollReq {
                                kind: ReqKind::End(key, tries + 1, max),
                            });
                            again = true;
                        }
                    }
                }
                ReqKind::Match(tries) => {
                    match self.reveal_match_step() {
                        // Its row is a placeholder that comes with a later frame: keep the
                        // request only while placeholders are pending, without forcing extra
                        // settle passes after the frame's row budget is spent.
                        None if self.rows_pending => waiting.push(ScrollReq {
                            kind: ReqKind::Match(tries),
                        }),
                        Some(true) if tries < ROW_TRIES => {
                            waiting.push(ScrollReq {
                                kind: ReqKind::Match(tries + 1),
                            });
                            again = true;
                        }
                        None | Some(_) => {}
                    }
                }
                ReqKind::Centre(what) => self.start_centre(what),
                ReqKind::Row(key, row, align, tries) => {
                    if self.scroll_to_row_step(&key, row, align) && tries < ROW_TRIES {
                        waiting.push(ScrollReq {
                            kind: ReqKind::Row(key, row, align, tries + 1),
                        });
                        again = true;
                    }
                }
            }
        }
        self.scroll_reqs.extend(waiting);
        again
    }

    // ---- After a layout ----

    /// Sizes the content of every scroll view, holds its offset to it, keeps it at its end or on
    /// what was being read, does what was asked, and tells which rows of the lists are wanted.
    /// True when another layout (or rows built) is needed to get it right.
    pub(super) fn settle(&mut self) -> bool {
        let with = |state: fn(&Node) -> bool| -> Vec<usize> {
            let has = |&i: &usize| state(&self.nodes[i]);
            self.stateful.iter().copied().filter(has).collect()
        };
        let lists = with(|n| n.list.is_some());
        let views = with(|n| n.scroll.is_some());
        let mut again = false;
        for &li in &lists {
            again |= self.measure_rows(li);
        }
        // A list that is not as long as it was laid out leaves the extent of what is around it
        // out of date until the next layout: what is read must not be cut short by it.
        let stale = again;
        for &si in &views {
            self.settle_view(si, stale);
        }
        // A caret that moved is brought into view of the field it is in.
        if !stale {
            self.reveal_carets();
        }
        // What was asked for is met against a layout that has the rows as they are measured.
        if !stale {
            again |= self.resolve_requests();
            if self.reduced && !self.centres.is_empty() {
                again |= self.update_centres();
            }
        }
        for &si in &views {
            self.pick_anchor(si);
        }
        for &li in &lists {
            if self.wants_rows(li) || self.wants_more_rows(li) {
                self.rows_wanted = true;
                again = true;
            }
        }
        if !again {
            for &si in &views {
                let waits = |&li: &usize| {
                    self.has_placeholders(li) && self.y_scroller_above(li) == Some(si)
                };
                if self.nodes[si]
                    .scroll
                    .as_deref()
                    .is_some_and(|sc| sc.arriving)
                    && !lists.iter().any(waits)
                {
                    self.nodes[si]
                        .scroll
                        .as_deref_mut()
                        .expect("a view")
                        .arriving = false;
                }
            }
        }
        again
    }

    /// Sizes the view `si`, and moves its offset where the layout says it should be.
    fn settle_view(&mut self, si: usize, stale: bool) {
        let (ox, oy) = self.origin_of(si);
        let n = &self.nodes[si];
        let (r, b, p) = (n.rect, n.border, n.padding);
        let props = n.props.scroll;
        let view = (
            finite_non_neg_f32(r.w - b[1] - b[3]),
            finite_non_neg_f32(r.h - b[0] - b[2]),
        );
        let by_rows = n.list.as_ref().filter(|_| props.y);
        let mut content = (
            0.0_f64,
            by_rows.map_or(0.0, |l| finite_non_neg(l.heights.total())),
        );
        let known = n.scroll.as_deref().and_then(|sc| sc.extent);
        let mut lasts = true;
        if let Some((_, extent)) = known.filter(|&(placed, _)| placed == self.placed) {
            content = extent;
        } else {
            for &c in &n.children {
                let cn = &self.nodes[c];
                if cn.leaving || cn.props.overlay.is_some() {
                    continue;
                }
                let right = f64::from(cn.rect.right() + cn.margin.right) - ox;
                if right.is_finite() {
                    content.0 = content.0.max(right);
                }
                if by_rows.is_none() {
                    // A list is as long as its rows are together, which is not the length it was laid
                    // out with when a row was measured since: what is read goes by the length it has.
                    let bottom = match cn
                        .list
                        .as_deref()
                        .filter(|_| super::rows::sized_by_rows(&cn.props))
                    {
                        Some(l) => {
                            lasts = false;
                            let edge =
                                cn.props.pad.y() + 2.0 * cn.props.border.map_or(0.0, |(w, _)| w);
                            f64::from(cn.rect.y) + l.heights.total() + f64::from(edge)
                        }
                        None => f64::from(cn.rect.bottom()),
                    };
                    let end = bottom + f64::from(cn.margin.bottom) - oy;
                    if end.is_finite() {
                        content.1 = content.1.max(end);
                    }
                }
            }
        }
        let extent = (lasts && by_rows.is_none()).then_some((self.placed, content));
        content.0 = finite_non_neg(content.0 + f64::from(p[1]));
        content.1 = finite_non_neg(
            content.1
                + if by_rows.is_some() {
                    f64::from(p[0] + p[2])
                } else {
                    f64::from(p[2])
                },
        );
        let max_x = if props.x {
            finite_non_neg(content.0 - f64::from(view.0))
        } else {
            0.0
        };
        let max_y = if props.y {
            finite_non_neg(content.1 - f64::from(view.1))
        } else {
            0.0
        };

        let held = self.drag_holds(si);
        let sc = self.nodes[si].scroll.as_deref().expect("a view");
        let reach = if stale { f64::INFINITY } else { max_y };
        let mut x = sc.x.clamp(0.0, max_x);
        // What a drag holds is followed from where the view was, not from where a content that
        // got shorter leaves it.
        let mut y = if held { sc.y } else { sc.y.clamp(0.0, reach) };
        let follows = props.stick && sc.stuck;
        let mut shift_y = 0.0;
        if (held || !follows && y > 0.0)
            && let Some(a) = sc.anchor
        {
            // What was being read moved: the offset goes with it. A row of a list that is not
            // built any more is where the list's heights put it.
            let by_list = a.row.and_then(|(lid, row)| {
                let li = self.index_of(lid)?;
                let l = self.nodes[li].list.as_deref()?;
                Some(self.stack_origin(li, si) + l.heights.offset(row))
            });
            let now = by_list.or_else(|| self.index_of(a.id).map(|ci| self.content_pos(ci, si).1));
            if let Some(now) = now
                && now.is_finite()
                && a.y.is_finite()
                && (now - a.y).abs() > 1e-4
            {
                let old = y;
                y = (y + now - a.y).clamp(0.0, reach);
                shift_y = y - old;
            }
        }
        y = y.clamp(0.0, reach);
        // Text is being selected in it: when its end goes on, it stays on that text, unless it is
        // still on its way to the end it was asked for.
        let let_go =
            held && follows && !sc.arriving && (max_y > sc.max_y || max_y - y > STICK_SLOP);
        let mut stuck = sc.stuck && !let_go;
        if follows && !let_go {
            (y, shift_y) = (max_y, 0.0);
        }
        // Under a drag, content that grows by less than a px at a time must not take hold again
        // at each step and pull the text along.
        let near = if held { 0.01 } else { 0.5 };
        if props.stick && !stale && max_y - y < near {
            stuck = true;
        }
        if !props.x {
            x = 0.0;
        } else if self.nodes[si].rtl && sc.view == (0.0, 0.0) {
            // Content that runs from the right starts at its right end.
            x = max_x;
        }
        let sc = self.nodes[si].scroll.as_deref_mut().expect("a view");
        sc.extent = extent;
        if shift_y != 0.0
            && let Some(g) = sc.glide.as_mut()
        {
            g.to.1 = (g.to.1 + shift_y).clamp(0.0, reach);
        }
        let changed = sc.x != x
            || sc.y != y
            || sc.max_y != max_y
            || sc.max_x != max_x
            || sc.view != view
            || sc.content != (content.0 as f32, content.1 as f32);
        (sc.x, sc.y, sc.stuck) = (x, y, stuck);
        (sc.max_x, sc.max_y) = (max_x, max_y);
        sc.view = view;
        sc.content = (content.0 as f32, content.1 as f32);
        if changed {
            self.list = None;
        }
        self.refresh_shift(si);
        if let_go {
            self.drag_let_go(si);
        }
    }

    /// Notes the first element whose top is in view, for the next layout to keep in place; in a
    /// view that text is being selected in, the text the pointer is at.
    pub(super) fn pick_anchor(&mut self, si: usize) {
        if let Some((id, y)) = self.drag_anchor(si) {
            let sc = self.nodes[si].scroll.as_deref_mut().expect("a view");
            sc.anchor = Some(Anchor { id, y, row: None });
            self.drag_anchored = true;
            return;
        }
        let (_, oy) = self.origin_of(si);
        let sc = self.nodes[si].scroll.as_deref().expect("a view");
        let (top, bottom) = (sc.y, sc.y + f64::from(sc.view.1));
        let acc = self.nodes[si].list.as_ref().map_or(0.0, |l| l.shift);
        let mut column = sc.column.filter(|&(placed, ..)| placed == self.placed);
        let found = self.find_anchor(si, acc, top, bottom, oy, &mut column);
        let sc = self.nodes[si].scroll.as_deref_mut().expect("a view");
        sc.anchor = found.map(|(id, y, row)| Anchor { id, y, row });
        sc.column = column;
    }

    /// A drag that is over keeps nothing in place any more: its views note what is read in them
    /// as any other does. For before the view runs or anything is laid out again: the nodes are
    /// then still where they were when the offsets were settled.
    pub(super) fn drop_drag_anchors(&mut self) {
        if !std::mem::take(&mut self.drag_anchored) {
            return;
        }
        for si in 0..self.nodes.len() {
            if self.nodes[si].scroll.is_none() {
                continue;
            }
            if self.drag_holds(si) {
                self.drag_anchored = true;
            } else {
                self.pick_anchor(si);
            }
        }
    }

    /// How many children of `parent` end above `top`, when each child ends no higher than the one
    /// before: what a long column scrolled far down is not walked for again in each frame.
    fn above(
        &self,
        parent: usize,
        acc: f64,
        top: f64,
        oy: f64,
        column: &mut Option<(u64, usize, bool)>,
    ) -> usize {
        const LONG: usize = 64;
        let children = &self.nodes[parent].children;
        if children.len() < LONG {
            return 0;
        }
        let end = |&c: &usize| {
            let r = self.nodes[c].rect;
            f64::from(r.y) + acc - oy + f64::from(r.h)
        };
        let ordered = match *column {
            Some((_, of, ordered)) if of == parent => ordered,
            _ => {
                let ordered = children.is_sorted_by(|a, b| end(a) <= end(b));
                *column = Some((self.placed, parent, ordered));
                ordered
            }
        };
        if ordered {
            children.partition_point(|c| end(c) <= top)
        } else {
            0
        }
    }

    #[allow(clippy::type_complexity)]
    fn find_anchor(
        &self,
        parent: usize,
        acc: f64,
        top: f64,
        bottom: f64,
        oy: f64,
        column: &mut Option<(u64, usize, bool)>,
    ) -> Option<(NodeId, f64, Option<(NodeId, usize)>)> {
        let skip = self.above(parent, acc, top, oy, column);
        let list = self.nodes[parent].list.as_deref();
        // A row that is only a placeholder is not what is read: it is left to the first built row
        // that shows, so that its being built does not move that row.
        let mut stand_in = None;
        for (k, &c) in self.nodes[parent].children.iter().enumerate().skip(skip) {
            let n = &self.nodes[c];
            if n.leaving {
                continue;
            }
            let y = f64::from(n.rect.y) + acc - oy;
            let end = y + f64::from(n.rect.h);
            if end <= top || y >= bottom {
                continue;
            }
            // A row that reaches into the view is what is read, whatever is in it.
            if let Some(l) = list
                && let Some(&row) = l.idx.get(k)
            {
                let found = Some((n.id, y, Some((self.nodes[parent].id, row))));
                if !l.placeholders.contains(&row) {
                    return found;
                }
                stand_in = stand_in.or(found);
                continue;
            }
            if y >= top && n.list.is_none() {
                return Some((n.id, y, None));
            }
            // It starts above the view and reaches into it: look for what is in it.
            if let Some(found) = self.find_anchor(c, acc + n.shift.1, top, bottom, oy, column) {
                return Some(found);
            }
        }
        stand_in
    }

    // ---- Bars ----

    /// The pointer is over `path`: the bar under it is the one active, and the view it is in
    /// shows its bars.
    pub(super) fn bar_hover(&mut self, path: &[usize], p: Point) {
        for k in 0..self.stateful.len() {
            let i = self.stateful[k];
            if self.nodes[i].scroll.is_none() {
                continue;
            }
            let tb = &self.theme_at(i).scrollbar;
            let over = if path.contains(&i) {
                self.bar_at(i, p, tb)
            } else {
                None
            };
            let sc = self.nodes[i].scroll.as_deref_mut().expect("a view");
            if sc.over != over {
                sc.over = over;
                if let Some(ax) = sc.grab.or(over) {
                    sc.hover_axis = Some(ax);
                }
                if over.is_some() {
                    sc.wake();
                }
                if self.reduced {
                    let active = sc.grab.or(sc.over).is_some();
                    sc.hover_t = if active { 1.0 } else { 0.0 };
                    if !active {
                        sc.hover_axis = None;
                    }
                }
                self.bars_fading = true;
                self.list = None;
            }
        }
    }

    /// The axis of the bar of view `i` that is under `p`, if it shows.
    fn bar_at(&self, i: usize, p: Point, tb: &crate::theme::Scrollbar) -> Option<Axis> {
        let hit = self.bar_hit(i, p, tb)?;
        Some(hit.0.axis)
    }

    /// The bar of view `i` under `p`, and whether the thumb is.
    fn bar_hit(
        &self,
        i: usize,
        p: Point,
        tb: &crate::theme::Scrollbar,
    ) -> Option<(crate::scroll::Bar, bool)> {
        let n = &self.nodes[i];
        let sc = n.scroll.as_deref()?;
        if sc.alpha(tb) <= 0.0 {
            return None;
        }
        let rect = self.on_screen(i);
        [Axis::Y, Axis::X].into_iter().find_map(|axis| {
            let [x, y] = bars(rect, sc, n.props.scroll, tb, Some((axis, 1.0)), n.rtl);
            let bar = match axis {
                Axis::X => x,
                Axis::Y => y,
            }?;
            bar.track.contains(p).then(|| (bar, bar.thumb.contains(p)))
        })
    }

    /// The button went down at `p`: on a bar it takes hold of the thumb or pages toward the
    /// point. True when it was on one.
    pub(super) fn bar_press(&mut self, path: &[usize], p: Point) -> bool {
        for &i in path.iter().rev() {
            let tb = &self.theme_at(i).scrollbar;
            let Some((bar, on_thumb)) = self.bar_hit(i, p, tb) else {
                continue;
            };
            let sc = self.nodes[i].scroll.as_deref().expect("a view");
            let id = self.nodes[i].id;
            let (x, y) = (sc.x, sc.y);
            let axis = bar.axis;
            let mut grab = None;
            if on_thumb {
                let from = sc.offset(axis);
                let ratio = if bar.travel > 0.0 {
                    sc.max(axis) / f64::from(bar.travel)
                } else {
                    0.0
                };
                let start = match axis {
                    Axis::X => p.x,
                    Axis::Y => p.y,
                };
                grab = Some(Grab {
                    id,
                    axis,
                    start,
                    from,
                    ratio,
                });
                let sc = self.nodes[i].scroll.as_deref_mut().expect("a view");
                sc.grab = Some(axis);
                sc.hover_axis = Some(axis);
                if self.reduced {
                    sc.hover_t = 1.0;
                }
                sc.wake();
                self.bars_fading = true;
                self.list = None;
            } else {
                // A press on the track pages toward it.
                let (before, view) = match axis {
                    Axis::X => (p.x < bar.thumb.x, sc.view.0),
                    Axis::Y => (p.y < bar.thumb.y, sc.view.1),
                };
                let step = f64::from(view) * PAGE * if before { -1.0 } else { 1.0 };
                match axis {
                    Axis::X => self.set_offset(i, x + step, y),
                    Axis::Y => self.set_offset(i, x, y + step),
                };
            }
            self.press = Some(Press {
                bar: grab,
                ..Press::default()
            });
            return true;
        }
        false
    }

    /// The pointer moved with a thumb held: the content goes the thumb's way.
    pub(super) fn bar_drag(&mut self, p: Point) {
        let Some(g) = self.press.as_ref().and_then(|p| p.bar) else {
            return;
        };
        let Some(i) = self.index_of(g.id) else {
            return;
        };
        let at = match g.axis {
            Axis::X => p.x,
            Axis::Y => p.y,
        };
        let v = g.from + f64::from(at - g.start) * g.ratio;
        let sc = self.nodes[i].scroll.as_deref().expect("a view");
        let (x, y) = match g.axis {
            Axis::X => (v, sc.y),
            Axis::Y => (sc.x, v),
        };
        if self.set_offset(i, x, y) {
            self.after_scroll();
        }
    }

    /// The button is up: no thumb is held.
    pub(super) fn bar_release(&mut self) {
        for &i in &self.stateful {
            if let Some(sc) = self.nodes[i].scroll.as_deref_mut()
                && sc.grab.take().is_some()
            {
                sc.wake();
                self.list = None;
                self.bars_fading = true;
            }
        }
    }

    /// Moves the bars' clock `dt` seconds on: hovered/grabbed bars ease their width, and bars
    /// nothing holds fade. True while any is still expanding, shrinking, or fading out.
    pub(super) fn step_bars(&mut self, dt: f32) -> bool {
        let tb = &self.theme.scrollbar;
        let reduced = self.reduced;
        let mut any = false;
        let mut hold = None;
        for &i in &self.stateful {
            let Some(sc) = self.nodes[i].scroll.as_deref_mut() else {
                continue;
            };
            let active = sc.grab.or(sc.over);
            if let Some(ax) = active {
                sc.hover_axis = Some(ax);
            }
            let goal = if active.is_some() { 1.0 } else { 0.0 };
            if (sc.hover_t - goal).abs() > 1e-4 {
                if reduced {
                    sc.hover_t = goal;
                } else {
                    let step = dt / BAR_EXPAND_SECS;
                    sc.hover_t = if goal > sc.hover_t {
                        (sc.hover_t + step).min(1.0)
                    } else {
                        (sc.hover_t - step).max(0.0)
                    };
                }
                if sc.hover_t <= 0.0 && active.is_none() {
                    sc.hover_axis = None;
                }
                self.list = None;
                any |= (sc.hover_t - goal).abs() > 1e-4;
            }
            if active.is_some() || !sc.fading(tb) {
                continue;
            }
            // Nothing changes on the screen until the hold is over: the window sleeps till then.
            let left = tb.hold - sc.idle;
            if left > dt {
                sc.idle += dt;
                hold = Some(hold.map_or(left - dt, |h: f32| h.min(left - dt)));
                continue;
            }
            sc.idle += dt;
            self.list = None;
            any |= sc.fading(tb);
        }
        self.bars_hold = hold;
        any
    }
}

#[cfg(test)]
mod tests {
    use crate::{Cx, El, Runtime, col, el};

    fn scroll_runtime() -> Runtime<()> {
        fn view(_: &(), _: &Cx) -> El<()> {
            col()
                .key("s")
                .size(200.0, 100.0)
                .scroll()
                .child(el().size(500.0, 400.0))
        }
        let mut rt = Runtime::new((), view, (400.0, 300.0), 1.0, false);
        rt.frame();
        rt
    }

    #[test]
    fn set_offset_keeps_the_offset_for_no_number() {
        let mut rt = scroll_runtime();
        let si = rt.core.find_key("s").expect("scroller");
        assert!(rt.core.set_offset(si, 40.0, 60.0));
        assert!(!rt.core.set_offset(si, f64::NAN, 60.0));
        assert!(!rt.core.set_offset(si, 40.0, f64::INFINITY));
        assert!(!rt.core.set_offset(si, f64::NEG_INFINITY, f64::NAN));
        let sc = rt.core.nodes[si].scroll.as_deref().unwrap();
        assert_eq!((sc.x, sc.y), (40.0, 60.0));
        assert_eq!(rt.core.nodes[si].shift, (-40.0, -60.0));
    }

    #[test]
    fn overscroll_bounce_resists_at_edge_springs_back_and_settles_idle() {
        fn view(_: &(), _: &Cx) -> El<()> {
            col()
                .key("s")
                .size(200.0, 100.0)
                .scroll_y()
                .overscroll_bounce()
                .child(el().size(200.0, 400.0))
        }
        let mut rt = Runtime::new((), view, (400.0, 300.0), 1.0, false);
        rt.frame();
        // Pull past top edge (positive dy pushes content down -> overscroll < 0).
        assert!(rt.wheel(50.0, 50.0, 0.0, 80.0));
        let si = rt.core.find_key("s").unwrap();
        let ov = rt.core.nodes[si].scroll.as_deref().unwrap().overscroll.1;
        assert!(ov < -10.0 && ov > -80.0, "resisted overscroll: {ov}");
        assert!(
            rt.core.nodes[si].shift.1 > 10.0,
            "shift reflects overscroll"
        );
        assert!(rt.is_animating());

        // Advance until bounce + scrollbar fade finish.
        for _ in 0..300 {
            if !rt.is_animating() {
                break;
            }
            rt.advance(1.0 / 60.0);
        }
        let sc = rt.core.nodes[si].scroll.as_deref().unwrap();
        assert_eq!(sc.overscroll, (0.0, 0.0));
        assert_eq!(rt.core.nodes[si].shift, (0.0, 0.0));
        assert!(!rt.is_animating(), "returns to 0 Hz idle after bounce");

        // Under reduced motion, overscroll does not engage at the edge.
        rt.set_reduced_motion(true);
        assert!(!rt.wheel(50.0, 50.0, 0.0, 80.0));
        let sc = rt.core.nodes[si].scroll.as_deref().unwrap();
        assert_eq!(sc.overscroll, (0.0, 0.0));
    }

    #[test]
    fn scroll_snap_y_settles_to_nearest_detent() {
        fn view(_: &(), _: &Cx) -> El<()> {
            col()
                .key("s")
                .size(200.0, 100.0)
                .scroll_y()
                .scroll_snap_y(100.0)
                .child(el().size(200.0, 500.0))
        }
        let mut rt = Runtime::new((), view, (400.0, 300.0), 1.0, false);
        rt.frame();
        // Scroll 65px down (past midpoint of 100px step) -> should snap to 100.0.
        assert!(rt.wheel(50.0, 50.0, 0.0, -65.0));
        let si = rt.core.find_key("s").unwrap();
        assert!((rt.core.nodes[si].scroll.as_deref().unwrap().y - 65.0).abs() < 1e-6);
        for _ in 0..300 {
            if !rt.is_animating() {
                break;
            }
            rt.advance(1.0 / 60.0);
        }
        let y = rt.core.nodes[si].scroll.as_deref().unwrap().y;
        assert!((y - 100.0).abs() < 0.01, "snapped to 100, got {y}");
        assert!(!rt.is_animating(), "returns to 0 Hz idle after snap");
    }

    #[test]
    fn smooth_scroll_glides_on_arrow_keys_and_snaps_when_reduced() {
        use crate::el::{KeyEvent, Mods};
        fn view(_: &(), _: &Cx) -> El<()> {
            col()
                .key("s")
                .size(200.0, 100.0)
                .scroll_y()
                .smooth_scroll()
                .focusable()
                .child(el().size(200.0, 500.0))
        }
        let mut rt = Runtime::new((), view, (400.0, 300.0), 1.0, false);
        rt.frame();
        rt.focus("s");
        let down = KeyEvent {
            key: "ArrowDown".into(),
            mods: Mods::default(),
        };
        assert!(rt.key_down(&down));
        let si = rt.core.find_key("s").unwrap();
        assert_eq!(rt.core.nodes[si].scroll.as_deref().unwrap().y, 0.0);
        assert!(rt.is_animating());
        rt.advance(1.0 / 60.0);
        let mid = rt.core.nodes[si].scroll.as_deref().unwrap().y;
        assert!(mid > 0.0 && mid < 40.0, "mid-glide y = {mid}");
        for _ in 0..300 {
            if !rt.is_animating() {
                break;
            }
            rt.advance(1.0 / 60.0);
        }
        assert!((rt.core.nodes[si].scroll.as_deref().unwrap().y - 40.0).abs() < 0.01);
        assert!(!rt.is_animating());

        // Under reduced motion, ArrowDown jumps immediately.
        rt.set_reduced_motion(true);
        assert!(rt.key_down(&down));
        assert!((rt.core.nodes[si].scroll.as_deref().unwrap().y - 80.0).abs() < 0.01);
    }

    #[test]
    fn bars_that_come_on_scroll_only_stay_away_until_the_wheel() {
        let shown = |rt: &Runtime<()>| {
            let si = rt.core.find_key("s").unwrap();
            let tb = &rt.theme().scrollbar;
            rt.core.nodes[si].scroll.as_deref().unwrap().alpha(tb) > 0.0
        };
        let mut rt = scroll_runtime();
        let rect = rt.core.on_screen(rt.core.find_key("s").unwrap());
        rt.pointer_move(rect.x + 50.0, rect.y + 50.0);
        assert!(
            shown(&rt),
            "the pointer brings them unless the theme says not"
        );

        let mut rt = scroll_runtime();
        let mut theme = rt.theme().clone();
        theme.scrollbar.on_scroll_only = true;
        rt.set_theme(theme);
        rt.frame();
        let si = rt.core.find_key("s").unwrap();
        rt.pointer_move(rect.x + 50.0, rect.y + 50.0);
        assert!(!shown(&rt), "the pointer alone");
        assert!(rt.core.set_offset(si, 0.0, 30.0));
        assert!(!shown(&rt), "the app moved the view");
        assert!(rt.wheel(rect.x + 50.0, rect.y + 50.0, 0.0, -20.0));
        assert!(shown(&rt), "a person scrolled");
    }

    #[test]
    fn scrollbar_hover_eases_width_and_settles_idle() {
        let mut rt = scroll_runtime();
        let si = rt.core.find_key("s").unwrap();
        let rect = rt.core.on_screen(si);
        let tb = rt.theme().scrollbar.clone();
        // Wake scrollbar via small scroll.
        assert!(rt.wheel(rect.x + 50.0, rect.y + 50.0, 0.0, -20.0));
        // Move pointer over the vertical bar along the right edge of the scroller.
        let bar_x = rect.right() - tb.inset - tb.width_active * 0.5;
        let bar_y = rect.y + tb.inset + 12.0;
        rt.pointer_move(bar_x, bar_y);
        assert_eq!(
            rt.core.nodes[si].scroll.as_deref().unwrap().over,
            Some(crate::scroll::Axis::Y)
        );
        rt.advance(0.06);
        let mid = rt.core.nodes[si].scroll.as_deref().unwrap().hover_t;
        assert!(mid > 0.1 && mid < 0.99, "mid expand = {mid}");
        rt.advance(0.10);
        let full = rt.core.nodes[si].scroll.as_deref().unwrap().hover_t;
        assert!((full - 1.0).abs() < 1e-4, "expanded = {full}");
        // Leave the bar -> shrinks smoothly back to 0 and fades to 0 Hz idle.
        rt.pointer_move(rect.x + 50.0, rect.y + 50.0);
        for _ in 0..300 {
            if !rt.is_animating() {
                break;
            }
            rt.advance(1.0 / 60.0);
        }
        let sc = rt.core.nodes[si].scroll.as_deref().unwrap();
        assert_eq!(sc.hover_t, 0.0);
        assert_eq!(sc.hover_axis, None);
        assert!(!rt.is_animating());
    }
}
