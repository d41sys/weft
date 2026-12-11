//! Every picture inside a field sits by one rule, at either end and in either direction: a
//! leading icon is as far from the field's start edge as from what is typed, and a trailing
//! one (a button's, a chevron) as far from the end edge as from what is typed. Measured on what
//! is drawn: the frame, the icon's picture and the box of what is typed.

#![forbid(unsafe_code)]

use weft::{Builtin, Cx, Direction, El, Rect, Runtime, col, row};
use weft_gfx::Cmd;
use weft_kit::{
    ColorInput, Combobox, DateField, DatePicker, DatePickerModel, DateRange, DateRangeModel,
    DateRangePicker, DateTimeField, DateTimeValue, DateValue, Hsv, MultiSelect, MultiSelectLabels,
    MultiSelectOption, NumberInput, SearchBar, Select, TextInput, TimeField, TimeValue,
};

struct Ui {
    dp: DatePickerModel,
    range: DateRangeModel,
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
                    ..MultiSelectLabels::default()
                },
                [MultiSelectOption::new("rust", "Rust")],
                ["rust"],
            )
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

/// (name, the frame, the box of what is typed, the end, the picture at the edge, the picture
/// next to what is typed). The two pictures differ only where buttons sit side by side.
const CASES: &[(&str, &str, &str, End, &str, &str)] = &[
    (
        "TimeField clock",
        "tf",
        "tf:body",
        End::Start,
        "tf:leading",
        "tf:leading",
    ),
    (
        "DateField calendar",
        "df",
        "df:body",
        End::Start,
        "df:leading",
        "df:leading",
    ),
    (
        "DatePicker button",
        "dp:field",
        "dp:field:body",
        End::End,
        "dp:trigger",
        "dp:trigger",
    ),
    (
        "DateTimeField date",
        "dt:date",
        "dt:date:body",
        End::Start,
        "dt:date:leading",
        "dt:date:leading",
    ),
    (
        "DateTimeField time",
        "dt:time",
        "dt:time:body",
        End::Start,
        "dt:time:leading",
        "dt:time:leading",
    ),
    (
        "DateRangePicker calendar",
        "dr:field",
        "dr:field:body",
        End::Start,
        "dr:field:leading",
        "dr:field:leading",
    ),
    (
        "TextInput leading icon",
        "ti",
        "ti:body",
        End::Start,
        "ti:leading",
        "ti:leading",
    ),
    (
        "TextInput trailing icon",
        "ti",
        "ti:body",
        End::End,
        "ti:trailing",
        "ti:trailing",
    ),
    (
        "TextInput clear",
        "clear",
        "clear:body",
        End::End,
        "clear:clear",
        "clear:clear",
    ),
    (
        "SearchBar icon",
        "srch",
        "srch:body",
        End::Start,
        "srch:leading",
        "srch:leading",
    ),
    (
        "SearchBar buttons",
        "srch",
        "srch:body",
        End::End,
        "srch:next",
        "srch:clear",
    ),
    (
        "Select chevron",
        "sel",
        "sel:body",
        End::End,
        "sel:chevron",
        "sel:chevron",
    ),
    (
        "Combobox chevron",
        "cb",
        "cb:body",
        End::End,
        "cb:chevron",
        "cb:chevron",
    ),
    (
        "NumberInput steppers",
        "num",
        "num:body",
        End::End,
        "num:inc",
        "num:dec",
    ),
    (
        "ColorInput swatch",
        "col:shell",
        "col:shell:body",
        End::Start,
        "col:swatch",
        "col:swatch",
    ),
    (
        "ColorInput format",
        "col:shell",
        "col:shell:body",
        End::End,
        "col:fmt",
        "col:fmt",
    ),
    (
        "MultiSelect chevron",
        "ms:trigger",
        "ms:trigger:body",
        End::End,
        "ms:trigger:chevron",
        "ms:trigger:chevron",
    ),
];

/// The picture drawn inside `bounds` (an icon), or `bounds` itself when it draws none (a
/// swatch, a button of words).
fn picture(cmds: &[Cmd], bounds: Rect) -> Rect {
    cmds.iter()
        .find_map(|c| match c {
            Cmd::Image { rect, .. }
                if rect.x >= bounds.x - 0.5
                    && rect.y >= bounds.y - 0.5
                    && rect.x + rect.w <= bounds.x + bounds.w + 0.5
                    && rect.y + rect.h <= bounds.y + bounds.h + 0.5 =>
            {
                Some(*rect)
            }
            _ => None,
        })
        .unwrap_or(bounds)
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

#[test]
fn a_picture_in_a_field_is_as_far_from_the_edge_as_from_what_is_typed() {
    for rtl in [false, true] {
        let mut rt = Runtime::new(
            Ui {
                dp: DatePickerModel::new(DateValue::new(2026, 3, 24)),
                range: DateRangeModel::new(DateRange::new(
                    DateValue::new(2026, 3, 9),
                    DateValue::new(2026, 3, 15),
                )),
            },
            view,
            (640.0, 1800.0),
            1.0,
            false,
        );
        if rtl {
            rt.set_direction(Direction::Rtl);
        }
        let cmds = rt.frame().cmds.clone();
        let rect = |rt: &mut Runtime<Ui>, key: &str| {
            rt.rect_of(key)
                .unwrap_or_else(|| panic!("rtl={rtl}: {key} is laid out"))
        };
        for &(name, frame, body, end, edge, inner) in CASES {
            let f = rect(&mut rt, frame);
            let content = along(rect(&mut rt, body), f, rtl);
            let at_edge = along(picture(&cmds, rect(&mut rt, edge)), f, rtl);
            let by_content = along(picture(&cmds, rect(&mut rt, inner)), f, rtl);
            let (from_edge, from_content) = match end {
                End::Start => (at_edge.0, content.0 - by_content.1),
                End::End => (f.w - at_edge.1, by_content.0 - content.1),
            };
            assert!(
                from_edge > 0.0 && from_edge < f.w / 2.0,
                "rtl={rtl}, {name}: the picture is {from_edge} from its edge, not at the \
                 {end:?} of the field"
            );
            assert!(
                (from_edge - from_content).abs() < 0.5,
                "rtl={rtl}, {name}: {from_edge} from the {end:?} edge but {from_content} from \
                 what is typed"
            );
        }
    }
}

/// The date range is one field: its calendar picture at the start and its length at the end
/// are the same distance in from their edges, and both dates sit in it, in either direction.
#[test]
fn the_date_range_field_is_even_at_both_ends() {
    for rtl in [false, true] {
        let mut rt = Runtime::new(
            Ui {
                dp: DatePickerModel::new(DateValue::new(2026, 3, 24)),
                range: DateRangeModel::new(DateRange::new(
                    DateValue::new(2026, 3, 9),
                    DateValue::new(2026, 3, 15),
                )),
            },
            view,
            (640.0, 1800.0),
            1.0,
            false,
        );
        if rtl {
            rt.set_direction(Direction::Rtl);
        }
        rt.frame();
        let mut rect = |key: &str| {
            rt.rect_of(key)
                .unwrap_or_else(|| panic!("rtl={rtl}: {key} is laid out"))
        };
        let f = rect("dr:field");
        let leading = along(rect("dr:field:leading"), f, rtl);
        let length = along(rect("dr:length"), f, rtl);
        let (start, end) = (
            along(rect("dr:start"), f, rtl),
            along(rect("dr:end"), f, rtl),
        );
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
