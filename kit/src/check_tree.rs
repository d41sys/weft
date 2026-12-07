//! Checkable hierarchy [`CheckTree`] with automatic tri-state (`Off` / `Mixed` / `On`) parent
//! rollup.

use std::collections::BTreeSet;
use std::rc::Rc;

use weft::{Act, Align, Builtin, Color, Cx, El, Key, Role, Transition, col, el, icon, row, text};

use crate::check::Check;
use crate::look::{
    Handler, disclosure_body, disclosure_chevron, held, hover, pop_spring, pressable, quick, snappy,
};

/// One node inside a [`CheckTree`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckTreeNode {
    /// Stable node identifier.
    pub id: String,
    /// Visible node label.
    pub label: String,
    /// Optional leading vector icon.
    pub icon: Option<Builtin>,
    /// Nested child nodes.
    pub children: Vec<CheckTreeNode>,
}

impl CheckTreeNode {
    /// Creates a leaf check-tree node.
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> CheckTreeNode {
        CheckTreeNode {
            id: id.into(),
            label: label.into(),
            icon: None,
            children: Vec::new(),
        }
    }

    /// Sets an optional leading vector icon.
    pub fn icon(mut self, glyph: Builtin) -> Self {
        self.icon = Some(glyph);
        self
    }

    /// Attaches nested child nodes.
    pub fn children(mut self, children: impl IntoIterator<Item = CheckTreeNode>) -> Self {
        self.children = children.into_iter().collect();
        self
    }

    /// Collects all leaf ids under this node (or its own id if it is a leaf).
    pub fn leaf_ids(&self, out: &mut Vec<String>) {
        if self.children.is_empty() {
            out.push(self.id.clone());
        } else {
            for child in &self.children {
                child.leaf_ids(out);
            }
        }
    }

    /// Computes the tri-state check status of this node against the set of checked leaf ids.
    pub fn check_state(&self, checked: &BTreeSet<String>) -> Check {
        if self.children.is_empty() {
            return if checked.contains(&self.id) {
                Check::On
            } else {
                Check::Off
            };
        }
        let mut leaves = Vec::new();
        self.leaf_ids(&mut leaves);
        let hits = leaves.iter().filter(|id| checked.contains(*id)).count();
        if hits == 0 {
            Check::Off
        } else if hits == leaves.len() {
            Check::On
        } else {
            Check::Mixed
        }
    }
}

/// Toggles all leaves under `node_id` on or off inside `checked`, returning the updated set.
pub fn toggle_check_node(
    roots: &[CheckTreeNode],
    checked: &BTreeSet<String>,
    node_id: &str,
) -> BTreeSet<String> {
    let mut next = checked.clone();
    if let Some(node) = find_node(roots, node_id) {
        let mut leaves = Vec::new();
        node.leaf_ids(&mut leaves);
        let all_on = leaves.iter().all(|id| next.contains(id));
        if all_on {
            for id in leaves {
                next.remove(&id);
            }
        } else {
            for id in leaves {
                next.insert(id);
            }
        }
    }
    next
}

fn find_node<'a>(nodes: &'a [CheckTreeNode], id: &str) -> Option<&'a CheckTreeNode> {
    for n in nodes {
        if n.id == id {
            return Some(n);
        }
        if let Some(found) = find_node(&n.children, id) {
            return Some(found);
        }
    }
    None
}

/// A hierarchical tree with tri-state checkboxes (`Off` / `Mixed` / `On`) and single-click branch
/// expand/collapse.
pub struct CheckTree<S> {
    key: Key,
    roots: Vec<CheckTreeNode>,
    expanded: Vec<String>,
    checked: BTreeSet<String>,
    on_toggle_expand: Option<Handler<S, String>>,
    on_change: Option<Handler<S, BTreeSet<String>>>,
}

impl<S: 'static> CheckTree<S> {
    /// Creates a checkable tree from `roots`, `expanded` branch ids, and `checked` leaf ids.
    pub fn new(
        key: impl Into<Key>,
        roots: impl IntoIterator<Item = CheckTreeNode>,
        expanded: impl IntoIterator<Item = impl Into<String>>,
        checked: &BTreeSet<String>,
    ) -> CheckTree<S> {
        CheckTree {
            key: key.into(),
            roots: roots.into_iter().collect(),
            expanded: expanded.into_iter().map(Into::into).collect(),
            checked: checked.clone(),
            on_toggle_expand: None,
            on_change: None,
        }
    }

    /// Called with a branch node's `id` when clicked to expand or collapse.
    pub fn on_toggle_expand(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_toggle_expand = Some(Rc::new(f));
        self
    }

    /// Called with the updated checked leaf set whenever a checkbox is toggled.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, BTreeSet<String>) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Builds the checkable tree element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;

        let mut list = col()
            .key(self.key.clone())
            .role(Role::List)
            .w_full()
            .gap(2.0)
            .pad(6.0)
            .fill(c.raised)
            .border(1.0, c.line)
            .radius(t.radii.medium);

        for node in &self.roots {
            list = list.child(self.build_node(cx, node, 0));
        }

        list
    }

    fn build_node(&self, cx: &Cx, node: &CheckTreeNode, depth: usize) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let is_branch = !node.children.is_empty();
        let is_open = is_branch && self.expanded.iter().any(|id| id == &node.id);
        let state = node.check_state(&self.checked);
        let filled = state != Check::Off;

        let mut box_el = el()
            .key(format!("{}:cb:{}", self.key, node.id))
            .role(Role::Checkbox)
            .label(node.label.clone())
            .checked(state == Check::On)
            .size(16.0, 16.0)
            .shrink(0.0)
            .radius(4.0)
            .center()
            .fill(if filled { c.accent } else { Color::TRANSPARENT })
            .border(1.0, if filled { c.accent } else { c.line_strong })
            .pressed_scale(crate::look::PRESS_SCALE_COMPACT)
            .animate(snappy(t));
        match state {
            Check::On => {
                box_el = box_el.child(
                    icon(Builtin::Check)
                        .size(11.0)
                        .color(c.on_accent)
                        .el()
                        .enter(Transition::fade(pop_spring()).scale(0.45)),
                );
            }
            Check::Mixed => {
                box_el = box_el.child(
                    el().w(8.0)
                        .h(1.75)
                        .radius(1.0)
                        .fill(c.on_accent)
                        .enter(Transition::fade(pop_spring()).scale(0.45)),
                );
            }
            Check::Off => {}
        }
        if let Some(ref on_change) = self.on_change {
            let f = Rc::clone(on_change);
            let next_set = toggle_check_node(&self.roots, &self.checked, &node.id);
            box_el = pressable(
                t,
                box_el.on_press_with(move |s, a| f(s, a, next_set.clone())),
                false,
            )
            .focus_ring(Color::TRANSPARENT);
        }

        let mut row_el = row()
            .key(format!("{}:row:{}", self.key, node.id))
            .role(Role::ListItem)
            .w_full()
            .h(30.0)
            .align(Align::Center)
            .gap(7.0)
            .pad_edges(weft::Edges {
                top: 0.0,
                right: 8.0,
                bottom: 0.0,
                left: 8.0 + (depth as f32) * 18.0,
            })
            .radius(t.radii.small)
            .fill(Color::TRANSPARENT)
            .hover_fill(hover(t))
            .animate(quick(t));

        if is_branch {
            let mut chev = el()
                .size(16.0, 16.0)
                .shrink(0.0)
                .center()
                .child(disclosure_chevron(is_open, 12.0, c.text_muted));
            if let Some(ref on_exp) = self.on_toggle_expand {
                let f = Rc::clone(on_exp);
                let id = node.id.clone();
                chev = pressable(
                    t,
                    chev.role(Role::Button)
                        .pressed_scale(crate::look::PRESS_SCALE_COMPACT)
                        .hover_fill(hover(t))
                        .pressed_fill(held(t))
                        .radius(t.radii.small)
                        .animate(quick(t))
                        .label(format!("Toggle {}", node.label))
                        .expanded(is_open)
                        .on_press_with(move |s, a| f(s, a, id.clone())),
                    false,
                )
                .focus_ring(Color::TRANSPARENT);
            }
            row_el = row_el.child(chev);
        } else {
            row_el = row_el.child(el().w(16.0).shrink(0.0));
        }

        row_el = row_el.child(box_el);
        if let Some(g) = node.icon {
            row_el = row_el.child(icon(g).size(14.0).color(c.text_muted).el().shrink(0.0));
        }
        let mut lbl = row().grow(1.0).h_full().align(Align::Center).child(
            text(node.label.clone())
                .font_size(t.text.sm.size)
                .weight(if is_branch {
                    t.text.weight.medium
                } else {
                    t.text.weight.regular
                })
                .color(c.text_strong),
        );
        if is_branch && let Some(ref on_exp) = self.on_toggle_expand {
            let f = Rc::clone(on_exp);
            let id = node.id.clone();
            lbl = lbl
                .cursor(weft::Cursor::Pointer)
                .pressed_fill(held(t))
                .on_press_with(move |s, a| f(s, a, id.clone()));
        }
        row_el = row_el.child(lbl);

        if !is_branch {
            return row_el;
        }

        let children_col = if is_open {
            let mut kids = col().w_full().gap(2.0).pad_edges(weft::Edges {
                top: 2.0,
                right: 0.0,
                bottom: 0.0,
                left: 0.0,
            });
            for child in &node.children {
                kids = kids.child(self.build_node(cx, child, depth + 1));
            }
            kids
        } else {
            el()
        };

        col().w_full().gap(0.0).child(row_el).child(disclosure_body(
            format!("{}:branch:{}", self.key, node.id),
            is_open,
            t,
            children_col,
        ))
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::{CheckTreeNode, toggle_check_node};
    use crate::check::Check;

    #[test]
    fn check_tree_rolls_up_mixed_on_and_off_states() {
        let roots = vec![CheckTreeNode::new("ui", "UI").children([
            CheckTreeNode::new("a", "Buttons"),
            CheckTreeNode::new("b", "Tables"),
        ])];
        let mut set = BTreeSet::new();
        assert_eq!(roots[0].check_state(&set), Check::Off);
        set = toggle_check_node(&roots, &set, "a");
        assert_eq!(roots[0].check_state(&set), Check::Mixed);
        set = toggle_check_node(&roots, &set, "ui");
        assert_eq!(roots[0].check_state(&set), Check::On);
        set = toggle_check_node(&roots, &set, "ui");
        assert_eq!(roots[0].check_state(&set), Check::Off);
    }
}
