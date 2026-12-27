//! The diff view: what is built, what a press on a fold or a line number does, the modes, and what
//! a tool is told of each row.

use crate::common;

use common::{node, rect};
use weft::{Cx, El, Runtime, col};
use weft_kit::{Comment, Diff, DiffLabels, DiffMode, DiffModel, Side};

struct Ui {
    diff: DiffModel,
    asked: Vec<(Side, usize)>,
}

fn labels() -> DiffLabels {
    DiffLabels {
        added: "Added".into(),
        removed: "Removed".into(),
        unchanged: String::new(),
        comment: std::rc::Rc::new(|n| format!("Comment on line {n}")),
        folded: std::rc::Rc::new(|n| format!("{n} unchanged")),
    }
}

fn view(s: &Ui, cx: &Cx) -> El<Ui> {
    col().pad(8.0).child(
        Diff::new("d", "Changes", &s.diff, |s: &mut Ui| &mut s.diff)
            .height(400.0)
            .labels(labels())
            .on_comment(|s: &mut Ui, _, at| {
                s.asked.push(at);
            })
            .build(cx),
    )
}

fn runtime(old: &str, new: &str) -> Runtime<Ui> {
    let ui = Ui {
        diff: DiffModel::new(old, new).language("rs"),
        asked: Vec::new(),
    };
    let mut rt = Runtime::new(ui, view, (700.0, 500.0), 1.0, false);
    rt.frame();
    rt
}

fn numbered(n: usize, change: &[usize]) -> String {
    (0..n)
        .map(|i| {
            if change.contains(&i) {
                format!("let value_{i} = changed({i});\n")
            } else {
                format!("let value_{i} = original({i});\n")
            }
        })
        .collect()
}

#[test]
fn a_diff_of_a_hundred_thousand_lines_builds_only_the_rows_in_view() {
    let (old, new) = (
        numbered(100_000, &[]),
        numbered(100_000, &[10, 50_000, 99_990]),
    );
    let mut rt = runtime(&old, &new);
    let built = rt.stats().rows_built;
    assert!(built < 40, "{built} rows built");
    assert!(
        rt.stats().elements_alive < 1500,
        "{} elements",
        rt.stats().elements_alive
    );
    // Three changes, and what is around them: the rest is in three folds.
    let rows = rt.state().diff.hunks().len();
    assert_eq!(rows, 3);
    assert!(rt.state().diff.aligned(DiffMode::Unified).len() > 100_000);
    rt.wheel(100.0, 200.0, 0.0, -1_000_000.0);
    rt.frame();
    assert!(rt.stats().rows_built < 80);
}

#[test]
fn a_copy_of_the_whole_diff_has_the_lines_that_are_not_built() {
    let (old, new) = (numbered(300, &[]), numbered(300, &[150]));
    let mut rt = runtime(&old, &new);
    rt.update(|s, _| s.diff.set_context(usize::MAX));
    rt.frame();
    assert!(
        rt.rect_of("d:299.299").is_none(),
        "the last line is not built"
    );
    assert!(rt.focus("d"));
    assert!(rt.select_all_content());
    let got = rt.selected_text().unwrap();
    let lines: Vec<&str> = got.lines().collect();
    // Every line, the changed one twice; the header of the run is not copied.
    assert_eq!(lines.len(), 301, "{got:?}");
    assert_eq!(lines[0], "let value_0 = original(0);");
    assert_eq!(lines[151], "let value_150 = changed(150);");
    assert_eq!(lines[300], "let value_299 = original(299);");
}

#[test]
fn a_fold_says_how_many_lines_it_hides_and_a_press_opens_it() {
    let (old, new) = (numbered(60, &[]), numbered(60, &[30]));
    let mut rt = runtime(&old, &new);
    let fold = node(&mut rt, "d:fold0");
    assert_eq!(fold["role"], "button");
    assert_eq!(
        fold["name"], "27 unchanged",
        "lines 0 to 26, with 3 kept before the change"
    );
    assert!(rt.rect_of("d:0.0").is_none(), "what is folded is not there");
    assert!(rt.press_key("d:fold0"));
    rt.frame();
    assert!(rt.rect_of("d:fold0").is_none());
    assert!(rt.rect_of("d:0.0").is_some(), "the lines are shown");
}

#[test]
fn a_tool_is_told_whether_a_line_was_put_in_or_taken_out_and_its_number() {
    let mut rt = runtime("a\nb\nc\n", "a\nB\nc\n");
    assert_eq!(node(&mut rt, "d:0.0")["name"], "1: a");
    assert_eq!(node(&mut rt, "d:1.-")["name"], "Removed 2: b");
    assert_eq!(node(&mut rt, "d:-.1")["name"], "Added 2: B");
    assert_eq!(node(&mut rt, "d")["role"], "list");
    assert_eq!(node(&mut rt, "d")["name"], "Changes");
}

#[test]
fn the_number_of_a_line_asks_for_a_comment_and_the_comment_shows_under_the_line() {
    let mut rt = runtime("a\nb\nc\n", "a\nB\nc\n");
    assert_eq!(node(&mut rt, "d:-.1:n")["name"], "Comment on line 2");
    assert!(rt.press_key("d:-.1:n"));
    assert_eq!(rt.state().asked, [(Side::New, 1)]);
    assert!(rt.press_key("d:1.-:o"));
    assert_eq!(rt.state().asked[1], (Side::Old, 1));
    let line = rect(&mut rt, "d:-.1");
    rt.update(|s, _| {
        s.diff.add_comment(Comment {
            id: 7,
            side: Side::New,
            line: 1,
            author: "Mara".into(),
            body: "Why B?".into(),
        });
    });
    rt.frame();
    let note = rect(&mut rt, "d:note7");
    assert!(
        note.y >= line.y + line.h - 0.5,
        "under the line it is about"
    );
    assert!(note.h > line.h, "a card is taller than a line");
    assert_eq!(node(&mut rt, "d:note7")["name"], "Mara: Why B?");
    // A comment on a line that is far from any change keeps the lines around it from being folded.
    let (old, new) = (numbered(60, &[]), numbered(60, &[50]));
    let mut rt = runtime(&old, &new);
    assert!(rt.rect_of("d:5.5").is_none());
    rt.update(|s, _| {
        s.diff.add_comment(Comment {
            id: 1,
            side: Side::New,
            line: 5,
            author: "a".into(),
            body: "b".into(),
        });
    });
    rt.frame();
    assert!(rt.rect_of("d:5.5").is_some());
    assert!(
        rt.rect_of("d:2.2").is_some() && rt.rect_of("d:8.8").is_some(),
        "3 lines of context"
    );
}

#[test]
fn two_columns_set_a_line_against_its_change_and_the_comment_keeps_to_its_side() {
    let mut rt = runtime("a\nb\nc\n", "a\nB\nc\n");
    rt.update(|s, _| {
        s.diff.set_mode(DiffMode::Split);
        s.diff.add_comment(Comment {
            id: 1,
            side: Side::Old,
            line: 1,
            author: "Mara".into(),
            body: "Why not B before?".into(),
        });
    });
    rt.frame();
    let both = rect(&mut rt, "d:1.1");
    assert!(
        rt.rect_of("d:1.-").is_none() && rt.rect_of("d:-.1").is_none(),
        "one row for the pair"
    );
    let tool = node(&mut rt, "d:1.1");
    let name = tool["name"].as_str().unwrap();
    assert!(
        name.contains("Added 2: B") && name.contains("Removed 2: b"),
        "{name}"
    );
    let note = rect(&mut rt, "d:note1");
    assert!(note.y >= both.y + both.h - 0.5);
    let card = rect(&mut rt, "d:note1:card");
    assert!(
        card.x + card.w <= note.x + note.w / 2.0 + 1.0,
        "a comment on an old line is in the left half"
    );
    rt.update(|s, _| {
        s.diff.remove_comment(1);
        s.diff.add_comment(Comment {
            id: 2,
            side: Side::New,
            line: 1,
            author: "Mara".into(),
            body: "Because.".into(),
        });
    });
    rt.frame();
    let (note, card) = (rect(&mut rt, "d:note2"), rect(&mut rt, "d:note2:card"));
    assert!(
        card.x >= note.x + note.w / 2.0 - 1.0,
        "and one on a new line in the right"
    );
    let sc = rt.scroll_state("d").unwrap();
    assert!(
        sc.content.w <= sc.viewport.w + 1.0,
        "two columns wrap their lines and do not scroll along"
    );
}

#[test]
fn a_line_wider_than_the_view_scrolls_along_in_one_column() {
    let long = "x".repeat(400);
    let mut rt = runtime("a\n", &format!("a\n{long}\n"));
    let sc = rt.scroll_state("d").unwrap();
    assert!(
        sc.content.w > sc.viewport.w + 200.0,
        "{} in a view of {}",
        sc.content.w,
        sc.viewport.w
    );
}
