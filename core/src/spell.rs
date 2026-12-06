//! Spelling: a checker the window installs, the marks it leaves on a field, and how they follow
//! the text.
//!
//! A [`Speller`] answers for plain text: which words are wrong, and what could be meant by one.
//! The window installs the system's (`Runtime::use_system_speller`), which runs on a thread of
//! its own; a runtime with no window takes a [`WordList`] (`use_speller`), so tests need no
//! system and no wall clock.
//!
//! A field with `spellcheck` on (a text area by default; a field of one line is off) is checked
//! once typing has paused for [`PAUSE`] seconds on the runtime's clock, never while a frame is
//! being made: the text is handed over with the revision it had, and a result is used only if
//! the field still has that revision. Until the next result the marks follow the text: an edit
//! before a mark moves it, an edit in it or against it that changes the word takes it away.
//! The word the caret is in is not marked while the field has the focus, so a word is not
//! underlined as wrong before it is finished. A composition is not part of the text, so it is
//! never checked, and no mark is drawn over what it replaces.
//!
//! The assistive tools do not hear of the marks. The tree has one node for each line of a
//! field's text, and accesskit's `is_spelling_error` is a flag of a whole node, so it cannot say
//! which word of a line is wrong; the macOS adapter does not carry it to the system either.
//! Telling a line "misspelled" for one word in it would be wrong, so the tree stays as it is
//! until the adapter can carry marks of a range.

use std::collections::HashSet;
use std::ops::Range;
use std::sync::{Arc, Mutex, mpsc};

use unicode_segmentation::UnicodeSegmentation;
use weft_edit::EditBuffer;
use weft_platform::Waker;

/// Seconds of the runtime's clock a field has to be left alone before it is checked.
pub const PAUSE: f64 = 0.4;

/// Slack so that a pause of exactly `PAUSE` seconds counts, whatever the float sums did.
const EPS: f64 = 1e-6;

/// How many suggestions a [`WordList`] gives.
const SUGGESTIONS: usize = 5;

/// Maximum input word length (in Unicode scalar values) for [`WordList::suggest`].
const MAX_SUGGEST_WORD_LEN: usize = 128;

/// A spelling checker. It is called from a thread other than the one that draws, so it may take
/// its time; it must not touch the window.
pub trait Speller: Send + Sync {
    /// The misspelled words of `text`: byte ranges of it, on character boundaries, in order and
    /// not overlapping. `lang` is a language tag (`"en"`, `"vi"`); empty lets the checker
    /// choose.
    fn check(&self, text: &str, lang: &str) -> Vec<Range<usize>>;

    /// What could be meant by the misspelled `word`, best first.
    fn suggest(&self, word: &str, lang: &str) -> Vec<String>;
}

/// The system's checker (on macOS, `NSSpellChecker`); on a system with none it finds nothing.
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemSpeller;

impl Speller for SystemSpeller {
    fn check(&self, text: &str, lang: &str) -> Vec<Range<usize>> {
        weft_platform::spell_check(text, lang)
    }

    fn suggest(&self, word: &str, lang: &str) -> Vec<String> {
        weft_platform::spell_suggest(word, lang)
    }
}

/// A checker that knows the words it was given, for a runtime with no window: a word is
/// right when it is in the list of the language asked for, whatever its case. A language it
/// has no list for is never wrong, and an empty language asks every list. Words with a digit in
/// them are never wrong.
#[derive(Clone, Debug, Default)]
pub struct WordList {
    lists: Vec<(String, HashSet<String>)>,
}

impl WordList {
    /// Creates an empty word list spell checker.
    pub fn new() -> WordList {
        WordList::default()
    }

    /// Adds `words` to the list of the language `lang` (`"en"`, `"vi"`).
    pub fn language<W: AsRef<str>>(
        mut self,
        lang: &str,
        words: impl IntoIterator<Item = W>,
    ) -> WordList {
        let at = match self.lists.iter().position(|(l, _)| l == lang) {
            Some(at) => at,
            None => {
                self.lists.push((lang.to_string(), HashSet::new()));
                self.lists.len() - 1
            }
        };
        self.lists[at]
            .1
            .extend(words.into_iter().map(|w| w.as_ref().to_lowercase()));
        self
    }

    /// The lists `lang` asks: the one of that language (`"en-US"` is `"en"`), or all when empty.
    fn lists_of<'a>(&'a self, lang: &'a str) -> impl Iterator<Item = &'a HashSet<String>> {
        self.lists
            .iter()
            .filter(move |(l, _)| {
                lang.is_empty()
                    || l == lang
                    || lang
                        .strip_prefix(l.as_str())
                        .is_some_and(|rest| rest.starts_with(['-', '_']))
            })
            .map(|(_, words)| words)
    }
}

/// The words of `text` with their bytes: runs of letters, with the apostrophe and the marks
/// that belong to a word, and no digit in it.
fn words(text: &str) -> impl Iterator<Item = (usize, &str)> {
    text.split_word_bound_indices().filter(|(_, w)| {
        w.chars().next().is_some_and(char::is_alphabetic) && !w.chars().any(|c| c.is_numeric())
    })
}

impl Speller for WordList {
    fn check(&self, text: &str, lang: &str) -> Vec<Range<usize>> {
        if self.lists_of(lang).next().is_none() {
            return Vec::new();
        }
        words(text)
            .filter(|(_, w)| {
                let w = w.to_lowercase();
                !self.lists_of(lang).any(|l| l.contains(&w))
            })
            .map(|(at, w)| at..at + w.len())
            .collect()
    }

    fn suggest(&self, word: &str, lang: &str) -> Vec<String> {
        if word.chars().take(MAX_SUGGEST_WORD_LEN + 1).count() > MAX_SUGGEST_WORD_LEN {
            return Vec::new();
        }
        let lower: Vec<char> = word.to_lowercase().chars().collect();
        if lower.len() > MAX_SUGGEST_WORD_LEN {
            return Vec::new();
        }
        // One change for a short word, more as it gets longer.
        let max_dist = (lower.len() / 3).max(1);
        let min_bytes = lower.len().saturating_sub(max_dist);
        let max_bytes = (lower.len() + max_dist).saturating_mul(4);
        let mut cand = Vec::new();
        let mut found: Vec<(usize, &String)> = self
            .lists_of(lang)
            .flatten()
            .filter_map(|w| {
                if w.len() < min_bytes || w.len() > max_bytes {
                    return None;
                }
                cand.clear();
                cand.extend(w.chars());
                if lower.len().abs_diff(cand.len()) > max_dist {
                    return None;
                }
                let d = distance(&lower, &cand, max_dist)?;
                (d > 0).then_some((d, w))
            })
            .collect();
        found.sort();
        found.dedup();
        let capital = word.chars().next().is_some_and(char::is_uppercase);
        found
            .into_iter()
            .take(SUGGESTIONS)
            .map(|(_, w)| {
                let mut cs = w.chars();
                match cs.next() {
                    Some(c) if capital => c.to_uppercase().chain(cs).collect(),
                    _ => w.clone(),
                }
            })
            .collect()
    }
}

/// How many single-letter changes (add, drop, change, or swap of two neighbours) make `a` into
/// `b`, returning `None` when the optimal string alignment distance exceeds `max_dist`.
///
/// Uses three rolling rows of length `min(a.len(), b.len()) + 1` so memory stays `O(min(m, n))`.
fn distance(a: &[char], b: &[char], max_dist: usize) -> Option<usize> {
    if a.len().abs_diff(b.len()) > max_dist {
        return None;
    }
    let (a, b) = if a.len() < b.len() { (b, a) } else { (a, b) };
    if b.is_empty() {
        return (a.len() <= max_dist).then_some(a.len());
    }
    let w = b.len() + 1;
    let mut prev2 = vec![0usize; w];
    let mut prev: Vec<usize> = (0..w).collect();
    let mut curr = vec![0usize; w];
    for i in 1..=a.len() {
        curr[0] = i;
        let mut row_min = i;
        for j in 1..w {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            let mut best = (prev[j] + 1).min(curr[j - 1] + 1).min(prev[j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                best = best.min(prev2[j - 2] + 1);
            }
            curr[j] = best;
            row_min = row_min.min(best);
        }
        if row_min > max_dist {
            return None;
        }
        std::mem::swap(&mut prev2, &mut prev);
        std::mem::swap(&mut prev, &mut curr);
    }
    let dist = prev[b.len()];
    (dist <= max_dist).then_some(dist)
}

// ---- Marks on a field ----

/// Whether a character belongs to a word: a letter, a digit, an apostrophe, or a mark that
/// combines with the letter before it.
fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '\'' | '\u{2019}' | '\u{300}'..='\u{36F}')
}

/// The bytes of `old` that `new` replaced: what is not shared at the start and the end. As
/// `(start, end in old, end in new)`.
fn changed(old: &str, new: &str) -> (usize, usize, usize) {
    let mut start = old
        .bytes()
        .zip(new.bytes())
        .take_while(|(a, b)| a == b)
        .count();
    while !(old.is_char_boundary(start) && new.is_char_boundary(start)) {
        start -= 1;
    }
    let room = old.len().min(new.len()) - start;
    let mut tail = old
        .bytes()
        .rev()
        .zip(new.bytes().rev())
        .take(room)
        .take_while(|(a, b)| a == b)
        .count();
    while !(old.is_char_boundary(old.len() - tail) && new.is_char_boundary(new.len() - tail)) {
        tail -= 1;
    }
    (start, old.len() - tail, new.len() - tail)
}

/// Moves `marks` (bytes of `old`) to where the same words are in `new`. A mark that the change
/// overlaps goes, and so does one it touches when the word is joined to a letter by it.
fn shift(marks: &mut Vec<Range<usize>>, old: &str, new: &str) {
    if marks.is_empty() {
        return;
    }
    let (start, old_end, new_end) = changed(old, new);
    let delta = new_end as isize - old_end as isize;
    marks.retain_mut(|m| {
        if m.end < start {
            true
        } else if m.start > old_end {
            m.start = m.start.wrapping_add_signed(delta);
            m.end = m.end.wrapping_add_signed(delta);
            true
        } else if m.end == start {
            // Touched after its end: a letter put there makes the word longer.
            !new[start..].chars().next().is_some_and(is_word_char)
        } else if m.start == old_end {
            // Touched before its start.
            let keep = !new[..new_end].chars().next_back().is_some_and(is_word_char);
            if keep {
                m.start = m.start.wrapping_add_signed(delta);
                m.end = m.end.wrapping_add_signed(delta);
            }
            keep
        } else {
            false
        }
    });
}

/// What a field keeps of its spelling.
#[derive(Debug)]
pub(crate) struct SpellState {
    /// The wrong words, as bytes of `seen`.
    marks: Vec<Range<usize>>,
    /// The text the marks are of, and its revision. Revision `NONE` when not kept (the field is
    /// not checked).
    seen: String,
    seen_rev: u64,
    /// When, on the runtime's clock, the text last changed; `None` until the clock is looked at.
    stamp: Option<f64>,
    /// The revision a check was asked for last.
    asked: Option<u64>,
}

const NONE: u64 = u64::MAX;

impl SpellState {
    pub(crate) fn new(text: &str, rev: u64) -> SpellState {
        SpellState {
            marks: Vec::new(),
            seen: text.to_string(),
            seen_rev: rev,
            stamp: None,
            asked: None,
        }
    }

    /// The checker changed: nothing that was found is known, and a check is asked for again.
    pub(crate) fn forget(&mut self) {
        self.marks.clear();
        self.stamp = None;
        self.asked = None;
    }

    /// The field is not checked: nothing is kept.
    fn clear(&mut self) {
        if self.seen_rev != NONE {
            self.wipe();
        }
    }

    /// Zeroizes any retained spellcheck copy of the text and resets state (used for secret fields).
    pub(crate) fn wipe(&mut self) {
        use zeroize::Zeroize;
        let cap = self.seen.capacity();
        self.seen.clear();
        while self.seen.len() < cap {
            self.seen.push('\0');
        }
        self.seen.zeroize();
        self.marks.clear();
        self.seen_rev = NONE;
        self.stamp = None;
        self.asked = None;
    }

    /// The field holds `text` of revision `rev`: the marks follow what changed. `clock` is when,
    /// if the caller knows.
    pub(crate) fn note(&mut self, text: &str, rev: u64, clock: Option<f64>) {
        if self.seen_rev == rev {
            return;
        }
        shift(&mut self.marks, &self.seen, text);
        self.seen.clear();
        self.seen.push_str(text);
        self.seen_rev = rev;
        self.stamp = clock;
    }

    /// A check to ask for: the revision and the text, when typing has paused. `composing` holds
    /// it back, as the text is about to change.
    pub(crate) fn due(&mut self, clock: f64, composing: bool) -> Option<(u64, String)> {
        if composing || self.asked == Some(self.seen_rev) {
            return None;
        }
        if self.seen.is_empty() {
            self.asked = Some(self.seen_rev);
            return None;
        }
        let stamp = *self.stamp.get_or_insert(clock);
        if clock - stamp + EPS < PAUSE {
            return None;
        }
        self.asked = Some(self.seen_rev);
        Some((self.seen_rev, self.seen.clone()))
    }

    /// Seconds until a check is due; `None` when none waits.
    pub(crate) fn delay(&self, clock: f64, composing: bool) -> Option<f32> {
        if composing || self.seen.is_empty() || self.asked == Some(self.seen_rev) {
            return None;
        }
        let stamp = self.stamp.unwrap_or(clock);
        Some((stamp + PAUSE - clock).max(0.0) as f32)
    }

    /// Takes a result for revision `rev`: the words it says are wrong. False when the text has
    /// moved on since, and the result is not for it.
    pub(crate) fn apply(&mut self, rev: u64, found: Vec<Range<usize>>) -> bool {
        if self.seen_rev != rev {
            return false;
        }
        let mut end = 0;
        let marks: Vec<Range<usize>> = found
            .into_iter()
            .filter(|r| {
                let ok = r.start >= end
                    && r.start < r.end
                    && r.end <= self.seen.len()
                    && self.seen.is_char_boundary(r.start)
                    && self.seen.is_char_boundary(r.end);
                if ok {
                    end = r.end;
                }
                ok
            })
            .collect();
        let changed = marks != self.marks;
        self.marks = marks;
        changed
    }

    /// The wrong words of `buf`, as bytes of its text, that are marked now: all of them but the
    /// one the caret is in or at the end of when `focused` (it is being typed).
    pub(crate) fn visible(&self, buf: &EditBuffer, focused: bool) -> Vec<Range<usize>> {
        if self.seen_rev != buf.revision() {
            return Vec::new();
        }
        let sel = buf.selection();
        let caret = (focused && sel.is_empty()).then_some(sel.start);
        self.marks
            .iter()
            .filter(|m| caret.is_none_or(|c| !(m.start < c && c <= m.end)))
            .cloned()
            .collect()
    }

    /// `visible`, as bytes of the text shown: a mark in what a composition replaces is left
    /// out, the others move with it.
    pub(crate) fn shown(&self, buf: &EditBuffer, focused: bool) -> Vec<Range<usize>> {
        let over = buf.preedit_over();
        self.visible(buf, focused)
            .into_iter()
            .filter(|m| {
                over.as_ref()
                    .is_none_or(|o| !(m.start < o.end && o.start < m.end))
            })
            .map(|m| buf.to_display(m.start)..buf.to_display(m.end))
            .collect()
    }

    /// The marked word that `caret` is in or at the end of, whether it is shown or not.
    pub(crate) fn at(&self, buf: &EditBuffer, caret: usize) -> Option<Range<usize>> {
        if self.seen_rev != buf.revision() {
            return None;
        }
        self.marks
            .iter()
            .find(|m| m.start <= caret && caret <= m.end)
            .cloned()
    }

    /// Whether `range` is exactly a marked word.
    pub(crate) fn is_marked(&self, buf: &EditBuffer, range: &Range<usize>) -> bool {
        self.seen_rev == buf.revision() && self.marks.contains(range)
    }
}

impl crate::field::FieldState {
    /// The text may have changed (`clock`: when, if the caller knows): the marks follow it, or
    /// are dropped when the field is not checked (`on`).
    pub(crate) fn spell_note(&mut self, on: bool, clock: Option<f64>) {
        if on {
            self.spell.note(self.buf.text(), self.buf.revision(), clock);
        } else {
            self.spell.clear();
        }
    }
}

// ---- Running checks ----

/// A text to be checked for a field, with the revision it had.
pub(crate) struct Job {
    pub field: u64,
    pub rev: u64,
    pub text: String,
    pub lang: String,
}

/// What a check found.
pub(crate) struct Done {
    pub field: u64,
    pub rev: u64,
    pub found: Vec<Range<usize>>,
}

impl Job {
    pub(crate) fn run(self, speller: &dyn Speller) -> Done {
        Done {
            found: speller.check(&self.text, &self.lang),
            field: self.field,
            rev: self.rev,
        }
    }
}

/// Where checks run.
pub(crate) enum Run {
    /// At once, in the call that found them due: for a runtime with no window.
    Inline,
    /// When `finish_spelling` is called, as the answer of a thread that came back late.
    Deferred(Vec<Job>),
    /// On a thread of its own; the answers wait to be taken in.
    Thread(Worker),
}

pub(crate) struct Worker {
    jobs: mpsc::Sender<Job>,
    done: mpsc::Receiver<Done>,
    /// Wakes the window when an answer is in.
    waker: Arc<Mutex<Option<Waker>>>,
}

impl Worker {
    pub(crate) fn spawn(speller: Arc<dyn Speller>) -> Option<Worker> {
        let (jobs, job_rx) = mpsc::channel::<Job>();
        let (done_tx, done) = mpsc::channel::<Done>();
        let waker: Arc<Mutex<Option<Waker>>> = Arc::default();
        let wake = Arc::clone(&waker);
        std::thread::Builder::new()
            .name("weft-spelling".into())
            .spawn(move || {
                while let Ok(first) = job_rx.recv() {
                    // Of the jobs that piled up, only the newest of a field is worth running.
                    let mut batch: Vec<Job> = Vec::new();
                    for job in std::iter::once(first).chain(job_rx.try_iter()) {
                        match batch.iter_mut().find(|j| j.field == job.field) {
                            Some(old) => *old = job,
                            None => batch.push(job),
                        }
                    }
                    for job in batch {
                        if done_tx.send(job.run(speller.as_ref())).is_err() {
                            return;
                        }
                        let waker = wake.lock().ok().and_then(|w| w.clone());
                        if let Some(w) = waker {
                            w();
                        }
                    }
                }
            })
            .ok()?;
        Some(Worker { jobs, done, waker })
    }

    pub(crate) fn send(&self, job: Job) {
        // A thread that is gone takes no more work; there is nothing to tell.
        drop(self.jobs.send(job));
    }

    pub(crate) fn take(&self) -> Vec<Done> {
        self.done.try_iter().collect()
    }

    pub(crate) fn set_waker(&self, waker: Waker) {
        if let Ok(mut w) = self.waker.lock() {
            *w = Some(waker);
        }
    }
}

/// The checker a runtime has, and how it runs.
pub(crate) struct Service {
    pub speller: Arc<dyn Speller>,
    pub run: Run,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list() -> WordList {
        WordList::new().language("en", ["the", "cat", "sat", "it's", "a"])
    }

    #[test]
    fn a_word_list_marks_what_it_does_not_know() {
        let text = "The cat sat on teh mat, it's 42";
        let found = list().check(text, "en");
        let said: Vec<&str> = found.iter().map(|r| &text[r.clone()]).collect();
        assert_eq!(said, ["on", "teh", "mat"]);
        assert!(list().check(text, "fr").is_empty());
    }

    #[test]
    fn a_word_list_suggests_the_nearest_words() {
        assert_eq!(list().suggest("teh", "en"), ["the"]);
        assert_eq!(list().suggest("Cta", "en"), ["Cat"]);
    }

    #[test]
    fn marks_move_with_edits_before_them_and_go_with_edits_in_them() {
        let mut m = vec![4..7, 12..15];
        shift(&mut m, "abc teh and teh!", "abcd teh and teh!");
        assert_eq!(m, [5..8, 13..16]);
        shift(&mut m, "abcd teh and teh!", "abcd tXeh and teh!");
        assert_eq!(m, vec![14..17]);
    }

    #[test]
    fn a_letter_beside_a_mark_takes_it_but_a_space_does_not() {
        let mut m: Vec<Range<usize>> = Vec::new();
        m.push(0..3);
        shift(&mut m, "teh", "teh ");
        assert_eq!(m, vec![0..3]);
        shift(&mut m, "teh ", "tehs ");
        assert!(m.is_empty());
    }

    /// Reference 2D optimal string alignment DP for parity testing.
    fn reference_osa_2d(a: &[char], b: &[char]) -> usize {
        let w = b.len() + 1;
        let mut d = vec![0usize; (a.len() + 1) * w];
        for (j, cell) in d.iter_mut().enumerate().take(w) {
            *cell = j;
        }
        for i in 1..=a.len() {
            d[i * w] = i;
            for j in 1..w {
                let cost = usize::from(a[i - 1] != b[j - 1]);
                let mut best = (d[(i - 1) * w + j] + 1)
                    .min(d[i * w + j - 1] + 1)
                    .min(d[(i - 1) * w + j - 1] + cost);
                if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                    best = best.min(d[(i - 2) * w + j - 2] + 1);
                }
                d[i * w + j] = best;
            }
        }
        d[a.len() * w + b.len()]
    }

    #[test]
    fn distance_matches_2d_osa_dp_across_transpositions_and_bounds() {
        let pairs = [
            ("", ""),
            ("", "a"),
            ("a", ""),
            ("a", "a"),
            ("a", "b"),
            ("ab", "ba"),
            ("teh", "the"),
            ("cta", "cat"),
            ("ca", "abc"),
            ("abcd", "badc"),
            ("abcde", "abced"),
            ("xba", "xab"),
            ("xba", "yab"),
            ("kitten", "sitting"),
            ("recieve", "receive"),
            ("seperate", "separate"),
            ("chào", "chòa"),
            ("tiếng", "tếngi"),
            ("abcdef", "fedcba"),
            ("short", "muchlongerword"),
        ];
        for (left, right) in pairs {
            let a: Vec<char> = left.chars().collect();
            let b: Vec<char> = right.chars().collect();
            let exact = reference_osa_2d(&a, &b);
            for max_dist in 0..=8 {
                let want = (exact <= max_dist).then_some(exact);
                assert_eq!(
                    distance(&a, &b, max_dist),
                    want,
                    "forward ({left:?}, {right:?}, max={max_dist})"
                );
                assert_eq!(
                    distance(&b, &a, max_dist),
                    want,
                    "reverse ({right:?}, {left:?}, max={max_dist})"
                );
            }
        }
    }

    #[test]
    fn suggest_rejects_huge_word_without_quadratic_work() {
        let huge_dict_word = "z".repeat(50_000);
        let mut wl = WordList::new().language("en", ["the", "cat", "sat", "mat", "apple"]);
        wl = wl.language("en", [huge_dict_word.as_str()]);
        let huge_input = "a".repeat(50_000);

        let start = std::time::Instant::now();
        let got = wl.suggest(&huge_input, "en");
        let elapsed = start.elapsed();
        assert!(got.is_empty());
        assert!(
            elapsed < std::time::Duration::from_millis(5),
            "50k-char suggest took {elapsed:?}"
        );

        // Normal suggestions still work fast even when a huge word is in the dictionary.
        let start = std::time::Instant::now();
        let got = wl.suggest("teh", "en");
        let elapsed = start.elapsed();
        assert_eq!(got, ["the"]);
        assert!(
            elapsed < std::time::Duration::from_millis(5),
            "normal suggest with huge dict word took {elapsed:?}"
        );
    }

    #[test]
    fn distance_rolling_rows_handles_large_strings_in_linear_memory() {
        let a = vec!['a'; 1_000];
        let mut b = a.clone();
        b[100] = 'b';
        b[900] = 'c';
        assert_eq!(distance(&a, &b, 2), Some(2));
        assert_eq!(distance(&a, &b, 1), None);
        b[500] = 'd';
        assert_eq!(distance(&a, &b, 2), None);
        assert_eq!(distance(&a, &b, 3), Some(3));
    }
}
