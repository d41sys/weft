//! [`RotatingWord`]: one word of a sentence that takes turns.

use weft::{Align, Cursor, Cx, El, Key, ListKind, Role, el};

use super::face::{Face, face_options, words};
use crate::look::{Travel, eased_width, held, hover, switch_in};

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
    held: bool,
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

/// A sentence with one word that takes turns ("Made to be fast / calm / small"): the next word
/// takes the last one's place and the sentence closes up round its width. It holds still under
/// the pointer, and a press (or Space and Enter) stops it until the next press. Assistive tools
/// read one sentence with every word in it. Under reduced motion it does not turn by itself.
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
            every: 2.4,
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

    /// Seconds a word stays (default 2.4).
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
        .child(switch_in(
            format!("{}:w:{index}", self.key),
            Travel::Swap,
            t,
            lit.glyphs(word).wrap(false),
        ));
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
                .on_press(move |s| get(s).toggle())
                .on_hover_with(move |s, _, on| get(s).held = on);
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
            Some(get)
                if count > 1 && !self.model.held && !self.model.stopped && !cx.reduced_motion() =>
            {
                row.on_visible_interval_with(self.every, move |s, _| get(s).advance(count))
            }
            _ => row,
        }
    }
}
