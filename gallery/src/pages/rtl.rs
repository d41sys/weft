//! Right to left: a layout and its mirror, paragraphs set from their first strong letter, a
//! field whose arrows follow what is seen, a scroll view with its bar at the left, and the whole
//! window given Arabic words, digits and direction.

use weft::{
    Act, Align, Builtin, Cx, Direction, Formats, Plural, Strings, Theme, col, el, icon, row, text,
    text_field,
};

use crate::Gallery;
use crate::kit::{Kind, View, button, caption, input, section, tag, tile, well};

/// Words of the language of the page: Arabic, then Hebrew, each with a Latin word and a number
/// in it.
const ARABIC: &str = "مرحبا بالعالم، هذه فقرة كتبت من اليمين إلى اليسار وفيها كلمة weft وعدد 2026.";
const HEBREW: &str = "שלום עולם, זו פסקה שנכתבת מימין לשמאל ובה המילה weft והמספר 2026.";
const ENGLISH: &str = "A paragraph in English that mentions مرحبا and שלום in the middle of it.";
const NUMBERS_FIRST: &str = "2026 — العنوان يبدأ بعدد";

/// The words the window says in English: the toolkit's own, and the page's phrase for a count.
pub fn english_words() -> Strings {
    Strings::new().with_plural(
        "rtl.files",
        &[
            (Plural::One, "{count} file"),
            (Plural::Other, "{count} files"),
        ],
    )
}

/// The words the window says in Arabic when the page turns it around.
fn arabic_words() -> Strings {
    use weft::strings::key;
    Strings::new()
        .with_language("ar")
        .with(key::EDIT_CUT, "قص")
        .with(key::EDIT_COPY, "نسخ")
        .with(key::EDIT_PASTE, "لصق")
        .with(key::EDIT_SELECT_ALL, "تحديد الكل")
        .with(key::FIELD_MENU, "تحرير")
        .with_plural(
            "rtl.files",
            &[
                (Plural::Zero, "لا ملفات"),
                (Plural::One, "ملف واحد"),
                (Plural::Two, "ملفان"),
                (Plural::Few, "{count} ملفات"),
                (Plural::Many, "{count} ملفا"),
                (Plural::Other, "{count} ملف"),
            ],
        )
}

/// Arabic-Indic digits and the Arabic decimal separator.
fn arabic_formats() -> Formats {
    Formats::new().with_number(|v, decimals| {
        format!("{v:.decimals$}")
            .chars()
            .map(|c| match c {
                '0'..='9' => char::from_u32(0x660 + (c as u32 - '0' as u32)).unwrap_or(c),
                '.' => '\u{66b}',
                c => c,
            })
            .collect()
    })
}

/// One box that is the same in either direction: the code that makes it does not say which.
fn mirrored(t: &Theme, name: &str, dir: Direction, words: &str, lines: &[&str]) -> View {
    let c = &t.colors;
    let tiles = row()
        .key(format!("{name}-tiles"))
        .gap(t.spacing.s2)
        .pad_start(24.0)
        .child(
            tile(t, "1", c.accent)
                .key(format!("{name}-tile-1"))
                .size(56.0, 36.0),
        )
        .child(
            tile(t, "2", c.success)
                .key(format!("{name}-tile-2"))
                .size(56.0, 36.0),
        )
        .child(
            tile(t, "3", c.warning)
                .key(format!("{name}-tile-3"))
                .size(56.0, 36.0),
        );
    let next = row()
        .key(format!("{name}-next"))
        .align(Align::Center)
        .gap(t.spacing.s2)
        .child(
            icon(Builtin::ChevronRight)
                .size(16.0)
                .color(c.text_strong)
                .key(format!("{name}-chevron"))
                .el(),
        )
        .child(text(words).font_size(t.text.md.size).color(c.text_strong));
    let pinned = el()
        .key(format!("{name}-pin-box"))
        .h(40.0)
        .fill(c.raised)
        .border(1.0, c.line)
        .radius(t.radii.small)
        .child(
            el().key(format!("{name}-pin"))
                .absolute()
                .start(8.0)
                .top(8.0)
                .size(24.0, 24.0)
                .radius(12.0)
                .fill(c.danger),
        );
    let scroller = col()
        .key(format!("{name}-scroll"))
        .h(64.0)
        .pad(t.spacing.s2)
        .fill(c.raised)
        .border(1.0, c.line)
        .radius(t.radii.small)
        .scroll_y()
        .children(
            lines
                .iter()
                .map(|l| text(*l).font_size(t.text.sm.size).color(c.text_body)),
        );
    well(t)
        .key(name)
        .w(0.0)
        .grow(1.0)
        .dir(dir)
        .gap(t.spacing.s3)
        .child(tiles)
        .child(next)
        .child(pinned)
        .child(scroller)
}

fn layout(t: &Theme) -> View {
    let lines_en = [
        "First line",
        "Second line",
        "Third line",
        "Fourth line",
        "Fifth line",
        "Sixth line",
    ];
    let lines_ar = [
        "السطر الأول",
        "السطر الثاني",
        "السطر الثالث",
        "السطر الرابع",
        "السطر الخامس",
        "السطر السادس",
    ];
    section(
        t,
        "Mirrored layout",
        col()
            .gap(t.spacing.s3)
            .child(caption(
                t,
                "The same code twice, with dir(Ltr) and dir(Rtl) on the box. The row runs from the right, its start padding is on the right, the pin sits start(8) from the right, the chevron points the other way and the scroll bar is at the left.",
            ))
            .child(
                row()
                    .gap(t.spacing.s3)
                    .child(mirrored(t, "ltr", Direction::Ltr, "Next", &lines_en))
                    .child(mirrored(t, "rtl", Direction::Rtl, "التالي", &lines_ar)),
            ),
    )
}

fn paragraphs(t: &Theme) -> View {
    let c = &t.colors;
    let para = |key: &str, s: &str, dir: Option<Direction>| {
        let p = text(s)
            .key(key)
            .font_size(t.text.md.size)
            .line_height(t.text.md.line)
            .color(c.text_body);
        match dir {
            Some(d) => p.dir(d),
            None => p,
        }
    };
    section(
        t,
        "Paragraphs",
        col()
            .gap(t.spacing.s3)
            .child(caption(
                t,
                "A window that was not told a direction sets each paragraph from its first strong letter: Arabic and Hebrew start at the right, a number or a mark in front is passed over.",
            ))
            .child(para("para-ar", ARABIC, None))
            .child(para("para-he", HEBREW, None))
            .child(para("para-numbers", NUMBERS_FIRST, None))
            .child(tag(t, "dir(Ltr) and dir(Rtl) say it instead, and the other script reads in its own order inside"))
            .child(para("para-ltr", ENGLISH, Some(Direction::Ltr)))
            .child(para("para-rtl", ENGLISH, Some(Direction::Rtl))),
    )
}

fn fields(s: &Gallery, t: &Theme) -> View {
    section(
        t,
        "Carets",
        col()
            .gap(t.spacing.s2)
            .child(caption(
                t,
                "The arrow keys go the way they point on the screen: in the Arabic the left arrow moves on through the letters, and across a run of English the caret follows what is seen.",
            ))
            .child(input(
                t,
                text_field("rtl-field")
                    .value(&s.arabic_field)
                    .on_change(|s: &mut Gallery, _, v| s.arabic_field = v.to_string()),
            ))
            .child(tag(t, "text_field")),
    )
}

fn window(s: &Gallery, t: &Theme, cx: &Cx) -> View {
    let count = cx.plural("rtl.files", f64::from(s.files), &[]);
    let number = cx.number(1234.5, 1);
    let plural = |k: &str, n: i32| {
        button(
            t,
            k,
            &format!("{n}"),
            Kind::Secondary,
            false,
            move |s: &mut Gallery, _| s.files = n,
        )
    };
    section(
        t,
        "The whole window",
        col()
            .gap(t.spacing.s3)
            .child(caption(
                t,
                "One call turns the window around, replaces the words the toolkit says (open the menu of a field with a secondary click), and writes numbers with Arabic digits.",
            ))
            .child(
                row()
                    .gap(t.spacing.s2)
                    .child(button(t, "window-rtl", "العربية", Kind::Primary, false, |s: &mut Gallery, a: &mut Act| {
                        s.arabic = true;
                        a.set_direction(Direction::Rtl);
                        a.set_strings(arabic_words());
                        a.set_formats(arabic_formats());
                    }))
                    .child(button(t, "window-ltr", "English", Kind::Secondary, !s.arabic, |s: &mut Gallery, a: &mut Act| {
                        s.arabic = false;
                        a.set_direction(Direction::Ltr);
                        a.set_strings(english_words());
                        a.set_formats(Formats::new());
                    })),
            )
            .child(text(number).key("rtl-number").font_size(t.text.lg.size).color(t.colors.text_strong))
            .child(
                row()
                    .gap(t.spacing.s2)
                    .align(Align::Center)
                    .child(plural("files-0", 0))
                    .child(plural("files-1", 1))
                    .child(plural("files-2", 2))
                    .child(plural("files-5", 5))
                    .child(plural("files-11", 11))
                    .child(text(count).key("rtl-files").font_size(t.text.md.size).color(t.colors.text_body)),
            ),
    )
}

pub fn rtl(s: &Gallery, cx: &Cx) -> View {
    let t = cx.theme();
    col()
        .gap(t.spacing.s4)
        .child(layout(t))
        .child(paragraphs(t))
        .child(fields(s, t))
        .child(window(s, t, cx))
}
