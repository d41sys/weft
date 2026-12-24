//! Every picture inside a field sits by one rule, at either end and in either direction: a
//! leading icon is as far from the field's start edge as from the first drawn glyph of what is
//! typed (the box drawn round a segment), and a trailing one (a button's, a chevron) as far
//! from the end edge as from where the typed text can reach. A field with no picture starts its
//! text where a plain text field does. Measured on what is drawn: the frame, the icon's
//! picture, the glyphs of the text and the boxes of segments.

use weft::{Builtin, Cx, Direction, El, FIELD_TEXT_INSET, Rect, Runtime, col, row};
use weft_gfx::Cmd;
use weft_kit::{
    ColorInput, Combobox, DateField, DatePicker, DatePickerModel, DateRange, DateRangeModel,
    DateRangePicker, DateTimeField, DateTimeValue, DateValue, Hsv, MultiSelect, MultiSelectLabels,
    MultiSelectModel, MultiSelectOption, NumberInput, SearchBar, Select, TextInput, TimeField,
    TimeValue,
};

struct Ui {
    dp: DatePickerModel,
    range: DateRangeModel,
    ms: MultiSelectModel,
}

fn ui() -> Ui {
    let mut ms = MultiSelectModel::new();
    ms.open();
    Ui {
        dp: DatePickerModel::new(DateValue::new(2026, 3, 24)),
        range: DateRangeModel::new(DateRange::new(
            DateValue::new(2026, 3, 9),
            DateValue::new(2026, 3, 15),
        )),
        ms,
    }
}

fn view(s: &Ui, cx: &Cx) -> El<Ui> {
    let line = |child: El<Ui>| row().child(child);
    let day = DateValue::new(2026, 3, 14);
    col()
        .gap(16.0)
        .pad(16.0)
        .w(560.0)
        .child(line(
            TimeField::new("tf", "Time", TimeValue::new(9, 30, 0)).build(cx),
        ))
        .child(line(DateField::new("df", "Date", day).build(cx)))
        .child(line(
            DatePicker::new("dp", "Due", &s.dp, |s: &mut Ui| &mut s.dp).build(cx),
        ))
        .child(line(
            DateTimeField::new(
                "dt",
                "Meeting",
                DateTimeValue::new(day, TimeValue::new(14, 0, 0)),
            )
            .build(cx),
        ))
        .child(
            DateRangePicker::new("dr", "Trip", &s.range, |s: &mut Ui| &mut s.range)
                .length(|n| n.to_string())
                .build(cx),
        )
        .child(TextInput::new("plain", "Name", "Ada").build(cx))
        .child(
            TextInput::new("ti", "Email", "a@weft.dev")
                .leading_icon(Builtin::Mail)
                .trailing_icon(Builtin::Check)
                .build(cx),
        )
        .child(
            TextInput::new("clear", "Name", "weft")
                .clearable(true)
                .on_change(|_, _, _| {})
                .build(cx),
        )
        .child(
            SearchBar::new("srch", "Find", "weft")
                .on_change(|_, _, _| {})
                .on_next(|_, _| {})
                .build(cx),
        )
        .child(line(
            Select::new("sel", "Region")
                .option("North")
                .build(cx)
                .w(220.0),
        ))
        .child(line(
            Combobox::new("cb", "City", ["Oslo", "Lima"], "None")
                .text("Oslo")
                .build(cx)
                .w(220.0),
        ))
        .child(line(
            NumberInput::new("num", "Count")
                .steppers("Less", "More")
                .build(cx)
                .w(200.0),
        ))
        .child(line(
            ColorInput::new(
                "col",
                "Colour",
                Hsv::from_color(weft::Color::rgba8(59, 130, 246, 255)),
            )
            .build(cx)
            .w(260.0),
        ))
        .child(line(
            MultiSelect::new(
                "ms",
                MultiSelectLabels {
                    name: "Tags".into(),
                    filter_placeholder: "Filter".into(),
                    ..MultiSelectLabels::default()
                },
                [MultiSelectOption::new("rust", "Rust")],
                ["rust"],
            )
            .bind(&s.ms, |s: &mut Ui| &mut s.ms)
            .on_change(|_, _, _| {})
            .build(cx)
            .w(260.0),
        ))
}

/// Which end of the field a picture is at.
#[derive(Clone, Copy, Debug)]
enum End {
    Start,
    End,
}

/// Where the typed text is measured.
#[derive(Clone, Copy, Debug)]
enum Typed {
    /// The glyphs drawn inside the element with this key.
    Glyphs(&'static str),
    /// The room a text field's text can fill: the field, less its own padding (where its text
    /// element starts) and the inset its text is drawn in by.
    Field(&'static str),
    /// A box drawn round what is typed (a segment), or words or chips that reach the end of
    /// the element with this key.
    Box(&'static str),
}

/// (name, the frame, the end, the picture at the edge, the picture next to the text, the
/// text). The two pictures differ only where buttons sit side by side.
const CASES: &[(&str, &str, End, &str, &str, Typed)] = &[
    (
        "TimeField clock",
        "tf",
        End::Start,
        "tf:leading",
        "tf:leading",
        Typed::Box("tf:hh"),
    ),
    (
        "DateField calendar",
        "df",
        End::Start,
        "df:leading",
        "df:leading",
        Typed::Box("df:seg:0"),
    ),
    (
        "DatePicker button",
        "dp:field",
        End::End,
        "dp:trigger",
        "dp:trigger",
        Typed::Box("dp:seg:2"),
    ),
    (
        "DateTimeField date",
        "dt:date",
        End::Start,
        "dt:date:leading",
        "dt:date:leading",
        Typed::Box("dt:yyyy"),
    ),
    (
        "DateTimeField time",
        "dt:time",
        End::Start,
        "dt:time:leading",
        "dt:time:leading",
        Typed::Box("dt:time:hh"),
    ),
    (
        "DateRangePicker calendar",
        "dr:field",
        End::Start,
        "dr:field:leading",
        "dr:field:leading",
        Typed::Box("dr:start:seg:0"),
    ),
    (
        "TextInput leading icon",
        "ti",
        End::Start,
        "ti:leading",
        "ti:leading",
        Typed::Glyphs("ti:body"),
    ),
    (
        "TextInput trailing icon",
        "ti",
        End::End,
        "ti:trailing",
        "ti:trailing",
        Typed::Field("ti:input"),
    ),
    (
        "TextInput clear",
        "clear",
        End::End,
        "clear:clear",
        "clear:clear",
        Typed::Field("clear:input"),
    ),
    (
        "SearchBar icon",
        "srch",
        End::Start,
        "srch:leading",
        "srch:leading",
        Typed::Glyphs("srch:body"),
    ),
    (
        "SearchBar buttons",
        "srch",
        End::End,
        "srch:next",
        "srch:clear",
        Typed::Field("srch:input"),
    ),
    (
        "Select chevron",
        "sel",
        End::End,
        "sel:chevron",
        "sel:chevron",
        Typed::Box("sel:body"),
    ),
    (
        "Combobox chevron",
        "cb",
        End::End,
        "cb:chevron",
        "cb:chevron",
        Typed::Field("cb:field"),
    ),
    (
        "NumberInput steppers",
        "num",
        End::End,
        "num:inc",
        "num:dec",
        Typed::Field("num:field"),
    ),
    (
        "ColorInput swatch",
        "col:shell",
        End::Start,
        "col:swatch",
        "col:swatch",
        Typed::Glyphs("col:shell:body"),
    ),
    (
        "ColorInput format",
        "col:shell",
        End::End,
        "col:fmt",
        "col:fmt",
        Typed::Field("col:input"),
    ),
    (
        "MultiSelect chevron",
        "ms:trigger",
        End::End,
        "ms:trigger:chevron",
        "ms:trigger:chevron",
        Typed::Box("ms:trigger:body"),
    ),
    (
        "MultiSelect filter",
        "ms:search-box",
        End::Start,
        "ms:search-icon",
        "ms:search-icon",
        Typed::Glyphs("ms:search"),
    ),
];

/// The picture drawn inside `bounds` (an icon), or `bounds` itself when it draws none (a
/// swatch, a button of words).
fn picture(cmds: &[Cmd], bounds: Rect) -> Rect {
    cmds.iter()
        .find_map(|c| match c {
            Cmd::Image { rect, .. } if inside(*rect, bounds) => Some(*rect),
            _ => None,
        })
        .unwrap_or(bounds)
}

fn inside(r: Rect, bounds: Rect) -> bool {
    r.x >= bounds.x - 0.5
        && r.y >= bounds.y - 0.5
        && r.x + r.w <= bounds.x + bounds.w + 0.5
        && r.y + r.h <= bounds.y + bounds.h + 0.5
}

/// From the first drawn glyph to the end of the last, of the text drawn inside `bounds`.
fn glyphs(cmds: &[Cmd], bounds: Rect) -> Option<Rect> {
    let mut run: Option<(f32, f32, f32, f32)> = None;
    for c in cmds {
        let Cmd::Text { origin, layout, .. } = c else {
            continue;
        };
        if origin.y < bounds.y - 0.5 || origin.y > bounds.y + bounds.h {
            continue;
        }
        for g in &layout.glyphs {
            let (a, b) = (origin.x + g.x, origin.x + g.x + g.advance);
            if a < bounds.x - 0.5 || b > bounds.x + bounds.w + 0.5 {
                continue;
            }
            let (x0, x1, y0, y1) = run.unwrap_or((a, b, origin.y, origin.y));
            run = Some((x0.min(a), x1.max(b), y0, y1));
        }
    }
    run.map(|(x0, x1, y0, y1)| Rect {
        x: x0,
        y: y0,
        w: x1 - x0,
        h: (y1 - y0).max(1.0),
    })
}

/// Where `r` starts and ends along `frame`, from its start edge: the left, or the right when
/// laid out right to left.
fn along(r: Rect, frame: Rect, rtl: bool) -> (f32, f32) {
    if rtl {
        let right = frame.x + frame.w;
        (right - (r.x + r.w), right - r.x)
    } else {
        (r.x - frame.x, r.x + r.w - frame.x)
    }
}

fn runtime(rtl: bool) -> Runtime<Ui> {
    let mut rt = Runtime::new(ui(), view, (640.0, 1800.0), 1.0, false);
    if rtl {
        rt.set_direction(Direction::Rtl);
    }
    rt.frame();
    rt
}

fn rect(rt: &mut Runtime<Ui>, key: &str) -> Rect {
    rt.rect_of(key)
        .unwrap_or_else(|| panic!("{key} is laid out"))
}

#[test]
fn a_picture_in_a_field_is_as_far_from_the_edge_as_from_the_drawn_text() {
    for rtl in [false, true] {
        let mut rt = runtime(rtl);
        let cmds = rt.frame().cmds.clone();
        for &(name, frame, end, edge, inner, typed) in CASES {
            let f = rect(&mut rt, frame);
            let text = match typed {
                Typed::Glyphs(key) => {
                    let bounds = rect(&mut rt, key);
                    glyphs(&cmds, bounds)
                        .unwrap_or_else(|| panic!("rtl={rtl}, {name}: no text drawn in {key}"))
                }
                Typed::Field(key) => {
                    let r = rect(&mut rt, key);
                    let words = rect(&mut rt, &format!("{key}/text"));
                    let pad = if rtl {
                        r.x + r.w - (words.x + words.w)
                    } else {
                        words.x - r.x
                    } + FIELD_TEXT_INSET;
                    Rect {
                        x: r.x + pad,
                        w: r.w - 2.0 * pad,
                        ..r
                    }
                }
                Typed::Box(key) => rect(&mut rt, key),
            };
            let text = along(text, f, rtl);
            let at_edge = along(picture(&cmds, rect(&mut rt, edge)), f, rtl);
            let by_text = along(picture(&cmds, rect(&mut rt, inner)), f, rtl);
            let (from_edge, from_text) = match end {
                End::Start => (at_edge.0, text.0 - by_text.1),
                End::End => (f.w - at_edge.1, by_text.0 - text.1),
            };
            assert!(
                from_edge > 0.0 && from_edge < f.w / 2.0,
                "rtl={rtl}, {name}: the picture is {from_edge} from its edge, not at the \
                 {end:?} of the field"
            );
            assert!(
                (from_edge - from_text).abs() < 0.5,
                "rtl={rtl}, {name}: {from_edge} from the {end:?} edge but {from_text} from \
                 the drawn text"
            );
        }
    }
}

/// A field with no picture at its start draws its text as far in as a plain text field, so
/// typed text lines up down a form.
#[test]
fn text_starts_where_a_plain_field_starts_it() {
    for rtl in [false, true] {
        let mut rt = runtime(rtl);
        let cmds = rt.frame().cmds.clone();
        let start = |rt: &mut Runtime<Ui>, frame: &str| {
            let f = rect(rt, frame);
            let text = glyphs(&cmds, f).unwrap_or_else(|| panic!("{frame}: no text"));
            along(text, f, rtl).0
        };
        let plain = start(&mut rt, "plain");
        for frame in ["clear", "sel", "cb", "num"] {
            let here = start(&mut rt, frame);
            assert!(
                (here - plain).abs() < 0.5,
                "rtl={rtl}, {frame}: the text starts {here} in, a plain field's {plain}"
            );
        }
    }
}

/// With no picture before them, the first segment of a date sits as far from the start of the
/// field as from its top and bottom.
#[test]
fn a_date_with_no_picture_starts_at_the_inset() {
    for rtl in [false, true] {
        let mut rt = runtime(rtl);
        rt.frame();
        let f = rect(&mut rt, "dp:field");
        let seg = rect(&mut rt, "dp:seg:0");
        let (top, start) = (seg.y - f.y, along(seg, f, rtl).0);
        assert!(
            (top - start).abs() < 0.5,
            "rtl={rtl}: {top} from the top, {start} from the start"
        );
    }
}

/// The date range is one field: its calendar picture at the start and its length at the end
/// are the same distance in from their edges, and both dates sit in it, in either direction.
#[test]
fn the_date_range_field_is_even_at_both_ends() {
    for rtl in [false, true] {
        let mut rt = runtime(rtl);
        let cmds = rt.frame().cmds.clone();
        let f = rect(&mut rt, "dr:field");
        let leading = along(picture(&cmds, rect(&mut rt, "dr:field:leading")), f, rtl);
        let length = along(rect(&mut rt, "dr:length"), f, rtl);
        let start = along(rect(&mut rt, "dr:start"), f, rtl);
        let end = along(rect(&mut rt, "dr:end"), f, rtl);
        assert!(
            (leading.0 - (f.w - length.1)).abs() < 0.5,
            "rtl={rtl}: the picture is {} in from the start, the length {} from the end",
            leading.0,
            f.w - length.1
        );
        assert!(
            leading.1 < start.0 && start.1 < end.0 && end.1 < length.0,
            "rtl={rtl}: picture, start, end and length are in that order: {leading:?} \
             {start:?} {end:?} {length:?}"
        );
    }
}
