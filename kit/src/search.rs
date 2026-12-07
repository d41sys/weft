//! Fuzzy search scoring ([`fuzzy_match`], [`SearchMatch`]) and a full interactive [`SearchBar`]
//! with live match count, case-sensitivity toggle, Prev/Next navigation, clear button, and
//! shortcut hint.

use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Color, Cx, El, Key, KeyEvent, Role, el, icon, row, text, text_field,
};

use crate::containers::{Keybind, KeybindVariant};
use crate::look::{
    Action, Handler, PRESS_SCALE_COMPACT, held, hover, hover_selected, pressable, quick,
    selected_fill,
};

/// A fuzzy or substring match result with a relevance score (higher is better) and matched
/// character indices in the haystack.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchMatch {
    /// Relevance score (higher means tighter/earlier/contiguous match).
    pub score: i32,
    /// Character indices in `haystack` that matched `query`.
    pub indices: Vec<usize>,
}

/// Performs case-aware or case-insensitive fuzzy/subsequence matching of `query` against
/// `haystack`, rewarding contiguous runs, word-boundary starts, and prefix hits.
///
/// An empty query matches any haystack with score `0` and empty indices.
pub fn fuzzy_match(query: &str, haystack: &str, case_sensitive: bool) -> Option<SearchMatch> {
    let q_trim = query.trim();
    if q_trim.is_empty() {
        return Some(SearchMatch {
            score: 0,
            indices: Vec::new(),
        });
    }
    let q_chars: Vec<char> = if case_sensitive {
        q_trim.chars().collect()
    } else {
        q_trim.chars().flat_map(char::to_lowercase).collect()
    };
    let h_chars: Vec<char> = haystack.chars().collect();
    let h_cmp: Vec<char> = if case_sensitive {
        h_chars.clone()
    } else {
        h_chars
            .iter()
            .copied()
            .map(|ch| ch.to_lowercase().next().unwrap_or(ch))
            .collect()
    };

    let mut indices = Vec::with_capacity(q_chars.len());
    let mut score: i32 = 0;
    let mut qi = 0;
    let mut prev_match: Option<usize> = None;

    for (hi, &hc) in h_cmp.iter().enumerate() {
        if qi < q_chars.len() && hc == q_chars[qi] {
            indices.push(hi);
            score += 10;
            if hi == 0 {
                score += 16;
            } else if matches!(h_chars[hi - 1], '-' | '_' | ' ' | '/' | '.') {
                score += 12;
            }
            if let Some(prev) = prev_match {
                if hi == prev + 1 {
                    score += 14;
                } else {
                    score -= ((hi - prev) as i32).min(8);
                }
            }
            prev_match = Some(hi);
            qi += 1;
        }
    }

    if qi == q_chars.len() {
        // Prefer shorter exact-ish candidates when scores tie.
        score -= (h_chars.len().saturating_sub(q_chars.len()) as i32).min(20);
        Some(SearchMatch { score, indices })
    } else {
        None
    }
}

fn fold(c: char) -> char {
    c.to_lowercase().next().unwrap_or(c)
}

/// How well `query` fits `label` and which characters (by position) it uses: the letters in
/// order, case aside. Exact matches beat prefixes, contiguous runs at the start or after a word
/// boundary beat mid-word runs, and runs beat letters spread over the name. `None` when the
/// letters are not all there.
pub(crate) fn fuzzy(query: &str, label: &str) -> Option<(i32, Vec<usize>)> {
    let q: Vec<char> = query.chars().map(fold).collect();
    if q.is_empty() {
        return Some((0, Vec::new()));
    }
    let l: Vec<char> = label.chars().map(fold).collect();
    // A run that is the query as written beats any spread.
    let mut best: Option<(i32, Vec<usize>)> = None;
    if l.len() >= q.len() {
        for s in 0..=l.len() - q.len() {
            if l[s..s + q.len()] == q[..] {
                let boundary =
                    s == 0 || !label.chars().nth(s - 1).is_some_and(char::is_alphanumeric);
                let exact = s == 0 && l.len() == q.len();
                let score =
                    1000 + if boundary { 200 } else { 0 } + if exact { 100 } else { 0 } - s as i32;
                if best.as_ref().is_none_or(|b| score > b.0) {
                    best = Some((score, (s..s + q.len()).collect()));
                }
            }
        }
    }
    if best.is_some() {
        return best;
    }
    let mut at = Vec::with_capacity(q.len());
    let mut from = 0;
    for &c in &q {
        let i = (from..l.len()).find(|&i| l[i] == c)?;
        at.push(i);
        from = i + 1;
    }
    let mut score = 500 - at[0] as i32 - (l.len() as i32) / 4;
    for (k, &i) in at.iter().enumerate() {
        let boundary = i == 0 || !label.chars().nth(i - 1).is_some_and(char::is_alphanumeric);
        if boundary {
            score += 40;
        }
        if k > 0 && at[k - 1] + 1 == i {
            score += 30;
        }
    }
    Some((score, at))
}

/// Interactive search bar with leading magnifier, clear button, optional match count (`3 / 12`),
/// case-sensitivity toggle (`Aa`), Prev/Next buttons, and shortcut keybind badge.
pub struct SearchBar<S> {
    key: Key,
    label: String,
    query: String,
    placeholder: String,
    shortcut: Option<Vec<String>>,
    case_sensitive: Option<bool>,
    matches: Option<(usize, usize)>,
    on_change: Option<Handler<S, String>>,
    on_toggle_case: Option<Action<S>>,
    on_prev: Option<Action<S>>,
    on_next: Option<Action<S>>,
    on_clear: Option<Action<S>>,
}

impl<S: 'static> SearchBar<S> {
    /// Creates a search bar bound to `query`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        query: impl Into<String>,
    ) -> SearchBar<S> {
        SearchBar {
            key: key.into(),
            label: label.into(),
            query: query.into(),
            placeholder: "Search…".to_string(),
            shortcut: None,
            case_sensitive: None,
            matches: None,
            on_change: None,
            on_toggle_case: None,
            on_prev: None,
            on_next: None,
            on_clear: None,
        }
    }

    /// Sets the placeholder text.
    pub fn placeholder(mut self, text: impl Into<String>) -> Self {
        self.placeholder = text.into();
        self
    }

    /// Displays a subtle keyboard shortcut hint when the query is empty (e.g. `["⌘", "F"]`).
    pub fn shortcut(mut self, keys: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.shortcut = Some(keys.into_iter().map(Into::into).collect());
        self
    }

    /// Displays the live match counter (`current` 1-based or 0 when `total == 0`, out of `total`).
    pub fn matches(mut self, current: usize, total: usize) -> Self {
        self.matches = Some((current, total));
        self
    }

    /// Shows a case-sensitivity (`Aa`) toggle button with its current state.
    pub fn case_sensitive(mut self, on: bool) -> Self {
        self.case_sensitive = Some(on);
        self
    }

    /// Called whenever the query text changes.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Called when the user toggles the `Aa` case-sensitivity button.
    pub fn on_toggle_case(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_toggle_case = Some(Rc::new(f));
        self
    }

    /// Called when the user steps to the previous match (button or `Shift+Enter`).
    pub fn on_prev(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_prev = Some(Rc::new(f));
        self
    }

    /// Called when the user steps to the next match (button or `Enter`).
    pub fn on_next(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_next = Some(Rc::new(f));
        self
    }

    /// Called when the user clicks Clear or presses `Escape` while non-empty.
    pub fn on_clear(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_clear = Some(Rc::new(f));
        self
    }

    /// Builds the search bar element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let focused = cx.focus_within(self.key.as_str());
        let input_key = format!("{}:input", self.key);

        let has_trailing = !self.query.is_empty()
            || self.case_sensitive.is_some()
            || self.on_prev.is_some()
            || self.on_next.is_some();
        let pad_right = if has_trailing { 3.0 } else { 10.0 };

        let mut bar = row()
            .key(self.key.clone())
            .role(Role::Search)
            .label(self.label.clone())
            .w_full()
            .h(36.0)
            .align(Align::Center)
            .gap(4.0)
            .pad_edges(weft::Edges {
                top: 0.0,
                right: pad_right,
                bottom: 0.0,
                left: 10.0,
            })
            .fill(c.raised)
            .border(1.0, if focused { c.accent } else { c.line })
            .radius(t.radii.medium)
            .animate(quick(t))
            .child(
                icon(Builtin::Search)
                    .size(15.0)
                    .color(if focused { c.text_strong } else { c.text_muted })
                    .el()
                    .shrink(0.0),
            );

        let mut field = text_field(input_key.clone())
            .label(self.label)
            .value(&self.query)
            .placeholder(&self.placeholder)
            .grow(1.0)
            .h_full()
            .align(Align::Center)
            .font_size(crate::look::input_font_size(t))
            .color(c.text_strong)
            .focus_ring(Color::TRANSPARENT);

        if let Some(f) = self.on_change.clone() {
            field = field.on_change(move |s, a, next| f(s, a, next.to_string()));
        }
        let on_next_k = self.on_next.clone();
        let on_prev_k = self.on_prev.clone();
        let on_clear_k = self.on_clear.clone();
        let on_change_k = self.on_change.clone();
        let non_empty = !self.query.is_empty();
        field = field.on_key_with(move |s, a, ev: &KeyEvent| match ev.key.as_str() {
            "Enter" => {
                if ev.mods.shift {
                    if let Some(ref f) = on_prev_k {
                        f(s, a);
                        true
                    } else {
                        false
                    }
                } else if let Some(ref f) = on_next_k {
                    f(s, a);
                    true
                } else {
                    false
                }
            }
            "Escape" if non_empty => {
                if let Some(ref f) = on_clear_k {
                    f(s, a);
                } else if let Some(ref f) = on_change_k {
                    f(s, a, String::new());
                }
                true
            }
            _ => false,
        });

        bar = bar.child(field);

        if let Some((cur, total)) = self.matches
            && !self.query.is_empty()
        {
            let label = if total == 0 {
                "0 / 0".to_string()
            } else {
                format!("{cur} / {total}")
            };
            bar = bar.child(
                text(label)
                    .shrink(0.0)
                    .font_size(t.text.xs.size)
                    .family(weft::Family::Mono)
                    .color(if total == 0 && !self.query.is_empty() {
                        c.danger
                    } else {
                        c.text_muted
                    }),
            );
        }

        if !self.query.is_empty() {
            let on_clear = self.on_clear;
            let on_change = self.on_change;
            let focus_back = input_key;
            bar = bar.child(pressable(
                t,
                el().key(format!("{}:clear", self.key))
                    .role(Role::Button)
                    .label("Clear search")
                    .size(28.0, 28.0)
                    .shrink(0.0)
                    .center()
                    .radius(t.radii.small)
                    .fill(Color::TRANSPARENT)
                    .hover_fill(hover(t))
                    .pressed_fill(held(t))
                    .pressed_scale(PRESS_SCALE_COMPACT)
                    .animate(quick(t))
                    .child(icon(Builtin::Close).size(14.0).color(c.text_muted).el())
                    .on_press_with(move |s, a| {
                        if let Some(ref f) = on_clear {
                            f(s, a);
                        } else if let Some(ref f) = on_change {
                            f(s, a, String::new());
                        }
                        a.focus(focus_back.clone());
                    }),
                false,
            ));
        } else if let Some(keys) = self.shortcut {
            bar = bar.child(Keybind::new(keys).variant(KeybindVariant::Subtle).build(cx));
        }

        if let Some(cs) = self.case_sensitive {
            let mut aa = row()
                .key(format!("{}:case", self.key))
                .role(Role::Button)
                .label("Match case")
                .checked(cs)
                .h(28.0)
                .pad_xy(7.0, 0.0)
                .shrink(0.0)
                .center()
                .radius(t.radii.small)
                .fill(if cs {
                    selected_fill(t)
                } else {
                    Color::TRANSPARENT
                })
                .hover_fill(if cs { hover_selected(t) } else { hover(t) })
                .pressed_fill(held(t))
                .pressed_scale(PRESS_SCALE_COMPACT)
                .animate(quick(t))
                .child(
                    text("Aa")
                        .font_size(t.text.xs.size)
                        .weight(t.text.weight.medium)
                        .color(if cs { c.text_strong } else { c.text_muted }),
                );
            if let Some(f) = self.on_toggle_case {
                aa = aa.on_press_with(move |s, a| f(s, a));
            }
            bar = bar.child(pressable(t, aa, false));
        }

        if let Some(prev) = self.on_prev {
            bar = bar.child(pressable(
                t,
                el().key(format!("{}:prev", self.key))
                    .role(Role::Button)
                    .label("Previous match")
                    .size(28.0, 28.0)
                    .shrink(0.0)
                    .center()
                    .radius(t.radii.small)
                    .fill(Color::TRANSPARENT)
                    .hover_fill(hover(t))
                    .pressed_fill(held(t))
                    .pressed_scale(PRESS_SCALE_COMPACT)
                    .animate(quick(t))
                    .child(icon(Builtin::ChevronUp).size(14.0).color(c.text_muted).el())
                    .on_press_with(move |s, a| prev(s, a)),
                false,
            ));
        }

        if let Some(next) = self.on_next {
            bar = bar.child(pressable(
                t,
                el().key(format!("{}:next", self.key))
                    .role(Role::Button)
                    .label("Next match")
                    .size(28.0, 28.0)
                    .shrink(0.0)
                    .center()
                    .radius(t.radii.small)
                    .fill(Color::TRANSPARENT)
                    .hover_fill(hover(t))
                    .pressed_fill(held(t))
                    .pressed_scale(PRESS_SCALE_COMPACT)
                    .animate(quick(t))
                    .child(
                        icon(Builtin::ChevronDown)
                            .size(14.0)
                            .color(c.text_muted)
                            .el(),
                    )
                    .on_press_with(move |s, a| next(s, a)),
                false,
            ));
        }

        bar
    }
}

#[cfg(test)]
mod tests {
    use super::fuzzy_match;

    #[test]
    fn fuzzy_match_ranks_contiguous_prefix_above_scattered() {
        let exact = fuzzy_match("cal", "calendar", false).unwrap();
        let scattered = fuzzy_match("cal", "circle-alert", false).unwrap();
        assert!(exact.score > scattered.score);
        assert_eq!(exact.indices, vec![0, 1, 2]);
        assert!(fuzzy_match("CAL", "calendar", true).is_none());
        assert!(fuzzy_match("", "anything", false).is_some());
    }
}
