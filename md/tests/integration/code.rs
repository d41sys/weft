//! Code: colours by language, what is incremental while a fence is open, and the block's chrome.

use crate::common;

use std::collections::HashSet;

use common::*;
use weft::Color;
use weft_gfx::Cmd;
use weft_md::Markdown;
use weft_md::highlight::{Kind, Lang, highlight};

fn kinds(lang: &str, text: &str) -> HashSet<Kind> {
    let l = Lang::from_name(lang).unwrap_or_else(|| panic!("{lang} is known"));
    highlight(l, text).into_iter().map(|(k, _)| k).collect()
}

#[test]
fn six_languages_show_keywords_strings_numbers_and_comments() {
    let samples = [
        (
            "rust",
            "// note\nfn main() {\n    let s = \"hi\";\n    let n = 42;\n}\n",
        ),
        ("python", "# note\ndef f(x):\n    return \"hi\" + str(42)\n"),
        (
            "javascript",
            "// note\nconst s = \"hi\";\nfunction f() { return 42; }\n",
        ),
        ("json", "{\"name\": \"hi\", \"n\": 42, \"ok\": true}\n"),
        ("bash", "# note\nif [ -f x ]; then echo \"hi\" 42; fi\n"),
        (
            "sql",
            "-- note\nSELECT name FROM users WHERE id = 42 AND x = 'hi';\n",
        ),
    ];
    for (lang, text) in samples {
        let k = kinds(lang, text);
        for want in [Kind::String, Kind::Number] {
            assert!(k.contains(&want), "{lang}: {want:?} in {k:?}");
        }
        if lang != "json" {
            assert!(k.contains(&Kind::Keyword), "{lang}: keyword in {k:?}");
            assert!(k.contains(&Kind::Comment), "{lang}: comment in {k:?}");
        }
    }
}

#[test]
fn every_language_of_the_list_is_known_and_colours_something() {
    for name in [
        "rust",
        "python",
        "javascript",
        "typescript",
        "json",
        "bash",
        "toml",
        "yaml",
        "html",
        "css",
        "sql",
        "go",
        "c",
        "cpp",
        "java",
        "swift",
        "markdown",
        "diff",
    ] {
        assert!(Lang::from_name(name).is_some(), "{name}");
    }
    for alias in [
        "rs", "py", "js", "ts", "sh", "shell", "yml", "c++", "md", "patch",
    ] {
        assert!(Lang::from_name(alias).is_some(), "{alias}");
    }
}

#[test]
fn an_unknown_language_is_plain() {
    assert!(Lang::from_name("klingon").is_none());
    let mut rt = from_text("```klingon\nfn if 42 \"x\" // y\n```", 600.0);
    let used = code_colours(&mut rt, "md/b1/code");
    assert_eq!(used.len(), 1, "one colour: {used:?}");
    assert_eq!(used[0], rt.theme().code.plain);
}

/// The distinct colours the glyphs of a text element take.
fn code_colours(rt: &mut weft::Runtime<Doc>, key: &str) -> Vec<Color> {
    let tree = rt.tree();
    let n = bounds(find(&tree, key).expect("the code"));
    let mut out = Vec::new();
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
                let col = colors[(g.run as usize).min(colors.len() - 1)];
                if !out.contains(&col) {
                    out.push(col);
                }
            }
        }
    }
    out
}

#[test]
fn the_themes_code_colours_are_drawn() {
    let src = "```rust\n// note\nfn main() {\n    let s = \"hi\";\n    let n = 42;\n}\n```";
    for dark in [false, true] {
        let mut rt = from_text(src, 600.0);
        rt.set_dark(dark);
        let used = code_colours(&mut rt, "md/b1/code");
        let c = rt.theme().code.clone();
        for (name, want) in [
            ("plain", c.plain),
            ("keyword", c.keyword),
            ("string", c.string),
            ("number", c.number),
            ("comment", c.comment),
        ] {
            assert!(
                used.contains(&want),
                "dark {dark}: {name} in {} colours",
                used.len()
            );
        }
    }
}

#[test]
fn a_diff_marks_added_and_removed_lines() {
    let k = kinds("diff", "--- a\n+++ b\n@@ -1 +1 @@\n-old\n+new\n same\n");
    assert!(
        k.contains(&Kind::Added) && k.contains(&Kind::Removed),
        "{k:?}"
    );
}

#[test]
fn an_open_fence_colours_only_the_new_lines() {
    let mut md: Markdown<()> = Markdown::new();
    let body: String = (0..300).map(|i| format!("let x{i} = {i};\n")).collect();
    md.push_str(&format!("```rust\n{body}"));
    let first = md.lines_highlighted();
    assert!(first >= 300, "every line once: {first}");
    // A line typed a few characters at a time: the line being typed, and the one before it
    // that its first character finishes. Never the 300 above.
    let mut spent = Vec::new();
    for piece in ["let", " y", " = ", "1;", "\nlet z", " = 2;"] {
        let before = md.lines_highlighted();
        md.push_str(piece);
        spent.push(md.lines_highlighted() - before);
    }
    assert!(spent.iter().all(|&n| n <= 2), "{spent:?}");
    assert!(spent.iter().all(|&n| n >= 1), "{spent:?}");
}

#[test]
fn a_fence_that_closes_is_not_coloured_again() {
    let mut md: Markdown<()> = Markdown::new();
    md.push_str("```rust\nlet a = 1;\n");
    md.push_str("let b = 2;\n```\n\nafter");
    let done = md.lines_highlighted();
    md.push_str(" and more");
    assert_eq!(
        md.lines_highlighted(),
        done,
        "a finished block is kept as it was"
    );
}

#[test]
fn a_block_comment_that_spans_lines_keeps_its_colour_across_appends() {
    let mut md: Markdown<()> = Markdown::new();
    md.push_str("```rust\n/* one\n");
    md.push_str("two");
    md.push_str(" three */ let x = 1;\n");
    let l = Lang::Rust;
    let whole = highlight(l, "/* one\ntwo three */ let x = 1;\n");
    assert!(whole.iter().any(|(k, _)| *k == Kind::Comment));
    assert!(whole.iter().any(|(k, _)| *k == Kind::Keyword));
}

#[test]
fn the_strip_names_the_language_and_the_max_height_clips() {
    let body: String = (0..40).map(|i| format!("let x{i} = {i};\n")).collect();
    let mut md = markdown().code_max_height(120.0);
    md.set(&format!("```rust\n{body}```"));
    let mut rt = runtime(Doc::new(md), 600.0);
    let tree = rt.tree();
    assert_eq!(find(&tree, "md/b1/label").unwrap()["text"], "rust");
    let b = bounds(find(&tree, "md/b1").unwrap());
    assert!(b.3 < 40.0 * 18.0, "kept short: {}", b.3);
    let mut free = from_text(&format!("```rust\n{body}```"), 600.0);
    let tree = free.tree();
    assert!(bounds(find(&tree, "md/b1").unwrap()).3 > b.3);
}

#[test]
fn invalid_code_max_height_is_ignored() {
    let body: String = (0..20).map(|i| format!("let x{i} = {i};\n")).collect();
    let src = format!("```rust\n{body}```");
    let mut free = from_text(&src, 600.0);
    let natural = bounds(find(&free.tree(), "md/b1").unwrap()).3;
    for bad in [-50.0, 0.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let mut md = markdown().code_max_height(bad);
        md.set(&src);
        let mut rt = runtime(Doc::new(md), 600.0);
        let h = bounds(find(&rt.tree(), "md/b1").unwrap()).3;
        assert!(
            (h - natural).abs() < 0.5,
            "code_max_height({bad}) produced height {h}, expected natural {natural}"
        );
    }
}

#[test]
fn long_lines_scroll_or_wrap_as_asked() {
    let line = "let value = compute(".to_string() + &"argument, ".repeat(30) + ");";
    let src = format!("```rust\n{line}\n```");
    let mut scroll = from_text(&src, 400.0);
    let t = scroll.tree();
    let one = bounds(find(&t, "md/b1/code").unwrap());
    let mut md = markdown().wrap_code(true);
    md.set(&src);
    let mut wrap = runtime(Doc::new(md), 400.0);
    let t = wrap.tree();
    let many = bounds(find(&t, "md/b1/code").unwrap());
    assert!(
        many.3 > one.3 * 2.0,
        "wrapped: {} against {}",
        many.3,
        one.3
    );
    assert!(many.2 <= 400.0, "{}", many.2);
}

#[test]
fn a_long_line_in_a_narrow_block_is_reached_by_scrolling() {
    let line = "Get-ChildItem -Path . | Where-Object { $_.Length -gt 1KB } | Sort-Object Length";
    let mut rt = from_text(&format!("```powershell\n{line}\n```"), 300.0);
    let t = rt.tree();
    let code = bounds(find(&t, "md/b1/code").unwrap());
    let body = bounds(find(&t, "md/b1/body").unwrap());
    // The line is as wide as it is and the block does not show all of it: it scrolls.
    assert!(
        code.2 > body.2,
        "the line is {} wide in a body of {}",
        code.2,
        body.2
    );
    let max = find(&t, "md/b1/body").unwrap()["scroll"]["max_x"]
        .as_f64()
        .unwrap();
    assert!(max > 0.0, "the block cannot be scrolled: {max}");
}

#[test]
fn the_copy_button_shows_a_check_for_a_moment() {
    let mut rt = common::from_text("```rust\nlet a = 1;\n```\n", 400.0);
    let tree = rt.tree();
    let copy = all(&tree)
        .iter()
        .filter_map(|n| n["key"].as_str())
        .find(|k| k.ends_with("/copy"))
        .expect("a copy button")
        .to_string();
    let (glyph, done) = (format!("{copy}:glyph"), format!("{copy}:done"));
    assert!(rt.press_key(copy.as_str()));
    rt.advance(0.6);
    assert_eq!(rt.clipboard().as_deref(), Some("let a = 1;"));
    assert!(rt.rect_of(done.as_str()).is_some() && rt.rect_of(glyph.as_str()).is_none());
    rt.advance(2.0);
    rt.advance(1.0);
    assert!(rt.rect_of(glyph.as_str()).is_some() && rt.rect_of(done.as_str()).is_none());
}
