//! Keyboard-navigable sectioned preferences tree ([`PrefsTree`]) supporting five typed setting
//! values: [`PrefsValue::Toggle`], [`PrefsValue::Choice`], [`PrefsValue::MultiChoice`],
//! [`PrefsValue::Text`], and [`PrefsValue::Number`].

use std::collections::BTreeSet;
use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Color, Cx, El, Family, Key, KeyEvent, Role, col, el, icon, row, text,
    wrap_row,
};

use crate::button::{ButtonSize, ButtonVariant, IconButton};
use crate::card::{CardStyle, card_frame};
use crate::check::{Switch, SwitchSize};
use crate::choice::Tone;
use crate::divider::Divider;
use crate::input_shell::InputSize;
use crate::look::{
    Handler, disclosure_chevron, held, hover, hover_selected, pressable, quick, selected_fill,
};
use crate::tag::{Tag, TagSize};
use crate::text_input::TextInput;
use crate::typography::{Text, TextInk, TypeSize, TypeWeight};

/// Typed preference value rendered inside a [`PrefsNode`].
#[derive(Clone, Debug, PartialEq)]
pub enum PrefsValue {
    /// Boolean on/off switch.
    Toggle(bool),
    /// Single selection among `(id, display_label)` options.
    Choice {
        /// Identifier of the currently selected option.
        selected: String,
        /// Available `(id, display_label)` options.
        options: Vec<(String, String)>,
    },
    /// Multi-selection among `(id, display_label)` options.
    MultiChoice {
        /// Identifiers of currently enabled options.
        selected: Vec<String>,
        /// Available `(id, display_label)` options.
        options: Vec<(String, String)>,
    },
    /// Single-line editable text value.
    Text {
        /// Current text content.
        value: String,
        /// Placeholder shown when empty.
        placeholder: String,
    },
    /// Bounded numeric stepper value.
    Number {
        /// Current numeric value.
        value: f64,
        /// Inclusive lower bound.
        min: f64,
        /// Inclusive upper bound.
        max: f64,
        /// Step increment for `-` / `+` buttons and keyboard arrows.
        step: f64,
        /// Caller-supplied unit suffix (for example `"px"`, `"ms"`, `"%"`).
        unit: String,
    },
}

/// One setting row inside a [`PrefsSection`].
#[derive(Clone, Debug, PartialEq)]
pub struct PrefsNode {
    /// Unique node identifier.
    pub id: String,
    /// Setting title.
    pub label: String,
    /// Optional explanatory description beneath the title.
    pub description: Option<String>,
    /// Typed setting value and editor configuration.
    pub value: PrefsValue,
    /// Marks the setting as modified from its default (displays a dot and optional reset action).
    pub modified: bool,
    /// Prevents edits when `true`.
    pub disabled: bool,
}

impl PrefsNode {
    /// Creates an enabled preference node with `id`, `label`, and `value`.
    pub fn new(id: impl Into<String>, label: impl Into<String>, value: PrefsValue) -> PrefsNode {
        PrefsNode {
            id: id.into(),
            label: label.into(),
            description: None,
            value,
            modified: false,
            disabled: false,
        }
    }

    /// Sets explanatory helper copy under the setting title.
    pub fn description(mut self, words: impl Into<String>) -> Self {
        self.description = Some(words.into());
        self
    }

    /// Marks the node as modified from its default value.
    pub fn modified(mut self, on: bool) -> Self {
        self.modified = on;
        self
    }

    /// Disables editing for this node when `true`.
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }
}

/// One collapsible group of [`PrefsNode`] rows inside a [`PrefsTree`].
#[derive(Clone, Debug, PartialEq)]
pub struct PrefsSection {
    /// Stable section identifier.
    pub id: String,
    /// Section heading.
    pub title: String,
    /// Optional leading vector icon.
    pub icon: Option<Builtin>,
    /// Ordered preference nodes belonging to this section.
    pub nodes: Vec<PrefsNode>,
}

impl PrefsSection {
    /// Creates a preference section with `id`, `title`, and `nodes`.
    pub fn new(
        id: impl Into<String>,
        title: impl Into<String>,
        nodes: impl IntoIterator<Item = PrefsNode>,
    ) -> PrefsSection {
        PrefsSection {
            id: id.into(),
            title: title.into(),
            icon: None,
            nodes: nodes.into_iter().collect(),
        }
    }

    /// Sets an optional leading icon on the section header.
    pub fn icon(mut self, glyph: Builtin) -> Self {
        self.icon = Some(glyph);
        self
    }
}

/// Caller-supplied words for [`PrefsTree`] (zero hardcoded English in the kit).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PrefsTreeLabels {
    /// Accessible name of the preferences tree.
    pub name: String,
    /// Accessible label for the filter input.
    pub search_label: String,
    /// Placeholder text for the filter input.
    pub search_placeholder: String,
    /// Empty-state text when no preference matches the filter query.
    pub empty: String,
    /// Accessible name and tooltip for the per-row reset button.
    pub reset: String,
    /// Accessible name for the numeric decrease (`-`) button.
    pub decrease: String,
    /// Accessible name for the numeric increase (`+`) button.
    pub increase: String,
    /// Accessible/visible badge label indicating a modified setting.
    pub modified_badge: String,
}

/// Filters `sections` by case-insensitive substring `query` across section titles and node
/// labels/descriptions.
pub fn filter_prefs_sections(sections: &[PrefsSection], query: &str) -> Vec<PrefsSection> {
    let q = query.trim().to_ascii_lowercase();
    if q.is_empty() {
        return sections.to_vec();
    }
    let mut out = Vec::new();
    for sec in sections {
        let sec_hit = sec.title.to_ascii_lowercase().contains(&q);
        let nodes: Vec<PrefsNode> = if sec_hit {
            sec.nodes.clone()
        } else {
            sec.nodes
                .iter()
                .filter(|n| {
                    n.label.to_ascii_lowercase().contains(&q)
                        || n.description
                            .as_deref()
                            .is_some_and(|d| d.to_ascii_lowercase().contains(&q))
                })
                .cloned()
                .collect()
        };
        if !nodes.is_empty() {
            out.push(PrefsSection {
                id: sec.id.clone(),
                title: sec.title.clone(),
                icon: sec.icon,
                nodes,
            });
        }
    }
    out
}

fn step_number(value: f64, min: f64, max: f64, step: f64, dir: f64) -> f64 {
    let lo = if min.is_finite() { min } else { 0.0 };
    let hi = if max.is_finite() { max.max(lo) } else { lo };
    let cur = if value.is_finite() {
        value.clamp(lo, hi)
    } else {
        lo
    };
    let s = if step.is_finite() && step > 0.0 {
        step
    } else {
        1.0
    };
    let next = (cur + dir * s).clamp(lo, hi);
    // Avoid floating-point drift like 0.30000000000000004
    (next * 10_000.0).round() / 10_000.0
}

fn format_number(value: f64, unit: &str) -> String {
    let v = if value.is_finite() { value } else { 0.0 };
    let num = if (v - v.round()).abs() < 1e-6 {
        format!("{:.0}", v)
    } else {
        format!("{:.2}", v)
    };
    if unit.is_empty() {
        num
    } else {
        format!("{num} {unit}")
    }
}

type ChangeHandler<S> = Rc<dyn Fn(&mut S, &mut Act, String, PrefsValue)>;

/// Keyboard-navigable sectioned preferences tree with collapsible sections, live search filter,
/// modified markers, per-row reset actions, and five typed editors.
pub struct PrefsTree<S> {
    key: Key,
    labels: PrefsTreeLabels,
    sections: Vec<PrefsSection>,
    collapsed: BTreeSet<String>,
    active: Option<String>,
    query: String,
    on_toggle_section: Option<Handler<S, String>>,
    on_focus_node: Option<Handler<S, String>>,
    on_change: Option<ChangeHandler<S>>,
    on_reset: Option<Handler<S, String>>,
    on_query: Option<Handler<S, String>>,
}

impl<S: 'static> PrefsTree<S> {
    /// Creates a preferences tree displaying `sections` with `labels`.
    pub fn new(
        key: impl Into<Key>,
        labels: PrefsTreeLabels,
        sections: impl IntoIterator<Item = PrefsSection>,
    ) -> PrefsTree<S> {
        PrefsTree {
            key: key.into(),
            labels,
            sections: sections.into_iter().collect(),
            collapsed: BTreeSet::new(),
            active: None,
            query: String::new(),
            on_toggle_section: None,
            on_focus_node: None,
            on_change: None,
            on_reset: None,
            on_query: None,
        }
    }

    /// Sets the set of collapsed section identifiers.
    pub fn collapsed(mut self, ids: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.collapsed = ids.into_iter().map(Into::into).collect();
        self
    }

    /// Sets the currently keyboard-focused preference node identifier.
    pub fn active(mut self, node_id: Option<String>) -> Self {
        self.active = node_id;
        self
    }

    /// Sets the current search filter query.
    pub fn query(mut self, words: impl Into<String>) -> Self {
        self.query = words.into();
        self
    }

    /// Called when a section header is clicked to expand or collapse.
    pub fn on_toggle_section(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_toggle_section = Some(Rc::new(f));
        self
    }

    /// Called when keyboard navigation or row clicks move focus to a node id.
    pub fn on_focus_node(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_focus_node = Some(Rc::new(f));
        self
    }

    /// Called with `(node_id, new_value)` whenever a setting is edited.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, String, PrefsValue) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Called with `node_id` when a modified row's reset button is pressed.
    pub fn on_reset(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_reset = Some(Rc::new(f));
        self
    }

    /// Displays a top search bar and calls `f` as the filter query changes.
    pub fn on_query(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_query = Some(Rc::new(f));
        self
    }

    /// Builds the sectioned preferences tree element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key_str = self.key.as_str().to_string();
        let filtered = filter_prefs_sections(&self.sections, &self.query);

        let mut visible_nodes: Vec<String> = Vec::new();
        for sec in &filtered {
            if !self.collapsed.contains(&sec.id) {
                for n in &sec.nodes {
                    visible_nodes.push(n.id.clone());
                }
            }
        }

        let mut root_col = col().w_full().clip();

        if let Some(cb_q) = self.on_query {
            let search = TextInput::new(
                format!("{key_str}:search"),
                self.labels.search_label.clone(),
                self.query.clone(),
            )
            .size(InputSize::Small)
            .leading_icon(Builtin::Search)
            .placeholder(self.labels.search_placeholder.clone())
            .clearable(true)
            .on_change(move |s, a, v| cb_q(s, a, v))
            .build(cx);
            root_col = root_col
                .child(
                    row()
                        .w_full()
                        .pad(t.spacing.s3)
                        .fill(c.sunken)
                        .child(search),
                )
                .child(Divider::horizontal().build(cx));
        }

        if filtered.is_empty() {
            root_col = root_col.child(
                row()
                    .w_full()
                    .h(t.spacing.s8 + t.spacing.s4 + t.spacing.s1)
                    .center()
                    .child(
                        Text::new(self.labels.empty.clone())
                            .size(TypeSize::Xs)
                            .ink(TextInk::Muted)
                            .build(cx),
                    ),
            );
        } else {
            for (sec_idx, sec) in filtered.iter().enumerate() {
                if sec_idx > 0 {
                    root_col = root_col.child(Divider::horizontal().build(cx));
                }
                let is_open = !self.collapsed.contains(&sec.id);
                let mut hdr = row()
                    .key(format!("{key_str}:sec:{}", sec.id))
                    .role(Role::Button)
                    .label(sec.title.clone())
                    .expanded(is_open)
                    .w_full()
                    .h(t.spacing.s6 + t.spacing.s1 * 0.5)
                    .pad_xy(t.spacing.s3, 0.0)
                    .gap(t.spacing.s2)
                    .align(Align::Center)
                    .fill(c.sunken)
                    .hover_fill(hover(t))
                    .pressed_fill(held(t))
                    .animate(quick(t))
                    .child(disclosure_chevron(is_open, 12.0, c.text_muted));
                if let Some(g) = sec.icon {
                    hdr = hdr.child(icon(g).size(13.0).color(c.text_muted).el().shrink(0.0));
                }
                hdr = hdr.child(
                    Text::new(sec.title.clone())
                        .size(TypeSize::Xs)
                        .weight(TypeWeight::Semibold)
                        .ink(TextInk::Strong)
                        .build(cx)
                        .grow(1.0),
                );
                if let Some(cb_sec) = &self.on_toggle_section {
                    let f = Rc::clone(cb_sec);
                    let sid = sec.id.clone();
                    hdr = pressable(
                        t,
                        hdr.on_press_with(move |s, a| f(s, a, sid.clone())),
                        false,
                    );
                }
                root_col = root_col.child(hdr);

                if !is_open {
                    continue;
                }

                for node in &sec.nodes {
                    root_col = root_col.child(Divider::horizontal().build(cx));
                    let is_active = self.active.as_deref() == Some(node.id.as_str());
                    let node_key = format!("{key_str}:node:{}", node.id);

                    let mut title_line = row()
                        .align(Align::Center)
                        .gap((t.spacing.s1 + t.spacing.s2) * 0.5)
                        .child(
                            Text::new(node.label.clone())
                                .size(TypeSize::Sm)
                                .weight(TypeWeight::Medium)
                                .ink(TextInk::Strong)
                                .build(cx),
                        );
                    if node.modified {
                        title_line = title_line.child(
                            Tag::new(self.labels.modified_badge.clone())
                                .size(TagSize::XSmall)
                                .tone(Tone::Accent)
                                .build(cx),
                        );
                    }

                    let mut left = col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(t.spacing.s1 * 0.5)
                        .child(title_line);
                    if let Some(desc) = &node.description {
                        left = left.child(
                            Text::new(desc.clone())
                                .size(TypeSize::Xs)
                                .ink(TextInk::Muted)
                                .wrap(true)
                                .build(cx),
                        );
                    }

                    let control: El<S> = match &node.value {
                        PrefsValue::Toggle(on) => {
                            let mut sw =
                                Switch::new(format!("{node_key}:toggle"), node.label.clone())
                                    .size(SwitchSize::Small)
                                    .on(*on)
                                    .disabled(node.disabled)
                                    .hide_label();
                            if let Some(cb) = &self.on_change {
                                let f = Rc::clone(cb);
                                let nid = node.id.clone();
                                sw = sw.on_change(move |s, a, next| {
                                    f(s, a, nid.clone(), PrefsValue::Toggle(next));
                                });
                            }
                            sw.build(cx)
                        }
                        PrefsValue::Choice { selected, options } => {
                            let mut pills = wrap_row()
                                .role(Role::RadioGroup)
                                .label(node.label.clone())
                                .align(Align::Center)
                                .gap(t.spacing.s1);
                            for (oid, olbl) in options {
                                let is_sel = oid == selected;
                                let mut chip = Tag::new(olbl.clone())
                                    .key(format!("{node_key}:opt:{oid}"))
                                    .size(TagSize::Small)
                                    .selected(is_sel);
                                if !node.disabled
                                    && let Some(cb) = &self.on_change
                                {
                                    let f = Rc::clone(cb);
                                    let nid = node.id.clone();
                                    let next_id = oid.clone();
                                    let opts_clone = options.clone();
                                    chip = chip.on_press(move |s, a| {
                                        f(
                                            s,
                                            a,
                                            nid.clone(),
                                            PrefsValue::Choice {
                                                selected: next_id.clone(),
                                                options: opts_clone.clone(),
                                            },
                                        );
                                    });
                                }
                                pills = pills.child(chip.build(cx));
                            }
                            pills
                        }
                        PrefsValue::MultiChoice { selected, options } => {
                            let mut pills = wrap_row()
                                .role(Role::Group)
                                .label(node.label.clone())
                                .align(Align::Center)
                                .gap(t.spacing.s1);
                            for (oid, olbl) in options {
                                let is_sel = selected.iter().any(|x| x == oid);
                                let mut chip = Tag::new(olbl.clone())
                                    .key(format!("{node_key}:mopt:{oid}"))
                                    .size(TagSize::Small)
                                    .selected(is_sel);
                                if !node.disabled
                                    && let Some(cb) = &self.on_change
                                {
                                    let f = Rc::clone(cb);
                                    let nid = node.id.clone();
                                    let toggle_id = oid.clone();
                                    let sel_clone = selected.clone();
                                    let opts_clone = options.clone();
                                    chip = chip.on_press(move |s, a| {
                                        let mut next = sel_clone.clone();
                                        if let Some(pos) = next.iter().position(|x| x == &toggle_id)
                                        {
                                            next.remove(pos);
                                        } else {
                                            next.push(toggle_id.clone());
                                        }
                                        f(
                                            s,
                                            a,
                                            nid.clone(),
                                            PrefsValue::MultiChoice {
                                                selected: next,
                                                options: opts_clone.clone(),
                                            },
                                        );
                                    });
                                }
                                pills = pills.child(chip.build(cx));
                            }
                            pills
                        }
                        PrefsValue::Text { value, placeholder } => {
                            let mut ti = TextInput::new(
                                format!("{node_key}:text"),
                                node.label.clone(),
                                value.clone(),
                            )
                            .size(InputSize::Small)
                            .placeholder(placeholder.clone())
                            .disabled(node.disabled);
                            if let Some(cb) = &self.on_change {
                                let f = Rc::clone(cb);
                                let nid = node.id.clone();
                                let ph = placeholder.clone();
                                ti = ti.on_change(move |s, a, next| {
                                    f(
                                        s,
                                        a,
                                        nid.clone(),
                                        PrefsValue::Text {
                                            value: next,
                                            placeholder: ph.clone(),
                                        },
                                    );
                                });
                            }
                            el().w(t.spacing.s8 * 2.8125)
                                .shrink(0.0)
                                .child(ti.build(cx))
                        }
                        PrefsValue::Number {
                            value,
                            min,
                            max,
                            step,
                            unit,
                        } => {
                            let val = *value;
                            let lo = *min;
                            let hi = *max;
                            let stp = *step;
                            let u = unit.clone();
                            let mut dec = IconButton::new(
                                format!("{node_key}:dec"),
                                self.labels.decrease.clone(),
                                Builtin::Minus,
                            )
                            .variant(ButtonVariant::Secondary)
                            .size(ButtonSize::XSmall)
                            .disabled(node.disabled || val <= lo);
                            let mut inc = IconButton::new(
                                format!("{node_key}:inc"),
                                self.labels.increase.clone(),
                                Builtin::Plus,
                            )
                            .variant(ButtonVariant::Secondary)
                            .size(ButtonSize::XSmall)
                            .disabled(node.disabled || val >= hi);

                            if let Some(cb) = &self.on_change {
                                let f_d = Rc::clone(cb);
                                let nid_d = node.id.clone();
                                let u_d = u.clone();
                                dec = dec.on_press(move |s, a| {
                                    let next = step_number(val, lo, hi, stp, -1.0);
                                    f_d(
                                        s,
                                        a,
                                        nid_d.clone(),
                                        PrefsValue::Number {
                                            value: next,
                                            min: lo,
                                            max: hi,
                                            step: stp,
                                            unit: u_d.clone(),
                                        },
                                    );
                                });
                                let f_i = Rc::clone(cb);
                                let nid_i = node.id.clone();
                                let u_i = u.clone();
                                inc = inc.on_press(move |s, a| {
                                    let next = step_number(val, lo, hi, stp, 1.0);
                                    f_i(
                                        s,
                                        a,
                                        nid_i.clone(),
                                        PrefsValue::Number {
                                            value: next,
                                            min: lo,
                                            max: hi,
                                            step: stp,
                                            unit: u_i.clone(),
                                        },
                                    );
                                });
                            }

                            row()
                                .align(Align::Center)
                                .gap((t.spacing.s1 + t.spacing.s2) * 0.5)
                                .shrink(0.0)
                                .child(dec.build(cx))
                                .child(
                                    text(format_number(val, &u))
                                        .family(Family::Mono)
                                        .tabular_nums()
                                        .font_size(t.text.xs.size)
                                        .weight(t.text.weight.medium)
                                        .color(c.text_strong),
                                )
                                .child(inc.build(cx))
                        }
                    };

                    let mut right = row()
                        .align(Align::Center)
                        .gap((t.spacing.s1 + t.spacing.s2) * 0.5)
                        .shrink(0.0)
                        .child(control);
                    if node.modified
                        && let Some(cb_rst) = &self.on_reset
                    {
                        let f = Rc::clone(cb_rst);
                        let nid = node.id.clone();
                        let mut rst = IconButton::new(
                            format!("{node_key}:reset"),
                            self.labels.reset.clone(),
                            Builtin::RotateCcw,
                        )
                        .variant(ButtonVariant::Ghost)
                        .size(ButtonSize::XSmall)
                        .on_press(move |s, a| f(s, a, nid.clone()))
                        .build(cx);
                        if !self.labels.reset.is_empty() {
                            rst = rst.tooltip(self.labels.reset.clone());
                        }
                        right = right.child(rst);
                    }

                    let row_fill = if is_active {
                        selected_fill(t)
                    } else {
                        Color::TRANSPARENT
                    };
                    let row_hover = if is_active {
                        hover_selected(t)
                    } else {
                        hover(t)
                    };

                    let mut node_row = row()
                        .key(node_key)
                        .role(Role::TreeItem)
                        .label(node.label.clone())
                        .selected(is_active)
                        .w_full()
                        .pad_xy(
                            (t.spacing.s3 + t.spacing.s4) * 0.5,
                            (t.spacing.s2 + t.spacing.s3) * 0.5,
                        )
                        .gap(t.spacing.s3)
                        .align(Align::Center)
                        .fill(row_fill)
                        .hover_fill(row_hover)
                        .animate(quick(t))
                        .child(left)
                        .child(right);
                    if let Some(cb_f) = &self.on_focus_node {
                        let f = Rc::clone(cb_f);
                        let nid = node.id.clone();
                        node_row = node_row.on_press_with(move |s, a| f(s, a, nid.clone()));
                    }
                    root_col = root_col.child(node_row);
                }
            }
        }

        let nav_ids = Rc::new(visible_nodes);
        let cur_active = self.active;
        let cb_nav = self.on_focus_node;

        card_frame(t, CardStyle::Panel, root_col)
            .key(self.key)
            .role(Role::Tree)
            .label(self.labels.name)
            .focusable()
            .on_key_with(move |s, a, ev: &KeyEvent| {
                if nav_ids.is_empty() {
                    return false;
                }
                let Some(cb) = &cb_nav else {
                    return false;
                };
                let cur_idx = cur_active
                    .as_deref()
                    .and_then(|id| nav_ids.iter().position(|n| n == id));
                let target = match ev.key.as_str() {
                    "ArrowDown" => Some(cur_idx.map_or(0, |i| (i + 1) % nav_ids.len())),
                    "ArrowUp" => Some(cur_idx.map_or(nav_ids.len() - 1, |i| {
                        if i == 0 { nav_ids.len() - 1 } else { i - 1 }
                    })),
                    "Home" => Some(0),
                    "End" => Some(nav_ids.len() - 1),
                    _ => None,
                };
                if let Some(idx) = target {
                    cb(s, a, nav_ids[idx].clone());
                    true
                } else {
                    false
                }
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filter_prefs_sections_matches_title_and_node_copy() {
        let sections = vec![
            PrefsSection::new(
                "editor",
                "Editor",
                [
                    PrefsNode::new("wrap", "Word Wrap", PrefsValue::Toggle(true))
                        .description("Wrap long lines"),
                    PrefsNode::new(
                        "tab",
                        "Tab Size",
                        PrefsValue::Number {
                            value: 4.0,
                            min: 2.0,
                            max: 8.0,
                            step: 2.0,
                            unit: "sp".into(),
                        },
                    ),
                ],
            ),
            PrefsSection::new(
                "net",
                "Network",
                [PrefsNode::new(
                    "proxy",
                    "Proxy URL",
                    PrefsValue::Text {
                        value: String::new(),
                        placeholder: String::new(),
                    },
                )],
            ),
        ];

        assert_eq!(filter_prefs_sections(&sections, "").len(), 2);
        let hits = filter_prefs_sections(&sections, "wrap");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].nodes.len(), 1);
        assert_eq!(hits[0].nodes[0].id, "wrap");
    }

    #[test]
    fn step_number_clamps_and_sanitizes() {
        assert_eq!(step_number(4.0, 2.0, 8.0, 2.0, 1.0), 6.0);
        assert_eq!(step_number(8.0, 2.0, 8.0, 2.0, 1.0), 8.0);
        assert_eq!(step_number(2.0, 2.0, 8.0, 2.0, -1.0), 2.0);
        assert_eq!(step_number(f64::NAN, 1.0, 5.0, 1.0, 1.0), 2.0);
    }
}
