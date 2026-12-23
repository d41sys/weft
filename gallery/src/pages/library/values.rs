//! The pages of the kit's `values`: values as people read them: a time ago, a file size, a price,
//! a change, a shortened name.

use weft::{Align, Cx, El, col, row, wrap_row};
use weft_kit::{
    Button, Countdown, CountdownModel, Delta, DeltaLabels, DurationText, FileSize, FileUnits,
    HashAddress, Measure, MiddleTruncate, NameList, NameListLabels, PluralWords, Price,
    RollingNumber, Slider, SliderModel, StatNumber, TimeAgo, TimeAgoLabels, TimeUnits, TypeSize,
};

use crate::App;
use crate::doc::{DocPage, Example, note, say};

const NOW: i64 = 1_800_000_000;

/// The demo models of these pages.
pub struct State {
    elapsed: i64,
    copied: bool,
    width: SliderModel,
    count: f64,
    previous: f64,
    left: CountdownModel,
}

impl Default for State {
    fn default() -> Self {
        State {
            elapsed: 0,
            copied: false,
            width: SliderModel::new(360.0),
            count: 1284.0,
            previous: 1284.0,
            left: CountdownModel::new(2.0 * 86_400.0 + 4.0 * 3600.0 + 12.0 * 60.0 + 9.0),
        }
    }
}

fn state(s: &mut App) -> &mut State {
    &mut s.library.values
}

fn ago_labels() -> TimeAgoLabels {
    let unit = |u: &str| PluralWords::new(format!("{{n}} {u}"), format!("{{n}} {u}s"));
    TimeAgoLabels {
        now: "just now".into(),
        ago: "{span} ago".into(),
        ahead: "in {span}".into(),
        minutes: unit("minute"),
        hours: unit("hour"),
        days: unit("day"),
        weeks: unit("week"),
        months: unit("month"),
        years: unit("year"),
    }
}

fn time_units() -> TimeUnits {
    TimeUnits::new("d", "h", "m", "s")
}

fn delta_labels() -> DeltaLabels {
    DeltaLabels::new("Up", "Down", "No change")
}

/// Rows of a name and a value, the names in one column.
fn table(cx: &Cx, rows: Vec<(&str, El<App>)>) -> El<App> {
    col()
        .w_full()
        .gap(10.0)
        .children(rows.into_iter().enumerate().map(|(i, (name, value))| {
            row()
                .w_full()
                .gap(16.0)
                .align(Align::Center)
                .child(
                    weft_kit::Text::new(name)
                        .ink(weft_kit::TextInk::Muted)
                        .build(cx)
                        .key(format!("name-{i}"))
                        .w(160.0)
                        .shrink(0.0),
                )
                .child(value)
        }))
}

fn button(cx: &Cx, key: &str, words: &str, f: fn(&mut App)) -> El<App> {
    Button::new(key.to_owned(), words)
        .on_press(move |s: &mut App, _| f(s))
        .build(cx)
}

fn ago(s: &App, cx: &Cx) -> DocPage {
    let d = &s.library.values;
    let labels = ago_labels();
    let now = NOW + d.elapsed;
    let at = |key: &str, at: i64| {
        TimeAgo::new(key.to_owned(), at, now, &labels)
            .exact("18 March 2026, 14:05")
            .build(cx)
    };
    let demo = col()
        .w_full()
        .gap(16.0)
        .child(table(
            cx,
            vec![
                ("Saved", at("ago-saved", NOW - 12)),
                ("Commented", at("ago-comment", NOW - 7 * 60)),
                ("Deployed", at("ago-deploy", NOW - 5 * 3600)),
                ("Opened", at("ago-open", NOW - 3 * 86_400)),
                ("Renews", at("ago-renew", NOW + 40 * 86_400)),
            ],
        ))
        .child(row().child(button(cx, "ago-later", "An hour later", |s| {
            state(s).elapsed += 3600;
        })));
    DocPage::of("time-ago").example(
        Example::new("ago-card", "Past and to come", demo)
            .description("next_change() tells the app when to give a new time.")
            .code("let ago = TimeAgo::new(\"saved\", saved_at, now, &labels);\nlet wake_in = ago.next_change();\nago.build(cx)"),
    )
}

fn size(_s: &App, cx: &Cx) -> DocPage {
    let units = FileUnits::new(["B", "KB", "MB", "GB", "TB"]);
    let binary = FileUnits::new(["B", "KiB", "MiB", "GiB", "TiB"]);
    let one = |key: &str, n: u64| FileSize::new(key.to_owned(), n, &units).build(cx);
    let demo = table(
        cx,
        vec![
            ("Note", one("size-a", 812)),
            ("Photo", one("size-b", 3_480_000)),
            ("Video", one("size-c", 1_260_000_000)),
            (
                "In steps of 1024",
                FileSize::new("size-d", 1_260_000_000, &binary)
                    .binary(true)
                    .build(cx),
            ),
        ],
    );
    DocPage::of("file-size").example(
        Example::new("size-card", "Sizes", demo)
            .code("FileSize::new(\"size\", file.len, &FileUnits::new([\"B\", \"KB\", \"MB\", \"GB\", \"TB\"]))\n    .build(cx)"),
    )
}

fn duration(_s: &App, cx: &Cx) -> DocPage {
    let units = time_units();
    let one = |key: &str, n: u64| DurationText::new(key.to_owned(), n, &units).build(cx);
    let demo = table(
        cx,
        vec![
            ("Build", one("duration-a", 48)),
            ("Meeting", one("duration-b", 5040)),
            ("Uptime", one("duration-c", 1_321_200)),
        ],
    );
    DocPage::of("duration-text").example(
        Example::new("duration-card", "The two largest units", demo)
            .code("DurationText::new(\"took\", 5040, &TimeUnits::new(\"d\", \"h\", \"m\", \"s\")).build(cx)"),
    )
}

fn measure(_s: &App, cx: &Cx) -> DocPage {
    let demo = wrap_row()
        .w_full()
        .gap(32.0)
        .align(Align::End)
        .child(Measure::new("measure-a", 21.4, "°C").decimals(1).build(cx))
        .child(Measure::new("measure-b", 1013.0, "hPa").build(cx))
        .child(
            Measure::new("measure-c", 8.2, "km")
                .decimals(1)
                .size(TypeSize::Xl)
                .build(cx),
        )
        .child(
            Measure::new("measure-d", f64::NAN, "ms")
                .size(TypeSize::Sm)
                .build(cx),
        );
    DocPage::of("measure").example(
        Example::new("measure-card", "Number and unit", demo)
            .description("A value that is not a number shows a dash.")
            .code("Measure::new(\"temp\", 21.4, \"°C\").decimals(1).build(cx)"),
    )
}

fn price(_s: &App, cx: &Cx) -> DocPage {
    let demo = col()
        .w_full()
        .gap(16.0)
        .align(Align::Start)
        .child(Price::new("price-a", 1200, "$").per("/ month").build(cx))
        .child(
            Price::new("price-b", 8900, "$")
                .was(12_900, "was")
                .per("/ year")
                .build(cx),
        )
        .child(
            Price::new("price-c", 2450, "€")
                .currency_after(true)
                .size(TypeSize::Lg)
                .build(cx),
        )
        .child(
            Price::new("price-d", 320_000, "¥")
                .exponent(0)
                .size(TypeSize::Md)
                .build(cx),
        );
    DocPage::of("price").example(
        Example::new("price-card", "Prices", demo)
            .description("Amounts are given in the smallest unit of the currency.")
            .code(
                "Price::new(\"plan\", 8900, \"$\").was(12_900, \"was\").per(\"/ year\").build(cx)",
            ),
    )
}

fn delta(s: &App, cx: &Cx) -> DocPage {
    let d = &s.library.values;
    let labels = delta_labels();
    let change = d.count - d.previous;
    let demo = col()
        .w_full()
        .gap(16.0)
        .child(table(
            cx,
            vec![
                (
                    "Revenue",
                    Delta::new("delta-up", 12.4, &labels).suffix("%").build(cx),
                ),
                (
                    "Churn",
                    Delta::new("delta-down", -0.8, &labels)
                        .suffix("%")
                        .down_is_good(true)
                        .build(cx),
                ),
                (
                    "Errors",
                    Delta::new("delta-bad", 3.0, &labels)
                        .decimals(0)
                        .down_is_good(true)
                        .build(cx),
                ),
                (
                    "Seats",
                    Delta::new("delta-flat", 0.0, &labels).decimals(0).build(cx),
                ),
                (
                    "Live change",
                    Delta::new("delta-live", change, &labels)
                        .decimals(0)
                        .build(cx),
                ),
            ],
        ))
        .child(steps(cx));
    DocPage::of("delta").example(
        Example::new("delta-card", "Up, down and flat", demo)
            .description("The tone says whether it is good, the arrow which way it went.")
            .code(
                "Delta::new(\"churn\", -0.8, &labels).suffix(\"%\").down_is_good(true).build(cx)",
            ),
    )
}

fn steps(cx: &Cx) -> El<App> {
    fn move_by(s: &mut App, by: f64) {
        let d = state(s);
        d.previous = d.count;
        d.count += by;
        let now = d.count;
        say(s, "count", format!("Now {now}"));
    }
    row()
        .gap(8.0)
        .child(button(cx, "count-up", "Add 1", |s| move_by(s, 1.0)))
        .child(button(cx, "count-jump", "Add 729", |s| move_by(s, 729.0)))
        .child(button(cx, "count-down", "Take 35", |s| move_by(s, -35.0)))
}

fn rolling(s: &App, cx: &Cx) -> DocPage {
    let d = &s.library.values;
    let demo = col()
        .w_full()
        .gap(16.0)
        .align(Align::Start)
        .child(
            RollingNumber::new("rolling", d.count)
                .since(d.previous)
                .size(TypeSize::Xl)
                .build(cx),
        )
        .child(
            RollingNumber::new("rolling-money", d.count * 1.25)
                .since(d.previous * 1.25)
                .prefix("$")
                .decimals(2)
                .build(cx),
        )
        .child(steps(cx))
        .child(note(s, cx, "count", "Now 1284"));
    DocPage::of("rolling-number").example(
        Example::new("rolling-card", "Only what changed rolls", demo)
            .code("RollingNumber::new(\"total\", s.total).since(s.previous).prefix(\"$\").decimals(2).build(cx)"),
    )
}

fn stat(s: &App, cx: &Cx) -> DocPage {
    let d = &s.library.values;
    let labels = delta_labels();
    let change = d.count - d.previous;
    let demo = col()
        .w_full()
        .gap(20.0)
        .child(
            wrap_row()
                .w_full()
                .gap(48.0)
                .child(
                    StatNumber::new("stat-users", "Active people", d.count)
                        .number(|n| n.since(d.previous))
                        .delta(Delta::new("stat-users-delta", change, &labels).decimals(0))
                        .caption("Since the last step")
                        .build(cx),
                )
                .child(
                    StatNumber::new("stat-uptime", "Uptime", 99.98)
                        .number(|n| n.decimals(2).suffix("%"))
                        .caption("Last 30 days")
                        .build(cx),
                ),
        )
        .child(steps(cx));
    DocPage::of("stat-number").example(
        Example::new("stat-card-demo", "Figures that matter", demo)
            .code("StatNumber::new(\"users\", \"Active people\", 1284.0)\n    .delta(Delta::new(\"change\", 12.0, &labels))\n    .caption(\"Since last week\")\n    .build(cx)"),
    )
}

fn countdown(s: &App, cx: &Cx) -> DocPage {
    let d = &s.library.values;
    let demo = col()
        .w_full()
        .gap(16.0)
        .align(Align::Start)
        .child(
            Countdown::new("left", "Offer ends in", &d.left, &time_units())
                .bind(|s: &mut App| &mut state(s).left)
                .on_complete(|s: &mut App, _| say(s, "left", "Time is up"))
                .size(TypeSize::Xl)
                .build(cx),
        )
        .child(button(cx, "left-short", "Three seconds left", |s| {
            state(s).left.set(3.0);
        }))
        .child(note(s, cx, "left", "Counting"));
    DocPage::of("countdown").example(
        Example::new("countdown-card", "Time left", demo)
            .code("Countdown::new(\"left\", \"Ends in\", &s.left, &units)\n    .bind(|s| &mut s.left)\n    .build(cx)"),
    )
}

fn truncate(s: &App, cx: &Cx) -> DocPage {
    let d = &s.library.values;
    let width = d.width.value() as f32;
    let demo = col()
        .w_full()
        .gap(12.0)
        .child(
            Slider::new("cut-width", "Width of the box")
                .range(160.0, 520.0)
                .bind(&d.width, |s: &mut App| &mut state(s).width)
                .build(cx)
                .w(240.0),
        )
        .child(
            col()
                .key("cut-box")
                .w(width)
                .gap(8.0)
                .child(
                    MiddleTruncate::new(
                        "cut-path",
                        "/projects/atlas/reports/2026/quarterly/revenue-summary-final.pdf",
                    )
                    .keep_end(13)
                    .build(cx),
                )
                .child(MiddleTruncate::new("cut-short", "notes.txt").build(cx))
                .child(
                    MiddleTruncate::new(
                        "cut-mono",
                        "9f2c4a1e7b8d0c35a6e41f9027bd5c8e13a7f4d2b09c6e58",
                    )
                    .mono(true)
                    .build(cx),
                ),
        );
    DocPage::of("middle-truncate").example(
        Example::new("cut-card", "Follows the width", demo)
            .description("The start and the end stay; hover for the whole value.")
            .code("MiddleTruncate::new(\"path\", path).keep_end(12).build(cx)"),
    )
}

fn hash(s: &App, cx: &Cx) -> DocPage {
    let d = &s.library.values;
    let demo = col()
        .gap(12.0)
        .align(Align::Start)
        .child(
            HashAddress::new(
                "hash",
                "0x71c7656ec7ab88b098defb751b7401b5f6d8976f",
                "Copy address",
                d.copied,
            )
            .on_copy(|s: &mut App, _| {
                state(s).copied = true;
                say(s, "hash", "Copied");
            })
            .build(cx),
        )
        .child(note(s, cx, "hash", "Not copied"));
    DocPage::of("hash-address").example(
        Example::new("hash-card", "Two ends and a copy", demo)
            .code("HashAddress::new(\"tx\", hash, \"Copy\", s.copied)\n    .on_copy(|s, _| s.copied = true)\n    .build(cx)"),
    )
}

fn names(_s: &App, cx: &Cx) -> DocPage {
    let labels = NameListLabels {
        comma: ", ".into(),
        and: " and ".into(),
        others: PluralWords::new("{n} other", "{n} others"),
    };
    let one = |key: &str, names: &[&str]| {
        NameList::new(key.to_owned(), names.iter().copied(), &labels).build(cx)
    };
    let demo = table(
        cx,
        vec![
            ("One", one("names-a", &["Ana Silva"])),
            ("Two", one("names-b", &["Ana Silva", "Ben Okafor"])),
            (
                "Many",
                one(
                    "names-c",
                    &[
                        "Ana Silva",
                        "Ben Okafor",
                        "Chi Tran",
                        "Dana Levy",
                        "Emil Berg",
                    ],
                ),
            ),
        ],
    );
    DocPage::of("name-list").example(
        Example::new("names-card", "A few names, the rest counted", demo)
            .code("NameList::new(\"readers\", names, &labels).max(2).build(cx)"),
    )
}

/// The page of the entry `id`, or `None` for one that is not here.
pub fn page(id: &str, s: &App, cx: &Cx) -> Option<El<App>> {
    let page = match id {
        "time-ago" => ago(s, cx),
        "file-size" => size(s, cx),
        "duration-text" => duration(s, cx),
        "measure" => measure(s, cx),
        "price" => price(s, cx),
        "delta" => delta(s, cx),
        "middle-truncate" => truncate(s, cx),
        "hash-address" => hash(s, cx),
        "name-list" => names(s, cx),
        "rolling-number" => rolling(s, cx),
        "countdown" => countdown(s, cx),
        "stat-number" => stat(s, cx),
        _ => return None,
    };
    Some(page.build(s, cx))
}

/// What the page of `id` puts over the window.
pub fn overlays(_id: &str, _s: &App, _cx: &Cx) -> Vec<El<App>> {
    Vec::new()
}
