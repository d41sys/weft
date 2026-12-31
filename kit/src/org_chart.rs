//! [`OrgChart`]: people as a top-down tree, laid out tidily, joined by elbow connectors of one
//! stroke, with branches that fold away into their manager's card and the line of reports up
//! from the person in hand lit.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use weft::motion::Transition;
use weft::{
    Act, Align, Cx, Direction, El, Family, Justify, Key, KeyEvent, Rect, Role, Size, col, el, row,
    text,
};

use crate::avatar::Avatar;
use crate::choice::Tone;
use crate::look::{
    Handler, disclosure_chevron, eased_height, expand_spring, held_surface, hover_surface,
    pressable, quick, tone_ink,
};
use crate::persona::derive_initials;

/// One person or team node in an [`OrgChart`] hierarchy.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OrgNode {
    /// Stable identifier passed back to `on_select` and `on_toggle`.
    pub id: String,
    /// Primary display name (e.g. `"Elena Rostova"`).
    pub name: String,
    /// Secondary role or title (e.g. `"VP Engineering"`).
    pub role: String,
    /// Optional compact department or team badge.
    pub department: Option<String>,
    /// Semantic accent tone for the avatar badge and active highlight.
    pub tone: Tone,
    /// Direct reports beneath this node.
    pub children: Vec<OrgNode>,
}

impl OrgNode {
    /// Creates an organization chart node with `id`, `name`, and `role`.
    pub fn new(id: impl Into<String>, name: impl Into<String>, role: impl Into<String>) -> OrgNode {
        OrgNode {
            id: id.into(),
            name: name.into(),
            role: role.into(),
            department: None,
            tone: Tone::Accent,
            children: Vec::new(),
        }
    }

    /// Sets an optional department label displayed on the card.
    pub fn department(mut self, dept: impl Into<String>) -> Self {
        self.department = Some(dept.into());
        self
    }

    /// Sets the semantic tone for this node's avatar badge.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// Appends one direct report child node.
    pub fn child(mut self, node: OrgNode) -> Self {
        self.children.push(node);
        self
    }

    /// Appends multiple direct report child nodes.
    pub fn children(mut self, nodes: impl IntoIterator<Item = OrgNode>) -> Self {
        self.children.extend(nodes);
        self
    }
}

/// Laid-out position and hierarchy metadata for one visible [`OrgNode`].
#[derive(Clone, Debug, PartialEq)]
pub struct OrgNodeLayout {
    /// Node identifier.
    pub id: String,
    /// Card bounding rectangle in chart-local logical pixels.
    pub rect: Rect,
    /// Parent node identifier (`None` for the root).
    pub parent_id: Option<String>,
    /// Zero-based depth from the root.
    pub depth: usize,
    /// Total number of direct reports defined on this node (including collapsed ones).
    pub child_count: usize,
    /// Whether this node's subtree is currently collapsed.
    pub collapsed: bool,
}

fn measure_subtree_widths<'a>(
    node: &'a OrgNode,
    collapsed: &HashSet<&str>,
    node_w: f32,
    h_gap: f32,
    out: &mut HashMap<&'a str, f32>,
) -> f32 {
    let is_collapsed = collapsed.contains(node.id.as_str());
    let w = if node.children.is_empty() || is_collapsed {
        node_w
    } else {
        let mut sum = 0.0f32;
        for (i, ch) in node.children.iter().enumerate() {
            if i > 0 {
                sum += h_gap;
            }
            sum += measure_subtree_widths(ch, collapsed, node_w, h_gap, out);
        }
        sum.max(node_w)
    };
    out.insert(node.id.as_str(), w);
    w
}

#[allow(clippy::too_many_arguments)]
fn place_subtree(
    node: &OrgNode,
    parent_id: Option<String>,
    depth: usize,
    x_left: f32,
    node_w: f32,
    node_h: f32,
    h_gap: f32,
    v_gap: f32,
    collapsed: &HashSet<&str>,
    widths: &HashMap<&str, f32>,
    out: &mut Vec<OrgNodeLayout>,
    max_y: &mut f32,
) {
    let span_w = widths.get(node.id.as_str()).copied().unwrap_or(node_w);
    let nx = (x_left + (span_w - node_w) * 0.5).round();
    let ny = (depth as f32) * (node_h + v_gap);
    *max_y = max_y.max(ny + node_h);
    let is_collapsed = collapsed.contains(node.id.as_str());

    out.push(OrgNodeLayout {
        id: node.id.clone(),
        rect: Rect::new(nx, ny, node_w, node_h),
        parent_id,
        depth,
        child_count: node.children.len(),
        collapsed: is_collapsed,
    });

    if node.children.is_empty() || is_collapsed {
        return;
    }

    let mut children_total = 0.0f32;
    for (i, ch) in node.children.iter().enumerate() {
        if i > 0 {
            children_total += h_gap;
        }
        children_total += widths.get(ch.id.as_str()).copied().unwrap_or(node_w);
    }
    let mut cursor_x = x_left + ((span_w - children_total) * 0.5).max(0.0);
    for ch in &node.children {
        let cw = widths.get(ch.id.as_str()).copied().unwrap_or(node_w);
        place_subtree(
            ch,
            Some(node.id.clone()),
            depth + 1,
            cursor_x,
            node_w,
            node_h,
            h_gap,
            v_gap,
            collapsed,
            widths,
            out,
            max_y,
        );
        cursor_x += cw + h_gap;
    }
}

/// Computes a tidy, overlap-free top-down layout for `root`, respecting any `collapsed` node IDs.
///
/// Returns `(canvas_size, layouts)` in logical pixels with every parent horizontally centered
/// above its visible children.
pub fn layout_org_tree(
    root: &OrgNode,
    collapsed: &[String],
    node_w: f32,
    node_h: f32,
    h_gap: f32,
    v_gap: f32,
) -> (Size, Vec<OrgNodeLayout>) {
    let nw = if node_w.is_finite() {
        node_w.clamp(96.0, 320.0)
    } else {
        164.0
    };
    let nh = if node_h.is_finite() {
        node_h.clamp(44.0, 140.0)
    } else {
        64.0
    };
    let hg = if h_gap.is_finite() {
        h_gap.clamp(6.0, 64.0)
    } else {
        14.0
    };
    let vg = if v_gap.is_finite() {
        v_gap.clamp(14.0, 80.0)
    } else {
        32.0
    };

    let collapsed_set: HashSet<&str> = collapsed.iter().map(String::as_str).collect();
    let mut widths = HashMap::new();
    let total_w = measure_subtree_widths(root, &collapsed_set, nw, hg, &mut widths);
    let mut layouts = Vec::new();
    let mut max_y = nh;
    place_subtree(
        root,
        None,
        0,
        0.0,
        nw,
        nh,
        hg,
        vg,
        &collapsed_set,
        &widths,
        &mut layouts,
        &mut max_y,
    );
    (Size::new(total_w, max_y), layouts)
}

fn collect_nodes<'a>(node: &'a OrgNode, out: &mut HashMap<&'a str, &'a OrgNode>) {
    out.insert(node.id.as_str(), node);
    for ch in &node.children {
        collect_nodes(ch, out);
    }
}

/// People as a top-down tree: a card per person with their avatar, name and role, joined to
/// their manager by an elbow connector. A pill under a manager folds their reports away; the
/// cards come out of the manager's card and go back into it, and the rest of the tree slides to
/// its new place. The line of reports from the person the pointer is on (else the one with the
/// focus, else the selected one) up to the root is lit. The arrows walk the tree: up to the
/// manager, down to the first report, along the level.
pub struct OrgChart<S> {
    key: Key,
    label: String,
    root: OrgNode,
    node_w: f32,
    node_h: f32,
    h_gap: f32,
    v_gap: f32,
    selected: Option<String>,
    hovered: Option<String>,
    collapsed: Vec<String>,
    labels: OrgLabels,
    on_select: Option<Handler<S, String>>,
    on_toggle: Option<Handler<S, String>>,
    on_hover: Option<Handler<S, Option<String>>>,
}

/// The words of an [`OrgChart`], which the app gives (the kit has none of its own).
#[derive(Clone)]
pub struct OrgLabels {
    /// What a person's number of direct reports is called, said after their name and role
    /// (`"3 direct reports"`).
    pub reports: Rc<dyn Fn(usize) -> String>,
    /// The name of the pill that folds a person's reports away, said before the person's name.
    pub toggle: String,
}

impl Default for OrgLabels {
    fn default() -> OrgLabels {
        OrgLabels {
            reports: Rc::new(|n| n.to_string()),
            toggle: String::new(),
        }
    }
}

/// The stroke of every connector and card edge.
const LINE_W: f32 = 1.0;

impl<S: 'static> OrgChart<S> {
    /// Creates an organization chart rooted at `root`.
    pub fn new(key: impl Into<Key>, label: impl Into<String>, root: OrgNode) -> OrgChart<S> {
        OrgChart {
            key: key.into(),
            label: label.into(),
            root,
            node_w: 168.0,
            node_h: 64.0,
            h_gap: 14.0,
            v_gap: 32.0,
            selected: None,
            hovered: None,
            collapsed: Vec::new(),
            labels: OrgLabels::default(),
            on_select: None,
            on_toggle: None,
            on_hover: None,
        }
    }

    /// Sets each card's logical dimensions (default `168.0 × 64.0`).
    pub fn node_size(mut self, width: f32, height: f32) -> Self {
        if width.is_finite() {
            self.node_w = width.clamp(108.0, 280.0);
        }
        if height.is_finite() {
            self.node_h = height.clamp(48.0, 128.0);
        }
        self
    }

    /// Sets horizontal sibling gap and vertical level gap in logical px (default `14.0, 32.0`).
    pub fn gaps(mut self, h_gap: f32, v_gap: f32) -> Self {
        if h_gap.is_finite() {
            self.h_gap = h_gap.clamp(8.0, 64.0);
        }
        if v_gap.is_finite() {
            self.v_gap = v_gap.clamp(18.0, 72.0);
        }
        self
    }

    /// Highlights the node matching `id`.
    pub fn selected(mut self, id: Option<impl Into<String>>) -> Self {
        self.selected = id.map(Into::into);
        self
    }

    /// The person the pointer is on: the line of reports from them up to the root is lit.
    pub fn hovered(mut self, id: Option<impl Into<String>>) -> Self {
        self.hovered = id.map(Into::into);
        self
    }

    /// Sets the words of the chart.
    pub fn labels(mut self, labels: OrgLabels) -> Self {
        self.labels = labels;
        self
    }

    /// Runs with `Some(id)` when the pointer comes onto a person and `None` when it leaves the
    /// chart.
    pub fn on_hover(mut self, f: impl Fn(&mut S, &mut Act, Option<String>) + 'static) -> Self {
        self.on_hover = Some(Rc::new(f));
        self
    }

    /// Marks the given node IDs as collapsed (hiding their descendants).
    pub fn collapsed(mut self, ids: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.collapsed = ids.into_iter().map(Into::into).collect();
        self
    }

    /// Called with the node's `id` when a card is pressed, or the arrow keys, Home or End move
    /// to it.
    pub fn on_select(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Called with the node's `id` when a parent node's expand/collapse pill is pressed.
    pub fn on_toggle(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_toggle = Some(Rc::new(f));
        self
    }

    /// Builds the organization chart element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let k = self.key.as_str().to_owned();
        let text_scale = (t.text.sm.size / 13.0).max(1.0);
        let node_w = (self.node_w * text_scale.min(1.35)).round();
        let node_h = (self.node_h * text_scale.min(1.45)).round();
        let v_gap = self.v_gap;

        let (tree_size, layouts) = layout_org_tree(
            &self.root,
            &self.collapsed,
            node_w,
            node_h,
            self.h_gap,
            v_gap,
        );
        let mut nodes_by_id = HashMap::new();
        collect_nodes(&self.root, &mut nodes_by_id);
        let layout_by_id: HashMap<&str, &OrgNodeLayout> =
            layouts.iter().map(|l| (l.id.as_str(), l)).collect();

        // Room around the tree for the fold pills under the last row and the focus rings.
        let pad_x = 12.0f32;
        let pad_y = 10.0f32;
        let canvas_w = tree_size.w + pad_x * 2.0;
        let canvas_h = tree_size.h + pad_y * 2.0 + 12.0;
        let scroll_key = format!("{k}:scroll");
        let view_w = cx.horizontal_viewport(&scroll_key).map_or(0.0, |(_, w)| w);
        let mirror = if matches!(cx.direction(), Some(Direction::Rtl)) {
            -1.0
        } else {
            1.0
        };

        // The line of reports up from the person the pointer is on, else the one with the
        // focus, else the selected one, to the root.
        let focused = layouts
            .iter()
            .find(|l| cx.is_focused(&format!("{k}:node-{}", l.id)))
            .map(|l| l.id.as_str());
        let lit = self
            .hovered
            .as_deref()
            .filter(|id| layout_by_id.contains_key(id))
            .or(focused)
            .or(self.selected.as_deref());
        let mut path_ids: HashSet<&str> = HashSet::new();
        let mut at = lit.and_then(|id| layout_by_id.get(id).copied());
        while let Some(item) = at {
            path_ids.insert(item.id.as_str());
            at = item
                .parent_id
                .as_deref()
                .and_then(|p| layout_by_id.get(p).copied());
        }

        let mut canvas = el()
            .key(format!("{k}:canvas"))
            .w(canvas_w)
            .h(canvas_h)
            .shrink(0.0)
            .animate(expand_spring());

        // The connectors: from a parent down to the middle of the gap, along to above the
        // child, and down to it, one stroke weight; those on the lit line drawn last, in the
        // accent.
        let edges: Vec<&OrgNodeLayout> = layouts.iter().filter(|l| l.parent_id.is_some()).collect();
        for lit_pass in [false, true] {
            for item in &edges {
                let on_path = path_ids.contains(item.id.as_str());
                if on_path != lit_pass {
                    continue;
                }
                let Some(parent) = item.parent_id.as_deref().and_then(|p| layout_by_id.get(p))
                else {
                    continue;
                };
                let px = pad_x + parent.rect.x + parent.rect.w * 0.5;
                let top = pad_y + parent.rect.y + parent.rect.h;
                let mid = top + v_gap * 0.5;
                let cx_pt = pad_x + item.rect.x + item.rect.w * 0.5;
                let bottom = pad_y + item.rect.y;
                let color = if on_path { c.accent } else { c.line_strong };
                let (x0, x1) = (px.min(cx_pt), px.max(cx_pt));
                let enter = Transition::fade(expand_spring());
                let seg = |name: &str, x: f32, y: f32, w: f32, h: f32| {
                    el().key(format!("{k}:edge-{}:{name}{}", item.id, u8::from(on_path)))
                        .absolute()
                        .start(x)
                        .top(y)
                        .w(w)
                        .h(h)
                        .fill(color)
                        .animate(expand_spring())
                        .enter(enter)
                        .exit(Transition::fade(quick(t)))
                };
                canvas = canvas
                    .child(seg("up", px - 0.5, top, LINE_W, mid - top + 0.5))
                    .child(seg("along", x0 - 0.5, mid - 0.5, x1 - x0 + LINE_W, LINE_W))
                    .child(seg(
                        "down",
                        cx_pt - 0.5,
                        mid - 0.5,
                        LINE_W,
                        bottom - mid + 0.5,
                    ));
            }
        }

        // Keyboard: up to the manager, down to the first report, along to the next or the
        // previous person on the same level; Home to the top, End to the last person on the
        // deepest level.
        let parent_of: HashMap<String, String> = layouts
            .iter()
            .filter_map(|l| l.parent_id.clone().map(|p| (l.id.clone(), p)))
            .collect();
        let mut by_depth: Vec<Vec<String>> = Vec::new();
        for l in &layouts {
            if by_depth.len() <= l.depth {
                by_depth.resize(l.depth + 1, Vec::new());
            }
            by_depth[l.depth].push(l.id.clone());
        }
        let nav = Rc::new((parent_of, by_depth));

        for item in &layouts {
            let Some(node) = nodes_by_id.get(item.id.as_str()) else {
                continue;
            };
            let is_sel = self.selected.as_deref() == Some(node.id.as_str());
            let on_path = path_ids.contains(node.id.as_str());
            let parent = item.parent_id.as_deref().and_then(|p| layout_by_id.get(p));
            // A card that comes in grows out of its manager's, and goes back into it.
            let (dx, dy) = parent.map_or((0.0, -8.0), |p| {
                ((p.rect.x - item.rect.x) * mirror, p.rect.y - item.rect.y)
            });
            let border = if is_sel {
                c.accent
            } else if on_path {
                c.accent.with_alpha(0.45)
            } else {
                c.line
            };

            let mut info = col().grow(1.0).min_w(0.0).gap(1.0).child(
                text(node.name.clone())
                    .font_size(t.text.sm.size)
                    .weight(t.text.weight.semibold)
                    .color(c.text_strong)
                    .max_lines(1)
                    .tooltip_when_cut(),
            );
            info = info.child(
                text(node.role.clone())
                    .font_size(t.text.xs.size)
                    .color(c.text_muted)
                    .max_lines(1)
                    .tooltip_when_cut(),
            );
            if let Some(ref dept) = node.department {
                info = info.child(
                    text(dept.clone())
                        .family(Family::Mono)
                        .font_size(t.text.xs.size)
                        .weight(t.text.weight.medium)
                        .color(tone_ink(t, node.tone))
                        .max_lines(1),
                );
            }
            let avatar = Avatar::new(node.name.clone(), derive_initials(&node.name))
                .tone(node.tone)
                .size(32.0)
                .build(cx)
                .a11y_hidden(true);
            let a11y_label = if item.child_count > 0 {
                format!(
                    "{}, {}, {}",
                    node.name,
                    node.role,
                    (self.labels.reports)(item.child_count)
                )
            } else {
                format!("{}, {}", node.name, node.role)
            };

            let mut card = row()
                .key(format!("{k}:node-{}", node.id))
                .role(Role::TreeItem)
                .tree_level(u8::try_from(item.depth + 1).unwrap_or(u8::MAX))
                .label(a11y_label)
                .selected(is_sel)
                .absolute()
                .start(pad_x + item.rect.x)
                .top(pad_y + item.rect.y)
                .w(item.rect.w)
                .h(item.rect.h)
                .pad_xy(10.0, 8.0)
                .gap(10.0)
                .align(Align::Center)
                .fill(c.raised)
                .hover_fill(hover_surface(t, c.raised))
                .pressed_fill(held_surface(t, c.raised))
                .border(LINE_W, border)
                .radius(t.radii.medium)
                .clip()
                .child(avatar)
                .child(info)
                .animate(expand_spring())
                .enter(Transition::fade(expand_spring()).offset(dx, dy).scale(0.92))
                .exit(
                    Transition::fade(quick(t))
                        .offset(dx * 0.5, dy * 0.5)
                        .scale(0.92),
                );
            if item.child_count > 0 {
                card = card.expanded(!item.collapsed);
            }
            if let Some(ref on_sel) = self.on_select {
                let f = Rc::clone(on_sel);
                let id_c = node.id.clone();
                card = card.on_press_with(move |s, a| f(s, a, id_c.clone()));
            }
            if let Some(ref f) = self.on_hover {
                let f = Rc::clone(f);
                let id_c = node.id.clone();
                card = card.on_hover_with(move |s, a, over| {
                    if over {
                        f(s, a, Some(id_c.clone()));
                    }
                });
            }
            let nav = Rc::clone(&nav);
            let k_nav = k.clone();
            let id_nav = node.id.clone();
            let depth = item.depth;
            let select = self.on_select.clone();
            let first_child = layouts
                .iter()
                .find(|l| l.parent_id.as_deref() == Some(node.id.as_str()))
                .map(|l| l.id.clone());
            card = card.on_key_with(move |s, a, ev: &KeyEvent| {
                let (parent_of, by_depth) = &*nav;
                let row_ids = &by_depth[depth];
                let at = row_ids.iter().position(|x| *x == id_nav).unwrap_or(0);
                let target = match ev.key.as_str() {
                    "ArrowUp" => parent_of.get(&id_nav).cloned(),
                    "ArrowDown" => first_child.clone(),
                    "ArrowRight" => row_ids.get(at + 1).cloned(),
                    "ArrowLeft" => at.checked_sub(1).and_then(|i| row_ids.get(i).cloned()),
                    "Home" => by_depth.first().and_then(|r| r.first().cloned()),
                    "End" => by_depth.last().and_then(|r| r.last().cloned()),
                    _ => return false,
                };
                if let Some(id) = target {
                    a.focus(Key::from(format!("{k_nav}:node-{id}")));
                    if let Some(f) = &select {
                        f(s, a, id);
                    }
                }
                true
            });
            canvas = canvas.child(pressable(t, card, false));

            if item.child_count > 0 && self.on_toggle.is_some() {
                let pill_h = 20.0f32;
                let open = !item.collapsed;
                let mut toggle_btn = row()
                    .key(format!("{k}:toggle-{}", node.id))
                    .role(Role::Button)
                    .label(if self.labels.toggle.is_empty() {
                        node.name.clone()
                    } else {
                        format!("{} {}", self.labels.toggle, node.name)
                    })
                    .expanded(open)
                    .absolute()
                    .start(pad_x + item.rect.x + item.rect.w * 0.5 - 20.0)
                    // It hangs from the card's edge, clear of the tag at the foot of the card.
                    .top(pad_y + item.rect.y + item.rect.h - pill_h * 0.25)
                    .w(40.0)
                    .h(pill_h)
                    .radius(t.radii.pill)
                    .fill(c.raised)
                    .hover_fill(hover_surface(t, c.raised))
                    .pressed_fill(held_surface(t, c.raised))
                    .border(
                        LINE_W,
                        if on_path {
                            c.accent.with_alpha(0.45)
                        } else {
                            c.line_strong
                        },
                    )
                    .align(Align::Center)
                    .justify(Justify::Center)
                    .gap(3.0)
                    .animate(expand_spring())
                    .child(disclosure_chevron(open, 10.0, c.text_muted))
                    .child(
                        text(item.child_count.to_string())
                            .family(Family::Mono)
                            .font_size(t.text.xs.size)
                            .weight(t.text.weight.semibold)
                            .color(c.text_body)
                            .tabular_nums()
                            .wrap(false),
                    );
                if let Some(ref f) = self.on_toggle {
                    let cb = Rc::clone(f);
                    let nid = node.id.clone();
                    toggle_btn = toggle_btn.on_press_with(move |s, a| cb(s, a, nid.clone()));
                }
                canvas = canvas.child(pressable(t, toggle_btn, false));
            }
        }

        let mut chart = eased_height(col().key(self.key))
            .role(Role::Tree)
            .label(self.label)
            .w_full()
            .child(
                row().key(scroll_key).w_full().scroll_x().child(
                    // Centred while it fits, from its start when it scrolls.
                    row()
                        .w(canvas_w.max(view_w))
                        .justify(Justify::Center)
                        .child(canvas),
                ),
            );
        if let Some(f) = self.on_hover {
            chart = chart.on_hover_with(move |s, a, over| {
                if !over {
                    f(s, a, None);
                }
            });
        }
        chart
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn org_tree_layout_centers_parent_and_respects_collapse() {
        let root = OrgNode::new("ceo", "Ada Lovelace", "CEO")
            .child(
                OrgNode::new("eng", "Grace Hopper", "VP Eng")
                    .child(OrgNode::new("fe", "Linus", "Staff"))
                    .child(OrgNode::new("gpu", "Bjarne", "Principal")),
            )
            .child(OrgNode::new("des", "Dieter", "VP Design"));

        let (sz, full) = layout_org_tree(&root, &[], 150.0, 60.0, 16.0, 28.0);
        assert_eq!(full.len(), 5);
        assert!(sz.w >= 150.0 * 3.0 + 32.0 - 0.5);

        // No pair of cards on the same depth may overlap horizontally.
        for i in 0..full.len() {
            for j in (i + 1)..full.len() {
                if full[i].depth == full[j].depth {
                    let a = full[i].rect;
                    let b = full[j].rect;
                    assert!(a.x + a.w <= b.x + 0.5 || b.x + b.w <= a.x + 0.5);
                }
            }
        }

        // Collapsing "eng" hides its 2 reports.
        let (_, collapsed) = layout_org_tree(&root, &["eng".to_string()], 150.0, 60.0, 16.0, 28.0);
        assert_eq!(collapsed.len(), 3);
        let eng = collapsed.iter().find(|n| n.id == "eng").unwrap();
        assert!(eng.collapsed);
        assert_eq!(eng.child_count, 2);
    }
}
