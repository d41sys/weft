//! [`RotatingWord`]: one word of a sentence that takes turns.

use weft::motion::{Motion, Transition};
use weft::{Align, Cursor, Cx, El, Key, ListKind, Role, el};

use super::face::{Face, Ink, face_options, letters, words};
use crate::look::{eased_width, held, hover, quick};

/// Seconds a word takes to roll out.
const LEAVE: f32 = 0.3;

/// The longest the last letter of a word waits after the first, seconds.
const SPREAD: f32 = 0.18;

/// The words a [`RotatingWord`] says besides its own.
#[derive(Clone, Debug)]
pub struct RotatingWordLabels {
    /// What a press on the turning word does ("Pause the words").
    pub pause: String,
    /// What a press does when it is stopped ("Play the words").
    pub resume: String,
}

/// Where a [`RotatingWord`] has got to. Keep one in the state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RotatingWordModel {
    index: usize,
    stopped: bool,
}

impl RotatingWordModel {
    /// On the first word, turning.
    pub fn new() -> RotatingWordModel {
        RotatingWordModel::default()
    }

    /// Which word shows.
    pub fn index(&self) -> usize {
        self.index
    }

    /// Whether a press stopped it.
    pub fn is_stopped(&self) -> bool {
        self.stopped
    }

    /// Goes to the next of `count` words.
    pub fn advance(&mut self, count: usize) {
        self.index = (self.index.wrapping_add(1)) % count.max(1);
    }

    /// Stops it, or lets it turn again.
    pub fn toggle(&mut self) {
        self.stopped = !self.stopped;
    }
}

/// A sentence with one word that takes turns ("Made to be fast / calm / small"): the word rolls
/// up out of its line as the letters of the next rise into it one after another, and the
/// sentence closes up round its width. A press (or Space and Enter) stops it, faded, until the
/// next press; the pointer over it does not. Assistive tools read one sentence with every word
/// in it. Under reduced motion it does not turn by itself.
pub struct RotatingWord<S> {
    key: Key,
    words: Vec<String>,
    labels: RotatingWordLabels,
    before: String,
    after: String,
    every: f32,
    face: Face,
    model: RotatingWordModel,
    get: Option<fn(&mut S) -> &mut RotatingWordModel>,
}

impl<S: 'static> RotatingWord<S> {
    /// Takes turns through `words`.
    pub fn new(
        key: impl Into<Key>,
        words: impl IntoIterator<Item = impl Into<String>>,
        labels: RotatingWordLabels,
    ) -> RotatingWord<S> {
        RotatingWord {
            key: key.into(),
            words: words.into_iter().map(Into::into).collect(),
            labels,
            before: String::new(),
            after: String::new(),
            every: 2.0,
            face: Face::default(),
            model: RotatingWordModel::default(),
            get: None,
        }
    }

    face_options!();

    /// What the sentence says before the word.
    pub fn before(mut self, words: impl Into<String>) -> Self {
        self.before = words.into();
        self
    }

    /// What it says after.
    pub fn after(mut self, words: impl Into<String>) -> Self {
        self.after = words.into();
        self
    }

    /// Seconds a word stays (default 2).
    pub fn every(mut self, seconds: f32) -> Self {
        if seconds.is_finite() {
            self.every = seconds.clamp(0.5, 60.0);
        }
        self
    }

    /// The model that says which word shows.
    pub fn bind(
        mut self,
        model: &RotatingWordModel,
        get: fn(&mut S) -> &mut RotatingWordModel,
    ) -> Self {
        self.model = *model;
        self.get = Some(get);
        self
    }

    /// Builds the sentence.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let ink = self.face.ink(cx, t.text.xl.size);
        let count = self.words.len();
        let index = self.model.index % count.max(1);
        let word = self.words.get(index).cloned().unwrap_or_default();
        let all = cx.list(&self.words, ListKind::And);
        let sentence = [self.before.trim(), all.as_str(), self.after.trim()]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        let mut plain = ink;
        if self.face.color.is_none() {
            plain.color = t.colors.text_body;
        }
        let mut lit = ink;
        lit.color = self.face.color.unwrap_or(t.colors.accent);
        let mut slot = eased_width(
            el().key(format!("{}:word", self.key))
                .h(ink.line())
                .align(Align::Start)
                .radius(t.radii.small)
                .clip(),
        )
        .opacity(if self.model.stopped { 0.5 } else { 1.0 })
        .animate(quick(t))
        .child(rolled(&lit, &word, format!("{}:w:{index}", self.key)));
        if let Some(get) = self.get {
            let name = if self.model.stopped {
                self.labels.resume.clone()
            } else {
                self.labels.pause.clone()
            };
            slot = slot
                .role(Role::Button)
                .label(name)
                .focusable()
                .focus_ring(t.colors.focus_ring)
                .hover_fill(hover(t))
                .pressed_fill(held(t))
                .cursor(Cursor::Pointer)
                .on_press(move |s| get(s).toggle());
        }
        let mut row = words(&sentence)
            .key(self.key)
            .gap(ink.space())
            .align(Align::Center)
            .role(Role::Group)
            .label(sentence);
        for w in self.before.split_whitespace() {
            row = row.child(plain.glyphs(w.to_string()).h(ink.line()));
        }
        row = row.child(slot);
        for w in self.after.split_whitespace() {
            row = row.child(plain.glyphs(w.to_string()).h(ink.line()));
        }
        match self.get {
            Some(get) if count > 1 && !self.model.stopped && !cx.reduced_motion() => {
                row.on_visible_interval_with(self.every, move |s, _| get(s).advance(count))
            }
            _ => row,
        }
    }
}

/// `word`, keyed `key`: its letters rise from under the line one after another, so the slot has
/// opened to its width by the time the last of them comes, and it leaves in one piece over the
/// line. Letters that may join their neighbours stay in one piece on the way in too.
fn rolled<S>(ink: &Ink, word: &str, key: String) -> El<S> {
    let h = ink.line();
    let rise = |delay: f32| {
        Transition::fade(Motion::spring_bouncy(0.34, 0.12).delay(delay)).offset(0.0, h * 0.9)
    };
    let apart = word
        .chars()
        .all(|c| c.is_ascii() || ('\u{c0}'..'\u{250}').contains(&c));
    let piece = if apart {
        let step = 0.03_f32.min(SPREAD / word.chars().count().saturating_sub(1).max(1) as f32);
        letters(word)
            .shrink(0.0)
            .children(word.chars().enumerate().map(|(i, ch)| {
                ink.letter(ch)
                    .key(format!("{key}:{i}"))
                    .shrink(0.0)
                    .enter(rise(step * i as f32))
            }))
    } else {
        ink.glyphs(word).wrap(false).enter(rise(0.0))
    };
    piece
        .key(key)
        .exit(Transition::fade(Motion::ease_in_out(LEAVE)).offset(0.0, -h * 0.9))
}
