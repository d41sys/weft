//! Hierarchical top-down organizational chart [`OrgChart`] with automatic tidy tree layout,
//! `weft::Path` orthogonal elbow connectors, collapsible subtrees, and keyboard navigation.
//!
//! Strictly `0 Hz` idle once settled and compliant with `reduced_motion` and `text_scale`.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Cap, Cx, El, Family, Join, Justify, Key, KeyEvent, Path, Point, Rect,
    Role, Size, col, el, icon, path, row, text,
};

use crate::choice::Tone;
use crate::look::{
    Handler, PRESS_SCALE_CARD, PRESS_SCALE_COMPACT, held_surface, hover_surface, pressable, quick,
    scaled, tone_color, tone_ink, tone_tint,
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

/// Interactive top-down organizational chart rendered with `weft::Path` orthogonal elbow
/// connectors, selectable person cards, and optional collapsible branches.
pub struct OrgChart<S> {
    key: Key,
    label: String,
    root: OrgNode,
    node_w: f32,
    node_h: f32,
    h_gap: f32,
    v_gap: f32,
    selected: Option<String>,
    collapsed: Vec<String>,
    on_select: Option<Handler<S, String>>,
    on_toggle: Option<Handler<S, String>>,
}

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
            collapsed: Vec::new(),
            on_select: None,
            on_toggle: None,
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

    /// Marks the given node IDs as collapsed (hiding their descendants).
    pub fn collapsed(mut self, ids: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.collapsed = ids.into_iter().map(Into::into).collect();
        self
    }

    /// Called with the node's `id` when a card is clicked or navigated via keyboard.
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
        let h_gap = self.h_gap;
        let v_gap = self.v_gap;

        let (tree_size, layouts) =
            layout_org_tree(&self.root, &self.collapsed, node_w, node_h, h_gap, v_gap);
        let mut nodes_by_id = HashMap::new();
        collect_nodes(&self.root, &mut nodes_by_id);

        let pad_x = 12.0f32;
        let pad_y = 10.0f32;
        let canvas_w = tree_size.w + pad_x * 2.0;
        let canvas_h = tree_size.h + pad_y * 2.0 + 12.0;

        // Group children by parent to draw crisp orthogonal elbow connectors in one Path.
        let mut children_by_parent: HashMap<&str, Vec<&OrgNodeLayout>> = HashMap::new();
        let mut layout_by_id: HashMap<&str, &OrgNodeLayout> = HashMap::new();
        for item in &layouts {
            layout_by_id.insert(item.id.as_str(), item);
            if let Some(ref pid) = item.parent_id {
                children_by_parent
                    .entry(pid.as_str())
                    .or_default()
                    .push(item);
            }
        }

        let mut conn = Path::new();
        let mut active_conn = Path::new();
        let sel_id = self.selected.as_deref();

        for (pid, kids) in &children_by_parent {
            let Some(parent) = layout_by_id.get(pid) else {
                continue;
            };
            let px = pad_x + parent.rect.x + parent.rect.w * 0.5;
            let py_bot = pad_y + parent.rect.y + parent.rect.h;
            let mid_y = py_bot + v_gap * 0.5;

            let min_cx = kids
                .iter()
                .map(|ch| pad_x + ch.rect.x + ch.rect.w * 0.5)
                .fold(f32::INFINITY, f32::min);
            let max_cx = kids
                .iter()
                .map(|ch| pad_x + ch.rect.x + ch.rect.w * 0.5)
                .fold(f32::NEG_INFINITY, f32::max);

            conn.move_to(Point::new(px, py_bot));
            conn.line_to(Point::new(px, mid_y));
            if (max_cx - min_cx).abs() > 0.5 {
                conn.move_to(Point::new(min_cx, mid_y));
                conn.line_to(Point::new(max_cx, mid_y));
            }
            for ch in kids {
                let cx_pt = pad_x + ch.rect.x + ch.rect.w * 0.5;
                let cy_top = pad_y + ch.rect.y;
                conn.move_to(Point::new(cx_pt, mid_y));
                conn.line_to(Point::new(cx_pt, cy_top));

                if sel_id == Some(ch.id.as_str()) || sel_id == Some(*pid) {
                    active_conn.move_to(Point::new(px, py_bot));
                    active_conn.line_to(Point::new(px, mid_y));
                    active_conn.line_to(Point::new(cx_pt, mid_y));
                    active_conn.line_to(Point::new(cx_pt, cy_top));
                }
            }
        }

        let ordered_ids: Vec<String> = layouts.iter().map(|l| l.id.clone()).collect();

        let mut canvas = el().w(canvas_w).h(canvas_h).shrink(0.0).child(
            path(conn)
                .absolute()
                .left(0.0)
                .top(0.0)
                .w(canvas_w)
                .h(canvas_h)
                .view_box(Rect::new(0.0, 0.0, canvas_w, canvas_h))
                .path_stroke(c.line_strong, 1.5)
                .stroke_join(Join::Round)
                .stroke_cap(Cap::Round),
        );

        if !active_conn.is_empty() {
            canvas = canvas.child(
                path(active_conn)
                    .absolute()
                    .left(0.0)
                    .top(0.0)
                    .w(canvas_w)
                    .h(canvas_h)
                    .view_box(Rect::new(0.0, 0.0, canvas_w, canvas_h))
                    .path_stroke(c.accent, 2.0)
                    .stroke_join(Join::Round)
                    .stroke_cap(Cap::Round),
            );
        }

        let reduced = cx.reduced_motion();
        for (idx, item) in layouts.iter().enumerate() {
            let Some(node) = nodes_by_id.get(item.id.as_str()) else {
                continue;
            };
            let is_sel = sel_id == Some(node.id.as_str());
            let tone_col = tone_color(t, node.tone);
            let tint = tone_tint(t, node.tone);
            let ink = tone_ink(t, node.tone);
            let initials = derive_initials(&node.name);
            let card_bg = c.raised;
            let border_col = if is_sel { c.accent } else { c.line };

            let mut info = col().grow(1.0).min_w(0.0).gap(2.0).child(
                text(node.name.clone())
                    .font_size(t.text.sm.size)
                    .weight(t.text.weight.semibold)
                    .color(c.text_strong)
                    .wrap(false),
            );
            info = info.child(
                text(node.role.clone())
                    .font_size(t.text.xs.size)
                    .color(c.text_muted)
                    .wrap(false),
            );
            if let Some(ref dept) = node.department {
                info = info.child(
                    text(dept.clone())
                        .family(Family::Mono)
                        .font_size((t.text.xs.size - 1.0).max(9.5))
                        .weight(t.text.weight.medium)
                        .color(ink)
                        .wrap(false),
                );
            }

            let avatar = row()
                .size(28.0, 28.0)
                .shrink(0.0)
                .radius(14.0)
                .fill(tint)
                .border(1.0, tone_col.with_alpha(0.35))
                .center()
                .child(
                    text(initials)
                        .family(Family::Mono)
                        .font_size(scaled(t, 10.5))
                        .weight(t.text.weight.semibold)
                        .color(ink)
                        .wrap(false),
                );

            let a11y_label = if item.child_count > 0 {
                format!(
                    "{}, {}, {} direct reports",
                    node.name, node.role, item.child_count
                )
            } else {
                format!("{}, {}", node.name, node.role)
            };

            let mut card = row()
                .key(format!("{k}:node-{}", node.id))
                .role(Role::Button)
                .label(a11y_label)
                .selected(is_sel)
                .pressed_scale(PRESS_SCALE_CARD)
                .absolute()
                .left(pad_x + item.rect.x)
                .top(pad_y + item.rect.y)
                .w(item.rect.w)
                .h(item.rect.h)
                .pad_xy(10.0, 8.0)
                .gap(9.0)
                .align(Align::Center)
                .fill(card_bg)
                .hover_fill(hover_surface(t, card_bg))
                .pressed_fill(held_surface(t, card_bg))
                .border(if is_sel { 1.5 } else { 1.0 }, border_col)
                .radius(t.radii.medium)
                .clip()
                .child(avatar)
                .child(info);

            if !reduced {
                card = card.animate(quick(t));
            }

            if let Some(ref on_sel) = self.on_select {
                let f = Rc::clone(on_sel);
                let id_c = node.id.clone();
                card = card.on_press_with(move |s, a| f(s, a, id_c.clone()));
            }

            let nav_ids = ordered_ids.clone();
            let k_nav = k.clone();
            let on_sel_key = self.on_select.clone();
            card = card.on_key_with(move |s, a, ev: &KeyEvent| {
                if nav_ids.is_empty() {
                    return false;
                }
                let next = match ev.key.as_str() {
                    "ArrowRight" | "ArrowDown" => Some((idx + 1) % nav_ids.len()),
                    "ArrowLeft" | "ArrowUp" => Some((idx + nav_ids.len() - 1) % nav_ids.len()),
                    "Home" => Some(0),
                    "End" => Some(nav_ids.len() - 1),
                    _ => None,
                };
                if let Some(ni) = next {
                    let target_id = nav_ids[ni].clone();
                    a.focus(Key::from(format!("{k_nav}:node-{target_id}")));
                    if let Some(ref f) = on_sel_key {
                        f(s, a, target_id);
                    }
                    true
                } else {
                    false
                }
            });

            canvas = canvas.child(pressable(t, card, false));

            if item.child_count > 0 && self.on_toggle.is_some() {
                let pill_w = 34.0f32;
                let pill_h = 18.0f32;
                let pill_x = pad_x + item.rect.x + (item.rect.w - pill_w) * 0.5;
                let pill_y = pad_y + item.rect.y + item.rect.h - pill_h * 0.5;
                let toggle_label = if item.collapsed {
                    format!("Expand {} ({} reports)", node.name, item.child_count)
                } else {
                    format!("Collapse {} ({} reports)", node.name, item.child_count)
                };
                let badge_text = if item.collapsed {
                    format!("+{}", item.child_count)
                } else {
                    format!("{}", item.child_count)
                };
                let mut toggle_btn = row()
                    .key(format!("{k}:toggle-{}", node.id))
                    .role(Role::Button)
                    .label(toggle_label)
                    .expanded(!item.collapsed)
                    .pressed_scale(PRESS_SCALE_COMPACT)
                    .absolute()
                    .left(pill_x)
                    .top(pill_y)
                    .w(pill_w)
                    .h(pill_h)
                    .radius(t.radii.pill)
                    .fill(if item.collapsed { c.accent } else { c.raised })
                    .hover_fill(hover_surface(
                        t,
                        if item.collapsed { c.accent } else { c.raised },
                    ))
                    .pressed_fill(held_surface(
                        t,
                        if item.collapsed { c.accent } else { c.raised },
                    ))
                    .border(
                        1.0,
                        if item.collapsed {
                            c.accent
                        } else {
                            c.line_strong
                        },
                    )
                    .align(Align::Center)
                    .justify(Justify::Center)
                    .gap(2.0)
                    .child(
                        icon(if item.collapsed {
                            Builtin::ChevronRight
                        } else {
                            Builtin::ChevronDown
                        })
                        .size(9.0)
                        .color(if item.collapsed {
                            c.on_accent
                        } else {
                            c.text_muted
                        })
                        .el(),
                    )
                    .child(
                        text(badge_text)
                            .family(Family::Mono)
                            .font_size(scaled(t, 9.5))
                            .weight(t.text.weight.semibold)
                            .color(if item.collapsed {
                                c.on_accent
                            } else {
                                c.text_body
                            })
                            .wrap(false),
                    );
                if !reduced {
                    toggle_btn = toggle_btn.animate(quick(t));
                }
                if let Some(ref f) = self.on_toggle {
                    let cb = Rc::clone(f);
                    let nid = node.id.clone();
                    toggle_btn = toggle_btn.on_press_with(move |s, a| cb(s, a, nid.clone()));
                }
                canvas = canvas.child(pressable(t, toggle_btn, false));
            }
        }

        let summary = sel_id
            .and_then(|id| nodes_by_id.get(id))
            .map(|n| format!("{} · {}", n.name, n.role))
            .unwrap_or_else(|| format!("{} visible nodes", layouts.len()));

        col()
            .key(self.key)
            .role(Role::Tree)
            .label(self.label)
            .w_full()
            .gap(8.0)
            .child(
                row()
                    .w_full()
                    .align(Align::Center)
                    .justify(Justify::SpaceBetween)
                    .child(
                        text(summary)
                            .font_size(t.text.xs.size)
                            .weight(t.text.weight.medium)
                            .color(c.text_muted),
                    )
                    .child(
                        text(format!("{} people", nodes_by_id.len()))
                            .family(Family::Mono)
                            .font_size(t.text.xs.size)
                            .color(c.text_muted),
                    ),
            )
            .child(
                row()
                    .w_full()
                    .justify(Justify::Center)
                    .scroll_x()
                    .child(canvas),
            )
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
