//! Safety and invariant tests for `ComposerModel` and `Composer`: inverted/OOB/non-boundary
//! replacement ranges, overlapping and trailing mark handling across shorter and multi-byte UTF-8
//! edits, attachment removal and disabled-state guards, and 0 Hz idle settling.

#![forbid(unsafe_code)]

use std::ops::Range;

use weft::{Cx, El, Mark, Runtime, col};
use weft_kit::{
    Attachment, Composer, ComposerEvent, ComposerModel, Outgoing, SuggestEvent, Suggestion, Trigger,
};

fn assert_marks_valid(model: &ComposerModel) {
    let text = model.text();
    for m in model.marks() {
        assert!(
            m.range.start <= m.range.end,
            "inverted mark range {:?} in {text:?}",
            m.range
        );
        assert!(
            m.range.end <= text.len(),
            "out-of-bounds mark range {:?} in {text:?} (len {})",
            m.range,
            text.len()
        );
        assert!(
            text.is_char_boundary(m.range.start) && text.is_char_boundary(m.range.end),
            "mark range {:?} is not on UTF-8 char boundaries in {text:?}",
            m.range
        );
    }
}

#[test]
fn replace_rejects_inverted_oob_and_non_boundary_ranges_without_panicking() {
    let mut model = ComposerModel::new();
    model.apply(ComposerEvent::Edit("hello world".into()));
    let initial_mark = Mark::new(6..11, "mention", "world");
    model.apply(ComposerEvent::Marks(vec![initial_mark.clone()]));

    // Inverted range (start > end) must be rejected without panicking.
    model.apply(ComposerEvent::Suggest(SuggestEvent::Replace {
        range: Range { start: 5, end: 2 },
        with: "@ada ".into(),
    }));
    assert_eq!(model.text(), "hello world");
    assert_eq!(model.marks(), std::slice::from_ref(&initial_mark));
    assert_marks_valid(&model);

    // Out-of-bounds range must be rejected without panicking.
    model.apply(ComposerEvent::Suggest(SuggestEvent::Replace {
        range: 0..99,
        with: "nope".into(),
    }));
    assert_eq!(model.text(), "hello world");
    assert_eq!(model.marks(), std::slice::from_ref(&initial_mark));
    assert_marks_valid(&model);

    // Non-char-boundary range inside multi-byte UTF-8 must be rejected without panicking.
    let mut utf8 = ComposerModel::new();
    utf8.apply(ComposerEvent::Edit("🚀 hi".into()));
    utf8.apply(ComposerEvent::Suggest(SuggestEvent::Replace {
        range: 1..4,
        with: "x".into(),
    }));
    assert_eq!(utf8.text(), "🚀 hi");
    assert_marks_valid(&utf8);
}

#[test]
fn replace_drops_overlapping_marks_without_leaving_corrupt_ranges() {
    // 1. Replacing a range overlapping an existing mark with shorter text must drop the mark
    //    instead of leaving an out-of-bounds range.
    let mut model = ComposerModel::new();
    model.apply(ComposerEvent::Edit("hi @Cabal!".into()));
    model.apply(ComposerEvent::Marks(vec![Mark::new(
        3..9,
        "mention",
        "cabal",
    )]));
    model.apply(ComposerEvent::Suggest(SuggestEvent::Replace {
        range: 5..10,
        with: "!".into(),
    }));
    assert_eq!(model.text(), "hi @C!");
    assert!(
        model.marks().is_empty(),
        "partially overlapping mark should be dropped, got {:?}",
        model.marks()
    );
    assert_marks_valid(&model);

    // 2. Replacing a range overlapping an existing mark with multi-byte UTF-8 must drop the mark
    //    instead of leaving a mid-char-boundary range.
    let mut utf8_overlap = ComposerModel::new();
    utf8_overlap.apply(ComposerEvent::Edit("aa @bb cc".into()));
    utf8_overlap.apply(ComposerEvent::Marks(vec![Mark::new(3..6, "mention", "bb")]));
    utf8_overlap.apply(ComposerEvent::Suggest(SuggestEvent::Replace {
        range: 0..4,
        with: "🚀".into(),
    }));
    assert_eq!(utf8_overlap.text(), "🚀bb cc");
    assert!(
        utf8_overlap.marks().is_empty(),
        "left-overlapping mark should be dropped, got {:?}",
        utf8_overlap.marks()
    );
    assert_marks_valid(&utf8_overlap);

    // 3. Comprehensive overlap shapes: partial left, partial right, contained, enclosing, exact,
    //    and zero-width strictly inside (range.start, range.end).
    let mut shapes = ComposerModel::new();
    shapes.apply(ComposerEvent::Edit("0123456789abcdef".into()));
    shapes.apply(ComposerEvent::Marks(vec![
        Mark::new(0..4, "before-adj", "keep-before"),
        Mark::new(2..6, "overlap-left", "drop-1"),
        Mark::new(4..10, "exact", "drop-2"),
        Mark::new(5..8, "contained", "drop-3"),
        Mark::new(2..12, "enclosing", "drop-4"),
        Mark::new(8..12, "overlap-right", "drop-5"),
        Mark::new(6..6, "zero-inside", "drop-6"),
        Mark::new(10..14, "after-adj", "shift-after"),
    ]));
    shapes.apply(ComposerEvent::Suggest(SuggestEvent::Replace {
        range: 4..10,
        with: "XY".into(),
    }));
    assert_eq!(shapes.text(), "0123XYabcdef");
    assert_eq!(
        shapes.marks(),
        &[
            Mark::new(0..4, "before-adj", "keep-before"),
            Mark::new(6..10, "after-adj", "shift-after"),
        ]
    );
    assert_eq!(&shapes.text()[0..4], "0123");
    assert_eq!(&shapes.text()[6..10], "abcd");
    assert_marks_valid(&shapes);
}

#[test]
fn replace_shifts_trailing_marks_for_shorter_and_multibyte_utf8_replacements() {
    // Shorter replacement before a trailing mark must shift cleanly without underflow.
    let mut model = ComposerModel::new();
    model.apply(ComposerEvent::Edit("/summarize @Ada and @Grace".into()));
    model.apply(ComposerEvent::Marks(vec![
        Mark::new(11..15, "mention", "ada"),
        Mark::new(20..26, "mention", "grace"),
    ]));
    model.apply(ComposerEvent::Suggest(SuggestEvent::Replace {
        range: 0..10,
        with: "/s".into(),
    }));
    assert_eq!(model.text(), "/s @Ada and @Grace");
    assert_eq!(
        model.marks(),
        &[
            Mark::new(3..7, "mention", "ada"),
            Mark::new(12..18, "mention", "grace"),
        ]
    );
    assert_eq!(&model.text()[model.marks()[0].range.clone()], "@Ada");
    assert_eq!(&model.text()[model.marks()[1].range.clone()], "@Grace");
    assert_marks_valid(&model);

    // Replacing ASCII before a trailing mark with multi-byte UTF-8 ("🚀", 4 bytes) preserves
    // valid UTF-8 char boundaries and keeps leading marks untouched.
    let mut utf8 = ComposerModel::new();
    utf8.apply(ComposerEvent::Edit("@Ada /go @Grace".into()));
    utf8.apply(ComposerEvent::Marks(vec![
        Mark::new(0..4, "mention", "ada"),
        Mark::new(9..15, "mention", "grace"),
    ]));
    utf8.apply(ComposerEvent::Suggest(SuggestEvent::Replace {
        range: 5..8,
        with: "🚀".into(),
    }));
    assert_eq!(utf8.text(), "@Ada 🚀 @Grace");
    assert_eq!(
        utf8.marks(),
        &[
            Mark::new(0..4, "mention", "ada"),
            Mark::new(10..16, "mention", "grace"),
        ]
    );
    assert_eq!(&utf8.text()[utf8.marks()[0].range.clone()], "@Ada");
    assert_eq!(&utf8.text()[utf8.marks()[1].range.clone()], "@Grace");
    assert_marks_valid(&utf8);

    // Replacing multi-byte UTF-8 ("🚀") with shorter ASCII shifts trailing marks cleanly.
    utf8.apply(ComposerEvent::Suggest(SuggestEvent::Replace {
        range: 5..9,
        with: "!".into(),
    }));
    assert_eq!(utf8.text(), "@Ada ! @Grace");
    assert_eq!(
        utf8.marks(),
        &[
            Mark::new(0..4, "mention", "ada"),
            Mark::new(7..13, "mention", "grace"),
        ]
    );
    assert_eq!(&utf8.text()[utf8.marks()[1].range.clone()], "@Grace");
    assert_marks_valid(&utf8);
}

#[test]
fn apply_handles_nonexistent_remove_and_prunes_invalid_marks_on_edit() {
    let mut model = ComposerModel::new();
    model.attach(Attachment::new("a1", "notes.txt"));
    model.apply(ComposerEvent::Remove("missing".into()));
    assert_eq!(model.attachments(), &[Attachment::new("a1", "notes.txt")]);

    model.apply(ComposerEvent::Edit("hello @Ada".into()));
    model.apply(ComposerEvent::Marks(vec![
        Mark::new(6..10, "mention", "ada"),
        Mark::new(Range { start: 9, end: 3 }, "bad", "inverted"),
        Mark::new(0..50, "bad", "oob"),
    ]));
    assert_eq!(model.marks(), &[Mark::new(6..10, "mention", "ada")]);
    assert_marks_valid(&model);

    // Shortening text directly via Edit prunes marks that are now out of bounds.
    model.apply(ComposerEvent::Edit("hi".into()));
    assert!(model.marks().is_empty());
    assert_marks_valid(&model);

    // Switching text to multi-byte UTF-8 prunes marks that now land mid-character.
    model.apply(ComposerEvent::Edit("abcd".into()));
    model.apply(ComposerEvent::Marks(vec![Mark::new(0..2, "tag", "ab")]));
    model.apply(ComposerEvent::Edit("🚀".into()));
    assert!(model.marks().is_empty());
    assert_marks_valid(&model);
}

struct App {
    composer: ComposerModel,
    disabled: bool,
    sent: Vec<Outgoing>,
}

fn view(s: &App, cx: &Cx) -> El<App> {
    col().w(480.0).pad(12.0).child(
        Composer::new("chat", "Message", "Send")
            .placeholder("Write a message")
            .disabled(s.disabled)
            .suggestions("Suggestions", "No match", [Trigger::new('@')], |_| {
                vec![Suggestion::new("Ada").mark("mention", "ada")]
            })
            .bind(&s.composer, |s: &mut App| &mut s.composer)
            .on_send(|s: &mut App, _, out| s.sent.push(out))
            .build(cx),
    )
}

#[test]
fn disabled_composer_blocks_attachment_remove_and_send() {
    let mut composer = ComposerModel::new();
    composer.apply(ComposerEvent::Edit("hello".into()));
    composer.attach(Attachment::new("f1", "spec.md"));

    let mut rt = Runtime::new(
        App {
            composer,
            disabled: true,
            sent: Vec::new(),
        },
        view,
        (520.0, 320.0),
        1.0,
        false,
    );
    rt.frame();
    rt.press_key("chat:att:f1:remove");
    rt.press_key("chat:send");
    rt.frame();

    assert_eq!(
        rt.state().composer.attachments(),
        &[Attachment::new("f1", "spec.md")],
        "disabled composer must not remove attachments"
    );
    assert!(
        rt.state().sent.is_empty(),
        "disabled composer must not send"
    );
}

#[test]
fn composer_renders_and_settles_at_zero_hz_idle() {
    let mut composer = ComposerModel::new();
    composer.apply(ComposerEvent::Edit("hi @Ada".into()));
    composer.apply(ComposerEvent::Marks(vec![Mark::new(
        3..7,
        "mention",
        "ada",
    )]));
    composer.attach(Attachment::new("f1", "notes.pdf"));

    let mut rt = Runtime::new(
        App {
            composer,
            disabled: false,
            sent: Vec::new(),
        },
        view,
        (520.0, 320.0),
        1.0,
        false,
    );
    for _ in 0..30 {
        rt.advance(1.0 / 60.0);
    }
    rt.frame();

    assert!(rt.rect_of("chat").is_some());
    assert!(rt.rect_of("chat:field").is_some());
    assert!(rt.rect_of("chat:att:f1").is_some());
    assert!(!rt.is_animating(), "composer should not animate while idle");
    assert!(
        rt.frame_delay().is_none(),
        "unfocused resting composer should have no idle timer (0 Hz), got {:?}",
        rt.frame_delay()
    );
}
