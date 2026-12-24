//! Holds every component to the design rules that a look at one page does not catch, on every
//! page of the gallery and in every popup its buttons open: measured on where things are, so a
//! new component is held to them by having a page.
//!
//! 1. A button at the end or the start of a row is as far from that side as from the top and
//!    the bottom.
//! 2. The line of an empty tick box stands 3:1 from what it is on.
//! 3. A text that is cut has a tooltip that says all of it.

use std::collections::BTreeSet;
use std::sync::Mutex;

use weft::{Color, ColorExt, KeyEvent, Look, Runtime};

use crate::App;
use crate::catalog::{ENTRIES, Entry};
use crate::perf::{page, settle};

/// What breaks a rule and is meant to: the page, the start of the element's key, and why. One
/// that breaks no rule any more fails the test, so the list holds no stale line.
const MEANT: &[(&str, &str, &str)] = &[
    ("annunciator", "annunciator-alarms:ack-", COLUMN),
    ("tokens", "tokens-parity-tok-", COLUMN),
    ("boarding-pass", "pass", CUT_OUT),
    ("coupon", "spring", CUT_OUT),
    ("ticket-stub", "ticket", CUT_OUT),
    (
        "color-button",
        "color-button-accent",
        "a swatch as light as the page",
    ),
    (
        "contribution-calendar",
        "contribution-calendar-demo",
        "a day with nothing in it",
    ),
    (
        "order-tracker",
        "track",
        "a step to come: its name is beside it, and it takes no press",
    ),
    (
        "pull-cord",
        "lamp:cord:0",
        "the knob of a cord that is drawn",
    ),
    (
        "scroll-timeline",
        "timeline",
        "a point on the line, not a control",
    ),
    ("engine-rich", "clamp-", CUTS),
    ("engine-rich", "end-clamped", CUTS),
    ("engine-rich", "nowrap", CUTS),
    ("text", "text-wrap", CUTS),
    (
        "og-card",
        "og-card-size-",
        "a picture of a card, as a site shows it",
    ),
];

const COLUMN: &str = "a cell of a table: it lines up with the head of its column";
const CUT_OUT: &str = "the notch of a ticket, not a control";
const CUTS: &str = "the page shows how a text is cut";

/// The most apart two gaps are and still read as one, in px.
const SAME: f32 = 0.6;

/// The most popups opened on a page: they are the same few components again after that.
const POPUPS: usize = 8;

/// The elements around `i`, the nearest first.
fn around(all: &[Look], i: usize) -> impl Iterator<Item = &Look> {
    std::iter::successors(all[i].parent, |&up| all[up].parent).map(|up| &all[up])
}

/// Rule 1: what is wrong with the room round the button `b`.
fn uneven(all: &[Look], i: usize) -> Option<String> {
    let b = &all[i];
    b.hover_fill?;
    let row = around(all, i)
        .find(|l| l.fill.is_some() || l.hover_fill.is_some() || l.border.is_some())?;
    let (inner, outer) = (b.rect, row.rect);
    let top = inner.y - outer.y;
    let bottom = outer.y + outer.h - inner.y - inner.h;
    // One line of a row or a bar with a button in its middle.
    if inner.h > 34.0 || inner.w <= 0.0 || !(0.0..=10.0).contains(&top) {
        return None;
    }
    if (top - bottom).abs() > 1.0 {
        return None;
    }
    let start = inner.x - outer.x;
    let end = outer.x + outer.w - inner.x - inner.w;
    [("before", start), ("after", end)]
        .into_iter()
        // Further in it is not at that side.
        .find(|(_, gap)| (0.0..=14.0).contains(gap) && (gap - top).abs() > SAME)
        .map(|(side, gap)| format!("{gap:.1} px {side} it, {top:.1} px above it"))
}

/// Rule 2: what is wrong with `i`, when it is an empty tick box or radio dot.
fn faint(all: &[Look], i: usize) -> Option<String> {
    let b = &all[i];
    let (_, line) = b.border?;
    let square = (12.0..=22.0).contains(&b.rect.w) && (b.rect.w - b.rect.h).abs() < SAME;
    if !square || b.holds {
        return None;
    }
    let on = around(all, i)
        .find_map(|l| l.fill.filter(|c| c.a > 0.9))
        .unwrap_or(Color::WHITE);
    let laid = |c: Color| on.lerp(c.with_alpha(1.0), c.a);
    // One with a colour of its own (a swatch) is seen by it.
    if b.fill.is_some_and(|c| laid(c).contrast(on) > 1.2) {
        return None;
    }
    let seen = laid(line).contrast(on);
    (seen < 3.0).then(|| format!("its line stands {seen:.1}:1 from what it is on"))
}

/// Adds what breaks a rule on the page `id` as it shows now.
fn check(
    id: &'static str,
    rt: &mut Runtime<App>,
    faults: &mut BTreeSet<(&'static str, String, String)>,
) {
    let all = rt.looks();
    for i in 0..all.len() {
        if all[i].leaving {
            continue;
        }
        let cut = || {
            all[i]
                .cut
                .then(|| "its text is cut and nothing says the rest".to_string())
        };
        for what in [uneven(&all, i), faint(&all, i), cut()]
            .into_iter()
            .flatten()
        {
            let key = all[i]
                .key
                .clone()
                .or_else(|| around(&all, i).find_map(|l| l.key.clone()))
                .unwrap_or_default();
            faults.insert((id, key, what));
        }
    }
}

/// Checks `entry`'s page at rest, then with each of its popups open.
fn hold(entry: &'static Entry, faults: &mut BTreeSet<(&'static str, String, String)>) {
    let mut rt = page(entry);
    check(entry.id, &mut rt, faults);
    let own = format!("page-{}", entry.id);
    let looks = rt.looks();
    let popups: Vec<String> = (0..looks.len())
        .filter(|&i| looks[i].opens && around(&looks, i).any(|l| l.key.as_deref() == Some(&own)))
        .filter_map(|i| looks[i].key.clone())
        .take(POPUPS)
        .collect();
    for key in popups {
        if !rt.press_key(&key) {
            continue;
        }
        settle(&mut rt);
        check(entry.id, &mut rt, faults);
        rt.key_down(&KeyEvent::new("Escape"));
        settle(&mut rt);
    }
}

#[test]
fn every_component_keeps_the_design_rules() {
    let queue = Mutex::new(ENTRIES.iter());
    let found = Mutex::new(BTreeSet::new());
    let workers = std::thread::available_parallelism().map_or(4, |n| n.get().min(8));
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                loop {
                    let next = queue.lock().expect("the queue").next();
                    let Some(entry) = next else { break };
                    let mut faults = BTreeSet::new();
                    hold(entry, &mut faults);
                    found.lock().expect("the faults").append(&mut faults);
                }
            });
        }
    });
    let found = found.into_inner().expect("the faults");
    let meant = |id: &str, key: &str| {
        MEANT
            .iter()
            .position(|(page, start, _)| *page == id && key.starts_with(start))
    };
    let faults: Vec<String> = found
        .iter()
        .filter(|(id, key, _)| meant(id, key).is_none())
        .map(|(id, key, what)| format!("{id}: `{key}`: {what}"))
        .collect();
    assert!(
        faults.is_empty(),
        "these break a design rule (see the top of this file); fix the component, or say in \
         `MEANT` why it is right:\n{}",
        faults.join("\n")
    );
    let used: BTreeSet<usize> = found
        .iter()
        .filter_map(|(id, key, _)| meant(id, key))
        .collect();
    let stale: Vec<_> = (0..MEANT.len())
        .filter(|i| !used.contains(i))
        .map(|i| MEANT[i])
        .collect();
    assert!(
        stale.is_empty(),
        "nothing breaks a rule here any more; delete: {stale:?}"
    );
}
