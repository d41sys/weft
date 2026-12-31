//! [`TreeSelect`]: a select whose popup is a tree.

use std::collections::BTreeSet;
use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Color, Cx, El, Key, KeyEvent, Popup, Role, col, el, icon, row, text,
    wrap_row,
};

use super::{check_box, popup, trigger, trigger_key, trigger_words};
use crate::check::Check;
use crate::check_tree::{CheckTreeNode, toggle_check_node};
use crate::choice::Tone;
use crate::input_shell::InputShell;
use crate::look::{
    Handler, Inset, eased_height, expand_row, hover, hover_selected, pressable, row_chevron,
    scaled, selected_fill, tone_ink,
};
use crate::option_row::menu_row_radius;
use crate::tag::{Tag, more_in_field};

/// The chosen nodes said the shortest way: a branch whose leaves are all chosen stands for
/// them, so a whole group is one tag.
pub fn tree_summary<'a>(
    roots: &'a [CheckTreeNode],
    checked: &BTreeSet<String>,
) -> Vec<&'a CheckTreeNode> {
    let mut out = Vec::new();
    for n in roots {
        match n.check_state(checked) {
            Check::On => out.push(n),
            Check::Mixed => out.extend(tree_summary(&n.children, checked)),
            Check::Off => {}
        }
    }
    out
}

/// What a [`TreeSelect`] keeps between frames: whether it is open, the open branches and the
/// row the keys are on.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TreeSelectModel {
    open: bool,
    expanded: BTreeSet<String>,
    active: Option<String>,
}

impl TreeSelectModel {
    /// A closed model with these branches open.
    pub fn expanded(ids: impl IntoIterator<Item = impl Into<String>>) -> TreeSelectModel {
        TreeSelectModel {
            expanded: ids.into_iter().map(Into::into).collect(),
            ..TreeSelectModel::default()
        }
    }

    /// Whether the popup is open.
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Closes the popup.
    pub fn close(&mut self) {
        self.open = false;
    }

    fn set_expanded(&mut self, id: &str, on: bool) {
        if on {
            self.expanded.insert(id.to_string());
        } else {
            self.expanded.remove(id);
        }
    }
}

/// The words of a [`TreeSelect`], which the app gives.
#[derive(Clone, Debug)]
pub struct TreeSelectLabels {
    /// The control's name ("Teams").
    pub name: String,
    /// What the button says with nothing chosen.
    pub placeholder: String,
}

struct Line<'a> {
    node: &'a CheckTreeNode,
    depth: usize,
    parent: Option<usize>,
    pos: usize,
    siblings: usize,
}

fn lines<'a>(
    nodes: &'a [CheckTreeNode],
    expanded: &BTreeSet<String>,
    depth: usize,
    parent: Option<usize>,
    out: &mut Vec<Line<'a>>,
) {
    for (pos, node) in nodes.iter().enumerate() {
        let at = out.len();
        out.push(Line {
            node,
            depth,
            parent,
            pos,
            siblings: nodes.len(),
        });
        if expanded.contains(&node.id) {
            lines(&node.children, expanded, depth + 1, Some(at), out);
        }
    }
}

/// A select whose popup is a tree. With [`TreeSelect::multiple`] each row has a box, a branch
/// is half checked while some of what is under it is chosen, and what is chosen shows in the
/// button as tags that fold into `+N`. Without it one leaf is chosen and the popup closes.
///
/// In the tree Up, Down, Home and End walk the rows, Right opens a branch or goes into it, Left
/// shuts it or goes out, Space and Enter choose, and Escape closes.
pub struct TreeSelect<S> {
    key: Key,
    labels: TreeSelectLabels,
    roots: Vec<CheckTreeNode>,
    value: BTreeSet<String>,
    multiple: bool,
    max_tags: usize,
    model: TreeSelectModel,
    get: Option<fn(&mut S) -> &mut TreeSelectModel>,
    on_change: Option<Handler<S, BTreeSet<String>>>,
}

impl<S: 'static> TreeSelect<S> {
    /// A select over `roots`, with the ids of the chosen leaves in `value`.
    pub fn new(
        key: impl Into<Key>,
        labels: TreeSelectLabels,
        roots: impl IntoIterator<Item = CheckTreeNode>,
        value: &BTreeSet<String>,
    ) -> TreeSelect<S> {
        TreeSelect {
            key: key.into(),
            labels,
            roots: roots.into_iter().collect(),
            value: value.clone(),
            multiple: false,
            max_tags: 3,
            model: TreeSelectModel::default(),
            get: None,
            on_change: None,
        }
    }

    /// Many may be chosen.
    pub fn multiple(mut self, multiple: bool) -> Self {
        self.multiple = multiple;
        self
    }

    /// How many tags show before the rest fold into `+N` (3 by default).
    pub fn max_tags(mut self, max: usize) -> Self {
        self.max_tags = max.max(1);
        self
    }

    /// The model the app keeps.
    pub fn bind(
        mut self,
        model: &TreeSelectModel,
        get: fn(&mut S) -> &mut TreeSelectModel,
    ) -> Self {
        self.model = model.clone();
        self.get = Some(get);
        self
    }

    /// Runs with the chosen leaf ids after each change.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, BTreeSet<String>) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Builds the button, and the popup while it is open.
    pub fn build(self, cx: &Cx) -> El<S> {
        let key = self.key.as_str().to_string();
        let button = if self.multiple {
            self.tag_field(cx, &key)
        } else {
            let shown = self
                .value
                .iter()
                .next()
                .map(|id| find(&self.roots, id).map_or(id.as_str(), |n| n.label.as_str()));
            trigger(
                cx,
                &key,
                &self.labels.name,
                trigger_words(cx, shown, &self.labels.placeholder),
                shown,
                self.model.open,
                None,
            )
        };
        let Some(get) = self.get else {
            return col().key(key).w_full().child(button);
        };
        let button = button.on_press_with(move |s, _| {
            let m = get(s);
            m.open = !m.open;
        });
        let mut out = col().key(key.clone()).w_full().child(button);
        if self.model.open {
            let tree = self.tree(cx, &key, get);
            out = out.child(
                popup(cx, &key, trigger_key(&key), &self.labels.name, move |s| {
                    get(s).close()
                })
                .match_anchor_width()
                .initial_focus(format!("{key}:tree"))
                .child(tree),
            );
        }
        out
    }

    /// The button of a select of many: the chosen as tags in the field's frame.
    fn tag_field(&self, cx: &Cx, key: &str) -> El<S> {
        let t = cx.theme();
        let tk = trigger_key(key);
        let nest = Inset::of(t);
        let chosen = tree_summary(&self.roots, &self.value);
        let mut chips = wrap_row()
            .grow(1.0)
            .min_w(0.0)
            .align_self(Align::Center)
            .align(Align::Center)
            .gap(nest.pad(1.0));
        if chosen.is_empty() {
            chips = chips.child(trigger_words(cx, None, &self.labels.placeholder));
        }
        for node in chosen.iter().take(self.max_tags) {
            let mut tag =
                Tag::in_field(t, node.label.clone()).key(format!("{key}:tag:{}", node.id));
            if let Some(f) = &self.on_change {
                let f = Rc::clone(f);
                let mut gone = Vec::new();
                node.leaf_ids(&mut gone);
                let next: BTreeSet<String> = self
                    .value
                    .iter()
                    .filter(|v| !gone.contains(v))
                    .cloned()
                    .collect();
                tag = tag.on_remove(move |s, a| f(s, a, next.clone()));
            }
            chips = chips.child(tag.build(cx));
        }
        if chosen.len() > self.max_tags {
            chips = chips.child(more_in_field(
                cx,
                format!("{key}:more"),
                chosen.len() - self.max_tags,
            ));
        }
        let mut shell = InputShell::new()
            .key(tk.clone())
            .role(Role::ComboBox)
            .label(self.labels.name.clone())
            .focused(self.model.open || cx.is_focused(&tk))
            .multiline(true)
            .text_inset(0.0)
            .pad_y(nest.pad(1.0));
        if !chosen.is_empty() {
            shell = shell.pad_x(nest.pad(1.0), nest.pad(1.0));
        }
        let words: Vec<&str> = chosen.iter().map(|n| n.label.as_str()).collect();
        let b = shell
            .child(chips)
            .chevron()
            .build(cx)
            .w_full()
            .value_text(words.join(", "))
            .expanded(self.model.open)
            .has_popup(Popup::Tree);
        pressable(t, b, false)
    }

    fn tree(&self, cx: &Cx, key: &str, get: fn(&mut S) -> &mut TreeSelectModel) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let mut rows = Vec::new();
        lines(&self.roots, &self.model.expanded, 0, None, &mut rows);
        let active = self
            .model
            .active
            .as_ref()
            .and_then(|id| rows.iter().position(|l| &l.node.id == id))
            .unwrap_or(0);
        let tree_key = format!("{key}:tree");
        let row_key = |id: &str| format!("{key}:row:{id}");
        let multiple = self.multiple;

        // What choosing each row makes of the value; `None` where it only opens and shuts.
        let choose: Rc<[Option<BTreeSet<String>>]> = rows
            .iter()
            .map(|l| {
                if multiple {
                    Some(toggle_check_node(&self.roots, &self.value, &l.node.id))
                } else {
                    l.node
                        .children
                        .is_empty()
                        .then(|| BTreeSet::from([l.node.id.clone()]))
                }
            })
            .collect();

        // The popup grows and shrinks with the rows as they unfold.
        let mut tree = eased_height(col().key(tree_key.clone()))
            .role(Role::Tree)
            .label(self.labels.name.clone())
            .max_h(scaled(t, 280.0))
            .min_w(scaled(t, 240.0))
            .scroll_y()
            .hover_group()
            .focusable()
            .focus_ring(Color::TRANSPARENT);
        if multiple {
            tree = tree.multiselectable();
        }
        if let Some(l) = rows.get(active) {
            tree = tree.active_descendant(row_key(&l.node.id));
        }
        // Each row's id, parent, whether it is a branch and whether that is open.
        let keys: Vec<(String, Option<usize>, bool, bool)> = rows
            .iter()
            .map(|l| {
                (
                    l.node.id.clone(),
                    l.parent,
                    !l.node.children.is_empty(),
                    self.model.expanded.contains(&l.node.id),
                )
            })
            .collect();
        let (on_change, choose_keys, prefix) =
            (self.on_change.clone(), Rc::clone(&choose), key.to_string());
        tree = tree.on_key_with(move |s, a: &mut Act, ev: &KeyEvent| {
            let m = ev.mods;
            if m.cmd || m.ctrl || m.alt || keys.is_empty() {
                return false;
            }
            let last = keys.len() - 1;
            let (id, parent, branch, open) = &keys[active];
            let into = if a.rtl() { "ArrowLeft" } else { "ArrowRight" };
            let out = if a.rtl() { "ArrowRight" } else { "ArrowLeft" };
            let to = match ev.key.as_str() {
                "ArrowDown" => (active + 1).min(last),
                "ArrowUp" => active.saturating_sub(1),
                "Home" => 0,
                "End" => last,
                k if k == into => {
                    if *branch && !*open {
                        get(s).set_expanded(id, true);
                        return true;
                    }
                    if *branch {
                        (active + 1).min(last)
                    } else {
                        active
                    }
                }
                k if k == out => {
                    if *branch && *open {
                        get(s).set_expanded(id, false);
                        return true;
                    }
                    parent.unwrap_or(active)
                }
                "Enter" | " " | "Space" => {
                    match &choose_keys[active] {
                        Some(next) => {
                            get(s).active = Some(id.clone());
                            if !multiple {
                                get(s).close();
                            }
                            if let Some(f) = &on_change {
                                f(s, a, next.clone());
                            }
                        }
                        None => get(s).set_expanded(id, !*open),
                    }
                    return true;
                }
                _ => return false,
            };
            let id = keys[to].0.clone();
            a.scroll_into_view(format!("{prefix}:row:{id}"));
            get(s).active = Some(id);
            true
        });

        let focused = cx.focus_within(&tree_key);
        // As high as the rows of every other list of options.
        let row_h = scaled(t, 28.0);
        for (i, line) in rows.iter().enumerate() {
            let node = line.node;
            let branch = !node.children.is_empty();
            let expanded = branch && self.model.expanded.contains(&node.id);
            let state = node.check_state(&self.value);
            let chosen = !multiple && self.value.contains(&node.id);
            let lit = i == active && focused;
            let mut r = row()
                .key(row_key(&node.id))
                .role(Role::TreeItem)
                .label(node.label.clone())
                .tree_level(u8::try_from(line.depth + 1).unwrap_or(u8::MAX))
                .a11y_position(line.pos, line.siblings)
                .h(row_h)
                .shrink(0.0)
                .align(Align::Center)
                .gap(t.spacing.s2)
                .pad_start(t.spacing.s1 + 18.0 * line.depth as f32)
                .pad_end(t.spacing.s2)
                .radius(menu_row_radius(t))
                .fill(if lit {
                    selected_fill(t)
                } else {
                    Color::TRANSPARENT
                })
                .hover_fill(if lit { hover_selected(t) } else { hover(t) })
                .cursor(weft::Cursor::Pointer);
            if lit {
                r = r.yield_fill(Color::TRANSPARENT);
            }
            if branch {
                r = r.expanded(expanded);
            }
            if multiple {
                r = r.checked(state == Check::On);
                if state == Check::Mixed {
                    r = r.mixed();
                }
            } else {
                r = r.selected(chosen);
            }
            let slot = el().size(16.0, 16.0).shrink(0.0).center();
            r = r.child(if branch {
                let id = node.id.clone();
                let toggle = slot
                    .key(format!("{key}:toggle:{}", node.id))
                    .size(24.0, 24.0)
                    .margin_xy(-4.0, 0.0)
                    .a11y_hidden(true)
                    .on_press_with(move |s, _| get(s).set_expanded(&id, !expanded));
                row_chevron(t, toggle, expanded)
            } else if chosen {
                // Before the words, where every list of options has its check.
                slot.child(icon(Builtin::Check).size(14.0).color(c.text_strong).el())
            } else {
                slot
            });
            if multiple {
                r = r.child(check_box(
                    cx,
                    format!("{key}:box:{}", node.id),
                    match state {
                        Check::On => Some(true),
                        Check::Mixed => None,
                        Check::Off => Some(false),
                    },
                ));
            }
            r = r.child(
                text(node.label.clone())
                    .font_size(t.text.menu)
                    .weight(if chosen {
                        t.text.weight.semibold
                    } else {
                        t.text.weight.regular
                    })
                    .color(if chosen {
                        tone_ink(t, Tone::Accent)
                    } else {
                        c.text_strong
                    })
                    .max_lines(1)
                    .tooltip_when_cut()
                    .grow(1.0)
                    .min_w(0.0),
            );
            let next = choose[i].clone();
            let (id, on_change, field) =
                (node.id.clone(), self.on_change.clone(), tree_key.clone());
            r = r.on_press_with(move |s, a| {
                a.focus(field.clone());
                let m = get(s);
                m.active = Some(id.clone());
                match &next {
                    Some(next) => {
                        if !multiple {
                            m.close();
                        }
                        if let Some(f) = &on_change {
                            f(s, a, next.clone());
                        }
                    }
                    None => m.set_expanded(&id, !expanded),
                }
            });
            let unfold = line.parent.map(|p| (i - p - 1) as f32 * row_h);
            tree = tree.child(expand_row(r, unfold));
        }
        tree
    }
}

fn find<'a>(nodes: &'a [CheckTreeNode], id: &str) -> Option<&'a CheckTreeNode> {
    nodes.iter().find_map(|n| {
        if n.id == id {
            Some(n)
        } else {
            find(&n.children, id)
        }
    })
}
