//! CodeBlock: what a reader can see and do with it.

use weft::{Cx, El, Runtime, col};
use weft_kit::{CodeBlock, LineSelection};

#[derive(Default)]
struct Ui {
    expanded: bool,
    copied: bool,
    selection: LineSelection,
}

const SOURCE: &str = "a\nb\nc\nd\ne\nf\ng\nh\ni\nj";

fn tall(s: &Ui, cx: &Cx) -> El<Ui> {
    col().size(600.0, 800.0).child(
        CodeBlock::new("code", "rust", SOURCE)
            .line_numbers(true)
            .selection(s.selection)
            .on_select_line(|s: &mut Ui, _, line| s.selection.select(line, false))
            .max_height(60.0)
            .expandable(s.expanded, "Show more", "Show less", |s: &mut Ui, _, on| {
                s.expanded = on
            })
            .build(cx),
    )
}

fn runtime(view: fn(&Ui, &Cx) -> El<Ui>) -> Runtime<Ui> {
    let mut rt = Runtime::new(Ui::default(), view, (600.0, 800.0), 1.0, false);
    rt.frame();
    rt
}

#[test]
fn a_block_held_to_a_height_shows_the_rest_when_expanded() {
    let mut rt = runtime(tall);
    let held = rt.rect_of("code:body").expect("body").h;
    assert!(held <= 60.5, "held to max height, got {held}");
    assert!(rt.press_key("code:expand"));
    for _ in 0..40 {
        rt.advance(0.05);
        rt.frame();
    }
    assert!(rt.state().expanded);
    let open = rt.rect_of("code:body").expect("body").h;
    assert!(open >= 10.0 * 20.0, "all ten lines show, got {open}");
}

#[test]
fn pressing_a_line_number_selects_that_line() {
    let mut rt = runtime(tall);
    assert!(rt.press_key("code:gutter:l:2"));
    rt.frame();
    assert_eq!(rt.state().selection.bounds(), Some((2, 2)));
}

fn command(s: &Ui, cx: &Cx) -> El<Ui> {
    col().size(600.0, 200.0).child(
        CodeBlock::new("cmd", "sh", "cargo add weft\ncargo build\n")
            .command("$")
            .copy("Copy", s.copied)
            .on_copy(|s: &mut Ui, _| s.copied = true)
            .build(cx),
    )
}

#[test]
fn a_command_copies_its_lines_without_the_prompt() {
    let mut rt = runtime(command);
    assert!(rt.press_key("cmd:copy"));
    rt.frame();
    assert!(rt.state().copied);
    assert_eq!(
        rt.clipboard().as_deref(),
        Some("cargo add weft\ncargo build")
    );
}
