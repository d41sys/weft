//! Integration tests for the VT500 / ANSI screen (`AnsiScreen`).

use weft_tsp::{
    AnsiColor, AnsiScreen, MAX_COLS, MAX_INTERNED_LINKS, MAX_ROWS, MAX_SCROLLBACK, PromptMark,
};

#[test]
fn clamps_zero_and_oversized_dimensions_safely() {
    let mut s = AnsiScreen::new(0, 0);
    assert_eq!(s.size(), (1, 1));
    s.feed_str("hello");
    assert_eq!(s.line_text(0), "o");

    s.resize(9_999, 9_999);
    assert_eq!(s.size(), (MAX_COLS, MAX_ROWS));
    s.resize(0, 0);
    assert_eq!(s.size(), (1, 1));
}

#[test]
fn cursor_motion_erase_and_editing_ops() {
    let mut s = AnsiScreen::new(10, 4);
    s.feed_str("0123456789");
    // Move to row 1 col 3 (1-based: 1;3), delete 2 chars (`23`), insert 1 blank
    s.feed_str("\x1b[1;3H\x1b[2P\x1b[1@X");
    assert_eq!(s.line_text(0), "01X456789");

    // Erase 3 chars at col 4 (`456` -> spaces)
    s.feed_str("\x1b[1;4H\x1b[3X");
    assert_eq!(s.line_text(0), "01X   789");

    // Erase to end of line from col 4
    s.feed_str("\x1b[1;4H\x1b[0K");
    assert_eq!(s.line_text(0), "01X");

    // Cursor movement A/B/C/D and tab/BS
    s.feed_str("\x1b[2;1Hhello\x08!\r\n\tZ");
    assert_eq!(s.line_text(1), "hell!");
    assert_eq!(s.cell(2, 8).unwrap().ch, 'Z');

    // Erase entire screen
    s.feed_str("\x1b[2J");
    assert_eq!(s.line_text(0), "");
    assert_eq!(s.line_text(1), "");
}

#[test]
fn saturating_csi_params_never_overflow() {
    let mut s = AnsiScreen::new(20, 5);
    s.feed_str("abc");
    s.feed_str("\x1b[9999999999999999999999A");
    s.feed_str("\x1b[9999999999999999999999B");
    s.feed_str("\x1b[9999999999999999999999C");
    s.feed_str("\x1b[9999999999999999999999D");
    s.feed_str("\x1b[9999999999999999999999;9999999999999999999999H");
    s.feed_str(
        "\x1b[9999999999999999999999X\x1b[9999999999999999999999P\x1b[9999999999999999999999@",
    );
    assert_eq!(s.cursor(), (4, 19));
}

#[test]
fn deferred_right_margin_wrap_xenl() {
    let mut s = AnsiScreen::new(5, 2);
    // Exact width on row 0 sets pending_wrap without wrapping yet.
    s.feed_str("ABCDE");
    assert_eq!(s.cursor(), (0, 4));
    assert!(s.pending_wrap());
    assert_eq!(s.scrollback_len(), 0);

    // CR+LF clears pending_wrap so 'F' lands on row 1, NOT row 2!
    s.feed_str("\r\nF");
    assert_eq!(s.line_text(0), "ABCDE");
    assert_eq!(s.line_text(1), "F");
    assert_eq!(s.cursor(), (1, 1));
    assert!(!s.pending_wrap());

    // Exact width on last row still does NOT scroll until another printable arrives.
    s.feed_str("GHIJ");
    assert_eq!(s.line_text(1), "FGHIJ");
    assert!(s.pending_wrap());
    assert_eq!(s.scrollback_len(), 0);

    // Next printable triggers wrap + scroll of row 0 into scrollback.
    s.feed_str("K");
    assert_eq!(s.scrollback_len(), 1);
    assert_eq!(s.styled_scrollback()[0].plain_text(), "ABCDE");
    assert_eq!(s.line_text(0), "FGHIJ");
    assert_eq!(s.line_text(1), "K");
}

#[test]
fn alternate_screen_preserves_main_buffer_and_cursor() {
    let mut s = AnsiScreen::new(20, 4);
    s.feed_str("main line 1\r\nmain line 2");
    let saved_cursor = s.cursor();
    assert!(!s.is_alt_screen());

    s.feed_str("\x1b[?1049hALT CONTENT\r\nline2\r\nline3\r\nline4\r\nline5");
    assert!(s.is_alt_screen());
    assert_eq!(s.scrollback_len(), 0, "alt screen does not push scrollback");
    assert_eq!(s.line_text(3), "line5");

    s.feed_str("\x1b[?1049l");
    assert!(!s.is_alt_screen());
    assert_eq!(s.cursor(), saved_cursor);
    assert_eq!(s.line_text(0), "main line 1");
    assert_eq!(s.line_text(1), "main line 2");
}

#[test]
fn sgr_16_256_rgb_semicolon_and_itu_colon_subparams() {
    let mut s = AnsiScreen::new(40, 4);
    // Bold + italic + underline + strike + inverse + 16-color fg + bright bg
    s.feed_str("\x1b[1;2;3;4;7;9;31;102mA\x1b[0m");
    // 256-color semicolon & colon
    s.feed_str("\x1b[38;5;208;48:5:17mB\x1b[0m");
    // 24-bit RGB semicolon
    s.feed_str("\x1b[38;2;10;20;30;48;2;40;50;60mC\x1b[0m");
    // 24-bit RGB ITU T.416 colon with empty colorspace id (38:2::r:g:b) + shorthand (48:2:r:g:b)
    s.feed_str("\x1b[38:2::255:128:0;48:2:1:2:3;4:3mD\x1b[4:0mE");

    let a = s.cell(0, 0).unwrap().attrs;
    assert!(a.bold && a.dim && a.italic && a.underline && a.inverse && a.strike);
    assert_eq!(a.fg, AnsiColor::Indexed(1));
    assert_eq!(a.bg, AnsiColor::Indexed(10));

    let b = s.cell(0, 1).unwrap().attrs;
    assert_eq!(b.fg, AnsiColor::Indexed(208));
    assert_eq!(b.bg, AnsiColor::Indexed(17));

    let c = s.cell(0, 2).unwrap().attrs;
    assert_eq!(c.fg, AnsiColor::Rgb(10, 20, 30));
    assert_eq!(c.bg, AnsiColor::Rgb(40, 50, 60));

    let d = s.cell(0, 3).unwrap().attrs;
    assert_eq!(d.fg, AnsiColor::Rgb(255, 128, 0));
    assert_eq!(d.bg, AnsiColor::Rgb(1, 2, 3));
    assert!(d.underline);

    let e = s.cell(0, 4).unwrap().attrs;
    assert!(!e.underline);
}

#[test]
fn osc8_hyperlinks_and_osc133_prompt_marks() {
    let mut s = AnsiScreen::new(40, 6);
    s.feed_str("\x1b]133;A\x07$ \x1b]133;B\x07ls\r\n");
    s.feed_str("\x1b]133;C\x1b\\");
    s.feed_str("\x1b]8;;https://example.org/docs\x1b\\docs\x1b[0m!\x1b]8;;\x1b\\ plain\r\n");
    s.feed_str("\x1b]133;D;0\x07");

    let lines = s.styled_lines();
    assert_eq!(lines[0].prompt_mark, Some(PromptMark::CommandStart));
    assert_eq!(lines[1].prompt_mark, Some(PromptMark::OutputStart));
    assert_eq!(
        lines[2].prompt_mark,
        Some(PromptMark::CommandFinished(Some(0)))
    );

    // OSC 8 hyperlink survives SGR 0 reset on '!' and clears after empty OSC 8.
    assert_eq!(lines[1].spans[0].text, "docs!");
    assert_eq!(
        lines[1].spans[0].link.as_deref(),
        Some("https://example.org/docs")
    );
    assert_eq!(lines[1].spans[1].text, " plain");
    assert_eq!(lines[1].spans[1].link, None);

    assert_eq!(
        s.prompt_marks(),
        &[
            (0, PromptMark::PromptStart),
            (0, PromptMark::CommandStart),
            (1, PromptMark::OutputStart),
            (2, PromptMark::CommandFinished(Some(0))),
        ]
    );

    // Interned link table is strictly capped at MAX_INTERNED_LINKS
    for i in 0..(MAX_INTERNED_LINKS + 50) {
        s.feed_str(&format!("\x1b]8;;https://example.org/{i}\x07x\x1b]8;;\x07"));
    }
    assert_eq!(s.interned_links().len(), MAX_INTERNED_LINKS);
}

#[test]
fn chunk_split_utf8_and_invalid_sequences() {
    let mut s = AnsiScreen::new(30, 2);
    // Feed 2-byte, 3-byte, and 4-byte UTF-8 one byte at a time.
    let sample = "café ✓ 🚀";
    for byte in sample.as_bytes() {
        s.feed_bytes(&[*byte]);
    }
    assert_eq!(s.line_text(0), sample);

    // Invalid bytes (stray continuation, overlong 0xC0, surrogate 0xED 0xA0 0x80, truncated lead before ASCII)
    s.feed_bytes(b"\r\n");
    s.feed_bytes(&[0x80, 0xc0, 0xed, 0xa0, 0x80, 0xe2, b'Z']);
    let line1 = s.line_text(1);
    assert!(line1.contains('\u{FFFD}'));
    assert!(line1.ends_with('Z'));
}

#[test]
fn scrollback_is_capped_at_max_scrollback() {
    let mut s = AnsiScreen::new(10, 2);
    for i in 0..(MAX_SCROLLBACK + 100) {
        s.feed_str(&format!("L{i}\r\n"));
    }
    assert_eq!(s.scrollback_len(), MAX_SCROLLBACK);
}

#[test]
fn osc8_uri_preserves_utf8_containing_0x9c_continuation_byte() {
    let mut s = AnsiScreen::new(40, 2);
    // '✓' is UTF-8 0xE2 0x9C 0x93; its 0x9C byte must NOT terminate OSC 8 prematurely.
    s.feed_str("\x1b]8;;https://example.org/✓/ok\x1b\\done\x1b]8;;");
    // Standalone C1 ST (0x9C) closes the link cleanly.
    s.feed_bytes(&[0x9c]);
    s.feed_str(" plain");

    let lines = s.styled_lines();
    assert_eq!(lines[0].spans[0].text, "done");
    assert_eq!(
        lines[0].spans[0].link.as_deref(),
        Some("https://example.org/✓/ok")
    );
    assert_eq!(lines[0].spans[1].text, " plain");
    assert_eq!(lines[0].spans[1].link, None);
}

#[test]
fn excess_csi_params_and_subparams_are_ignored_not_coalesced() {
    let mut s = AnsiScreen::new(20, 2);
    // 15 leading zeros + param #16 = 31 (red fg), followed by excess param #17 = 999.
    // Excess param #17 must be ignored rather than coalesced into 31999.
    s.feed_str("\x1b[0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;31;999mA\x1b[0m");
    assert_eq!(s.cell(0, 0).unwrap().attrs.fg, AnsiColor::Indexed(1));

    // 38:2:0:10:20:30 plus extra colon sub-parameters beyond MAX_CSI_SUBPARAMS (8),
    // followed by a valid next ';' parameter (1 = bold).
    s.feed_str("\x1b[38:2:0:10:20:30:0:0:0:999:888;1mB\x1b[0m");
    let b = s.cell(0, 1).unwrap().attrs;
    assert_eq!(b.fg, AnsiColor::Rgb(10, 20, 30));
    assert!(b.bold);
}
