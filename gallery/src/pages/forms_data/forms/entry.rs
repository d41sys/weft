//! Typing a value in: TagInput, NumberInput, CurrencyInput, InputOtp, PinPad, InlineEdit,
//! SearchBar, FindBar and FilterBar.

use weft::{Builtin, Cx, El};
use weft_kit::{
    CodeBlock, Currency, CurrencyInput, FilterBar, FilterFacet, FindBar, FindBarModel, InlineEdit,
    InlineEditModel, InputOtp, InputOtpModel, InputSize, NumberInput, NumberModel, PinPad,
    SearchBar, TagInput, fuzzy_match,
};

use crate::App;
use crate::doc::{DocPage, Example, demos, readout, stack, stage_w};

const SAMPLE: &str = "let total = items.iter().map(|i| i.price).sum();\nlet tax = total * rate;\nprintln!(\"{total} + {tax}\");";
const CITIES: [&str; 8] = [
    "Amsterdam",
    "Berlin",
    "Copenhagen",
    "Dublin",
    "Lisbon",
    "Madrid",
    "Oslo",
    "Vienna",
];

/// What the typing pages keep.
pub struct EntryState {
    pub tags: Vec<String>,
    pub tag_draft: String,
    pub quantity: NumberModel,
    pub width: NumberModel,
    pub currency: Currency,
    pub amount: String,
    pub otp: InputOtpModel,
    pub otp_done: String,
    pub pin_model: InputOtpModel,
    pub pin: String,
    pub title: String,
    pub title_edit: InlineEditModel,
    pub query: String,
    pub case: bool,
    pub current: usize,
    pub find: FindBarModel,
    pub find_note: String,
    pub status: Vec<String>,
    pub priority: Vec<String>,
    pub owner: Vec<String>,
}

impl Default for EntryState {
    fn default() -> EntryState {
        EntryState {
            tags: vec!["design".into(), "rust".into()],
            tag_draft: String::new(),
            quantity: NumberModel::new(2.0),
            width: NumberModel::new(240.0),
            currency: Currency::Eur,
            amount: "1250.00".into(),
            otp: InputOtpModel::new(6),
            otp_done: String::new(),
            pin_model: InputOtpModel::new(4).with_value("2580"),
            pin: String::new(),
            title: "Quarterly plan".into(),
            title_edit: InlineEditModel::new(),
            query: String::new(),
            case: false,
            current: 0,
            find: FindBarModel::with_query("total"),
            find_note: String::new(),
            status: vec!["Open".into()],
            priority: Vec::new(),
            owner: Vec::new(),
        }
    }
}

fn es(s: &mut App) -> &mut EntryState {
    &mut s.forms_data.forms.entry
}

pub fn tag_input(s: &App, cx: &Cx) -> El<App> {
    let st = &s.forms_data.forms.entry;
    DocPage::of("tag-input")
        .example(
            Example::new(
                "tag-input-basic",
                "Basic",
                stack(
                    cx,
                    [
                        TagInput::new("tag-input-topics", "Topics", st.tags.clone(), st.tag_draft.as_str())
                            .placeholder("Add a topic…")
                            .on_draft(|s: &mut App, _, d| es(s).tag_draft = d)
                            .on_add(|s: &mut App, _, tag| {
                                let st = es(s);
                                if !st.tags.contains(&tag) {
                                    st.tags.push(tag);
                                }
                                st.tag_draft.clear();
                            })
                            .on_remove(|s: &mut App, _, i| {
                                let st = es(s);
                                if i < st.tags.len() {
                                    st.tags.remove(i);
                                }
                            })
                            .build(cx)
                            .w(stage_w(cx, 420.0)),
                        readout(
                            cx,
                            "tag-input-readout",
                            format!("{} topics: {}", st.tags.len(), st.tags.join(", ")),
                        ),
                    ],
                ),
            )
            .description("Enter or a comma turns the draft into a tag; Backspace in an empty draft removes the last one.")
            .code(
                r#"TagInput::new("topics", "Topics", s.tags.clone(), s.draft.as_str())
    .placeholder("Add a topic…")
    .on_draft(|s: &mut App, _, d| s.draft = d)
    .on_add(|s: &mut App, _, tag| { s.tags.push(tag); s.draft.clear(); })
    .on_remove(|s: &mut App, _, i| { s.tags.remove(i); })
    .build(cx)"#,
            )
            .note("The app decides what a tag may be: here a repeat is dropped."),
        )
        .example(
            Example::new(
                "tag-input-disabled",
                "Disabled",
                TagInput::new("tag-input-off", "Topics", ["archived"], "")
                    .disabled(true)
                    .build(cx)
                    .w(stage_w(cx, 420.0)),
            )
            .code(r#"TagInput::new("topics", "Topics", ["archived"], "").disabled(true).build(cx)"#),
        )
        .build(s, cx)
}

pub fn number_input(s: &App, cx: &Cx) -> El<App> {
    let st = &s.forms_data.forms.entry;
    DocPage::of("number-input")
        .example(
            Example::new(
                "number-input-basic",
                "Steppers",
                stack(
                    cx,
                    [
                        NumberInput::new("number-input-qty", "Quantity")
                            .steppers("Fewer", "More")
                            .range(0.0, 10.0)
                            .step(0.5)
                            .decimals(1)
                            .bind(&st.quantity, |s: &mut App| &mut es(s).quantity)
                            .build(cx)
                            .w(200.0),
                        readout(
                            cx,
                            "number-input-readout",
                            format!("Quantity {:.1}", st.quantity.value()),
                        ),
                    ],
                ),
            )
            .description("Type and press Enter, use the arrow keys, or the buttons; the value stays inside the range and on the step.")
            .code(
                r#"NumberInput::new("qty", "Quantity")
    .steppers("Fewer", "More")
    .range(0.0, 10.0)
    .step(0.5)
    .decimals(1)
    .bind(&s.qty, |s: &mut App| &mut s.qty)
    .build(cx)"#,
            )
            .note("Escape puts back the value from before the typing."),
        )
        .example(
            Example::new(
                "number-input-scrub",
                "Scrub label and unit",
                NumberInput::new("number-input-width", "Width")
                    .scrub("W")
                    .unit("px")
                    .range(0.0, 1200.0)
                    .step(1.0)
                    .bind(&st.width, |s: &mut App| &mut es(s).width)
                    .build(cx)
                    .w(200.0),
            )
            .description("Drag the label sideways to change the value, as in a design tool.")
            .note("The handle is the shell's lead cell: flush with the edge and clipped to the frame's corners.")
            .code(
                r#"NumberInput::new("width", "Width")
    .scrub("W")
    .unit("px")
    .range(0.0, 1200.0)
    .bind(&s.width, |s: &mut App| &mut s.width)
    .build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "number-input-states",
                "Sizes and states",
                demos(cx).children([
                    NumberInput::new("number-input-small", "Small")
                        .size(InputSize::Small)
                        .value(4.0)
                        .steppers("Less", "More")
                        .build(cx)
                        .w(160.0),
                    NumberInput::new("number-input-invalid", "Invalid")
                        .value(42.0)
                        .invalid(true)
                        .build(cx)
                        .w(160.0),
                    NumberInput::new("number-input-disabled", "Disabled")
                        .value(7.0)
                        .disabled(true)
                        .build(cx)
                        .w(160.0),
                ]),
            )
            .code(
                r#"NumberInput::new("k", "Small").size(InputSize::Small).value(4.0).build(cx);
NumberInput::new("k", "Invalid").value(42.0).invalid(true).build(cx)"#,
            ),
        )
        .build(s, cx)
}

pub fn currency_input(s: &App, cx: &Cx) -> El<App> {
    let st = &s.forms_data.forms.entry;
    DocPage::of("currency-input")
        .example(
            Example::new(
                "currency-input-basic",
                "Amount, currency and quick amounts",
                stack(
                    cx,
                    [
                        CurrencyInput::new("currency-input-amount", "Invoice amount", st.currency, st.amount.as_str())
                            .on_change_draft(|s: &mut App, _, v| es(s).amount = v)
                            .on_cycle_currency(|s: &mut App, _| {
                                let st = es(s);
                                st.currency = st.currency.next();
                            })
                            .on_preset(|s: &mut App, _, amount| es(s).amount = format!("{amount:.2}"))
                            .build(cx)
                            .w(stage_w(cx, 420.0)),
                        readout(
                            cx,
                            "currency-input-readout",
                            format!(
                                "{} {}",
                                st.currency.code(),
                                st.amount.parse::<f64>().map_or("not a number".to_string(), |v| {
                                    weft_kit::format_currency(st.currency, v)
                                })
                            ),
                        ),
                    ],
                ),
            )
            .description("The currency button cycles USD, EUR, GBP and JPY; the chips fill in a round amount.")
            .code(
                r#"CurrencyInput::new("amount", "Invoice amount", s.currency, s.amount.as_str())
    .on_change_draft(|s: &mut App, _, v| s.amount = v)
    .on_cycle_currency(|s: &mut App, _| s.currency = s.currency.next())
    .on_preset(|s: &mut App, _, v| s.amount = format!("{v:.2}"))
    .build(cx)"#,
            )
            .note("format_currency writes an amount the way its currency is written: €1,250.00, ¥1,250."),
        )
        .build(s, cx)
}

pub fn otp_input(s: &App, cx: &Cx) -> El<App> {
    let st = &s.forms_data.forms.entry;
    DocPage::of("otp-input")
        .example(
            Example::new(
                "otp-input-basic",
                "Verification code",
                stack(
                    cx,
                    [
                        InputOtp::new("otp-input-code", "Verification code", &st.otp, |s: &mut App| &mut es(s).otp)
                            .group_size(Some(3))
                            .on_complete(|s: &mut App, _, code| es(s).otp_done = code)
                            .build(cx),
                        readout(
                            cx,
                            "otp-input-readout",
                            if st.otp_done.is_empty() {
                                "Type or paste the 6 digits".to_string()
                            } else {
                                format!("Verified {}", st.otp_done)
                            },
                        ),
                    ],
                ),
            )
            .description("One cell per digit: typing moves on, Backspace goes back, a paste fills them all.")
            .code(
                r#"InputOtp::new("code", "Verification code", &s.otp, |s: &mut App| &mut s.otp)
    .group_size(Some(3))
    .on_complete(|s: &mut App, _, code| verify(s, code))
    .build(cx)"#,
            )
            .note("InputOtpModel::new(6) takes digits only; .alphanumeric() takes letters too.")
            .note("Each group of cells is one bordered field, a rule between its cells; the line deepens under the pointer. Only the foot of the active cell turns the accent colour: a thicker line over the border's, round its corner at an end."),
        )
        .example(
            Example::new(
                "otp-input-masked",
                "Masked",
                InputOtp::new("otp-input-pin", "PIN", &st.pin_model, |s: &mut App| &mut es(s).pin_model)
                    .masked(true)
                    .build(cx),
            )
            .code(r#"InputOtp::new("pin", "PIN", &s.pin, |s: &mut App| &mut s.pin).masked(true).build(cx)"#),
        )
        .build(s, cx)
}

pub fn pin_pad(s: &App, cx: &Cx) -> El<App> {
    let st = &s.forms_data.forms.entry;
    DocPage::of("pin-pad")
        .example(
            Example::new(
                "pin-pad-basic",
                "Keypad",
                stack(
                    cx,
                    [
                        PinPad::new("pin-pad-keys", 4, st.pin.as_str())
                            .on_digit(|s: &mut App, _, d| {
                                let st = es(s);
                                if st.pin.chars().count() < 4 {
                                    st.pin.push(d);
                                }
                            })
                            .on_backspace(|s: &mut App, _| {
                                es(s).pin.pop();
                            })
                            .on_clear(|s: &mut App, _| es(s).pin.clear())
                            .build(cx)
                            .w(280.0),
                        readout(
                            cx,
                            "pin-pad-readout",
                            format!("{} of 4 digits", st.pin.chars().count()),
                        ),
                    ],
                ),
            )
            .description("A 3 × 4 keypad over masked dots, for a kiosk or a lock screen.")
            .code(
                r#"PinPad::new("pin", 4, s.pin.as_str())
    .on_digit(|s: &mut App, _, d| if s.pin.len() < 4 { s.pin.push(d) })
    .on_backspace(|s: &mut App, _| { s.pin.pop(); })
    .on_clear(|s: &mut App, _| s.pin.clear())
    .build(cx)"#,
            )
            .note("The length is kept between 4 and 8.")
            .note("The keys are cells of a three-column grid, so every key, C and Backspace included, is the same width."),
        )
        .build(s, cx)
}

pub fn inline_edit(s: &App, cx: &Cx) -> El<App> {
    let st = &s.forms_data.forms.entry;
    DocPage::of("inline-edit")
        .example(
            Example::new(
                "inline-edit-basic",
                "Text that turns into a field",
                stack(
                    cx,
                    [
                        InlineEdit::new(
                            "inline-edit-title",
                            "Document title",
                            st.title.as_str(),
                            &st.title_edit,
                            |s: &mut App| &mut es(s).title_edit,
                        )
                        .font_size(cx.theme().text.lg.size)
                        .on_commit(|s: &mut App, _, next| es(s).title = next)
                        .build(cx),
                        readout(cx, "inline-edit-readout", format!("Title: {}", st.title)),
                    ],
                ),
            )
            .description("Press the text to edit it; Enter or leaving keeps the change and Escape drops it.")
            .code(
                r#"InlineEdit::new("title", "Document title", s.title.as_str(), &s.edit, |s: &mut App| &mut s.edit)
    .font_size(cx.theme().text.lg.size)
    .on_commit(|s: &mut App, _, next| s.title = next)
    .build(cx)"#,
            )
            .note("An empty value is refused unless allow_empty(true)."),
        )
        .example(
            Example::new(
                "inline-edit-disabled",
                "Disabled",
                InlineEdit::new(
                    "inline-edit-off",
                    "Owner",
                    "Ada Lovelace",
                    &st.title_edit,
                    |s: &mut App| &mut es(s).title_edit,
                )
                .disabled(true)
                .build(cx),
            )
            .code(r#"InlineEdit::new("owner", "Owner", owner, &s.edit, get).disabled(true).build(cx)"#),
        )
        .build(s, cx)
}

pub fn search_bar(s: &App, cx: &Cx) -> El<App> {
    let st = &s.forms_data.forms.entry;
    let hits: Vec<&str> = CITIES
        .into_iter()
        .filter(|c| st.query.is_empty() || fuzzy_match(&st.query, c, st.case).is_some())
        .collect();
    let total = hits.len();
    let current = if total == 0 {
        0
    } else {
        st.current.min(total - 1) + 1
    };
    DocPage::of("search-bar")
        .example(
            Example::new(
                "search-bar-basic",
                "Search with matches",
                stack(
                    cx,
                    [
                        SearchBar::new("search-bar-cities", "Search cities", st.query.as_str())
                            .placeholder("Search cities…")
                            .shortcut(["⌘", "K"])
                            .case_sensitive(st.case)
                            .matches(current, total)
                            .on_change(|s: &mut App, _, q| {
                                let st = es(s);
                                st.query = q;
                                st.current = 0;
                            })
                            .on_toggle_case(|s: &mut App, _| {
                                let st = es(s);
                                st.case = !st.case;
                            })
                            .on_prev(|s: &mut App, _| {
                                let st = es(s);
                                st.current = st.current.saturating_sub(1);
                            })
                            .on_next(|s: &mut App, _| es(s).current += 1)
                            .on_clear(|s: &mut App, _| es(s).query.clear())
                            .build(cx)
                            .w(stage_w(cx, 420.0)),
                        readout(
                            cx,
                            "search-bar-readout",
                            if hits.is_empty() {
                                "No city matches".to_string()
                            } else {
                                hits.join(" · ")
                            },
                        ),
                    ],
                ),
            )
            .description("A search field with a shortcut hint, a case toggle, the match count and previous and next.")
            .code(
                r#"SearchBar::new("cities", "Search cities", s.query.as_str())
    .shortcut(["⌘", "K"])
    .case_sensitive(s.case)
    .matches(current, total)
    .on_change(|s: &mut App, _, q| s.query = q)
    .on_toggle_case(|s: &mut App, _| s.case = !s.case)
    .on_prev(|s: &mut App, _| s.prev())
    .on_next(|s: &mut App, _| s.next())
    .on_clear(|s: &mut App, _| s.query.clear())
    .build(cx)"#,
            )
            .note("fuzzy_match is the matcher the sidebar of this gallery uses.")
            .note("Typing shows no outline: the line deepens and the caret shows the place. Tab in to see the keyboard ring."),
        )
        .example(
            Example::new(
                "search-bar-plain",
                "Plain",
                SearchBar::new("search-bar-plain-field", "Search", "")
                    .placeholder("Search…")
                    .build(cx)
                    .w(stage_w(cx, 320.0)),
            )
            .description("Without handlers for the extras, only the field and its clear button show.")
            .code(r#"SearchBar::new("q", "Search", s.query.as_str()).placeholder("Search…").build(cx)"#),
        )
        .build(s, cx)
}

pub fn find_bar(s: &App, cx: &Cx) -> El<App> {
    let st = &s.forms_data.forms.entry;
    let total = st.find.count_in(SAMPLE);
    DocPage::of("find-bar")
        .example(
            Example::new(
                "find-bar-basic",
                "Find and replace",
                stack(
                    cx,
                    [
                        FindBar::new("find-bar-editor", &st.find)
                            .total_matches(total)
                            .bind(|s: &mut App| &mut es(s).find)
                            .on_replace(|s: &mut App, _| {
                                let st = es(s);
                                st.find_note = format!("Replaced one with '{}'", st.find.replacement);
                            })
                            .on_replace_all(|s: &mut App, _| {
                                let st = es(s);
                                st.find_note = format!("Replaced all with '{}'", st.find.replacement);
                            })
                            .on_close(|s: &mut App, _| es(s).find_note = "Closed".into())
                            .build(cx),
                        CodeBlock::new("find-bar-code", "rust", SAMPLE).build(cx),
                        readout(
                            cx,
                            "find-bar-readout",
                            if st.find_note.is_empty() {
                                format!("{total} matches of '{}'", st.find.query)
                            } else {
                                st.find_note.clone()
                            },
                        ),
                    ],
                ),
            )
            .description("An editor's find bar: case, whole word and pattern toggles, and a replace row that folds open.")
            .code(
                r#"FindBar::new("find", &s.find)
    .total_matches(s.find.count_in(&document))
    .bind(|s: &mut App| &mut s.find)
    .on_replace(|s: &mut App, _| replace_one(s))
    .on_replace_all(|s: &mut App, _| replace_all(s))
    .on_close(|s: &mut App, _| s.finding = false)
    .build(cx)"#,
            )
            .note("FindBarModel::count_in counts the matches of the query in a text with the model's toggles."),
        )
        .build(s, cx)
}

fn cycle(current: &mut Vec<String>, values: &[&str]) {
    let next = match current.as_slice() {
        [] => vec![values[0].to_string()],
        [one] => match values.iter().position(|v| v == one) {
            Some(i) if i + 1 < values.len() => vec![values[i + 1].to_string()],
            _ => Vec::new(),
        },
        _ => Vec::new(),
    };
    *current = next;
}

pub fn filter_bar(s: &App, cx: &Cx) -> El<App> {
    let st = &s.forms_data.forms.entry;
    let active = [&st.status, &st.priority, &st.owner]
        .iter()
        .filter(|v| !v.is_empty())
        .count();
    DocPage::of("filter-bar")
        .example(
            Example::new(
                "filter-bar-basic",
                "Facets",
                stack(
                    cx,
                    [
                        FilterBar::new(
                            "filter-bar-issues",
                            [
                                FilterFacet::new("status", "Status", st.status.clone())
                                    .icon(Builtin::CircleDot),
                                FilterFacet::new("priority", "Priority", st.priority.clone())
                                    .icon(Builtin::Zap),
                                FilterFacet::new("owner", "Owner", st.owner.clone())
                                    .icon(Builtin::User),
                            ],
                        )
                        .on_toggle(|s: &mut App, _, id| {
                            let st = es(s);
                            match id.as_str() {
                                "status" => cycle(&mut st.status, &["Open", "In review", "Done"]),
                                "priority" => cycle(&mut st.priority, &["High", "Low"]),
                                _ => cycle(&mut st.owner, &["Me", "Ada"]),
                            }
                        })
                        .on_reset(|s: &mut App, _| {
                            let st = es(s);
                            st.status.clear();
                            st.priority.clear();
                            st.owner.clear();
                        })
                        .build(cx),
                        readout(cx, "filter-bar-readout", format!("{active} filters on")),
                    ],
                ),
            )
            .description("A pill per facet showing its values; Reset shows while any is on.")
            .code(
                r#"FilterBar::new("issues", [
    FilterFacet::new("status", "Status", s.status.clone()).icon(Builtin::CircleDot),
    FilterFacet::new("priority", "Priority", s.priority.clone()).icon(Builtin::Zap),
])
.on_toggle(|s: &mut App, _, id| s.open_facet(id))
.on_reset(|s: &mut App, _| s.clear_filters())
.build(cx)"#,
            )
            .note("A press reports the facet's id; the app opens a menu or, as here, cycles its values."),
        )
        .build(s, cx)
}
