//! A select with groups: options under headings and lines between them.

use std::rc::Rc;

use weft::{Cx, El, Key, SelectOption, select};

type OpenHandler<S> = Rc<dyn Fn(&mut S, bool)>;
type ChooseHandler<S> = Rc<dyn Fn(&mut S, usize)>;

/// A select: a button that shows the chosen option and opens a list of options against it, which
/// can be grouped under headings and lines. The keys, the typing of a letter, and the way it
/// closes are those of the plain [`select`](weft::select); headings and lines take no focus.
///
/// Places are counted over the options alone: `selected` and `on_choose` never count a heading
/// or a line.
pub struct Select<S> {
    key: Key,
    placeholder: String,
    entries: Vec<SelectOption>,
    /// The entry of each option, by the option's place.
    options: Vec<usize>,
    selected: Option<usize>,
    open: bool,
    on_open: Option<OpenHandler<S>>,
    on_choose: Option<ChooseHandler<S>>,
}

impl<S: 'static> Select<S> {
    /// `placeholder` is what the button says while nothing is chosen.
    pub fn new(key: impl Into<Key>, placeholder: impl Into<String>) -> Select<S> {
        Select {
            key: key.into(),
            placeholder: placeholder.into(),
            entries: Vec::new(),
            options: Vec::new(),
            selected: None,
            open: false,
            on_open: None,
            on_choose: None,
        }
    }

    fn push(&mut self, option: SelectOption) {
        self.options.push(self.entries.len());
        self.entries.push(option);
    }

    /// An option.
    pub fn option(mut self, label: impl Into<String>) -> Self {
        self.push(SelectOption::new(label));
        self
    }

    /// An option that is shown dimmed and cannot be chosen.
    pub fn disabled_option(mut self, label: impl Into<String>) -> Self {
        self.push(SelectOption::new(label).disabled(true));
        self
    }

    /// A line between what came before and what comes after.
    pub fn separator(mut self) -> Self {
        self.entries.push(SelectOption::separator());
        self
    }

    /// A group: a heading over its options, set off from what came before by a line.
    pub fn group<O: Into<String>>(
        mut self,
        heading: impl Into<String>,
        options: impl IntoIterator<Item = O>,
    ) -> Self {
        if !self.entries.is_empty() {
            self.entries.push(SelectOption::separator());
        }
        self.entries.push(SelectOption::heading(heading));
        for o in options {
            self.push(SelectOption::new(o));
        }
        self
    }

    /// The place, among the options, of the chosen one.
    pub fn selected(mut self, selected: Option<usize>) -> Self {
        self.selected = selected;
        self
    }

    /// Whether the list is open; `on_open` is told the state to go to when the button is
    /// pressed and when the list closes by Escape or a press outside.
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// Sets the handler called when the option list opens or closes.
    pub fn on_open(mut self, f: impl Fn(&mut S, bool) + 'static) -> Self {
        self.on_open = Some(Rc::new(f));
        self
    }

    /// Runs with the place, among the options, of the one that was pressed.
    pub fn on_choose(mut self, f: impl Fn(&mut S, usize) + 'static) -> Self {
        self.on_choose = Some(Rc::new(f));
        self
    }

    /// Builds the select element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let places = self.options.clone();
        let selected = self.selected.and_then(|i| places.get(i).copied());
        let on_open = self.on_open;
        let on_choose = self.on_choose;
        let at = places.clone();
        let list_key = format!("{}:list", self.key.as_str());
        let open = self.open;
        let mut el = select(
            cx,
            self.key,
            &self.placeholder,
            self.entries,
            weft::SelectState::new(selected, open),
            move |s: &mut S, open| {
                if let Some(f) = &on_open {
                    f(s, open);
                }
            },
            move |s: &mut S, entry| {
                if let (Some(f), Some(i)) = (&on_choose, at.iter().position(|&e| e == entry)) {
                    f(s, i);
                }
            },
        )
        .has_popup(weft::Popup::ListBox);
        if open {
            el = el.controls(list_key);
        }
        el
    }
}
