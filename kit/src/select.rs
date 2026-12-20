//! A select with groups: options under headings and lines between them.

use std::rc::Rc;

use weft::{Cx, El, Key, SelectOption, SelectState, select_with, text};

use crate::input_shell::InputShell;
use crate::look::{input_font_size, pressable};
use crate::popup_look::KitLook;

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

    fn push(&mut self, label: impl Into<String>, disabled: bool) {
        self.options.push(self.entries.len());
        self.entries
            .push(SelectOption::new(label).disabled(disabled));
    }

    /// An option.
    pub fn option(mut self, label: impl Into<String>) -> Self {
        self.push(label, false);
        self
    }

    /// An option that is shown dimmed and cannot be chosen.
    pub fn disabled_option(mut self, label: impl Into<String>) -> Self {
        self.push(label, true);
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
            self.push(o, false);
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
        let t = cx.theme();
        let c = &t.colors;
        let selected = self.selected.and_then(|i| self.options.get(i).copied());
        let shown = selected.map(|i| self.entries[i].label());
        let words = shown.unwrap_or(&self.placeholder);
        let trigger = InputShell::new()
            .key(self.key)
            .label(words)
            .focused(self.open)
            .gap(t.spacing.s2)
            .text_inset(0.0)
            .child(
                text(words)
                    .font_size(input_font_size(t))
                    .color(if shown.is_some() {
                        c.text_strong
                    } else {
                        c.text_muted
                    })
                    // A trigger narrower than its words cuts them on one line, never wraps; the
                    // whole words are in its tooltip.
                    .max_lines(1)
                    .tooltip(shown.unwrap_or(&self.placeholder))
                    .min_w(0.0)
                    .grow(1.0),
            )
            .chevron()
            .build(cx);
        let (on_open, on_choose, options) = (self.on_open, self.on_choose, self.options);
        select_with(
            cx,
            &KitLook,
            pressable(t, trigger, false),
            self.entries,
            SelectState::new(selected, self.open),
            move |s, open| {
                if let Some(f) = &on_open {
                    f(s, open);
                }
            },
            // The list counts its headings and lines; the app counts the options alone.
            move |s, entry| {
                if let Some(f) = &on_choose
                    && let Ok(i) = options.binary_search(&entry)
                {
                    f(s, i);
                }
            },
        )
    }
}
