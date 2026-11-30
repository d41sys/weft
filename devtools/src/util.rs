//! Small text helpers shared by the panels.

use weft_ui::{NodeId, Ui};

/// Appends `s` escaped for `append_html` / `set_inner_html` (control whitespace becomes a space).
pub(crate) fn push_esc(out: &mut String, s: &str) {
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\n' | '\r' | '\t' => out.push(' '),
            c => out.push(c),
        }
    }
}

/// At most `max` chars, with an ellipsis when cut.
pub(crate) fn trunc(s: &str, max: usize) -> String {
    match s.char_indices().nth(max) {
        Some((i, _)) => format!("{}…", &s[..i]),
        None => s.to_string(),
    }
}

/// Collapses runs of whitespace into single spaces and trims.
pub(crate) fn squash(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// `12`, `12.5`: whole numbers without a fraction.
pub(crate) fn num(v: f32) -> String {
    if (v - v.round()).abs() < 0.05 {
        format!("{}", v.round() as i64)
    } else {
        format!("{v:.1}")
    }
}

/// `tag#id.class1.class2` of a node in `ui`; `#text` for text nodes.
pub(crate) fn describe(ui: &Ui, node: NodeId) -> String {
    let Some(tag) = ui.tag(node) else {
        return "(removed)".to_string();
    };
    if ui.is_text(node) {
        return "#text".to_string();
    }
    let mut s = tag.to_string();
    if let Some(id) = ui.attr(node, "id").filter(|v| !v.is_empty()) {
        s.push('#');
        s.push_str(id);
    }
    if let Some(class) = ui.attr(node, "class") {
        for c in class.split_whitespace() {
            s.push('.');
            s.push_str(c);
        }
    }
    s
}

/// Approximate number of style rules in CSS source: every `{` block except
/// grouping at-rules (`@media`, `@supports`, `@layer`, `@container`) and keyframe steps.
pub(crate) fn count_rules(src: &str) -> usize {
    let bytes = src.as_bytes();
    let mut count = 0;
    let mut depth = 0u32;
    let mut skip_until: Option<u32> = None;
    let mut prelude_start = 0;
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'/' if bytes.get(i + 1) == Some(&b'*') => {
                i += 2;
                while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                    i += 1;
                }
                i += 1;
                prelude_start = i + 1;
            }
            q @ (b'"' | b'\'') => {
                i += 1;
                while i < bytes.len() && bytes[i] != q {
                    if bytes[i] == b'\\' {
                        i += 1;
                    }
                    i += 1;
                }
            }
            b'{' => {
                let prelude = src.get(prelude_start..i).unwrap_or("").trim_start();
                let grouping = ["@media", "@supports", "@layer", "@container"]
                    .iter()
                    .any(|g| prelude.starts_with(g));
                if skip_until.is_none() && !grouping {
                    count += 1;
                    if prelude.contains("keyframes") {
                        skip_until = Some(depth);
                    }
                }
                depth += 1;
                prelude_start = i + 1;
            }
            b'}' => {
                depth = depth.saturating_sub(1);
                if skip_until == Some(depth) {
                    skip_until = None;
                }
                prelude_start = i + 1;
            }
            b';' => prelude_start = i + 1,
            _ => {}
        }
        i += 1;
    }
    count
}
