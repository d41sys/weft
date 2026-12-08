//! Pickers & advanced inputs: RangeSlider, ColorPicker, DatePicker, CalendarMonth, TimeField,
//! DateTimeField, and ShortcutRecorder.

use weft::{Align, Cx, El, col, row, text, wrap_row};
use weft_kit::{
    CalendarMonth, ColorPicker, DatePicker, DateTimeField, DateValue, HourCycle, RangeSlider,
    ShortcutRecorder, TimeField,
};

use crate::Kit;
use crate::pages::{readout, specimen};

pub fn inputs(s: &Kit, cx: &Cx) -> El<Kit> {
    let t = cx.theme();
    let today = DateValue::new(2026, 12, 4);

    let range_card = specimen(
        t,
        "Range slider",
        col()
            .w_full()
            .gap(t.spacing.s3)
            .child(
                RangeSlider::new("ds-range", "Price range")
                    .range(0.0, 100.0)
                    .step(5.0)
                    .bind(&s.price_range, |k: &mut Kit| &mut k.price_range)
                    .build(cx),
            )
            .child(readout(
                t,
                "ds-range-out",
                format!("{:.0} to {:.0}", s.price_range.start(), s.price_range.end()),
            )),
    );

    let color_card = specimen(
        t,
        "Color picker",
        col()
            .w_full()
            .gap(t.spacing.s2)
            .child(
                ColorPicker::new("ds-color", "Accent color", s.picked_color)
                    .alpha(true)
                    .width(230.0)
                    .on_change(|k: &mut Kit, _, hsv| k.picked_color = hsv)
                    .build(cx),
            )
            .child(readout(
                t,
                "ds-color-out",
                format!("Hex {}", s.picked_color.to_hex()),
            )),
    );

    let date_card = specimen(
        t,
        "Date picker",
        col()
            .w_full()
            .gap(t.spacing.s3)
            .child(
                DatePicker::new("ds-date", "Release date", &s.release_date, |k: &mut Kit| {
                    &mut k.release_date
                })
                .today(today)
                .labels(&crate::pages::en_calendar())
                .build(cx),
            )
            .child(
                CalendarMonth::new("ds-cal-inline", s.cal_year, s.cal_month)
                    .selected(s.release_date.selected())
                    .today(Some(today))
                    .labels(&crate::pages::en_calendar())
                    .on_select(|k: &mut Kit, _, d| k.release_date.select(d))
                    .on_navigate(|k: &mut Kit, _, (y, m)| {
                        k.cal_year = y;
                        k.cal_month = m;
                    })
                    .build(cx),
            ),
    )
    .w(296.0);

    let time_card = specimen(
        t,
        "Time & date-time",
        col()
            .w_full()
            .gap(t.spacing.s3)
            .child(
                col()
                    .gap(4.0)
                    .child(
                        text("24-hour with seconds")
                            .font_size(t.text.xs.size)
                            .color(t.colors.text_muted),
                    )
                    .child(
                        TimeField::new("ds-time-24", "Time 24h", s.meeting_time)
                            .hour_cycle(HourCycle::H24)
                            .show_seconds(true)
                            .on_change(|k: &mut Kit, _, tv| k.meeting_time = tv)
                            .build(cx),
                    ),
            )
            .child(
                col()
                    .gap(4.0)
                    .child(
                        text("12-hour")
                            .font_size(t.text.xs.size)
                            .color(t.colors.text_muted),
                    )
                    .child(
                        TimeField::new("ds-time-12", "Time 12h", s.meeting_time)
                            .hour_cycle(HourCycle::H12)
                            .on_change(|k: &mut Kit, _, tv| k.meeting_time = tv)
                            .build(cx),
                    ),
            )
            .child(
                col()
                    .gap(4.0)
                    .child(
                        text("Combined date & time")
                            .font_size(t.text.xs.size)
                            .color(t.colors.text_muted),
                    )
                    .child(
                        DateTimeField::new("ds-dt", "Schedule", s.scheduled_at)
                            .on_change(|k: &mut Kit, _, v| k.scheduled_at = v)
                            .build(cx),
                    ),
            )
            .child(readout(
                t,
                "ds-dt-out",
                format!("Scheduled {}", s.scheduled_at),
            )),
    )
    .w(340.0);

    let shortcut_card = specimen(
        t,
        "Shortcut recorder",
        col()
            .w_full()
            .gap(t.spacing.s3)
            .child(
                ShortcutRecorder::new(
                    "ds-shortcut",
                    "Command palette",
                    &s.recorded_key,
                    |k: &mut Kit| &mut k.recorded_key,
                )
                .build(cx),
            )
            .child(
                row().align(Align::Center).child(readout(
                    t,
                    "ds-shortcut-out",
                    s.recorded_key
                        .chord()
                        .map_or_else(|| "Unassigned".into(), |c| c.keycaps().join(" + ")),
                )),
            ),
    );

    let top_row = row()
        .w_full()
        .align(Align::Stretch)
        .gap(t.spacing.s4)
        .child(range_card.w(0.0).grow(1.0))
        .child(shortcut_card.w(0.0).grow(1.0));

    let bottom_row = wrap_row()
        .w_full()
        .align(Align::Start)
        .gap(t.spacing.s4)
        .child(time_card.w(300.0))
        .child(color_card.w(264.0))
        .child(date_card.w(292.0));

    col()
        .w_full()
        .grow(1.0)
        .scroll_y()
        .gap(t.spacing.s4)
        .child(top_row)
        .child(bottom_row)
}
