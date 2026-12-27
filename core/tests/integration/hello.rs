//! The core with no window: layout, presses, wrapped text, the tree and a picture.

use std::collections::HashSet;

use serde_json::Value;
use weft_core::{Align, Color, Cx, El, Justify, Role, Runtime, Shadow, col, el, row, text};

const RED: Color = Color::new(0.9, 0.1, 0.1, 1.0);
const BLUE: Color = Color::new(0.1, 0.2, 0.9, 1.0);

struct Toggle {
    on: bool,
    presses: u32,
}

fn toggle_view(s: &Toggle, _: &Cx) -> El<Toggle> {
    col()
        .pad(20.0)
        .gap(10.0)
        .child(text("Heading").key("heading"))
        .child(
            row()
                .key("switch")
                .role(Role::Switch)
                .label(if s.on { "on" } else { "off" })
                .checked(s.on)
                .size(50.0, 30.0)
                .pad(3.0)
                .radius(15.0)
                .fill(if s.on { BLUE } else { RED })
                .align(Align::Center)
                .justify(if s.on { Justify::End } else { Justify::Start })
                .on_press(|s: &mut Toggle| {
                    s.on = !s.on;
                    s.presses += 1;
                })
                .child(
                    el().key("knob")
                        .size(24.0, 24.0)
                        .radius(12.0)
                        .fill(Color::WHITE),
                ),
        )
}

fn toggle() -> Runtime<Toggle> {
    Runtime::new(
        Toggle {
            on: false,
            presses: 0,
        },
        toggle_view,
        (400.0, 300.0),
        1.0,
        false,
    )
}

/// The first node in the tree dump with this key.
fn find<'a>(node: &'a Value, key: &str) -> Option<&'a Value> {
    if node["key"] == key {
        return Some(node);
    }
    node["children"]
        .as_array()?
        .iter()
        .find_map(|c| find(c, key))
}

#[test]
fn row_with_two_growing_children_splits_the_width() {
    fn plain(_: &(), _: &Cx) -> El<()> {
        row()
            .child(el().key("a").grow(1.0))
            .child(el().key("b").grow(1.0))
    }
    let mut rt = Runtime::new((), plain, (400.0, 300.0), 1.0, false);
    let a = rt.rect_of("a").expect("a is placed");
    let b = rt.rect_of("b").expect("b is placed");
    assert_eq!((a.x, a.w), (0.0, 200.0));
    assert_eq!((b.x, b.w), (200.0, 200.0));
    assert_eq!(a.h, 300.0, "children stretch across the row");

    fn spaced(_: &(), _: &Cx) -> El<()> {
        row()
            .pad(20.0)
            .gap(10.0)
            .child(el().key("a").grow(1.0))
            .child(el().key("b").grow(1.0))
    }
    let mut rt = Runtime::new((), spaced, (400.0, 300.0), 1.0, false);
    let a = rt.rect_of("a").unwrap();
    let b = rt.rect_of("b").unwrap();
    // (400 - 2 * 20 padding - 10 gap) / 2
    assert_eq!((a.x, a.w), (20.0, 175.0));
    assert_eq!((b.x, b.w), (205.0, 175.0));
}

#[test]
fn grow_shares_the_free_space_by_factor() {
    fn view(_: &(), _: &Cx) -> El<()> {
        row()
            .child(el().key("a").grow(1.0))
            .child(el().key("b").grow(3.0))
            .child(el().key("c").w(100.0))
    }
    let mut rt = Runtime::new((), view, (400.0, 100.0), 1.0, false);
    assert_eq!(rt.rect_of("a").unwrap().w, 75.0);
    assert_eq!(rt.rect_of("b").unwrap().w, 225.0);
    assert_eq!(rt.rect_of("c").unwrap().w, 100.0);
}

#[test]
fn absolute_children_sit_at_their_edges() {
    fn view(_: &(), _: &Cx) -> El<()> {
        el().child(
            el().key("corner")
                .absolute()
                .right(10.0)
                .bottom(20.0)
                .size(30.0, 40.0),
        )
    }
    let mut rt = Runtime::new((), view, (400.0, 300.0), 1.0, false);
    let r = rt.rect_of("corner").unwrap();
    assert_eq!((r.x, r.y, r.w, r.h), (360.0, 240.0, 30.0, 40.0));
}

#[test]
fn absolute_children_of_a_nested_box_sit_at_its_edges_not_the_windows() {
    fn view(_: &(), _: &Cx) -> El<()> {
        col().pad(10.0).child(
            col().key("well").pad(5.0).h(100.0).child(
                el().key("corner")
                    .absolute()
                    .right(8.0)
                    .bottom(8.0)
                    .size(40.0, 24.0),
            ),
        )
    }
    let mut rt = Runtime::new((), view, (400.0, 300.0), 1.0, false);
    let well = rt.rect_of("well").unwrap();
    let r = rt.rect_of("corner").unwrap();
    assert_eq!(
        (r.right(), r.bottom()),
        (well.right() - 8.0, well.bottom() - 8.0)
    );
}

#[test]
fn pressing_the_switch_by_key_flips_state_and_the_tree() {
    let mut rt = toggle();
    let before = rt.tree();
    let sw = find(&before, "switch").expect("switch in the tree");
    assert_eq!(sw["role"], "switch");
    assert_eq!(sw["label"], "off");
    assert_eq!(sw["checked"], false);
    let knob_before = rt.rect_of("knob").unwrap();

    assert!(rt.press_key("switch"));
    assert!(rt.state().on);
    assert!(rt.is_dirty());

    let after = rt.tree();
    let sw = find(&after, "switch").unwrap();
    assert_eq!(sw["label"], "on");
    assert_eq!(sw["checked"], true);
    let knob_after = rt.rect_of("knob").unwrap();
    assert!(
        knob_after.x > knob_before.x + 10.0,
        "the knob moved to the other side"
    );

    assert!(!rt.press_key("no such key"));
    assert!(
        !rt.press_key("heading"),
        "an element without a handler has nothing to press"
    );
    assert_eq!(rt.state().presses, 1);
}

#[test]
fn press_at_runs_the_deepest_handler_and_nothing_else() {
    let mut rt = toggle();
    let sw = rt.rect_of("switch").unwrap();

    // Outside every handler: the page, the heading.
    assert!(!rt.press_at(390.0, 290.0));
    let h = rt.rect_of("heading").unwrap();
    assert!(!rt.press_at(h.x + 2.0, h.y + 2.0));
    assert_eq!(rt.state().presses, 0);
    assert!(!rt.state().on);

    // On the knob, which has no handler of its own: the switch's runs.
    let knob = rt.rect_of("knob").unwrap().center();
    assert!(rt.press_at(knob.x, knob.y));
    assert!(rt.state().on);

    // Just outside the switch's box.
    assert!(!rt.press_at(sw.right() + 1.0, sw.y + 1.0));
    assert_eq!(rt.state().presses, 1);
}

#[test]
fn long_text_wraps_to_the_width_it_gets() {
    struct Words;
    fn view(_: &Words, _: &Cx) -> El<Words> {
        col().pad(10.0).gap(10.0).child(
            col().w(200.0).child(text("Short").key("one")).child(
                text(
                    "A long paragraph of words that cannot possibly fit on one line \
                         of two hundred logical pixels.",
                )
                .key("para"),
            ),
        )
    }
    let mut rt = Runtime::new(Words, view, (400.0, 600.0), 1.0, false);
    let one = rt.rect_of("one").unwrap();
    let para = rt.rect_of("para").unwrap();
    assert!(one.h > 0.0, "a line has a height");
    assert!(
        para.h > one.h * 1.5,
        "the paragraph is taller than one line: {} vs {}",
        para.h,
        one.h
    );
    assert!(
        para.w <= 200.0 + 0.01,
        "it wraps inside the column: {}",
        para.w
    );

    // The paragraph drawn is the paragraph measured: several lines, none wider than the box.
    let list = rt.frame().clone();
    let layouts: Vec<_> = list
        .cmds
        .iter()
        .filter_map(|c| match c {
            weft_gfx::Cmd::Text { layout, .. } => Some(layout.clone()),
            _ => None,
        })
        .collect();
    let lines = layouts.iter().map(|l| l.lines.len()).max().unwrap();
    assert!(lines >= 3, "wrapped onto {lines} lines");
    assert!(layouts.iter().all(|l| l.size.w <= 200.0 + 0.01));
}

#[test]
fn the_tree_has_role_text_key_and_bounds() {
    let mut rt = toggle();
    let tree = rt.tree();
    assert_eq!(tree["role"], "generic");
    assert_eq!(tree["bounds"]["w"], 400.0);
    assert_eq!(tree["bounds"]["h"], 300.0);
    let heading = find(&tree, "heading").unwrap();
    assert_eq!(heading["role"], "text");
    assert_eq!(heading["text"], "Heading");
    assert_eq!(heading["bounds"]["x"], 20.0);
    assert_eq!(heading["bounds"]["y"], 20.0);
}

#[test]
fn snapshot_has_the_requested_size_and_is_not_flat() {
    struct Card;
    fn view(_: &Card, _: &Cx) -> El<Card> {
        el().fill(Color::WHITE).center().child(
            col()
                .size(120.0, 80.0)
                .fill(RED)
                .radius(12.0)
                .opacity(0.9)
                .shadow(Shadow::new(
                    0.0,
                    4.0,
                    10.0,
                    0.0,
                    Color::new(0.0, 0.0, 0.0, 0.3),
                ))
                .clip()
                .child(text("Hi").color(Color::WHITE)),
        )
    }
    let mut rt = Runtime::new(Card, view, (320.0, 200.0), 2.0, false);
    // A machine with no GPU must say so (`WEFT_NO_GPU=1`); the gate never sets it.
    let image = match rt.snapshot() {
        Ok(image) => image,
        Err(e) if std::env::var_os("WEFT_NO_GPU").is_some() => {
            eprintln!("SKIPPED snapshot check: WEFT_NO_GPU is set ({e})");
            return;
        }
        Err(e) => panic!("no picture: {e}"),
    };
    let px = |x: usize, y: usize| {
        let i = (y * 640 + x) * 4;
        [image.data[i], image.data[i + 1], image.data[i + 2]]
    };
    assert_eq!(px(4, 4), [255, 255, 255], "the page is white");
    let [r, g, _] = px(400, 260);
    assert!(r > 200 && g < 120, "the card is red: {r} {g}");
    assert_eq!((image.width, image.height), (640, 400));
    assert_eq!(image.data.len(), 640 * 400 * 4);
    let colours: HashSet<[u8; 4]> = image
        .data
        .chunks_exact(4)
        .map(|p| [p[0], p[1], p[2], p[3]])
        .collect();
    assert!(
        colours.len() > 8,
        "the picture is not one flat colour: {} colours",
        colours.len()
    );
}
