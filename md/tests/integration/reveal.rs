//! Words that step in while a reply streams (`Markdown::reveal`): the colour of each word at
//! each step of the clock, what is built for it, and that it ends.

use crate::common;

use common::*;
use weft::{Color, Runtime};
use weft_gfx::Cmd;

/// A little over one step of the reveal's clock (0.05 s), and less than two: each `step()` moves
/// it by exactly one.
const ONE_STEP: f32 = 0.055;

/// The message takes its height at once: words below a height that is held back are not drawn.
fn streaming(chunks: &[&str]) -> Runtime<Doc> {
    let md = markdown().ease(false).reveal(true);
    let doc = Doc::new(md).with_chunks(chunks.iter().map(|c| c.to_string()));
    let mut rt = runtime(doc, 700.0);
    // The first view is what the message already holds: nothing.
    rt.tree();
    rt
}

fn append(rt: &mut Runtime<Doc>) {
    assert!(rt.press_key("append"));
    rt.tree();
}

fn step(rt: &mut Runtime<Doc>) {
    rt.advance(ONE_STEP);
    rt.tree();
}

/// Each word of the text element at `node`, with the opacity its first letter is drawn at (1
/// for the colour the text would have whole).
fn words_of(rt: &mut Runtime<Doc>, node: &serde_json::Value) -> Vec<(String, f32)> {
    let text = node["text"].as_str().expect("a text").to_string();
    let n = bounds(node);
    let mut out = Vec::new();
    for c in &rt.frame().cmds {
        let Cmd::Text {
            origin,
            layout,
            colors,
        } = c
        else {
            continue;
        };
        if (origin.x - n.0).abs() > 0.5 || (origin.y - n.1).abs() > 0.5 {
            continue;
        }
        let mut at = 0;
        for word in text.split_whitespace() {
            at += text[at..].find(word).unwrap();
            let g = layout
                .glyphs
                .iter()
                .find(|g| g.cluster as usize == at)
                .unwrap_or_else(|| panic!("no glyph at {at} of {text:?}"));
            let col: Color = colors[(g.run as usize).min(colors.len() - 1)];
            out.push((word.to_string(), col.a));
            at += word.len();
        }
    }
    out
}

fn words(rt: &mut Runtime<Doc>, key: &str) -> Vec<(String, f32)> {
    let tree = rt.tree();
    let node = find(&tree, key)
        .unwrap_or_else(|| panic!("no {key}"))
        .clone();
    words_of(rt, &node)
}

/// Every word of the message, in reading order, without the marks of a list.
fn every_word(rt: &mut Runtime<Doc>) -> Vec<(String, f32)> {
    let tree = rt.tree();
    let nodes: Vec<_> = by_role(&tree, "text").into_iter().cloned().collect();
    nodes
        .iter()
        .flat_map(|n| words_of(rt, n))
        .filter(|w| w.0 != "\u{2022}")
        .collect()
}

fn near(a: &[f32], b: &[f32]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| (x - y).abs() < 0.01)
}

#[track_caller]
fn expect(rt: &mut Runtime<Doc>, key: &str, want: &[f32]) {
    let got = words(rt, key);
    let a: Vec<f32> = got.iter().map(|w| w.1).collect();
    assert!(near(&a, want), "{got:?}, wanted {want:?}");
}

const P: &str = "md/b1";

#[test]
fn a_word_that_arrives_is_faint_and_grows_to_the_whole_colour_in_three_steps() {
    let mut rt = streaming(&["Hello world"]);
    append(&mut rt);
    expect(&mut rt, P, &[0.25, 0.25]);
    step(&mut rt);
    expect(&mut rt, P, &[0.5, 0.5]);
    step(&mut rt);
    expect(&mut rt, P, &[0.75, 0.75]);
    step(&mut rt);
    expect(&mut rt, P, &[1.0, 1.0]);
}

#[test]
fn each_chunk_has_its_own_steps_and_a_word_still_being_written_does_not_start_over() {
    let mut rt = streaming(&["Hello wor", "ld and more", " words"]);
    append(&mut rt);
    expect(&mut rt, P, &[0.25, 0.25]);
    step(&mut rt);
    // "wor" became "world": the same word, a step on.
    append(&mut rt);
    expect(&mut rt, P, &[0.5, 0.5, 0.25, 0.25]);
    step(&mut rt);
    expect(&mut rt, P, &[0.75, 0.75, 0.5, 0.5]);
    append(&mut rt);
    expect(&mut rt, P, &[0.75, 0.75, 0.5, 0.5, 0.25]);
    step(&mut rt);
    expect(&mut rt, P, &[1.0, 1.0, 0.75, 0.75, 0.5]);
    step(&mut rt);
    step(&mut rt);
    expect(&mut rt, P, &[1.0; 5]);
}

#[test]
fn a_word_cut_by_a_change_of_look_is_one_word() {
    let mut rt = streaming(&["say **bo", "ld** now"]);
    append(&mut rt);
    expect(&mut rt, P, &[0.25, 0.25]);
    step(&mut rt);
    append(&mut rt);
    let got = words(&mut rt, P);
    assert_eq!(got.len(), 3, "{got:?}");
    assert_eq!(got[1].0, "bold");
    let a: Vec<f32> = got.iter().map(|w| w.1).collect();
    assert!(near(&a, &[0.5, 0.5, 0.25]), "{got:?}");
}

#[test]
fn links_and_inline_code_fade_from_their_own_colours() {
    let mut rt = streaming(&["see [the docs](https://example.com) and `code`"]);
    append(&mut rt);
    let tree = rt.tree();
    let n = bounds(find(&tree, P).unwrap());
    let accent = rt.theme().colors.accent;
    let plain = rt.theme().code.plain;
    let mut seen = Vec::new();
    for c in &rt.frame().cmds {
        if let Cmd::Text {
            origin,
            layout,
            colors,
        } = c
            && (origin.x - n.0).abs() < 0.5
            && (origin.y - n.1).abs() < 0.5
        {
            for g in &layout.glyphs {
                seen.push(colors[(g.run as usize).min(colors.len() - 1)]);
            }
        }
    }
    let faint = |c: Color| (c.with_alpha(c.a * 0.25), c);
    let (a, _) = faint(accent);
    let (p, _) = faint(plain);
    assert!(seen.contains(&a), "no faint link in {seen:?}");
    assert!(seen.contains(&p), "no faint code in {seen:?}");
}

#[test]
fn a_block_finished_while_its_words_step_goes_on_stepping_and_the_next_one_starts() {
    let mut rt = streaming(&["alpha beta", " gamma\n\ndelta", " epsilon"]);
    append(&mut rt);
    step(&mut rt);
    append(&mut rt);
    assert_eq!(rt.state().md.finished_blocks(), 1);
    expect(&mut rt, P, &[0.5, 0.5, 0.25]);
    expect(&mut rt, "md/b2", &[0.25]);
    step(&mut rt);
    append(&mut rt);
    expect(&mut rt, P, &[0.75, 0.75, 0.5]);
    expect(&mut rt, "md/b2", &[0.5, 0.25]);
    for _ in 0..4 {
        step(&mut rt);
    }
    expect(&mut rt, P, &[1.0; 3]);
    expect(&mut rt, "md/b2", &[1.0, 1.0]);
}

#[test]
fn what_the_message_held_when_first_drawn_and_what_set_puts_in_place_is_whole() {
    let mut md = markdown().reveal(true);
    md.set("Already here\n\nand here");
    let mut rt = runtime(Doc::new(md), 700.0);
    rt.tree();
    assert!(every_word(&mut rt).iter().all(|w| w.1 == 1.0));
    rt.update(|s, _| s.md.set("Another text\n\nentirely"));
    rt.tree();
    let got = every_word(&mut rt);
    assert_eq!(got.len(), 3);
    assert!(got.iter().all(|w| w.1 == 1.0), "{got:?}");
}

#[test]
fn static_reveal_content_wakes_nothing_on_first_frame_or_after_set() {
    let mut md = markdown().reveal(true);
    md.set("Hello world");
    let mut rt = runtime(Doc::new(md).with_chunks([" streaming".to_string()]), 700.0);
    rt.tree();
    let views = rt.stats().views_run;
    rt.advance(ONE_STEP);
    rt.tree();
    rt.advance(1.0);
    rt.tree();
    assert_eq!(
        rt.stats().views_run,
        views,
        "initial static content with reveal(true) must stay at 0 Hz idle"
    );
    // Subsequent streaming still fades in and wakes the clock.
    append(&mut rt);
    expect(&mut rt, P, &[1.0, 1.0, 0.25]);
    step(&mut rt);
    expect(&mut rt, P, &[1.0, 1.0, 0.5]);
    // Replacing content with set() returns to 0 Hz idle immediately.
    rt.update(|s, _| s.md.set("Static replacement"));
    rt.tree();
    let views = rt.stats().views_run;
    rt.advance(ONE_STEP);
    rt.tree();
    rt.advance(1.0);
    rt.tree();
    assert_eq!(
        rt.stats().views_run,
        views,
        "set() replacement with reveal(true) must stay at 0 Hz idle"
    );
}

#[test]
fn reduced_motion_shows_every_word_whole_and_wakes_nothing() {
    let mut rt = streaming(&["Hello world", " and more"]);
    rt.set_reduced_motion(true);
    append(&mut rt);
    expect(&mut rt, P, &[1.0, 1.0]);
    let views = rt.stats().views_run;
    rt.advance(1.0);
    rt.tree();
    assert_eq!(rt.stats().views_run, views, "the view ran for the clock");
    append(&mut rt);
    expect(&mut rt, P, &[1.0; 4]);
    // Reduced motion going away does not bring back words that were shown.
    rt.set_reduced_motion(false);
    rt.tree();
    expect(&mut rt, P, &[1.0; 4]);
}

#[test]
fn the_window_wakes_for_the_steps_and_stops_when_the_last_word_has_settled() {
    let mut rt = streaming(&["one two three"]);
    append(&mut rt);
    let views = rt.stats().views_run;
    for _ in 0..3 {
        step(&mut rt);
    }
    // One view for each step the words were still changing in.
    assert_eq!(rt.stats().views_run - views, 3);
    expect(&mut rt, P, &[1.0; 3]);
    let views = rt.stats().views_run;
    for _ in 0..40 {
        step(&mut rt);
    }
    assert!(
        rt.stats().views_run - views <= 1,
        "the view ran {} times with nothing stepping",
        rt.stats().views_run - views
    );
}

#[test]
fn a_step_builds_the_open_block_only_and_parses_nothing() {
    let mut md = markdown().reveal(true);
    let text: Vec<String> = (0..300)
        .map(|i| format!("Paragraph number {i} has a few words in it, some **bold** and `code`."))
        .collect();
    md.set(&text.join("\n\n"));
    let chunks = [" and a tail of new words".to_string()];
    let mut rt = runtime(Doc::new(md).with_chunks(chunks), 700.0);
    rt.tree();
    assert_eq!(rt.state().md.finished_blocks(), 299);
    let parsed = rt.state().md.blocks_parsed();
    append(&mut rt);
    assert_eq!(rt.state().md.blocks_parsed(), parsed + 1);
    for _ in 0..3 {
        let (shaped, built, parsed) = (
            rt.stats().texts_shaped,
            rt.stats().memos_run,
            rt.state().md.blocks_parsed(),
        );
        step(&mut rt);
        let s = rt.stats();
        // The words keep their shapes: only the open block's text may be shaped, and a change
        // of colour alone is not a new text.
        assert!(
            s.texts_shaped - shaped <= 1,
            "{} texts shaped for a step",
            s.texts_shaped - shaped
        );
        assert_eq!(s.memos_run - built, 1, "one block built for a step");
        assert_eq!(
            rt.state().md.blocks_parsed(),
            parsed,
            "nothing parsed for a step"
        );
    }
}

#[test]
fn without_the_option_words_are_whole_and_nothing_wakes() {
    let doc = Doc::new(markdown().ease(false)).with_chunks(["Hello world".to_string()]);
    let mut rt = runtime(doc, 700.0);
    rt.tree();
    append(&mut rt);
    expect(&mut rt, P, &[1.0, 1.0]);
    let views = rt.stats().views_run;
    rt.advance(1.0);
    rt.tree();
    assert_eq!(rt.stats().views_run, views);
}

#[test]
fn a_list_and_a_table_step_in_by_the_words_of_their_items_and_cells() {
    let mut rt = streaming(&[
        "- one two\n- thr",
        "ee four\n\n| a | b |\n|---|---|\n| c d | e",
        "f |",
    ]);
    append(&mut rt);
    let got = every_word(&mut rt);
    let names: Vec<&str> = got.iter().map(|w| w.0.as_str()).collect();
    assert_eq!(names, ["one", "two", "thr"], "{got:?}");
    assert!(got.iter().all(|w| w.1 == 0.25), "{got:?}");
    step(&mut rt);
    append(&mut rt);
    let got = every_word(&mut rt);
    let named: Vec<(&str, f32)> = got.iter().map(|w| (w.0.as_str(), w.1)).collect();
    // The words of the first chunk are a step on; "three" is the word that was being written;
    // the words of the table's cells came with this chunk.
    assert_eq!(&named[..2], [("one", 0.5), ("two", 0.5)], "{got:?}");
    assert_eq!(named[2], ("three", 0.5), "{got:?}");
    assert_eq!(named[3], ("four", 0.25), "{got:?}");
    let tail: Vec<f32> = got[4..].iter().map(|w| w.1).collect();
    assert!(tail.iter().all(|&a| a == 0.25), "{got:?}");
    for _ in 0..3 {
        step(&mut rt);
    }
    append(&mut rt);
    assert!(every_word(&mut rt).iter().filter(|w| w.1 < 1.0).count() <= 1);
}

#[test]
fn streamed_callout_and_footnote_words_reveal_inside_their_blocks() {
    let mut rt = streaming(&["> [!NOTE]\n> New note.\n\nRead this[^a].\n\n[^a]: New source."]);
    append(&mut rt);
    let got = every_word(&mut rt);
    for word in ["New", "note.", "source."] {
        assert!(got.iter().any(|(s, a)| s == word && *a == 0.25), "{got:?}");
    }
    for _ in 0..3 {
        step(&mut rt);
    }
    assert!(every_word(&mut rt).iter().all(|(_, a)| *a == 1.0));
}
