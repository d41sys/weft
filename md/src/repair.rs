//! What of a block that is still being written is shown.
//!
//! The text at the end of a streaming reply is not finished: a `**` has not been closed, a
//! code fence is open, a table row is half written, a line of `-` could be a rule, a list or the
//! underline of a heading. Drawn as it stands, each of those flashes stray marks and
//! restyles the text when the next character comes. `visible` returns the text to parse instead:
//!
//! - a last line that is nothing yet (a bullet with no text, a lone `#`, `---`, `|`, one or two
//!   backticks, a fence that has no newline) is left out until it is more;
//! - an unclosed `**`, `*`, `_`, `~~`, `` ` `` or link `[text](par` is closed at the end, so
//!   it parses as the closed form would; one that has no text after it yet is left out;
//! - a formula that is not closed (`$x^2`, `$$` and the lines after it) is closed at the end
//!   (including open braces, `\left` delimiters and `\begin{...}` environments in reverse order),
//!   and an incomplete trailing command, `\begin{...`, `\end{...`, `\left` or `\right` is left out
//!   until it is complete;
//! - an open code fence ends without its closing line, and a closing line half typed is left out.
//!
//! Only the open block is changed, and only at its end: what comes before is the text as written.
//! The work is linear in the length of the open block.

use std::borrow::Cow;
use std::collections::HashMap;

/// The text of `tail`, the source from the start of the open block, as it is drawn.
pub fn visible(tail: &str) -> Cow<'_, str> {
    let last_start = tail.rfind('\n').map_or(0, |p| p + 1);
    let fences = scan(&tail[..last_start]);
    let partial = &tail[last_start..];
    let mut end = tail.len();
    if !partial.is_empty() {
        let hide = match fences.open {
            Some((ch, len)) => {
                let t = partial.trim();
                !t.is_empty() && t.len() < len && t.bytes().all(|b| b == ch)
            }
            None => could_become_more(partial),
        };
        if hide {
            end = last_start;
        }
    }
    let shown = &tail[..end];
    if fences.open.is_some() {
        return Cow::Borrowed(shown);
    }
    let seg = fences.segment.min(shown.len());
    let segment = &shown[seg..];
    if segment.is_empty() || segment.trim_start().starts_with('<') {
        return Cow::Borrowed(shown);
    }
    match close_inline(segment) {
        None => Cow::Borrowed(shown),
        Some((keep, suffix)) => {
            let mut s = String::with_capacity(seg + keep + suffix.len());
            s.push_str(&shown[..seg + keep]);
            s.push_str(&suffix);
            Cow::Owned(s)
        }
    }
}

/// Whether the last, unfinished line of a block could still turn into something else once it
/// has more characters, so that drawing it now would be drawn again.
fn could_become_more(line: &str) -> bool {
    let t = line.trim_end();
    let s = t.trim_start();
    if s.is_empty() || t.len() - s.len() >= 4 {
        return false;
    }
    let mut s = s;
    let mut quoted = false;
    while let Some(rest) = s.strip_prefix('>') {
        s = rest.trim_start();
        quoted = true;
    }
    if quoted && s.is_empty() {
        return true;
    }
    if matches!(s, "-" | "*" | "+") {
        return true;
    }
    // A task mark being typed: `- [`, `- [ `, `- [x]`.
    if let Some(rest) = s
        .strip_prefix("- ")
        .or_else(|| s.strip_prefix("* "))
        .or_else(|| s.strip_prefix("+ "))
        && rest.starts_with('[')
        && rest.len() <= 3
        && rest
            .bytes()
            .all(|b| matches!(b, b'[' | b']' | b' ' | b'x' | b'X'))
    {
        return true;
    }
    let digits = s.bytes().take_while(u8::is_ascii_digit).count();
    if (1..=9).contains(&digits) && matches!(&s[digits..], "." | ")") {
        return true;
    }
    if s.len() <= 6 && s.bytes().all(|b| b == b'#') {
        return true;
    }
    // A rule, the underline of a heading, or a bold or italic mark with nothing after it.
    if s.bytes()
        .all(|b| matches!(b, b'-' | b'=' | b'*' | b'_' | b'+'))
    {
        return true;
    }
    if s.len() < 3 && (s.bytes().all(|b| b == b'`') || s.bytes().all(|b| b == b'~')) {
        return true;
    }
    s == "$" || s == "$$" || s.starts_with("```") || s.starts_with("~~~") || s.starts_with('|')
}

/// What the complete lines of a block say about fences.
struct Fences {
    /// A fence that is open at the end: its character and how many it is made of.
    open: Option<(u8, usize)>,
    /// Where the text that may still hold an open mark starts: after the last blank line, or the
    /// last fence.
    segment: usize,
}

/// A line without what comes before its text: the room, quote marks, a list mark.
fn bare(line: &str) -> &str {
    let mut s = line.trim_start();
    while let Some(rest) = s.strip_prefix('>') {
        s = rest.trim_start();
    }
    for mark in ["- ", "* ", "+ "] {
        if let Some(rest) = s.strip_prefix(mark) {
            return rest.trim_start();
        }
    }
    let digits = s.bytes().take_while(u8::is_ascii_digit).count();
    if (1..=9).contains(&digits) && (s[digits..].starts_with(". ") || s[digits..].starts_with(") "))
    {
        return s[digits + 2..].trim_start();
    }
    s
}

/// A run of at least three backticks or tildes at the start of `line` (backticks have no
/// backtick after them on the line): its character and length.
fn fence_of(line: &str) -> Option<(u8, usize)> {
    let b = line.as_bytes();
    let ch = *b.first()?;
    if ch != b'`' && ch != b'~' {
        return None;
    }
    let n = b.iter().take_while(|&&c| c == ch).count();
    if n < 3 || (ch == b'`' && line[n..].contains('`')) {
        return None;
    }
    Some((ch, n))
}

fn scan(complete: &str) -> Fences {
    let mut open: Option<(u8, usize)> = None;
    let mut segment = 0;
    let mut off = 0;
    for line in complete.split_inclusive('\n') {
        let next = off + line.len();
        let text = line.trim_end_matches(['\n', '\r']);
        let s = bare(text);
        match open {
            Some((ch, len)) => {
                let t = s.trim_end();
                if t.len() >= len && t.bytes().all(|b| b == ch) {
                    open = None;
                    segment = next;
                }
            }
            None => {
                if let Some(f) = fence_of(s) {
                    open = Some(f);
                } else if text.trim().is_empty() {
                    segment = next;
                }
            }
        }
        off = next;
    }
    Fences { open, segment }
}

// ---- Marks that are not closed ----

#[derive(Debug)]
enum Kind {
    /// A run of `*`, `_` or (as two) `~`, with this many of it still open.
    Mark { ch: u8, left: usize },
    /// A code span opened by this many backticks.
    Code(usize),
    /// The `(` of a link's address, with the quote of its title open (0: none).
    Dest(u8),
    /// A `[` that no `]` has met.
    Bracket,
    /// A formula opened by this many `$` (1 in line, 2 of its own), not closed.
    Math(usize),
}

#[derive(Debug)]
struct Open {
    kind: Kind,
    pos: usize,
    end: usize,
}

/// The marks that are open, in order.
#[derive(Default)]
struct Stack {
    open: Vec<Open>,
    /// Which of `open` are a `*`, a `_`, a `~` and a `[`. What closes one asks for the nearest of
    /// its kind, and any number of others may be open after it.
    of_kind: [Vec<usize>; 4],
}

const BRACKET: usize = 3;

/// The place in `Stack::of_kind` of a mark made of `ch`.
fn mark_kind(ch: u8) -> usize {
    match ch {
        b'*' => 0,
        b'_' => 1,
        _ => 2,
    }
}

impl Stack {
    fn push(&mut self, kind: Kind, pos: usize, end: usize) {
        let of = match kind {
            Kind::Mark { ch, .. } => Some(mark_kind(ch)),
            Kind::Bracket => Some(BRACKET),
            Kind::Code(_) | Kind::Dest(_) | Kind::Math(_) => None,
        };
        if let Some(of) = of {
            self.of_kind[of].push(self.open.len());
        }
        self.open.push(Open { kind, pos, end });
    }

    fn truncate(&mut self, len: usize) {
        self.open.truncate(len);
        for at in &mut self.of_kind {
            while at.pop_if(|k| *k >= len).is_some() {}
        }
    }

    /// Which of the open marks is the nearest of this kind.
    fn nearest(&self, kind: usize) -> Option<usize> {
        self.of_kind[kind].last().copied()
    }
}

fn is_punct(c: char) -> bool {
    c.is_ascii_punctuation() || (!c.is_alphanumeric() && !c.is_whitespace())
}

/// The end of the text to keep, and what to add after it, so that every mark open at the end of
/// `seg` is closed. `None` when there is nothing to do.
fn close_inline(seg: &str) -> Option<(usize, String)> {
    let b = seg.as_bytes();
    let runs = backtick_runs(b);
    let mut st = Stack::default();
    // Whether there may still be a closer for a formula of one and of two `$`: where there is
    // none for one formula, there is none for those after it.
    let mut closers = [true; 2];
    let last_tex = seg.rfind(['\\', '^', '_', '{']);
    let mut i = 0;
    let mut line_start = true;
    // A run of marks at the very end that opens and closes nothing.
    let mut stray: Option<usize> = None;
    while i < b.len() {
        if line_start {
            line_start = false;
            let (skip, new_block) = block_mark(&seg[i..]);
            if new_block {
                st.truncate(0);
            }
            i += skip;
            continue;
        }
        let c = b[i];
        match c {
            b'\n' => {
                line_start = true;
                i += 1;
            }
            b'\\' => {
                if b.get(i + 1) == Some(&b'\n') {
                    line_start = true;
                }
                i += 2;
            }
            b'`' => {
                // A backtick that an escape cut a run short of starts no code span.
                let Ok(at) = runs.binary_search_by_key(&i, |r| r.pos) else {
                    i += 1;
                    continue;
                };
                let run = &runs[at];
                match run.next_same {
                    Some(n) => i = runs[n].pos + runs[n].len,
                    None => {
                        st.push(Kind::Code(run.len), i, i + run.len);
                        break;
                    }
                }
            }
            b'*' | b'_' | b'~' => {
                let n = b[i..].iter().take_while(|&&x| x == c).count();
                if c == b'~' && n != 2 {
                    // A single tilde, or three, is not a mark; at the very end it may be the
                    // start of one.
                    if seg[i + n..].trim_start().is_empty() {
                        stray = Some(i);
                    }
                    i += n;
                    continue;
                }
                let prev = seg[..i].chars().next_back().unwrap_or(' ');
                let next = seg[i + n..].chars().next().unwrap_or(' ');
                let left = !next.is_whitespace()
                    && (!is_punct(next) || prev.is_whitespace() || is_punct(prev));
                let right = !prev.is_whitespace()
                    && (!is_punct(prev) || next.is_whitespace() || is_punct(next));
                let (can_open, can_close) = if c == b'_' {
                    (
                        left && (!right || is_punct(prev)),
                        right && (!left || is_punct(next)),
                    )
                } else {
                    (left, right)
                };
                let mut rest = n;
                while can_close && rest > 0 {
                    // The nearest open mark of this character, not past a link's text.
                    let Some(k) = st.nearest(mark_kind(c)) else {
                        break;
                    };
                    if st.nearest(BRACKET).is_some_and(|b| b > k) {
                        break;
                    }
                    st.truncate(k + 1);
                    if let Kind::Mark { left, .. } = &mut st.open[k].kind {
                        let used = rest.min(*left);
                        *left -= used;
                        rest -= used;
                        if *left == 0 {
                            st.truncate(k);
                        }
                    }
                }
                if rest > 0 && can_open {
                    st.push(Kind::Mark { ch: c, left: rest }, i, i + n);
                } else if rest == n && seg[i + n..].trim_start().is_empty() {
                    stray = Some(i);
                }
                i += n;
            }
            b'$' => {
                let n = b[i..].iter().take_while(|&&x| x == b'$').count();
                if n > 2 {
                    i += n;
                    continue;
                }
                let next = seg[i + n..].chars().next();
                // A `$` with a space after it opens nothing. One that nothing closes yet is a
                // formula only when what follows reads as TeX (`$x^2`, `$\\alpha`, `$a_i`): `$5`
                // and `$HOME` are words, and are not drawn as a formula while they arrive.
                if n == 1 && next.is_some_and(char::is_whitespace) {
                    i += n;
                    continue;
                }
                let tex_like = n == 2 || last_tex.is_some_and(|at| at >= i + n);
                let end = closers[n - 1].then(|| math_end(b, i + n, n)).flatten();
                closers[n - 1] = end.is_some();
                match end {
                    Some(end) => i = end,
                    None if !tex_like && next.is_some() => i += n,
                    None => {
                        st.push(Kind::Math(n), i, i + n);
                        break;
                    }
                }
            }
            b'[' => {
                st.push(Kind::Bracket, i, i + 1);
                i += 1;
            }
            b']' => {
                i += 1;
                if let Some(k) = st.nearest(BRACKET) {
                    st.truncate(k);
                    if b.get(i) == Some(&b'(') {
                        match dest_end(b, i) {
                            Ok(end) => i = end,
                            Err(quote) => {
                                st.push(Kind::Dest(quote), i, b.len());
                                break;
                            }
                        }
                    }
                }
            }
            _ => i += 1,
        }
    }
    let mut st = st.open;
    // A mark with nothing after it yet is not drawn; the others are closed after the text.
    let mut keep = stray.unwrap_or(seg.len());
    // A formula's open constructs (`{`, `\left`, `\begin{...}`) and incomplete trailing tokens.
    let mut math_suffix = String::new();
    if let Some(o) = st.last()
        && let Kind::Math(n) = o.kind
    {
        if n == 2 && ends_with_unescaped_dollar(&seg[o.end..keep]) {
            keep -= 1;
        }
        let (tex_keep, tex_suffix) = repair_tex(&seg[o.end..keep]);
        keep = o.end + tex_keep;
        math_suffix = tex_suffix;
    }
    loop {
        let t = seg[..keep].trim_end().len();
        match st.last() {
            Some(o)
                if matches!(o.kind, Kind::Mark { .. } | Kind::Code(_) | Kind::Math(_))
                    && o.end >= t =>
            {
                keep = o.pos;
                st.pop();
            }
            Some(o) if matches!(o.kind, Kind::Bracket) && o.end >= t => {
                // A bracket that has nothing in it yet stays: it may be text.
                st.pop();
            }
            _ => break,
        }
    }
    let mut suffix = String::new();
    for o in st.iter().rev() {
        match o.kind {
            Kind::Mark { ch, left } => suffix.extend(std::iter::repeat_n(ch as char, left)),
            Kind::Code(n) => suffix.extend(std::iter::repeat_n('`', n)),
            Kind::Math(n) => {
                suffix.push_str(&math_suffix);
                suffix.extend(std::iter::repeat_n('$', n));
            }
            Kind::Dest(q) => {
                if q != 0 {
                    suffix.push(q as char);
                }
                suffix.push(')');
            }
            Kind::Bracket => {}
        }
    }
    if suffix.is_empty() {
        return (keep < seg.len()).then_some((keep, suffix));
    }
    // Marks close against the last letter, not a space that came before them.
    let keep = seg[..keep].trim_end().len();
    Some((keep, suffix))
}

/// Where the formula that `n` dollar signs opened at `from` ends, after its closing signs: the
/// next run of just `n` of them, not one that is escaped.
fn math_end(b: &[u8], from: usize, n: usize) -> Option<usize> {
    let mut j = from;
    while j < b.len() {
        match b[j] {
            b'\\' => j += 2,
            b'$' => {
                let m = b[j..].iter().take_while(|&&x| x == b'$').count();
                // A single `$` closes a formula when no space is before it and no digit after it:
                // `$5 and $10` is two prices.
                let closes = n == 2
                    || (j > from
                        && !b[j - 1].is_ascii_whitespace()
                        && !b.get(j + 1).is_some_and(u8::is_ascii_digit));
                if m == n && closes {
                    return Some(j + m);
                }
                j += m;
            }
            _ => j += 1,
        }
    }
    None
}

/// Deepest open TeX brace, `\left` or `\begin{...}` stack tracked while repairing a streaming
/// formula. What closes more than this does not fit in the suffix.
const MAX_TEX_ENV_DEPTH: usize = MAX_TEX_REPAIR_SUFFIX_BYTES;
/// Maximum byte length of a TeX environment name (`\begin{name}`) tracked by streaming repair.
const MAX_TEX_ENV_NAME_BYTES: usize = 24;
/// Maximum byte length of the TeX closing suffix appended to an unclosed streaming formula.
const MAX_TEX_REPAIR_SUFFIX_BYTES: usize = 256;

/// One open construct in a streaming TeX formula, closed in exact reverse order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TexFrame<'a> {
    /// An open `{` group.
    Brace,
    /// An open `\left<delim>` pair.
    Left,
    /// An open `\begin{name}` environment.
    Env(&'a str),
}

/// Whether `tex` ends with a `$` that is not escaped by an odd run of preceding backslashes.
fn ends_with_unescaped_dollar(tex: &str) -> bool {
    let b = tex.as_bytes();
    if b.last() != Some(&b'$') {
        return false;
    }
    let backslashes = b[..b.len() - 1]
        .iter()
        .rev()
        .take_while(|&&c| c == b'\\')
        .count();
    backslashes.is_multiple_of(2)
}

/// Repairs an unclosed streaming TeX formula in a single `O(n)` pass.
///
/// Returns `(keep, suffix)` where `keep <= tex.len()` is a valid UTF-8 boundary (trimming any
/// incomplete trailing command, `\begin{...`, `\end{...`, `\left` or `\right`), and `suffix`
/// closes open braces, `\left` delimiters and `\begin{...}` environments in LIFO order, bounded
/// by `MAX_TEX_ENV_DEPTH` and `MAX_TEX_REPAIR_SUFFIX_BYTES`.
fn repair_tex(tex: &str) -> (usize, String) {
    let b = tex.as_bytes();
    let mut stack: Vec<TexFrame<'_>> = Vec::new();
    // What was opened past the depth that is tracked: its closers are not those of the stack.
    let mut deeper = 0_usize;
    let mut groups = 0_usize;
    let mut keep = tex.len();
    let mut i = 0;

    while i < b.len() {
        match b[i] {
            b'{' => {
                if stack.len() < MAX_TEX_ENV_DEPTH {
                    stack.push(TexFrame::Brace);
                    groups += 1;
                } else {
                    deeper += 1;
                }
                i += 1;
            }
            b'}' => {
                if deeper > 0 {
                    deeper -= 1;
                } else if groups > 0 {
                    // A group ends with what is still open in it.
                    while stack.pop().is_some_and(|f| f != TexFrame::Brace) {}
                    groups -= 1;
                }
                i += 1;
            }
            b'\\' => {
                let cmd_start = i;
                let j = i + 1;
                // A space at the end is taken away, and what is left of `\ ` would escape the
                // closer put after it.
                if tex[j..].trim_start().is_empty() {
                    keep = cmd_start;
                    break;
                }
                if !b[j].is_ascii_alphabetic() {
                    // Escaped symbol such as `\\`, `\{`, `\}`, `\|`, `\,` or `\$`.
                    let ch_len = tex[j..].chars().next().map_or(0, char::len_utf8);
                    i = j + ch_len;
                    continue;
                }
                let mut k = j;
                while k < b.len() && b[k].is_ascii_alphabetic() {
                    k += 1;
                }
                let name = &tex[j..k];
                if k == b.len() && !crate::math::is_command(name) {
                    keep = cmd_start;
                    break;
                }
                match name {
                    "left" | "right" => {
                        let mut d = k;
                        while d < b.len() && b[d].is_ascii_whitespace() {
                            d += 1;
                        }
                        if d == b.len() {
                            keep = cmd_start;
                            break;
                        }
                        let next_i = if b[d] == b'\\' {
                            let dj = d + 1;
                            if dj == b.len() {
                                keep = cmd_start;
                                break;
                            }
                            if b[dj].is_ascii_alphabetic() {
                                let mut dk = dj;
                                while dk < b.len() && b[dk].is_ascii_alphabetic() {
                                    dk += 1;
                                }
                                if dk == b.len() && !crate::math::is_command(&tex[dj..dk]) {
                                    keep = cmd_start;
                                    break;
                                }
                                dk
                            } else {
                                let ch_len = tex[dj..].chars().next().map_or(0, char::len_utf8);
                                dj + ch_len
                            }
                        } else if matches!(b[d], b'{' | b'}') {
                            // Written for `\{`: it opens or closes a group all the same.
                            d
                        } else {
                            let ch_len = tex[d..].chars().next().map_or(0, char::len_utf8);
                            d + ch_len
                        };
                        if name == "left" {
                            if stack.len() < MAX_TEX_ENV_DEPTH {
                                stack.push(TexFrame::Left);
                            } else {
                                deeper += 1;
                            }
                        } else if deeper > 0 {
                            deeper -= 1;
                        } else if stack.last() == Some(&TexFrame::Left) {
                            stack.pop();
                        }
                        i = next_i;
                    }
                    "begin" | "end" => {
                        let mut d = k;
                        while d < b.len() && b[d].is_ascii_whitespace() {
                            d += 1;
                        }
                        if d == b.len() {
                            keep = cmd_start;
                            break;
                        }
                        if b[d] == b'{' {
                            let name_start = d + 1;
                            let limit = b.len().min(name_start + MAX_TEX_ENV_NAME_BYTES);
                            let mut e = name_start;
                            while e < limit && (b[e].is_ascii_alphabetic() || b[e] == b'*') {
                                e += 1;
                            }
                            if e == b.len() {
                                keep = cmd_start;
                                break;
                            }
                            if b[e] == b'}' && e > name_start {
                                let env_name = &tex[name_start..e];
                                if name == "begin" {
                                    if stack.len() < MAX_TEX_ENV_DEPTH {
                                        stack.push(TexFrame::Env(env_name));
                                    } else {
                                        deeper += 1;
                                    }
                                } else if deeper > 0 {
                                    deeper -= 1;
                                } else if stack.last() == Some(&TexFrame::Env(env_name)) {
                                    stack.pop();
                                }
                                i = e + 1;
                            } else {
                                i = d;
                            }
                        } else {
                            i = k;
                        }
                    }
                    _ => i = k,
                }
            }
            _ => i += 1,
        }
    }

    let mut suffix = String::new();
    for frame in stack.into_iter().rev() {
        let needed = match frame {
            TexFrame::Brace => 1,
            TexFrame::Left => "\\right.".len(),
            TexFrame::Env(name) => "\\end{".len() + name.len() + 1,
        };
        if suffix.len() + needed > MAX_TEX_REPAIR_SUFFIX_BYTES {
            break;
        }
        match frame {
            TexFrame::Brace => suffix.push('}'),
            TexFrame::Left => suffix.push_str("\\right."),
            TexFrame::Env(name) => {
                suffix.push_str("\\end{");
                suffix.push_str(name);
                suffix.push('}');
            }
        }
    }

    (keep, suffix)
}

/// What a line starts with that is not its text: how many bytes, and whether it begins a block
/// (a list item, a heading, a quote) so that what was open before does not reach into it.
fn block_mark(line: &str) -> (usize, bool) {
    let b = line.as_bytes();
    let mut i = 0;
    while i < b.len() && b[i] == b' ' {
        i += 1;
    }
    let mut new_block = false;
    while i < b.len() && b[i] == b'>' {
        new_block = true;
        i += 1;
        while i < b.len() && b[i] == b' ' {
            i += 1;
        }
    }
    let rest = &line[i..];
    let rb = rest.as_bytes();
    let list =
        matches!(rb.first(), Some(b'-' | b'*' | b'+')) && matches!(rb.get(1), Some(b' ' | b'\t'));
    if list {
        return (i + 2, true);
    }
    let digits = rb.iter().take_while(|c| c.is_ascii_digit()).count();
    if (1..=9).contains(&digits)
        && matches!(rb.get(digits), Some(b'.' | b')'))
        && matches!(rb.get(digits + 1), Some(b' ' | b'\t'))
    {
        return (i + digits + 2, true);
    }
    let hashes = rb.iter().take_while(|&&c| c == b'#').count();
    if (1..=6).contains(&hashes) && matches!(rb.get(hashes), Some(b' ' | b'\t')) {
        return (i + hashes + 1, true);
    }
    (i, new_block)
}

/// A run of backticks, and where the next run of the same length is.
struct Run {
    pos: usize,
    len: usize,
    next_same: Option<usize>,
}

fn backtick_runs(b: &[u8]) -> Vec<Run> {
    let mut runs = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'`' {
            let len = b[i..].iter().take_while(|&&c| c == b'`').count();
            runs.push(Run {
                pos: i,
                len,
                next_same: None,
            });
            i += len;
        } else {
            i += 1;
        }
    }
    let mut last: HashMap<usize, usize> = HashMap::new();
    for k in (0..runs.len()).rev() {
        runs[k].next_same = last.insert(runs[k].len, k);
    }
    runs
}

/// Where the address that opens with `(` at `open` ends (after its `)`), or, when the text ends
/// first, the quote of a title that is open at the end (0: none).
fn dest_end(b: &[u8], open: usize) -> Result<usize, u8> {
    let mut depth = 0usize;
    let mut quote = 0u8;
    let mut i = open;
    while i < b.len() {
        let c = b[i];
        if c == b'\\' {
            i += 2;
            continue;
        }
        if quote != 0 {
            if c == quote {
                quote = 0;
            }
        } else if (c == b'"' || c == b'\'') && i > open && b[i - 1] == b' ' {
            quote = c;
        } else if c == b'(' {
            depth += 1;
        } else if c == b')' {
            depth -= 1;
            if depth == 0 {
                return Ok(i + 1);
            }
        }
        i += 1;
    }
    Err(quote)
}

#[cfg(test)]
mod tests {
    use pulldown_cmark::{Event, Options, Parser};

    use super::*;

    fn shown(s: &str) -> String {
        visible(s).into_owned()
    }

    /// Whether this text is one formula to what reads the Markdown, and not words with dollar
    /// signs: that takes as many groups closed as were opened.
    fn is_formula(s: &str) -> bool {
        let events: Vec<_> = Parser::new_ext(s, Options::ENABLE_MATH).collect();
        matches!(&events[..], [_, Event::DisplayMath(tex), _] if crate::math::parse(tex).is_some())
    }

    #[test]
    fn open_marks_are_closed() {
        assert_eq!(shown("a **bold"), "a **bold**");
        assert_eq!(shown("a *it"), "a *it*");
        assert_eq!(shown("a _it"), "a _it_");
        assert_eq!(shown("a ~~gone"), "a ~~gone~~");
        assert_eq!(shown("a `code"), "a `code`");
        assert_eq!(shown("a ``co`de"), "a ``co`de``");
        assert_eq!(shown("***both"), "***both***");
        assert_eq!(shown("*a **b"), "*a **b***");
        assert_eq!(shown("**a `b"), "**a `b`**");
        assert_eq!(shown("a [t](http://x.y/p"), "a [t](http://x.y/p)");
        assert_eq!(shown("a [t](u \"ti"), "a [t](u \"ti\")");
        assert_eq!(shown("**[t](u"), "**[t](u)**");
    }

    #[test]
    fn closed_and_literal_marks_are_left() {
        for s in [
            "a **bold** b",
            "2 * 3 * 4",
            "snake_case_name",
            "a `x` b",
            "a [t](u) b",
            "a \\*b",
            "a [b",
            "a ~one~ b",
            "a ~ b",
        ] {
            assert_eq!(shown(s), s);
        }
    }

    #[test]
    fn a_mark_with_nothing_after_it_is_left_out() {
        assert_eq!(shown("a **"), "a ");
        assert_eq!(shown("a **b **"), "a **b**");
        assert_eq!(shown("a `"), "a ");
        assert_eq!(shown("a [t]("), "a [t]()");
    }

    #[test]
    fn a_last_line_that_is_not_yet_anything_is_left_out() {
        assert_eq!(shown("a\n-"), "a\n");
        assert_eq!(shown("a\n---"), "a\n");
        assert_eq!(shown("a\n=="), "a\n");
        assert_eq!(shown("a\n1."), "a\n");
        assert_eq!(shown("a\n##"), "a\n");
        assert_eq!(shown("a\n>"), "a\n");
        assert_eq!(shown("a\n|"), "a\n");
        assert_eq!(
            shown("| a | b |\n|---|---|\n| 1 | 2"),
            "| a | b |\n|---|---|\n"
        );
        assert_eq!(shown("a\n``"), "a\n");
        assert_eq!(shown("a\n```ru"), "a\n");
        // A line that is more is shown.
        assert_eq!(shown("a\n- b"), "a\n- b");
        assert_eq!(shown("a\n--x"), "a\n--x");
    }

    #[test]
    fn an_open_fence_is_not_repaired_inside_and_loses_a_half_closer() {
        assert_eq!(shown("```rs\nlet a = **b;\n"), "```rs\nlet a = **b;\n");
        assert_eq!(shown("```rs\nlet a;\n``"), "```rs\nlet a;\n");
        assert_eq!(shown("```rs\nlet a;\n````"), "```rs\nlet a;\n````");
        assert_eq!(shown("```rs\nx\n```\na **b"), "```rs\nx\n```\na **b**");
    }

    #[test]
    fn marks_do_not_reach_across_list_items_or_blank_lines() {
        assert_eq!(shown("- a *b\n- c"), "- a *b\n- c");
        assert_eq!(shown("a *b\n\nc"), "a *b\n\nc");
        assert_eq!(shown("- a\n- c **d"), "- a\n- c **d**");
    }

    #[test]
    fn hard_break_resets_line_start_for_following_blocks() {
        assert_eq!(shown("a *italic\\\n- item"), "a *italic\\\n- item");
        assert_eq!(shown("a **bold\\\n# Heading"), "a **bold\\\n# Heading");
        assert_eq!(shown("a *italic\\\n> quote"), "a *italic\\\n> quote");
        assert_eq!(shown("a *italic\\\n1. item"), "a *italic\\\n1. item");
        assert_eq!(shown("a *italic\\\r\n- item"), "a *italic\\\r\n- item");
        assert_eq!(shown("a *italic\\\\\n- item"), "a *italic\\\\\n- item");
        assert_eq!(shown("a *italic\\\n* **bold"), "a *italic\\\n* **bold**");
        assert_eq!(shown("a *italic\\\n- `code"), "a *italic\\\n- `code`");
        assert_eq!(
            shown("a *italic\\\n```rs\nlet x = **y"),
            "a *italic\\\n```rs\nlet x = **y"
        );
        assert_eq!(
            shown("a *italic\\\n```rs\nlet x = 1;\n```\nc **d"),
            "a *italic\\\n```rs\nlet x = 1;\n```\nc **d**"
        );
    }

    #[test]
    fn long_texts_finish() {
        let mut s = String::new();
        for k in 0..20_000 {
            s.push_str(&format!("a`{}`` x ", "`".repeat(1 + k % 7)));
        }
        // A matcher that looks back over every earlier run would not finish.
        let out = shown(&s);
        assert!(out.len() >= s.len());
    }

    #[test]
    fn marks_that_nothing_closes_are_looked_up_once_and_not_each_to_the_end() {
        // Were the rest of the text, or every open mark, gone through for each mark, one of
        // these would take hours.
        let n = 2_000_000;
        for (text, end) in [
            ("$a ".repeat(n), "$a"),
            ("$ ".repeat(n) + "x$", "x"),
            ("*a ".repeat(n) + &"]".repeat(n), "**"),
            (
                "*a [".to_string() + &"_a ".repeat(n) + &"b* ".repeat(n),
                "_*",
            ),
            ("~ ".repeat(n) + &" ".repeat(n), "~"),
        ] {
            let out = visible(&text);
            assert!(out.trim_end().ends_with(end), "{end:?}");
        }
    }

    #[test]
    fn tex_lifo_closes_interleaved_envs_left_and_braces() {
        assert_eq!(
            shown("$$\\begin{aligned} \\left( \\frac{a}{b"),
            "$$\\begin{aligned} \\left( \\frac{a}{b}\\right.\\end{aligned}$$"
        );
        // `\left\{`, `\left\|`, `\left\langle` consume their delimiter and push only `Left`.
        assert_eq!(
            shown("$$\\left\\{ x \\mid x > 0"),
            "$$\\left\\{ x \\mid x > 0\\right.$$"
        );
        assert_eq!(shown("$$\\left\\| x"), "$$\\left\\| x\\right.$$");
        assert_eq!(
            shown("$$\\left\\langle x, y"),
            "$$\\left\\langle x, y\\right.$$"
        );
        assert_eq!(
            shown("$$\\left\\{ \\frac{a}{b"),
            "$$\\left\\{ \\frac{a}{b}\\right.$$"
        );
        // Escaped `\{`, `\}` and `\\` do not alter brace/env nesting.
        assert_eq!(
            shown("$$\\begin{pmatrix} \\{ 1 & 2 \\\\ 3 & 4"),
            "$$\\begin{pmatrix} \\{ 1 & 2 \\\\ 3 & 4\\end{pmatrix}$$"
        );
        // Starred environments are valid names (`1..=24` ASCII alpha/`*`).
        assert_eq!(
            shown("$$\\begin{align*} a &= b"),
            "$$\\begin{align*} a &= b\\end{align*}$$"
        );
        // Unmatched `\right`, mismatched `\end`, and stray `}` saturate cleanly.
        assert_eq!(
            shown("$$\\begin{aligned} x \\right)"),
            "$$\\begin{aligned} x \\right)\\end{aligned}$$"
        );
        assert_eq!(
            shown("$$\\begin{aligned} x \\end{pmatrix}"),
            "$$\\begin{aligned} x \\end{pmatrix}\\end{aligned}$$"
        );
        assert_eq!(
            shown("$$\\begin{aligned} x }"),
            "$$\\begin{aligned} x }\\end{aligned}$$"
        );
        // `\end{name}` and `\right` close what was opened last, as they do when it is drawn: one
        // that comes inside another construct leaves that open.
        for (tex, close) in [
            (
                "\\begin{aligned} \\left( x \\end{aligned}",
                "\\right.\\end{aligned}",
            ),
            (
                "\\begin{aligned} \\left( { x \\right)",
                "}\\right.\\end{aligned}",
            ),
            ("\\left( { x \\right) + 1", "}\\right."),
            ("\\begin{aligned} { x \\end{aligned}", "}\\end{aligned}"),
            ("{ \\sqrt{ \\left( x } + 1", "}"),
            ("\\sqrt{\\left{}", "\\right.}"),
            ("\\left{ a, b", "}\\right."),
            ("{ \\begin{aligned} x } \\left( y", "\\right."),
        ] {
            let out = shown(&format!("$${tex}"));
            assert_eq!(out, format!("$${tex}{close}$$"));
            assert!(is_formula(&out), "{out}");
        }
        // Invalid or >24-byte environment names are not pushed as `Env`.
        assert_eq!(shown("$$\\begin{} x"), "$$\\begin{} x$$");
        assert_eq!(shown("$$\\begin{123} x"), "$$\\begin{123} x$$");
        assert_eq!(
            shown("$$\\begin{aaaaaaaaaaaaaaaaaaaaaaaaa} x"),
            "$$\\begin{aaaaaaaaaaaaaaaaaaaaaaaaa} x$$"
        );
    }

    #[test]
    fn tex_trims_incomplete_streaming_tails_on_utf8_boundaries() {
        assert_eq!(shown("$$x + \\begin{"), "$$x +$$");
        assert_eq!(shown("$$x + \\begin{pma"), "$$x +$$");
        assert_eq!(shown("$$x + \\begin"), "$$x +$$");
        assert_eq!(
            shown("$$\\begin{pmatrix} 1 \\end{pma"),
            "$$\\begin{pmatrix} 1\\end{pmatrix}$$"
        );
        assert_eq!(
            shown("$$\\begin{pmatrix} 1 \\end{"),
            "$$\\begin{pmatrix} 1\\end{pmatrix}$$"
        );
        assert_eq!(
            shown("$$\\begin{pmatrix} 1 \\end"),
            "$$\\begin{pmatrix} 1\\end{pmatrix}$$"
        );
        assert_eq!(shown("$$x + \\left"), "$$x +$$");
        assert_eq!(shown("$$x + \\left\\"), "$$x +$$");
        assert_eq!(shown("$$x + \\left\\lang"), "$$x +$$");
        assert_eq!(shown("$$\\left( x \\right"), "$$\\left( x\\right.$$");
        assert_eq!(shown("$$\\left( x \\right\\"), "$$\\left( x\\right.$$");
        assert_eq!(shown("$$\\left( x \\right\\rang"), "$$\\left( x\\right.$$");
        assert_eq!(shown("$$\\text{αβγ}\\begin{pma"), "$$\\text{αβγ}$$");
        assert_eq!(
            shown("$$\\text{αβγ}\\begin{pmatrix} x"),
            "$$\\text{αβγ}\\begin{pmatrix} x\\end{pmatrix}$$"
        );
        // A `\ ` at the end does not escape what is put after it.
        assert_eq!(shown("$$\\left( a \\ "), "$$\\left( a\\right.$$");
        assert_eq!(shown("$$\\left( a \\\n"), "$$\\left( a\\right.$$");
        assert_eq!(shown("$\\left( a\\ "), "$\\left( a\\right.$");
        assert_eq!(
            shown("$$\\begin{pmatrix} a \\ "),
            "$$\\begin{pmatrix} a\\end{pmatrix}$$"
        );
        // Row break `\\` followed by partial `\en` keeps `\\` and trims `\en`.
        assert_eq!(
            shown("$$\\begin{pmatrix} 1 & 2 \\\\\\en"),
            "$$\\begin{pmatrix} 1 & 2 \\\\\\end{pmatrix}$$"
        );
    }

    #[test]
    fn tex_char_boundary_streaming_prefixes_are_valid_and_balanced() {
        let cases = [
            "$$\\begin{pmatrix} 1 & 2 \\\\ 3 & 4 \\end{pmatrix}$$",
            "$$\\begin{aligned} \\left( \\frac{a}{b} \\right) \\end{aligned}$$",
            "$$\\left\\{ x \\mid x > 0 \\right\\}$$",
            "$$\\text{αβγ}\\begin{pmatrix} x \\end{pmatrix}$$",
        ];
        for full in cases {
            let ends = full
                .char_indices()
                .map(|(i, c)| i + c.len_utf8())
                .collect::<Vec<_>>();
            for end in ends {
                let prefix = &full[..end];
                let out = shown(prefix);
                if out.is_empty() {
                    continue;
                }
                assert!(
                    out.starts_with("$$") && out.ends_with("$$") && out.len() >= 4,
                    "prefix {prefix:?} produced unclosed math {out:?}"
                );
                let inner = &out[2..out.len() - 2];
                assert!(
                    !inner.ends_with("\\left")
                        && !inner.ends_with("\\right")
                        && !inner.ends_with("\\left\\")
                        && !inner.ends_with("\\right\\")
                        && !inner.ends_with("\\begin")
                        && !inner.ends_with("\\end"),
                    "prefix {prefix:?} leaked incomplete tail in {out:?}"
                );
                assert!(
                    crate::math::parse(inner).is_some(),
                    "repaired formula failed to parse: {out:?}"
                );
            }
        }
    }

    #[test]
    fn tex_repair_caps_depth_and_suffix_bytes() {
        let nested_envs = format!("$${}", "\\begin{aligned}".repeat(700));
        let out_envs = shown(&nested_envs);
        let added_envs = out_envs.len() - nested_envs.len();
        assert!(
            added_envs <= MAX_TEX_REPAIR_SUFFIX_BYTES + 2,
            "added {added_envs} bytes"
        );
        assert_eq!(
            out_envs[nested_envs.len()..]
                .matches("\\end{aligned}")
                .count(),
            MAX_TEX_REPAIR_SUFFIX_BYTES / "\\end{aligned}".len()
        );

        let long_name = "a".repeat(MAX_TEX_ENV_NAME_BYTES);
        let nested_long = format!("$${}", format!("\\begin{{{long_name}}}").repeat(400));
        let (_, long_suffix) = repair_tex(&nested_long[2..]);
        assert!(
            long_suffix.len() <= MAX_TEX_REPAIR_SUFFIX_BYTES,
            "suffix {} exceeded cap {}",
            long_suffix.len(),
            MAX_TEX_REPAIR_SUFFIX_BYTES
        );
        assert!(long_suffix.is_empty() || long_suffix.ends_with('}'));

        let nested_lefts = format!("$${}", "\\left(".repeat(1_700));
        let out_lefts = shown(&nested_lefts);
        let added_lefts = out_lefts.len() - nested_lefts.len();
        assert!(
            added_lefts <= MAX_TEX_REPAIR_SUFFIX_BYTES + 2,
            "added {added_lefts} bytes"
        );
        assert_eq!(
            out_lefts[nested_lefts.len()..].matches("\\right.").count(),
            MAX_TEX_REPAIR_SUFFIX_BYTES / "\\right.".len()
        );
    }

    #[test]
    fn a_formula_with_many_groups_open_is_drawn_while_it_streams() {
        for open in ["{", "\\cfrac{1}{1+", "\\sqrt{"] {
            for n in [14, 15, 40] {
                let out = shown(&format!("$${}x", open.repeat(n)));
                assert!(out.ends_with(&("x".to_owned() + &"}".repeat(n) + "$$")));
                assert!(is_formula(&out), "{out}");
            }
        }
    }

    #[test]
    fn what_closes_past_the_tracked_depth_closes_nothing_that_is_tracked() {
        for (open, close, end) in [
            ("{", "}", "}"),
            ("\\left(", "\\right)", "\\right."),
            ("\\begin{array}", "\\end{array}", "\\end{array}"),
        ] {
            let tex = open.repeat(MAX_TEX_ENV_DEPTH + 3) + "x" + &close.repeat(5);
            let (keep, suffix) = repair_tex(&tex);
            assert_eq!(keep, tex.len());
            let fits = MAX_TEX_REPAIR_SUFFIX_BYTES / end.len();
            assert_eq!(suffix, end.repeat(fits.min(MAX_TEX_ENV_DEPTH - 2)), "{tex}");
        }
    }
}
