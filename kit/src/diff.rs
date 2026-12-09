//! What a diff is made of: the lines two texts share and the lines they do not, the words that
//! changed inside a line that was changed, the hunks a patch would have, and the rows a view shows
//! once the lines nobody changed are folded away. The drawing is in `diff_view`.

use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::rc::Rc;

use weft_md::highlight::{Lang, State, Token, tokenize};

/// One step of an edit script.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Op {
    Equal,
    Delete,
    Insert,
}

/// The steps that turn `a` into `b`, by the shortest edit script of Myers. When it is longer than
/// `max_d` the middle is taken as all removed and all added: for a very different pair of texts an
/// exact answer is not worth its cost.
fn diff_ops<T: PartialEq>(a: &[T], b: &[T], max_d: usize) -> Vec<Op> {
    let pre = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    let suf = a[pre..]
        .iter()
        .rev()
        .zip(b[pre..].iter().rev())
        .take_while(|(x, y)| x == y)
        .count();
    let (ma, mb) = (&a[pre..a.len() - suf], &b[pre..b.len() - suf]);
    let mut ops = vec![Op::Equal; pre];
    if ma.is_empty() {
        ops.extend(std::iter::repeat_n(Op::Insert, mb.len()));
    } else if mb.is_empty() {
        ops.extend(std::iter::repeat_n(Op::Delete, ma.len()));
    } else if let Some(mid) = myers(ma, mb, max_d) {
        ops.extend(mid);
    } else {
        ops.extend(std::iter::repeat_n(Op::Delete, ma.len()));
        ops.extend(std::iter::repeat_n(Op::Insert, mb.len()));
    }
    ops.extend(std::iter::repeat_n(Op::Equal, suf));
    ops
}

fn myers<T: PartialEq>(a: &[T], b: &[T], max_d: usize) -> Option<Vec<Op>> {
    let (n, m) = (a.len() as isize, b.len() as isize);
    let max = ((n + m) as usize).min(max_d) as isize;
    let off = max + 1;
    let mut v = vec![0isize; (2 * max + 3) as usize];
    // The furthest x on each diagonal before each round, in the window the round can read.
    let mut trace: Vec<Vec<isize>> = Vec::new();
    for d in 0..=max {
        trace.push(v[(off - d - 1) as usize..=(off + d + 1) as usize].to_vec());
        let mut k = -d;
        while k <= d {
            let at = |k: isize| v[(off + k) as usize];
            let mut x = if k == -d || (k != d && at(k - 1) < at(k + 1)) {
                at(k + 1)
            } else {
                at(k - 1) + 1
            };
            let mut y = x - k;
            while x < n && y < m && a[x as usize] == b[y as usize] {
                x += 1;
                y += 1;
            }
            v[(off + k) as usize] = x;
            if x >= n && y >= m {
                return Some(backtrack(&trace, n, m, d));
            }
            k += 2;
        }
    }
    None
}

fn backtrack(trace: &[Vec<isize>], n: isize, m: isize, last: isize) -> Vec<Op> {
    let (mut x, mut y) = (n, m);
    let mut out = Vec::new();
    for d in (1..=last).rev() {
        let v = &trace[d as usize];
        let at = |k: isize| v[(k + d + 1) as usize];
        let k = x - y;
        let prev_k = if k == -d || (k != d && at(k - 1) < at(k + 1)) {
            k + 1
        } else {
            k - 1
        };
        let prev_x = at(prev_k);
        let prev_y = prev_x - prev_k;
        while x > prev_x && y > prev_y {
            out.push(Op::Equal);
            x -= 1;
            y -= 1;
        }
        out.push(if x == prev_x { Op::Insert } else { Op::Delete });
        x = prev_x;
        y = prev_y;
    }
    while x > 0 && y > 0 {
        out.push(Op::Equal);
        x -= 1;
        y -= 1;
    }
    out.reverse();
    out
}

/// The most the lines of two texts may differ for the exact script, and the most the words of two
/// lines may.
const MAX_LINE_EDITS: usize = 1500;
const MAX_WORD_EDITS: usize = 400;
/// Lines longer than this (bytes) are not compared word by word.
const MAX_WORD_LINE: usize = 3000;
/// How much of two lines must be the same for the words that differ to be marked: when little is
/// kept the lines are different lines, and marking nearly all of both says nothing.
const MIN_KEPT: f32 = 0.3;

/// The pieces a line is compared in: a run of letters and digits, a run of blanks, or one other
/// character.
fn pieces(s: &str) -> Vec<Range<usize>> {
    #[derive(PartialEq, Clone, Copy)]
    enum Class {
        Word,
        Blank,
        Mark,
    }
    let class = |c: char| {
        if c.is_alphanumeric() || c == '_' {
            Class::Word
        } else if c.is_whitespace() {
            Class::Blank
        } else {
            Class::Mark
        }
    };
    let mut out: Vec<Range<usize>> = Vec::new();
    let mut last: Option<Class> = None;
    for (i, c) in s.char_indices() {
        let cl = class(c);
        match out.last_mut() {
            Some(r) if last == Some(cl) && cl != Class::Mark => r.end = i + c.len_utf8(),
            _ => out.push(i..i + c.len_utf8()),
        }
        last = Some(cl);
    }
    out
}

/// The byte ranges of `old` and of `new` that differ, word by word; empty when the lines have too
/// little in common (or are too long) for it to mean anything.
fn word_changes(old: &str, new: &str) -> (Vec<Range<usize>>, Vec<Range<usize>>) {
    if old.len() > MAX_WORD_LINE || new.len() > MAX_WORD_LINE {
        return (Vec::new(), Vec::new());
    }
    let (pa, pb) = (pieces(old), pieces(new));
    let sa: Vec<&str> = pa.iter().map(|r| &old[r.clone()]).collect();
    let sb: Vec<&str> = pb.iter().map(|r| &new[r.clone()]).collect();
    let ops = diff_ops(&sa, &sb, MAX_WORD_EDITS);
    let (mut i, mut j) = (0, 0);
    let (mut ra, mut rb): (Vec<Range<usize>>, Vec<Range<usize>>) = (Vec::new(), Vec::new());
    let mut kept = 0usize;
    for op in ops {
        match op {
            Op::Equal => {
                if !sa[i].trim().is_empty() {
                    kept += sa[i].len() + sb[j].len();
                }
                i += 1;
                j += 1;
            }
            Op::Delete => {
                push_range(&mut ra, pa[i].clone());
                i += 1;
            }
            Op::Insert => {
                push_range(&mut rb, pb[j].clone());
                j += 1;
            }
        }
    }
    let total = old.trim().len() + new.trim().len();
    if total == 0 || (kept as f32) / (total as f32) < MIN_KEPT {
        return (Vec::new(), Vec::new());
    }
    (bridge(ra, old), bridge(rb, new))
}

/// Adds a range, joining it to the one before when they touch.
fn push_range(out: &mut Vec<Range<usize>>, r: Range<usize>) {
    match out.last_mut() {
        Some(last) if last.end == r.start => last.end = r.end,
        _ => out.push(r),
    }
}

/// Joins ranges with only blanks between them.
fn bridge(ranges: Vec<Range<usize>>, s: &str) -> Vec<Range<usize>> {
    let mut out: Vec<Range<usize>> = Vec::new();
    for r in ranges {
        match out.last_mut() {
            Some(last) if s[last.end..r.start].trim().is_empty() => last.end = r.end,
            _ => out.push(r),
        }
    }
    out
}

/// A place in the rows of a view: the line of the old text and the line of the new one that are
/// side by side there (a line only one side has is `None` on the other), and whether it is a
/// line somebody changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Aligned {
    /// The line of the old text, from 0.
    pub old: Option<usize>,
    /// The line of the new text, from 0.
    pub new: Option<usize>,
    /// Whether this aligned row represents a change.
    pub changed: bool,
}

/// A run of lines a patch has with the lines of context around them: the numbers are of lines
/// from 1, as `@@ -1,3 +1,4 @@` has them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hunk {
    /// 1-based starting line number in the old text.
    pub old_start: usize,
    /// Number of lines covered in the old text.
    pub old_len: usize,
    /// 1-based starting line number in the new text.
    pub new_start: usize,
    /// Number of lines covered in the new text.
    pub new_len: usize,
}

/// The two texts compared, once: nothing in it changes, and many models share it.
pub(crate) struct DiffData {
    pub(crate) old: Vec<String>,
    pub(crate) new: Vec<String>,
    pub(crate) old_tokens: Vec<Vec<Token>>,
    pub(crate) new_tokens: Vec<Vec<Token>>,
    pub(crate) old_words: Vec<Vec<Range<usize>>>,
    pub(crate) new_words: Vec<Vec<Range<usize>>>,
    pub(crate) unified: Vec<Aligned>,
    pub(crate) split: Vec<Aligned>,
    /// The most characters any line has, tabs as 4.
    pub(crate) max_cols: usize,
    hunks: Vec<Hunk>,
}

/// The lines of a text: the ends of lines are dropped, and a last line end ends a line rather
/// than starting another.
fn lines_of(text: &str) -> Vec<String> {
    text.lines().map(|l| l.replace('\t', "    ")).collect()
}

impl DiffData {
    fn new(old: &str, new: &str) -> DiffData {
        let (old, new) = (lines_of(old), lines_of(new));
        // Lines are compared as numbers: the same line, the same number.
        let mut ids: HashMap<&str, u32> = HashMap::new();
        fn ids_of<'a>(ids: &mut HashMap<&'a str, u32>, lines: &'a [String]) -> Vec<u32> {
            lines
                .iter()
                .map(|l| {
                    let n = ids.len() as u32;
                    *ids.entry(l.as_str()).or_insert(n)
                })
                .collect()
        }
        let (a, b) = (ids_of(&mut ids, &old), ids_of(&mut ids, &new));
        let ops = diff_ops(&a, &b, MAX_LINE_EDITS);

        let mut old_words = vec![Vec::new(); old.len()];
        let mut new_words = vec![Vec::new(); new.len()];
        let (mut unified, mut split) = (Vec::new(), Vec::new());
        // The lines of the change being read, in the order they have in each text.
        let (mut dels, mut inss): (Vec<usize>, Vec<usize>) = (Vec::new(), Vec::new());
        let (mut i, mut j) = (0usize, 0usize);
        let mut blocks: Vec<(Range<usize>, Range<usize>)> = Vec::new();
        let mut open: Option<(usize, usize)> = None;
        let flush = |dels: &mut Vec<usize>,
                     inss: &mut Vec<usize>,
                     unified: &mut Vec<Aligned>,
                     split: &mut Vec<Aligned>,
                     old_words: &mut Vec<Vec<Range<usize>>>,
                     new_words: &mut Vec<Vec<Range<usize>>>| {
            for &d in dels.iter() {
                unified.push(Aligned {
                    old: Some(d),
                    new: None,
                    changed: true,
                });
            }
            for &n in inss.iter() {
                unified.push(Aligned {
                    old: None,
                    new: Some(n),
                    changed: true,
                });
            }
            for r in 0..dels.len().max(inss.len()) {
                let (o, n) = (dels.get(r).copied(), inss.get(r).copied());
                if let (Some(o), Some(n)) = (o, n) {
                    let (wo, wn) = word_changes(&old[o], &new[n]);
                    old_words[o] = wo;
                    new_words[n] = wn;
                }
                split.push(Aligned {
                    old: o,
                    new: n,
                    changed: true,
                });
            }
            dels.clear();
            inss.clear();
        };
        for op in ops {
            match op {
                Op::Equal => {
                    if !dels.is_empty() || !inss.is_empty() {
                        flush(
                            &mut dels,
                            &mut inss,
                            &mut unified,
                            &mut split,
                            &mut old_words,
                            &mut new_words,
                        );
                        if let Some((oi, nj)) = open.take() {
                            blocks.push((oi..i, nj..j));
                        }
                    }
                    let row = Aligned {
                        old: Some(i),
                        new: Some(j),
                        changed: false,
                    };
                    unified.push(row);
                    split.push(row);
                    i += 1;
                    j += 1;
                }
                Op::Delete => {
                    open.get_or_insert((i, j));
                    dels.push(i);
                    i += 1;
                }
                Op::Insert => {
                    open.get_or_insert((i, j));
                    inss.push(j);
                    j += 1;
                }
            }
        }
        if !dels.is_empty() || !inss.is_empty() {
            flush(
                &mut dels,
                &mut inss,
                &mut unified,
                &mut split,
                &mut old_words,
                &mut new_words,
            );
            if let Some((oi, nj)) = open.take() {
                blocks.push((oi..i, nj..j));
            }
        }
        let hunks = hunks_of(&blocks, old.len(), new.len(), 3);
        let max_cols = old
            .iter()
            .chain(&new)
            .map(|l| l.chars().count())
            .max()
            .unwrap_or(0);
        DiffData {
            max_cols,
            old_tokens: vec![Vec::new(); old.len()],
            new_tokens: vec![Vec::new(); new.len()],
            old,
            new,
            old_words,
            new_words,
            unified,
            split,
            hunks,
        }
    }

    /// Colours the lines of both texts as `lang` is read, each text from its first line.
    fn highlight(&mut self, lang: Lang) {
        fn run(lang: Lang, lines: &[String]) -> Vec<Vec<Token>> {
            let mut state = State::default();
            lines
                .iter()
                .map(|l| {
                    let (tokens, next) = tokenize(lang, l, state);
                    state = next;
                    tokens
                })
                .collect()
        }
        self.old_tokens = run(lang, &self.old);
        self.new_tokens = run(lang, &self.new);
    }
}

/// The hunks of a patch: the blocks of changed lines with `context` lines around each, and the
/// blocks with no more than twice that between them as one.
fn hunks_of(
    blocks: &[(Range<usize>, Range<usize>)],
    old_len: usize,
    new_len: usize,
    context: usize,
) -> Vec<Hunk> {
    let mut out = Vec::new();
    let mut k = 0;
    while k < blocks.len() {
        let mut end = k;
        while end + 1 < blocks.len()
            && blocks[end + 1].0.start - blocks[end].0.end <= context.saturating_mul(2)
        {
            end += 1;
        }
        let (first, last) = (&blocks[k], &blocks[end]);
        let before = if k == 0 {
            first.0.start
        } else {
            first.0.start - blocks[k - 1].0.end
        }
        .min(context);
        let after = if end + 1 == blocks.len() {
            old_len - last.0.end
        } else {
            blocks[end + 1].0.start - last.0.end
        }
        .min(context);
        let old_start = first.0.start - before;
        let new_start = first.1.start - before;
        let old_end = (last.0.end + after).min(old_len);
        let new_end = (last.1.end + after).min(new_len);
        let first_line = |start: usize, len: usize| if len == 0 { start } else { start + 1 };
        let (ol, nl) = (old_end - old_start, new_end - new_start);
        out.push(Hunk {
            old_start: first_line(old_start, ol),
            old_len: ol,
            new_start: first_line(new_start, nl),
            new_len: nl,
        });
        k = end + 1;
    }
    out
}

/// How the two texts are set against each other.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DiffMode {
    /// One column: the lines taken out, then the lines put in.
    #[default]
    Unified,
    /// Two columns, the old text on the left and the new on the right, a line against its change.
    Split,
}

/// Which text a comment's line is a line of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    /// Original (before) text.
    Old,
    /// Updated (after) text.
    New,
}

/// A remark on a line of one of the texts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Comment {
    /// What the app calls it by, to take it away again.
    pub id: u64,
    /// Which text side the comment is attached to.
    pub side: Side,
    /// The line, from 0.
    pub line: usize,
    /// Display name of the comment's author.
    pub author: String,
    /// Comment text.
    pub body: String,
}

/// A row of the view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum VRow {
    Line(Aligned),
    /// `count` rows nobody changed, from row `start` of the mode's rows.
    Fold {
        start: usize,
        count: usize,
        /// The header of the run of lines after the fold, `None` at the end of the text.
        hunk: Option<Hunk>,
    },
    /// The header of the run of lines at the top, which no fold comes before.
    Hunk(Hunk),
    /// The comment at this place of the model's list, under the row before it.
    Note(usize),
}

/// The header of the run of shown lines `rows[from..]` up to the next fold: where it starts in
/// each text and how many lines of each it has. `before` is how many lines of each text come
/// before the run.
fn run_hunk(rows: &[VRow], from: usize, before: (usize, usize)) -> Option<Hunk> {
    let (mut old, mut new) = ((None, 0), (None, 0));
    for r in &rows[from..] {
        match r {
            VRow::Line(a) => {
                if let Some(o) = a.old {
                    old.0.get_or_insert(o);
                    old.1 += 1;
                }
                if let Some(n) = a.new {
                    new.0.get_or_insert(n);
                    new.1 += 1;
                }
            }
            VRow::Note(_) => {}
            VRow::Fold { .. } | VRow::Hunk(_) => break,
        }
    }
    if old.1 + new.1 == 0 {
        return None;
    }
    // A side with no line in the run starts after the line before it, as a patch says.
    Some(Hunk {
        old_start: old.0.map_or(before.0, |o| o + 1),
        old_len: old.1,
        new_start: new.0.map_or(before.1, |n| n + 1),
        new_len: new.1,
    })
}

/// Rows of an unchanged stretch shorter than this are shown rather than folded: the fold would
/// take as much room as they do.
const MIN_FOLD: usize = 3;

/// Two texts compared, with how they are shown: unified or split, how much unchanged text is
/// kept around the changes, which folds are open, and the comments on lines. Keep one in the state
/// and give it to [`Diff`](crate::Diff).
#[derive(Clone)]
pub struct DiffModel {
    pub(crate) data: Rc<DiffData>,
    mode: DiffMode,
    context: usize,
    expanded: [HashSet<usize>; 2],
    /// The fold opened last, whose lines unfold from its place as they are shown.
    opened: Option<usize>,
    /// The rows that fold's lines are, while they are the last thing that changed.
    pub(crate) unfolded: Option<std::ops::Range<usize>>,
    comments: Vec<Comment>,
    pub(crate) rows: Rc<Vec<VRow>>,
    revision: u64,
}

impl std::fmt::Debug for DiffModel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DiffModel")
            .field("mode", &self.mode)
            .field("rows", &self.rows.len())
            .finish_non_exhaustive()
    }
}

impl DiffModel {
    /// The difference between two texts, shown in one column.
    pub fn new(old: &str, new: &str) -> DiffModel {
        let mut m = DiffModel {
            data: Rc::new(DiffData::new(old, new)),
            mode: DiffMode::Unified,
            context: 3,
            expanded: [HashSet::new(), HashSet::new()],
            opened: None,
            unfolded: None,
            comments: Vec::new(),
            rows: Rc::new(Vec::new()),
            revision: 0,
        };
        m.layout();
        m
    }

    /// Colours the code as the language is read: a name a fenced block of Markdown would give
    /// (`rust`, `rs`, `py`, `json`, ...) or the extension of a file. An unknown name leaves the
    /// text plain.
    pub fn language(mut self, name: &str) -> DiffModel {
        if let Some(lang) = Lang::from_name(name)
            && let Some(data) = Rc::get_mut(&mut self.data)
        {
            data.highlight(lang);
        }
        self
    }

    /// Current display layout mode (unified or split).
    pub fn mode(&self) -> DiffMode {
        self.mode
    }

    /// Switches between unified and split display modes.
    pub fn set_mode(&mut self, mode: DiffMode) {
        if self.mode != mode {
            self.mode = mode;
            self.layout();
        }
    }

    /// How many unchanged rows are kept around a change when the rest is folded (3 to begin
    /// with).
    pub fn set_context(&mut self, rows: usize) {
        if self.context != rows {
            self.context = rows;
            self.layout();
        }
    }

    /// Number of unchanged context rows kept around each change.
    pub fn context(&self) -> usize {
        self.context
    }

    /// The hunks a patch of the difference would have, with 3 lines of context.
    pub fn hunks(&self) -> &[Hunk] {
        &self.data.hunks
    }

    /// How many lines were added and how many taken out.
    pub fn counts(&self) -> (usize, usize) {
        let d = &self.data;
        let added = d.unified.iter().filter(|r| r.old.is_none()).count();
        let removed = d.unified.iter().filter(|r| r.new.is_none()).count();
        (added, removed)
    }

    /// Returns `true` when the old and new texts have no differences.
    pub fn is_empty(&self) -> bool {
        self.data.unified.iter().all(|r| !r.changed)
    }

    /// The words of a line that were changed, as byte ranges of the line: only for a line that
    /// was changed into another line (a line taken out with nothing to set against it has none).
    pub fn word_changes(&self, side: Side, line: usize) -> &[Range<usize>] {
        let words = match side {
            Side::Old => &self.data.old_words,
            Side::New => &self.data.new_words,
        };
        words.get(line).map_or(&[], Vec::as_slice)
    }

    /// A line of one of the texts.
    pub fn line(&self, side: Side, line: usize) -> Option<&str> {
        let lines = match side {
            Side::Old => &self.data.old,
            Side::New => &self.data.new,
        };
        lines.get(line).map(String::as_str)
    }

    /// The rows each mode has, folds apart: every line, and which of them changed.
    pub fn aligned(&self, mode: DiffMode) -> &[Aligned] {
        match mode {
            DiffMode::Unified => &self.data.unified,
            DiffMode::Split => &self.data.split,
        }
    }

    /// All comments attached to this diff.
    pub fn comments(&self) -> &[Comment] {
        &self.comments
    }

    /// Puts a comment under its line (a line the text does not have is refused).
    pub fn add_comment(&mut self, c: Comment) -> bool {
        if self.line(c.side, c.line).is_none() {
            return false;
        }
        self.comments.push(c);
        self.layout();
        true
    }

    /// Removes the comment with `id`, returning `true` if one was removed.
    pub fn remove_comment(&mut self, id: u64) -> bool {
        let before = self.comments.len();
        self.comments.retain(|c| c.id != id);
        let gone = self.comments.len() != before;
        if gone {
            self.layout();
        }
        gone
    }

    /// Opens the fold that starts at row `start` of the rows of the mode.
    pub fn expand(&mut self, start: usize) {
        if self.expanded[self.mode as usize].insert(start) {
            self.opened = Some(start);
            self.layout();
        }
    }

    /// Folds everything that can be folded again.
    pub fn collapse_all(&mut self) {
        let any = self.expanded.iter().any(|s| !s.is_empty());
        if any {
            self.expanded.iter_mut().for_each(HashSet::clear);
            self.layout();
        }
    }

    /// Changes whenever what the view shows does.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    fn layout(&mut self) {
        self.revision += 1;
        // Only the change that opened a fold unfolds its lines; anything after it does not.
        let opened = self.opened.take();
        self.unfolded = None;
        let src = match self.mode {
            DiffMode::Unified => &self.data.unified,
            DiffMode::Split => &self.data.split,
        };
        let comments_at = |side: Side, line: usize| -> Vec<usize> {
            self.comments
                .iter()
                .enumerate()
                .filter(|(_, c)| c.side == side && c.line == line)
                .map(|(i, _)| i)
                .collect()
        };
        // The rows that are kept: those somebody changed, those with a comment, and the rows
        // near either.
        let mut keep = vec![false; src.len()];
        let mut by_line: HashMap<(bool, usize), usize> = HashMap::new();
        for (r, row) in src.iter().enumerate() {
            if let Some(o) = row.old {
                by_line.insert((false, o), r);
            }
            if let Some(n) = row.new {
                by_line.insert((true, n), r);
            }
            if row.changed {
                keep[r] = true;
            }
        }
        for c in &self.comments {
            if let Some(&r) = by_line.get(&(c.side == Side::New, c.line)) {
                keep[r] = true;
            }
        }
        let mut shown = vec![false; src.len()];
        for (r, &kept) in keep.iter().enumerate() {
            if kept {
                let from = r.saturating_sub(self.context);
                let to = r
                    .saturating_add(self.context)
                    .saturating_add(1)
                    .min(src.len());
                shown[from..to].fill(true);
            }
        }
        let open = &self.expanded[self.mode as usize];
        let mut rows = Vec::new();
        // The folds, each with how many lines of each text come before the run after it.
        let mut folds = Vec::new();
        let mut seen = (0, 0);
        let mut count_lines = |rows: &[Aligned]| {
            for a in rows {
                seen.0 += usize::from(a.old.is_some());
                seen.1 += usize::from(a.new.is_some());
            }
            seen
        };
        let mut r = 0;
        while r < src.len() {
            if shown[r] {
                rows.push(VRow::Line(src[r]));
                count_lines(&src[r..=r]);
                let row = src[r];
                let mut notes = Vec::new();
                if let Some(o) = row.old {
                    notes.extend(comments_at(Side::Old, o));
                }
                if let Some(n) = row.new {
                    notes.extend(comments_at(Side::New, n));
                }
                rows.extend(notes.into_iter().map(VRow::Note));
                r += 1;
                continue;
            }
            let start = r;
            while r < src.len() && !shown[r] {
                r += 1;
            }
            let count = r - start;
            let before = count_lines(&src[start..r]);
            if count < MIN_FOLD || open.contains(&start) {
                if opened == Some(start) {
                    self.unfolded = Some(rows.len()..rows.len() + count);
                }
                rows.extend(src[start..r].iter().copied().map(VRow::Line));
            } else {
                folds.push((rows.len(), before));
                rows.push(VRow::Fold {
                    start,
                    count,
                    hunk: None,
                });
            }
        }
        // Each run of shown lines is headed by where it is in the two texts: on the fold before
        // it, or on a row of its own at the top.
        for (i, before) in folds {
            let next = run_hunk(&rows, i + 1, before);
            if let VRow::Fold { hunk, .. } = &mut rows[i] {
                *hunk = next;
            }
        }
        if let Some(VRow::Line(_)) = rows.first()
            && let Some(h) = run_hunk(&rows, 0, (0, 0))
        {
            rows.insert(0, VRow::Hunk(h));
            if let Some(u) = &mut self.unfolded {
                *u = u.start + 1..u.end + 1;
            }
        }
        self.rows = Rc::new(rows);
    }
}

#[cfg(test)]
#[allow(clippy::single_range_in_vec_init)]
mod tests {
    use super::*;

    fn text(lines: &[&str]) -> String {
        lines.iter().map(|l| format!("{l}\n")).collect()
    }

    #[test]
    fn the_script_is_the_shortest_and_keeps_the_order_of_the_lines() {
        let a = ["a", "b", "c", "a", "b", "b", "a"];
        let b = ["c", "b", "a", "b", "a", "c"];
        let ops = diff_ops(&a, &b, 100);
        let kept = ops.iter().filter(|o| **o == Op::Equal).count();
        assert_eq!(kept, 4, "the longest common run of Myers' own example");
        let (mut x, mut y) = (0, 0);
        for op in ops {
            match op {
                Op::Equal => {
                    assert_eq!(a[x], b[y]);
                    x += 1;
                    y += 1;
                }
                Op::Delete => x += 1,
                Op::Insert => y += 1,
            }
        }
        assert_eq!((x, y), (a.len(), b.len()));
    }

    #[test]
    fn texts_that_are_far_apart_are_taken_as_wholly_changed() {
        let a: Vec<u32> = (0..50).collect();
        let b: Vec<u32> = (100..150).collect();
        let ops = diff_ops(&a, &b, 10);
        assert_eq!(ops.iter().filter(|o| **o == Op::Delete).count(), 50);
        assert_eq!(ops.iter().filter(|o| **o == Op::Insert).count(), 50);
    }

    #[test]
    fn a_changed_line_marks_the_words_that_changed_and_only_those() {
        let (old, new) = word_changes("let total = price * 3;", "let total = price * count;");
        assert_eq!(old, [20..21]);
        assert_eq!(new, [20..25]);
        let (old, new) = word_changes("foo bar baz", "foo qux baz");
        assert_eq!(
            (
                "foo bar baz"[old[0].clone()].to_string(),
                "foo qux baz"[new[0].clone()].to_string()
            ),
            ("bar".to_string(), "qux".to_string())
        );
        // Two changed words with a blank between are one change.
        let (old, _) = word_changes("fn call(x, one two, y)", "fn call(x, uno dos, y)");
        assert_eq!(old.len(), 1);
        assert_eq!(&"fn call(x, one two, y)"[old[0].clone()], "one two");
    }

    #[test]
    fn lines_with_nothing_in_common_are_not_marked_word_by_word() {
        let (old, new) = word_changes("alpha beta gamma", "one two three four");
        assert!(old.is_empty() && new.is_empty());
    }

    #[test]
    fn words_in_other_scripts_are_compared_by_character_boundaries() {
        let (old, new) = word_changes("naïve café ok", "naïve thé ok");
        assert_eq!(&"naïve café ok"[old[0].clone()], "café");
        assert_eq!(&"naïve thé ok"[new[0].clone()], "thé");
    }

    #[test]
    fn hunks_have_the_context_and_nearby_changes_share_one() {
        let old: Vec<String> = (1..=30).map(|n| format!("line {n}")).collect();
        let mut new = old.clone();
        new[4] = "changed".into(); // line 5
        new[8] = "changed too".into(); // line 9: 3 lines from line 5, one hunk
        new.insert(25, "added".into()); // after line 25
        let old: Vec<&str> = old.iter().map(String::as_str).collect();
        let new: Vec<&str> = new.iter().map(String::as_str).collect();
        let m = DiffModel::new(&text(&old), &text(&new));
        assert_eq!(
            m.hunks(),
            [
                Hunk {
                    old_start: 2,
                    old_len: 11,
                    new_start: 2,
                    new_len: 11
                },
                Hunk {
                    old_start: 23,
                    old_len: 6,
                    new_start: 23,
                    new_len: 7
                },
            ]
        );
        assert_eq!(m.counts(), (3, 2));
    }

    #[test]
    fn a_change_at_the_start_or_the_end_has_no_context_past_the_edge() {
        let m = DiffModel::new("a\nb\nc\n", "x\nb\nc\ny\n");
        assert_eq!(
            m.hunks(),
            [Hunk {
                old_start: 1,
                old_len: 3,
                new_start: 1,
                new_len: 4
            }]
        );
        let m = DiffModel::new("", "one\n");
        assert_eq!(
            m.hunks(),
            [Hunk {
                old_start: 0,
                old_len: 0,
                new_start: 1,
                new_len: 1
            }]
        );
    }

    #[test]
    fn the_same_text_is_no_difference() {
        let m = DiffModel::new("a\nb\n", "a\nb\n");
        assert!(m.is_empty());
        assert!(m.hunks().is_empty());
        assert_eq!(m.counts(), (0, 0));
    }

    #[test]
    fn line_ends_are_not_part_of_a_line() {
        let m = DiffModel::new("a\r\nb\r\n", "a\nb");
        assert!(
            m.is_empty(),
            "windows and unix line ends, and a last line end or none"
        );
    }

    #[test]
    fn a_change_puts_the_lines_taken_out_first_and_split_sets_them_against_each_other() {
        let m = DiffModel::new("a\nb\nc\nd\n", "a\nB\nC\nD\nd2\n");
        let uni: Vec<(Option<usize>, Option<usize>)> = m
            .aligned(DiffMode::Unified)
            .iter()
            .map(|r| (r.old, r.new))
            .collect();
        assert_eq!(
            uni,
            [
                (Some(0), Some(0)),
                (Some(1), None),
                (Some(2), None),
                (Some(3), None),
                (None, Some(1)),
                (None, Some(2)),
                (None, Some(3)),
                (None, Some(4)),
            ]
        );
        let split: Vec<(Option<usize>, Option<usize>)> = m
            .aligned(DiffMode::Split)
            .iter()
            .map(|r| (r.old, r.new))
            .collect();
        assert_eq!(
            split,
            [
                (Some(0), Some(0)),
                (Some(1), Some(1)),
                (Some(2), Some(2)),
                (Some(3), Some(3)),
                (None, Some(4)),
            ]
        );
    }

    #[test]
    fn unchanged_stretches_fold_but_the_context_and_commented_lines_stay() {
        let old: Vec<String> = (0..40).map(|n| format!("line {n}")).collect();
        let mut new = old.clone();
        new[20] = "changed".into();
        let (o, n): (Vec<&str>, Vec<&str>) = (
            old.iter().map(String::as_str).collect(),
            new.iter().map(String::as_str).collect(),
        );
        let mut m = DiffModel::new(&text(&o), &text(&n));
        // Rows 0..17 fold, 17..24 show the change with 3 around it, the rest folds.
        let shape = |m: &DiffModel| -> Vec<String> {
            m.rows
                .iter()
                .map(|r| match r {
                    VRow::Line(a) => format!("L{}", a.old.or(a.new).unwrap()),
                    VRow::Fold { start, count, .. } => format!("F{start}+{count}"),
                    VRow::Hunk(_) => "H".to_string(),
                    VRow::Note(i) => format!("N{i}"),
                })
                .collect()
        };
        let s = shape(&m);
        assert_eq!(s.first().unwrap(), "F0+17");
        assert_eq!(s.last().unwrap(), "F25+16");
        assert_eq!(
            s.len(),
            1 + 3 + 2 + 3 + 1,
            "fold, 3 before, 2 changed rows, 3 after, fold"
        );
        // A comment on a far line keeps it and its neighbours visible.
        assert!(m.add_comment(Comment {
            id: 1,
            side: Side::New,
            line: 5,
            author: "a".into(),
            body: "b".into()
        }));
        let s = shape(&m);
        assert!(s.contains(&"L5".to_string()) && s.contains(&"N0".to_string()));
        assert!(s.contains(&"L2".to_string()) && s.contains(&"L8".to_string()));
        assert!(!m.add_comment(Comment {
            id: 2,
            side: Side::New,
            line: 400,
            author: "a".into(),
            body: "b".into()
        }));
        // A fold opens when asked.
        let fold = m.rows.iter().find_map(|r| match r {
            VRow::Fold { start, .. } => Some(*start),
            _ => None,
        });
        m.expand(fold.unwrap());
        assert!(
            m.rows
                .iter()
                .filter(|r| matches!(r, VRow::Fold { .. }))
                .count()
                < 2
        );
        m.remove_comment(1);
        m.collapse_all();
        assert_eq!(shape(&m).first().unwrap(), "F0+17");
    }

    #[test]
    fn a_fold_heads_the_run_after_it_and_the_lines_it_opens_unfold_from_its_place() {
        let old: Vec<String> = (0..40).map(|n| format!("line {n}")).collect();
        let mut new = old.clone();
        new[20] = "changed".into();
        let (o, n): (Vec<&str>, Vec<&str>) = (
            old.iter().map(String::as_str).collect(),
            new.iter().map(String::as_str).collect(),
        );
        let mut m = DiffModel::new(&text(&o), &text(&n));
        // Lines 18 to 24 of each text (from 1) are shown after the first fold: `@@ -18,7 +18,7 @@`.
        let VRow::Fold { start, hunk, .. } = m.rows[0] else {
            panic!("the text starts folded");
        };
        assert_eq!(
            hunk,
            Some(Hunk {
                old_start: 18,
                old_len: 7,
                new_start: 18,
                new_len: 7
            })
        );
        assert!(matches!(m.rows.last(), Some(VRow::Fold { hunk: None, .. })));
        assert_eq!(m.unfolded, None);
        m.expand(start);
        // The 17 lines the fold had are the rows after the header of the top run.
        assert!(matches!(m.rows[0], VRow::Hunk(_)));
        assert_eq!(m.unfolded, Some(1..18));
        // Anything else that changes the rows does not unfold them again.
        m.set_context(2);
        assert_eq!(m.unfolded, None);
    }

    #[test]
    fn a_stretch_too_short_to_be_worth_a_fold_is_shown() {
        let m = DiffModel::new(
            "a\nb\nc\nd\ne\nf\ng\nh\ni\nj\n",
            "A\nb\nc\nd\ne\nf\ng\nh\ni\nJ\n",
        );
        assert!(
            matches!(m.rows[0], VRow::Hunk(_)),
            "the run at the top is headed"
        );
        assert!(
            m.rows[1..].iter().all(|r| matches!(r, VRow::Line(_))),
            "2 rows between the two hunks"
        );
    }

    #[test]
    fn a_run_with_no_line_of_one_text_starts_after_the_line_before_it() {
        let old: Vec<String> = (0..40).map(|n| format!("line {n}")).collect();
        let mut new = old.clone();
        new.insert(17, "put in".into());
        new.insert(18, "put in too".into());
        let (o, n): (Vec<&str>, Vec<&str>) = (
            old.iter().map(String::as_str).collect(),
            new.iter().map(String::as_str).collect(),
        );
        let mut m = DiffModel::new(&text(&o), &text(&n));
        m.set_context(0);
        let VRow::Fold { hunk, .. } = m.rows[0] else {
            panic!("the text starts folded");
        };
        // Two lines put in after line 17 of the old text: `@@ -17,0 +18,2 @@`, as a patch says.
        assert_eq!(
            hunk,
            Some(Hunk {
                old_start: 17,
                old_len: 0,
                new_start: 18,
                new_len: 2
            })
        );
    }
}
