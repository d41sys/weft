//! Choosing: from levels, from a tree, from a list, from cards and chips, people, icons,
//! fonts, reactions and scores.
//!
//! The parts that open a popup share its trigger, its surface and its search box from here:
//! each closes on Escape and on a press outside, and the focus goes back to what opened it.

mod cards;
mod cascader;
mod fonts;
mod icons;
mod list_box;
mod people;
mod reaction;
mod scale;
mod tree_select;

pub use cards::{ChoiceCard, ChoiceCards, OptionPills, PickOption, TagChoice, VariantPicker};
pub use cascader::{
    CascadeNode, Cascader, CascaderLabels, CascaderModel, cascade_labels, cascade_search,
};
pub use fonts::{FontChoice, FontPicker, FontPickerLabels, FontPickerModel};
pub use icons::{IconItem, IconPicker, IconPickerLabels, IconPickerModel, icon_grid_step};
pub use list_box::{ListBox, ListBoxItem, ListBoxModel, list_range, list_type_ahead};
pub use people::{PersonPicker, PersonPickerLabels, PersonPickerModel, PickerPerson};
pub use reaction::{Reaction, ReactionPicker, ReactionPickerModel};
pub use scale::{MoodPicker, RankPicker};
pub use tree_select::{TreeSelect, TreeSelectLabels, TreeSelectModel, tree_summary};

use weft::{
    Align, Builtin, Color, Cross, Cx, El, FIELD_TEXT_INSET, Key, Placement, Popup, Role, Side, col,
    el, icon, overlay, row, text,
};

use crate::button::ButtonSize;
use crate::input_shell::{InputShell, InputSize, content_gap};
use crate::look::{Inset, input_font_size, pressable, quick};
use crate::option_row::{menu_inset, menu_surface};

/// The key of the button that opens the picker keyed `key`.
fn trigger_key(key: &str) -> String {
    format!("{key}:trigger")
}

/// The button of a picker that opens a popup: a field's frame that shows what is chosen, or
/// the placeholder, and a chevron. The caller gives it its `on_press`.
fn trigger<S: 'static>(
    cx: &Cx,
    key: &str,
    name: &str,
    words: El<S>,
    value: Option<&str>,
    open: bool,
    lead: Option<El<S>>,
) -> El<S> {
    let t = cx.theme();
    let tk = trigger_key(key);
    let mut shell = InputShell::new()
        .key(tk.clone())
        .role(Role::ComboBox)
        .label(name)
        .focused(open || cx.focus_within(&tk))
        .gap(t.spacing.s2)
        .text_inset(0.0);
    if let Some(lead) = lead {
        shell = shell.leading(lead);
    }
    let mut b = shell
        .child(words.grow(1.0).min_w(0.0))
        .chevron()
        .build(cx)
        .w_full()
        .expanded(open)
        .has_popup(Popup::Dialog);
    if let Some(v) = value {
        b = b.value_text(v);
    }
    pressable(t, b, false)
}

/// What a [`trigger`] says: the chosen words, or the placeholder in the quiet ink.
fn trigger_words<S>(cx: &Cx, value: Option<&str>, placeholder: &str) -> El<S> {
    let t = cx.theme();
    text(value.unwrap_or(placeholder))
        .font_size(input_font_size(t))
        .color(if value.is_some() {
            t.colors.text_strong
        } else {
            t.colors.text_muted
        })
        .max_lines(1)
        .tooltip_when_cut()
}

/// The surface of a picker's popup, against the element keyed `anchor`: a dialog named
/// `name` that closes on Escape and on a press outside.
fn popup<S: 'static>(
    cx: &Cx,
    key: &str,
    anchor: String,
    name: &str,
    dismiss: impl Fn(&mut S) + 'static,
) -> El<S> {
    menu_surface(cx.theme(), overlay())
        .key(format!("{key}:popup"))
        .role(Role::Dialog)
        .label(name)
        .anchor(anchor)
        .placement(
            Placement::default()
                .side(Side::Bottom)
                .cross(Cross::Start)
                .gap(4.0),
        )
        .press_through(true)
        .on_dismiss(dismiss)
}

/// The search at the top of a popup: a glass and the field the caller made (keyed
/// `<key>:search`, with its value, its handlers and its name), set off from what it searches by
/// one line under it. It draws no frame: the popup is its frame, and it has the caret.
pub(crate) fn search_box<S: 'static>(cx: &Cx, key: &str, field: El<S>) -> El<S> {
    col()
        .w_full()
        .shrink(0.0)
        .gap(cx.theme().spacing.s1)
        .child(search_line(cx, key, field).w_full())
        .child(menu_rule(cx))
}

/// A hairline across a popup, from one side of its frame to the other: it reaches over the
/// panel's own inset.
pub(crate) fn menu_rule<S: 'static>(cx: &Cx) -> El<S> {
    let t = cx.theme();
    el().h(1.0)
        .shrink(0.0)
        .margin_xy(-menu_inset(t), 0.0)
        .fill(t.colors.line)
}

/// The search of a popup whose panel has no inset of its own (its regions bring theirs, so the
/// lines between them reach the frame): the same glass and field at the same place as
/// [`search_box`]'s, and the line under them.
fn search_head<S: 'static>(cx: &Cx, key: &str, field: El<S>) -> El<S> {
    let t = cx.theme();
    col()
        .w_full()
        .shrink(0.0)
        .child(
            el().w_full()
                .pad(menu_inset(t))
                .child(search_line(cx, key, field).w_full()),
        )
        .child(el().w_full().h(1.0).fill(t.colors.line))
}

/// The glass and the field of [`search_box`] with no line under them, for a bar that draws its
/// own (a toolbar over a list).
pub(crate) fn search_line<S: 'static>(cx: &Cx, key: &str, field: El<S>) -> El<S> {
    let t = cx.theme();
    let c = &t.colors;
    row()
        .key(format!("{key}:search-box"))
        .align(Align::Center)
        // The field's rule: the picture at the inset, the text as far from it.
        .gap(content_gap(FIELD_TEXT_INSET))
        .pad_xy(Inset::GAP, Inset::GAP)
        .child(
            InputSize::Small
                .adornment(t, Builtin::Search, c.text_muted)
                .key(format!("{key}:search-icon")),
        )
        .child(
            field
                .grow(1.0)
                .min_w(0.0)
                .h(ButtonSize::XSmall.resolved_height(t))
                .align(Align::Center)
                .font_size(input_font_size(t))
                .color(c.text_strong)
                .focus_ring(Color::TRANSPARENT),
        )
}

/// The line under a popup list that has nothing to show.
fn nothing<S>(cx: &Cx, key: &str, words: &str) -> El<S> {
    let t = cx.theme();
    text(words)
        .key(format!("{key}:empty"))
        .role(Role::Status)
        .pad_xy(t.spacing.s3, t.spacing.s3)
        .font_size(t.text.select)
        .color(t.colors.text_muted)
}

/// A square box for a mark in a row that is not itself a control: on, partly on, or off.
fn check_box<S>(cx: &Cx, key: impl Into<Key>, on: Option<bool>) -> El<S> {
    let t = cx.theme();
    let c = &t.colors;
    let filled = on != Some(false);
    let boxed = el()
        .size(16.0, 16.0)
        .shrink(0.0)
        .radius(4.0)
        .center()
        .fill(if filled { c.accent } else { c.raised })
        .border(
            1.0,
            if filled {
                c.accent
            } else {
                crate::look::mark_border(t)
            },
        )
        .animate(quick(t))
        .a11y_hidden(true);
    let key = key.into();
    let pop = weft::Transition::fade(crate::look::pop_spring()).scale(0.45);
    match on {
        Some(true) => boxed.child(
            icon(Builtin::Check)
                .size(12.0)
                .color(c.on_accent)
                .el::<S>()
                .key(format!("{key}:on"))
                .enter(pop),
        ),
        None => boxed.child(
            el().key(format!("{key}:mixed"))
                .size(8.0, 2.0)
                .radius(1.0)
                .fill(c.on_accent)
                .enter(pop),
        ),
        Some(false) => boxed,
    }
}
