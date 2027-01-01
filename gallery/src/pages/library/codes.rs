//! The pages of the kit's `codes`: codes a camera reads: QR, Data Matrix, Aztec, PDF417 and the
//! linear barcodes.

use weft::{Align, Builtin, Color, ColorExt, Cx, El, col, icon, wrap_row};
use weft_kit::{
    Barcode, BarcodeKind, BarcodeLabel, Button, ButtonVariant, CodeError, DataMatrixShape, Ecc,
    FinderStyle, MatrixCode, MatrixKind, ModuleStyle, Pdf417, QrCode, Text, TextInk, TextInput,
    ToggleGroup, ToggleGroupItem, TypeSize,
};

use crate::App;
use crate::doc::{DocPage, Example, note, say};

/// The demo models of these pages.
pub struct State {
    link: String,
    level: Ecc,
    reveals: u32,
    part: String,
    number: String,
}

impl Default for State {
    fn default() -> Self {
        State {
            link: "https://example.org/tickets/4821".into(),
            level: Ecc::M,
            reveals: 0,
            part: "PART-00917".into(),
            number: "400638133393".into(),
        }
    }
}

/// The page of the entry `id`, or `None` for one that is not here.
pub fn page(id: &str, s: &App, cx: &Cx) -> Option<El<App>> {
    Some(match id {
        "qr-code" => qr_page(s, cx),
        "matrix-code" => matrix_page(s, cx),
        "barcode" => barcode_page(s, cx),
        "barcode-label" => label_page(s, cx),
        _ => return None,
    })
}

/// What the page of `id` puts over the window.
pub fn overlays(_id: &str, _s: &App, _cx: &Cx) -> Vec<El<App>> {
    Vec::new()
}

fn st(s: &mut App) -> &mut State {
    &mut s.library.codes
}

fn why(e: CodeError) -> String {
    match e {
        CodeError::TooLong => "Too long for this code".into(),
        CodeError::Character { ch, .. } => format!("This code cannot write {ch:?}"),
        CodeError::Length => "Wrong number of characters".into(),
        CodeError::CheckDigit => "The check digit does not match".into(),
    }
}

fn slot(cx: &Cx, key: &str, e: CodeError) -> El<App> {
    Text::new(why(e))
        .ink(TextInk::Muted)
        .build(cx)
        .key(format!("{key}:why"))
}

/// `code` over a line that names it.
fn named(cx: &Cx, words: &str, code: El<App>) -> El<App> {
    let t = cx.theme();
    col()
        .gap(t.spacing.s2)
        .align(Align::Center)
        .child(code)
        .child(
            Text::new(words)
                .size(TypeSize::Xs)
                .ink(TextInk::Muted)
                .build(cx),
        )
}

fn shelf(cx: &Cx, items: impl IntoIterator<Item = El<App>>) -> El<App> {
    let t = cx.theme();
    wrap_row()
        .w_full()
        .gap(t.spacing.s6)
        .line_gap(t.spacing.s5)
        .align(Align::End)
        .children(items)
}

fn field(cx: &Cx, key: &str, label: &str, value: &str, set: fn(&mut State, String)) -> El<App> {
    TextInput::new(key.to_string(), label, value)
        .on_change(move |s: &mut App, _, v| set(st(s), v))
        .build(cx)
        .w(crate::doc::stage_w(cx, 320.0))
}

fn qr_page(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let m = &s.library.codes;
    let levels = [("L", Ecc::L), ("M", Ecc::M), ("Q", Ecc::Q), ("H", Ecc::H)];
    let current = levels.iter().find(|l| l.1 == m.level).map_or("M", |l| l.0);
    let mut pick = ToggleGroup::new("qr-level", "Error correction", [current]);
    for (name, _) in levels {
        pick = pick.item(ToggleGroupItem::new(name, name));
    }
    let make = col()
        .gap(t.spacing.s3)
        .align(Align::Start)
        .child(field(cx, "qr-value", "Link", &m.link, |m, v| m.link = v))
        .child(
            pick.on_toggle(move |s: &mut App, _, id| {
                if let Some(&(name, level)) = levels.iter().find(|l| l.0 == id) {
                    st(s).level = level;
                    say(s, "qr", format!("Level {name}"));
                }
            })
            .build(cx),
        )
        .child(
            QrCode::new("qr-live", "Code of the link", m.link.clone())
                .level(m.level)
                .caption("Scan to open")
                .fallback({
                    let slot = Text::new("Nothing this code can hold")
                        .ink(TextInk::Muted)
                        .build(cx)
                        .key("qr-live:why");
                    move |_| slot
                })
                .build(cx),
        )
        .child(note(s, cx, "qr", "Level M"));

    let styles = shelf(
        cx,
        [
            ("Square", ModuleStyle::Square, FinderStyle::Square),
            ("Rounded", ModuleStyle::Rounded, FinderStyle::Rounded),
            ("Dots", ModuleStyle::Dots, FinderStyle::Circle),
        ]
        .map(|(name, modules, finders)| {
            named(
                cx,
                name,
                QrCode::new(format!("qr-style-{name}"), name, "https://example.org/menu")
                    .module_style(modules)
                    .finder_style(finders)
                    .size(148.0)
                    .build(cx),
            )
        }),
    );

    let mark = col()
        .w_full()
        .h_full()
        .center()
        .radius(t.radii.small)
        .fill(Color::hex(0x1f3a8a))
        .child(icon(Builtin::Zap).size(16.0).color(Color::WHITE).into());
    let special = shelf(
        cx,
        [
            named(
                cx,
                "With a picture",
                QrCode::new("qr-picture", "Code with a mark", "https://example.org/join")
                    .picture(mark)
                    .module_style(ModuleStyle::Rounded)
                    .finder_style(FinderStyle::Rounded)
                    .build(cx),
            ),
            named(
                cx,
                "In the app's ink",
                QrCode::new("qr-ink", "Blue code", "https://example.org/blue")
                    .colors(Color::hex(0x1e3a8a), Color::hex(0xeff6ff))
                    .build(cx),
            ),
            named(
                cx,
                "Pale colours are refused",
                QrCode::new("qr-pale", "Refused colours", "https://example.org/pale")
                    .colors(Color::hex(0xc7d2fe), Color::WHITE)
                    .build(cx),
            ),
        ],
    );

    let reveal = col()
        .gap(t.spacing.s3)
        .align(Align::Start)
        .child(
            QrCode::new(
                format!("qr-reveal-{}", m.reveals),
                "Code that fades in",
                "https://example.org/pass/77",
            )
            .reveal(m.reveals > 0)
            .build(cx),
        )
        .child(
            Button::new("qr-again", "Show a new code")
                .variant(ButtonVariant::Secondary)
                .on_press(|s: &mut App, _| st(s).reveals += 1)
                .build(cx),
        );

    DocPage::of("qr-code")
        .example(
            Example::new("qr-make", "From a value", make)
                .description("Typing redraws the code; a higher level survives more damage.")
                .code(
                    r#"QrCode::new("ticket", "Ticket code", s.link.clone())
    .level(Ecc::Q)
    .caption("Scan to open")
    .fallback(|why| explain(why))
    .build(cx)"#,
                ),
        )
        .example(Example::new(
            "qr-styles",
            "Module and finder styles",
            styles,
        ))
        .example(
            Example::new("qr-special", "Pictures and colours", special)
                .note("A picture raises the level to H and takes under 6 % of the modules.")
                .note("Colours a camera could not tell apart fall back to black on white."),
        )
        .example(
            Example::new("qr-reveal", "Fading in once", reveal)
                .code(r#"QrCode::new("pass", "Boarding pass", value).reveal(true).build(cx)"#),
        )
        .build(s, cx)
}

fn matrix_page(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let m = &s.library.codes;
    let kinds = [
        (
            "Data Matrix",
            "dm",
            MatrixKind::DataMatrix(DataMatrixShape::Square),
            128.0,
        ),
        (
            "Rectangular",
            "dmr",
            MatrixKind::DataMatrix(DataMatrixShape::Rectangle),
            200.0,
        ),
        ("Aztec", "aztec", MatrixKind::Aztec, 128.0),
        (
            "PDF417",
            "pdf",
            MatrixKind::Pdf417(Pdf417::default()),
            300.0,
        ),
    ];
    let live = col()
        .gap(t.spacing.s3)
        .align(Align::Start)
        .child(field(cx, "matrix-value", "Part number", &m.part, |m, v| {
            m.part = v
        }))
        .child(shelf(
            cx,
            kinds.map(|(name, key, kind, size)| {
                let key = format!("matrix-{key}");
                let slot = slot(cx, &key, CodeError::TooLong);
                named(
                    cx,
                    name,
                    MatrixCode::new(key, name, m.part.clone())
                        .kind(kind)
                        .size(size)
                        .fallback(move |_| slot)
                        .build(cx),
                )
            }),
        ));
    let micro = shelf(
        cx,
        [
            ("M1", "12345"),
            ("M2", "AB-1234"),
            ("M3", "SEAT 12F"),
            ("M4", "Gate B7, row 3"),
        ]
        .map(|(name, value)| {
            named(
                cx,
                name,
                MatrixCode::new(format!("micro-{name}"), format!("Micro QR {name}"), value)
                    .kind(MatrixKind::MicroQr(Ecc::L))
                    .size(96.0)
                    .build(cx),
            )
        }),
    );
    DocPage::of("matrix-code")
        .example(
            Example::new("matrix-live", "Data Matrix, Aztec and PDF417", live)
                .description("One value in each.")
                .code(
                    r#"MatrixCode::new("part", "Part code", value)
    .kind(MatrixKind::Aztec)
    .size(160.0)
    .build(cx)"#,
                ),
        )
        .example(
            Example::new("matrix-micro", "Micro QR", micro)
                .description("One finder, for short values on small things."),
        )
        .build(s, cx)
}

fn barcode_page(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let m = &s.library.codes;
    // The longest codes have to fit a narrow page, and they stand beside the others.
    let module = if crate::narrow(cx) { 1.0 } else { MODULE };
    let tile = |name: &str, kind: BarcodeKind, value: &str| {
        named(
            cx,
            name,
            Barcode::new(format!("bar-{name}"), name, value)
                .kind(kind)
                .module(if kind == BarcodeKind::Itf14 || kind == BarcodeKind::Itf {
                    1.0
                } else {
                    module
                })
                .build(cx),
        )
    };
    let refusal = barcode_refusal(&m.number);
    let live = col()
        .gap(t.spacing.s3)
        .align(Align::Start)
        .child(field(
            cx,
            "barcode-value",
            "Article number",
            &m.number,
            |m, v| m.number = v,
        ))
        .child(
            Barcode::new("bar-live", "Article barcode", m.number.clone())
                .kind(BarcodeKind::Ean13)
                .fallback({
                    let slot = Text::new(refusal)
                        .ink(TextInk::Muted)
                        .build(cx)
                        .key("bar-live:why");
                    move |_| slot
                })
                .build(cx),
        );
    let retail = shelf(
        cx,
        [
            named(
                cx,
                "EAN-13 with a price add-on",
                Barcode::new("bar-addon", "Book", "9783161484100")
                    .kind(BarcodeKind::Ean13)
                    .addon("52495")
                    .module(module)
                    .build(cx),
            ),
            tile("EAN-8", BarcodeKind::Ean8, "9638507"),
            tile("UPC-A", BarcodeKind::UpcA, "03600029145"),
            tile("UPC-E", BarcodeKind::UpcE, "425261"),
        ],
    );
    let industry = shelf(
        cx,
        [
            tile("Code 128", BarcodeKind::Code128, "Order 4821/A"),
            tile(
                "GS1-128",
                BarcodeKind::Gs1128,
                "(01)09506000134352(17)261231(10)AB12",
            ),
            tile("Code 39", BarcodeKind::Code39, "WEFT-42"),
            tile("Code 93", BarcodeKind::Code93, "WEFT-93"),
            tile("Codabar", BarcodeKind::Codabar, "3111701320"),
            tile("2 of 5", BarcodeKind::Itf, "0123456789"),
            tile("ITF-14", BarcodeKind::Itf14, "1540014128876"),
            tile("MSI", BarcodeKind::Msi, "1234567"),
            tile("Pharmacode", BarcodeKind::Pharmacode, "12345"),
        ],
    );
    DocPage::of("barcode")
        .example(
            Example::new("barcode-live", "Checked as you type", live)
                .description("Twelve digits are completed; a thirteenth must be the right one.")
                .code(
                    r#"Barcode::new("ean", "Article barcode", s.number.clone())
    .kind(BarcodeKind::Ean13)
    .fallback(|why| explain(why))
    .build(cx)"#,
                ),
        )
        .example(
            Example::new("barcode-retail", "Retail", retail)
                .description("Digits and guard bars are laid out as each standard does."),
        )
        .example(Example::new(
            "barcode-industry",
            "Logistics and industry",
            industry,
        ))
        .build(s, cx)
}

const MODULE: f32 = 2.0;

fn barcode_refusal(value: &str) -> String {
    weft_kit::barcode(value, BarcodeKind::Ean13, None)
        .err()
        .map_or_else(String::new, why)
}

fn label_page(s: &App, cx: &Cx) -> El<App> {
    let labels = shelf(
        cx,
        [
            BarcodeLabel::new(
                "label-oats",
                "Oat biscuits, 250 g",
                "€2.40",
                Barcode::new("label-oats-code", "Article 4006381333931", "400638133393")
                    .kind(BarcodeKind::Ean13),
            )
            .build(cx),
            BarcodeLabel::new(
                "label-cable",
                "Charging cable, 1 m",
                "€9.90",
                Barcode::new("label-cable-code", "Stock code CAB-100-BK", "CAB-100-BK")
                    .height(48.0)
                    // The long code has to fit a narrow page.
                    .module(if cx.size().0 < 440.0 { 1.0 } else { 2.0 }),
            )
            .build(cx),
        ],
    );
    DocPage::of("barcode-label")
        .example(Example::new("label-shelf", "Shelf labels", labels).code(
            r#"BarcodeLabel::new("oats", "Oat biscuits, 250 g", "€2.40",
    Barcode::new("code", "Article number", "400638133393").kind(BarcodeKind::Ean13))
    .build(cx)"#,
        ))
        .build(s, cx)
}
