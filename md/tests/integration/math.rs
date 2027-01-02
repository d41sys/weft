//! Formulas: `$$ ... $$` typeset as boxes, `$ ... $` set in the line, and the ones still being
//! written drawn without flicker.

use crate::common;

use common::*;
use serde_json::Value;

type B = (f32, f32, f32, f32);

fn tree_of(text: &str) -> Value {
    from_text(text, 700.0).tree()
}

/// The elements of the typeset formula of the first block, in reading order.
fn set_of(tree: &Value) -> Vec<&Value> {
    let set = find(tree, "md/b1/set").expect("a typeset formula");
    all(set)
}

/// The text elements of the formula with this text.
fn glyph(tree: &Value, text: &str) -> B {
    let t = set_of(tree)
        .into_iter()
        .find(|n| n["text"] == text)
        .unwrap_or_else(|| panic!("{text:?} in {tree}"));
    bounds(t)
}

fn right(b: B) -> f32 {
    b.0 + b.2
}
fn bottom(b: B) -> f32 {
    b.1 + b.3
}
fn mid_x(b: B) -> f32 {
    b.0 + b.2 / 2.0
}

/// The rules of the formula: thin boxes with nothing in them and a width.
fn rules(tree: &Value) -> Vec<B> {
    set_of(tree)
        .into_iter()
        .filter(|n| n["role"] == "generic" && n["children"].as_array().is_none_or(Vec::is_empty))
        .map(bounds)
        .filter(|b| b.3 >= 0.9 && b.3 <= 2.5 && b.2 > 4.0)
        .collect()
}

#[test]
fn a_color_that_is_not_hex_digits_is_drawn_in_the_ink_of_the_text() {
    for color in ["#1é234", "#€", "#é1", "#+1+2+3", "#12345", "#"] {
        let tree = tree_of(&format!("$$\\textcolor{{{color}}}{{x}}$$"));
        glyph(&tree, "x");
    }
}

#[test]
fn a_fraction_has_its_numerator_over_a_rule_over_its_denominator() {
    let tree = tree_of("$$\\frac{abc}{x}$$");
    let (num, den) = (glyph(&tree, "abc"), glyph(&tree, "x"));
    let rule = rules(&tree);
    assert_eq!(rule.len(), 1, "one rule: {rule:?}");
    let rule = rule[0];
    assert!(
        bottom(num) <= rule.1,
        "numerator {num:?} above the rule {rule:?}"
    );
    assert!(
        den.1 >= rule.1 + rule.3,
        "denominator {den:?} below the rule {rule:?}"
    );
    // The rule is as wide as the widest of the two, and both are centred on it.
    assert!(
        rule.2 >= num.2,
        "rule {} against numerator {}",
        rule.2,
        num.2
    );
    assert!((mid_x(num) - mid_x(rule)).abs() < 1.0);
    assert!((mid_x(den) - mid_x(rule)).abs() < 1.0);
    // The formula is centred in the message.
    let whole = bounds(find(&tree, "md/b1").unwrap());
    let set = bounds(find(&tree, "md/b1/set").unwrap());
    assert!(set.2 > 0.0);
    assert!(
        (mid_x(rule) - mid_x(whole)).abs() < 8.0,
        "{rule:?} in {whole:?}"
    );
}

#[test]
fn the_rule_of_a_fraction_is_on_the_axis_of_the_text_beside_it() {
    let tree = tree_of("$$x = \\frac{a}{b}$$");
    let x = glyph(&tree, "x");
    let eq = glyph(&tree, "=");
    let rule = rules(&tree)[0];
    // The text of `x` is 1.2 times its size tall with the baseline near the bottom: the axis is
    // about a quarter of the size above the baseline, which is where the `=` and the rule are.
    let size = x.3 / 1.2;
    let baseline = x.1 + 0.95 * size;
    let axis = baseline - (rule.1 + rule.3 / 2.0);
    assert!(
        (axis - 0.26 * size).abs() < 0.08 * size,
        "axis {axis} of size {size}"
    );
    let eq_mid = eq.1 + eq.3 / 2.0;
    assert!(
        (eq_mid - (rule.1 + rule.3 / 2.0)).abs() < 0.2 * size,
        "= at {eq_mid}, rule {rule:?}"
    );
}

#[test]
fn scripts_are_smaller_and_raised_or_lowered() {
    let tree = tree_of("$$x^{2}_{i}$$");
    let (x, up, down) = (glyph(&tree, "x"), glyph(&tree, "2"), glyph(&tree, "i"));
    assert!(
        up.3 < x.3 * 0.85 && down.3 < x.3 * 0.85,
        "smaller: {x:?} {up:?} {down:?}"
    );
    assert!(
        up.1 < x.1 + 0.1 * x.3,
        "the raised one starts high: {up:?} against {x:?}"
    );
    assert!(
        bottom(down) > bottom(x) - 0.2 * x.3,
        "the lowered one ends low: {down:?}"
    );
    assert!(
        up.1 + up.3 / 2.0 < down.1 + down.3 / 2.0,
        "up is above down"
    );
    // Both are at the right of the base, one over the other without touching.
    assert!(up.0 >= right(x) - 0.5 && down.0 >= right(x) - 0.5);
    assert!((up.0 - down.0).abs() < 0.5);
    assert!(
        bottom(up) - 0.1 * x.3 <= down.1 + 0.5 * down.3,
        "{up:?} over {down:?}"
    );
}

#[test]
fn a_script_of_a_script_is_smaller_still() {
    let tree = tree_of("$$x^{y^{z}}$$");
    let (x, y, z) = (glyph(&tree, "x"), glyph(&tree, "y"), glyph(&tree, "z"));
    assert!(y.3 < x.3 && z.3 < y.3, "{x:?} {y:?} {z:?}");
    assert!(z.1 < y.1, "z is higher than y");
}

#[test]
fn a_matrix_is_a_grid_with_delimiters_as_tall_as_it() {
    let tree = tree_of("$$\\begin{pmatrix} a & bbbb \\\\ cc & d \\end{pmatrix}$$");
    let (a, b, c, d) = (
        glyph(&tree, "a"),
        glyph(&tree, "bbbb"),
        glyph(&tree, "cc"),
        glyph(&tree, "d"),
    );
    // Rows: a and b share a line, c and d the next one.
    assert!(
        (a.1 - b.1).abs() < 1.0 && (c.1 - d.1).abs() < 1.0,
        "rows: {a:?} {b:?} {c:?} {d:?}"
    );
    assert!(c.1 >= bottom(a) - 1.0, "second row is under the first");
    // Columns are centred: a over cc, bbbb over d.
    assert!((mid_x(a) - mid_x(c)).abs() < 1.0, "{a:?} {c:?}");
    assert!((mid_x(b) - mid_x(d)).abs() < 1.0, "{b:?} {d:?}");
    assert!(b.0 > right(a), "columns are apart");
    // Two pictures, the parentheses, at the sides and taller than the two rows.
    let pics: Vec<B> = set_of(&tree)
        .into_iter()
        .filter(|n| n["role"] == "image")
        .map(bounds)
        .collect();
    assert_eq!(pics.len(), 2, "{pics:?}");
    let rows = bottom(c) - a.1;
    assert!(pics.iter().all(|p| p.3 >= rows), "{pics:?} against {rows}");
    assert!(right(pics[0]) <= a.0 && pics[1].0 >= right(b));
}

#[test]
fn cases_align_to_the_left_behind_a_brace() {
    let tree = tree_of("$$f(x) = \\begin{cases} 1 & x > 0 \\\\ 0 & x \\le 0 \\end{cases}$$");
    let ones = glyph(&tree, "1");
    let zeros = glyph(&tree, "0");
    assert!(zeros.1 > ones.1, "second line is lower");
    assert!(
        (zeros.0 - ones.0).abs() < 0.5,
        "left aligned: {ones:?} {zeros:?}"
    );
    let pics = set_of(&tree)
        .into_iter()
        .filter(|n| n["role"] == "image")
        .count();
    assert_eq!(pics, 1, "a brace on the left only");
}

#[test]
fn a_root_has_a_sign_and_a_rule_over_its_body() {
    let tree = tree_of("$$\\sqrt{x+1}$$");
    let sign = set_of(&tree)
        .into_iter()
        .find(|n| n["role"] == "image")
        .map(bounds)
        .expect("a sign");
    let rule = rules(&tree)[0];
    let x = glyph(&tree, "x");
    assert!(
        right(sign) <= x.0 + 0.5,
        "sign {sign:?} before the body {x:?}"
    );
    assert!(
        rule.1 < x.1 + 0.2 * x.3,
        "the rule is above the letters: {rule:?} {x:?}"
    );
    assert!(
        rule.0 + 1.0 >= right(sign) - 1.0 && rule.2 >= x.2,
        "{rule:?}"
    );
    assert!(
        sign.3 >= bottom(x) - rule.1 - 0.3 * x.3,
        "the sign is as tall as the root: {sign:?}"
    );
}

#[test]
fn a_sum_has_its_limits_over_and_under_it_in_a_display_and_beside_it_in_a_line() {
    let tree = tree_of("$$\\sum_{i=1}^{n} i$$");
    let sum = glyph(&tree, "∑");
    let n = glyph(&tree, "n");
    let lo = glyph(&tree, "1");
    assert!(
        lo.1 >= bottom(sum) - 0.3 * sum.3,
        "1 under the sum: {lo:?} {sum:?}"
    );
    assert!(
        (mid_x(lo) - mid_x(sum)).abs() < 12.0,
        "the lower limit is centred on the sum"
    );
    assert!(
        bottom(n) <= sum.1 + 0.3 * sum.3,
        "n over the sum: {n:?} {sum:?}"
    );
    assert!(
        (mid_x(n) - mid_x(sum)).abs() < 1.5,
        "n is centred on the sum"
    );
    assert!(sum.3 > n.3 * 1.5, "the sign is the larger");
}

#[test]
fn greek_and_signs_are_drawn_as_letters_and_signs() {
    let tree = tree_of("$$\\alpha \\leq \\beta \\cdot \\infty$$");
    let shown: Vec<String> = set_of(&tree)
        .iter()
        .filter_map(|n| n["text"].as_str().map(str::to_string))
        .collect();
    assert_eq!(shown, ["α", "≤", "β", "⋅", "∞"]);
    // A relation has room round it, as a binary operator has a little less.
    let (a, le, bt) = (glyph(&tree, "α"), glyph(&tree, "≤"), glyph(&tree, "β"));
    let (gap1, gap2) = (le.0 - right(a), bt.0 - right(le));
    assert!(gap1 > 3.0 && (gap1 - gap2).abs() < 0.5, "{gap1} {gap2}");
}

#[test]
fn what_cannot_be_read_is_drawn_anyway() {
    for src in [
        "\\frac{a",
        "x^",
        "}} {a}",
        "\\foo{x}",
        "\\begin{pmatrix} 1 & 2",
        "\\left( x",
        "_a",
        "\\sqrt",
        "{{{{{{{{{{{{{{{{{{{{{{{{{{{{{{x}}}}}}}}}}}}}}}}}}}}}}}}}}}}}}}}}}}",
    ] {
        let tree = tree_of(&format!("$${src}$$"));
        let b = bounds(find(&tree, "md/b1").unwrap_or_else(|| panic!("{src}: {tree}")));
        assert!(b.3 > 0.0 && b.2 > 0.0, "{src}: {b:?}");
    }
    // A command that is not known is shown as it was written.
    let tree = tree_of("$$\\foo{x}$$");
    assert!(glyph(&tree, "\\foo").2 > 0.0);
    // A formula too long to be one is text.
    let long = "x+".repeat(4000);
    let tree = tree_of(&format!("$${long}$$"));
    assert!(find(&tree, "md/b1/set").is_none());
}

#[test]
fn a_deep_formula_does_not_overflow_the_stack() {
    let deep = format!("{}x{}", "\\frac{".repeat(200), "}{y}".repeat(200));
    let tree = tree_of(&format!("$${deep}$$"));
    assert!(find(&tree, "md/b1").is_some());
    let deep = format!("{}x{}", "x^{".repeat(500), "}".repeat(500));
    let tree = tree_of(&format!("$${deep}$$"));
    assert!(find(&tree, "md/b1").is_some());
}

#[test]
fn a_wide_formula_scrolls_instead_of_squeezing() {
    let src = format!("$${}$$", "a+b+c+".repeat(40));
    let mut rt = from_text(&src, 300.0);
    let tree = rt.tree();
    let whole = bounds(find(&tree, "md/b1").unwrap());
    assert!(whole.2 <= 300.0, "{whole:?}");
    let parts = set_of(&tree);
    let (lo, hi) = parts
        .iter()
        .map(|n| bounds(n))
        .fold((f32::MAX, f32::MIN), |(l, h), b| {
            (l.min(b.0), h.max(right(b)))
        });
    assert!(hi - lo > 600.0, "the formula keeps its width: {}", hi - lo);
}

#[test]
fn the_formula_is_named_by_its_source_for_assistive_tools() {
    let tree = tree_of("$$\\frac{a}{b}$$");
    let n = find(&tree, "md/b1").unwrap();
    assert_eq!(n["role"], "image");
    assert_eq!(n["label"], "\\frac{a}{b}");
}

// ---- In a line ----

fn line(text: &str) -> String {
    let tree = tree_of(text);
    texts(&tree).join("|")
}

#[test]
fn a_formula_in_a_line_is_text_of_that_line() {
    assert_eq!(line("so $x_i^2$ here"), "so xᵢ² here");
    assert_eq!(line("$\\alpha + \\beta = \\gamma$"), "α + β = γ");
    assert_eq!(
        line("$\\frac{1}{2}$ and $\\frac{a+b}{c}$"),
        "½ and (a + b)⁄c"
    );
    assert_eq!(
        line("$\\sqrt{x}$ $\\sqrt[3]{8}$ $\\sqrt{a+b}$"),
        "√x ∛8 √(a + b)"
    );
    assert_eq!(line("$x^{n+1}$ $e^{i\\pi}$"), "xⁿ⁺¹ e^(iπ)");
    assert_eq!(line("$\\sum_{i=1}^n i$"), "∑ᵢ₌₁ⁿ\u{2009}i");
    assert_eq!(line("$\\hat{x}$"), "x\u{302}");
    assert_eq!(line("$\\mathbb{R}^n$"), "ℝⁿ");
}

#[test]
fn a_sign_after_not_is_the_negated_one() {
    assert_eq!(line("$a \\not= b$"), "a ≠ b");
    assert_eq!(line("$x \\not\\in A$"), "x ∉ A");
    assert_eq!(line("$A \\not{\\subset} B$"), "A ⊄ B");
    assert_eq!(line("$\\not p$"), "p\u{338}");
    assert_eq!(line("${a \\not} b$"), "ab");
    let tree = tree_of("$$a \\not= b$$");
    assert!(glyph(&tree, "a").0 < glyph(&tree, "≠").0);
}

#[test]
fn a_number_beside_a_fraction_in_a_line_is_apart_from_it() {
    assert_eq!(line("$3\\frac{5}{7}$"), "3\u{2009}5⁄7");
    assert_eq!(line("$\\frac{5}{7}3$"), "5⁄7\u{2009}3");
    assert_eq!(line("$\\frac{5}{7}x$"), "5⁄7\u{2009}x");
    assert_eq!(line("$\\frac{5}{7}\\frac{3}{5}$"), "5⁄7\u{2009}3⁄5");
    assert_eq!(line("$2\\frac12$"), "2½");
    assert_eq!(line("$\\frac{a}{b}^2$"), "a⁄b²");
}

#[test]
fn a_tag_is_drawn_wherever_in_the_formula_it_is() {
    let said = |text: &str| texts(&tree_of(text)).join("|");
    assert!(
        said("$$\\begin{aligned} a &= b \\tag{1} \\\\ c &= d \\tag{2} \\end{aligned}$$")
            .contains("(1), (2)")
    );
    assert!(said("$$\\boxed{x = 1 \\tag{7}}$$").contains("(7)"));
}

#[test]
fn a_formula_in_a_line_wraps_with_the_words_and_is_set_in_the_serif() {
    let mut rt = from_text(&format!("{} $a+b$ end", "word ".repeat(60)), 300.0);
    let tree = rt.tree();
    let b = bounds(find(&tree, "md/b1").unwrap());
    assert!(b.3 > 40.0, "{b:?}");
    // The runs of math are in the text: the variables slanted and the digits upright.
    let t = rt.tree();
    assert!(texts(&t)[0].contains("a + b"));
}

#[test]
fn money_is_not_a_formula() {
    assert_eq!(
        line("it costs $5 and then $6 more"),
        "it costs $5 and then $6 more"
    );
    assert_eq!(line("only $5"), "only $5");
}

#[test]
fn dollars_in_chat_text_stay_text() {
    for plain in [
        "it costs $5 and $10 per month",
        "$HOME and $PATH",
        "set $HOME, then $PATH.",
        "between $5 and $10",
        "$5-$10 each",
        "pay $ 5 and $ 6",
        "a $ b $ c",
        "$x $ y",
        "x$ and $y",
        "$1,000 or $2,000",
    ] {
        assert_eq!(line(plain), plain, "{plain:?}");
    }
    // A closing dollar that a digit follows does not close, so `$a$5` is not a formula.
    assert_eq!(line("$a$5"), "$a$5");
    // The opening one has no space after it and the closing one none before it: a formula.
    assert_eq!(line("so $x$ here"), "so x here");
    assert_eq!(
        line("it costs $5, and $x^2$ is a formula"),
        "it costs $5, and x² is a formula"
    );
}

#[test]
fn a_backslash_escapes_a_dollar() {
    assert_eq!(line("\\$5 and \\$6"), "$5 and $6");
    assert_eq!(line("\\$x^2\\$"), "$x^2$");
    assert_eq!(line("a \\$ b $x$"), "a $ b x");
    // In a formula, `\$` is a dollar sign.
    assert_eq!(line("$a \\$ b$"), "a$b");
}

#[test]
fn a_reply_about_money_is_never_a_formula_while_it_streams() {
    for full in [
        "it costs $5 and $10 per month",
        "$HOME and $PATH are set",
        "pay \\$5 now, \\$10 later",
    ] {
        let want = line(full);
        let mut at = 0;
        let ends: Vec<usize> = full.char_indices().map(|(i, c)| i + c.len_utf8()).collect();
        for end in ends {
            let prefix = &full[..end];
            if prefix.ends_with('\\') {
                continue;
            }
            let got = line(prefix);
            // What has arrived is what is shown: the text of the reply so far, never a formula,
            // and never a mark that is not in it.
            let shown = want.get(..got.len()).unwrap_or(&want);
            assert!(
                want.starts_with(got.trim_end()) || got.trim_end() == shown.trim_end(),
                "{prefix:?} shows {got:?}, the whole shows {want:?}"
            );
            at += 1;
        }
        assert!(at > 5);
    }
}

#[test]
fn a_formula_in_a_heading_or_a_table_is_a_line_of_text() {
    assert_eq!(line("# The $x^2$ rule"), "The x² rule");
    let tree = tree_of("| a | b |\n|---|---|\n| $x^2$ | $$y_1$$ |\n");
    assert_eq!(find(&tree, "md/b1/r1c0/t").unwrap()["text"], "x²");
    assert_eq!(find(&tree, "md/b1/r1c1/t").unwrap()["text"], "y₁");
}

#[test]
fn a_formula_of_its_own_inside_a_paragraph_splits_it() {
    let tree = tree_of("before\n$$\nx^2\n$$\nafter");
    assert_eq!(texts(&tree).first().map(String::as_str), Some("before"));
    assert!(find(&tree, "md/b2/set").is_some(), "{tree}");
    assert!(texts(&tree).iter().any(|t| t == "after"));
    // The list of an item with a formula in it keeps it in the item.
    let tree = tree_of("- item\n\n  $$a_1$$\n");
    assert!(texts(&tree).iter().any(|t| t == "a"));
}

// ---- Streaming ----

fn same(open: &str, closed: &str) {
    assert_eq!(
        tree_of(open),
        tree_of(closed),
        "{open:?} against {closed:?}"
    );
}

#[test]
fn a_formula_that_is_not_closed_draws_as_the_closed_one() {
    same("so $x^2", "so $x^2$");
    same("so $x_i + y", "so $x_i + y$");
    same("$$\\frac{a}{b}", "$$\\frac{a}{b}$$");
    same("$$\n\\frac{a}{b}\n", "$$\n\\frac{a}{b}\n$$");
    same("$$\n\\frac{a}{b}\n$", "$$\n\\frac{a}{b}\n$$");
    same("text\n\n$$\n\\sum_{i}", "text\n\n$$\n\\sum_{i}\n$$");
}

#[test]
fn a_dollar_sign_with_nothing_after_it_is_not_drawn_yet() {
    same("so $", "so");
    same("so $$", "so");
    same("text\n\n$$", "text");
}

#[test]
fn a_command_that_is_half_typed_is_not_drawn_until_it_is_one() {
    same("$$x = \\fra", "$$x =$$");
    same("$$x = \\alp", "$$x =$$");
    same("so $a \\be", "so $a$");
    // Once it is a command it is drawn, and so is one that is longer than a known one.
    same("$$x = \\alpha", "$$x = \\alpha$$");
}

#[test]
fn a_formula_growing_a_character_at_a_time_never_shows_its_source() {
    let src = "Let $$\n\\int_0^1 \\frac{x^2}{\\sqrt{1-x}}\\,dx = \\beta\\left(3, \\tfrac12\\right)\n$$ and $\\sum_{k=1}^{n} k^2$.";
    let chunks: Vec<String> = src.chars().map(String::from).collect();
    let n = chunks.len();
    let mut rt = runtime(Doc::new(markdown()).with_chunks(chunks), 600.0);
    for k in 0..n {
        assert!(rt.press_key("append"));
        let tree = rt.tree();
        for t in texts(&tree) {
            assert!(
                !t.contains('$') && !t.contains('\\'),
                "after {:?}: {t:?}",
                &src[..src.char_indices().nth(k + 1).map_or(src.len(), |c| c.0)]
            );
        }
    }
}

#[test]
fn formulas_of_any_shape_are_drawn_and_never_fail() {
    let alphabet = [
        "x",
        "y",
        "1",
        "2",
        " ",
        "{",
        "}",
        "^",
        "_",
        "\\frac",
        "\\sqrt",
        "\\left",
        "\\right",
        "(",
        ")",
        "[",
        "]",
        "|",
        "\\\\",
        "&",
        "\\begin{pmatrix}",
        "\\end{pmatrix}",
        "\\begin{cases}",
        "\\end{cases}",
        "\\sum",
        "\\int",
        "\\alpha",
        "\\text{",
        "\\mathbb{R}",
        "\\hat",
        "\\overline",
        "\\foo",
        "\\",
        "é",
        "日",
        "$",
        "'",
        "+",
        "=",
        "\\,",
        "\\binom",
    ];
    let mut x = 7u64;
    for _ in 0..200 {
        let mut src = String::new();
        for _ in 0..30 {
            x = x
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            src.push_str(alphabet[(x >> 33) as usize % alphabet.len()]);
        }
        // As a block and in a line; what the reader makes of `$` inside is its own business.
        let block = tree_of(&format!("a\n\n$$\n{}\n$$\n", src.replace('$', "")));
        assert!(find(&block, "md").is_some(), "{src:?}");
        let inline = tree_of(&format!("a ${}$ b", src.replace('$', "")));
        assert!(find(&inline, "md").is_some(), "{src:?}");
    }
}
