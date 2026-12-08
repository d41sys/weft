//! Components in the text (MDX): an HTML block that is one `<Name …/>` or `<Name …>…</Name>`
//! with a capitalised name is offered to the app's `Markdown::on_component`, and the anchors
//! headings are keyed by (`slugify`).
//!
//! The block is the HTML block of CommonMark: a tag alone on its line starts it and the first
//! blank line ends it. So the body of a component has no blank line in it; a body that needs
//! paragraphs writes them with `<br>` or as separate components.

/// A component written in the text: its name, its attributes in the order they are written,
/// and the text between its tags.
///
/// ```
/// use weft_md::Component;
///
/// let c = Component::parse(r#"<Tag tone="success" pill>Shipped</Tag>"#).unwrap();
/// assert_eq!(c.name, "Tag");
/// assert_eq!(c.attr("tone"), Some("success"));
/// assert!(c.flag("pill"));
/// assert_eq!(c.body, "Shipped");
/// ```
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Component {
    /// The tag's name as written (`Callout`, `Ui.Card`).
    pub name: String,
    /// `name="value"`, `name='value'` or `name={value}` (the expression's text as written), and
    /// `name` alone as `"true"`.
    pub attrs: Vec<(String, String)>,
    /// What is between the opening and the closing tag, without the lines' ends round it;
    /// empty for a tag that closes itself.
    pub body: String,
    /// The key of the block in the message: a component keys what it makes under it so that
    /// two components in one view do not share keys. Empty from `parse`.
    pub key: String,
}

impl Component {
    /// Reads `html` as one component, or `None` when it is something else: a lowercase HTML
    /// tag, text round the tags, a tag that is not closed, a closing tag of another name.
    pub fn parse(html: &str) -> Option<Component> {
        let s = html.trim();
        let rest = s.strip_prefix('<')?;
        let name_len = rest
            .find(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-')))
            .unwrap_or(rest.len());
        let name = &rest[..name_len];
        if !name.starts_with(|c: char| c.is_ascii_uppercase()) {
            return None;
        }
        let (attrs, after, closed) = attributes(&rest[name_len..])?;
        let mut c = Component {
            name: name.to_string(),
            attrs,
            ..Component::default()
        };
        if closed {
            return after.trim().is_empty().then_some(c);
        }
        let close = format!("</{name}>");
        let body = after.trim_end().strip_suffix(close.as_str())?;
        c.body = body.trim_matches(['\n', '\r']).to_string();
        Some(c)
    }

    /// The value of attribute `name`, when it is written.
    pub fn attr(&self, name: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.as_str())
    }

    /// Whether attribute `name` is on: written alone, or as `true`.
    pub fn flag(&self, name: &str) -> bool {
        self.attr(name)
            .is_some_and(|v| v.is_empty() || v == "true" || v == "{true}")
    }
}

/// A component's attributes in the order written: name and value.
type Attrs = Vec<(String, String)>;

/// The attributes after the name, up to the end of the opening tag: the list, what follows the
/// tag, and whether the tag closed itself (`/>`).
fn attributes(mut s: &str) -> Option<(Attrs, &str, bool)> {
    let mut out = Vec::new();
    loop {
        s = s.trim_start();
        if let Some(after) = s.strip_prefix("/>") {
            return Some((out, after, true));
        }
        if let Some(after) = s.strip_prefix('>') {
            return Some((out, after, false));
        }
        let end = s.find(|c: char| c.is_whitespace() || matches!(c, '=' | '>' | '/'))?;
        if end == 0 {
            return None;
        }
        let name = s[..end].to_string();
        s = s[end..].trim_start();
        let Some(value) = s.strip_prefix('=') else {
            out.push((name, "true".to_string()));
            continue;
        };
        let value = value.trim_start();
        let (v, rest) = match value.chars().next()? {
            q @ ('"' | '\'') => {
                let inner = &value[1..];
                let at = inner.find(q)?;
                (unescape(&inner[..at]), &inner[at + 1..])
            }
            '{' => {
                let mut depth = 0usize;
                let mut at = None;
                for (i, c) in value.char_indices() {
                    match c {
                        '{' => depth += 1,
                        '}' => {
                            depth -= 1;
                            if depth == 0 {
                                at = Some(i);
                                break;
                            }
                        }
                        _ => {}
                    }
                }
                let at = at?;
                let inner = value[1..at].trim();
                // A string in braces is the string.
                let inner = inner
                    .strip_prefix('"')
                    .and_then(|v| v.strip_suffix('"'))
                    .unwrap_or(inner);
                (inner.to_string(), &value[at + 1..])
            }
            _ => {
                let at = value
                    .find(|c: char| c.is_whitespace() || c == '>' || c == '/')
                    .unwrap_or(value.len());
                (unescape(&value[..at]), &value[at..])
            }
        };
        out.push((name, v));
        s = rest;
    }
}

/// The five entities an attribute's value may use for its quotes and brackets.
fn unescape(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    s.replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

/// The anchor of a heading: its words in lower case, joined by `-`, with what is neither a
/// letter nor a digit left out (`"Getting started: the API"` is `getting-started-the-api`).
/// Letters of any script stay. A message keys its headings `{key}#{slug}`, with `-1`, `-2` ...
/// after a slug an earlier heading has.
///
/// ```
/// assert_eq!(weft_md::slugify("Getting started: the API"), "getting-started-the-api");
/// assert_eq!(weft_md::slugify("  Ünïcode — ok? "), "ünïcode-ok");
/// ```
pub fn slugify(words: &str) -> String {
    let mut out = String::with_capacity(words.len());
    let mut gap = false;
    for c in words.chars() {
        if c.is_alphanumeric() {
            if gap && !out.is_empty() {
                out.push('-');
            }
            gap = false;
            out.extend(c.to_lowercase());
        } else if c.is_whitespace() || matches!(c, '-' | '_' | '/' | '.' | '—' | '–') {
            gap = true;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_self_closing_tag_with_every_kind_of_value() {
        let c = Component::parse(
            "<Button label=\"Save &amp; close\" size='small' count={3} msg={\"hi\"} primary />",
        )
        .unwrap();
        assert_eq!(c.name, "Button");
        assert_eq!(c.attr("label"), Some("Save & close"));
        assert_eq!(c.attr("size"), Some("small"));
        assert_eq!(c.attr("count"), Some("3"));
        assert_eq!(c.attr("msg"), Some("hi"));
        assert!(c.flag("primary"));
        assert!(!c.flag("size"));
        assert!(c.body.is_empty());
    }

    #[test]
    fn a_body_between_tags_keeps_its_lines() {
        let c = Component::parse("<Callout tone=\"warning\">\nLine **one**\nLine two\n</Callout>")
            .unwrap();
        assert_eq!(c.body, "Line **one**\nLine two");
        assert_eq!(c.attr("tone"), Some("warning"));
    }

    #[test]
    fn what_is_not_one_component_is_none() {
        for html in [
            "<div class=\"x\">hi</div>",
            "<Callout>no end",
            "<Callout>body</Other>",
            "<Tag/> trailing",
            "text <Tag/>",
            "<Tag label=\"open>",
            "<!-- comment -->",
        ] {
            assert_eq!(Component::parse(html), None, "{html}");
        }
    }

    #[test]
    fn nested_braces_in_an_expression_close_once() {
        let c = Component::parse("<Chart data={{a: {b: 1}}} />").unwrap();
        assert_eq!(c.attr("data"), Some("{a: {b: 1}}"));
    }

    #[test]
    fn slugs_drop_punctuation_and_join_words() {
        assert_eq!(slugify("Hello, World!"), "hello-world");
        assert_eq!(slugify("a  --  b"), "a-b");
        assert_eq!(slugify("v1.2 release_notes"), "v1-2-release-notes");
        assert_eq!(slugify("¿?"), "");
        assert_eq!(slugify("日本語 の 見出し"), "日本語-の-見出し");
    }
}
