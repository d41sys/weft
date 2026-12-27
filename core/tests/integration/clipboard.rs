//! The clipboard with several forms, with no window: what a paste takes of them into a field,
//! what a copy writes, and what is refused. The system's pasteboard is not touched; the runtime
//! keeps the item in memory.

use weft_core::script::{self, Options};
use weft_core::{
    Act, CLIPBOARD_LIMIT, ClipboardImage, ClipboardItem, Color, Cx, El, ImageFormat, KeyEvent,
    Runtime, col, el, text, text_area, text_field,
};

type PastedItem = (Option<(ImageFormat, usize)>, Vec<String>);

#[derive(Default)]
struct Ui {
    line: String,
    area: String,
    plain: String,
    changes: u32,
    /// What `on_paste` of `line` got: image bytes, files.
    pasted: Vec<PastedItem>,
    /// What the group of parts that are not fields got pasted.
    parts: Vec<String>,
    parts_off: bool,
}

fn view(s: &Ui, _: &Cx) -> El<Ui> {
    col()
        .pad(20.0)
        .gap(12.0)
        .fill(Color::WHITE)
        .child(
            text_field("line")
                .w(240.0)
                .pad(8.0)
                .value(&s.line)
                .on_change(|s: &mut Ui, _, t| {
                    s.line = t.to_string();
                    s.changes += 1;
                })
                .on_paste(|s: &mut Ui, _, item| {
                    s.pasted.push((
                        item.image.as_ref().map(|i| (i.format, i.data.len())),
                        item.files
                            .iter()
                            .map(|f| f.to_string_lossy().into_owned())
                            .collect(),
                    ));
                }),
        )
        .child(
            text_area("area")
                .w(240.0)
                .pad(8.0)
                .value(&s.area)
                .on_change(|s: &mut Ui, _, t| s.area = t.to_string()),
        )
        .child(
            text_field("plain")
                .w(240.0)
                .pad(8.0)
                .value(&s.plain)
                .on_change(|s: &mut Ui, _, t| s.plain = t.to_string()),
        )
        .child(
            text_field("locked")
                .w(240.0)
                .pad(8.0)
                .read_only(true)
                .value("fixed"),
        )
        .child(el().key("rich").size(80.0, 24.0).focusable().on_press_with(
            |_: &mut Ui, a: &mut Act| {
                a.copy_rich(ClipboardItem {
                    text: Some("Title and item".into()),
                    html: Some("<h1>Title</h1><ul><li>item</li></ul>".into()),
                    files: vec!["/tmp/a b.txt".into()],
                    ..ClipboardItem::default()
                });
            },
        ))
        .child(
            el().key("parts")
                .on_text_paste(|s: &mut Ui, _, t| s.parts.push(t.to_string()))
                .child(
                    el().key("part")
                        .size(40.0, 24.0)
                        .focusable()
                        .disabled(s.parts_off),
                ),
        )
        .child(text("Alpha < beta & \"gamma\"").key("one").selectable())
        .child(text("Second paragraph").key("two").selectable())
}

fn rt() -> Runtime<Ui> {
    Runtime::new(Ui::default(), view, (320.0, 500.0), 1.0, false)
}

fn focus(rt: &mut Runtime<Ui>, key: &str) {
    assert!(rt.focus(key));
    rt.frame();
}

fn paste(rt: &mut Runtime<Ui>, item: ClipboardItem) {
    rt.set_clipboard_item(item);
    assert!(rt.key_down(&KeyEvent::new("v").cmd()));
}

fn html(h: &str) -> ClipboardItem {
    ClipboardItem {
        html: Some(h.into()),
        ..ClipboardItem::default()
    }
}

fn png(n: usize) -> ClipboardImage {
    ClipboardImage {
        format: ImageFormat::Png,
        data: vec![7; n],
    }
}

// ---- Text ----

#[test]
fn html_alone_pastes_as_clean_text() {
    let mut rt = rt();
    focus(&mut rt, "area");
    paste(
        &mut rt,
        html(
            "<html><head><title>Page</title><style>p { color: red }</style></head><body>\
             <p>Hello <b>big</b> &amp; <i>bold</i> &lt;world&gt;&nbsp;&hellip;</p>\
             <script>alert('<p>no</p>')</script><!-- hidden --><p>Second<br>line</p></body></html>",
        ),
    );
    assert_eq!(
        rt.state().area,
        "Hello big & bold <world> …\n\nSecond\nline"
    );
}

#[test]
fn rtf_alone_pastes_as_text() {
    let mut rt = rt();
    focus(&mut rt, "area");
    paste(
        &mut rt,
        ClipboardItem {
            rtf: Some(r"{\rtf1\ansi{\fonttbl{\f0 Helvetica;}}\f0 One\par Two caf\'e9}".into()),
            ..ClipboardItem::default()
        },
    );
    assert_eq!(rt.state().area, "One\nTwo café");
}

#[test]
fn plain_text_is_preferred_to_the_other_forms() {
    let mut rt = rt();
    focus(&mut rt, "area");
    paste(
        &mut rt,
        ClipboardItem {
            text: Some("the plain one".into()),
            html: Some("<p>the html one</p>".into()),
            rtf: Some(r"{\rtf1 the rtf one}".into()),
            ..ClipboardItem::default()
        },
    );
    assert_eq!(rt.state().area, "the plain one");
}

#[test]
fn a_paste_is_one_change_and_one_step_of_undo_and_a_line_has_no_newline() {
    let mut rt = rt();
    focus(&mut rt, "line");
    paste(&mut rt, html("<p>one</p><p>two</p>"));
    assert_eq!(
        rt.state().line,
        "one  two",
        "each newline of a paste is a space"
    );
    assert_eq!(rt.state().changes, 1);
    assert!(rt.key_down(&KeyEvent::new("z").cmd()));
    assert_eq!(rt.state().line, "");
}

#[test]
fn html_that_is_only_markup_pastes_nothing() {
    let mut rt = rt();
    focus(&mut rt, "area");
    paste(
        &mut rt,
        html("<div><script>x</script><style>y</style></div>"),
    );
    assert_eq!(rt.state().area, "");
}

#[test]
fn a_field_that_cannot_be_changed_takes_nothing_and_no_field_is_a_refusal() {
    let mut rt = rt();
    rt.set_clipboard_item(ClipboardItem::text("x"));
    assert!(!rt.paste(), "no field has the focus");
    focus(&mut rt, "locked");
    rt.key_down(&KeyEvent::new("v").cmd());
    assert!(rt.paste());
}

#[test]
fn an_element_around_the_focus_takes_the_text_of_a_paste_outside_fields() {
    let mut rt = rt();
    rt.set_clipboard_item(html("<b>2026-03-24</b>"));
    focus(&mut rt, "part");
    assert!(rt.can_edit(weft_core::EditCommand::Paste));
    assert!(rt.key_down(&KeyEvent::new("v").cmd()), "Cmd+V pastes");
    assert!(rt.edit(weft_core::EditCommand::Paste), "so does the menu");
    assert!(rt.paste_text("14:30"));
    assert_eq!(rt.state().parts, ["2026-03-24", "2026-03-24", "14:30"]);

    // A field in focus keeps its paste; a disabled part has none.
    focus(&mut rt, "plain");
    assert!(rt.paste_text("x"));
    assert_eq!(rt.state().parts.len(), 3);
    focus(&mut rt, "part");
    rt.update(|s, _| s.parts_off = true);
    rt.frame();
    assert!(!rt.paste_text("y"));
    assert_eq!(rt.state().parts.len(), 3);
}

// ---- Size ----

#[test]
fn a_paste_over_the_limit_is_refused() {
    let mut rt = rt();
    focus(&mut rt, "area");
    rt.set_clipboard_item(ClipboardItem::text("keep"));
    paste(&mut rt, ClipboardItem::text("x".repeat(50 * 1024 * 1024)));
    assert_eq!(rt.state().area, "", "50 MB of text is not pasted");
    paste(
        &mut rt,
        html(&format!("<p>{}</p>", "y".repeat(CLIPBOARD_LIMIT))),
    );
    assert_eq!(rt.state().area, "");
    // A form the reader left unread because of its size is a refusal of the whole.
    paste(
        &mut rt,
        ClipboardItem {
            text: Some("small".into()),
            oversized: true,
            ..ClipboardItem::default()
        },
    );
    assert_eq!(rt.state().area, "");
    // At the limit it goes in.
    paste(&mut rt, ClipboardItem::text("z".repeat(1000)));
    assert_eq!(rt.state().area.len(), 1000);
}

#[test]
fn a_picture_over_the_limit_does_not_reach_on_paste() {
    let mut rt = rt();
    focus(&mut rt, "line");
    paste(
        &mut rt,
        ClipboardItem {
            image: Some(png(CLIPBOARD_LIMIT + 1)),
            ..ClipboardItem::default()
        },
    );
    assert!(rt.state().pasted.is_empty());
}

// ---- Pictures and files ----

#[test]
fn a_picture_reaches_on_paste() {
    let mut rt = rt();
    focus(&mut rt, "line");
    paste(
        &mut rt,
        ClipboardItem {
            image: Some(png(10)),
            ..ClipboardItem::default()
        },
    );
    assert_eq!(rt.state().pasted, [(Some((ImageFormat::Png, 10)), vec![])]);
    assert_eq!(rt.state().line, "");
    assert_eq!(rt.state().changes, 0, "the text did not change");
    // A picture with markup around it that has no text is a picture.
    paste(
        &mut rt,
        ClipboardItem {
            image: Some(png(20)),
            html: Some("<img src=\"x.png\">".into()),
            ..ClipboardItem::default()
        },
    );
    assert_eq!(rt.state().pasted.len(), 2);
    // With text beside it, the text is what a field takes.
    paste(
        &mut rt,
        ClipboardItem {
            image: Some(png(30)),
            text: Some("caption".into()),
            ..ClipboardItem::default()
        },
    );
    assert_eq!(rt.state().pasted.len(), 2);
    assert_eq!(rt.state().line, "caption");
}

#[test]
fn files_reach_on_paste_even_with_their_names_as_text() {
    let mut rt = rt();
    focus(&mut rt, "line");
    paste(
        &mut rt,
        ClipboardItem {
            text: Some("a b.txt".into()),
            files: vec!["/tmp/a b.txt".into(), "/tmp/c.png".into()],
            ..ClipboardItem::default()
        },
    );
    assert_eq!(
        rt.state().pasted,
        [(
            None,
            vec!["/tmp/a b.txt".to_string(), "/tmp/c.png".to_string()]
        )]
    );
    assert_eq!(rt.state().line, "");
}

#[test]
fn a_picture_or_files_are_dropped_by_a_field_with_no_on_paste() {
    let mut rt = rt();
    focus(&mut rt, "plain");
    paste(
        &mut rt,
        ClipboardItem {
            image: Some(png(10)),
            ..ClipboardItem::default()
        },
    );
    paste(
        &mut rt,
        ClipboardItem {
            text: Some("name.txt".into()),
            files: vec!["/tmp/name.txt".into()],
            ..ClipboardItem::default()
        },
    );
    assert_eq!(rt.state().plain, "");
    assert!(rt.state().pasted.is_empty());
}

// ---- Copying ----

#[test]
fn copy_rich_writes_every_form_at_once() {
    let mut rt = rt();
    focus(&mut rt, "rich");
    assert!(rt.press_key("rich"));
    let item = rt.clipboard_item();
    assert_eq!(item.text.as_deref(), Some("Title and item"));
    assert_eq!(
        item.html.as_deref(),
        Some("<h1>Title</h1><ul><li>item</li></ul>")
    );
    assert_eq!(item.files, [std::path::PathBuf::from("/tmp/a b.txt")]);
    assert_eq!(rt.clipboard().as_deref(), Some("Title and item"));
}

#[test]
fn a_copy_from_a_field_is_text_alone() {
    let mut rt = rt();
    focus(&mut rt, "plain");
    rt.type_text("hello");
    rt.select_all();
    assert!(rt.key_down(&KeyEvent::new("c").cmd()));
    let item = rt.clipboard_item();
    assert_eq!(item, ClipboardItem::text("hello"));
}

#[test]
fn a_copy_of_text_outside_a_field_has_its_html_as_escaped_paragraphs() {
    let mut rt = rt();
    assert!(rt.select_all_content());
    assert!(rt.copy_selection());
    let item = rt.clipboard_item();
    let text = item.text.as_deref().unwrap();
    assert!(text.contains("Alpha < beta & \"gamma\"") && text.contains("Second paragraph"));
    assert_eq!(
        item.html.as_deref(),
        Some(
            "<meta charset=\"utf-8\"><p>Alpha &lt; beta &amp; &quot;gamma&quot;</p>\n\
             <p>Second paragraph</p>\n"
        )
    );
    // As Markdown it is the text alone.
    assert!(rt.copy_selection_markdown());
    assert!(rt.clipboard_item().html.is_none());
}

#[test]
fn a_script_pastes_html_and_looks_at_what_a_copy_wrote() {
    let mut rt = rt();
    let opts = Options::new("clip.weft", "tests/snapshots");
    let src = "\
focus area
paste-html <p>One &amp; two</p><p>Three</p>
expect area value contains Three
";
    script::run(&mut rt, src, &opts).unwrap();
    let src = "\
focus rich
select-all
copy
expect-clipboard-html <p>Second paragraph</p>
";
    script::run(&mut rt, src, &opts).unwrap();
    let err = script::run(&mut rt, "expect-clipboard-html <table>\n", &opts).unwrap_err();
    assert!(err.to_string().contains("<table>"), "{err}");
}
