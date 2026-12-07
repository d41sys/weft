//! A select with groups: options under headings and lines between them.

use std::rc::Rc;

use weft::{
    Align, Builtin, Color, Cross, Cursor, Cx, El, Key, KeyEvent, Nav, Placement, Role, Side, col,
    el, icon, overlay, row, text,
};

use crate::look::{
    PRESS_SCALE, held, held_surface, hover, hover_selected, hover_surface, overlay_border,
    popover_enter, popover_exit, quick, selected_fill,
};

type OpenHandler<S> = Rc<dyn Fn(&mut S, bool)>;
type ChooseHandler<S> = Rc<dyn Fn(&mut S, usize)>;

const CHECK_SLOT: f32 = 16.0;

#[derive(Clone, Debug, PartialEq, Eq)]
enum Entry {
    Option { label: String, disabled: bool },
    Heading(String),
    Separator,
}

/// A select: a button that shows the chosen option and opens a list of options against it, which
/// can be grouped under headings and lines. The keys, the typing of a letter, and the way it
/// closes are those of the plain [`select`](weft::select); headings and lines take no focus.
///
/// Places are counted over the options alone: `selected` and `on_choose` never count a heading
/// or a line.
pub struct Select<S> {
    key: Key,
    placeholder: String,
    entries: Vec<Entry>,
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
        self.entries.push(Entry::Option {
            label: label.into(),
            disabled,
        });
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
        self.entries.push(Entry::Separator);
        self
    }

    /// A group: a heading over its options, set off from what came before by a line.
    pub fn group<O: Into<String>>(
        mut self,
        heading: impl Into<String>,
        options: impl IntoIterator<Item = O>,
    ) -> Self {
        if !self.entries.is_empty() {
            self.entries.push(Entry::Separator);
        }
        self.entries.push(Entry::Heading(heading.into()));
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
        let selected_entry = self.selected.and_then(|i| self.options.get(i).copied());
        let shown = selected_entry.and_then(|idx| match self.entries.get(idx) {
            Some(Entry::Option { label, .. }) => Some(label.as_str()),
            _ => None,
        });
        let open = self.open;
        let on_open: OpenHandler<S> = self.on_open.unwrap_or_else(|| Rc::new(|_, _| {}));
        let on_choose: ChooseHandler<S> = self.on_choose.unwrap_or_else(|| Rc::new(|_, _| {}));
        let toggle = Rc::clone(&on_open);
        let arrows = Rc::clone(&on_open);

        let mut trigger = row()
            .key(self.key.clone())
            .role(Role::ComboBox)
            .label(shown.unwrap_or(&self.placeholder))
            .expanded(open)
            .has_popup(weft::Popup::ListBox)
            .focusable()
            .focus_ring(c.focus_ring)
            .cursor(Cursor::Pointer)
            .h(36.0)
            .align(Align::Center)
            .gap(t.spacing.s2)
            .pad_xy(t.spacing.s3, 0.0)
            .fill(c.raised)
            .hover_fill(hover_surface(t, c.raised))
            .hover_border(c.line_strong)
            .pressed_fill(held_surface(t, c.raised))
            .pressed_scale(PRESS_SCALE)
            .border(1.0, c.line)
            .radius(t.radii.medium)
            .animate(quick(t))
            .child(
                text(shown.unwrap_or(&self.placeholder))
                    .font_size(t.text.select)
                    .color(if shown.is_some() {
                        c.text_strong
                    } else {
                        c.text_muted
                    })
                    .grow(1.0),
            )
            .child(
                icon(Builtin::ChevronDown)
                    .size(14.0)
                    .color(c.text_muted)
                    .el(),
            )
            .on_press(move |s| toggle(s, !open))
            .on_key(move |s, ev: &KeyEvent| {
                if !open && matches!(ev.key.as_str(), "ArrowDown" | "ArrowUp") {
                    arrows(s, true);
                    return true;
                }
                false
            });

        if open {
            let list_key = format!("{}:list", self.key.as_str());
            let dismiss = Rc::clone(&on_open);
            let mut list = overlay()
                .key(list_key.as_str())
                .role(Role::ListBox)
                .anchor(self.key.clone())
                .placement(
                    Placement::default()
                        .side(Side::Bottom)
                        .cross(Cross::Start)
                        .gap(4.0),
                )
                .arrow_nav(Nav::Vertical)
                .match_anchor_width()
                .enter(popover_enter(t))
                .exit(popover_exit(t))
                .on_dismiss(move |s| dismiss(s, false));
            if let Some(entry_idx) = selected_entry {
                list = list.initial_focus(format!("{list_key}:{entry_idx}"));
            }

            let mut rows = Vec::new();
            for (i, entry) in self.entries.iter().enumerate() {
                match entry {
                    Entry::Separator => {
                        rows.push(
                            col()
                                .pad_xy(0.0, t.spacing.s1)
                                .child(el().role(Role::Separator).h(1.0).fill(c.line)),
                        );
                    }
                    Entry::Heading(label) => {
                        rows.push(
                            text(label.clone())
                                .role(Role::Heading)
                                .pad_xy(t.spacing.s3, t.spacing.s1)
                                .font_size(t.text.xs.size)
                                .weight(t.text.weight.semibold)
                                .color(c.text_muted),
                        );
                    }
                    Entry::Option { label, disabled } => {
                        let okey = format!("{list_key}:{i}");
                        let is_selected = selected_entry == Some(i);
                        let is_focused = cx.is_focused(&okey);
                        let ink = if *disabled {
                            c.text_faint
                        } else {
                            c.text_strong
                        };
                        let mark = if is_selected {
                            icon(Builtin::Check).size(CHECK_SLOT - 2.0).color(ink).el()
                        } else {
                            el()
                        };
                        let mut item = row()
                            .key(okey.as_str())
                            .role(Role::Option)
                            .label(label.clone())
                            .selected(is_selected)
                            .disabled(*disabled)
                            .focusable()
                            .focus_ring(Color::TRANSPARENT)
                            .align(Align::Center)
                            .gap(t.spacing.s2)
                            .pad_xy(t.spacing.s2 + 2.0, t.spacing.s1 + 2.0)
                            .radius(t.radii.small)
                            .fill(if is_focused {
                                selected_fill(t)
                            } else {
                                Color::TRANSPARENT
                            })
                            .hover_fill(if is_focused {
                                hover_selected(t)
                            } else {
                                hover(t)
                            })
                            .pressed_fill(held(t))
                            .pressed_scale(PRESS_SCALE)
                            .animate(quick(t))
                            .child(mark.w(CHECK_SLOT).h(CHECK_SLOT).center())
                            .child(
                                text(label.clone())
                                    .font_size(t.text.select)
                                    .color(ink)
                                    .grow(1.0),
                            );
                        if !*disabled {
                            let opt_pos = self.options.iter().position(|&e| e == i);
                            let choose = Rc::clone(&on_choose);
                            let close = Rc::clone(&on_open);
                            let hover_key = okey.clone();
                            item = item
                                .cursor(Cursor::Pointer)
                                .on_hover_with(move |_, a, over| {
                                    if over {
                                        a.focus(hover_key.as_str());
                                    }
                                })
                                .on_press(move |s| {
                                    close(s, false);
                                    if let Some(pos) = opt_pos {
                                        choose(s, pos);
                                    }
                                });
                        }
                        rows.push(item);
                    }
                }
            }
            let panel = col()
                .pad(t.spacing.s1)
                .fill(c.raised)
                .border(1.0, overlay_border(t))
                .radius(t.radii.medium)
                .min_w(160.0)
                .children(rows);
            trigger = trigger.controls(list_key).child(list.child(panel));
        }
        trigger
    }
}
