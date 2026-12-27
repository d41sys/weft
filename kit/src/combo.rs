//! A combobox: a text field with a list of suggestions under it that narrows as the person
//! types. The focus stays in the field, and the list is walked with the arrow keys.

use std::rc::Rc;

use weft::{
    Act, Cross, Cx, El, FieldList, Key, ListAsk, Placement, Popup, Role, Side, col, overlay, text,
    text_field,
};

use crate::input_shell::{InputShell, InputSize};
use crate::look::Handler;
use crate::option_row::{OptionRow, menu_inset, menu_surface};

/// What a combobox tells the app.
#[derive(Clone, Debug, PartialEq)]
pub enum ComboEvent {
    /// The person typed: the text now in the field. The list opens.
    Edit(String),
    /// The list opened or closed.
    Open(bool),
    /// The suggestion at this position of the list that is shown is the one the keys or the
    /// pointer are on.
    Highlight(usize),
    /// A suggestion was taken: its words. The field shows them and the list closes.
    Choose(String),
}

/// What a combobox needs the app to keep: the text of the field, whether the list is open and
/// which suggestion is lit. Keep one in the state and bind the combobox to it
/// ([`Combobox::bind`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ComboModel {
    text: String,
    open: bool,
    active: Option<usize>,
}

impl ComboModel {
    /// Creates a closed combobox model initialised with `text`.
    pub fn new(text: impl Into<String>) -> ComboModel {
        ComboModel {
            text: text.into(),
            open: false,
            active: None,
        }
    }

    /// Current text in the input field.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Returns `true` when the suggestion list is open.
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Updates the model state from a combobox event.
    pub fn apply(&mut self, ev: ComboEvent) {
        match ev {
            ComboEvent::Edit(text) => {
                self.text = text;
                self.open = true;
                self.active = None;
            }
            ComboEvent::Open(open) => {
                self.open = open;
                if !open {
                    self.active = None;
                }
            }
            ComboEvent::Highlight(i) => {
                self.open = true;
                self.active = Some(i);
            }
            ComboEvent::Choose(words) => {
                self.text = words;
                self.open = false;
                self.active = None;
            }
        }
    }
}

/// The positions of `options` that `text` narrows to via fuzzy matching, ranked best score first
/// with ties preserving original index order. An empty or whitespace-only query returns all
/// options in their original order.
pub(crate) fn narrow(options: &[String], text: &str) -> Vec<usize> {
    let want = text.trim();
    if want.is_empty() {
        return (0..options.len()).collect();
    }
    let mut hits: Vec<(i32, usize)> = options
        .iter()
        .enumerate()
        .filter_map(|(i, opt)| crate::search::fuzzy(want, opt).map(|(score, _)| (score, i)))
        .collect();
    hits.sort_by_key(|&(score, i)| (std::cmp::Reverse(score), i));
    hits.into_iter().map(|(_, i)| i).collect()
}

/// A text field with suggestions. Typing narrows and ranks the list by fuzzy match; Down and Up
/// light a suggestion (and open the list), Enter takes the one that is lit, Escape closes the
/// list, and a press on a suggestion takes it, all while the focus stays in the field. The words
/// (the name, the placeholder, what is said when nothing matches) are the app's.
pub struct Combobox<S> {
    key: Key,
    label: String,
    options: Vec<String>,
    text: String,
    open: bool,
    active: Option<usize>,
    placeholder: Option<String>,
    empty: String,
    disabled: bool,
    on_event: Option<Handler<S, ComboEvent>>,
}

impl<S: 'static> Combobox<S> {
    /// `empty` is what the list says when no option matches.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        options: impl IntoIterator<Item = impl Into<String>>,
        empty: impl Into<String>,
    ) -> Combobox<S> {
        Combobox {
            key: key.into(),
            label: label.into(),
            options: options.into_iter().map(Into::into).collect(),
            text: String::new(),
            open: false,
            active: None,
            placeholder: None,
            empty: empty.into(),
            disabled: false,
            on_event: None,
        }
    }

    /// Sets the current input text.
    pub fn text(mut self, text: &str) -> Self {
        self.text = text.to_string();
        self
    }

    /// Sets whether the suggestion list is open.
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// Sets the highlighted suggestion index within the filtered list.
    pub fn active(mut self, active: Option<usize>) -> Self {
        self.active = active;
        self
    }

    /// Sets placeholder text shown when the field is empty.
    pub fn placeholder(mut self, words: impl Into<String>) -> Self {
        self.placeholder = Some(words.into());
        self
    }

    /// Disables the combobox when `true`.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets the handler called for combobox events.
    pub fn on_event(mut self, f: impl Fn(&mut S, &mut Act, ComboEvent) + 'static) -> Self {
        self.on_event = Some(Rc::new(f));
        self
    }

    /// The combobox shows and changes the model `get` finds in the state.
    pub fn bind(self, model: &ComboModel, get: fn(&mut S) -> &mut ComboModel) -> Self {
        self.text(&model.text)
            .open(model.open)
            .active(model.active)
            .on_event(move |s, _, ev| get(s).apply(ev))
    }

    /// Builds the combobox element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str().to_string();
        let shown = narrow(&self.options, &self.text);
        let open = self.open && !self.disabled;
        let words: Vec<String> = shown.iter().map(|&i| self.options[i].clone()).collect();
        let emit = self.on_event;

        let list_id = format!("{key}:list");
        let opt = format!("{key}:opt");
        let mut walk = FieldList::new(
            format!("{key}:field"),
            list_id.clone(),
            words.len(),
            move |i| format!("{opt}:{i}"),
        )
        .lit(self.active)
        .open(open);
        if let Some(h) = &emit {
            let (h, words) = (Rc::clone(h), words.clone());
            walk = walk.on_ask(move |s, a, ask| {
                h(
                    s,
                    a,
                    match ask {
                        ListAsk::Light(i) => ComboEvent::Highlight(i),
                        ListAsk::Take(i) => ComboEvent::Choose(words[i].clone()),
                        ListAsk::Close => ComboEvent::Open(false),
                    },
                );
                true
            });
        }

        let focused = cx.focus_within(&key);
        let mut field = text_field(format!("{key}:field"))
            .label(self.label.clone())
            .value(&self.text)
            .focus_ring(weft::Color::TRANSPARENT)
            .grow(1.0)
            .h_full()
            .font_size(crate::look::input_font_size(t))
            .color(c.text_strong)
            .disabled(self.disabled);
        if let Some(p) = &self.placeholder {
            field = field.placeholder(p);
        }
        if let Some(h) = &emit {
            let edit = Rc::clone(h);
            field = field
                .on_change(move |s, a, new: &str| edit(s, a, ComboEvent::Edit(new.to_string())));
        }
        let field = walk.field(field);

        let mut bar = InputShell::new()
            .key(key.clone())
            .role(Role::ComboBox)
            .label(self.label.clone())
            .focused(focused)
            .disabled(self.disabled)
            .gap(t.spacing.s1)
            .child(field)
            .chevron()
            .build(cx)
            .expanded(open)
            .has_popup(Popup::ListBox)
            .clip();
        if open {
            bar = bar.controls(list_id.clone());
        }
        if let Some(active) = walk.lit_key() {
            bar = bar.active_descendant(active);
        }
        if let (Some(h), false) = (&emit, self.disabled) {
            let h = Rc::clone(h);
            bar = bar.on_focus_change_with(move |s, a, within| {
                if !within {
                    h(s, a, ComboEvent::Open(false));
                }
            });
        }

        if open {
            // The suggestions start on the edge of what is typed above them.
            let pad_x = InputSize::Medium.pad_x() - menu_inset(t);
            let mut rows = Vec::new();
            for (pos, label) in words.iter().enumerate() {
                let lit = self.active == Some(pos);
                let matched = crate::search::fuzzy(self.text.trim(), label)
                    .map(|(_, at)| at)
                    .unwrap_or_default();
                let item = OptionRow::new(format!("{key}:opt:{pos}"), label.clone())
                    .matched(matched)
                    .selected(lit)
                    .highlighted(lit)
                    .in_menu(true)
                    .build(cx)
                    .pad_start(pad_x)
                    .pad_end(pad_x);
                rows.push(walk.row(pos, item));
            }
            let mut panel = col().max_h(232.0).scroll_y();
            panel = if rows.is_empty() {
                panel.child(
                    text(self.empty)
                        .key(format!("{key}:empty"))
                        .role(Role::Status)
                        .pad_xy(pad_x, t.spacing.s2)
                        .font_size(t.text.select)
                        .color(c.text_muted),
                )
            } else {
                panel.children(rows)
            };
            let mut list = menu_surface(t, overlay())
                .hover_group()
                .key(list_id)
                .role(Role::ListBox)
                .label(self.label)
                .anchor(key.as_str())
                .placement(
                    Placement::default()
                        .side(Side::Bottom)
                        .cross(Cross::Start)
                        .gap(4.0),
                )
                .match_anchor_width()
                .no_focus();
            if let Some(h) = emit {
                list = list.on_dismiss_with(move |s, a| h(s, a, ComboEvent::Open(false)));
            }
            bar = bar.child(list.child(panel));
        }
        bar
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fruit() -> Vec<String> {
        ["Apple", "Apricot", "Banana", "Cherry"]
            .map(String::from)
            .to_vec()
    }

    #[test]
    fn the_list_narrows_to_what_contains_the_text() {
        assert_eq!(narrow(&fruit(), "ap"), vec![0, 1]);
        assert_eq!(narrow(&fruit(), "AN"), vec![2]);
        assert_eq!(narrow(&fruit(), ""), vec![0, 1, 2, 3]);
        assert!(narrow(&fruit(), "zzz").is_empty());
    }

    #[test]
    fn narrow_matches_subsequences_case_insensitively() {
        let cities: Vec<String> = ["Tokyo", "San Francisco", "Toronto", "Kyoto"]
            .map(String::from)
            .to_vec();
        assert_eq!(narrow(&cities, "tky"), vec![0]);
        assert_eq!(narrow(&cities, "TKY"), vec![0]);
        assert_eq!(narrow(&cities, "sf"), vec![1]);
        assert_eq!(narrow(&cities, "SFO"), vec![1]);
    }

    #[test]
    fn narrow_ranks_by_score_and_preserves_order_on_ties() {
        let opts: Vec<String> = [
            "Anna Brown", // scattered subsequence for "ab"
            "Cabal",      // mid-word contiguous run for "ab"
            "New Abacus", // word-boundary contiguous run for "ab"
            "Abel",       // prefix match for "ab"
            "Ab",         // exact match for "ab"
            "Abigail",    // prefix match tie with "Abel"
            "Zed",        // no match
        ]
        .map(String::from)
        .to_vec();
        assert_eq!(narrow(&opts, "ab"), vec![4, 3, 5, 2, 1, 0]);
        assert_eq!(narrow(&opts, "  ab  "), vec![4, 3, 5, 2, 1, 0]);
    }

    #[test]
    fn narrow_preserves_original_order_on_empty_and_whitespace_queries() {
        let opts: Vec<String> = ["Zed", "Tokyo", "Café", "東京"].map(String::from).to_vec();
        assert_eq!(narrow(&opts, ""), vec![0, 1, 2, 3]);
        assert_eq!(narrow(&opts, "   \t\n "), vec![0, 1, 2, 3]);
        assert!(narrow(&opts, "not-there").is_empty());
        assert!(narrow(&[], "a").is_empty());
        assert!(narrow(&[], "").is_empty());
        assert_eq!(narrow(&opts, "cf"), vec![2]);
        assert_eq!(narrow(&opts, "東"), vec![3]);
    }

    #[test]
    fn typing_opens_the_list_and_choosing_closes_it() {
        let mut m = ComboModel::new("");
        m.apply(ComboEvent::Edit("ap".into()));
        assert!(m.is_open());
        m.apply(ComboEvent::Highlight(1));
        m.apply(ComboEvent::Choose("Apricot".into()));
        assert_eq!((m.text(), m.is_open()), ("Apricot", false));
    }
}
