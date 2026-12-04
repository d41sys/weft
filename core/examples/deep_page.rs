//! How long a frame takes on a page that is deep and wide, with no window: 40 stacks of cards
//! each nested 12 deep, about 4000 elements, in a page that scrolls.
//!
//! ```text
//! cargo run -p weft --release --example deep_page
//! ```
//!
//! It prints one line of JSON: for each thing done to the page, the median time in ms of the
//! view, the reconcile and the layout (`*_layout_ms`, up to the places of every element) and
//! of the whole frame with the display list (`*_frame_ms`), and how many times layout ran in all.

use std::time::Instant;

use weft_core::{Align, Color, Cx, El, Runtime, col, row, text};

const STACKS: usize = 40;
const DEPTH: usize = 12;
const FRAMES: usize = 150;

#[derive(Default)]
struct Page {
    /// Counted up by the tick: the text of one element changes.
    ticks: u32,
    /// A row is in the middle of the page when this is odd.
    extra: u32,
    /// The width of the page; 0 is the default 900.
    width: f32,
}

fn card(s: &Page, stack: usize, level: usize) -> El<Page> {
    let mut c = col()
        .key(format!("card-{stack}-{level}"))
        .pad(6.0)
        .gap(4.0)
        .fill(Color::new(0.97, 0.97, 0.98, 1.0))
        .radius(6.0)
        .child(
            row()
                .gap(6.0)
                .align(Align::Center)
                .child(text(format!("Stack {stack}, level {level}")).weight(600))
                .child(
                    text("A line of words long enough to wrap in a narrow card, now and then")
                        .font_size(13.0),
                ),
        );
    if stack == 0 && level == 0 {
        c = c.child(text(format!("ticks: {}", s.ticks)).key("ticks"));
    }
    if stack == STACKS / 2 && level == 0 && s.extra % 2 == 1 {
        c = c.child(text("An extra row in the middle of the page").key("extra"));
    }
    if level + 1 < DEPTH {
        c = c.child(card(s, stack, level + 1));
    }
    c
}

fn view(s: &Page, _: &Cx) -> El<Page> {
    let mut stacks = col().gap(8.0).pad(8.0);
    for i in 0..STACKS {
        stacks = stacks.child(card(s, i, 0));
    }
    let width = if s.width > 0.0 { s.width } else { 900.0 };
    col()
        .child(stacks.scroll_y().key("page").w(width))
        .fill(Color::WHITE)
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).expect("times are numbers"));
    v[v.len() / 2]
}

/// Runs `change` then `settle` on the runtime `FRAMES` times, and returns the median ms.
fn time(
    rt: &mut Runtime<Page>,
    mut change: impl FnMut(&mut Runtime<Page>, usize),
    mut settle: impl FnMut(&mut Runtime<Page>),
) -> f64 {
    let mut ms = Vec::new();
    for i in 0..FRAMES {
        change(rt, i);
        let t = Instant::now();
        settle(rt);
        ms.push(t.elapsed().as_secs_f64() * 1000.0);
    }
    median(ms)
}

fn main() {
    let mut rt = Runtime::new(Page::default(), view, (900.0, 700.0), 1.0, false);
    rt.frame();
    let alive = rt.stats().elements_alive;
    let mut out = vec![("elements".to_string(), alive as f64)];

    let layout = |rt: &mut Runtime<Page>| {
        rt.rect_of("ticks");
    };
    let frame = |rt: &mut Runtime<Page>| {
        rt.frame();
    };
    let tick = |rt: &mut Runtime<Page>, _| {
        rt.update(|s, _| s.ticks += 1);
    };
    let toggle = |rt: &mut Runtime<Page>, _| {
        rt.update(|s, _| s.extra += 1);
    };
    let resize = |rt: &mut Runtime<Page>, i: usize| {
        rt.update(|s, _| s.width = 900.0 + (i % 2) as f32 * 40.0);
    };
    let hover = |rt: &mut Runtime<Page>, i: usize| {
        rt.pointer_move(20.0 + (i % 40) as f32 * 20.0, 40.0 + (i % 17) as f32 * 30.0);
    };

    for (name, change) in [
        ("tick", &tick as &dyn Fn(&mut Runtime<Page>, usize)),
        ("insert", &toggle),
        ("resize", &resize),
        ("hover", &hover),
    ] {
        let a = time(&mut rt, change, layout);
        let b = time(&mut rt, change, frame);
        out.push((format!("{name}_layout_ms"), a));
        out.push((format!("{name}_frame_ms"), b));
    }
    out.push(("layouts_run".to_string(), rt.stats().layouts_run as f64));
    out.push(("texts_shaped".to_string(), rt.stats().texts_shaped as f64));
    let body: Vec<String> = out.iter().map(|(k, v)| format!("\"{k}\":{v:.3}")).collect();
    println!("{{{}}}", body.join(","));
}
