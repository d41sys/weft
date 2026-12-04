//! What the general pasteboard holds, as the window sees it: one item with the several forms a
//! copy can have at once (text, HTML, RTF, a picture, files), and the cleaning of what comes in.
//!
//! What another program put there is not trusted. It is read up to a limit (`CLIPBOARD_LIMIT`
//! bytes for each form; an item with a form over it is marked `oversized` and refused whole by
//! whoever pastes), and HTML and RTF are never interpreted: they are turned into plain text by a
//! single pass over the bytes that keeps no tree, fetches nothing, runs nothing and holds no
//! more than the text it makes (which is never longer than what it reads).

#[cfg(any(target_os = "macos", test))]
use std::path::Path;
use std::path::PathBuf;

/// The most bytes of any one form a paste reads, and of all of them together that a paste takes:
/// 20 MB.
pub const CLIPBOARD_LIMIT: usize = 20 * 1024 * 1024;

/// How many files of a copy are read; the rest are dropped.
pub const CLIPBOARD_FILES: usize = 1000;

/// The kind of picture a `ClipboardImage` holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImageFormat {
    /// Portable Network Graphics image bytes.
    Png,
    /// Tagged Image File Format image bytes.
    Tiff,
}

/// A picture, in the bytes of its file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClipboardImage {
    /// Encoding format of `data`.
    pub format: ImageFormat,
    /// Raw encoded image file bytes.
    pub data: Vec<u8>,
}

/// What a copy puts on the pasteboard, or a paste takes from it: every form there is of it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ClipboardItem {
    /// Plain text.
    pub text: Option<String>,
    /// HTML, as written. What is read is turned into text before it goes in a field; what is
    /// written is what the copier made.
    pub html: Option<String>,
    /// RTF, as written by the program that copied. Read only: a copy by weft does not write it.
    pub rtf: Option<String>,
    /// A picture. Read as PNG, or as TIFF when there is none; written in the form it is.
    pub image: Option<ClipboardImage>,
    /// Files, by their paths.
    pub files: Vec<PathBuf>,
    /// Set by the reader when a form was left unread because it was over `CLIPBOARD_LIMIT`.
    pub oversized: bool,
    /// When set, the host marks the pasteboard item as concealed/transient so clipboard history
    /// managers and Universal Clipboard do not persist it.
    pub concealed: bool,
}

impl ClipboardItem {
    /// An item with plain text only.
    pub fn text(text: impl Into<String>) -> ClipboardItem {
        ClipboardItem {
            text: Some(text.into()),
            ..ClipboardItem::default()
        }
    }

    /// An item with plain text and its HTML.
    pub fn text_and_html(text: impl Into<String>, html: impl Into<String>) -> ClipboardItem {
        ClipboardItem {
            text: Some(text.into()),
            html: Some(html.into()),
            ..ClipboardItem::default()
        }
    }

    /// The bytes the item holds, all its forms together.
    pub fn size(&self) -> usize {
        self.text.as_ref().map_or(0, String::len)
            + self.html.as_ref().map_or(0, String::len)
            + self.rtf.as_ref().map_or(0, String::len)
            + self.image.as_ref().map_or(0, |i| i.data.len())
            + self
                .files
                .iter()
                .map(|f| f.as_os_str().len())
                .sum::<usize>()
    }

    /// Whether a paste refuses it: a form was too big to be read, or all of it is.
    pub fn is_oversized(&self) -> bool {
        self.oversized || self.size() > CLIPBOARD_LIMIT
    }

    /// Whether there is nothing in it.
    pub fn is_empty(&self) -> bool {
        self.text.as_deref().is_none_or(str::is_empty)
            && self.html.as_deref().is_none_or(str::is_empty)
            && self.rtf.as_deref().is_none_or(str::is_empty)
            && self.image.is_none()
            && self.files.is_empty()
    }

    /// The text to put in a field: the plain text when there is some; else the HTML, cleaned
    /// (`html_to_text`); else the RTF, cleaned (`rtf_to_text`). `None` when there is no text in
    /// any form (a picture, files).
    pub fn plain_text(&self) -> Option<String> {
        if let Some(t) = self.text.as_deref().filter(|t| !t.is_empty()) {
            return Some(t.to_string());
        }
        if let Some(h) = self.html.as_deref() {
            let t = html_to_text(h);
            if !t.is_empty() {
                return Some(t);
            }
        }
        let t = rtf_to_text(self.rtf.as_deref()?);
        (!t.is_empty()).then_some(t)
    }
}

// ---- HTML to text ----

/// How much break there is to put before the next text: the strongest asked for wins.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Gap {
    None,
    Space,
    Tab,
    Line,
    Paragraph,
}

/// Elements whose content is not text to read, and is dropped with the tags.
const DROPPED: &[&str] = &[
    "script", "style", "head", "title", "template", "noscript", "svg",
];

/// Elements that are a paragraph apart from what is around them.
const PARAGRAPH: &[&str] = &[
    "p",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "ul",
    "ol",
    "table",
    "pre",
    "blockquote",
    "hr",
    "dl",
    "figure",
];

/// Elements that start a line of their own.
const LINE: &[&str] = &[
    "div",
    "li",
    "tr",
    "br",
    "dt",
    "dd",
    "section",
    "article",
    "header",
    "footer",
    "aside",
    "nav",
    "main",
    "form",
    "fieldset",
    "figcaption",
    "details",
    "summary",
    "address",
    "caption",
    "thead",
    "tbody",
    "tfoot",
];

/// Named character references that are met in what is copied; the rest are left as written.
const ENTITIES: &[(&str, char)] = &[
    ("amp", '&'),
    ("lt", '<'),
    ("gt", '>'),
    ("quot", '"'),
    ("apos", '\''),
    ("nbsp", '\u{a0}'),
    ("copy", '©'),
    ("reg", '®'),
    ("trade", '™'),
    ("hellip", '…'),
    ("mdash", '—'),
    ("ndash", '–'),
    ("lsquo", '‘'),
    ("rsquo", '’'),
    ("ldquo", '“'),
    ("rdquo", '”'),
    ("laquo", '«'),
    ("raquo", '»'),
    ("bull", '•'),
    ("middot", '·'),
    ("euro", '€'),
    ("pound", '£'),
    ("yen", '¥'),
    ("cent", '¢'),
    ("deg", '°'),
    ("plusmn", '±'),
    ("times", '×'),
    ("divide", '÷'),
    ("larr", '←'),
    ("rarr", '→'),
    ("sect", '§'),
    ("para", '¶'),
];

/// The text of a piece of HTML: tags dropped, the text of scripts, styles and the head with them,
/// paragraphs and lines kept as breaks, the cells of a row one tab apart, runs of white space as
/// one space (as written inside `pre`), character references turned into the characters they
/// name. Nothing is run, fetched or looked up, and there is no tree: one pass over the bytes,
/// looking ahead only for the end of what it is skipping.
pub fn html_to_text(html: &str) -> String {
    let html = clamp_utf8(html, CLIPBOARD_LIMIT);
    let b = html.as_bytes();
    let mut out = String::with_capacity(html.len().min(1 << 16));
    let mut gap = Gap::None;
    let mut pre = 0u32;
    let mut i = 0;
    while i < b.len() && out.len() < CLIPBOARD_LIMIT {
        match b[i] {
            b'<' if is_tag_start(b, i) => {
                i = tag(html, i, &mut gap, &mut pre);
            }
            b'&' => {
                let (c, used) = reference(html, i);
                put(&mut out, &mut gap, pre > 0, c);
                i += used;
            }
            _ => {
                // A run of text up to the next thing that is not text.
                let end = b[i..]
                    .iter()
                    .position(|&c| c == b'<' || c == b'&')
                    .map_or(b.len(), |p| i + p.max(1));
                for c in html[i..end].chars() {
                    if out.len() >= CLIPBOARD_LIMIT {
                        break;
                    }
                    put(&mut out, &mut gap, pre > 0, c);
                }
                i = end;
            }
        }
    }
    out
}

/// Truncates `s` to at most `max_bytes` on a UTF-8 char boundary.
fn clamp_utf8(s: &str, max_bytes: usize) -> &str {
    if s.len() <= max_bytes {
        return s;
    }
    let mut end = max_bytes;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}

/// Whether the `<` at `i` begins a tag, a comment or a declaration, and is not a less-than sign.
fn is_tag_start(b: &[u8], i: usize) -> bool {
    matches!(b.get(i + 1), Some(c) if c.is_ascii_alphabetic() || matches!(c, b'/' | b'!' | b'?'))
        && (b[i + 1] != b'/' || b.get(i + 2).is_some_and(u8::is_ascii_alphabetic))
}

/// Adds the character `c`: white space is a gap that the next other character settles.
fn put(out: &mut String, gap: &mut Gap, pre: bool, c: char) {
    if c.is_ascii_whitespace() && !pre {
        *gap = (*gap).max(Gap::Space);
        return;
    }
    if !out.is_empty() {
        match *gap {
            Gap::None => {}
            Gap::Space => out.push(' '),
            Gap::Tab => out.push('\t'),
            Gap::Line => out.push('\n'),
            Gap::Paragraph => out.push_str("\n\n"),
        }
    }
    *gap = Gap::None;
    // A no-break space is a space that stays one.
    out.push(if c == '\u{a0}' { ' ' } else { c });
}

/// Handles the tag, comment or declaration that begins at `i` and returns where the text goes
/// on.
fn tag(html: &str, i: usize, gap: &mut Gap, pre: &mut u32) -> usize {
    let b = html.as_bytes();
    if b[i + 1] == b'!' && b[i..].starts_with(b"<!--") {
        return match html[i + 4..].find("-->") {
            Some(p) => i + 4 + p + 3,
            None => b.len(),
        };
    }
    if matches!(b[i + 1], b'!' | b'?') {
        return end_of_tag(b, i + 2);
    }
    let closing = b[i + 1] == b'/';
    let name_start = i + 1 + usize::from(closing);
    let name_end = name_start
        + b[name_start..]
            .iter()
            .take_while(|c| c.is_ascii_alphanumeric())
            .count();
    let name = &html[name_start..name_end];
    let after = end_of_tag(b, name_end);
    let is = |list: &[&str]| list.iter().any(|n| n.eq_ignore_ascii_case(name));
    let self_closing = after >= 2 && b[after - 2] == b'/';
    if !closing && !self_closing && is(DROPPED) {
        return skip_to_close(html, after, name);
    }
    if name.eq_ignore_ascii_case("pre") {
        *pre = if closing {
            pre.saturating_sub(1)
        } else {
            pre.saturating_add(1)
        };
    }
    if is(PARAGRAPH) {
        *gap = (*gap).max(Gap::Paragraph);
    } else if is(LINE) {
        *gap = (*gap).max(Gap::Line);
    } else if closing && (name.eq_ignore_ascii_case("td") || name.eq_ignore_ascii_case("th")) {
        *gap = (*gap).max(Gap::Tab);
    }
    // Any other tag stands between words as nothing: `a<b>b</b>` is `ab`.
    after
}

/// The place after the `>` that ends the tag whose name ended before `from`. A quote opens a
/// quoted value only right after `=`, so that a stray apostrophe does not swallow the document.
fn end_of_tag(b: &[u8], from: usize) -> usize {
    let mut quote = None;
    let mut last = 0u8;
    for (k, &c) in b[from..].iter().enumerate() {
        match quote {
            Some(q) => {
                if c == q {
                    quote = None;
                }
            }
            None => {
                if c == b'>' {
                    return from + k + 1;
                }
                if (c == b'"' || c == b'\'') && last == b'=' {
                    quote = Some(c);
                }
                if !c.is_ascii_whitespace() {
                    last = c;
                }
            }
        }
    }
    b.len()
}

/// The place after the end tag of `name`, searched from `from`; the end of the text when there
/// is none (an element left open drops what follows, as it would hide it).
fn skip_to_close(html: &str, from: usize, name: &str) -> usize {
    let b = html.as_bytes();
    let mut at = from;
    while let Some(p) = b[at..].iter().position(|&c| c == b'<') {
        let start = at + p;
        let rest = &b[start + 2..];
        if b.get(start + 1) == Some(&b'/')
            && rest.len() >= name.len()
            && rest[..name.len()].eq_ignore_ascii_case(name.as_bytes())
            && rest
                .get(name.len())
                .is_none_or(|c| !c.is_ascii_alphanumeric())
        {
            return end_of_tag(b, start + 2 + name.len());
        }
        at = start + 1;
    }
    b.len()
}

/// The character the reference at `i` (which is at a `&`) names, and how many bytes it takes;
/// a `&` that does not begin one is itself.
fn reference(html: &str, i: usize) -> (char, usize) {
    let b = html.as_bytes();
    // A reference is short: look no further than this for its `;`.
    const LONGEST: usize = 12;
    let window = &b[i + 1..b.len().min(i + 1 + LONGEST)];
    let Some(semi) = window.iter().position(|&c| c == b';') else {
        return ('&', 1);
    };
    let body = &html[i + 1..i + 1 + semi];
    let used = semi + 2;
    if let Some(num) = body.strip_prefix('#') {
        let value = match num.strip_prefix(['x', 'X']) {
            Some(hex) => u32::from_str_radix(hex, 16).ok(),
            None => num.parse::<u32>().ok(),
        };
        return match value {
            Some(v) => (
                char::from_u32(v)
                    .filter(|&c| c != '\0')
                    .unwrap_or('\u{fffd}'),
                used,
            ),
            None => ('&', 1),
        };
    }
    match ENTITIES.iter().find(|(n, _)| *n == body) {
        Some(&(_, c)) => (c, used),
        None => ('&', 1),
    }
}

// ---- RTF to text ----

/// Control words whose group is not text to read.
const RTF_DROPPED: &[&str] = &[
    "fonttbl",
    "colortbl",
    "expandedcolortbl",
    "stylesheet",
    "info",
    "pict",
    "header",
    "headerl",
    "headerr",
    "headerf",
    "footer",
    "footerl",
    "footerr",
    "footerf",
    "object",
    "themedata",
    "colorschememapping",
    "latentstyles",
    "datastore",
    "listtable",
    "listoverridetable",
    "rsidtbl",
    "generator",
    "fldinst",
    "xmlnstbl",
    "private",
];

/// How deep groups may nest before the rest is not read.
const RTF_DEPTH: usize = 256;
/// Maximum `\ucN` fallback character count accepted.
const RTF_MAX_FALLBACK: usize = 16;

/// The characters Windows-1252 has in place of the control characters 0x80 to 0x9f.
const CP1252: [char; 32] = [
    '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž', '\u{8f}',
    '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}', 'ž', 'Ÿ',
];

/// The text of a piece of RTF: its groups for fonts, colours, styles, pictures and the like
/// dropped, paragraphs and lines kept as breaks, tabs as tabs, `\'xx` and `\uN` escapes turned
/// into the characters they name. One pass over the bytes; nothing in it is run or followed.
/// Empty for text that does not begin as RTF does.
pub fn rtf_to_text(rtf: &str) -> String {
    if !rtf.starts_with("{\\rtf") {
        return String::new();
    }
    let rtf = clamp_utf8(rtf, CLIPBOARD_LIMIT);
    #[derive(Clone, Copy)]
    struct Group {
        skip: bool,
        /// How many characters follow a `\uN` as what to show when it cannot be.
        fallback: usize,
    }
    let b = rtf.as_bytes();
    let mut out = String::with_capacity(rtf.len().min(1 << 16));
    let mut stack: Vec<Group> = Vec::new();
    let mut cur = Group {
        skip: false,
        fallback: 1,
    };
    // Characters still to be passed over after a `\uN`, and the first half of a pair.
    let mut pass = 0usize;
    let mut high: Option<u16> = None;
    let mut i = 0;
    while i < b.len() && out.len() < CLIPBOARD_LIMIT {
        match b[i] {
            b'{' => {
                if stack.len() >= RTF_DEPTH {
                    break;
                }
                stack.push(cur);
                i += 1;
            }
            b'}' => {
                match stack.pop() {
                    Some(g) => cur = g,
                    None => break,
                }
                i += 1;
            }
            b'\\' => {
                i += 1;
                let Some(&c) = b.get(i) else { break };
                match c {
                    b'\\' | b'{' | b'}' => {
                        i += 1;
                        rtf_char(&mut out, cur.skip, &mut pass, char::from(c));
                    }
                    b'\'' => {
                        let hex = rtf
                            .get(i + 1..i + 3)
                            .and_then(|h| u8::from_str_radix(h, 16).ok());
                        if let Some(v) = hex {
                            i += 3;
                            let ch = match v {
                                0x80..=0x9f => CP1252[usize::from(v - 0x80)],
                                v => char::from(v),
                            };
                            rtf_char(&mut out, cur.skip, &mut pass, ch);
                        } else {
                            i += 1;
                        }
                    }
                    b'*' => {
                        // An ignorable destination: a group a reader that does not know it drops.
                        cur.skip = true;
                        i += 1;
                    }
                    b'~' => {
                        i += 1;
                        rtf_char(&mut out, cur.skip, &mut pass, ' ');
                    }
                    b'_' => {
                        i += 1;
                        rtf_char(&mut out, cur.skip, &mut pass, '-');
                    }
                    b'\n' | b'\r' => {
                        i += 1;
                        rtf_char(&mut out, cur.skip, &mut pass, '\n');
                    }
                    c if c.is_ascii_alphabetic() => {
                        let end = i + b[i..]
                            .iter()
                            .take_while(|c| c.is_ascii_alphabetic())
                            .count();
                        let word = &rtf[i..end];
                        i = end;
                        let sign = if b.get(i) == Some(&b'-') {
                            i += 1;
                            -1
                        } else {
                            1
                        };
                        let digits = b[i..].iter().take_while(|c| c.is_ascii_digit()).count();
                        let param = rtf[i..i + digits].parse::<i32>().ok().map(|n| n * sign);
                        i += digits;
                        // One space ends a control word and is not text.
                        if b.get(i) == Some(&b' ') {
                            i += 1;
                        }
                        if RTF_DROPPED.contains(&word) {
                            cur.skip = true;
                            continue;
                        }
                        let literal = match word {
                            "par" | "line" | "sect" | "page" => Some('\n'),
                            "tab" | "cell" => Some('\t'),
                            "row" => Some('\n'),
                            "emdash" => Some('—'),
                            "endash" => Some('–'),
                            "bullet" => Some('•'),
                            "lquote" => Some('‘'),
                            "rquote" => Some('’'),
                            "ldblquote" => Some('“'),
                            "rdblquote" => Some('”'),
                            "emspace" | "enspace" | "qmspace" => Some(' '),
                            _ => None,
                        };
                        if let Some(ch) = literal {
                            rtf_char(&mut out, cur.skip, &mut pass, ch);
                        } else if word == "uc" {
                            cur.fallback =
                                param.map_or(1, |n| (n.max(0) as usize).min(RTF_MAX_FALLBACK));
                        } else if word == "u"
                            && let Some(n) = param
                        {
                            let unit = (n & 0xffff) as u16;
                            let ch = match (high.take(), unit) {
                                (Some(h), lo @ 0xdc00..=0xdfff) => {
                                    char::decode_utf16([h, lo]).next().and_then(Result::ok)
                                }
                                (_, h @ 0xd800..=0xdbff) => {
                                    high = Some(h);
                                    None
                                }
                                (_, u) => char::from_u32(u32::from(u)),
                            };
                            if !cur.skip {
                                if let Some(ch) = ch {
                                    out.push(ch);
                                }
                                pass = cur.fallback;
                            }
                        }
                    }
                    _ => {
                        i += rtf[i..].chars().next().map_or(1, char::len_utf8);
                    }
                }
            }
            b'\n' | b'\r' => i += 1,
            _ => {
                let ch = rtf[i..].chars().next().unwrap_or('\u{fffd}');
                i += ch.len_utf8();
                rtf_char(&mut out, cur.skip, &mut pass, ch);
            }
        }
    }
    out.truncate(out.trim_end_matches('\n').len());
    out
}

/// Adds `c` unless the group is dropped or it is a stand-in for a `\uN`.
fn rtf_char(out: &mut String, skip: bool, pass: &mut usize, c: char) {
    if skip {
        return;
    }
    if *pass > 0 {
        *pass -= 1;
        return;
    }
    out.push(c);
}

// ---- Files ----

/// The path a `file://` address names; `None` for another address, or one that names a file by
/// number (which only the system can resolve).
#[cfg(any(target_os = "macos", test))]
pub fn path_of_file_url(url: &str) -> Option<PathBuf> {
    let rest = url.strip_prefix("file://")?;
    let path = match rest.strip_prefix("localhost") {
        Some(p) => p,
        None => rest,
    };
    if !path.starts_with('/') || path.starts_with("/.file/") {
        return None;
    }
    let b = path.as_bytes();
    let mut bytes = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            let v = path
                .get(i + 1..i + 3)
                .and_then(|h| u8::from_str_radix(h, 16).ok())?;
            bytes.push(v);
            i += 3;
        } else {
            bytes.push(b[i]);
            i += 1;
        }
    }
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStringExt;
        Some(PathBuf::from(std::ffi::OsString::from_vec(bytes)))
    }
    #[cfg(not(unix))]
    {
        String::from_utf8(bytes).ok().map(PathBuf::from)
    }
}

/// The `file://` address of `path`.
#[cfg(any(target_os = "macos", test))]
pub fn file_url_of_path(path: &Path) -> String {
    #[cfg(unix)]
    let bytes = {
        use std::os::unix::ffi::OsStrExt;
        path.as_os_str().as_bytes().to_vec()
    };
    #[cfg(not(unix))]
    let bytes = path.to_string_lossy().into_owned().into_bytes();
    let mut url = String::from("file://");
    for c in bytes {
        if c.is_ascii_alphanumeric() || matches!(c, b'/' | b'-' | b'_' | b'.' | b'~') {
            url.push(char::from(c));
        } else {
            url.push_str(&format!("%{c:02X}"));
        }
    }
    url
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_go_and_paragraphs_stay() {
        assert_eq!(
            html_to_text("<p>One <b>bold</b> word.</p><p>Two.</p>"),
            "One bold word.\n\nTwo."
        );
        assert_eq!(html_to_text("a<br>b<br/>c"), "a\nb\nc");
        assert_eq!(html_to_text("<div>a</div><div>b</div>"), "a\nb");
        assert_eq!(html_to_text("<h1>T</h1><p>x</p>"), "T\n\nx");
        assert_eq!(
            html_to_text("<ul><li>one</li><li>two</li></ul>"),
            "one\ntwo"
        );
        assert_eq!(html_to_text("an<i>other</i>"), "another");
    }

    #[test]
    fn rows_have_tabs_between_cells() {
        assert_eq!(
            html_to_text(
                "<table><tr><td>a</td><td>b</td></tr><tr><td>c</td><td>d</td></tr></table>"
            ),
            "a\tb\nc\td"
        );
    }

    #[test]
    fn white_space_collapses_except_in_pre() {
        assert_eq!(html_to_text("  a \n\t b  "), "a b");
        assert_eq!(html_to_text("<pre>a  b\n  c</pre>"), "a  b\n  c");
        assert_eq!(html_to_text("x<pre>\n y</pre>z"), "x\n\n\n y\n\nz");
    }

    #[test]
    fn references_are_decoded() {
        assert_eq!(
            html_to_text("a &amp; b &lt;c&gt; &quot;d&quot; &#65;&#x1F600; &nbsp;&hellip;"),
            "a & b <c> \"d\" A😀  …"
        );
        // Not a reference: left as written.
        assert_eq!(
            html_to_text("AT&T &nosuch; &#xZZ; & &"),
            "AT&T &nosuch; &#xZZ; & &"
        );
        // A number that is not a character.
        assert_eq!(
            html_to_text("&#0; &#1114112; &#xD800;"),
            "\u{fffd} \u{fffd} \u{fffd}"
        );
        // The one that decodes to a tag is text, not a tag.
        assert_eq!(
            html_to_text("&lt;script&gt;x&lt;/script&gt;"),
            "<script>x</script>"
        );
    }

    #[test]
    fn scripts_styles_and_the_head_are_dropped() {
        assert_eq!(
            html_to_text(
                "<head><title>T</title><style>p{}</style></head><body>Hi<script>alert('<b>')</script> there</body>"
            ),
            "Hi there"
        );
        assert_eq!(html_to_text("a<SCRIPT type=x>1</SCRIPT >b"), "ab");
        // An element left open drops what follows.
        assert_eq!(html_to_text("a<style>b"), "a");
        // The end tag must be the same element: a longer name is not it.
        assert_eq!(html_to_text("<script>a</scripts>b</script>c"), "c");
        // Comments and declarations.
        assert_eq!(html_to_text("<!DOCTYPE html>a<!-- <b>x</b> -->b"), "ab");
        assert_eq!(html_to_text("a<!-- never closed"), "a");
        assert_eq!(html_to_text("<?xml version=\"1.0\"?>a"), "a");
    }

    #[test]
    fn a_greater_than_in_a_value_does_not_end_a_tag() {
        assert_eq!(html_to_text("<a title=\"1 > 0\">link</a>"), "link");
        assert_eq!(html_to_text("<a title='x>y' href=z>t</a>"), "t");
        // A stray apostrophe is not a quote.
        assert_eq!(html_to_text("<a title=it's>t</a> after"), "t after");
    }

    #[test]
    fn what_is_not_a_tag_is_text() {
        assert_eq!(
            html_to_text("1 < 2 and 3 > 2, a <3"),
            "1 < 2 and 3 > 2, a <3"
        );
        assert_eq!(html_to_text("a </ b"), "a </ b");
        assert_eq!(html_to_text("<"), "<");
        // A tag that never ends takes the rest.
        assert_eq!(html_to_text("a <b never"), "a");
    }

    #[test]
    fn a_hostile_document_is_read_in_one_pass() {
        // Deep nesting, many open elements and long attributes cost what their bytes cost.
        let deep = "<div>".repeat(200_000) + "x" + &"</div>".repeat(200_000);
        assert_eq!(html_to_text(&deep), "x");
        let pres = "<pre>".repeat(100_000) + "y";
        assert_eq!(html_to_text(&pres), "y");
        let amps = "&".repeat(300_000);
        assert_eq!(html_to_text(&amps).len(), 300_000);
        let lts = "<a".repeat(100_000);
        assert_eq!(html_to_text(&lts), "");
        let scripts = "<script>".repeat(50_000);
        assert_eq!(html_to_text(&scripts), "");
        let quotes = "<a b=\"".to_string() + &"c".repeat(500_000);
        assert_eq!(html_to_text(&quotes), "");
    }

    #[test]
    fn rtf_is_text_without_what_is_around_it() {
        let rtf = r"{\rtf1\ansi\deff0{\fonttbl{\f0 Helvetica;}}{\colortbl;\red0\green0\blue0;}\f0\fs24 Hello \b world\b0.\par Second line, caf\'e9 and \u8212? dash.\par}";
        assert_eq!(
            rtf_to_text(rtf),
            "Hello world.\nSecond line, café and — dash."
        );
        // Tabs, a face as a pair, ignorable destinations and the text of a field.
        let rtf = r"{\rtf1{\*\generator X;}a\tab b {\u-10179?\u-8704?}{\field{\*\fldinst HYPERLINK x}{\fldrslt link}}}";
        assert_eq!(rtf_to_text(rtf), "a\tb 😀link");
        assert_eq!(rtf_to_text(r"{\rtf1 \{x\} \\}"), "{x} \\");
        assert_eq!(rtf_to_text("plain"), "");
        assert_eq!(rtf_to_text(r"{\rtf1 caf\'e9 \'93q\'94}"), "café “q”");
    }

    #[test]
    fn a_hostile_rtf_is_read_in_one_pass() {
        let deep = r"{\rtf1".to_string() + &"{".repeat(1_000_000) + "x";
        assert_eq!(rtf_to_text(&deep), "");
        let words = r"{\rtf1 ".to_string() + &r"\b ".repeat(300_000) + "x}";
        assert_eq!(rtf_to_text(&words), "x");
    }

    #[test]
    fn the_text_of_an_item_prefers_plain_then_html_then_rtf() {
        let mut item = ClipboardItem::default();
        assert_eq!(item.plain_text(), None);
        assert!(item.is_empty());
        item.rtf = Some(r"{\rtf1 from rtf}".into());
        assert_eq!(item.plain_text().as_deref(), Some("from rtf"));
        item.html = Some("<p>from <i>html</i></p>".into());
        assert_eq!(item.plain_text().as_deref(), Some("from html"));
        item.text = Some("from text".into());
        assert_eq!(item.plain_text().as_deref(), Some("from text"));
        // A picture has no text.
        let pic = ClipboardItem {
            image: Some(ClipboardImage {
                format: ImageFormat::Png,
                data: vec![1, 2, 3],
            }),
            ..ClipboardItem::default()
        };
        assert_eq!(pic.plain_text(), None);
        assert!(!pic.is_empty());
        assert_eq!(pic.size(), 3);
    }

    #[test]
    fn an_item_over_the_limit_is_oversized() {
        let big = ClipboardItem::text("x".repeat(CLIPBOARD_LIMIT + 1));
        assert!(big.is_oversized());
        let fine = ClipboardItem::text("x".repeat(CLIPBOARD_LIMIT));
        assert!(!fine.is_oversized());
        let flagged = ClipboardItem {
            oversized: true,
            ..ClipboardItem::default()
        };
        assert!(flagged.is_oversized());
    }

    #[test]
    fn file_addresses_go_both_ways() {
        let p = Path::new("/Users/a b/c é.txt");
        let url = file_url_of_path(p);
        assert_eq!(url, "file:///Users/a%20b/c%20%C3%A9.txt");
        assert_eq!(path_of_file_url(&url).as_deref(), Some(p));
        assert_eq!(
            path_of_file_url("file://localhost/tmp/x").as_deref(),
            Some(Path::new("/tmp/x"))
        );
        assert_eq!(path_of_file_url("https://x/y"), None);
        assert_eq!(path_of_file_url("file:///.file/id=1.2"), None);
        assert_eq!(path_of_file_url("file:///bad%zz"), None);
    }

    #[test]
    fn adversarial_html_is_bounded_and_drops_scripts() {
        // Deeply nested divs and unclosed script/comment tags must run in linear time and never panic.
        let deep = format!("{}hello{}", "<div>".repeat(10_000), "</div>".repeat(10_000));
        assert_eq!(html_to_text(&deep), "hello");

        let unclosed_script = format!("safe<script>{}", "alert(1);".repeat(20_000));
        assert_eq!(html_to_text(&unclosed_script), "safe");

        let unclosed_comment = format!("visible<!--{}", "x".repeat(50_000));
        assert_eq!(html_to_text(&unclosed_comment), "visible");

        let unclosed_attr = format!("before<a href=\"{}", "a".repeat(50_000));
        assert_eq!(html_to_text(&unclosed_attr), "before");
    }

    #[test]
    fn adversarial_rtf_stops_at_depth_and_handles_malformed_escapes() {
        let deep = format!("{{\\rtf1{}hidden{}", "{".repeat(5_000), "}".repeat(5_000));
        assert_eq!(rtf_to_text(&deep), "");

        // Truncated hex escape at EOF and huge \uc fallback must not panic or swallow huge counts.
        assert_eq!(rtf_to_text(r"{\rtf1 abc\'"), "abc");
        assert_eq!(
            rtf_to_text(r"{\rtf1 \uc999999999 \u65?12345678901234567890}"),
            "A67890"
        );
    }
}
