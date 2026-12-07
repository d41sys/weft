//! Editor [`FindBar`] with collapsible Replace row, `Aa` case-sensitive, `ab` whole-word, and
//! `.*` regex toggles, live match count, Prev/Next stepping, Replace, and Replace All.

use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Color, Cx, El, Family, Key, KeyEvent, Role, col, el, icon, row, text,
    text_field,
};

use crate::look::{
    Action, disclosure_body, held, held_surface, hover, hover_selected, hover_surface, pressable,
    quick, selected_fill, slip_spring,
};

/// State for an editor [`FindBar`] stored in application state `S`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FindBarModel {
    /// Current search query.
    pub query: String,
    /// Current replacement string.
    pub replacement: String,
    /// Whether the second Replace row is expanded.
    pub show_replace: bool,
    /// Case-sensitive matching (`Aa`).
    pub case_sensitive: bool,
    /// Whole-word matching (`ab`).
    pub whole_word: bool,
    /// Regular-expression matching (`.*`).
    pub regex: bool,
    /// Zero-based active match index.
    pub current: usize,
}

impl FindBarModel {
    /// Creates an empty find bar model.
    pub fn new() -> FindBarModel {
        FindBarModel::default()
    }

    /// Creates a find bar pre-populated with `query`.
    pub fn with_query(query: impl Into<String>) -> FindBarModel {
        FindBarModel {
            query: query.into(),
            ..FindBarModel::default()
        }
    }

    /// Toggles the Replace row open or closed.
    pub fn toggle_replace(&mut self) {
        self.show_replace = !self.show_replace;
    }

    /// Steps the current match index by `delta` modulo `total`.
    pub fn step(&mut self, delta: isize, total: usize) {
        if total == 0 {
            self.current = 0;
        } else {
            self.current = (self.current as isize + delta).rem_euclid(total as isize) as usize;
        }
    }

    /// Counts non-overlapping occurrences of `self.query` inside `haystack` honoring
    /// `case_sensitive` and `whole_word`.
    pub fn count_in(&self, haystack: &str) -> usize {
        if self.query.is_empty() {
            return 0;
        }
        let (h, q) = if self.case_sensitive {
            (haystack.to_string(), self.query.clone())
        } else {
            (haystack.to_lowercase(), self.query.to_lowercase())
        };
        let mut count = 0usize;
        let mut start = 0usize;
        while let Some(pos) = h[start..].find(&q) {
            let abs = start + pos;
            let end = abs + q.len();
            let boundary_ok = !self.whole_word || (is_boundary(&h, abs) && is_boundary(&h, end));
            if boundary_ok {
                count += 1;
            }
            start = end.max(abs + 1);
        }
        count
    }
}

fn is_boundary(s: &str, idx: usize) -> bool {
    let before_word = s[..idx]
        .chars()
        .next_back()
        .is_some_and(|c| c.is_alphanumeric() || c == '_');
    let after_word = s[idx..]
        .chars()
        .next()
        .is_some_and(|c| c.is_alphanumeric() || c == '_');
    !(before_word && after_word)
}

type FindBarGetter<S> = fn(&mut S) -> &mut FindBarModel;

/// A floating or inline Find & Replace bar for desktop editors.
pub struct FindBar<S> {
    key: Key,
    model: FindBarModel,
    total_matches: usize,
    get: Option<FindBarGetter<S>>,
    on_replace: Option<Action<S>>,
    on_replace_all: Option<Action<S>>,
    on_close: Option<Action<S>>,
}

impl<S: 'static> FindBar<S> {
    /// Creates a find & replace bar bound to `model`.
    pub fn new(key: impl Into<Key>, model: &FindBarModel) -> FindBar<S> {
        FindBar {
            key: key.into(),
            model: model.clone(),
            total_matches: 0,
            get: None,
            on_replace: None,
            on_replace_all: None,
            on_close: None,
        }
    }

    /// Sets the total match count shown in the `current / total` counter.
    pub fn total_matches(mut self, total: usize) -> Self {
        self.total_matches = total;
        self
    }

    /// Binds interactive state updates to a [`FindBarModel`] in state `S`.
    pub fn bind(mut self, get: FindBarGetter<S>) -> Self {
        self.get = Some(get);
        self
    }

    /// Called when the user clicks `Replace`.
    pub fn on_replace(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_replace = Some(Rc::new(f));
        self
    }

    /// Called when the user clicks `All` (Replace All).
    pub fn on_replace_all(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_replace_all = Some(Rc::new(f));
        self
    }

    /// Called when the user clicks the close button or presses `Escape`.
    pub fn on_close(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_close = Some(Rc::new(f));
        self
    }

    /// Builds the find & replace bar element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let total = self.total_matches;
        let cur = if total == 0 {
            0
        } else {
            (self.model.current % total) + 1
        };
        let get = self.get;

        // Rotating chevron to reveal Replace row
        let mut toggle_rep = el()
            .key(format!("{}:toggle-rep", self.key))
            .role(Role::Button)
            .pressed_scale(crate::look::PRESS_SCALE)
            .label("Toggle replace")
            .expanded(self.model.show_replace)
            .size(30.0, 30.0)
            .shrink(0.0)
            .center()
            .radius(t.radii.small)
            .fill(Color::TRANSPARENT)
            .hover_fill(hover(t))
            .pressed_fill(held(t))
            .animate(quick(t))
            .child(
                icon(Builtin::ChevronRight)
                    .size(13.0)
                    .color(c.text_muted)
                    .el()
                    .rotate(if self.model.show_replace { 90.0 } else { 0.0 })
                    .animate(slip_spring()),
            );
        if let Some(get) = get {
            toggle_rep = toggle_rep.on_press_with(move |s, _| get(s).toggle_replace());
        }
        let toggle_rep = pressable(t, toggle_rep, false).focus_ring(Color::TRANSPARENT);

        let find_key = format!("{}:find", self.key);
        let find_focused = cx.is_focused(&find_key);
        let mut find_input = text_field(find_key)
            .label("Find")
            .value(&self.model.query)
            .placeholder("Find…")
            .grow(1.0)
            .h(28.0)
            .align(Align::Center)
            .font_size(crate::look::input_font_size(t))
            .color(c.text_strong)
            .focus_ring(Color::TRANSPARENT);
        if let Some(get) = get {
            let on_close = self.on_close.clone();
            find_input = find_input
                .on_change(move |s, _, q| {
                    let m = get(s);
                    m.query = q.to_string();
                    m.current = 0;
                })
                .on_key_with(move |s, a, ev: &KeyEvent| match ev.key.as_str() {
                    "Enter" => {
                        get(s).step(if ev.mods.shift { -1 } else { 1 }, total);
                        true
                    }
                    "Escape" => {
                        if let Some(ref f) = on_close {
                            f(s, a);
                            true
                        } else {
                            false
                        }
                    }
                    _ => false,
                });
        }

        let flag_btn = |suffix: &str, label: &str, glyph: &str, active: bool, kind: u8| {
            let mut b = row()
                .key(format!("{}:{suffix}", self.key))
                .role(Role::Button)
                .pressed_scale(crate::look::PRESS_SCALE)
                .label(label)
                .checked(active)
                .h(22.0)
                .pad_xy(5.0, 0.0)
                .shrink(0.0)
                .center()
                .radius(t.radii.small)
                .fill(if active {
                    selected_fill(t)
                } else {
                    Color::TRANSPARENT
                })
                .hover_fill(if active { hover_selected(t) } else { hover(t) })
                .pressed_fill(held(t))
                .animate(quick(t))
                .child(
                    text(glyph)
                        .font_size(11.0)
                        .family(Family::Mono)
                        .weight(t.text.weight.medium)
                        .color(if active { c.text_strong } else { c.text_muted }),
                );
            if let Some(get) = get {
                b = b.on_press_with(move |s, _| {
                    let m = get(s);
                    match kind {
                        0 => m.case_sensitive = !m.case_sensitive,
                        1 => m.whole_word = !m.whole_word,
                        _ => m.regex = !m.regex,
                    }
                    m.current = 0;
                });
            }
            pressable(t, b, false).focus_ring(Color::TRANSPARENT)
        };

        let find_box = row()
            .grow(1.0)
            .h(30.0)
            .align(Align::Center)
            .gap(4.0)
            .pad_edges(weft::Edges {
                top: 0.0,
                right: 3.0,
                bottom: 0.0,
                left: 8.0,
            })
            .fill(c.sunken)
            .border(1.0, if find_focused { c.accent } else { c.line })
            .radius(t.radii.small)
            .animate(quick(t))
            .child(find_input)
            .child(flag_btn(
                "case",
                "Match case",
                "Aa",
                self.model.case_sensitive,
                0,
            ))
            .child(flag_btn(
                "word",
                "Whole word",
                "ab",
                self.model.whole_word,
                1,
            ))
            .child(flag_btn("regex", "Use regex", ".*", self.model.regex, 2));

        let match_text = if self.model.query.is_empty() {
            "No search".to_string()
        } else if total == 0 {
            "No results".to_string()
        } else {
            format!("{cur} of {total}")
        };

        let step_btn = |suffix: &str, label: &str, glyph: Builtin, delta: isize| {
            let mut b = el()
                .key(format!("{}:{suffix}", self.key))
                .role(Role::Button)
                .label(label)
                .size(26.0, 26.0)
                .shrink(0.0)
                .center()
                .radius(t.radii.small)
                .fill(Color::TRANSPARENT)
                .hover_fill(hover(t))
                .pressed_fill(held(t))
                .pressed_scale(crate::look::PRESS_SCALE_COMPACT)
                .animate(quick(t))
                .child(icon(glyph).size(13.0).color(c.text_muted).el());
            if let Some(get) = get {
                b = b.on_press_with(move |s, _| get(s).step(delta, total));
            }
            pressable(t, b, total == 0).focus_ring(Color::TRANSPARENT)
        };

        let mut find_row = row()
            .w_full()
            .align(Align::Center)
            .gap(6.0)
            .child(find_box)
            .child(
                text(match_text)
                    .w(68.0)
                    .shrink(0.0)
                    .font_size(t.text.xs.size)
                    .family(Family::Mono)
                    .color(if total == 0 && !self.model.query.is_empty() {
                        c.danger
                    } else {
                        c.text_muted
                    }),
            )
            .child(step_btn("prev", "Previous match", Builtin::ArrowUp, -1))
            .child(step_btn("next", "Next match", Builtin::ArrowDown, 1));

        if let Some(on_close) = self.on_close {
            find_row = find_row.child(
                pressable(
                    t,
                    el().key(format!("{}:close", self.key))
                        .role(Role::Button)
                        .label("Close find bar")
                        .size(26.0, 26.0)
                        .shrink(0.0)
                        .center()
                        .radius(t.radii.small)
                        .fill(Color::TRANSPARENT)
                        .hover_fill(hover(t))
                        .pressed_fill(held(t))
                        .pressed_scale(crate::look::PRESS_SCALE_COMPACT)
                        .animate(quick(t))
                        .child(icon(Builtin::Close).size(13.0).color(c.text_muted).el())
                        .on_press_with(move |s, a| on_close(s, a)),
                    false,
                )
                .focus_ring(Color::TRANSPARENT),
            );
        }

        let rep_body = if self.model.show_replace {
            let rep_key = format!("{}:replace", self.key);
            let rep_focused = cx.is_focused(&rep_key);
            let mut rep_input = text_field(rep_key)
                .label("Replace")
                .value(&self.model.replacement)
                .placeholder("Replace…")
                .grow(1.0)
                .h(28.0)
                .align(Align::Center)
                .font_size(crate::look::input_font_size(t))
                .color(c.text_strong)
                .focus_ring(Color::TRANSPARENT);
            if let Some(get) = get {
                rep_input = rep_input.on_change(move |s, _, v| get(s).replacement = v.to_string());
            }

            let rep_box = row()
                .grow(1.0)
                .h(30.0)
                .align(Align::Center)
                .pad_xy(8.0, 0.0)
                .fill(c.sunken)
                .border(1.0, if rep_focused { c.accent } else { c.line })
                .radius(t.radii.small)
                .animate(quick(t))
                .child(rep_input);

            let action_btn = |suffix: &str, label: &str, cb: Option<Action<S>>| {
                let disabled = total == 0 || cb.is_none();
                let mut b = row()
                    .key(format!("{}:{suffix}", self.key))
                    .role(Role::Button)
                    .pressed_scale(crate::look::PRESS_SCALE)
                    .label(label)
                    .h(28.0)
                    .pad_xy(9.0, 0.0)
                    .shrink(0.0)
                    .center()
                    .radius(t.radii.small)
                    .fill(c.sunken)
                    .hover_fill(hover_surface(t, c.sunken))
                    .pressed_fill(held_surface(t, c.sunken))
                    .border(1.0, c.line)
                    .animate(quick(t))
                    .child(
                        text(label)
                            .font_size(t.text.xs.size)
                            .weight(t.text.weight.medium)
                            .color(c.text_strong),
                    );
                if let Some(f) = cb {
                    b = b.on_press_with(move |s, a| f(s, a));
                }
                pressable(t, b, disabled).focus_ring(Color::TRANSPARENT)
            };

            row()
                .w_full()
                .align(Align::Center)
                .gap(6.0)
                .pad_edges(weft::Edges {
                    top: 6.0,
                    right: 0.0,
                    bottom: 0.0,
                    left: 0.0,
                })
                .child(rep_box)
                .child(action_btn("rep-one", "Replace", self.on_replace))
                .child(action_btn("rep-all", "All", self.on_replace_all))
        } else {
            el()
        };

        let rows = col()
            .grow(1.0)
            .gap(0.0)
            .child(find_row)
            .child(disclosure_body(
                format!("{}:rep-row", self.key),
                self.model.show_replace,
                t,
                rep_body,
            ));

        row()
            .key(self.key)
            .role(Role::Search)
            .label("Find and replace")
            .w_full()
            .align(Align::Start)
            .gap(6.0)
            .pad(8.0)
            .fill(c.raised)
            .border(1.0, c.line)
            .radius(t.radii.medium)
            .child(toggle_rep)
            .child(rows)
    }
}

#[cfg(test)]
mod tests {
    use super::FindBarModel;

    #[test]
    fn find_bar_counts_case_and_whole_word_matches() {
        let mut m = FindBarModel::with_query("weft");
        assert_eq!(m.count_in("Weft kit weft-core weft"), 3);
        m.case_sensitive = true;
        assert_eq!(m.count_in("Weft kit weft-core weft"), 2);
        m.whole_word = true;
        assert_eq!(m.count_in("weft weftkit my_weft weft"), 2);
    }
}
