//! The parts of `values`: what a person sees and can do with them.

use crate::common;

use weft::{Cx, El, Runtime, col};
use weft_kit::{
    AgoUnit, Countdown, CountdownModel, Delta, DeltaLabels, FileSize, FileUnits, Measure,
    MiddleTruncate, NameList, NameListLabels, PluralWords, Price, RollingNumber, TimeAgo,
    TimeAgoLabels, TimeUnits, Trend, file_size_parts, shorten_middle, split_minor, time_ago,
    time_ago_next_change,
};

const NOW: i64 = 1_800_000_000;

#[test]
fn the_arithmetic_takes_the_ends_of_its_types() {
    assert_eq!(time_ago(NOW - 7 * 60, NOW), (AgoUnit::Minutes, 7, false));
    assert_eq!(time_ago(NOW + 3600, NOW), (AgoUnit::Hours, 1, true));
    time_ago(i64::MIN, i64::MAX);
    time_ago_next_change(i64::MAX, i64::MIN);
    assert_eq!(file_size_parts(999, false).1, 0);
    assert_eq!(file_size_parts(1_000_000, false).1, 2);
    file_size_parts(u64::MAX, true);
    assert_eq!(split_minor(-5, 2), (true, 0, "05".to_owned()));
    assert_eq!(split_minor(1200, 0), (false, 1200, String::new()));
    split_minor(i64::MIN, u32::MAX);
    assert_eq!(shorten_middle("short", 6, 4), "short");
    assert_eq!(shorten_middle("ααααββββγγγγ", 2, 2), "αα…γγ");
    shorten_middle("abc", usize::MAX, usize::MAX);
    assert_eq!(Trend::of(f64::NAN, 1), Trend::Flat);
    assert_eq!(Trend::of(0.04, 1), Trend::Flat);
    assert_eq!(Trend::of(-0.06, 1), Trend::Down);
}

struct Ui {
    left: CountdownModel,
    done: u32,
}

fn view(s: &Ui, cx: &Cx) -> El<Ui> {
    let plural = |u: &str| PluralWords::new(format!("{{n}} {u}"), format!("{{n}} {u}s"));
    let ago = TimeAgoLabels {
        now: "now".into(),
        ago: "{span} ago".into(),
        ahead: "in {span}".into(),
        minutes: plural("minute"),
        hours: plural("hour"),
        days: plural("day"),
        weeks: plural("week"),
        months: plural("month"),
        years: plural("year"),
    };
    let names = NameListLabels {
        comma: ", ".into(),
        and: " and ".into(),
        others: PluralWords::new("{n} other", "{n} others"),
    };
    let delta = DeltaLabels::new("Up", "Down", "Same");
    col()
        .size(600.0, 900.0)
        .gap(8.0)
        .child(TimeAgo::new("ago", NOW - 60, NOW, &ago).build(cx))
        .child(
            FileSize::new(
                "size",
                3_480_000,
                &FileUnits::new(["B", "KB", "MB", "GB", "TB"]),
            )
            .build(cx),
        )
        .child(Measure::new("measure", f64::INFINITY, "km").build(cx))
        .child(Price::new("price", 8900, "$").was(12_900, "was").build(cx))
        .child(Delta::new("delta", -35.0, &delta).decimals(0).build(cx))
        .child(RollingNumber::new("roll", 1284.0).build(cx))
        .child(MiddleTruncate::new("cut", "/a/very/long/path/to/a/file.txt").build(cx))
        .child(NameList::new("names", ["Ana", "Ben", "Chi", "Dee"], &names).build(cx))
        .child(NameList::new("nobody", Vec::<String>::new(), &names).build(cx))
        .child(
            Countdown::new(
                "left",
                "Ends in",
                &s.left,
                &TimeUnits::new("d", "h", "m", "s"),
            )
            .bind(|s: &mut Ui| &mut s.left)
            .on_complete(|s: &mut Ui, _| s.done += 1)
            .build(cx),
        )
}

fn runtime() -> Runtime<Ui> {
    let mut rt = Runtime::new(
        Ui {
            left: CountdownModel::new(2.0),
            done: 0,
        },
        view,
        (600.0, 900.0),
        1.0,
        false,
    );
    rt.frame();
    rt
}

#[test]
fn tools_read_each_value_as_one_sentence() {
    let mut rt = runtime();
    for (key, words) in [
        ("ago", "1 minute ago"),
        ("size", "3.5 MB"),
        ("price", "$89.00, was $129.00"),
        ("delta", "Down 35"),
        ("roll", "1284"),
        ("cut", "/a/very/long/path/to/a/file.txt"),
        ("names", "Ana, Ben, Chi and Dee"),
    ] {
        assert_eq!(common::node(&mut rt, key)["name"], words, "{key}");
    }
    assert_eq!(common::node(&mut rt, "names:others")["name"], "2 others");
}

#[test]
fn a_countdown_ends_once() {
    let mut rt = runtime();
    for _ in 0..6 {
        rt.advance(1.1);
        rt.frame();
    }
    assert_eq!(rt.state().done, 1);
}
