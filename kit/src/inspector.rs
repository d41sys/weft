//! Live studio property [`Inspector`] (`rune-knobs`-inspired) with filter search, collapsible
//! sections, per-row modified dot indicator, and one-click reset-to-default buttons.

use std::rc::Rc;

use weft::{Act, Align, Builtin, Color, Cx, El, Key, Role, col, el, icon, row, text, text_field};

use crate::look::{
    Action, Handler, collapse_exit, expand_spring, held, hover, pressable, quick, reveal_slip,
    slip_spring,
};
use crate::search::fuzzy_match;

/// One typed property row inside an [`InspectorSection`].
pub struct InspectorRow<S> {
    /// Human-readable property name (also matched by the inspector's filter bar).
    pub label: String,
    /// Marks the row as modified from its default value (shows an accent dot & reset button).
    pub modified: bool,
    /// Control element rendered on the right side of the row.
    pub control: El<S>,
    /// Optional reset-to-default callback invoked when clicking the reset icon.
    pub on_reset: Option<Action<S>>,
}

impl<S: 'static> InspectorRow<S> {
    /// Creates an inspector property row with `label` and `control`.
    pub fn new(label: impl Into<String>, control: El<S>) -> InspectorRow<S> {
        InspectorRow {
            label: label.into(),
            modified: false,
            control,
            on_reset: None,
        }
    }

    /// Marks the row dirty and attaches a one-click reset callback.
    pub fn resettable(
        mut self,
        modified: bool,
        on_reset: impl Fn(&mut S, &mut Act) + 'static,
    ) -> Self {
        self.modified = modified;
        self.on_reset = Some(Rc::new(on_reset));
        self
    }
}

/// One collapsible group of [`InspectorRow`]s inside an [`Inspector`].
pub struct InspectorSection<S> {
    /// Stable section identifier.
    pub id: String,
    /// Section heading title.
    pub title: String,
    /// Whether the section is currently expanded.
    pub open: bool,
    /// Rows belonging to this section.
    pub rows: Vec<InspectorRow<S>>,
}

impl<S> InspectorSection<S> {
    /// Creates a collapsible inspector section.
    pub fn new(
        id: impl Into<String>,
        title: impl Into<String>,
        open: bool,
        rows: impl IntoIterator<Item = InspectorRow<S>>,
    ) -> InspectorSection<S> {
        InspectorSection {
            id: id.into(),
            title: title.into(),
            open,
            rows: rows.into_iter().collect(),
        }
    }
}

/// A live studio property tweaks panel (inspired by `rune-knobs`) with built-in fuzzy filter,
/// collapsible sections, dirty indicators, and per-row reset-to-default buttons.
pub struct Inspector<S> {
    key: Key,
    title: String,
    filter: String,
    sections: Vec<InspectorSection<S>>,
    on_filter: Option<Handler<S, String>>,
    on_toggle_section: Option<Handler<S, String>>,
    on_reset_all: Option<Action<S>>,
}

impl<S: 'static> Inspector<S> {
    /// Creates an inspector panel with `title` and current `filter` string.
    pub fn new(
        key: impl Into<Key>,
        title: impl Into<String>,
        filter: impl Into<String>,
    ) -> Inspector<S> {
        Inspector {
            key: key.into(),
            title: title.into(),
            filter: filter.into(),
            sections: Vec::new(),
            on_filter: None,
            on_toggle_section: None,
            on_reset_all: None,
        }
    }

    /// Appends a collapsible section.
    pub fn section(mut self, section: InspectorSection<S>) -> Self {
        self.sections.push(section);
        self
    }

    /// Called whenever the filter query changes.
    pub fn on_filter(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_filter = Some(Rc::new(f));
        self
    }

    /// Called with a section `id` when its header is clicked.
    pub fn on_toggle_section(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_toggle_section = Some(Rc::new(f));
        self
    }

    /// Adds a header "Reset all" action button when any row is modified.
    pub fn on_reset_all(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_reset_all = Some(Rc::new(f));
        self
    }

    /// Builds the inspector panel element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let any_modified = self
            .sections
            .iter()
            .any(|sec| sec.rows.iter().any(|r| r.modified));
        let filter_key = format!("{}:filter", self.key);
        let filter_focused = cx.is_focused(&filter_key);

        let mut header = row()
            .w_full()
            .h(34.0)
            .align(Align::Center)
            .gap(8.0)
            .pad_edges(weft::Edges {
                top: 0.0,
                right: 6.0,
                bottom: 0.0,
                left: 10.0,
            })
            .fill(c.sunken)
            .child(icon(Builtin::Wrench).size(13.0).color(c.text_muted).el())
            .child(
                text(self.title)
                    .grow(1.0)
                    .font_size(t.text.xs.size)
                    .weight(t.text.weight.semibold)
                    .color(c.text_strong),
            );
        if any_modified && let Some(reset_all) = self.on_reset_all {
            header = header.child(
                pressable(
                    t,
                    row()
                        .key(format!("{}:reset-all", self.key))
                        .role(Role::Button)
                        .label("Reset all")
                        .h(22.0)
                        .pad_xy(6.0, 0.0)
                        .align(Align::Center)
                        .gap(4.0)
                        .radius(t.radii.small)
                        .hover_fill(hover(t))
                        .pressed_fill(held(t))
                        .animate(quick(t))
                        .child(icon(Builtin::RotateCcw).size(11.0).color(c.text_muted).el())
                        .child(
                            text("Reset")
                                .font_size(11.0)
                                .weight(t.text.weight.medium)
                                .color(c.text_muted),
                        )
                        .on_press_with(move |s, a| reset_all(s, a)),
                    false,
                )
                .focus_ring(Color::TRANSPARENT),
            );
        }

        let mut filter_input = text_field(filter_key)
            .label("Filter properties")
            .value(&self.filter)
            .placeholder("Filter knobs…")
            .grow(1.0)
            .h(26.0)
            .align(Align::Center)
            .font_size(t.text.xs.size)
            .color(c.text_strong)
            .focus_ring(Color::TRANSPARENT);
        if let Some(on_filter) = self.on_filter {
            filter_input = filter_input.on_change(move |s, a, q| on_filter(s, a, q.to_string()));
        }

        let filter_row = row().w_full().align(Align::Center).gap(6.0).pad(8.0).child(
            row()
                .w_full()
                .h(28.0)
                .align(Align::Center)
                .gap(6.0)
                .pad_xy(8.0, 0.0)
                .fill(c.sunken)
                .border(1.0, if filter_focused { c.accent } else { c.line })
                .radius(t.radii.small)
                .animate(quick(t))
                .child(icon(Builtin::Search).size(12.0).color(c.text_muted).el())
                .child(filter_input),
        );

        let mut body = col().w_full();
        let filtering = !self.filter.trim().is_empty();
        for (si, sec) in self.sections.into_iter().enumerate() {
            let matching_rows: Vec<InspectorRow<S>> = sec
                .rows
                .into_iter()
                .filter(|r| fuzzy_match(&self.filter, &r.label, false).is_some())
                .collect();
            if filtering && matching_rows.is_empty() {
                continue;
            }
            if si > 0 {
                body = body.child(el().w_full().h(1.0).fill(c.line));
            }
            let open = filtering || sec.open;
            let mut sec_head = row()
                .key(format!("{}:sec:{}", self.key, sec.id))
                .role(Role::Button)
                .label(sec.title.clone())
                .expanded(open)
                .w_full()
                .h(30.0)
                .align(Align::Center)
                .gap(6.0)
                .pad_xy(10.0, 0.0)
                .fill(Color::TRANSPARENT)
                .hover_fill(hover(t))
                .animate(quick(t))
                .child(
                    icon(Builtin::ChevronRight)
                        .size(12.0)
                        .color(c.text_muted)
                        .el()
                        .rotate(if open { 90.0 } else { 0.0 })
                        .animate(slip_spring()),
                )
                .child(
                    text(sec.title)
                        .grow(1.0)
                        .font_size(t.text.xs.size)
                        .weight(t.text.weight.semibold)
                        .color(c.text_muted),
                );
            if let Some(ref on_toggle) = self.on_toggle_section {
                let f = Rc::clone(on_toggle);
                let id = sec.id.clone();
                sec_head = pressable(
                    t,
                    sec_head.on_press_with(move |s, a| f(s, a, id.clone())),
                    false,
                )
                .focus_ring(Color::TRANSPARENT);
            }
            body = body.child(sec_head);

            let mut sec_wrap = col()
                .key(format!("{}:sec:{}:wrap", self.key, sec.id))
                .w_full()
                .clip()
                .ease_height(expand_spring());
            if open {
                let mut rows_col = col()
                    .key(format!("{}:sec:{}:body", self.key, sec.id))
                    .w_full()
                    .gap(6.0)
                    .pad_edges(weft::Edges {
                        top: 2.0,
                        right: 10.0,
                        bottom: 10.0,
                        left: 10.0,
                    })
                    .enter(reveal_slip(-4.0))
                    .exit(collapse_exit(t));
                for (ri, r) in matching_rows.into_iter().enumerate() {
                    let mut left = row().w(108.0).shrink(0.0).align(Align::Center).gap(5.0);
                    if r.modified {
                        left =
                            left.child(el().size(5.0, 5.0).shrink(0.0).radius(2.5).fill(c.accent));
                    }
                    left = left.child(text(r.label.clone()).font_size(t.text.xs.size).color(
                        if r.modified {
                            c.text_strong
                        } else {
                            c.text_muted
                        },
                    ));

                    let mut prop_row = row()
                        .w_full()
                        .min_h(30.0)
                        .align(Align::Center)
                        .gap(8.0)
                        .child(left)
                        .child(row().grow(1.0).align(Align::Center).child(r.control));

                    if r.modified
                        && let Some(reset) = r.on_reset
                    {
                        prop_row = prop_row.child(
                            pressable(
                                t,
                                el().key(format!("{}:rst:{}:{ri}", self.key, sec.id))
                                    .role(Role::Button)
                                    .label(format!("Reset {}", r.label))
                                    .size(20.0, 20.0)
                                    .shrink(0.0)
                                    .center()
                                    .radius(t.radii.small)
                                    .hover_fill(hover(t))
                                    .pressed_fill(held(t))
                                    .animate(quick(t))
                                    .child(
                                        icon(Builtin::RotateCcw)
                                            .size(11.0)
                                            .color(c.text_muted)
                                            .el(),
                                    )
                                    .on_press_with(move |s, a| reset(s, a)),
                                false,
                            )
                            .focus_ring(Color::TRANSPARENT),
                        );
                    }
                    rows_col = rows_col.child(prop_row);
                }
                sec_wrap = sec_wrap.child(rows_col);
            }
            body = body.child(sec_wrap);
        }

        col()
            .key(self.key)
            .role(Role::Complementary)
            .w_full()
            .fill(c.raised)
            .border(1.0, c.line)
            .radius(t.radii.medium)
            .clip()
            .child(header)
            .child(el().w_full().h(1.0).fill(c.line))
            .child(filter_row)
            .child(el().w_full().h(1.0).fill(c.line))
            .child(body)
    }
}
