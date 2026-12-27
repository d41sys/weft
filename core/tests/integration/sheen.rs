//! A text's sheen (`El::text_sheen` moved by `Transition::sweep`): the words are drawn once, in
//! a layer a band of light is masked over; the band runs along the laid-out lines where they
//! are drawn (aligned to the centre or the end, right to left, wrapped), stands still under
//! reduced motion, and asks for no frame while the words are out of sight.

use weft_core::motion::Motion;
use weft_core::{BlendMode, Cx, El, Rect, Repeat, Runtime, TextAlign, Transition, col, el, text};
use weft_gfx::{Cmd, Paint};

struct Ui {
    words: &'static str,
    align: TextAlign,
    /// How far down the scroll view the words are.
    below: f32,
    /// The width of the text's box; narrow enough wraps the words.
    width: f32,
}

impl Default for Ui {
    fn default() -> Self {
        Ui {
            words: "Working on it",
            align: TextAlign::Start,
            below: 0.0,
            width: 300.0,
        }
    }
}

const BAND: f32 = 40.0;

fn view(s: &Ui, _: &Cx) -> El<Ui> {
    col().key("root").size(400.0, 200.0).child(
        col()
            .key("list")
            .size(400.0, 200.0)
            .scroll_y()
            .child(el().w(10.0).h(s.below))
            .child(
                text(s.words)
                    .key("sheen")
                    .w(s.width)
                    .font_size(16.0)
                    .text_align(s.align)
                    .text_sheen(0.5, BAND)
                    .enter(
                        Transition::new(Motion::linear(1.0).repeat(Repeat::Forever, false))
                            .sweep(-0.5),
                    ),
            )
            .child(el().w(10.0).h(2000.0)),
    )
}

fn runtime(ui: Ui, reduced: bool) -> Runtime<Ui> {
    let mut rt = Runtime::new(ui, view, (400.0, 200.0), 1.0, false);
    rt.set_reduced_motion(reduced);
    rt.frame();
    rt
}

/// What one frame draws of the sheen.
struct Drawn {
    /// How many texts the frame draws.
    texts: usize,
    /// Where each line's glyphs are, in window space.
    lines: Vec<(f32, f32)>,
    /// The layer that holds the words.
    layer: Option<Rect>,
    /// The middle of the band on each line, in window space.
    bands: Vec<f32>,
    /// What the mask covers.
    masks: Vec<Rect>,
}

fn drawn(rt: &mut Runtime<Ui>) -> Drawn {
    let list = rt.frame();
    let mut out = Drawn {
        texts: 0,
        lines: Vec::new(),
        layer: None,
        bands: Vec::new(),
        masks: Vec::new(),
    };
    let mut in_mask = false;
    for (i, c) in list.cmds.iter().enumerate() {
        match c {
            Cmd::Text { origin, layout, .. } => {
                out.texts += 1;
                out.lines = layout
                    .lines
                    .iter()
                    .map(|l| (origin.x + l.x, origin.x + l.x + l.width))
                    .collect();
                if let Some(Cmd::PushLayer(l)) = i.checked_sub(1).map(|j| &list.cmds[j]) {
                    out.layer = Some(l.bounds);
                }
            }
            Cmd::PushLayer(l) if l.blend == BlendMode::DestinationIn => in_mask = true,
            Cmd::PopLayer => in_mask = false,
            Cmd::Rect {
                rect,
                paint: Paint::Linear { start, end, .. },
                ..
            } if in_mask => {
                out.bands.push((start.x + end.x) / 2.0);
                out.masks.push(*rect);
            }
            _ => {}
        }
    }
    out
}

fn step(rt: &mut Runtime<Ui>, seconds: f32) {
    rt.advance(seconds);
    rt.frame();
}

/// The layer holds every line's glyphs, and the mask stays in the layer.
fn holds_the_words(d: &Drawn) {
    let layer = d.layer.expect("the words are in a layer of their own");
    assert!(!d.lines.is_empty());
    for m in &d.masks {
        assert!(
            m.x >= layer.x && m.y >= layer.y && m.x + m.w <= layer.x + layer.w + 1e-3,
            "the mask {m:?} stays in the layer {layer:?}"
        );
    }
    for &(x0, x1) in &d.lines {
        assert!(
            layer.x <= x0 && x1 <= layer.x + layer.w,
            "the layer {layer:?} holds the line {x0}..{x1}"
        );
    }
}

#[test]
fn the_words_are_drawn_once_and_the_band_runs_across_them() {
    let mut rt = runtime(Ui::default(), false);
    let first = drawn(&mut rt);
    assert_eq!(first.texts, 1, "one text, not a second copy for the light");
    holds_the_words(&first);
    assert_eq!(first.bands.len(), 1, "one line, one band");

    let (x0, x1) = first.lines[0];
    let mut seen = vec![first.bands[0]];
    for _ in 0..12 {
        step(&mut rt, 0.08);
        let d = drawn(&mut rt);
        assert_eq!(d.texts, 1);
        holds_the_words(&d);
        let at = d.bands[0];
        // Between passes it rests before the start, half a pass's length away at most.
        let rest = (x1 - x0 + BAND) * 0.5 + BAND / 2.0;
        assert!(
            at >= x0 - rest - 1.0 && at <= x1 + BAND / 2.0 + 1.0,
            "the band {at} stays on its run along the words {x0}..{x1}"
        );
        seen.push(at);
    }
    assert!(rt.is_animating(), "the band goes on");
    let (lo, hi) = seen
        .iter()
        .fold((f32::MAX, f32::MIN), |(a, b), &x| (a.min(x), b.max(x)));
    assert!(hi - lo > (x1 - x0) * 0.5, "the band moves along the words");
    assert!(
        seen.iter().any(|&x| x > x0 && x < x1),
        "it crosses the words"
    );
}

#[test]
fn under_reduced_motion_the_band_holds_still() {
    let mut rt = runtime(Ui::default(), true);
    let first = drawn(&mut rt);
    assert_eq!(first.texts, 1);
    let (_, x1) = first.lines[0];
    assert!(first.bands[0] >= x1, "it rests past the end of the words");
    for _ in 0..6 {
        step(&mut rt, 0.1);
        assert_eq!(drawn(&mut rt).bands, first.bands, "it does not move");
    }
    assert!(!rt.is_animating(), "and asks for no frame");
}

#[test]
fn out_of_sight_it_asks_for_no_frame() {
    let mut rt = runtime(
        Ui {
            below: 1000.0,
            ..Ui::default()
        },
        false,
    );
    step(&mut rt, 1.0 / 60.0);
    assert!(!rt.is_animating(), "scrolled out of view, nothing moves");
    assert!(rt.scroll_by("list", 0.0, 1000.0));
    step(&mut rt, 1.0 / 60.0);
    assert!(rt.is_animating(), "back in view, the band goes on");
}

/// Where the band is on each frame of a pass, as a share of the way along the line.
fn shares(rt: &mut Runtime<Ui>) -> Vec<f32> {
    (0..12)
        .map(|_| {
            step(rt, 0.08);
            let d = drawn(rt);
            let (x0, x1) = d.lines[0];
            (d.bands[0] - x0) / (x1 - x0)
        })
        .collect()
}

#[test]
fn a_line_aligned_to_the_centre_or_the_end_is_held_and_crossed_where_it_is_drawn() {
    for align in [TextAlign::Center, TextAlign::End] {
        let mut rt = runtime(
            Ui {
                align,
                ..Ui::default()
            },
            false,
        );
        let d = drawn(&mut rt);
        assert!(
            d.lines[0].0 > 20.0,
            "{align:?}: the line starts past the box's start"
        );
        holds_the_words(&d);
        let s = shares(&mut rt);
        assert!(
            s.iter().any(|&f| f > 0.0 && f < 1.0),
            "{align:?}: the band crosses the line where it is drawn: {s:?}"
        );
    }
}

#[test]
fn a_right_to_left_line_is_held_and_crossed_from_its_right() {
    let mut rt = runtime(
        Ui {
            words: "שלום עולם, עובדים על זה",
            ..Ui::default()
        },
        false,
    );
    let d = drawn(&mut rt);
    assert!(
        d.lines[0].0 > 20.0,
        "the line sits at the box's right: {:?}",
        d.lines
    );
    holds_the_words(&d);
    // Away at its start, the band is just past the line's right; it then moves left.
    let s = shares(&mut rt);
    let first_in = s
        .iter()
        .position(|&f| f > 0.0 && f < 1.0)
        .expect("the band crosses the line");
    let later = s[first_in..]
        .iter()
        .take_while(|&&f| f > 0.0 && f < 1.0)
        .copied()
        .collect::<Vec<_>>();
    assert!(
        later.windows(2).all(|w| w[1] <= w[0]),
        "it runs from right to left: {s:?}"
    );
}

#[test]
fn wrapped_words_are_lit_one_line_after_the_other() {
    let mut rt = runtime(
        Ui {
            words: "Working on the layout of a long line that wraps",
            width: 140.0,
            ..Ui::default()
        },
        false,
    );
    let d = drawn(&mut rt);
    assert!(d.lines.len() >= 2, "the words wrap");
    assert_eq!(d.texts, 1);
    assert_eq!(d.bands.len(), d.lines.len(), "a band's place on every line");
    holds_the_words(&d);
    // The band is on the first line before it is on the second.
    let mut on = Vec::new();
    for _ in 0..30 {
        step(&mut rt, 0.03);
        let d = drawn(&mut rt);
        let lit = d
            .lines
            .iter()
            .zip(&d.bands)
            .position(|(&(x0, x1), &b)| b > x0 && b < x1);
        if let Some(line) = lit {
            on.push(line);
        }
    }
    assert!(
        on.contains(&0) && on.contains(&1),
        "both lines are crossed: {on:?}"
    );
    let first_second = on.iter().position(|&l| l == 1).unwrap();
    assert!(
        on[..first_second].contains(&0),
        "the first line before the second: {on:?}"
    );
}

#[test]
fn wrapped_right_to_left_words_are_lit_from_the_right_one_line_after_the_other() {
    let mut rt = runtime(
        Ui {
            words: "שלום עולם, עובדים על הפריסה של שורה ארוכה שנשברת",
            width: 140.0,
            ..Ui::default()
        },
        false,
    );
    let d = drawn(&mut rt);
    assert!(d.lines.len() >= 2, "the words wrap: {:?}", d.lines);
    assert_eq!(d.texts, 1);
    assert_eq!(d.bands.len(), d.lines.len(), "a band's place on every line");
    holds_the_words(&d);
    // Where the band is on each line it lights, frame by frame.
    let mut on: Vec<(usize, f32)> = Vec::new();
    for _ in 0..40 {
        step(&mut rt, 0.025);
        let d = drawn(&mut rt);
        if let Some((line, &b)) = d
            .bands
            .iter()
            .enumerate()
            .find(|&(i, &b)| b > d.lines[i].0 && b < d.lines[i].1)
        {
            on.push((line, b));
        }
    }
    assert!(
        on.iter().any(|&(l, _)| l == 0) && on.iter().any(|&(l, _)| l == 1),
        "both lines are crossed: {on:?}"
    );
    let first_second = on.iter().position(|&(l, _)| l == 1).unwrap();
    assert!(
        on[..first_second].iter().any(|&(l, _)| l == 0),
        "the first line before the second: {on:?}"
    );
    // On each line the band moves from the right to the left.
    for line in [0, 1] {
        let xs: Vec<f32> = on
            .iter()
            .filter(|&&(l, _)| l == line)
            .map(|&(_, b)| b)
            .collect();
        assert!(
            xs.windows(2).all(|w| w[1] <= w[0]),
            "line {line} is crossed from its right: {xs:?}"
        );
    }
}
