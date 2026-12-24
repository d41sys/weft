//! RichTextEditor: the toolbar and the chords format the Markdown at the selection, the
//! toolbar lights what holds at the caret, and the switch shows the source or the preview.

use crate::common;

use common::{has, node};
use weft::{Cx, El, KeyEvent, Runtime, Shortcuts};
use weft_kit::{RichAction, RichLayout, RichTextEditor, RichTextModel, RichTextToolbar};

struct S {
    doc: RichTextModel,
    edits: usize,
    layout: RichLayout,
}

fn doc(s: &mut S) -> &mut RichTextModel {
    &mut s.doc
}

fn editor(s: &S, cx: &Cx) -> El<S> {
    RichTextEditor::new("ed", "Notes", &s.doc, doc)
        .toolbar(
            RichTextToolbar::new("ed:tools", "Formatting")
                .item(RichAction::Bold, "Bold")
                .item(RichAction::Italic, "Italic")
                .item(RichAction::List, "List"),
        )
        .layout(s.layout.clone())
        .on_change(|s: &mut S, _, _| s.edits += 1)
        .build(cx)
}

fn runtime(text: &str, layout: RichLayout) -> Runtime<S> {
    let state = S {
        doc: RichTextModel::new(text),
        edits: 0,
        layout,
    };
    let mut rt = Runtime::new(state, editor, (900.0, 600.0), 1.0, false);
    rt.frame();
    rt
}

fn select(rt: &mut Runtime<S>, from: usize, to: usize) {
    rt.focus("ed:source");
    rt.update(|_, a| a.set_selection("ed:source", from, to));
    rt.frame();
}

#[test]
fn the_bold_button_wraps_the_selection_and_keeps_it_selected() {
    let mut rt = runtime("make it loud", RichLayout::Split);
    select(&mut rt, 8, 12);
    assert!(rt.press_key("ed:tools:bold"));
    rt.frame();
    assert_eq!(rt.state().doc.text(), "make it **loud**");
    assert_eq!(rt.state().edits, 1);
    let sel = rt.selection_of("ed:source").expect("the source is a field");
    assert_eq!(
        (sel.anchor.min(sel.head), sel.anchor.max(sel.head)),
        (10, 14)
    );
    assert!(has(&node(&mut rt, "ed:tools:bold"), "checked"));

    // Pressed again, it takes the markers away.
    assert!(rt.press_key("ed:tools:bold"));
    rt.frame();
    assert_eq!(rt.state().doc.text(), "make it loud");
}

#[test]
fn the_toolbar_lights_the_formats_at_the_caret() {
    let mut rt = runtime("plain _slanted_", RichLayout::Split);
    select(&mut rt, 2, 2);
    assert!(has(&node(&mut rt, "ed:tools:italic"), "unchecked"));
    select(&mut rt, 9, 9);
    assert!(has(&node(&mut rt, "ed:tools:italic"), "checked"));
    assert!(has(&node(&mut rt, "ed:tools:bold"), "unchecked"));
}

#[test]
fn chords_format_only_while_the_source_has_the_focus() {
    let mut rt = runtime("one two", RichLayout::Split);
    rt.set_shortcuts(RichTextEditor::shortcuts(Shortcuts::new(), "ed", doc));
    select(&mut rt, 4, 7);
    rt.key_down(&KeyEvent::new("i").cmd());
    rt.frame();
    assert_eq!(rt.state().doc.text(), "one _two_");

    rt.focus("ed:tools:list");
    rt.frame();
    rt.key_down(&KeyEvent::new("b").cmd());
    rt.frame();
    assert_eq!(rt.state().doc.text(), "one _two_");
}

#[test]
fn the_switch_shows_the_source_or_the_preview() {
    let layout = RichLayout::Switch {
        label: "View".into(),
        source: "Write".into(),
        preview: "Preview".into(),
    };
    let mut rt = runtime("# Title", layout);
    assert!(rt.rect_of("ed:source").is_some());
    assert!(rt.rect_of("ed:preview-frame").is_none());
    assert!(rt.press_key("ed:mode:1"));
    rt.frame();
    assert!(rt.state().doc.showing_preview());
    assert!(rt.rect_of("ed:source").is_none());
    assert!(rt.rect_of("ed:preview-frame").is_some());
}
