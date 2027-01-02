//! The kept tree with no window: what a frame redoes and what it leaves alone.

use std::cell::Cell;
use std::rc::Rc;

use serde_json::Value;
use weft_core::{Color, Cx, El, Runtime, col, el, memo, row, text};

const RED: Color = Color::new(0.9, 0.1, 0.1, 1.0);
const BLUE: Color = Color::new(0.1, 0.2, 0.9, 1.0);

fn find<'a>(node: &'a Value, key: &str) -> Option<&'a Value> {
    if node["key"] == key {
        return Some(node);
    }
    node["children"]
        .as_array()?
        .iter()
        .find_map(|c| find(c, key))
}

fn hovered_keys(node: &Value, out: &mut Vec<String>) {
    if node["hovered"] == true
        && let Some(k) = node["key"].as_str()
    {
        out.push(k.to_string());
    }
    for c in node["children"].as_array().into_iter().flatten() {
        hovered_keys(c, out);
    }
}

struct Lines {
    n: u32,
    tint: bool,
}

/// One line that counts, and 199 that never change.
fn lines(s: &Lines, _: &Cx) -> El<Lines> {
    col()
        .child(
            el().key("bump")
                .absolute()
                .size(10.0, 10.0)
                .on_press(|s: &mut Lines| s.n += 1),
        )
        .child(
            el().key("tint")
                .absolute()
                .left(20.0)
                .size(10.0, 10.0)
                .on_press(|s: &mut Lines| s.tint = !s.tint),
        )
        .child(
            text(format!("count {}", s.n))
                .key("count")
                .color(if s.tint { RED } else { BLUE }),
        )
        .children((0..199).map(|i| text(format!("line {i}")).key(i as usize)))
}

fn lines_runtime() -> Runtime<Lines> {
    Runtime::new(
        Lines { n: 0, tint: false },
        lines,
        (400.0, 300.0),
        1.0,
        false,
    )
}

#[test]
fn changing_one_text_of_200_shapes_one_text() {
    let mut rt = lines_runtime();
    rt.frame();
    let first = rt.stats();
    assert!(
        first.texts_shaped >= 200,
        "the first frame shapes every text: {}",
        first.texts_shaped
    );
    assert_eq!((first.views_run, first.layouts_run), (1, 1));

    assert!(rt.press_key("bump"));
    let tree = rt.tree();
    assert_eq!(find(&tree, "count").unwrap()["text"], "count 1");
    let after = rt.stats();
    assert_eq!(after.views_run, 2);
    assert_eq!(
        after.layouts_run, 2,
        "the text changed, so the boxes are placed again"
    );
    assert_eq!(
        after.texts_shaped - first.texts_shaped,
        1,
        "only the text that changed is shaped"
    );
}

#[test]
fn a_frame_with_no_change_runs_no_view_and_no_layout() {
    let mut rt = lines_runtime();
    rt.frame();
    let before = rt.stats();
    assert!(!rt.is_dirty());

    rt.frame();
    rt.tree();
    rt.rect_of("count");
    // The pointer over things with no hover look, and a key nobody takes.
    rt.pointer_move(100.0, 100.0);
    rt.pointer_move(120.0, 140.0);
    rt.key_down(&weft_core::KeyEvent::new("x"));
    rt.frame();

    assert_eq!(rt.stats(), before);
    assert!(!rt.is_dirty(), "nothing asks for a frame");
}

#[test]
fn a_change_that_only_recolours_runs_the_view_but_not_layout_or_shaping() {
    let mut rt = lines_runtime();
    rt.frame();
    let before = rt.stats();

    assert!(rt.press_key("tint"));
    assert!(rt.is_dirty());
    rt.frame();
    let after = rt.stats();
    assert_eq!(after.views_run, before.views_run + 1);
    assert_eq!(after.layouts_run, before.layouts_run);
    assert_eq!(after.texts_shaped, before.texts_shaped);
    assert_eq!(
        after.lists_built,
        before.lists_built + 1,
        "but it is drawn again"
    );
}

#[test]
fn a_resize_places_again_and_a_wrapped_text_is_shaped_for_the_new_width_only() {
    struct Para;
    fn view(_: &Para, _: &Cx) -> El<Para> {
        col().child(
            text("A long paragraph of words that wraps differently at different widths of the window.")
                .key("p"),
        )
    }
    let mut rt = Runtime::new(Para, view, (400.0, 300.0), 1.0, false);
    let wide = rt.rect_of("p").unwrap().h;
    let s0 = rt.stats();
    rt.resize((120.0, 300.0), 1.0);
    let narrow = rt.rect_of("p").unwrap().h;
    let s1 = rt.stats();
    assert!(narrow > wide, "narrower is taller: {narrow} vs {wide}");
    assert_eq!(s1.layouts_run, s0.layouts_run + 1);
    assert_eq!(s1.views_run, s0.views_run, "a resize does not run the view");

    rt.resize((400.0, 300.0), 1.0);
    assert_eq!(rt.rect_of("p").unwrap().h, wide);
    assert_eq!(
        rt.stats().texts_shaped,
        s1.texts_shaped,
        "the layout for the first width was kept"
    );
}

struct Rows {
    order: Vec<u32>,
    log: Vec<String>,
}

fn rows(s: &Rows, _: &Cx) -> El<Rows> {
    col()
        .child(
            el().key("rotate")
                .absolute()
                .right(0.0)
                .top(0.0)
                .size(10.0, 10.0)
                .on_press(|s: &mut Rows| s.order.rotate_left(1)),
        )
        .children(s.order.iter().map(|&id| {
            row()
                .key(id)
                .h(20.0)
                .hover_fill(RED)
                .on_hover(move |s: &mut Rows, on| s.log.push(format!("{id} {on}")))
                .child(text(format!("row {id}")))
        }))
}

#[test]
fn hover_follows_the_rows_when_their_siblings_are_reordered() {
    let mut rt = Runtime::new(
        Rows {
            order: vec![1, 2, 3],
            log: Vec::new(),
        },
        rows,
        (200.0, 100.0),
        1.0,
        false,
    );
    let r2 = rt.rect_of("2").unwrap();
    assert_eq!(r2.y, 20.0);
    rt.pointer_move(5.0, 30.0);
    let mut hot = Vec::new();
    hovered_keys(&rt.tree(), &mut hot);
    assert_eq!(hot, ["2"]);
    assert_eq!(rt.state().log, ["2 true"]);

    // [2, 3, 1]: row 2 is now first and row 3 sits under the pointer, which has not moved.
    // Hover is tested again where the pointer rests once the rows are placed.
    assert!(rt.press_key("rotate"));
    let tree = rt.tree();
    assert_eq!(rt.rect_of("2").unwrap().y, 0.0);
    let mut hot = Vec::new();
    hovered_keys(&tree, &mut hot);
    assert_eq!(hot, ["3"], "what is under the pointer now is hovered");
    assert_eq!(rt.state().log, ["2 true", "2 false", "3 true"]);

    // The pointer moves within row 3: nothing changes.
    rt.pointer_move(6.0, 31.0);
    let mut hot = Vec::new();
    hovered_keys(&rt.tree(), &mut hot);
    assert_eq!(hot, ["3"]);
    assert_eq!(rt.state().log, ["2 true", "2 false", "3 true"]);
}

struct Memos {
    items: Vec<(u32, String)>,
    built: Rc<Cell<u32>>,
}

fn memos(s: &Memos, _: &Cx) -> El<Memos> {
    col()
        .child(
            el().key("edit")
                .absolute()
                .right(0.0)
                .top(0.0)
                .size(10.0, 10.0)
                .on_press(|s: &mut Memos| {
                    s.items[5].0 += 1;
                    s.items[5].1 = "edited".to_string();
                }),
        )
        .children(s.items.iter().enumerate().map(|(i, (version, t))| {
            let t = t.clone();
            let built = Rc::clone(&s.built);
            memo(format!("item {i}"), u64::from(*version), move || {
                built.set(built.get() + 1);
                col().h(20.0).shrink(0.0).hover_fill(RED).child(text(t))
            })
        }))
}

#[test]
fn a_memo_whose_version_is_the_same_is_not_built_again() {
    let built = Rc::new(Cell::new(0));
    let mut rt = Runtime::new(
        Memos {
            items: (0..100).map(|i| (0, format!("item{i}"))).collect(),
            built: Rc::clone(&built),
        },
        memos,
        (300.0, 600.0),
        1.0,
        false,
    );
    rt.frame();
    assert_eq!(built.get(), 100);
    let first = rt.stats();
    assert_eq!(first.memos_run, 100);

    // Hover item 7 (rows are 20 px; the first one starts at 0).
    rt.pointer_move(5.0, 7.0 * 20.0 + 5.0);

    assert!(rt.press_key("edit"));
    let tree = rt.tree();
    let after = rt.stats();
    assert_eq!(
        built.get(),
        101,
        "only the item whose version changed was built"
    );
    assert_eq!(after.memos_run, first.memos_run + 1);
    assert_eq!(after.views_run, first.views_run + 1);
    assert_eq!(after.texts_shaped, first.texts_shaped + 1);
    assert_eq!(after.layouts_run, first.layouts_run + 1);
    assert_eq!(
        find(&tree, "item 5").unwrap()["children"][0]["text"],
        "edited"
    );
    assert_eq!(
        find(&tree, "item 3").unwrap()["children"][0]["text"],
        "item3"
    );

    let mut hot = Vec::new();
    hovered_keys(&tree, &mut hot);
    assert_eq!(hot, ["item 7"], "a kept subtree keeps what it knew");
}

#[test]
fn a_kept_memo_is_drawn_where_the_new_layout_puts_it() {
    // Something above a kept item grows: the item moves although it is not rebuilt.
    struct Pad {
        gap: f32,
        built: Rc<Cell<u32>>,
    }
    fn view(s: &Pad, _: &Cx) -> El<Pad> {
        let built = Rc::clone(&s.built);
        col()
            .child(
                el().key("grow")
                    .absolute()
                    .right(0.0)
                    .size(1.0, 1.0)
                    .on_press(|s: &mut Pad| s.gap += 20.0),
            )
            .child(el().key("spacer").h(s.gap))
            .child(memo("kept", 1, move || {
                built.set(built.get() + 1);
                el().h(10.0)
            }))
    }
    let built = Rc::new(Cell::new(0));
    let mut rt = Runtime::new(
        Pad {
            gap: 10.0,
            built: Rc::clone(&built),
        },
        view,
        (100.0, 100.0),
        1.0,
        false,
    );
    assert_eq!(rt.rect_of("kept").unwrap().y, 10.0);
    assert!(rt.press_key("grow"));
    assert_eq!(rt.rect_of("kept").unwrap().y, 30.0);
    assert_eq!(built.get(), 1, "it moved without being built again");
}

struct Growing {
    words: usize,
}

fn growing(s: &Growing, _: &Cx) -> El<Growing> {
    col()
        .pad(8.0)
        .child(
            el().key("more")
                .absolute()
                .size(4.0, 4.0)
                .on_press(|s: &mut Growing| s.words += 1),
        )
        .child(
            text(vec!["word"; s.words].join(" "))
                .key("para")
                .font_size(14.0),
        )
}

#[test]
fn a_paragraph_that_wraps_is_shaped_once_when_its_text_changes() {
    let mut rt = Runtime::new(Growing { words: 3 }, growing, (200.0, 400.0), 1.0, false);
    rt.tree();
    let one_line = rt.rect_of("para").unwrap().h;
    let mut wrapped = false;
    for _ in 0..40 {
        let before = rt.stats().texts_shaped;
        assert!(rt.press_key("more"));
        let h = rt.rect_of("para").unwrap().h;
        wrapped |= h > one_line;
        assert_eq!(
            rt.stats().texts_shaped - before,
            1,
            "one shape for the new text, at {} words",
            rt.state().words
        );
    }
    assert!(wrapped, "the text reached a second line");
}

#[test]
fn remounted_leaving_keyed_memo_reenters_layout_and_hit_testing() {
    use weft_core::Transition;
    use weft_core::motion::Motion;

    struct Card {
        show: bool,
        clicks: u32,
        built: Rc<Cell<u32>>,
    }

    fn view(s: &Card, _: &Cx) -> El<Card> {
        let mut root = col().key("root");
        if s.show {
            let built = Rc::clone(&s.built);
            root = root.child(memo("card", 1, move || {
                built.set(built.get() + 1);
                el().size(80.0, 40.0)
                    .exit(Transition::fade(Motion::ease(0.5)))
                    .on_press(|s: &mut Card| s.clicks += 1)
            }));
        }
        root.child(el().key("below").size(80.0, 20.0))
    }

    let built = Rc::new(Cell::new(0));
    let mut rt = Runtime::new(
        Card {
            show: true,
            clicks: 0,
            built: Rc::clone(&built),
        },
        view,
        (200.0, 200.0),
        1.0,
        false,
    );
    rt.advance(0.0);
    assert_eq!(rt.rect_of("below").unwrap().y, 40.0);

    // Unmount so the keyed memo starts its exit transition (`leaving = true`).
    rt.update(|s, _| s.show = false);
    rt.advance(0.1);
    assert_eq!(
        rt.rect_of("below").unwrap().y,
        0.0,
        "leaving memo is out of layout"
    );

    // Re-mount the same keyed memo with the same version while it is still leaving.
    rt.update(|s, _| s.show = true);
    rt.advance(0.05);
    assert_eq!(built.get(), 1, "memo reused without rebuilding");
    assert_eq!(
        rt.rect_of("below").unwrap().y,
        40.0,
        "re-mounted memo re-entered layout"
    );

    // Let the original exit duration elapse: the re-mounted memo must remain alive and clickable.
    rt.advance(1.0);
    assert!(rt.rect_of("card").is_some(), "memo was not dropped");
    assert_eq!(rt.rect_of("below").unwrap().y, 40.0);
    assert!(rt.press_key("card"), "re-mounted memo is hit-testable");
    assert_eq!(rt.state().clicks, 1);
}

#[test]
fn toggling_sticky_top_triggers_relayout_and_updates_position() {
    struct Sticky {
        pinned: bool,
    }

    fn view(s: &Sticky, _: &Cx) -> El<Sticky> {
        let mut head = el().key("head").h(20.0).fill(RED);
        if s.pinned {
            head = head.sticky_top();
        }
        col()
            .w(200.0)
            .h(100.0)
            .key("s")
            .scroll_y()
            .children([head, el().key("body").h(300.0)])
    }

    let mut rt = Runtime::new(Sticky { pinned: false }, view, (200.0, 100.0), 1.0, false);
    rt.frame();
    assert!(rt.wheel(50.0, 50.0, 0.0, -40.0));
    assert_eq!(rt.rect_of("head").unwrap().y, -40.0);

    let before = rt.stats().layouts_run;
    rt.update(|s, _| s.pinned = true);
    rt.frame();
    assert_eq!(rt.stats().layouts_run, before + 1);
    assert_eq!(rt.rect_of("head").unwrap().y, 0.0);

    let before = rt.stats().layouts_run;
    rt.update(|s, _| s.pinned = false);
    rt.frame();
    assert_eq!(rt.stats().layouts_run, before + 1);
    assert_eq!(rt.rect_of("head").unwrap().y, -40.0);
}

struct Shuffled {
    keys: Vec<&'static str>,
    built: Rc<Cell<u32>>,
}

fn shuffled(s: &Shuffled, _: &Cx) -> El<Shuffled> {
    let bar = s.keys.len() % 2 == 1;
    col()
        .child(
            el().key("next")
                .size(10.0, 10.0)
                .on_press(|s: &mut Shuffled| {
                    s.keys = match s.keys.as_slice() {
                        ["a", "b", "c", "d"] => vec!["d", "new", "b", "a", "c"],
                        _ => vec!["a", "a", "b"],
                    };
                }),
        )
        .children(bar.then(|| el().size(5.0, 5.0)))
        .children(s.keys.iter().map(|&k| {
            let built = Rc::clone(&s.built);
            memo(k, 1, move || {
                built.set(built.get() + 1);
                el().h(20.0).shrink(0.0).child(text(k))
            })
        }))
}

#[test]
fn memos_that_change_places_are_kept_and_two_of_one_key_are_two() {
    let built = Rc::new(Cell::new(0));
    let state = Shuffled {
        keys: vec!["a", "b", "c", "d"],
        built: Rc::clone(&built),
    };
    let mut rt = Runtime::new(state, shuffled, (300.0, 600.0), 1.0, false);
    let shown = |rt: &mut Runtime<Shuffled>| -> Vec<String> {
        let tree = rt.tree();
        let rows = tree["children"].as_array().expect("rows");
        rows.iter()
            .filter_map(|r| r["children"][0]["text"].as_str().map(str::to_string))
            .collect()
    };
    assert_eq!(shown(&mut rt), ["a", "b", "c", "d"]);
    assert_eq!(built.get(), 4);

    assert!(rt.press_key("next"));
    assert_eq!(shown(&mut rt), ["d", "new", "b", "a", "c"]);
    assert_eq!(built.get(), 5, "only the new one was built");

    assert!(rt.press_key("next"));
    assert_eq!(shown(&mut rt), ["a", "a", "b"]);
    assert_eq!(built.get(), 6, "the second of the key has no kept one");
}

#[test]
fn a_memo_that_comes_back_under_another_theme_is_not_leaving() {
    use weft_core::motion::Motion;
    use weft_core::{Scheme, Transition};

    #[derive(Default)]
    struct Card {
        hidden: bool,
        dark: bool,
    }
    fn view(s: &Card, cx: &Cx) -> El<Card> {
        let theme = Rc::new(cx.theme_for(Scheme::from_dark(s.dark)));
        let card = (!s.hidden).then(|| {
            cx.themed(&theme, |_| {
                memo("card", 1, || {
                    el().size(80.0, 40.0)
                        .exit(Transition::fade(Motion::ease(0.5)))
                })
            })
        });
        col()
            .children(card)
            .child(el().key("below").size(80.0, 20.0))
    }
    let mut rt = Runtime::new(Card::default(), view, (200.0, 200.0), 1.0, false);
    rt.advance(0.0);
    rt.update(|s, _| s.hidden = true);
    rt.advance(0.1);
    assert_eq!(rt.rect_of("below").unwrap().y, 0.0);
    rt.update(|s, _| (s.hidden, s.dark) = (false, true));
    rt.advance(0.05);
    assert_eq!(rt.rect_of("below").unwrap().y, 40.0);
    rt.advance(1.0);
    assert!(rt.rect_of("card").is_some());
}
