//! Form controls: one doc page per entry of the group, split by kind of control. Each file owns
//! the demo state of its pages, gathered here in [`FormsState`].

mod choice;
mod color;
mod date;
mod entry;
mod range;
mod special;
mod text;

use weft::{Align, Cx, El, Runtime, col, wrap_row};
use weft_kit::{Text, TextInk, TypeSize};

use crate::App;

/// The demo state of the Form controls pages: `App::forms_data.forms`.
#[derive(Default)]
pub struct FormsState {
    pub text: text::TextState,
    pub choice: choice::ChoiceState,
    pub entry: entry::EntryState,
    pub date: date::DateState,
    pub color: color::ColorState,
    pub range: range::RangeState,
    pub special: special::SpecialState,
}

/// The doc page of the Form controls entry `id`, or `None` for an id of another group.
pub fn page(id: &str, s: &App, cx: &Cx) -> Option<El<App>> {
    Some(match id {
        "input" => text::input(s, cx),
        "textarea" => text::textarea(s, cx),
        "input-shell" => text::input_shell(s, cx),
        "field" => text::field(s, cx),
        "fieldset" => text::fieldset(s, cx),
        "form" => text::form(s, cx),
        "form-error-summary" => text::form_error_summary(s, cx),
        "submit-button" => text::submit_button(s, cx),
        "checkbox" => choice::checkbox(s, cx),
        "radio-button" => choice::radio_button(s, cx),
        "radio-group" => choice::radio_group(s, cx),
        "radio-cards" => choice::radio_cards(s, cx),
        "switch" => choice::switch(s, cx),
        "select" => choice::select(s, cx),
        "multi-select" => choice::multi_select(s, cx),
        "combobox" => choice::combobox(s, cx),
        "tag-input" => entry::tag_input(s, cx),
        "number-input" => entry::number_input(s, cx),
        "currency-input" => entry::currency_input(s, cx),
        "otp-input" => entry::otp_input(s, cx),
        "pin-pad" => entry::pin_pad(s, cx),
        "inline-edit" => entry::inline_edit(s, cx),
        "search-bar" => entry::search_bar(s, cx),
        "find-bar" => entry::find_bar(s, cx),
        "filter-bar" => entry::filter_bar(s, cx),
        "date-input" => date::date_input(s, cx),
        "date-picker" => date::date_picker(s, cx),
        "date-range-picker" => date::date_range_picker(s, cx),
        "time-field" => date::time_field(s, cx),
        "date-time-field" => date::date_time_field(s, cx),
        "color-button" => color::color_button(s, cx),
        "color-input" => color::color_input(s, cx),
        "color-picker" => color::color_picker(s, cx),
        "color-wheel" => color::color_wheel(s, cx),
        "swatch-picker" => color::swatch_picker(s, cx),
        "gradient-editor" => color::gradient_editor(s, cx),
        "curve-editor" => color::curve_editor(s, cx),
        "slider" => range::slider(s, cx),
        "range-slider" => range::range_slider(s, cx),
        "angle-slider" => range::angle_slider(s, cx),
        "knob" => range::knob(s, cx),
        "wave-slider" => range::wave_slider(s, cx),
        "wheel-picker" => range::wheel_picker(s, cx),
        "rating" => range::rating(s, cx),
        "password-strength" => special::password_strength(s, cx),
        "shortcut-recorder" => special::shortcut_recorder(s, cx),
        "signature-pad" => special::signature_pad(s, cx),
        "file-dropzone" => special::file_dropzone(s, cx),
        "alignment-matrix" => special::alignment_matrix(s, cx),
        "transfer" => special::transfer(s, cx),
        "sortable-list" => special::sortable_list(s, cx),
        _ => return None,
    })
}

/// Sets the runtime hooks of the Form controls pages: the dropzone's open panel.
pub fn setup(rt: &mut Runtime<App>) {
    special::setup(rt);
}

/// A line under a demo that says what the control last told the app, keyed for the scripts.
fn readout(cx: &Cx, key: &str, words: impl Into<String>) -> El<App> {
    Text::new(words)
        .size(TypeSize::Sm)
        .ink(TextInk::Muted)
        .build(cx)
        .key(key)
}

/// Demos one under another.
fn stack(cx: &Cx, items: impl IntoIterator<Item = El<App>>) -> El<App> {
    col().w_full().gap(cx.theme().spacing.s3).children(items)
}

/// Demos side by side, wrapping when the row is full.
fn line(cx: &Cx, items: impl IntoIterator<Item = El<App>>) -> El<App> {
    let t = cx.theme();
    wrap_row()
        .w_full()
        .align(Align::Center)
        .gap(t.spacing.s4)
        .line_gap(t.spacing.s3)
        .children(items)
}
