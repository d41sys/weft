//! The string literals of Rust source, with where each is and whether it is the first thing
//! given to a call that reads a catalog. Not a parser: comments, raw strings, characters and
//! lifetimes are told apart, which is all that finding a literal needs.

/// A string literal in a file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Literal {
    pub text: String,
    /// 1-based line of its first quote.
    pub line: usize,
    /// Written as the first argument of `.text(`, `.plural(`, `.format(` or `.message(`: the
    /// calls that say a key.
    pub as_key: bool,
}

/// The calls whose first argument is a key.
const KEY_CALLS: [&str; 4] = [".text", ".plural", ".format", ".message"];

pub(crate) fn literals(src: &str) -> Vec<Literal> {
    let b = src.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    let mut line = 1;
    while i < b.len() {
        match b[i] {
            b'\n' => {
                line += 1;
                i += 1;
            }
            b'/' if b.get(i + 1) == Some(&b'/') => {
                while i < b.len() && b[i] != b'\n' {
                    i += 1;
                }
            }
            b'/' if b.get(i + 1) == Some(&b'*') => {
                let mut depth = 1;
                i += 2;
                while i < b.len() && depth > 0 {
                    if b[i] == b'\n' {
                        line += 1;
                    }
                    if b[i] == b'/' && b.get(i + 1) == Some(&b'*') {
                        depth += 1;
                        i += 2;
                    } else if b[i] == b'*' && b.get(i + 1) == Some(&b'/') {
                        depth -= 1;
                        i += 2;
                    } else {
                        i += 1;
                    }
                }
            }
            b'r' | b'b' if raw_start(b, i).is_some() => {
                let (quote, hashes) = raw_start(b, i).expect("checked");
                let body = quote + 1;
                let mut end = body;
                let closing: Vec<u8> = std::iter::once(b'"')
                    .chain(std::iter::repeat_n(b'#', hashes))
                    .collect();
                while end < b.len() && !b[end..].starts_with(&closing) {
                    end += 1;
                }
                let at = line;
                let text = String::from_utf8_lossy(&b[body..end.min(b.len())]).into_owned();
                line += text.matches('\n').count();
                out.push(literal(src, i, text, at));
                i = (end + closing.len()).min(b.len());
            }
            b'"' => {
                let at = line;
                let start = i;
                i += 1;
                let mut text = Vec::new();
                while i < b.len() && b[i] != b'"' {
                    if b[i] == b'\\' && i + 1 < b.len() {
                        match b[i + 1] {
                            b'n' => text.push(b'\n'),
                            b't' => text.push(b'\t'),
                            b'\n' => {
                                line += 1;
                                i += 2;
                                // A line continuation takes the white space after it.
                                while i < b.len() && b[i].is_ascii_whitespace() {
                                    if b[i] == b'\n' {
                                        line += 1;
                                    }
                                    i += 1;
                                }
                                continue;
                            }
                            other => text.push(other),
                        }
                        i += 2;
                        continue;
                    }
                    if b[i] == b'\n' {
                        line += 1;
                    }
                    text.push(b[i]);
                    i += 1;
                }
                i += 1;
                out.push(literal(
                    src,
                    start,
                    String::from_utf8_lossy(&text).into_owned(),
                    at,
                ));
            }
            b'\'' => {
                // A character (`'x'`, `'\''`, `'\n'`, `'\x27'`, `'\u{27}'`, `'"'`) or a lifetime (`'a`).
                if b.get(i + 1) == Some(&b'\\') {
                    // Skip `\` and the first escaped byte so `'\''` does not stop on the escaped
                    // quote, then advance to the closing quote on the same line.
                    let mut j = i + 2;
                    if j < b.len() && b[j] != b'\n' {
                        j += 1;
                    }
                    while j < b.len() && b[j] != b'\'' && b[j] != b'\n' {
                        j += 1;
                    }
                    if b.get(j) == Some(&b'\'') {
                        i = j + 1;
                    } else {
                        i += 1;
                    }
                } else if let Some(ch) = src[i + 1..].chars().next()
                    && ch != '\n'
                    && ch != '\''
                    && b.get(i + 1 + ch.len_utf8()) == Some(&b'\'')
                {
                    i += 2 + ch.len_utf8();
                } else {
                    i += 1;
                }
            }
            _ => i += 1,
        }
    }
    out
}

/// A raw string that starts at `i` (`r"`, `r#"`, `br"`): where its opening quote is and how many
/// `#` it has.
fn raw_start(b: &[u8], i: usize) -> Option<(usize, usize)> {
    // The `r` or `b` must not be the end of a longer word.
    if i > 0 && (b[i - 1].is_ascii_alphanumeric() || b[i - 1] == b'_') {
        return None;
    }
    let mut j = i;
    if b[j] == b'b' {
        j += 1;
    }
    if b.get(j) != Some(&b'r') {
        return None;
    }
    j += 1;
    let mut hashes = 0;
    while b.get(j) == Some(&b'#') {
        hashes += 1;
        j += 1;
    }
    (b.get(j) == Some(&b'"')).then_some((j, hashes))
}

fn literal(src: &str, start: usize, text: String, line: usize) -> Literal {
    let before = src[..start].trim_end();
    let as_key = before.strip_suffix('(').is_some_and(|callee| {
        let callee = callee.trim_end();
        KEY_CALLS.iter().any(|c| callee.ends_with(c))
    });
    Literal { text, line, as_key }
}

/// Whether `s` is written like a key: dot-separated names of lower case letters, digits and `_`.
pub(crate) fn looks_like_key(s: &str) -> bool {
    !s.is_empty()
        && s.split('.').all(|part| {
            !part.is_empty()
                && part
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        })
        && s.chars().next().is_some_and(|c| c.is_ascii_lowercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(src: &str) -> Vec<String> {
        literals(src).into_iter().map(|l| l.text).collect()
    }

    #[test]
    fn strings_are_found_and_comments_and_characters_are_not() {
        let src = r##"
            // "in a line comment"
            /* "in a block /* nested */ comment" */
            let a = "one"; let c = '"'; let d = 'x'; let e = '\''; fn f<'a>(x: &'a str) {}
            let r = r#"raw "quoted""#; let s = "esc \" ape\n";
            let b = br"bytes";
        "##;
        assert_eq!(
            texts(src),
            vec!["one", "raw \"quoted\"", "esc \" ape\n", "bytes"]
        );
    }

    #[test]
    fn lines_are_counted_through_strings_and_comments() {
        let src = "/* a\nb */\nlet x = \"p\nq\";\nlet y = \"r\";";
        let l = literals(src);
        assert_eq!((l[0].line, l[1].line), (3, 5));
    }

    #[test]
    fn a_key_given_to_a_call_that_says_one_is_told_from_any_other_text() {
        let l = literals(
            r#"cx.text("a.b"); cx.plural ( "files", 2.0, &[]); cx
                .format(
                  "c.d", &[]); text("not.a.key"); let k = "x.y";"#,
        );
        let keys: Vec<(&str, bool)> = l.iter().map(|l| (l.text.as_str(), l.as_key)).collect();
        assert_eq!(
            keys,
            vec![
                ("a.b", true),
                ("files", true),
                ("c.d", true),
                ("not.a.key", false),
                ("x.y", false)
            ]
        );
    }

    #[test]
    fn escaped_char_literals_and_lifetimes_do_not_invert_string_scanning() {
        let cases = [
            (r#"('\'', '"'); cx.text("a.b");"#, "a.b"),
            (r#"('\'','"'); cx.text("a.b");"#, "a.b"),
            (r#"matches!(c, '\''|'"'); cx.text("a.b");"#, "a.b"),
            (r#"(b'\'',b'"'); cx.text("b.quote");"#, "b.quote"),
            (r#"('\\','"'); cx.text("esc.slash");"#, "esc.slash"),
            (
                r#"('\n','"'); ('\r','"'); ('\t','"'); ('\0','"'); cx.text("esc.ctrl");"#,
                "esc.ctrl",
            ),
            (
                r#"('\x27','"'); ('\x7f','"'); cx.text("esc.hex");"#,
                "esc.hex",
            ),
            (
                r#"('\u{27}','"'); ('\u{1F600}','"'); cx.text("esc.uni");"#,
                "esc.uni",
            ),
            (
                r#"('é','"'); ('a','"'); (b'a',b'"'); cx.text("plain.char");"#,
                "plain.char",
            ),
            (
                r#"fn f<'a, 'b: 'a>(_: &'a str, _: &'static str, _: &'_ str) { let _ = ('\'','"'); cx.text("life.key"); }"#,
                "life.key",
            ),
        ];
        for (src, expected) in cases {
            let found = literals(src);
            assert_eq!(
                found,
                vec![Literal {
                    text: expected.to_string(),
                    line: 1,
                    as_key: true,
                }],
                "failed for source: {src}"
            );
        }
    }

    #[test]
    fn unterminated_char_escapes_preserve_lines_and_do_not_panic() {
        assert!(literals("'").is_empty());
        assert!(literals(r"'\").is_empty());
        let found = literals("'\\\ncx.text(\"next.line\");");
        assert_eq!(
            found,
            vec![Literal {
                text: "next.line".to_string(),
                line: 2,
                as_key: true,
            }]
        );
    }

    #[test]
    fn keys_are_dotted_lower_case_names() {
        assert!(looks_like_key("edit.copy"));
        assert!(looks_like_key("files"));
        assert!(!looks_like_key("Hello"));
        assert!(!looks_like_key("a b"));
        assert!(!looks_like_key("a..b"));
        assert!(!looks_like_key(""));
    }
}
