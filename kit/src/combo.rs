//! A combobox: a text field with a list of suggestions under it that narrows as the person
//! types. The focus stays in the field, and the list is walked with the arrow keys.

use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Cross, Cx, El, Key, KeyEvent, Placement, Popup, Role, Side, col, icon,
    overlay, row, text, text_field,
};

use crate::look::{Handler, held, hover, popover_enter, popover_exit, quick, selected_fill};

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
        let active_key = if open {
            self.active
                .filter(|&pos| pos < words.len())
                .map(|pos| format!("{key}:opt:{pos}"))
        } else {
            None
        };

        let focused = cx.focus_within(&key);
        let mut field = text_field(format!("{key}:field"))
            .label(self.label.clone())
            .value(&self.text)
            .has_popup(Popup::ListBox)
            .focus_ring(weft::Color::TRANSPARENT)
            .grow(1.0)
            .h_full()
            .pad_xy(t.spacing.s3, 0.0)
            .font_size(crate::look::input_font_size(t))
            .color(c.text_strong)
            .disabled(self.disabled);
        if open {
            field = field.controls(list_id.clone());
        }
        if let Some(active) = &active_key {
            field = field.active_descendant(active.clone());
        }
        if let Some(p) = &self.placeholder {
            field = field.placeholder(p);
        }
        if let Some(h) = &emit {
            let (edit, keys) = (Rc::clone(h), Rc::clone(h));
            let lit = self.active.filter(|&pos| pos < words.len());
            let list = words.clone();
            let list_key = format!("{key}:opt");
            field = field
                .on_change(move |s, a, new: &str| edit(s, a, ComboEvent::Edit(new.to_string())))
                .on_key_with(move |s, a: &mut Act, ev: &KeyEvent| {
                    let m = ev.mods;
                    if m.cmd || m.ctrl || m.alt || m.shift {
                        return false;
                    }
                    let n = list.len();
                    match ev.key.as_str() {
                        "ArrowDown" | "ArrowUp" if n > 0 => {
                            let down = ev.key == "ArrowDown";
                            let to = match (lit, down) {
                                (None, true) => 0,
                                (None, false) => n - 1,
                                (Some(i), true) => (i + 1) % n,
                                (Some(i), false) => (i + n - 1) % n,
                            };
                            keys(s, a, ComboEvent::Highlight(to));
                            a.scroll_into_view(format!("{list_key}:{to}"));
                            true
                        }
                        "Home" if open && n > 0 => {
                            keys(s, a, ComboEvent::Highlight(0));
                            a.scroll_into_view(format!("{list_key}:0"));
                            true
                        }
                        "End" if open && n > 0 => {
                            let to = n - 1;
                            keys(s, a, ComboEvent::Highlight(to));
                            a.scroll_into_view(format!("{list_key}:{to}"));
                            true
                        }
                        "Enter" if open => match lit.and_then(|i| list.get(i)) {
                            Some(words) => {
                                keys(s, a, ComboEvent::Choose(words.clone()));
                                true
                            }
                            None => false,
                        },
                        "Escape" if open => {
                            keys(s, a, ComboEvent::Open(false));
                            true
                        }
                        _ => false,
                    }
                });
        }

        let bar_border = if focused {
            c.accent
        } else {
            crate::look::control_border(t)
        };
        let mut bar = row()
            .key(key.clone())
            .role(Role::ComboBox)
            .label(self.label.clone())
            .expanded(open)
            .has_popup(Popup::ListBox)
            .h(36.0)
            .align(Align::Center)
            .gap(t.spacing.s1)
            .pad_end(t.spacing.s3)
            .fill(c.raised)
            .border(1.0, bar_border)
            .hover_border(if focused { c.accent } else { c.text_muted })
            .radius(t.radii.medium)
            .clip()
            .animate(quick(t))
            .child(field)
            .child(
                icon(Builtin::ChevronDown)
                    .size(14.0)
                    .color(c.text_muted)
                    .el(),
            );
        if open {
            bar = bar.controls(list_id.clone());
        }
        if let Some(active) = active_key {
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
            let h = emit.clone();
            let mut rows = Vec::new();
            for (pos, label) in words.iter().enumerate() {
                let lit = self.active == Some(pos);
                let mut item = row()
                    .key(format!("{key}:opt:{pos}"))
                    .role(Role::Option)
                    .label(label.clone())
                    .selected(lit)
                    .pad_xy(t.spacing.s2, t.spacing.s1 + 2.0)
                    .radius(t.radii.small)
                    .fill(if lit {
                        selected_fill(t)
                    } else {
                        weft::Color::TRANSPARENT
                    })
                    .animate(quick(t))
                    .child(
                        text(label.clone())
                            .font_size(t.text.select)
                            .weight(if lit {
                                t.text.weight.medium
                            } else {
                                t.text.weight.regular
                            })
                            .color(c.text_strong),
                    );
                if let Some(h) = &h {
                    let (pick, over) = (Rc::clone(h), Rc::clone(h));
                    let label = label.clone();
                    item = item
                        .hover_fill(if lit { selected_fill(t) } else { hover(t) })
                        .pressed_fill(held(t))
                        .on_hover_with(move |s, a, on| {
                            if on {
                                over(s, a, ComboEvent::Highlight(pos));
                            }
                        })
                        .on_press_with(move |s, a| pick(s, a, ComboEvent::Choose(label.clone())));
                }
                rows.push(item);
            }
            let panel_border = if t.scheme.is_dark() {
                c.line_strong
            } else {
                c.line
            };
            let mut panel = col()
                .pad(t.spacing.s1)
                .gap(1.0)
                .fill(c.raised)
                .border(1.0, panel_border)
                .radius(t.radii.medium)
                .max_h(232.0)
                .scroll_y();
            panel = if rows.is_empty() {
                panel.child(
                    text(self.empty)
                        .key(format!("{key}:empty"))
                        .role(Role::Status)
                        .pad_xy(t.spacing.s3, t.spacing.s2)
                        .font_size(t.text.select)
                        .color(c.text_muted),
                )
            } else {
                panel.children(rows)
            };
            let mut list = overlay()
                .key(format!("{key}:list"))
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
                .enter(popover_enter(t))
                .exit(popover_exit(t))
                .no_focus();
            if let Some(h) = h {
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
