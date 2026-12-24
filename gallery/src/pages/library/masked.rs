//! The pages of the kit's `masked`: fields that shape what is typed: cards, phone numbers,
//! account numbers, tokens.

use weft::{Align, Builtin, Cx, El, col, row, wrap_row};
use weft_kit::{
    AddressField, AddressKind, AutoWidthInput, Button, ButtonVariant, CardField, CardLabels,
    CardModel, CardPart, ExpandingSearch, ExpandingSearchLabels, ExpandingSearchModel, Field,
    IBAN_LENGTHS, IbanField, InputMask, LimitLabels, LimitedTextArea, MaskedInput, MaskedModel,
    NumberModel, PhoneField, PhoneModel, ScrubNumber, Suggestion, Text, TextInk, TokenInput,
    TokenInputModel, Trigger, TypeSize, Unit, UnitInput, UnitModel, address_version, card_kinds,
    dial_codes, iban_ok,
};

use crate::App;
use crate::doc::{DocPage, Example, note, say, stack, stage_w, with_note};

/// The demo models of these pages.
pub struct State {
    date: MaskedModel,
    key: MaskedModel,
    card: CardModel,
    phone: PhoneModel,
    iban: MaskedModel,
    v4: MaskedModel,
    address: MaskedModel,
    size: UnitModel,
    opacity: UnitModel,
    x: NumberModel,
    y: NumberModel,
    turn: NumberModel,
    title: String,
    tag: String,
    search: ExpandingSearchModel,
    message: TokenInputModel,
    bio: String,
}

impl Default for State {
    fn default() -> Self {
        let mut message = TokenInputModel::new();
        message.set("Hello ", []);
        State {
            date: MaskedModel::default(),
            key: MaskedModel::default(),
            card: CardModel::new(),
            phone: PhoneModel::new("GB"),
            iban: MaskedModel::default(),
            v4: MaskedModel::default(),
            address: MaskedModel::default(),
            size: UnitModel::new(24.0, "px"),
            opacity: UnitModel::new(80.0, "percent"),
            x: NumberModel::new(128.0),
            y: NumberModel::new(64.0),
            turn: NumberModel::new(0.0),
            title: "Untitled".into(),
            tag: String::new(),
            search: ExpandingSearchModel::new(),
            message,
            bio: "Builds small tools for people who write.".into(),
        }
    }
}

fn state(s: &mut App) -> &mut State {
    &mut s.library.masked
}

/// The page of the entry `id`, or `None` for one that is not here.
pub fn page(id: &str, s: &App, cx: &Cx) -> Option<El<App>> {
    let m = &s.library.masked;
    let examples = match id {
        "masked-input" => masked(m, s, cx),
        "card-field" => card(m, s, cx),
        "phone-field" => phone(m, s, cx),
        "iban-field" => iban(m, s, cx),
        "address-field" => address(m, s, cx),
        "unit-input" => unit(m, s, cx),
        "scrub-number" => scrub(m, s, cx),
        "auto-width-input" => auto_width(m, s, cx),
        "expanding-search" => search(m, s, cx),
        "token-input" => token(m, s, cx),
        "limited-text-area" => limited(m, cx),
        _ => return None,
    };
    let mut doc = DocPage::of(id);
    for example in examples {
        doc = doc.example(example);
    }
    Some(doc.build(s, cx))
}

/// What the page of `id` puts over the window.
pub fn overlays(_id: &str, _s: &App, _cx: &Cx) -> Vec<El<App>> {
    Vec::new()
}

/// A column of fields no wider than a form.
fn form(cx: &Cx, width: f32) -> El<App> {
    col().w(stage_w(cx, width)).gap(cx.theme().spacing.s4)
}

fn submit(key: &str, words: &str, cx: &Cx, f: impl Fn(&mut App) + 'static) -> El<App> {
    row().child(
        Button::new(key.to_string(), words)
            .variant(ButtonVariant::Primary)
            .on_press(move |s, _| f(s))
            .build(cx),
    )
}

fn masked(m: &State, s: &App, cx: &Cx) -> Vec<Example> {
    let date = MaskedInput::new("masked-date", "Start date", InputMask::new("99/99/9999"))
        .template("DD/MM/YYYY")
        .error("Give the day, the month and the year in full.")
        .bind(&m.date, |s| &mut state(s).date)
        .build(cx);
    let key = MaskedInput::new(
        "masked-key",
        "Licence key",
        InputMask::new("****-****-****").uppercase(),
    )
    .leading_icon(Builtin::KeyRound)
    .bind(&m.key, |s| &mut state(s).key)
    .build(cx);
    let demo = form(cx, 320.0)
        .child(Field::new("masked-key-field", "Licence key", key).build(cx))
        .child(Field::new("masked-date-field", "Start date", date).build(cx))
        .child(submit("masked-book", "Book", cx, |s| {
            let date = &mut state(s).date;
            let whole = date.text().len() == 10;
            if date.require(whole) {
                let words = format!("Booked for {}", date.text());
                say(s, "masked-input", words);
            }
        }));
    vec![
        Example::new(
            "masked-patterns",
            "A pattern of your own",
            with_note(cx, demo, note(s, cx, "masked-input", "Nothing booked")),
        )
        .description(
            "The literals are written for you, the placeholder fills in, and a refused answer \
             shakes once and says why.",
        )
        .code(
            "MaskedInput::new(\"date\", \"Start date\", InputMask::new(\"99/99/9999\"))\n    \
             .template(\"DD/MM/YYYY\")\n    .error(\"Give the date in full.\")\n    \
             .bind(&s.date, |s| &mut s.date)\n    .build(cx)",
        )
        .note("9 takes a digit, a a letter, * either; what follows ? is optional."),
    ]
}

fn labels() -> CardLabels {
    CardLabels {
        group: "Card".into(),
        number: "Card number".into(),
        expiry: "Expiry".into(),
        code: "Security code".into(),
        expiry_template: "MM/YY".into(),
        bad_number: "That card number is not complete or has a wrong digit.".into(),
        bad_expiry: "The card has run out, or that is not a month.".into(),
        bad_code: "The security code is printed on the card.".into(),
    }
}

/// The mark of a demo kind: its name on a small plate.
fn mark(cx: &Cx, id: &str) -> Option<El<App>> {
    let (name, hue) = match id {
        "kind-3" => ("A3", 0),
        "kind-4" => ("A4", 1),
        "kind-5" => ("A5", 2),
        "kind-6" => ("A6", 3),
        _ => return None,
    };
    let t = cx.theme();
    let c = &t.colors;
    let fill = [c.accent, c.success, c.warning, c.danger][hue];
    Some(
        row()
            .size(28.0, 18.0)
            .center()
            .radius(t.radii.small / 2.0)
            .fill(fill.with_alpha(0.16))
            .role(weft::Role::Image)
            .label(format!("Card network {name}"))
            .child(
                Text::new(name)
                    .size(TypeSize::Xs)
                    .ink(TextInk::Muted)
                    .build(cx),
            ),
    )
}

fn card(m: &State, s: &App, cx: &Cx) -> Vec<Example> {
    let marks: Vec<(String, El<App>)> = card_kinds()
        .iter()
        .filter_map(|k| Some((k.id().to_string(), mark(cx, k.id())?)))
        .collect();
    let marks = std::cell::RefCell::new(marks);
    let field = CardField::new("card", labels())
        .today(2026, 12)
        .mark(move |id| {
            let mut marks = marks.borrow_mut();
            let at = marks.iter().position(|(k, _)| k == id)?;
            Some(marks.swap_remove(at).1)
        })
        .bind(&m.card, |s| &mut state(s).card)
        .on_submit(pay)
        .build(cx);
    let demo = form(cx, 380.0)
        .child(field)
        .child(submit("card-pay", "Pay", cx, |s| {
            pay(s, &mut weft::Act::default())
        }));
    vec![
        Example::new(
            "card-row",
            "One row",
            with_note(cx, demo, note(s, cx, "card-field", "Not paid")),
        )
        .description(
            "The first digits choose the grouping and the mark. A full part hands the focus on; \
             Backspace in an empty one hands it back.",
        )
        .code(
            "CardField::new(\"card\", labels)\n    .today(2026, 12)\n    \
             .mark(|id| my_mark(id))\n    .bind(&s.card, |s| &mut s.card)\n    .build(cx)\n\n\
             // On submit:\ns.card.submit(&card_kinds(), Some((2026, 12)))",
        )
        .note("The table of kinds has neutral ids; give your own with `.kinds(...)`."),
    ]
}

fn pay(s: &mut App, _: &mut weft::Act) {
    if state(s).card.submit(&card_kinds(), Some((2026, 12))) {
        let digits = state(s).card.digits();
        let last = digits.get(digits.len().saturating_sub(4)..).unwrap_or("");
        let words = format!("Paid with the card ending {last}");
        say(s, "card-field", words);
    } else if let Some(part) = state(s).card.refused() {
        let words = match part {
            CardPart::Number => "Refused: number",
            CardPart::Expiry => "Refused: expiry",
            CardPart::Code => "Refused: code",
        };
        say(s, "card-field", words);
    }
}

fn phone(m: &State, s: &App, cx: &Cx) -> Vec<Example> {
    let named = dial_codes().into_iter().map(|c| {
        let name = match c.id() {
            "US" => "United States",
            "CA" => "Canada",
            "GB" => "United Kingdom",
            "DE" => "Germany",
            "FR" => "France",
            "ES" => "Spain",
            "IT" => "Italy",
            "NL" => "Netherlands",
            "CH" => "Switzerland",
            "SE" => "Sweden",
            "NO" => "Norway",
            "PL" => "Poland",
            "BR" => "Brazil",
            "MX" => "Mexico",
            "AU" => "Australia",
            "SG" => "Singapore",
            "KR" => "South Korea",
            "CN" => "China",
            "IN" => "India",
            "JP" => "Japan",
            "VN" => "Vietnam",
            _ => return c,
        };
        c.name(name)
    });
    let field = PhoneField::new("phone", "Phone number", "Country")
        .countries(named)
        .error("That number is too short for this country.")
        .bind(&m.phone, |s| &mut state(s).phone)
        .build(cx);
    let demo = form(cx, 320.0)
        .child(Field::new("phone-field-row", "Phone number", field).build(cx))
        .child(submit("phone-call", "Save number", cx, |s| {
            let countries = dial_codes();
            if state(s).phone.submit(&countries) {
                let whole = state(s).phone.international(&countries);
                say(
                    s,
                    "phone-field",
                    format!("Saved {}", whole.unwrap_or_default()),
                );
            }
        }));
    vec![
        Example::new(
            "phone-countries",
            "Grouped by country",
            with_note(cx, demo, note(s, cx, "phone-field", "Nothing saved")),
        )
        .description("Paste a number that starts with + and its code chooses the country.")
        .code(
            "PhoneField::new(\"phone\", \"Phone number\", \"Country\")\n    \
             .countries(my_countries)\n    .bind(&s.phone, |s| &mut s.phone)\n    .build(cx)",
        ),
    ]
}

fn iban(m: &State, s: &App, cx: &Cx) -> Vec<Example> {
    let field = IbanField::new("iban", "Account number")
        .placeholder("GB00 BANK 0000 0000 0000 00")
        .error("That is not a whole account number: check the digits.")
        .bind(&m.iban, |s| &mut state(s).iban)
        .build(cx);
    let demo = form(cx, 360.0)
        .child(Field::new("iban-field-row", "Account number", field).build(cx))
        .child(submit("iban-send", "Add account", cx, |s| {
            let model = &mut state(s).iban;
            let good = iban_ok(model.text(), IBAN_LENGTHS);
            if model.require(good) {
                say(s, "iban-field", "Account added");
            }
        }));
    vec![
        Example::new(
            "iban-check",
            "Length and check digits",
            with_note(cx, demo, note(s, cx, "iban-field", "No account yet")),
        )
        .description(
            "The first two letters set the length; the count turns green when the whole \
             number passes its check.",
        )
        .code("IbanField::new(\"iban\", \"Account number\")\n    .bind(&s.iban, |s| &mut s.iban)\n    .build(cx)"),
    ]
}

fn address(m: &State, s: &App, cx: &Cx) -> Vec<Example> {
    let v4 = AddressField::new("address-v4", "Gateway")
        .kind(AddressKind::V4)
        .versions("v4", "v6")
        .placeholder("192.168.0.1")
        .bind(&m.v4, |s| &mut state(s).v4)
        .build(cx);
    let any = AddressField::new("address-any", "Allowed range")
        .prefix(true)
        .versions("v4", "v6")
        .placeholder("2001:db8::/32 or 10.0.0.0/8")
        .error("Give a whole address, with a prefix that fits it.")
        .bind(&m.address, |s| &mut state(s).address)
        .build(cx);
    let demo = form(cx, 320.0)
        .child(Field::new("address-v4-row", "Gateway", v4).build(cx))
        .child(Field::new("address-any-row", "Allowed range", any).build(cx))
        .child(submit("address-add", "Allow", cx, |s| {
            let model = &mut state(s).address;
            let good = address_version(model.text(), AddressKind::Any, true).is_some();
            if model.require(good) {
                let words = format!("Allowed {}", model.text());
                say(s, "address-field", words);
            }
        }));
    vec![
        Example::new(
            "address-kinds",
            "One version or either",
            with_note(cx, demo, note(s, cx, "address-field", "Nothing allowed")),
        )
        .description("Only the characters of an address are taken.")
        .code(
            "AddressField::new(\"range\", \"Allowed range\")\n    .prefix(true)\n    \
             .bind(&s.range, |s| &mut s.range)\n    .build(cx)",
        ),
    ]
}

fn convert(v: f64, from: &str, to: &str) -> f64 {
    // 16 px to a rem; a percentage of a 320 px box.
    let px = match from {
        "rem" => v * 16.0,
        "percent" => v * 3.2,
        _ => v,
    };
    match to {
        "rem" => px / 16.0,
        "percent" => px / 3.2,
        _ => px,
    }
}

fn units() -> [Unit; 3] {
    [
        Unit::new("px", "px").range(0.0, 320.0),
        Unit::new("percent", "%").range(0.0, 100.0).decimals(1),
        Unit::new("rem", "rem")
            .range(0.0, 20.0)
            .decimals(2)
            .step(0.25),
    ]
}

fn unit(m: &State, s: &App, cx: &Cx) -> Vec<Example> {
    let size = UnitInput::new("unit-size", "Width", units())
        .switch_label("Unit")
        .convert(convert)
        .bind(&m.size, |s| &mut state(s).size)
        .on_change(|s, _, v, unit| say(s, "unit-input", format!("Width {v} {unit}")))
        .build(cx);
    let opacity = UnitInput::percent("unit-opacity", "Opacity")
        .bind(&m.opacity, |s| &mut state(s).opacity)
        .build(cx);
    let demo = form(cx, 220.0)
        .child(Field::new("unit-size-row", "Width", size).build(cx))
        .child(Field::new("unit-opacity-row", "Opacity", opacity).build(cx));
    vec![
        Example::new(
            "unit-switch",
            "Switch the unit, keep the size",
            with_note(cx, demo, note(s, cx, "unit-input", "Width 24 px")),
        )
        .description("The unit is a button; your conversion keeps the size the same.")
        .code(
            "UnitInput::new(\"width\", \"Width\", [Unit::new(\"px\", \"px\"), \
             Unit::new(\"rem\", \"rem\").decimals(2)])\n    .convert(|v, from, to| ...)\n    \
             .bind(&s.width, |s| &mut s.width)\n    .build(cx)\n\n\
             UnitInput::percent(\"opacity\", \"Opacity\")",
        ),
    ]
}

fn scrub(m: &State, s: &App, cx: &Cx) -> Vec<Example> {
    let demo = wrap_row()
        .w_full()
        .gap(cx.theme().spacing.s4)
        .child(
            ScrubNumber::new("scrub-x", "X")
                .range(0.0, 2000.0)
                .unit("px")
                .bind(&m.x, |s| &mut state(s).x)
                .on_change(|s, _, v| say(s, "scrub-number", format!("X is {v}")))
                .build(cx),
        )
        .child(
            ScrubNumber::new("scrub-y", "Y")
                .range(0.0, 2000.0)
                .unit("px")
                .bind(&m.y, |s| &mut state(s).y)
                .build(cx),
        )
        .child(
            ScrubNumber::new("scrub-turn", "Rotation")
                .range(-180.0, 180.0)
                .decimals(1)
                .unit("°")
                .bind(&m.turn, |s| &mut state(s).turn)
                .build(cx),
        );
    vec![
        Example::new(
            "scrub-inspector",
            "An inspector row",
            with_note(cx, demo, note(s, cx, "scrub-number", "X is 128")),
        )
        .description(
            "Drag a name sideways; hold Shift as you start for coarse steps, Alt for fine. \
             Click to type.",
        )
        .code(
            "ScrubNumber::new(\"x\", \"X\")\n    .range(0.0, 2000.0)\n    .unit(\"px\")\n    \
             .bind(&s.x, |s| &mut s.x)\n    .build(cx)",
        ),
    ]
}

fn auto_width(m: &State, s: &App, cx: &Cx) -> Vec<Example> {
    let title = AutoWidthInput::new("auto-title", "Document title", m.title.clone())
        .placeholder("Name this document")
        .on_change(|s, _, v| state(s).title = v)
        .on_submit(|s, _| {
            let words = format!("Renamed to {}", state(s).title);
            say(s, "auto-width-input", words);
        })
        .build(cx);
    let tag = AutoWidthInput::new("auto-tag", "Label", m.tag.clone())
        .placeholder("Add a label")
        .max_width(200.0)
        .on_change(|s, _, v| state(s).tag = v)
        .build(cx);
    let demo = wrap_row()
        .w_full()
        .align(Align::Center)
        .gap(cx.theme().spacing.s3)
        .child(title)
        .child(tag);
    vec![
        Example::new(
            "auto-width-fields",
            "As wide as the words",
            with_note(cx, demo, note(s, cx, "auto-width-input", "Not renamed")),
        )
        .description("Empty, it is as wide as its placeholder; past its limit it scrolls.")
        .code(
            "AutoWidthInput::new(\"title\", \"Document title\", &s.title)\n    \
             .placeholder(\"Name this document\")\n    .on_change(|s, _, v| s.title = v)\n    \
             .build(cx)",
        ),
    ]
}

fn search(m: &State, s: &App, cx: &Cx) -> Vec<Example> {
    let search = ExpandingSearch::new(
        "find",
        ExpandingSearchLabels {
            search: "Search files".into(),
            clear: "Clear search".into(),
            placeholder: "Search files".into(),
        },
    )
    .bind(&m.search, |s| &mut state(s).search)
    .on_change(|s, _, v| say(s, "expanding-search", format!("Searching for “{v}”")))
    .build(cx);
    // An eased width does not give way, so where there is no room the button wraps.
    let bar = wrap_row()
        .w_full()
        .max_w(420.0)
        .align(Align::Center)
        .gap(cx.theme().spacing.s2)
        .child(Text::new("Files").size(TypeSize::Md).build(cx).grow(1.0))
        .child(search)
        .child(Button::new("find-new", "New file").build(cx));
    vec![
        Example::new(
            "search-toolbar",
            "In a toolbar",
            with_note(cx, bar, note(s, cx, "expanding-search", "Not searching")),
        )
        .description("Escape empties it, then closes it. It stays open while it holds words.")
        .code("ExpandingSearch::new(\"find\", labels)\n    .bind(&s.search, |s| &mut s.search)\n    .build(cx)"),
    ]
}

fn choices(trigger: char) -> Vec<Suggestion> {
    let list: &[(&str, &str)] = if trigger == '{' {
        &[
            ("first_name", "Variable"),
            ("team", "Variable"),
            ("due_date", "Variable"),
        ]
    } else {
        &[
            ("Anna Brown", "Design"),
            ("Minh Tran", "Engineering"),
            ("Sam Okafor", "Support"),
        ]
    };
    list.iter()
        .map(|(name, detail)| {
            let choice = Suggestion::new(*name).detail(*detail);
            if trigger == '{' {
                choice.mark("variable", *name).text(format!("{{{name}}}"))
            } else {
                choice.mark("mention", name.to_lowercase())
            }
        })
        .collect()
}

fn token(m: &State, s: &App, cx: &Cx) -> Vec<Example> {
    let field = TokenInput::new(
        "subject",
        "Subject",
        "Suggestions",
        "No match",
        [Trigger::new('@'), Trigger::new('{')],
        choices,
    )
    .placeholder("Type @ for people, { for variables")
    .bind(&m.message, |s| &mut state(s).message)
    .build(cx);
    let preview = m.message.filled(|t| match t.payload.as_str() {
        "first_name" => "Linh".into(),
        "team" => "Atlas".into(),
        "due_date" => "Friday".into(),
        _ => m.message.text()[t.range.clone()].to_string(),
    });
    let demo = stack(
        cx,
        [
            form(cx, 420.0).child(Field::new("subject-row", "Subject", field).build(cx)),
            note(s, cx, "token-input", "Preview:"),
            Text::new(preview)
                .size(TypeSize::Sm)
                .ink(TextInk::Muted)
                .build(cx)
                .key("subject-preview"),
        ],
    );
    vec![
        Example::new("token-template", "Variables and mentions", demo)
            .description(
                "A token is one unit: the caret steps over it and Backspace takes it whole.",
            )
            .code(
                "TokenInput::new(\"subject\", \"Subject\", \"Suggestions\", \"No match\",\n    \
                 [Trigger::new('@'), Trigger::new('{')], choices)\n    \
                 .bind(&s.subject, |s| &mut s.subject)\n    .build(cx)\n\n\
                 s.subject.filled(|token| value_of(&token.payload))",
            ),
    ]
}

fn limited(m: &State, cx: &Cx) -> Vec<Example> {
    let area = LimitedTextArea::new(
        "bio",
        "About you",
        m.bio.clone(),
        80,
        LimitLabels {
            near: "{n} left".into(),
            over: "{n} too many".into(),
        },
    )
    .placeholder("A line about you")
    .on_change(|s, _, v| state(s).bio = v)
    .build(cx);
    let demo = form(cx, 360.0).child(area);
    vec![
        Example::new("limited-bio", "A count that warns", demo)
            .description("Quiet until it nears the limit; it never stops what you type.")
            .code(
                "LimitedTextArea::new(\"bio\", \"About you\", &s.bio, 80, labels)\n    \
                 .on_change(|s, _, v| s.bio = v)\n    .build(cx)",
            ),
    ]
}
