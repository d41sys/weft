//! Holds every component to the rules of how it answers a hand, on every page of the gallery and
//! in every popup its buttons open: measured frame by frame, as `looks` measures a page at rest.
//!
//! 1. As the pointer goes from one item to the next, each of the two goes from the look it had to
//!    the look it gets, and shows no other on the way: a chosen row is not bare for a moment, nor
//!    under its own fill and the light at once.
//! 2. What is not under the pointer stays where it is, and as large as it is.
//! 3. What folds open and shut takes its room little by little, both ways, and what is around it
//!    does not go back and forth.
//!
//! Only plain fills are looked at for the first: not pictures, gradients, lines or words.

use std::collections::{BTreeSet, HashMap};
use std::hash::{DefaultHasher, Hash, Hasher};

use weft::{KeyEvent, Look, Point, Projective, Rect, Runtime};
use weft_gfx::{Cmd, DisplayList, Paint};

use crate::App;
use crate::catalog::Entry;
use crate::looks::{Fault, Meant, is_on, name, popups, runs, sweep};
use crate::perf::{page, settle};
use Rule::{Blinks, Shifts, Snaps};

/// The rules at the top of this file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Rule {
    Blinks,
    Shifts,
    Snaps,
}

const MEANT: &[Meant<Rule>] = &[
    (
        "interactive-grid",
        "interactive-grid-demo:g:",
        Shifts,
        "the example names the cell under the pointer above the grid, in words of its own width",
    ),
    (
        "mega-menu",
        "mega-menu-nav:trigger:",
        Shifts,
        "a section opens under the pointer, and its panel takes its room in the page",
    ),
    (
        "tilt-fx",
        "tilt-card-",
        Shifts,
        "the card leans to the pointer, and its spotlight goes with it",
    ),
    ("weather-fx", "weather-fx-", Shifts, "it rains by itself"),
];

const STEP: f32 = 1.0 / 60.0;

/// The frames a light is given to get to an item. A tooltip takes longer to come.
const LIT: usize = 16;

/// How far past its place and back a thing may go as what is above it opens and shuts at once.
const NUDGE: f32 = 4.0;

/// The frames a fold is given to open or shut.
const FOLDED: usize = 40;

/// How far out of the way between its two looks a fill may be, of 255: the light is of one colour
/// while it is on two items, which is up to 3 off where theirs are far apart.
const SEEN: f32 = 4.0;

/// The most a thing moves by itself and is still where it was, in px.
const STILL: f32 = 0.5;

/// The runs of items, the single ones and the folds that are tried on a page or in a popup: they
/// are the same few components again after that.
const TRIED: usize = 6;

/// An element, told by its key and where it is in the tree, as its place in the list changes.
type Id = u64;

fn ids(all: &[Look]) -> Vec<Id> {
    let mut kids: HashMap<Option<usize>, usize> = HashMap::new();
    let mut out: Vec<Id> = Vec::with_capacity(all.len());
    for l in all {
        let nth = kids.entry(l.parent).or_default();
        *nth += 1;
        let own = l.key.as_deref().ok_or(*nth);
        let mut h = DefaultHasher::new();
        (l.parent.map(|up| out[up]), own).hash(&mut h);
        out.push(h.finish());
    }
    out
}

fn places(rt: &mut Runtime<App>, part: fn(&Look) -> Rect) -> HashMap<Id, Rect> {
    let all = rt.looks();
    ids(&all).into_iter().zip(all.iter().map(part)).collect()
}

/// Where it is, seen or not.
const WHOLE: fn(&Look) -> Rect = |l| l.rect;

fn holds(r: Rect, p: Point) -> bool {
    p.x >= r.x && p.x < r.x + r.w && p.y >= r.y && p.y < r.y + r.h
}

/// The mean colour of the plain fills drawn in `r`, of 255.
fn shade(list: &DisplayList, r: Rect) -> [f32; 3] {
    const ACROSS: usize = 12;
    // The fills as the window has them: a layer may be drawn at another size or place, as a
    // device that is made to fit is.
    let mut fills = Vec::new();
    let mut layers = vec![(Projective::IDENTITY, 1.0)];
    let mut clips = vec![r];
    for cmd in &list.cmds {
        let (to_window, opacity) = layers[layers.len() - 1];
        let seen = clips[clips.len() - 1];
        let cut = |rect: &Rect| to_window.map_rect(rect).intersect(&seen);
        match cmd {
            Cmd::PushClip { rect, .. } => clips.push(cut(rect)),
            Cmd::PopClip => _ = clips.pop(),
            Cmd::PushLayer(l) => {
                layers.push((l.transform.then(&to_window), opacity * l.opacity));
            }
            Cmd::PopLayer => _ = layers.pop(),
            Cmd::Rect {
                rect,
                paint: Paint::Solid(c),
                ..
            } => {
                let rect = cut(rect);
                if rect.w > 0.0 && rect.h > 0.0 {
                    fills.push((rect, *c, c.a * opacity));
                }
            }
            _ => {}
        }
    }
    let part = |n: usize| (n as f32 + 0.5) / ACROSS as f32;
    let mut sum = [0.0; 3];
    for n in 0..ACROSS * ACROSS {
        let p = Point::new(r.x + r.w * part(n % ACROSS), r.y + r.h * part(n / ACROSS));
        let mut at = [list.clear.r, list.clear.g, list.clear.b];
        for (_, c, a) in fills.iter().filter(|(rect, ..)| holds(*rect, p)) {
            for (at, to) in at.iter_mut().zip([c.r, c.g, c.b]) {
                *at += (to - *at) * a;
            }
        }
        for (sum, at) in sum.iter_mut().zip(at) {
            *sum += at * 255.0 / (ACROSS * ACROSS) as f32;
        }
    }
    sum
}

fn frames(rt: &mut Runtime<App>, count: usize) {
    for _ in 0..count {
        rt.advance(STEP);
        rt.frame();
    }
}

fn point_at(rt: &mut Runtime<App>, r: Rect) {
    rt.pointer_move(r.x + r.w / 2.0, r.y + r.h / 2.0);
}

fn point_away(rt: &mut Runtime<App>) {
    rt.pointer_leave();
    settle(rt);
}

/// Something is drawn for it: it is not only the room around others.
fn drawn(l: &Look) -> bool {
    !l.holds || l.fill.is_some() || l.border.is_some()
}

/// Rule 1: what is wrong as the pointer goes from the item at `a` to the one at `b`.
fn blinks(rt: &mut Runtime<App>, a: Rect, b: Rect) -> Option<String> {
    point_away(rt);
    point_at(rt, a);
    frames(rt, LIT);
    let mut seen = vec![[a, b].map(|r| shade(rt.frame(), r))];
    point_at(rt, b);
    for _ in 0..LIT {
        frames(rt, 1);
        seen.push([a, b].map(|r| shade(rt.frame(), r)));
    }
    let (first, last) = (seen[0], seen[seen.len() - 1]);
    ["it leaves", "it comes to"]
        .into_iter()
        .enumerate()
        .find_map(|(which, item)| {
            let (from, to) = (first[which], last[which]);
            let out = |c: usize, at: f32| (from[c].min(to[c]) - at).max(at - from[c].max(to[c]));
            let (c, worst) = (0..3)
                .flat_map(|c| seen.iter().map(move |s| (c, s[which][c])))
                .max_by(|x, y| out(x.0, x.1).total_cmp(&out(y.0, y.1)))?;
            (out(c, worst) > SEEN).then(|| {
                format!(
                    "as the light slides on, the item {item} goes from {:.0} to {:.0} by way of \
                     {worst:.0}",
                    from[c], to[c]
                )
            })
        })
}

/// It is another size where it was, from its start, its middle or its end: a mark that lights
/// up, or a word that is written bolder. What is pushed along moves with all three.
fn swells(a: &Rect, b: &Rect) -> bool {
    let kept = |a: f32, len: f32, b: f32, other: f32| {
        [0.0, 0.5, 1.0]
            .iter()
            .any(|part| (a + len * part - b - other * part).abs() < STILL)
    };
    kept(a.x, a.w, b.x, b.w) && kept(a.y, a.h, b.y, b.h)
}

/// How far apart the sides of two boxes are, at most.
fn apart(a: &Rect, b: &Rect) -> f32 {
    [a.x - b.x, a.y - b.y, a.w - b.w, a.h - b.h]
        .into_iter()
        .map(f32::abs)
        .fold(0.0, f32::max)
}

/// Rule 2: what moves as the pointer comes to the element `item`, and is back once it left. What
/// moves by itself is not where it was the second time, and does not count.
fn shifts(rt: &mut Runtime<App>, item: Id, at: Rect) -> Option<String> {
    let mut known: Option<HashMap<Id, Rect>> = None;
    for _ in 0..2 {
        point_away(rt);
        let rest = places(rt, WHOLE);
        point_at(rt, at);
        frames(rt, LIT);
        let all = rt.looks();
        let own = ids(&all);
        let inside = |i: usize| {
            std::iter::successors(Some(i), |&at| all[at].parent).any(|at| own[at] == item)
        };
        let mut moved = HashMap::new();
        for i in (0..all.len()).filter(|&i| drawn(&all[i]) && !inside(i) && !all[i].leaving) {
            let Some(was) = rest.get(&own[i]) else {
                continue;
            };
            if !all[i].holds && swells(was, &all[i].rect) {
                continue;
            }
            let same = |k: &HashMap<Id, Rect>| {
                k.get(&own[i])
                    .is_some_and(|r| apart(r, &all[i].rect) < STILL)
            };
            if apart(was, &all[i].rect) > STILL && known.as_ref().is_none_or(same) {
                moved.insert(own[i], all[i].rect);
            }
        }
        point_away(rt);
        let back = places(rt, WHOLE);
        moved.retain(|id, _| back.get(id).is_some_and(|r| apart(r, &rest[id]) < STILL));
        if moved.is_empty() {
            return None;
        }
        // The innermost says the most.
        if known.is_some() {
            let i = (0..all.len())
                .rev()
                .find(|&i| moved.contains_key(&own[i]))?;
            let (was, is) = (rest[&own[i]], all[i].rect);
            return Some(format!(
                "under the pointer it moves {} others, as {:?} by {:.1} px to a place {:.0} by \
                 {:.0} px",
                moved.len(),
                name(&all, i),
                apart(&was, &is),
                is.w,
                is.h
            ));
        }
        known = Some(moved);
    }
    None
}

/// Rule 3: what is wrong as the button `key` is pressed, for something to fold open or shut.
///
/// What is cut off where it is does not count, as of a list laid out whole in a box that grows;
/// nor what comes in at an edge in a few steps, being on a longer way.
fn snaps(rt: &mut Runtime<App>, key: &str) -> Option<String> {
    let now = |rt: &mut Runtime<App>| [places(rt, WHOLE), places(rt, |l| l.shown)];
    point_away(rt);
    let mut seen = vec![now(rt)];
    if !rt.press_key(key) {
        return None;
    }
    for _ in 0..FOLDED {
        frames(rt, 1);
        seen.push(now(rt));
    }
    let all = rt.looks();
    let own = ids(&all);
    let mut worst: Option<(f32, String)> = None;
    for (i, id) in own.iter().enumerate().filter(|(i, _)| drawn(&all[*i])) {
        for side in [|r: &Rect| r.y, |r: &Rect| r.h] {
            let at: Option<Vec<[f32; 2]>> = seen
                .iter()
                .map(|[whole, shown]| Some([side(whole.get(id)?), side(shown.get(id)?)]))
                .collect();
            let Some(at) = at else { continue };
            let whole = (at[at.len() - 1][0] - at[0][0]).abs();
            if whole < 8.0 {
                continue;
            }
            let steps = at
                .windows(2)
                .map(|w| (w[1][0] - w[0][0]).abs().min((w[1][1] - w[0][1]).abs()));
            let (most, way) = steps.fold((0.0_f32, 0.0), |(most, way), s| (most.max(s), way + s));
            let what = if most > whole * 0.6 {
                format!("{most:.0} of {whole:.0} px in one frame")
            } else if way > whole * 1.2 && way - whole > 2.0 * NUDGE {
                format!("{way:.0} px back and forth to get {whole:.0} px on")
            } else {
                continue;
            };
            if worst.as_ref().is_none_or(|(w, _)| most > *w) {
                worst = Some((most, format!("{:?} goes {what}", name(&all, i))));
            }
        }
    }
    worst.map(|(_, what)| what)
}

/// Whether an element is one to try.
type Tried<'a> = dyn Fn(&[Look], &[Id], usize) -> bool + 'a;

/// Adds what breaks a rule among the elements `ours` says are to be tried, as they show now.
fn check(
    id: &'static str,
    rt: &mut Runtime<App>,
    ours: &Tried<'_>,
    faults: &mut BTreeSet<Fault<Rule>>,
) {
    point_away(rt);
    let all = rt.looks();
    let own = ids(&all);
    let window = rt.frame().size;
    let window = Rect::new(0.0, 0.0, window.w, window.h);
    let tried = |i: usize| {
        let r = all[i].rect;
        let middle = Point::new(r.x + r.w / 2.0, r.y + r.h / 2.0);
        r.w > 0.0 && holds(window, middle) && ours(&all, &own, i)
    };
    // The code under each example is the gallery's, and folds the same on every page.
    let own_code = |i: usize| {
        all[i]
            .key
            .as_deref()
            .is_some_and(|k| k.ends_with(":code:header"))
    };
    let mut alone: Vec<usize> = (0..all.len())
        .filter(|&i| all[i].hover_fill.is_some() && !all[i].disabled && !own_code(i) && tried(i))
        .collect();
    let mut many = 0;
    for (of, mut next) in runs(&all) {
        // One in the other (a handle in a head) is not next to it.
        let nested = |i: usize, j: usize| {
            std::iter::successors(Some(i), |&at| all[at].parent).any(|at| at == j)
        };
        next.retain(|&(i, j)| tried(i) && tried(j) && !nested(i, j) && !nested(j, i));
        // Of a run its first stands for all, and a chosen one is where it goes wrong.
        alone.retain(|i| !of[1..].contains(i));
        let chosen = next
            .iter()
            .find(|&&(i, j)| all[i].fill.is_some() != all[j].fill.is_some());
        let Some(&(i, j)) = chosen.or(next.first()) else {
            continue;
        };
        many += 1;
        if many > TRIED {
            continue;
        }
        for (from, to) in [(i, j), (j, i)] {
            if let Some(what) = blinks(rt, all[from].rect, all[to].rect) {
                faults.insert((id, name(&all, from), Blinks, what));
            }
        }
    }
    for i in alone.into_iter().take(TRIED) {
        if let Some(what) = shifts(rt, own[i], all[i].rect) {
            faults.insert((id, name(&all, i), Shifts, what));
        }
    }
    let folds = (0..all.len()).filter(|&i| all[i].folds.is_some() && !own_code(i) && tried(i));
    let keys: Vec<String> = folds
        .filter_map(|i| all[i].key.clone())
        .take(TRIED)
        .collect();
    for key in keys {
        for _ in 0..2 {
            if let Some(what) = snaps(rt, &key) {
                faults.insert((id, key.clone(), Snaps, what));
            }
        }
    }
    point_away(rt);
}

/// Checks `entry`'s page, then each of its popups.
fn hold(entry: &'static Entry, faults: &mut BTreeSet<Fault<Rule>>) {
    let mut rt = page(entry);
    let on_page = |all: &[Look], _: &[Id], i: usize| is_on(entry, all, i);
    check(entry.id, &mut rt, &on_page, faults);
    let mut rt = page(entry);
    for key in popups(entry, &rt.looks()) {
        let before = places(&mut rt, WHOLE);
        if !rt.press_key(&key) {
            continue;
        }
        settle(&mut rt);
        let new = |_: &[Look], own: &[Id], i: usize| !before.contains_key(&own[i]);
        check(entry.id, &mut rt, &new, faults);
        rt.key_down(&KeyEvent::new("Escape"));
        settle(&mut rt);
    }
}

#[test]
fn every_component_answers_a_hand_smoothly() {
    sweep(hold, MEANT);
}
