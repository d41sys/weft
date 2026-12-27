//! A view nested far deeper than anything sensible is laid out, drawn, read out to an
//! accessibility tool and dropped on a thread with a small stack (a test thread has 2 MB).
//! Every pass that goes down the tree must cost a small frame for each level, in a debug build
//! too, where the frame holds a copy of everything a function makes.

use weft_core::{Cx, El, Runtime, col, el, text};

struct Nest(usize);

fn view(s: &Nest, _: &Cx) -> El<Nest> {
    let mut e = col().key("leaf").child(text("deep").key("words"));
    for i in 0..s.0 {
        e = col().key(format!("level-{i}")).pad(1.0).child(e);
    }
    // A box with a fill, a border and a handler at every level: the props are as big as they get.
    let mut f = el().key("bottom").size(4.0, 4.0);
    for i in 0..s.0 / 2 {
        f = col()
            .key(format!("styled-{i}"))
            .fill(weft_core::Color::WHITE)
            .border(1.0, weft_core::Color::BLACK)
            .radius(2.0)
            .opacity(0.9)
            .on_press(|_: &mut Nest| {})
            .child(f);
    }
    col().child(e).child(f)
}

fn on_small_stack(f: impl FnOnce() + Send + 'static) {
    std::thread::Builder::new()
        .stack_size(2 * 1024 * 1024)
        .spawn(f)
        .expect("a thread")
        .join()
        .expect("it did not overflow or panic");
}

/// Markdown stops at 32 containers, which is 67 levels of elements at the most; this is three
/// times that, and the layout engine's own recursion is what ends it a little further down.
const LEVELS: usize = 200;

#[test]
fn a_tree_three_times_as_deep_as_markdown_makes_is_built_laid_out_drawn_read_out_and_dropped() {
    on_small_stack(|| {
        let mut rt = Runtime::new(Nest(LEVELS), view, (400.0, 300.0), 1.0, false);
        let _ = rt.frame();
        assert!(rt.rect_of("words").is_some());
        let tree = rt.tree();
        assert!(tree.to_string().contains(&format!("level-{}", LEVELS - 1)));
        // The accessibility tree goes down every level too, whole and then as a change.
        assert!(!rt.a11y_tree_update().nodes.is_empty());
        // Built again over the nodes it has (matched by key), a little shallower and then much so.
        rt.update(|s, _| s.0 = LEVELS - 10);
        let _ = rt.frame();
        let _ = rt.a11y_update();
        rt.update(|s, _| s.0 = 20);
        let _ = rt.frame();
        let _ = rt.a11y_update();
        assert!(rt.rect_of(&format!("level-{}", LEVELS - 1)).is_none());
    });
}
