//! The flex layout is kept from frame to frame and only what changed is updated. A runtime that
//! has lived through a run of changes must place everything where a runtime that was just made
//! with the same state does, and a change to one element must not cost the whole tree.

use weft_core::{Align, Color, Cx, El, Runtime, Track, col, row, text};

#[derive(Clone, Default)]
struct Page {
    /// The cards in the order they are shown: an id and the words in it.
    cards: Vec<(u32, String)>,
    /// A wider text size, margins and wrapping: what changes how the cards are sized.
    big: bool,
    margin: f32,
    wrap: bool,
    /// A box that is wider than the others, so the rest of the row gives way.
    stretch: bool,
    /// An element without a key, which comes and goes in front of the cards.
    banner: bool,
}

fn card(id: u32, words: &str, s: &Page) -> El<Page> {
    let mut words_el = text(words.to_string()).key(format!("words-{id}"));
    if s.big {
        words_el = words_el.font_size(22.0).weight(700);
    }
    let mut c = col()
        .key(format!("card-{id}"))
        .pad(4.0)
        .margin(s.margin)
        .gap(2.0)
        .fill(Color::new(0.9, 0.9, 0.95, 1.0))
        .child(
            row()
                .gap(3.0)
                .align(Align::Center)
                .child(text(format!("#{id}")).key(format!("n-{id}")))
                .child(words_el),
        );
    if id.is_multiple_of(3) {
        // One level more for some: a different depth and an unkeyed child.
        c = c.child(col().pad(2.0).child(text("note")));
    }
    if s.wrap {
        c = c.w(120.0);
    }
    c
}

fn view(s: &Page, _: &Cx) -> El<Page> {
    let mut list = col().gap(5.0).pad(6.0);
    if s.banner {
        list = list.child(text("A banner with no key"));
    }
    for (id, words) in &s.cards {
        list = list.child(card(*id, words, s));
    }
    row()
        .child(list.key("list").grow(1.0))
        .child(
            col()
                .key("side")
                .w(if s.stretch { 200.0 } else { 60.0 })
                .child(text("side")),
        )
        .fill(Color::WHITE)
}

const WORDS: [&str; 5] = [
    "short",
    "a few more words than the first",
    "a long run of words that does not fit on one line of a narrow card at all",
    "x",
    "medium length words",
];

fn page(n: u32) -> Page {
    Page {
        cards: (0..n)
            .map(|i| (i, WORDS[i as usize % WORDS.len()].to_string()))
            .collect(),
        ..Page::default()
    }
}

/// What a fresh runtime makes of `s` at `size`.
fn fresh(s: &Page, size: (f32, f32)) -> serde_json::Value {
    Runtime::new(s.clone(), view, size, 1.0, false).tree()
}

/// A run of numbers that is the same every time.
struct Lcg(u64);

impl Lcg {
    fn next(&mut self, below: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((self.0 >> 33) as usize) % below
    }
}

#[test]
fn a_runtime_that_has_seen_many_changes_places_everything_as_a_new_one_does() {
    let mut size = (400.0, 600.0);
    let mut rt = Runtime::new(page(12), view, size, 1.0, false);
    let mut rng = Lcg(7);
    let mut next_id = 100;
    for step in 0..120 {
        let op = rng.next(10);
        match op {
            0 => {
                let at = rng.next(rt.state().cards.len() + 1);
                let id = next_id;
                next_id += 1;
                let words = WORDS[rng.next(WORDS.len())].to_string();
                rt.update(|s, _| s.cards.insert(at, (id, words)));
            }
            1 => {
                if !rt.state().cards.is_empty() {
                    let at = rng.next(rt.state().cards.len());
                    rt.update(|s, _| {
                        s.cards.remove(at);
                    });
                }
            }
            2 => {
                let n = rt.state().cards.len();
                if n > 1 {
                    let (a, b) = (rng.next(n), rng.next(n));
                    rt.update(|s, _| s.cards.swap(a, b));
                }
            }
            3 => {
                let n = rt.state().cards.len();
                if n > 0 {
                    let at = rng.next(n);
                    let words = WORDS[rng.next(WORDS.len())].to_string();
                    rt.update(|s, _| s.cards[at].1 = words);
                }
            }
            4 => rt.update(|s, _| s.big = !s.big),
            5 => rt.update(|s, _| s.margin = (s.margin + 3.0) % 9.0),
            6 => rt.update(|s, _| s.wrap = !s.wrap),
            7 => rt.update(|s, _| s.stretch = !s.stretch),
            8 => rt.update(|s, _| s.banner = !s.banner),
            _ => {
                size = (300.0 + rng.next(300) as f32, 500.0 + rng.next(200) as f32);
                rt.resize(size, 1.0);
            }
        }
        let got = rt.tree();
        let want = fresh(rt.state(), size);
        assert_eq!(got, want, "after step {step} (change {op})");
    }
}

#[test]
fn removed_nodes_leave_the_layout_and_come_back_as_new_ones() {
    let mut rt = Runtime::new(page(30), view, (400.0, 800.0), 1.0, false);
    let _ = rt.frame();
    let alive = rt.stats().elements_alive;
    let s = rt.stats();
    assert_eq!(
        s.layout_nodes_built, alive,
        "a node of the layout for each node"
    );
    assert_eq!(s.layout_nodes_dropped, 0);
    rt.update(|s, _| s.cards.truncate(10));
    let _ = rt.frame();
    let s = rt.stats();
    assert!(s.layout_nodes_dropped > 0);
    assert_eq!(
        s.layout_nodes_built - s.layout_nodes_dropped,
        s.elements_alive,
        "what is left of the layout is what is kept"
    );
    assert!(rt.rect_of("card-25").is_none());
    // They come back by their keys, as nodes that are new.
    rt.update(|s, _| *s = page(30));
    let _ = rt.frame();
    let s = rt.stats();
    assert_eq!(
        s.layout_nodes_built - s.layout_nodes_dropped,
        s.elements_alive
    );
    assert_eq!(rt.tree(), fresh(&page(30), (400.0, 800.0)));
}

#[test]
fn a_change_to_one_text_updates_a_few_nodes_and_not_the_tree() {
    let mut rt = Runtime::new(page(200), view, (400.0, 800.0), 1.0, false);
    let _ = rt.frame();
    let before = rt.stats();
    assert!(before.elements_alive > 700);
    rt.update(|s, _| s.cards[150].1 = "different words, and more of them than before".into());
    let _ = rt.frame();
    let after = rt.stats();
    assert_eq!(after.layouts_run, before.layouts_run + 1);
    assert_eq!(after.layout_nodes_built, before.layout_nodes_built);
    assert_eq!(after.layout_nodes_dropped, before.layout_nodes_dropped);
    assert_eq!(
        after.layout_nodes_changed - before.layout_nodes_changed,
        1,
        "only the text that changed"
    );
    assert!(
        after.texts_shaped - before.texts_shaped < 10,
        "and only it is shaped again: {}",
        after.texts_shaped - before.texts_shaped
    );
    assert_eq!(rt.tree(), fresh(rt.state(), (400.0, 800.0)));
}

#[test]
fn a_card_put_at_the_front_does_not_cost_the_cards_that_were_there() {
    let mut rt = Runtime::new(page(200), view, (400.0, 800.0), 1.0, false);
    let _ = rt.frame();
    let before = rt.stats();
    rt.update(|s, _| s.cards.insert(0, (998, "first".into())));
    let _ = rt.frame();
    let after = rt.stats();
    // The new card and what is in it are made; the list gets one more child; the others, which
    // are all one place further in the list of nodes, are left as they are.
    assert!(after.layout_nodes_built - before.layout_nodes_built <= 5);
    assert!(
        after.layout_nodes_changed - before.layout_nodes_changed <= 3,
        "changed {}",
        after.layout_nodes_changed - before.layout_nodes_changed
    );
    assert_eq!(rt.tree(), fresh(rt.state(), (400.0, 800.0)));
}

#[test]
fn a_frame_with_nothing_new_does_not_lay_out_at_all() {
    let mut rt = Runtime::new(page(50), view, (400.0, 800.0), 1.0, false);
    let _ = rt.frame();
    let before = rt.stats();
    rt.pointer_move(30.0, 30.0);
    let _ = rt.frame();
    assert_eq!(rt.stats().layouts_run, before.layouts_run);
    // A change that comes out the same (the same text set again) changes no node.
    rt.update(|s, _| s.cards[3].1 = s.cards[3].1.clone());
    let _ = rt.frame();
    assert_eq!(
        rt.stats().layout_nodes_changed,
        before.layout_nodes_changed,
        "the same view changes nothing in the layout"
    );
}

#[test]
fn a_new_theme_measures_the_text_again() {
    let mut rt = Runtime::new(page(20), view, (400.0, 800.0), 1.0, false);
    let _ = rt.frame();
    rt.set_dark(true);
    let dark = rt.tree();
    let mut other = Runtime::new(page(20), view, (400.0, 800.0), 1.0, false);
    other.set_dark(true);
    assert_eq!(dark, other.tree());
    rt.set_dark(false);
    assert_eq!(rt.tree(), fresh(&page(20), (400.0, 800.0)));
}

/// Cells of a size of their own between ones that are as wide as their words, in rows that are as
/// wide as what is in them and in one that is too narrow. The number says how they are laid out.
type Cells = (usize, [String; 6]);

fn cells((way, words): &Cells, _: &Cx) -> El<Cells> {
    let line = |narrow: bool| {
        let line = match way {
            0 => row(),
            1 => col(),
            _ => row().grid([Track::Auto, Track::Auto, Track::Fr(1.0)]),
        };
        let line = line
            .gap(8.0)
            .children(words.iter().enumerate().map(|(i, w)| {
                let cell = text(w.clone()).key(format!("cell-{i}"));
                match i {
                    0 => cell.w(60.0).h(18.0).shrink(0.0),
                    1 => cell.w(60.0).h(18.0),
                    2 => cell.w(20.0).h(6.0).pad(8.0).shrink(0.0),
                    3 => cell.w(60.0).h(18.0).shrink(0.0).grow(0.01),
                    4 => cell.w(60.0).h(18.0).shrink(0.0).margin_start(-70.0),
                    _ => cell,
                }
            }));
        if narrow { line.w(90.0) } else { line }
    };
    col().align(Align::Start).children([
        line(false).key("own"),
        line(true).key("narrow"),
        line(false).w(380.0).key("wide"),
        col().key("down").child(line(false)),
    ])
}

#[test]
fn new_words_in_a_box_of_a_fixed_size_are_placed_where_a_new_layout_has_them() {
    let size = (400.0, 300.0);
    let state = |n: usize| -> Cells {
        let words = [
            "12",
            "a good deal wider than the box",
            "x",
            "two\nlines",
            "",
        ];
        let at = |cell: usize| words[(n / 5usize.pow(cell as u32 % 5) + cell / 5) % 5].into();
        (n / 4 % 3, std::array::from_fn(at))
    };
    let mut rt = Runtime::new(state(0), cells, size, 1.0, false);
    let _ = rt.frame();
    for n in (0..3125).step_by(4).map(|n| n * 1373 % 3125) {
        rt.update(|s, _| *s = state(n));
        let _ = rt.frame();
        let mut new = Runtime::new(state(n), cells, size, 1.0, false);
        let _ = new.frame();
        assert_eq!(rt.tree(), new.tree(), "{:?}", state(n));
    }
}
