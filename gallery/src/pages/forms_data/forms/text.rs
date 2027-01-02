//! Text fields and the parts a form is made of: Input, Textarea, InputShell, Field, Fieldset,
//! Form, FormErrorSummary and SubmitButton.

use weft::{Builtin, Cx, El, Role, row, text_field};
use weft_kit::{
    Button, ButtonVariant, Field, Fieldset, Form, FormDensity, FormErrorItem, FormErrorSummary,
    FormField, FormModel, InputShell, InputSize, SubmitButton, Switch, TextInput, Textarea,
};

use crate::App;
use crate::doc::{DocPage, Example, demos, readout, stack, stage_w};

/// What the text and form pages keep.
#[derive(Default)]
pub struct TextState {
    pub name: String,
    pub website: String,
    pub password: String,
    pub revealed: bool,
    pub token_copied: bool,
    pub query: String,
    pub bio: String,
    pub notes: String,
    pub shell_text: String,
    pub handle: String,
    pub city: String,
    pub street: String,
    pub sync: bool,
    pub form: FormModel,
    pub form_name: String,
    pub form_email: String,
    pub form_sent: u32,
    pub summary_focus: String,
    pub save: FormModel,
}

const WIDE: f32 = 360.0;

fn ts(s: &mut App) -> &mut TextState {
    &mut s.forms_data.forms.text
}

pub fn input(s: &App, cx: &Cx) -> El<App> {
    let st = &s.forms_data.forms.text;
    let size = |key: &str, label: &str, size: InputSize| {
        TextInput::new(key, label, "")
            .placeholder(label)
            .size(size)
            .build(cx)
            .w(220.0)
    };
    DocPage::of("input")
        .example(
            Example::new(
                "input-basic",
                "Basic",
                stack(
                    cx,
                    [
                        TextInput::new("input-name", "Name", st.name.as_str())
                            .placeholder("Ada Lovelace")
                            .on_change(|s: &mut App, _, v| ts(s).name = v)
                            .build(cx)
                            .w(stage_w(cx, WIDE)),
                        readout(
                            cx,
                            "input-name-readout",
                            if st.name.is_empty() {
                                "Nothing typed yet".to_string()
                            } else {
                                format!("Hello, {}", st.name)
                            },
                        ),
                    ],
                ),
            )
            .description("A single line of text the app owns: it gets every change and passes the value back.")
            .code(
                r#"TextInput::new("name", "Name", s.name.as_str())
    .placeholder("Ada Lovelace")
    .on_change(|s: &mut App, _, v| s.name = v)
    .build(cx)"#,
            )
            .note("The label names the field for assistive tools; show it on screen with a Field."),
        )
        .example(
            Example::new(
                "input-sizes",
                "Sizes",
                demos(cx).children([
                    size("input-small", "Small", InputSize::Small),
                    size("input-medium", "Medium", InputSize::Medium),
                    size("input-large", "Large", InputSize::Large),
                ]),
            )
            .description("32, 36 and 40 px tall, the heights of the buttons beside them.")
            .code(r#"TextInput::new("q", "Small", "").size(InputSize::Small).build(cx)"#),
        )
        .example(
            Example::new(
                "input-adornments",
                "Icons, prefix and suffix",
                stack(
                    cx,
                    [
                        TextInput::new("input-search", "Search", st.query.as_str())
                            .placeholder("Search the docs")
                            .leading_icon(Builtin::Search)
                            .clearable(true)
                            .on_change(|s: &mut App, _, v| ts(s).query = v)
                            .build(cx)
                            .w(stage_w(cx, WIDE)),
                        TextInput::new("input-site", "Website", st.website.as_str())
                            .placeholder("example")
                            .prefix("https://")
                            .suffix(".com")
                            .on_change(|s: &mut App, _, v| ts(s).website = v)
                            .build(cx)
                            .w(stage_w(cx, WIDE)),
                        TextInput::new("input-mail", "Email", "")
                            .placeholder("you@example.com")
                            .trailing_icon(Builtin::Mail)
                            .build(cx)
                            .w(stage_w(cx, WIDE)),
                    ],
                ),
            )
            .description("A picture or muted words before and after what is typed; a clear button once there is text.")
            .code(
                r#"TextInput::new("search", "Search", s.query.as_str())
    .leading_icon(Builtin::Search)
    .clearable(true)
    .on_change(|s: &mut App, _, v| s.query = v)
    .build(cx);
TextInput::new("site", "Website", s.site.as_str())
    .prefix("https://")
    .suffix(".com")
    .build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "input-password",
                "Password and copy",
                stack(
                    cx,
                    [
                        TextInput::new("input-password-field", "Password", st.password.as_str())
                            .placeholder("At least 8 characters")
                            .password(true)
                            .revealed(st.revealed)
                            .on_change(|s: &mut App, _, v| ts(s).password = v)
                            .on_toggle_reveal(|s: &mut App, _| {
                                let st = ts(s);
                                st.revealed = !st.revealed;
                            })
                            .build(cx)
                            .w(stage_w(cx, WIDE)),
                        TextInput::new("input-token", "API token", "sk-live-4f9a2c71")
                            .read_only(true)
                            .copyable(true)
                            .copied(st.token_copied)
                            .on_copy(|s: &mut App, _| ts(s).token_copied = true)
                            .build(cx)
                            .w(stage_w(cx, WIDE)),
                    ],
                ),
            )
            .description("A password input is an Input that hides what is typed, with a button to show it.")
            .code(
                r#"TextInput::new("password", "Password", s.password.as_str())
    .password(true)
    .revealed(s.revealed)
    .on_toggle_reveal(|s: &mut App, _| s.revealed = !s.revealed)
    .build(cx);
TextInput::new("token", "API token", token)
    .read_only(true)
    .copyable(true)
    .copied(s.copied)
    .on_copy(|s: &mut App, _| s.copied = true)
    .build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "input-states",
                "States",
                demos(cx).children([
                    TextInput::new("input-read-only", "Read only", "Read only")
                        .read_only(true)
                        .build(cx)
                        .w(220.0),
                    TextInput::new("input-invalid", "Invalid", "not an email")
                        .invalid(true)
                        .build(cx)
                        .w(220.0),
                    TextInput::new("input-disabled", "Disabled", "Disabled")
                        .disabled(true)
                        .build(cx)
                        .w(220.0),
                ]),
            )
            .code(
                r#"TextInput::new("k", "Read only", v).read_only(true).build(cx);
TextInput::new("k", "Invalid", v).invalid(true).build(cx);
TextInput::new("k", "Disabled", v).disabled(true).build(cx)"#,
            )
            .note("Read only is sunken and can still be selected and copied; disabled is dimmed and takes no focus."),
        )
        .build(s, cx)
}

pub fn textarea(s: &App, cx: &Cx) -> El<App> {
    let st = &s.forms_data.forms.text;
    DocPage::of("textarea")
        .example(
            Example::new(
                "textarea-basic",
                "Basic",
                Textarea::new("textarea-notes", "Notes", st.notes.as_str())
                    .placeholder("Write a few lines…")
                    .on_change(|s: &mut App, _, v| ts(s).notes = v)
                    .build(cx),
            )
            .description("Several lines of text; Enter starts a new line.")
            .code(
                r#"Textarea::new("notes", "Notes", s.notes.as_str())
    .placeholder("Write a few lines…")
    .on_change(|s: &mut App, _, v| s.notes = v)
    .build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "textarea-count",
                "Character count",
                Textarea::new("textarea-bio", "Bio", st.bio.as_str())
                    .placeholder("Tell people about yourself")
                    .max_chars(160)
                    .min_height(120.0)
                    .on_change(|s: &mut App, _, v| ts(s).bio = v)
                    .build(cx),
            )
            .description("A limit shows a live count under the field.")
            .code(
                r#"Textarea::new("bio", "Bio", s.bio.as_str())
    .max_chars(160)
    .min_height(120.0)
    .on_change(|s: &mut App, _, v| s.bio = v)
    .build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "textarea-states",
                "States",
                stack(
                    cx,
                    [
                        Textarea::new("textarea-invalid", "Invalid", "Too short.")
                            .invalid(true)
                            .build(cx),
                        Textarea::new("textarea-disabled", "Disabled", "Nothing to change here.")
                            .disabled(true)
                            .build(cx),
                    ],
                ),
            )
            .code(
                r#"Textarea::new("k", "Invalid", v).invalid(true).build(cx);
Textarea::new("k", "Disabled", v).disabled(true).build(cx)"#,
            ),
        )
        .build(s, cx)
}

pub fn input_shell(s: &App, cx: &Cx) -> El<App> {
    let st = &s.forms_data.forms.text;
    let focused = cx.is_focused("shell-custom:field");
    let custom = InputShell::new()
        .key("shell-custom")
        .leading_icon(Builtin::Link)
        .focused(focused)
        .child(
            text_field("shell-custom:field")
                .label("Short link")
                .value(&st.shell_text)
                .placeholder("weft.dev/")
                .focus_ring(weft::Color::TRANSPARENT)
                .grow(1.0)
                .on_change(|s: &mut App, _, v: &str| ts(s).shell_text = v.to_string()),
        )
        .trailing(
            Button::new("shell-custom:go", "Shorten")
                .variant(ButtonVariant::Secondary)
                .size(InputSize::Medium.action())
                .build(cx),
        )
        .build(cx)
        .w(stage_w(cx, WIDE));
    let frame = |key: &str, words: &str, shell: InputShell<App>| {
        shell
            .key(key)
            .role(Role::Group)
            .label(words)
            .child(weft_kit::Text::new(words).build(cx))
            .build(cx)
            .w(220.0)
    };
    DocPage::of("input-shell")
        .example(
            Example::new("input-shell-custom", "A field of your own", custom)
                .description("The frame every kit field is drawn in. Put your own text field in it, and buttons after it.")
                .code(
                    r#"InputShell::new()
    .key("short-link")
    .leading_icon(Builtin::Link)
    .focused(cx.is_focused("short-link:field"))
    .child(
        text_field("short-link:field")
            .value(&s.text)
            .focus_ring(Color::TRANSPARENT)
            .grow(1.0)
            .on_change(|s: &mut App, _, v: &str| s.text = v.to_string()),
    )
    .trailing(Button::new("go", "Shorten").size(InputSize::Medium.action()).build(cx))
    .build(cx)"#,
                )
                .note("The shell draws the line, the fill and the slots; the keys and handlers stay with the field inside it.")
                .note("InputSize::action() is the button size that fits inside a shell of that size.")
                .note("The shell nests its buttons by Inset::of(): as far from the end as from the top and the bottom, and the frame's corners are their radius plus that gap."),
        )
        .example(
            Example::new(
                "input-shell-states",
                "States",
                demos(cx).children([
                    frame("shell-rest", "At rest", InputShell::new()),
                    frame("shell-focused", "Typing", InputShell::new().focused(true)),
                    frame("shell-invalid", "Invalid", InputShell::new().invalid(true)),
                    frame("shell-read-only", "Read only", InputShell::new().read_only(true)),
                    frame("shell-disabled", "Disabled", InputShell::new().disabled(true)),
                ]),
            )
            .description("Pressed into, or typed in, the line only deepens: the caret shows where the text goes. Reached with Tab, the line is a 2 px accent ring until typing starts. Invalid keeps the danger line.")
            .code(r#"InputShell::new().focused(true).child(Text::new("Typing").build(cx)).build(cx)"#)
            .note("Press Tab into the field above to see the ring; type, and it gives way to the caret."),
        )
        .example(
            Example::new(
                "input-shell-slots",
                "Slots and sizes",
                demos(cx).children([
                    frame(
                        "shell-small",
                        "Small",
                        InputShell::new().size(InputSize::Small).prefix("€"),
                    ),
                    frame(
                        "shell-lead",
                        "Lead cell",
                        InputShell::new().lead(
                            row()
                                .h_full()
                                .center()
                                .pad_xy(10.0, 0.0)
                                .fill(cx.theme().colors.sunken)
                                .child(weft_kit::Text::new("W").build(cx)),
                        ),
                    ),
                    frame(
                        "shell-medium",
                        "Medium",
                        InputShell::new().leading_icon(Builtin::Globe).suffix("ms"),
                    ),
                    frame(
                        "shell-large",
                        "Large",
                        InputShell::new().size(InputSize::Large).leading_icon(Builtin::Mail),
                    ),
                ]),
            )
            .note("Cells sit flush with the edges and are clipped to the frame's inner corners, so their corners follow the frame's.")
            .code(
                r#"InputShell::new().size(InputSize::Small).prefix("€");
InputShell::new().lead(handle); // a cell of your own: a scrub handle, a unit picker
InputShell::new().leading_icon(Builtin::Globe).suffix("ms");
InputShell::new().size(InputSize::Large).leading_icon(Builtin::Mail)"#,
            ),
        )
        .build(s, cx)
}

fn handle_error(handle: &str) -> Option<&'static str> {
    if handle.is_empty() {
        None
    } else if handle.chars().count() < 3 {
        Some("Use at least 3 characters.")
    } else if handle.contains(' ') {
        Some("No spaces in a handle.")
    } else {
        None
    }
}

pub fn field(s: &App, cx: &Cx) -> El<App> {
    let st = &s.forms_data.forms.text;
    let error = handle_error(&st.handle);
    DocPage::of("field")
        .example(
            Example::new(
                "field-basic",
                "Label, help and error",
                Field::new(
                    "field-handle",
                    "Handle",
                    TextInput::new("field-handle-input", "Handle", st.handle.as_str())
                        .placeholder("ada")
                        .prefix("@")
                        .invalid(error.is_some())
                        .on_change(|s: &mut App, _, v| ts(s).handle = v)
                        .build(cx),
                )
                .help("Shown next to everything you post.")
                .error(error)
                .required(true)
                .build(cx)
                .w(stage_w(cx, WIDE)),
            )
            .description("Type two letters to see the error take the help line's place.")
            .code(
                r#"Field::new(
    "handle",
    "Handle",
    TextInput::new("handle-input", "Handle", s.handle.as_str())
        .invalid(error.is_some())
        .on_change(|s: &mut App, _, v| s.handle = v)
        .build(cx),
)
.help("Shown next to everything you post.")
.error(error)
.required(true)
.build(cx)"#,
            )
            .note("The line under the control is its description for assistive tools, and the error marks it invalid."),
        )
        .example(
            Example::new(
                "field-controls",
                "Around any control",
                stack(
                    cx,
                    [
                        Field::new(
                            "field-about",
                            "About",
                            Textarea::new("field-about-area", "About", "").build(cx),
                        )
                        .help("Markdown is fine.")
                        .build(cx),
                        Field::new(
                            "field-sync",
                            "Sync",
                            Switch::new("field-sync-switch", "Keep this device in sync")
                                .on(st.sync)
                                .on_change(|s: &mut App, _, on| ts(s).sync = on)
                                .build(cx),
                        )
                        .build(cx),
                    ],
                ),
            )
            .code(
                r#"Field::new("sync", "Sync", Switch::new("sync-switch", "Keep this device in sync").build(cx))
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}

pub fn fieldset(s: &App, cx: &Cx) -> El<App> {
    let st = &s.forms_data.forms.text;
    let set = |key: &str, disabled: bool| {
        Fieldset::new(key, "Shipping address")
            .description("Where the parcel goes.")
            .columns(2)
            .disabled(disabled)
            .field(
                FormField::new(
                    format!("{key}-street:input"),
                    "Street",
                    TextInput::new(format!("{key}-street"), "Street", st.street.as_str())
                        .disabled(disabled)
                        .on_change(|s: &mut App, _, v| ts(s).street = v)
                        .build(cx),
                )
                .span(2),
            )
            .field(FormField::new(
                format!("{key}-city:input"),
                "City",
                TextInput::new(format!("{key}-city"), "City", st.city.as_str())
                    .disabled(disabled)
                    .on_change(|s: &mut App, _, v| ts(s).city = v)
                    .build(cx),
            ))
            .field(FormField::new(
                format!("{key}-zip:input"),
                "Postcode",
                TextInput::new(format!("{key}-zip"), "Postcode", "")
                    .disabled(disabled)
                    .build(cx),
            ))
            .build(cx)
    };
    DocPage::of("fieldset")
        .example(
            Example::new("fieldset-basic", "A titled section", set("fieldset-ship", false))
                .description("A legend and a description over fields laid out in columns.")
                .code(
                    r#"Fieldset::new("ship", "Shipping address")
    .description("Where the parcel goes.")
    .columns(2)
    .field(FormField::new("street:input", "Street", street).span(2))
    .field(FormField::new("city:input", "City", city))
    .field(FormField::new("zip:input", "Postcode", zip))
    .build(cx)"#,
                )
                .note("A Fieldset goes into a Form with Form::fieldset, and its fields are checked with the form's."),
        )
        .example(
            Example::new("fieldset-disabled", "Disabled", set("fieldset-off", true))
                .description("Disabling the set tells tools every field in it is unavailable.")
                .code(r#"Fieldset::new("ship", "Shipping address").disabled(true)"#),
        )
        .build(s, cx)
}

pub fn form(s: &App, cx: &Cx) -> El<App> {
    let st = &s.forms_data.forms.text;
    let name_input = TextInput::new("form-name", "Name", st.form_name.as_str())
        .invalid(st.form.error("form-name:input").is_some())
        .on_change(|s: &mut App, _, v| {
            let st = ts(s);
            st.form_name = v;
            st.form.clear_error("form-name:input");
        })
        .build(cx);
    let email_input = TextInput::new("form-email", "Email", st.form_email.as_str())
        .placeholder("you@example.com")
        .invalid(st.form.error("form-email:input").is_some())
        .on_change(|s: &mut App, _, v| {
            let st = ts(s);
            st.form_email = v;
            st.form.clear_error("form-email:input");
        })
        .build(cx);
    let form = Form::new("form-signup", "Sign up")
        .bind(&st.form, |s: &mut App| &mut ts(s).form)
        .columns(2)
        .density(FormDensity::Spacious)
        .field(
            FormField::new("form-name:input", "Name", name_input)
                .required(true)
                .validate(|s: &App| {
                    ts_ref(s)
                        .form_name
                        .trim()
                        .is_empty()
                        .then(|| "Enter your name.".to_string())
                }),
        )
        .field(
            FormField::new("form-email:input", "Email", email_input)
                .required(true)
                .help("We never share it.")
                .validate(|s: &App| {
                    (!ts_ref(s).form_email.contains('@'))
                        .then(|| "Enter an email address with an @.".to_string())
                }),
        )
        .on_submit(|s: &mut App, _| ts(s).form_sent += 1)
        .submit(SubmitButton::new("form-send", "Create account").pending_label("Creating…"));
    let status = if st.form.is_pending() {
        "Sending…".to_string()
    } else {
        format!("Sent {} times, {} passed", st.form.sends(), st.form_sent)
    };
    DocPage::of("form")
        .example(
            Example::new(
                "form-basic",
                "Checked on send",
                stack(
                    cx,
                    [
                        form.build(cx),
                        demos(cx).children([
                            readout(cx, "form-status", status),
                            Button::new("form-finish", "Finish sending")
                                .variant(ButtonVariant::Secondary)
                                .disabled(!st.form.is_pending())
                                .on_press(|s: &mut App, _| ts(s).form.settle())
                                .build(cx),
                        ]),
                    ],
                ),
            )
            .description("Send it empty: the errors go under the fields and into a summary, and the focus moves to the first.")
            .code(
                r#"Form::new("signup", "Sign up")
    .bind(&s.form, |s: &mut App| &mut s.form)
    .columns(2)
    .density(FormDensity::Spacious)
    .field(
        FormField::new("name:input", "Name", name_input)
            .required(true)
            .validate(|s: &App| s.name.trim().is_empty().then(|| "Enter your name.".into())),
    )
    .field(FormField::new("email:input", "Email", email_input).help("We never share it."))
    .on_submit(|s: &mut App, _| start_sending(s))
    .submit(SubmitButton::new("send", "Create account").pending_label("Creating…"))
    .build(cx)"#,
            )
            .note("When every check passes the model turns pending and on_submit runs; the app calls FormModel::settle (or fail) when the work is done.")
            .note("The id of a FormField is the key of the control that takes the focus: a TextInput's is <key>:input."),
        )
        .build(s, cx)
}

fn ts_ref(s: &App) -> &TextState {
    &s.forms_data.forms.text
}

pub fn form_error_summary(s: &App, cx: &Cx) -> El<App> {
    let st = &s.forms_data.forms.text;
    let items = vec![
        FormErrorItem::new("summary-email:input", "Enter an email address with an @.")
            .field_label("Email"),
        FormErrorItem::new("summary-password:input", "Use at least 8 characters.")
            .field_label("Password"),
    ];
    DocPage::of("form-error-summary")
        .example(
            Example::new(
                "form-error-summary-basic",
                "Errors that jump to their fields",
                stack(
                    cx,
                    [
                        FormErrorSummary::new("summary", items)
                            .on_focus(|s: &mut App, _, id| ts(s).summary_focus = id)
                            .build(cx),
                        TextInput::new("summary-email", "Email", "ada@")
                            .invalid(true)
                            .build(cx)
                            .w(stage_w(cx, WIDE)),
                        TextInput::new("summary-password", "Password", "short")
                            .password(true)
                            .invalid(true)
                            .build(cx)
                            .w(stage_w(cx, WIDE)),
                        readout(
                            cx,
                            "summary-readout",
                            if st.summary_focus.is_empty() {
                                "Press an error to jump to its field".to_string()
                            } else {
                                format!("Focused {}", st.summary_focus)
                            },
                        ),
                    ],
                ),
            )
            .description("An alert after a failed send; each line moves the focus to the field it is about.")
            .code(
                r#"FormErrorSummary::new("errors", vec![
    FormErrorItem::new("email:input", "Enter an email address with an @.").field_label("Email"),
    FormErrorItem::new("password:input", "Use at least 8 characters.").field_label("Password"),
])
.on_focus(|s: &mut App, _, id| s.last_jump = id)
.build(cx)"#,
            )
            .note("A Form builds one for itself; use it alone for errors a form of your own collects.")
            .note("With no items it has no height, so it can stay in place between sends."),
        )
        .example(
            Example::new(
                "form-error-summary-title",
                "A title of your own",
                FormErrorSummary::new(
                    "summary-one",
                    vec![FormErrorItem::new("summary-email:input", "This address is already registered.")],
                )
                .title("We could not create your account")
                .build(cx),
            )
            .code(r#"FormErrorSummary::new("errors", items).title("We could not create your account").build(cx)"#),
        )
        .build(s, cx)
}

pub fn submit_button(s: &App, cx: &Cx) -> El<App> {
    let st = &s.forms_data.forms.text;
    let pending = st.save.is_pending();
    DocPage::of("submit-button")
        .example(
            Example::new(
                "submit-button-basic",
                "Pending while it sends",
                stack(
                    cx,
                    [
                        demos(cx).children([
                            SubmitButton::new("submit-save", "Save changes")
                                .pending_label("Saving…")
                                .bind(&st.save, |s: &mut App| &mut ts(s).save)
                                .on_press(|s: &mut App, _| ts(s).save.begin())
                                .build(cx),
                            Button::new("submit-done", "Finish")
                                .variant(ButtonVariant::Secondary)
                                .disabled(!pending)
                                .on_press(|s: &mut App, _| ts(s).save.settle())
                                .build(cx),
                        ]),
                        readout(
                            cx,
                            "submit-readout",
                            if pending {
                                "Saving…".to_string()
                            } else {
                                match st.save.sends() {
                                    1 => "Saved once".to_string(),
                                    n => format!("Saved {n} times"),
                                }
                            },
                        ),
                    ],
                ),
            )
            .description("Press it: it shows a spinner and ignores presses until the app says the work is done.")
            .code(
                r#"SubmitButton::new("save", "Save changes")
    .pending_label("Saving…")
    .bind(&s.save, |s: &mut App| &mut s.save)
    .on_press(|s: &mut App, _| s.save.begin()) // FormModel::settle when the save is done
    .build(cx)"#,
            )
            .note("Inside a Form the button follows the form's model: Form::submit takes it and wires the send."),
        )
        .example(
            Example::new(
                "submit-button-variants",
                "Variants and states",
                demos(cx).children([
                    SubmitButton::new("submit-primary", "Send").icon(Builtin::Send).build(cx),
                    SubmitButton::new("submit-secondary", "Save draft")
                        .variant(ButtonVariant::Secondary)
                        .build(cx),
                    SubmitButton::new("submit-pending", "Send")
                        .pending(true)
                        .pending_label("Sending…")
                        .build(cx),
                    SubmitButton::new("submit-disabled", "Send").disabled(true).build(cx),
                ]),
            )
            .code(
                r#"SubmitButton::new("send", "Send").icon(Builtin::Send).build(cx);
SubmitButton::new("draft", "Save draft").variant(ButtonVariant::Secondary).build(cx);
SubmitButton::new("send", "Send").pending(true).pending_label("Sending…").build(cx)"#,
            ),
        )
        .build(s, cx)
}
