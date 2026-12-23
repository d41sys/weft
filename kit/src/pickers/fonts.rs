//! [`FontPicker`]: each family's name drawn in the family.

use std::rc::Rc;

use weft::{Act, Cx, El, FieldList, Key, ListAsk, Role, col, text_field};

use super::{nothing, popup, search_box, trigger, trigger_key, trigger_words};
use crate::look::{Handler, scaled};
use crate::option_row::{OptionHeading, OptionRow};

/// One family a [`FontPicker`] offers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FontChoice {
    /// The family as the text engine is asked for it.
    pub family: &'static str,
    /// Its name for a person.
    pub name: &'static str,
}

impl FontChoice {
    /// A family and its name.
    pub const fn new(family: &'static str, name: &'static str) -> FontChoice {
        FontChoice { family, name }
    }
}

/// What a [`FontPicker`] keeps between frames.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FontPickerModel {
    open: bool,
    query: String,
    active: usize,
}

impl FontPickerModel {
    /// Whether the popup is open.
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Closes the popup and forgets the search.
    pub fn close(&mut self) {
        self.open = false;
        self.query.clear();
        self.active = 0;
    }
}

/// The words of a [`FontPicker`], which the app gives.
#[derive(Clone, Debug)]
pub struct FontPickerLabels {
    /// The control's name ("Font").
    pub name: String,
    /// What the button says with nothing chosen.
    pub placeholder: String,
    /// The search field's name.
    pub search: String,
    /// What the empty search field says.
    pub search_placeholder: String,
    /// The heading of the families used lately.
    pub recent: String,
    /// The heading of the others.
    pub all: String,
    /// What is said when nothing matches.
    pub no_matches: String,
}

/// Draws what `build` makes in the family `family`.
fn in_family<S>(cx: &Cx, family: &'static str, build: impl FnOnce(&Cx) -> El<S>) -> El<S> {
    let mut theme = cx.theme().clone();
    theme.text.family_text = family;
    cx.themed(&Rc::new(theme), build)
}

/// A button that shows the chosen family, set in it, and opens the families, each set in
/// itself, those used lately first. Typing narrows them, Up, Down, Home and End walk them,
/// Enter takes one and Escape closes.
pub struct FontPicker<S> {
    key: Key,
    labels: FontPickerLabels,
    fonts: Vec<FontChoice>,
    selected: Option<String>,
    recent: Vec<String>,
    model: FontPickerModel,
    get: Option<fn(&mut S) -> &mut FontPickerModel>,
    on_change: Option<Handler<S, &'static str>>,
}

impl<S: 'static> FontPicker<S> {
    /// A picker of `fonts`, with the family `selected`.
    pub fn new(
        key: impl Into<Key>,
        labels: FontPickerLabels,
        fonts: impl IntoIterator<Item = FontChoice>,
        selected: Option<&str>,
    ) -> FontPicker<S> {
        FontPicker {
            key: key.into(),
            labels,
            fonts: fonts.into_iter().collect(),
            selected: selected.map(str::to_string),
            recent: Vec::new(),
            model: FontPickerModel::default(),
            get: None,
            on_change: None,
        }
    }

    /// The families used lately, the latest first.
    pub fn recent(mut self, families: &[impl AsRef<str>]) -> Self {
        self.recent = families.iter().map(|f| f.as_ref().to_string()).collect();
        self
    }

    /// The model the app keeps.
    pub fn bind(
        mut self,
        model: &FontPickerModel,
        get: fn(&mut S) -> &mut FontPickerModel,
    ) -> Self {
        self.model = model.clone();
        self.get = Some(get);
        self
    }

    /// Runs with the family that was chosen.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, &'static str) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// The families in the order shown, and how many of the first are recent.
    fn shown(&self) -> (Vec<FontChoice>, usize) {
        let query = self.model.query.trim();
        if !query.is_empty() {
            let found = self
                .fonts
                .iter()
                .filter(|f| crate::search::fuzzy(query, f.name).is_some())
                .copied()
                .collect();
            return (found, 0);
        }
        let mut out: Vec<FontChoice> = self
            .recent
            .iter()
            .filter_map(|r| self.fonts.iter().find(|f| f.family == r).copied())
            .collect();
        let recent = out.len();
        let rest: Vec<FontChoice> = self
            .fonts
            .iter()
            .filter(|f| !out[..recent].contains(f))
            .copied()
            .collect();
        out.extend(rest);
        (out, recent)
    }

    /// Builds the button, and the popup while it is open.
    pub fn build(self, cx: &Cx) -> El<S> {
        let key = self.key.as_str().to_string();
        let chosen = self
            .fonts
            .iter()
            .find(|f| self.selected.as_deref() == Some(f.family))
            .copied();
        let shown = chosen.map(|f| f.name);
        let words = in_family(
            cx,
            chosen.map_or(cx.theme().text.family_text, |f| f.family),
            |cx| trigger_words(cx, shown, &self.labels.placeholder),
        );
        let button = trigger(
            cx,
            &key,
            &self.labels.name,
            words,
            shown,
            self.model.open,
            None,
        );
        let Some(get) = self.get else {
            return col().key(key).w_full().child(button);
        };
        let at = self
            .shown()
            .0
            .iter()
            .position(|f| Some(f.family) == self.selected.as_deref());
        let button = button.on_press_with(move |s, _| {
            let m = get(s);
            if m.open {
                m.close();
            } else {
                m.open = true;
                m.active = at.unwrap_or(0);
            }
        });
        let mut out = col().key(key.clone()).w_full().child(button);
        if self.model.open {
            out = out.child(self.panel(cx, &key, get));
        }
        out
    }

    fn panel(&self, cx: &Cx, key: &str, get: fn(&mut S) -> &mut FontPickerModel) -> El<S> {
        let t = cx.theme();
        let (fonts, recent) = self.shown();
        let active = self.model.active.min(fonts.len().saturating_sub(1));
        let search_key = format!("{key}:search");
        let list_key = format!("{key}:list");
        let row_key = {
            let (key, fonts) = (key.to_string(), fonts.clone());
            move |i: usize| format!("{key}:font:{}", fonts[i].name)
        };
        let walk = {
            let (fonts, on_change) = (fonts.clone(), self.on_change.clone());
            FieldList::new(
                search_key.clone(),
                list_key.clone(),
                fonts.len(),
                row_key.clone(),
            )
            .lit(Some(active))
            .on_ask(move |s, a, ask| {
                match ask {
                    ListAsk::Light(i) => get(s).active = i,
                    ListAsk::Take(i) => {
                        get(s).close();
                        if let Some(f) = &on_change {
                            f(s, a, fonts[i].family);
                        }
                    }
                    ListAsk::Close => get(s).close(),
                }
                true
            })
        };
        let field = walk.field(
            text_field(search_key.clone())
                .label(self.labels.search.clone())
                .value(&self.model.query)
                .placeholder(&self.labels.search_placeholder)
                .on_change(move |s, _, q: &str| {
                    let m = get(s);
                    m.query = q.to_string();
                    m.active = 0;
                }),
        );
        let mut list = col()
            .key(list_key)
            .role(Role::ListBox)
            .label(self.labels.name.clone())
            .max_h(scaled(t, 264.0))
            .scroll_y()
            .hover_group();
        if fonts.is_empty() {
            list = list.child(nothing(cx, key, &self.labels.no_matches));
        }
        for (i, font) in fonts.iter().enumerate() {
            let heading = match i {
                0 if recent > 0 => Some(&self.labels.recent),
                i if recent > 0 && i == recent => Some(&self.labels.all),
                _ => None,
            };
            if let Some(h) = heading {
                list = list.child(OptionHeading::new(h.clone()).lead_slot(true).build(cx));
            }
            let on = self.selected.as_deref() == Some(font.family);
            let row = in_family(cx, font.family, |cx| {
                OptionRow::new(row_key(i), font.name)
                    .in_menu(true)
                    .check(on)
                    .highlighted(i == active)
                    .build(cx)
                    .shrink(0.0)
            });
            list = list.child(walk.row(i, row));
        }
        popup(cx, key, trigger_key(key), &self.labels.name, move |s| {
            get(s).close()
        })
        .match_anchor_width()
        .initial_focus(search_key)
        .child(
            col()
                .min_w(scaled(t, 240.0))
                .gap(t.spacing.s1)
                .child(search_box(cx, key, field))
                .child(list),
        )
    }
}
