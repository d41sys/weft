//! The one light of a hover group (`El::hover_group`): of the items in it that light up under
//! the pointer, one shows its fill at a time, and the chosen item (`El::yield_fill`) gives its
//! own fill up while another has the light. Moved with the hover and the focus, with no view run.
//! Where the items `animate`, the light slides from the one to the next (`motion::Glow`). It does
//! so between items that are in no group too, when they are alike and near (`alike`): only the
//! way from one to the other differs then, not which of them show a fill.

use weft_base::BlendMode;

use super::RuntimeCore;
use crate::el::Role;
use crate::keep::{self, Node, NodeId};
use crate::motion::Glow;
use crate::paint;

/// No group, or no item with the light, in the scratch lists.
const NONE: u32 = u32::MAX;

/// Who has the light of a group: nobody, an item under the pointer, or one item in particular.
const BY_POINTER: u32 = u32::MAX - 1;

/// Whether nothing of node `n` is drawn over, cuts off or carries what is drawn under the items in
/// it, so that a light around `n` shows as one in it would. `item` is the one in it: a box that
/// clips, but not that, is no hindrance (the open part of a list that folds).
fn see_through(n: &Node, item: weft_base::Rect) -> bool {
    let p = &n.props;
    p.fill.is_none_or(|c| c.a <= 0.0)
        && p.gradient.is_none()
        && p.material.is_none()
        && p.backdrop_blur <= 0.0
        && (!n.clips() || holds(n.rect, item))
        && n.scroll.is_none()
        && n.shift == (0.0, 0.0)
        && unmoved(n)
}

/// Whether all of `item` is in `r`.
fn holds(r: weft_base::Rect, item: weft_base::Rect) -> bool {
    const ROUNDED: f32 = 0.6;
    item.x >= r.x - ROUNDED
        && item.y >= r.y - ROUNDED
        && item.x + item.w <= r.x + r.w + ROUNDED
        && item.y + item.h <= r.y + r.h + ROUNDED
}

/// Whether node `n` is drawn where the layout has it, as solid as it is.
fn unmoved(n: &Node) -> bool {
    let p = &n.props;
    let one = |s: weft_base::Point| s.x == 1.0 && s.y == 1.0;
    p.overlay.is_none()
        && p.opacity >= 1.0
        && p.blend == BlendMode::Normal
        && p.effect.is_none()
        && p.translate == weft_base::Point::ZERO
        && one(p.scale)
        && (p.rotate, p.rotate_x, p.rotate_y) == (0.0, 0.0, 0.0)
        && n.carried() == (0.0, 0.0)
}

/// How much of `item` the light at `light` is on, from 0 to 1.
fn covered(item: weft_base::Rect, light: weft_base::Rect) -> f32 {
    let over = |a: f32, len: f32, b: f32, other: f32| (a + len).min(b + other) - a.max(b);
    let w = over(item.x, item.w, light.x, light.w).max(0.0);
    let h = over(item.y, item.h, light.y, light.h).max(0.0);
    let whole = item.w * item.h;
    if whole > 0.0 {
        (w * h / whole).min(1.0)
    } else {
        0.0
    }
}

/// The fill of its own that item `n` shows at rest and has no `yield_fill` for: a wash, as of a
/// chosen row.
fn wash(n: &Node) -> Option<weft_base::Color> {
    let p = &n.props;
    p.fill.filter(|c| c.a > 0.0 && p.yield_fill.is_none())
}

/// The strongest wash that gives way to the light. A fill stronger than this is what the item is
/// (a solid button), and its words may not read without it.
const WASH: f32 = 0.5;

/// Whether the light can slide to or from item `n`: it has a motion, and no more than a wash of
/// its own. A handle between two items is not one of them: it lights up where it is, and the
/// light goes past it from the one to the other.
pub(super) fn slides(n: &Node) -> bool {
    let p = &n.props;
    p.role != Some(Role::Splitter)
        && p.animate.is_some()
        && wash(n).is_none_or(|c| c.a <= WASH)
        && p.gradient.is_none()
        && unmoved(n)
}

/// The nearest node around both `a` and `b` (either may be it), when all that is between it and
/// them is seen through.
fn shared_ground(nodes: &[Node], a: usize, b: usize) -> Option<usize> {
    let ends = [a, b];
    let mut at = ends;
    while at[0] != at[1] {
        // Parents come before their children: the later of the two is not around the other.
        let below = usize::from(at[1] > at[0]);
        let n = &nodes[at[below]];
        if !ends.contains(&at[below]) && !see_through(n, nodes[ends[below]].rect) {
            return None;
        }
        at[below] = n.parent?;
    }
    Some(at[0])
}

/// Whether item `n` is in no group and can hand its light on.
fn hands_on(n: &Node) -> bool {
    !n.grouped && !n.leaving && n.props.hover_fill.is_some() && slides(n)
}

/// How much of its hover fill item `n` shows now, from 0 (as at rest) to 1.
fn shown(n: &Node) -> f32 {
    let Some(now) = n.anim.as_deref().map(|a| a.fill()) else {
        return 0.0;
    };
    let laid = |c: Option<weft_base::Color>| {
        c.map_or([0.0; 4], |c| [c.r * c.a, c.g * c.a, c.b * c.a, c.a])
    };
    let rest = laid(n.props.fill);
    // Less than at rest is a wash on its way back, not a light.
    if laid(now)[3] < rest[3] {
        return 0.0;
    }
    let off = |c: Option<weft_base::Color>| {
        let apart = laid(c).into_iter().zip(rest).map(|(a, b)| (a - b).abs());
        apart.fold(0.0, f32::max)
    };
    let whole = off(n.props.hover_fill);
    if whole > 0.0 { off(now) / whole } else { 0.0 }
}

/// Whether the items `a` and `b` are two of a kind in one place, as the rows of a list, the
/// buttons of a bar or the days of a month are: of one width or one height, neither in the
/// other, and in one box at most [`APART`] out from each.
fn alike(nodes: &[Node], a: usize, b: usize) -> bool {
    /// How far out from an item the box is that holds it and its like: an item may have a cell
    /// and a line of its own (a day in its week).
    const APART: usize = 3;
    let near = |i: usize| std::iter::successors(nodes[i].parent, |&p| nodes[p].parent).take(APART);
    let (r, s) = (nodes[a].rect, nodes[b].rect);
    let same = |a: f32, b: f32| (a - b).abs() < 0.6;
    a != b
        // A handle laid over the others is not next to them.
        && nodes[a].props.absolute == nodes[b].props.absolute
        && (same(r.w, s.w) || same(r.h, s.h))
        && near(a).any(|up| up != b && near(b).any(|other| other == up))
        && !near(b).any(|up| up == a)
        && !near(a).any(|up| up == b)
}

impl RuntimeCore {
    /// Aims the light of each hover group at the item that has it, once the items are placed.
    /// Sent there by the pointer or a key, it slides from the item it was on; sent by anything
    /// else (what is under a resting pointer scrolled away), or where it could not be seen all
    /// the way, it goes out there and comes on here as the items' own fills do. Answers the items
    /// whose own fill it took over or gave back, which change at once.
    pub(super) fn aim_lights(&mut self) -> Vec<usize> {
        let hand = std::mem::take(&mut self.light_slides) && !self.reduced;
        if !self.theme.motion.light_slides {
            // Nothing is on its way: every item of a group has the fill it is to have.
            return (0..self.nodes.len())
                .filter(|&i| self.nodes[i].grouped)
                .collect();
        }
        let mut swapped = Vec::new();
        let lights = |n: &Node| n.props.hover_group || (n.hovered && hands_on(n));
        if !self.glowing && !self.lively.iter().any(|&i| lights(&self.nodes[i])) {
            return swapped;
        }
        // The first lit item of a group is the outermost of those under the pointer.
        let mut lit: Vec<(usize, usize)> = Vec::new();
        for (i, n) in self.nodes.iter().enumerate().filter(|(_, n)| n.lit) {
            let mut at = n.parent;
            while let Some(g) = at.filter(|&g| !self.nodes[g].props.hover_group) {
                at = self.nodes[g].parent;
            }
            if let Some(g) = at
                && !lit.iter().any(|&(other, _)| other == g)
            {
                lit.push((g, i));
            }
        }
        let mut glows: Vec<(usize, Box<Glow>)> = Vec::new();
        if self.glowing {
            for i in 0..self.nodes.len() {
                if let Some(glow) = self.nodes[i].glow.take() {
                    glows.push((i, glow));
                    keep::invalidate_paint(&mut self.nodes, i);
                }
            }
        }
        self.glowing = false;
        for g in 0..self.nodes.len() {
            if !self.nodes[g].props.hover_group {
                continue;
            }
            let id = self.nodes[g].id;
            let now = lit.iter().find(|&&(at, _)| at == g).map(|&(_, i)| i);
            let was = self.nodes[g].lit_was;
            self.nodes[g].lit_was = now.map(|i| self.nodes[i].id);
            let glow = glows
                .iter()
                .position(|(_, glow)| glow.group == Some(id))
                .map(|at| glows.swap_remove(at));
            if glow.is_none() && (now.is_none() || self.nodes[g].lit_was == was) {
                continue;
            }
            if let Some((host, glow)) = self.aim(Some(id), now, was, glow, hand) {
                self.nodes[host].glow = Some(glow);
                keep::invalidate_paint(&mut self.nodes, host);
                self.glowing = true;
            }
        }
        glows.retain(|(_, glow)| glow.group.is_none());
        self.aim_loose(glows, hand);
        for i in 0..self.nodes.len() {
            let n = &self.nodes[i];
            let on = if n.grouped { n.lit } else { n.hovered };
            let aglow = on && {
                let id = self.nodes[i].id;
                self.glowing
                    && self
                        .nodes
                        .iter()
                        .any(|n| n.glow.as_ref().is_some_and(|glow| glow.item == Some(id)))
            };
            if self.nodes[i].aglow != aglow {
                self.nodes[i].aglow = aglow;
                keep::invalidate_paint(&mut self.nodes, i);
                swapped.push(i);
            }
        }
        // The item the light set out from gives its fill up at once too.
        for n in self.nodes.iter().filter_map(|n| n.glow.as_ref()) {
            if let Some(from) = n.from.and_then(|id| self.index_of(id))
                && !swapped.contains(&from)
            {
                swapped.push(from);
            }
        }
        swapped
    }

    /// Has each item with a fill of its own (a chosen row) show as much of it as no light that
    /// slides is on: it goes as the light comes and is back as the light goes, so that the item
    /// is neither bare on the way nor under both.
    pub(super) fn share_fills(&mut self) {
        if !self.glowing {
            return;
        }
        let nodes = &self.nodes;
        let group = |i: usize| {
            std::iter::successors(nodes[i].parent, |&up| nodes[up].parent)
                .find(|&up| nodes[up].props.hover_group)
                .map(|g| nodes[g].id)
        };
        // One that fades out where it is gives way to the fills as they come back by themselves.
        let lights: Vec<_> = nodes
            .iter()
            .filter_map(|n| n.glow.as_deref())
            .filter_map(|glow| Some((self.index_of(glow.item?)?, glow.group, glow.look().0)))
            .collect();
        let mut shares = Vec::new();
        for (i, n) in nodes.iter().enumerate() {
            let Some(fill) = n.props.fill.filter(|c| c.a > 0.0) else {
                continue;
            };
            // The chosen item of a group is bare for as long as the light is on another.
            let yields = n.grouped && n.props.yield_fill.is_some();
            if yields || n.leaving || n.props.hover_fill.is_none() || !slides(n) {
                continue;
            }
            let on = lights
                .iter()
                .filter(|(item, of, _)| {
                    *item == i || (*of == group(i) && (of.is_some() || alike(nodes, *item, i)))
                })
                .map(|(.., light)| covered(n.rect, *light))
                .fold(0.0, f32::max);
            if on > 0.0 || n.aglow || n.shares {
                shares.push((i, on, fill.with_alpha(fill.a * (1.0 - on))));
            }
        }
        for (i, on, fill) in shares {
            let n = &mut self.nodes[i];
            n.shares = on > 0.0;
            if let Some(a) = n.anim.as_mut() {
                a.snap_fill(Some(fill));
            }
            keep::invalidate_paint(&mut self.nodes, i);
        }
    }

    /// Aims the lights of the items that are in no group: `glows`, those on their way, and one
    /// for each item the pointer came to while the light of its like was still seen.
    fn aim_loose(&mut self, glows: Vec<(usize, Box<Glow>)>, hand: bool) {
        let nodes = &self.nodes;
        let mut on: Vec<usize> = (0..nodes.len())
            .filter(|&i| nodes[i].hovered && hands_on(&nodes[i]) && !self.is_off(i))
            .collect();
        let mut aimed = Vec::new();
        for (host, glow) in glows {
            let still = on.iter().position(|&i| glow.item == Some(nodes[i].id));
            let last = glow.last.and_then(|id| self.index_of(id));
            let next = still.or_else(|| {
                let last = last.filter(|_| hand)?;
                on.iter().position(|&i| alike(nodes, last, i))
            });
            let now = next.map(|at| on.swap_remove(at));
            aimed.extend(self.aim(None, now, None, Some((host, glow)), hand));
        }
        for i in on.into_iter().filter(|_| hand) {
            // One that shows its fill already has the pointer since before.
            if shown(&nodes[i]) > 0.0 {
                continue;
            }
            let was = (0..nodes.len())
                .filter(|&j| !nodes[j].hovered && shown(&nodes[j]) > 0.0 && hands_on(&nodes[j]))
                .filter(|&j| alike(nodes, j, i))
                .max_by(|&a, &b| shown(&nodes[a]).total_cmp(&shown(&nodes[b])));
            if let Some(j) = was {
                aimed.extend(self.aim(None, Some(i), Some(nodes[j].id), None, hand));
            }
        }
        for (host, glow) in aimed {
            // A node draws one light: two that meet in one box are not both of one kind.
            if self.nodes[host].glow.is_none() {
                self.nodes[host].glow = Some(glow);
                keep::invalidate_paint(&mut self.nodes, host);
                self.glowing = true;
            }
        }
    }

    /// Whether node `i` or one around it is disabled.
    fn is_off(&self, i: usize) -> bool {
        std::iter::successors(Some(i), |&at| self.nodes[at].parent)
            .any(|at| self.nodes[at].props.disabled)
    }

    /// Whether the light can slide between the elements `a` and `b` of [`RuntimeCore::looks`]: two
    /// items of one hover group, or two alike that are in none, with nothing between them that
    /// would cover it.
    pub fn light_crosses(&self, a: usize, b: usize) -> bool {
        let nodes = &self.nodes;
        let group = |i: usize| {
            std::iter::successors(nodes[i].parent, |&up| nodes[up].parent)
                .find(|&up| nodes[up].props.hover_group)
        };
        let one = match (group(a), group(b)) {
            (Some(g), Some(h)) => g == h && !nodes[a].props.absolute && !nodes[b].props.absolute,
            (None, None) => alike(nodes, a, b),
            _ => false,
        };
        one && slides(&nodes[a]) && slides(&nodes[b]) && shared_ground(nodes, a, b).is_some()
    }

    /// The light of group `id` (`None` for items in none) with the item it is on now and was on before, and the node to draw
    /// it in; `None` when there is nothing to slide.
    fn aim(
        &self,
        id: Option<NodeId>,
        now: Option<usize>,
        was: Option<NodeId>,
        glow: Option<(usize, Box<Glow>)>,
        hand: bool,
    ) -> Option<(usize, Box<Glow>)> {
        let nodes = &self.nodes;
        let (from, mut glow) = match glow {
            Some((host, mut glow)) => {
                if let Some(i) = glow.item.and_then(|item| self.index_of(item)) {
                    glow.carry(nodes[i].rect);
                }
                glow.from = None;
                (host, glow)
            }
            None => {
                let i = was.and_then(|was| self.index_of(was))?;
                let n = &nodes[i];
                if !hand || !slides(n) || (id.is_some() && n.props.absolute) {
                    return None;
                }
                let anim = n.anim.as_deref()?;
                let fill = anim.fill().filter(|c| c.a > 0.0)?;
                let mut glow = Box::new(Glow::at(id, n.rect, anim.radius(), fill));
                glow.from = was;
                (i, glow)
            }
        };
        let Some(i) = now else {
            glow.fade();
            return Some((from, glow));
        };
        let n = &nodes[i];
        let host = if glow.item == Some(n.id) {
            from
        } else if hand && slides(n) && (id.is_none() || !n.props.absolute) {
            let host = shared_ground(nodes, from, i)?;
            // What it was drawn in is between it and its new ground.
            let bare = glow.from.is_some() || from == host || see_through(&nodes[from], n.rect);
            if !bare {
                return None;
            }
            host
        } else {
            return None;
        };
        glow.item = Some(n.id);
        glow.last = Some(n.id);
        glow.go(n.rect, n.props.radii, paint::light_fill(n));
        Some((host, glow))
    }

    /// Moves the lights that slide `dt` seconds on. One that arrived is over: its item draws its
    /// own fill from here, which is the same.
    pub(super) fn step_lights(&mut self, dt: f32) -> bool {
        if !self.glowing {
            return false;
        }
        self.list = None;
        let mut any = false;
        let mut over = Vec::new();
        for i in 0..self.nodes.len() {
            let Some(glow) = self.nodes[i].glow.as_mut() else {
                continue;
            };
            if glow.step(dt) {
                any = true;
            } else {
                over.push(i);
            }
        }
        self.share_fills();
        for i in over {
            let Some(glow) = self.nodes[i].glow.take() else {
                continue;
            };
            let item = glow.item;
            keep::invalidate_paint(&mut self.nodes, i);
            if let Some(at) = item.and_then(|id| self.index_of(id)) {
                self.nodes[at].aglow = false;
                self.settle_fill(at);
            }
        }
        self.glowing = any;
        any
    }

    /// Ends every light that slides where it was going.
    pub(super) fn land_lights(&mut self) {
        for i in 0..self.nodes.len() {
            self.nodes[i].glow = None;
            if std::mem::take(&mut self.nodes[i].aglow) {
                self.settle_fill(i);
            }
        }
        self.glowing = false;
        self.list = None;
    }

    /// Node `i` has the fill its state asks for at once.
    pub(super) fn settle_fill(&mut self, i: usize) {
        let fill = paint::fill_target(&self.nodes[i], self.is_off(i));
        if let Some(a) = self.nodes[i].anim.as_mut() {
            a.snap_fill(fill);
        }
        keep::invalidate_paint(&mut self.nodes, i);
    }

    /// Gives each hover group's light to the item that has it now. When a key was the last to
    /// act, that is the item the focus is on, or nobody. When the pointer was, it is the item
    /// under the pointer; over a gap of the group (the pointer on the group itself, not on an
    /// item or on a group inside it) the item it left keeps the light. The chosen item of a
    /// group whose light is elsewhere is marked `yielded`, unless it sits inside the item that
    /// has the light. A node whose look changed is painted again.
    pub(super) fn relight(&mut self) {
        if !self.lively.iter().any(|&i| self.nodes[i].props.hover_group) {
            if std::mem::take(&mut self.lit_up) {
                self.unlight();
            }
            return;
        }
        let count = self.nodes.len();
        let focus = self
            .focus
            .filter(|_| self.key_last)
            .and_then(|id| self.index_of(id));
        // The group of each node (`NONE` outside one; an overlay starts afresh), whether it is
        // disabled or leaving, and per group node who has its light. Parents come before their
        // children in the node list.
        let mut group = std::mem::take(&mut self.light_group);
        let mut hot = std::mem::take(&mut self.light_hot);
        let mut off = std::mem::take(&mut self.light_off);
        let mut under = std::mem::take(&mut self.light_under);
        for v in [&mut group, &mut hot] {
            v.clear();
            v.resize(count, NONE);
        }
        for v in [&mut off, &mut under] {
            v.clear();
            v.resize(count, false);
        }
        // The deepest node under the pointer: the path is a chain, so it comes last.
        let mut deepest = None;
        for i in 0..count {
            let n = &self.nodes[i];
            if let Some(p) = n.parent {
                off[i] = off[p] || n.props.disabled || n.leaving;
                group[i] = if n.props.overlay.is_some() {
                    NONE
                } else if self.nodes[p].props.hover_group {
                    p as u32
                } else {
                    group[p]
                };
            } else {
                off[i] = n.props.disabled;
            }
            if n.hovered {
                deepest = Some(i);
            }
            let g = group[i];
            if !self.key_last && g != NONE && !off[i] && n.props.hover_fill.is_some() && n.hovered {
                hot[g as usize] = BY_POINTER;
            }
        }
        let member = |nodes: &[keep::Node], i: usize| {
            group[i] != NONE && !off[i] && nodes[i].props.hover_fill.is_some()
        };
        if self.key_last {
            if let Some(f) = focus
                && member(&self.nodes, f)
            {
                hot[group[f] as usize] = f as u32;
            }
        } else if let Some(d) = deepest {
            // Over a gap: the group the pointer is in, as nothing nearer takes it, keeps the
            // light where it was.
            let gap = if self.nodes[d].props.hover_group {
                d as u32
            } else {
                group[d]
            };
            if gap != NONE && hot[gap as usize] == NONE {
                let g = gap as usize;
                if let Some(i) = (g + 1..count)
                    .find(|&i| group[i] == gap && self.nodes[i].lit && member(&self.nodes, i))
                {
                    hot[g] = i as u32;
                }
            }
        }
        for i in 0..count {
            let g = group[i];
            under[i] = self.nodes[i]
                .parent
                .is_some_and(|p| under[p] || self.nodes[p].lit);
            let grouped = g != NONE && !off[i] && self.nodes[i].props.hover_fill.is_some();
            let (lit, yielded) = if g == NONE || off[i] {
                (false, false)
            } else {
                let n = &self.nodes[i];
                let holder = hot[g as usize];
                let lit = grouped
                    && match holder {
                        BY_POINTER => n.hovered,
                        NONE => false,
                        h => h as usize == i && (n.props.yield_fill.is_none() || n.lit),
                    };
                let yielded = n.props.yield_fill.is_some()
                    && holder != NONE
                    && holder as usize != i
                    && !lit
                    && !under[i]
                    && !(holder == BY_POINTER && n.hovered);
                (lit, yielded)
            };
            let n = &mut self.nodes[i];
            if n.lit != lit || n.yielded != yielded || n.grouped != grouped {
                n.lit = lit;
                n.yielded = yielded;
                n.grouped = grouped;
                self.lit_up = true;
                self.list = None;
                self.targets_stale = true;
                keep::invalidate_paint(&mut self.nodes, i);
            }
        }
        self.light_group = group;
        self.light_hot = hot;
        self.light_off = off;
        self.light_under = under;
    }

    /// With no hover group left, no node keeps a light or gives one up.
    fn unlight(&mut self) {
        for i in 0..self.nodes.len() {
            let n = &mut self.nodes[i];
            if n.lit || n.yielded || n.grouped {
                n.lit = false;
                n.yielded = false;
                n.grouped = false;
                self.list = None;
                self.targets_stale = true;
                keep::invalidate_paint(&mut self.nodes, i);
            }
        }
    }
}
