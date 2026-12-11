//! A calendar's header title opens the months of its year, then a page of years: a year picked
//! goes back to its months, a month to its days, and Escape goes back a level. The keys move,
//! pick and turn pages at every level; the bounds dim what is past them; and the switch between
//! levels eases, except under reduced motion. It is the same in a DatePicker's popover and in a
//! DateRangePicker.

mod common;

use common::{focused, key};
use weft::{Cx, El, Runtime, col};
use weft_kit::{
    CalendarLevel, DatePicker, DatePickerModel, DateRange, DateRangeModel, DateRangePicker,
    DateValue,
};

struct Ui {
    dp: DatePickerModel,
    min: DateValue,
    range: DateRange,
    rm: DateRangeModel,
}

fn view(s: &Ui, cx: &Cx) -> El<Ui> {
    col()
        .size(900.0, 900.0)
        .pad(12.0)
        .gap(12.0)
        .child(
            DatePicker::new("dp", "Date", &s.dp, |st: &mut Ui| &mut st.dp)
                .bounds(Some(s.min), Some(DateValue::new(2031, 6, 30)))
                .build(cx),
        )
        .child(
            col().w(420.0).child(
                DateRangePicker::new("dr", "Range", s.range)
                    .bind(&s.rm, |st: &mut Ui| &mut st.rm)
                    .on_change(|st: &mut Ui, _, r| st.range = r)
                    .build(cx),
            ),
        )
}

fn runtime() -> Runtime<Ui> {
    runtime_from(DateValue::new(2020, 3, 10))
}

/// The picker kept from `min` to the end of June 2031, its popover open on March 2026.
fn runtime_from(min: DateValue) -> Runtime<Ui> {
    let mut rt = Runtime::new(
        Ui {
            dp: DatePickerModel::new(DateValue::new(2026, 3, 24)),
            min,
            range: DateRange::new(DateValue::new(2026, 2, 20), DateValue::new(2026, 5, 3)),
            rm: DateRangeModel::new(DateRange::new(
                DateValue::new(2026, 2, 20),
                DateValue::new(2026, 5, 3),
            )),
        },
        view,
        (900.0, 900.0),
        1.0,
        false,
    );
    rt.frame();
    rt
}

fn press(rt: &mut Runtime<Ui>, k: &str) {
    assert!(rt.press_key(k), "{k} takes the press");
    rt.advance(1.0);
}

fn selected(rt: &mut Runtime<Ui>, k: &str) -> bool {
    common::has(&common::node(rt, k), "selected")
}

fn disabled(rt: &mut Runtime<Ui>, k: &str) -> bool {
    common::has(&common::node(rt, k), "disabled")
}

/// A level change lands the focus on a cell that takes it: past a bound, on the bound's own
/// month or day, never on a dimmed one.
#[test]
fn a_level_change_lands_the_focus_inside_the_bounds() {
    let mut rt = runtime_from(DateValue::new(2020, 6, 15));
    rt.update(|s, _| s.dp.toggle());
    rt.advance(1.0);
    press(&mut rt, "dp:cal:title");
    press(&mut rt, "dp:cal:title");
    assert_eq!(rt.state().dp.level(), CalendarLevel::Years);

    press(&mut rt, "dp:cal:year:2020");
    assert_eq!(rt.state().dp.level(), CalendarLevel::Months);
    assert!(
        disabled(&mut rt, "dp:cal:month:3"),
        "March 2020 is before the first day"
    );
    let at = focused(&rt);
    assert_eq!(
        at, "dp:cal:month:6",
        "the focus lands on the first month in"
    );
    assert!(!disabled(&mut rt, &at));

    press(&mut rt, "dp:cal:month:6");
    assert_eq!(rt.state().dp.level(), CalendarLevel::Days);
    let at = focused(&rt);
    assert_eq!(
        at, "dp:cal:2020-06-15",
        "the focus lands on the first day in"
    );
    assert!(!disabled(&mut rt, &at));
}

/// A header arrow that turns to the last page disables itself and keeps the focus.
#[test]
fn an_arrow_that_disables_itself_keeps_the_focus() {
    let mut rt = runtime();
    rt.update(|s, _| s.dp.toggle());
    rt.advance(1.0);
    press(&mut rt, "dp:cal:title");
    press(&mut rt, "dp:cal:title");
    assert!(rt.focus("dp:cal:next"), "the arrow takes the focus");
    assert!(key(&mut rt, "Enter"), "Enter presses the arrow");
    rt.advance(1.0);
    assert!(
        rt.rect_of("dp:cal:year:2031").is_some(),
        "2028 – 2039 is shown"
    );
    assert!(
        disabled(&mut rt, "dp:cal:next"),
        "no later page has a day in"
    );
    assert_eq!(focused(&rt), "dp:cal:next", "the focus stays on the arrow");
    assert!(key(&mut rt, "Tab"), "the keys go on from the arrow");
    assert_ne!(focused(&rt), "");
}

#[test]
fn the_title_climbs_to_months_and_years_and_a_pick_comes_back_down() {
    let mut rt = runtime();
    rt.update(|s, _| s.dp.toggle());
    rt.advance(1.0);

    press(&mut rt, "dp:cal:title");
    assert_eq!(rt.state().dp.level(), CalendarLevel::Months);
    assert!(
        rt.rect_of("dp:cal:2026-03-24").is_none(),
        "the days are gone"
    );
    assert!(
        selected(&mut rt, "dp:cal:month:3"),
        "the selected month is marked"
    );
    assert!(!selected(&mut rt, "dp:cal:month:4"));
    assert_eq!(
        focused(&rt),
        "dp:cal:month:3",
        "the focus lands on the month shown"
    );

    // The header arrows turn a year over the months.
    press(&mut rt, "dp:cal:next");
    assert!(rt.rect_of("dp:cal:month:3").is_some());
    assert_eq!(common::node(&mut rt, "dp:cal:title")["name"], "2027");
    press(&mut rt, "dp:cal:prev");

    press(&mut rt, "dp:cal:title");
    assert_eq!(rt.state().dp.level(), CalendarLevel::Years);
    assert!(
        rt.rect_of("dp:cal:title").is_none(),
        "there is no level above the years"
    );
    assert!(selected(&mut rt, "dp:cal:year:2026"));
    // The bounds: a year with none of its days in them is dimmed and takes no press, and the
    // arrows stop at the last page with one.
    assert!(disabled(&mut rt, "dp:cal:year:2019"));
    assert!(!disabled(&mut rt, "dp:cal:year:2020"));
    assert!(!rt.press_key("dp:cal:year:2019"));
    assert!(
        disabled(&mut rt, "dp:cal:prev"),
        "2004 – 2015 has no day in the bounds"
    );
    press(&mut rt, "dp:cal:next");
    assert!(disabled(&mut rt, "dp:cal:year:2032"));
    assert!(disabled(&mut rt, "dp:cal:next"));

    press(&mut rt, "dp:cal:year:2031");
    assert_eq!(rt.state().dp.level(), CalendarLevel::Months);
    assert!(!disabled(&mut rt, "dp:cal:month:6"));
    assert!(
        disabled(&mut rt, "dp:cal:month:7"),
        "July 2031 is past the last day"
    );
    press(&mut rt, "dp:cal:month:5");
    assert_eq!(rt.state().dp.level(), CalendarLevel::Days);
    assert!(
        rt.rect_of("dp:cal:2031-05-15").is_some(),
        "the days of May 2031"
    );
    assert!(
        rt.state().dp.is_open(),
        "a month picked is not a day picked"
    );
    assert_eq!(rt.state().dp.value(), DateValue::new(2026, 3, 24));
}

#[test]
fn the_keys_move_pick_turn_pages_and_go_back_a_level() {
    let mut rt = runtime();
    rt.update(|s, _| s.dp.toggle());
    rt.advance(1.0);
    press(&mut rt, "dp:cal:title");

    assert!(key(&mut rt, "ArrowRight"));
    assert!(key(&mut rt, "ArrowDown"));
    rt.advance(1.0);
    assert_eq!(focused(&rt), "dp:cal:month:7", "a cell on and a row down");
    assert!(key(&mut rt, "PageDown"));
    rt.advance(1.0);
    assert_eq!(common::node(&mut rt, "dp:cal:title")["name"], "2027");
    assert_eq!(focused(&rt), "dp:cal:month:7", "the same month a year on");
    // Past the end of the year, the arrows turn the page.
    for _ in 0..2 {
        assert!(key(&mut rt, "ArrowDown"));
        rt.advance(1.0);
    }
    assert_eq!(common::node(&mut rt, "dp:cal:title")["name"], "2028");
    assert_eq!(focused(&rt), "dp:cal:month:1");

    assert!(key(&mut rt, "Enter"));
    rt.advance(1.0);
    assert_eq!(rt.state().dp.level(), CalendarLevel::Days);
    assert_eq!(focused(&rt), "dp:cal:2028-01-01");
    // Days: Left and Right move a day, Up and Down a week, past the month turning it.
    assert!(key(&mut rt, "ArrowUp"));
    rt.advance(1.0);
    assert_eq!(focused(&rt), "dp:cal:2027-12-25");
    assert!(
        rt.rect_of("dp:cal:2027-12-01").is_some(),
        "December 2027 is shown"
    );

    press(&mut rt, "dp:cal:title");
    press(&mut rt, "dp:cal:title");
    assert_eq!(focused(&rt), "dp:cal:year:2027");
    assert!(key(&mut rt, "Escape"));
    rt.advance(1.0);
    assert_eq!(rt.state().dp.level(), CalendarLevel::Months);
    assert_eq!(focused(&rt), "dp:cal:month:12");
    assert!(key(&mut rt, "Escape"));
    rt.advance(1.0);
    assert_eq!(rt.state().dp.level(), CalendarLevel::Days);
    assert!(rt.state().dp.is_open(), "Escape goes back a level first");
    assert!(key(&mut rt, "Escape"));
    rt.advance(1.0);
    assert!(!rt.state().dp.is_open(), "then it closes the popover");

    // It opens again on the days.
    rt.update(|s, _| s.dp.toggle());
    rt.advance(1.0);
    assert_eq!(rt.state().dp.level(), CalendarLevel::Days);
}

#[test]
fn a_range_marks_its_months_and_years_like_its_days() {
    let mut rt = runtime();
    press(&mut rt, "dr:trigger");
    press(&mut rt, "dr:cal:title");
    assert_eq!(rt.state().rm.level(), CalendarLevel::Months);
    assert!(selected(&mut rt, "dr:cal:month:2"), "the start's month");
    assert!(selected(&mut rt, "dr:cal:month:5"), "the end's month");
    assert!(
        !selected(&mut rt, "dr:cal:month:3"),
        "inside the range, tinted only"
    );
    press(&mut rt, "dr:cal:title");
    assert!(selected(&mut rt, "dr:cal:year:2026"));
    press(&mut rt, "dr:cal:year:2024");
    press(&mut rt, "dr:cal:month:9");
    assert_eq!(rt.state().rm.level(), CalendarLevel::Days);
    press(&mut rt, "dr:cal:2024-09-03");
    press(&mut rt, "dr:cal:2024-09-05");
    assert_eq!(
        rt.state().range,
        DateRange::new(DateValue::new(2024, 9, 3), DateValue::new(2024, 9, 5))
    );
}

/// The box of the first month cell while the months come in, and once they have.
fn month_in(reduced: bool) -> (weft::Rect, weft::Rect) {
    let mut rt = runtime();
    rt.set_reduced_motion(reduced);
    rt.frame();
    assert!(rt.press_key("dr:trigger"));
    rt.advance(1.0);
    assert!(rt.press_key("dr:cal:title"));
    rt.advance(0.0);
    rt.advance(0.03);
    let early = common::rect(&mut rt, "dr:cal:month:1");
    rt.advance(1.0);
    assert!(!rt.is_animating(), "the switch settles");
    (early, common::rect(&mut rt, "dr:cal:month:1"))
}

#[test]
fn the_switch_between_levels_eases_and_stays_still_under_reduced_motion() {
    let (early, late) = month_in(false);
    assert!(
        early.w < late.w - 0.5,
        "the months grow in: {early:?} -> {late:?}"
    );
    let (early, late) = month_in(true);
    assert_eq!(early, late, "under reduced motion they do not move or grow");
}
