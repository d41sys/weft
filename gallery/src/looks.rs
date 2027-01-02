//! Holds every component to the design rules that a look at one page does not catch, on every
//! page of the gallery and in every popup its buttons open: measured on where things are, so a
//! new component is held to them by having a page.
//!
//! 1. A button at the end or the start of a row is as far from that side as from the top and
//!    the bottom.
//! 2. The line of an empty tick box stands 3:1 from what it is on.
//! 3. A text that is cut has a tooltip that says all of it.
//! 4. The light under the pointer slides between three or more items that are side by side: it
//!    slides from the one to the next (`Runtime::light_crosses`).
//! 5. A box in the corner of a frame is not rounder than the frame.

use std::collections::BTreeSet;
use std::fmt::Debug;
use std::sync::Mutex;

use weft::{Color, ColorExt, KeyEvent, Look, Runtime};

use crate::App;
use crate::catalog::{ENTRIES, Entry};
use crate::perf::{page, settle};

/// The rules at the top of this file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Rule {
    Uneven,
    Faint,
    Cut,
    Jumps,
    Rounder,
}
use Rule::{Cut, Faint, Jumps, Rounder, Uneven};

/// What breaks a rule: the page, the element's key (or the nearest one around it), the rule, and
/// what is wrong.
pub(crate) type Fault<R> = (&'static str, String, R, String);

/// What breaks a rule and is meant to: the page, the start of the element's key, the one rule it
/// may break, and why. One that no longer breaks it fails the test, so a list of them holds no
/// stale line.
pub(crate) type Meant<R> = (&'static str, &'static str, R, &'static str);

const MEANT: &[Meant<Rule>] = &[
    (
        "annunciator",
        "annunciator-alarms:ack-lt-310",
        Uneven,
        COLUMN,
    ),
    (
        "annunciator",
        "annunciator-alarms:ack-pt-101",
        Uneven,
        COLUMN,
    ),
    ("tokens", "tokens-parity-tok-", Uneven, COLUMN),
    ("boarding-pass", "pass", Faint, CUT_OUT),
    ("coupon", "spring", Faint, CUT_OUT),
    ("ticket-stub", "ticket", Faint, CUT_OUT),
    (
        "color-button",
        "color-button-accent",
        Faint,
        "a swatch as light as the page",
    ),
    (
        "contribution-calendar",
        "contribution-calendar-demo",
        Faint,
        "a day with nothing in it",
    ),
    ("order-tracker", "track:dot:", Faint, TO_COME),
    ("order-tracker", "track-down:dot:", Faint, TO_COME),
    (
        "scroll-timeline",
        "timeline",
        Faint,
        "a point on the line, not a control",
    ),
    ("engine-rich", "clamp-", Cut, CUTS),
    ("engine-rich", "end-clamped", Cut, CUTS),
    ("engine-rich", "nowrap", Cut, CUTS),
    ("text", "text-wrap", Cut, CUTS),
    (
        "answer-actions",
        "answer:",
        Jumps,
        "the thumb down is the thumb up turned round, button and all",
    ),
    (
        "log-viewer",
        "log-viewer-demo:copy:",
        Jumps,
        "on a line of an error, which has a colour of its own",
    ),
    (
        "calendar-schedule",
        "calendar-schedule-demo:slot:",
        Jumps,
        "it stops at the day of today, whose column has a tint of its own",
    ),
    (
        "cascader",
        "cascader-demo:opt:",
        Jumps,
        "each column is a list of its own: the light slides in it, not across",
    ),
    (
        "code-block",
        "code-block-select:gutter:",
        Jumps,
        "it slides down the numbers and down the lines, not across",
    ),
    (
        "diff",
        "diff-demo:",
        Jumps,
        "a line added or removed has a colour of its own",
    ),
    ("metric-grid", "metrics:", Jumps, CARDS),
    (
        "og-card",
        "og-card-size-",
        Cut,
        "a picture of a card, as a site shows it",
    ),
];

const COLUMN: &str = "a cell of a table: it lines up with the head of its column";
const CUT_OUT: &str = "the notch of a ticket, not a control";
const CUTS: &str = "the page shows how a text is cut";
const CARDS: &str = "each is in a card of its own, which would cover the light on its way";
const TO_COME: &str = "a step to come: its name is beside it, and it takes no press";

/// The most apart two gaps are and still read as one, in px.
const SAME: f32 = 0.6;

/// The most popups opened on a page: they are the same few components again after that.
const POPUPS: usize = 8;

/// The elements around `i`, the nearest first.
pub(crate) fn around(all: &[Look], i: usize) -> impl Iterator<Item = &Look> {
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

/// Rule 5: what is wrong with `i`, when it sits in a corner of the frame around it, a little way
/// from both sides of it. A circle or a pill is round as it is meant to be.
fn rounder(all: &[Look], i: usize) -> Option<String> {
    let seen = |l: &Look| l.fill.is_some() || l.hover_fill.is_some() || l.border.is_some();
    let b = &all[i];
    let half = |l: &Look| l.rect.w.min(l.rect.h) / 2.0;
    if !seen(b) || b.radius.iter().any(|r| *r > half(b) - SAME) {
        return None;
    }
    let frame = around(all, i).find(|l| seen(l))?;
    let (inner, outer) = (b.rect, frame.rect);
    let left = inner.x - outer.x;
    let right = outer.x + outer.w - inner.x - inner.w;
    let top = inner.y - outer.y;
    let bottom = outer.y + outer.h - inner.y - inner.h;
    [(left, top), (right, top), (right, bottom), (left, bottom)]
        .into_iter()
        .zip(b.radius.into_iter().zip(frame.radius))
        .find(|((across, down), (own, round))| {
            let near = |gap: &f32| (1.0..=8.0).contains(gap);
            near(across) && near(down) && *round > 0.0 && *own > round.min(half(frame)) + SAME
        })
        .map(|(_, (own, round))| format!("a corner of {own:.1} px inside one of {round:.1}"))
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

/// Whether `i` is an item the light is to slide to. One with a solid fill (a button that stands
/// out, a raised choice) is not: the fill is what it is. Nor is a handle between two items.
fn is_item(l: &Look) -> bool {
    let solid = l.fill.is_some_and(|c| c.a > 0.5) && !l.slides;
    l.hover_fill.is_some() && !l.handle && !l.leaving && !l.disabled && !solid
}

/// Whether the items `a` and `b` are side by side: of one height in a row, or of one width in a
/// column, with little room between them.
fn beside(a: &Look, b: &Look) -> bool {
    let (a, b) = (a.rect, b.rect);
    let near = |a: f32, len: f32, b: f32| (-SAME..=16.0).contains(&(b - a - len));
    let same = |a: f32, b: f32| (a - b).abs() < SAME;
    (same(a.y, b.y) && same(a.h, b.h) && near(a.x, a.w, b.x))
        || (same(a.x, b.x) && same(a.w, b.w) && near(a.y, a.h, b.y))
}

/// Items side by side, and each two of them that are next to each other.
pub(crate) type Run = (Vec<usize>, Vec<(usize, usize)>);

/// The items on the page that are side by side, two or more, a run at a time; with each two that
/// are next to each other.
pub(crate) fn runs(all: &[Look]) -> Vec<Run> {
    let items: Vec<usize> = (0..all.len()).filter(|&i| is_item(&all[i])).collect();
    // The box two items are in, at most three out from each.
    let near = |i: usize| {
        let up = std::iter::successors(all[i].parent, |&up| all[up].parent);
        up.take(3).collect::<Vec<_>>()
    };
    let mut run: Vec<usize> = (0..items.len()).collect();
    let mut pairs = Vec::new();
    for a in 0..items.len() {
        for b in 0..items.len() {
            let (i, j) = (items[a], items[b]);
            if !beside(&all[i], &all[j]) || !near(i).iter().any(|up| near(j).contains(up)) {
                continue;
            }
            pairs.push((a, i, j));
            if run[a] != run[b] {
                let (to, from) = (run[a].min(run[b]), run[a].max(run[b]));
                run.iter_mut().filter(|r| **r == from).for_each(|r| *r = to);
            }
        }
    }
    (0..items.len())
        .map(|first| {
            let of = (0..items.len()).filter(|&n| run[n] == first);
            let next = pairs.iter().filter(|(a, ..)| run[*a] == first);
            (
                of.map(|n| items[n]).collect::<Vec<_>>(),
                next.map(|&(_, i, j)| (i, j)).collect(),
            )
        })
        .filter(|(of, _)| of.len() > 1)
        .collect()
}

/// Rule 4: the items on the page that are three or more side by side where the light does not
/// slide from each to the next: the first of each run, with where it stops.
fn jumping(rt: &Runtime<App>, all: &[Look]) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    for (of, mut next) in runs(all) {
        next.retain(|&(i, j)| !rt.light_crosses(i, j));
        if let (3.., Some(&(i, j))) = (of.len(), next.first()) {
            let what = format!(
                "of {} items side by side, the light stops at {} places, as from {:?} to {:?}",
                of.len(),
                next.len(),
                all[i].key.as_deref().unwrap_or_default(),
                all[j].key.as_deref().unwrap_or_default(),
            );
            out.push((of[0], what));
        }
    }
    out
}

/// The key of `i`, or of the nearest around it that has one.
pub(crate) fn name(all: &[Look], i: usize) -> String {
    let own = all[i].key.clone();
    own.or_else(|| around(all, i).find_map(|l| l.key.clone()))
        .unwrap_or_default()
}

/// Adds what breaks a rule on the page `id` as it shows now.
fn check(id: &'static str, rt: &mut Runtime<App>, faults: &mut BTreeSet<Fault<Rule>>) {
    let all = rt.looks();
    for (i, what) in jumping(rt, &all) {
        faults.insert((id, name(&all, i), Jumps, what));
    }
    for i in 0..all.len() {
        if all[i].leaving {
            continue;
        }
        let cut = || {
            all[i]
                .cut
                .then(|| "its text is cut and nothing says the rest".to_string())
        };
        for (rule, what) in [
            (Uneven, uneven(&all, i)),
            (Faint, faint(&all, i)),
            (Cut, cut()),
            (Rounder, rounder(&all, i)),
        ] {
            let Some(what) = what else { continue };
            faults.insert((id, name(&all, i), rule, what));
        }
    }
}

/// Whether `i` is on `entry`'s page, not on what is around it.
pub(crate) fn is_on(entry: &Entry, all: &[Look], i: usize) -> bool {
    let page = |l: &Look| l.key.as_deref().and_then(|k| k.strip_prefix("page-")) == Some(entry.id);
    around(all, i).any(page)
}

/// The buttons on `entry`'s page that open a popup.
pub(crate) fn popups(entry: &Entry, all: &[Look]) -> Vec<String> {
    (0..all.len())
        .filter(|&i| all[i].opens && is_on(entry, all, i))
        .filter_map(|i| all[i].key.clone())
        .take(POPUPS)
        .collect()
}

/// Checks `entry`'s page at rest, then with each of its popups open.
fn hold(entry: &'static Entry, faults: &mut BTreeSet<Fault<Rule>>) {
    let mut rt = page(entry);
    check(entry.id, &mut rt, faults);
    for key in popups(entry, &rt.looks()) {
        if !rt.press_key(&key) {
            continue;
        }
        settle(&mut rt);
        check(entry.id, &mut rt, faults);
        rt.key_down(&KeyEvent::new("Escape"));
        settle(&mut rt);
    }
}

/// What `hold` finds on every page of the gallery.
fn on_every_page<F: Ord + Send>(hold: fn(&'static Entry, &mut BTreeSet<F>)) -> BTreeSet<F> {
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
    found.into_inner().expect("the faults")
}

/// Runs `hold` on every page of the gallery and fails for what breaks a rule and is not in
/// `meant`, and for what is in `meant` and breaks none.
pub(crate) fn sweep<R: Copy + Ord + Debug + Send + Sync>(
    hold: fn(&'static Entry, &mut BTreeSet<Fault<R>>),
    meant: &[Meant<R>],
) {
    let found = on_every_page(hold);
    let known = |(id, key, rule, _): &Fault<R>| {
        meant
            .iter()
            .position(|(page, start, may, _)| page == id && may == rule && key.starts_with(start))
    };
    let faults: Vec<String> = found
        .iter()
        .filter(|fault| known(fault).is_none())
        .map(|(id, key, rule, what)| format!("{id}: `{key}`: {rule:?}: {what}"))
        .collect();
    assert!(
        faults.is_empty(),
        "these break a design rule (see the top of the file of this test); fix the component, or \
         say in `MEANT` why it is right:\n{}",
        faults.join("\n")
    );
    let used: BTreeSet<usize> = found.iter().filter_map(known).collect();
    let stale: Vec<_> = (0..meant.len())
        .filter(|i| !used.contains(i))
        .map(|i| meant[i])
        .collect();
    assert!(
        stale.is_empty(),
        "nothing breaks a rule here any more; delete: {stale:?}"
    );
}

#[test]
fn every_component_keeps_the_design_rules() {
    sweep(hold, MEANT);
}

/// What on `entry`'s page runs past the side of a window as wide as a phone, a line for each.
fn hold_narrow(entry: &'static Entry, faults: &mut BTreeSet<String>) {
    const PHONE: f32 = 390.0;
    let mut rt = page(entry);
    rt.resize((PHONE, 900.0), 1.0);
    settle(&mut rt);
    let all = rt.looks();
    // The page is cut off at the side of the view it scrolls in. What a box around it cuts off
    // ends where that box does, short of there.
    let side = all
        .iter()
        .find(|l| l.key.as_deref() == Some("content-scroll"))
        .map_or(PHONE, |l| l.rect.right());
    let over =
        |l: &Look| l.shown.w > 0.0 && l.rect.right() > side + SAME && l.shown.right() > side - SAME;
    for i in 0..all.len() {
        // The boxes of the page only: the window itself is wider than the view in it.
        let mut on_page =
            around(&all, i).take_while(|l| l.key.as_deref() != Some("content-scroll"));
        if over(&all[i]) && is_on(entry, &all, i) && !on_page.any(over) {
            let (key, rect) = (name(&all, i), all[i].rect);
            let element = match all[i].key {
                Some(_) => format!("`{key}`"),
                None => format!("an element with no key, in `{key}`"),
            };
            faults.insert(format!(
                "{}: {element}: {:.1} px over (it is {:.1} px wide and starts at {:.1})",
                entry.id,
                rect.right() - side,
                rect.w,
                rect.x,
            ));
        }
    }
}

#[test]
fn no_page_runs_past_the_side_of_a_phone() {
    let over = on_every_page(hold_narrow);
    assert!(
        over.is_empty(),
        "these run past the right side of a window 390 px wide; make them narrower, wrap them, or \
         let them scroll in a box of their own:\n{}",
        over.into_iter().collect::<Vec<_>>().join("\n")
    );
}
