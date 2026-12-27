//! [`Cascader`]: a choice made level by level, the levels side by side.

use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Color, Cx, El, Key, KeyEvent, Role, col, el, row, text, text_field,
};

use super::{nothing, popup, search_head, trigger, trigger_key, trigger_words};
use crate::button::{ButtonSize, IconButton};
use crate::choice::Tone;
use crate::look::{
    Handler, Travel, eased_height, eased_width, hover, reveal_slip, scaled, switch_in,
};
use crate::option_row::{OptionRow, menu_inset};

/// How wide one level is, px at the default text size.
const LEVEL_W: f32 = 184.0;
/// The window below which one level shows at a time.
const NARROW: f32 = 600.0;
/// How many matches of a search are listed.
const HITS: usize = 60;

/// One choice of a [`Cascader`], with the choices under it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CascadeNode {
    /// What the app knows it by.
    pub id: String,
    /// Its words.
    pub label: String,
    /// A picture before them.
    pub icon: Option<Builtin>,
    /// Shown but not to be chosen or opened.
    pub disabled: bool,
    /// The next level under it; none for a choice itself.
    pub children: Vec<CascadeNode>,
}

impl CascadeNode {
    /// A choice with no level under it yet.
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> CascadeNode {
        CascadeNode {
            id: id.into(),
            label: label.into(),
            icon: None,
            disabled: false,
            children: Vec::new(),
        }
    }

    /// A picture before its words.
    pub fn icon(mut self, glyph: Builtin) -> Self {
        self.icon = Some(glyph);
        self
    }

    /// The level under it.
    pub fn children(mut self, children: impl IntoIterator<Item = CascadeNode>) -> Self {
        self.children = children.into_iter().collect();
        self
    }

    /// Shown dimmed, and passed by.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

/// The words of the levels the ids of `path` go through, as far as they are there.
pub fn cascade_labels<'a>(nodes: &'a [CascadeNode], path: &[String]) -> Vec<&'a str> {
    let mut level = nodes;
    let mut out = Vec::new();
    for id in path {
        let Some(n) = level.iter().find(|n| &n.id == id) else {
            break;
        };
        out.push(n.label.as_str());
        level = &n.children;
    }
    out
}

/// The whole paths (places, level by level) to the choices whose words, joined by `separator`,
/// match `query`, the best first.
pub fn cascade_search(nodes: &[CascadeNode], query: &str, separator: &str) -> Vec<Vec<usize>> {
    fn walk(
        nodes: &[CascadeNode],
        query: &str,
        separator: &str,
        path: &mut Vec<usize>,
        words: &mut String,
        out: &mut Vec<(i32, Vec<usize>)>,
    ) {
        for (i, n) in nodes.iter().enumerate() {
            if n.disabled {
                continue;
            }
            let len = words.len();
            if !path.is_empty() {
                words.push_str(separator);
            }
            words.push_str(&n.label);
            path.push(i);
            if n.children.is_empty() {
                if let Some((score, _)) = crate::search::fuzzy(query, words) {
                    out.push((score, path.clone()));
                }
            } else {
                walk(&n.children, query, separator, path, words, out);
            }
            path.pop();
            words.truncate(len);
        }
    }
    let query = query.trim();
    if query.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    walk(
        nodes,
        query,
        separator,
        &mut Vec::new(),
        &mut String::new(),
        &mut out,
    );
    out.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
    out.truncate(HITS);
    out.into_iter().map(|(_, p)| p).collect()
}

/// The level that `path` (places) leads into.
fn level<'a>(nodes: &'a [CascadeNode], path: &[usize]) -> &'a [CascadeNode] {
    path.iter()
        .try_fold(nodes, |l, &i| l.get(i).map(|n| n.children.as_slice()))
        .unwrap_or_default()
}

fn first(nodes: &[CascadeNode]) -> Option<usize> {
    nodes.iter().position(|n| !n.disabled)
}

/// The next place to stand on in `nodes` from `at`, the ends joined.
fn step(nodes: &[CascadeNode], at: usize, forward: bool) -> usize {
    let n = nodes.len();
    (1..=n)
        .map(|k| {
            if forward {
                (at + k) % n
            } else {
                (at + n - k % n) % n
            }
        })
        .find(|&i| !nodes[i].disabled)
        .unwrap_or(at)
}

/// The places of the ids of `path`, as far as they are there.
fn places(nodes: &[CascadeNode], path: &[String]) -> Vec<usize> {
    let mut level = nodes;
    let mut out = Vec::new();
    for id in path {
        let Some(i) = level.iter().position(|n| &n.id == id) else {
            break;
        };
        out.push(i);
        level = &level[i].children;
    }
    out
}

/// What a [`Cascader`] keeps between frames: whether it is open, the search, and where the
/// keys stand.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CascaderModel {
    open: bool,
    query: String,
    /// The places walked, the last one lit.
    cursor: Vec<usize>,
    hit: usize,
    back: bool,
}

impl CascaderModel {
    /// Whether the popup is open.
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Closes the popup and forgets the search.
    pub fn close(&mut self) {
        self.open = false;
        self.query.clear();
        self.hit = 0;
    }
}

/// The words of a [`Cascader`], which the app gives.
#[derive(Clone, Debug)]
pub struct CascaderLabels {
    /// The control's name ("Category").
    pub name: String,
    /// What the button says with nothing chosen.
    pub placeholder: String,
    /// The search field's name.
    pub search: String,
    /// What the empty search field says.
    pub search_placeholder: String,
    /// What the list says when nothing matches.
    pub no_matches: String,
    /// The name of the button that goes a level up in a narrow window.
    pub back: String,
}

/// The key of the row at a path of places.
type RowKey = Rc<dyn Fn(&[usize]) -> String>;

/// Takes the choice at a path of places and closes the popup.
type Choose<S> = Rc<dyn Fn(&mut S, &mut Act, &[usize])>;

/// A choice made level by level: a button that opens the levels side by side, with a search
/// over whole paths. The focus stays in the search field: Up and Down walk a level, Right (or
/// Enter) goes into a level, Left comes back, Enter on a choice takes it, and Escape closes. A
/// window too narrow for the columns shows one level at a time, with a way back.
pub struct Cascader<S> {
    key: Key,
    labels: CascaderLabels,
    nodes: Vec<CascadeNode>,
    value: Vec<String>,
    separator: String,
    model: CascaderModel,
    get: Option<fn(&mut S) -> &mut CascaderModel>,
    on_change: Option<Handler<S, Vec<String>>>,
}

impl<S: 'static> Cascader<S> {
    /// A cascader over `nodes`, the first level.
    pub fn new(
        key: impl Into<Key>,
        labels: CascaderLabels,
        nodes: impl IntoIterator<Item = CascadeNode>,
    ) -> Cascader<S> {
        Cascader {
            key: key.into(),
            labels,
            nodes: nodes.into_iter().collect(),
            value: Vec::new(),
            separator: " / ".into(),
            model: CascaderModel::default(),
            get: None,
            on_change: None,
        }
    }

    /// The ids of the chosen path, from the first level down.
    pub fn value(mut self, path: &[String]) -> Self {
        self.value = path.to_vec();
        self
    }

    /// What is written between the levels of a path (" / " by default).
    pub fn separator(mut self, words: impl Into<String>) -> Self {
        self.separator = words.into();
        self
    }

    /// The model the app keeps.
    pub fn bind(mut self, model: &CascaderModel, get: fn(&mut S) -> &mut CascaderModel) -> Self {
        self.model = model.clone();
        self.get = Some(get);
        self
    }

    /// Runs with the ids of the path that was chosen.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, Vec<String>) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Builds the button, and the popup while it is open.
    pub fn build(self, cx: &Cx) -> El<S> {
        let key = self.key.as_str().to_string();
        let shown = cascade_labels(&self.nodes, &self.value).join(&self.separator);
        let shown = (!shown.is_empty()).then_some(shown);
        let mut button = trigger(
            cx,
            &key,
            &self.labels.name,
            trigger_words(cx, shown.as_deref(), &self.labels.placeholder),
            shown.as_deref(),
            self.model.open,
            None,
        );
        let Some(get) = self.get else {
            return col().key(key).w_full().child(button);
        };
        let start = {
            let mut at = places(&self.nodes, &self.value);
            if at.is_empty() {
                at.extend(first(&self.nodes));
            }
            at
        };
        button = button.on_press_with(move |s, _| {
            let m = get(s);
            if m.open {
                m.close();
            } else {
                m.open = true;
                m.back = false;
                m.cursor.clone_from(&start);
            }
        });
        let mut out = col().key(key.clone()).w_full().child(button);
        if self.model.open {
            out = out.child(self.panel(cx, &key, get));
        }
        out
    }

    fn panel(self, cx: &Cx, key: &str, get: fn(&mut S) -> &mut CascaderModel) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let narrow = cx.size().0 < NARROW;
        let searching = !self.model.query.trim().is_empty();
        // A cursor the nodes no longer hold is cut back to what is there.
        let mut cursor = Vec::new();
        for &i in &self.model.cursor {
            if i >= level(&self.nodes, &cursor).len() {
                break;
            }
            cursor.push(i);
        }
        if cursor.is_empty() {
            cursor.extend(first(&self.nodes));
        }
        let hits = cascade_search(&self.nodes, &self.model.query, &self.separator);
        let hit = self.model.hit.min(hits.len().saturating_sub(1));
        let row_key: RowKey = {
            let key = key.to_string();
            Rc::new(move |path: &[usize]| {
                path.iter()
                    .fold(format!("{key}:opt"), |k, i| format!("{k}:{i}"))
            })
        };
        let hit_key = |i: usize| format!("{key}:hit:{i}");
        let list_key = format!("{key}:list");

        let nodes = Rc::new(self.nodes);
        let hits = Rc::new(hits);
        let choose: Choose<S> = {
            let (nodes, on_change) = (Rc::clone(&nodes), self.on_change.clone());
            Rc::new(move |s: &mut S, a: &mut Act, path: &[usize]| {
                let mut l = nodes.as_slice();
                let mut ids = Vec::with_capacity(path.len());
                for &i in path {
                    let Some(n) = l.get(i) else { return };
                    ids.push(n.id.clone());
                    l = &n.children;
                }
                get(s).close();
                if let Some(f) = &on_change {
                    f(s, a, ids);
                }
            })
        };

        let field = {
            let hit_key_of = |i: usize| format!("{key}:hit:{i}");
            let (nodes, hits, choose) = (Rc::clone(&nodes), Rc::clone(&hits), Rc::clone(&choose));
            let (walk_key, walked) = (Rc::clone(&row_key), cursor.clone());
            let hit_key = format!("{key}:hit");
            let mut field = text_field(format!("{key}:search"))
                .label(self.labels.search.clone())
                .value(&self.model.query)
                .placeholder(&self.labels.search_placeholder)
                .controls(list_key.clone())
                .on_change(move |s, _, q: &str| {
                    let m = get(s);
                    m.query = q.to_string();
                    m.hit = 0;
                })
                .on_key_with(move |s, a: &mut Act, ev: &KeyEvent| {
                    let m = ev.mods;
                    if m.cmd || m.ctrl || m.alt {
                        return false;
                    }
                    let name = ev.key.as_str();
                    if name == "Escape" {
                        get(s).close();
                        return true;
                    }
                    let searching = !get(s).query.trim().is_empty();
                    if searching {
                        let n = hits.len();
                        if n == 0 {
                            return false;
                        }
                        let to = match name {
                            "ArrowDown" => (hit + 1) % n,
                            "ArrowUp" => (hit + n - 1) % n,
                            "Enter" => {
                                choose(s, a, &hits[hit]);
                                return true;
                            }
                            _ => return false,
                        };
                        get(s).hit = to;
                        a.scroll_into_view(format!("{hit_key}:{to}"));
                        return true;
                    }
                    let Some(&at) = walked.last() else {
                        return false;
                    };
                    let up = &walked[..walked.len() - 1];
                    let here = level(&nodes, up);
                    let into = if a.rtl() { "ArrowLeft" } else { "ArrowRight" };
                    let out = if a.rtl() { "ArrowRight" } else { "ArrowLeft" };
                    let mut to = walked.clone();
                    let last = to.len() - 1;
                    let branch = here
                        .get(at)
                        .is_some_and(|n| !n.disabled && !n.children.is_empty());
                    let back = match name {
                        "ArrowDown" => {
                            to[last] = step(here, at, true);
                            get(s).back
                        }
                        "ArrowUp" => {
                            to[last] = step(here, at, false);
                            get(s).back
                        }
                        "Home" => {
                            to[last] = first(here).unwrap_or(at);
                            get(s).back
                        }
                        "End" => {
                            to[last] = here.iter().rposition(|n| !n.disabled).unwrap_or(at);
                            get(s).back
                        }
                        k if (k == into || k == "Enter") && branch => {
                            let Some(i) = first(&here[at].children) else {
                                return true;
                            };
                            to.push(i);
                            false
                        }
                        k if k == out => {
                            if to.len() > 1 {
                                to.pop();
                            }
                            true
                        }
                        "Enter" => {
                            if here.get(at).is_some_and(|n| !n.disabled) {
                                choose(s, a, &to);
                            }
                            return true;
                        }
                        k if k == into => return true,
                        _ => return false,
                    };
                    a.scroll_into_view(walk_key(&to));
                    let m = get(s);
                    m.cursor = to;
                    m.back = back;
                    true
                });
            field = field.active_descendant(if searching {
                hit_key_of(hit)
            } else {
                row_key(&cursor)
            });
            field
        };

        let level_w = scaled(t, LEVEL_W);
        let height = scaled(t, 248.0);
        // Each level brings its own inset, the menu's on all four sides, and the lines between
        // them run from the search to the bottom of the popup.
        let inset = menu_inset(t);
        let column_w = level_w + 2.0 * inset;
        // The popup is at least two levels wide, a choice at the first level included, and a
        // search is as wide as the levels it is over, so walking and typing do not make it jump.
        let under = usize::from(!level(&nodes, &cursor).is_empty());
        let columns_n = (cursor.len() + under).max(2) as f32;
        let width = column_w * columns_n + columns_n - 1.0;
        let body = if searching {
            let mut list = col()
                .key(list_key)
                .role(Role::ListBox)
                .label(self.labels.name.clone())
                .w_full()
                .max_h(height)
                .pad(inset)
                .scroll_y()
                .hover_group();
            if hits.is_empty() {
                list = list.child(nothing(cx, key, &self.labels.no_matches));
            }
            for (i, path) in hits.iter().enumerate() {
                let mut l = nodes.as_slice();
                let mut words = String::new();
                for (d, &p) in path.iter().enumerate() {
                    if d > 0 {
                        words.push_str(&self.separator);
                    }
                    words.push_str(&l[p].label);
                    l = &l[p].children;
                }
                let matched = crate::search::fuzzy(self.model.query.trim(), &words)
                    .map(|(_, at)| at)
                    .unwrap_or_default();
                let (choose, path) = (Rc::clone(&choose), path.clone());
                list = list.child(
                    OptionRow::new(hit_key(i), words)
                        .in_menu(true)
                        .matched(matched)
                        .highlighted(i == hit)
                        .on_press(move |s, a| choose(s, a, &path))
                        .build(cx),
                );
            }
            list
        } else {
            let depth = cursor.len();
            // The columns: each level walked, and what is under the lit choice.
            let mut shown: Vec<usize> = (0..depth).collect();
            shown.extend((under == 1).then_some(depth));
            if narrow {
                shown = vec![depth - 1];
            }
            let value = places(&nodes, &self.value);
            let mut columns = row().key(list_key).w_full().align(Align::Stretch);
            for (n, &d) in shown.iter().enumerate() {
                let up = &cursor[..d];
                if n > 0 {
                    columns = columns.child(el().w(1.0).shrink(0.0).fill(c.line));
                }
                let parent = up
                    .split_last()
                    .and_then(|(&i, above)| level(&nodes, above).get(i));
                let name = parent.map_or(self.labels.name.as_str(), |p| p.label.as_str());
                let mut list = col()
                    .role(Role::ListBox)
                    .label(name)
                    .w_full()
                    .max_h(height)
                    .pad(inset)
                    .scroll_y()
                    .hover_group();
                for (i, node) in level(&nodes, up).iter().enumerate() {
                    let mut path = up.to_vec();
                    path.push(i);
                    let lit = d + 1 == depth && cursor[d] == i;
                    let walked = d + 1 < depth && cursor[d] == i;
                    let chosen = value.starts_with(&path);
                    let branch = !node.children.is_empty();
                    let mut option = OptionRow::new(row_key(&path), node.label.clone())
                        .in_menu(true)
                        .end_check(chosen && !branch)
                        .submenu(branch)
                        .chosen(chosen)
                        .selected(chosen)
                        .disabled(node.disabled)
                        .highlighted(lit);
                    if let Some(g) = node.icon {
                        option = option.icon(g);
                    }
                    let (choose, to) = (Rc::clone(&choose), path);
                    let into = first(&node.children);
                    let field = format!("{key}:search");
                    let mut item = option
                        .on_press(move |s, a| {
                            a.focus(field.clone());
                            if branch {
                                let m = get(s);
                                m.cursor.clone_from(&to);
                                m.cursor.extend(into);
                                m.back = false;
                            } else {
                                choose(s, a, &to);
                            }
                        })
                        .build(cx);
                    if walked {
                        // The way here, quieter than where the keys are; it gives its light up
                        // to the row the pointer is on, as every row does.
                        item = item.fill(hover(t)).yield_fill(Color::TRANSPARENT);
                    }
                    list = list.child(item);
                }
                let mut column = if narrow {
                    col().w_full()
                } else {
                    col().w(column_w).shrink(0.0)
                };
                if narrow && d > 0 {
                    let up_one = up.to_vec();
                    let label = name.to_string();
                    column = column.child(
                        row()
                            .align(Align::Center)
                            .gap(t.spacing.s2)
                            .pad(inset)
                            .child(
                                IconButton::new(
                                    format!("{key}:back"),
                                    self.labels.back.clone(),
                                    Builtin::ChevronLeft,
                                )
                                .size(ButtonSize::XSmall)
                                .tone(Tone::Neutral)
                                .on_press(move |s, _| {
                                    let m = get(s);
                                    m.cursor.clone_from(&up_one);
                                    m.back = true;
                                })
                                .build(cx),
                            )
                            .child(
                                text(label)
                                    .font_size(t.text.sm.size)
                                    .weight(t.text.weight.semibold)
                                    .color(c.text_strong),
                            ),
                    );
                }
                let column = column.child(list);
                let k = format!(
                    "{key}:level:{}",
                    up.iter().map(|i| format!("{i}.")).collect::<String>()
                );
                columns = columns.child(if narrow {
                    let travel = if self.model.back {
                        Travel::Back
                    } else {
                        Travel::Forward
                    };
                    switch_in(k, travel, t, column)
                } else {
                    // Another level takes the place of the one that was there at once: two of
                    // them fading through each other cannot be read.
                    column.key(k).enter(reveal_slip(0.0))
                });
            }
            if !narrow && shown.len() == 1 {
                columns = columns.child(el().w(1.0).shrink(0.0).fill(c.line));
            }
            columns
        };
        let body = eased_height(col().key(format!("{key}:body")).w_full().child(body));

        let search = search_head(cx, key, field);
        let popup = popup(cx, key, trigger_key(key), &self.labels.name, move |s| {
            get(s).close()
        })
        .initial_focus(format!("{key}:search"))
        .pad(0.0);
        let (popup, body) = if narrow {
            (popup.match_anchor_width(), body)
        } else {
            // The search above goes with the levels on every frame of their way to a new width.
            (popup, eased_width(body.w(width)))
        };
        popup.child(col().child(search).child(body))
    }
}
