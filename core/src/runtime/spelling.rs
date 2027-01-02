//! Spelling in the runtime: which checker it has and where it runs, when a field is due to be
//! checked, what comes back, and what a person can ask of the marks (see `spell`).

use std::ops::Range;
use std::sync::Arc;

use weft_platform::Waker;

use super::RuntimeCore;
use crate::spell::{Done, Job, Run, Service, Speller, SystemSpeller, Worker};

impl RuntimeCore {
    /// Installs `speller`, which then checks the fields that ask for it in the call of
    /// `advance` that finds the pause over, and says what it found at once. For a runtime with no
    /// window: tests and scripts. A window has the system's checker on a thread of its own
    /// (`use_system_speller`).
    pub fn use_speller(&mut self, speller: Arc<dyn Speller>) {
        self.spell_chosen = true;
        self.spell = Some(Service {
            speller,
            run: Run::Inline,
        });
        self.spell_reset();
    }

    /// As `use_speller`, but a check is only asked for in `advance` and done by
    /// `finish_spelling`, the way an answer comes back from a thread some time after the
    /// question: what changed in between shows that an answer for old text is not used.
    pub fn use_speller_deferred(&mut self, speller: Arc<dyn Speller>) {
        self.spell_chosen = true;
        self.spell = Some(Service {
            speller,
            run: Run::Deferred(Vec::new()),
        });
        self.spell_reset();
    }

    /// Installs the system's checker (on macOS, `NSSpellChecker`) on a thread of its own, so
    /// that a frame never waits for it. In a window the answers wake the event loop; `run` does
    /// this.
    pub fn use_system_speller(&mut self) {
        self.use_speller_thread(Arc::new(SystemSpeller));
    }

    /// Installs `speller` on a thread of its own: the fields are checked there and the answers
    /// are taken in by `finish_spelling` (a window does it when its event loop is woken).
    pub fn use_speller_thread(&mut self, speller: Arc<dyn Speller>) {
        self.spell_chosen = true;
        let Some(worker) = Worker::spawn(Arc::clone(&speller)) else {
            // No thread to be had: the text goes unchecked rather than the frame waiting.
            self.spell = None;
            return;
        };
        if let Some(w) = self.spell_waker.clone() {
            worker.set_waker(w);
        }
        self.spell = Some(Service {
            speller,
            run: Run::Thread(worker),
        });
        self.spell_reset();
    }

    /// Stops checking: the marks go.
    pub fn remove_speller(&mut self) {
        self.spell_chosen = true;
        self.spell = None;
        self.spell_reset();
    }

    /// What wakes the event loop when an answer comes in from the checker's thread.
    pub(crate) fn set_spell_waker(&mut self, waker: Waker) {
        if let Some(Service {
            run: Run::Thread(w),
            ..
        }) = &self.spell
        {
            w.set_waker(Arc::clone(&waker));
        }
        self.spell_waker = Some(waker);
    }

    /// A different checker (or none): what was marked is no longer known, and every field asks
    /// again.
    fn spell_reset(&mut self) {
        for n in &mut self.nodes {
            if let Some(st) = n.field.as_deref_mut() {
                st.spell.forget();
            }
        }
        self.list = None;
    }

    /// Whether field `fi` is checked: it asks for it, and there is a checker.
    fn spell_on(&self, fi: usize) -> bool {
        self.spell.is_some()
            && self.nodes[fi]
                .props
                .field
                .as_deref()
                .is_some_and(|f| f.checks_spelling(self.is_disabled(fi)))
    }

    /// The text of field `fi` changed: its marks follow, and the pause starts.
    pub(super) fn spell_edited(&mut self, fi: usize) {
        let on = self.spell_on(fi);
        let clock = self.clock;
        if let Some(st) = self.nodes[fi].field.as_deref_mut() {
            st.spell_note(on, Some(clock));
        }
    }

    /// The clock moved: the fields whose text has been left alone for the pause are handed to
    /// the checker.
    pub(super) fn spell_tick(&mut self) {
        if self.spell.is_none() {
            return;
        }
        let clock = self.clock;
        let mut jobs = Vec::new();
        for k in 0..self.stateful.len() {
            let fi = self.stateful[k];
            if self.nodes[fi].field.is_none() {
                continue;
            }
            let on = self.spell_on(fi);
            let n = &mut self.nodes[fi];
            let id = n.id;
            let lang = n
                .props
                .field
                .as_deref()
                .map(|f| f.spell_lang.clone())
                .unwrap_or_default();
            let Some(st) = n.field.as_deref_mut() else {
                continue;
            };
            st.spell_note(on, None);
            if !on {
                continue;
            }
            let composing = st.buf.is_composing();
            if let Some((rev, text)) = st.spell.due(clock, composing) {
                jobs.push(Job {
                    field: id,
                    rev,
                    text,
                    lang,
                });
            }
        }
        let Some(svc) = self.spell.as_mut() else {
            return;
        };
        let mut done = Vec::new();
        match &mut svc.run {
            Run::Inline => done.extend(jobs.into_iter().map(|j| j.run(svc.speller.as_ref()))),
            Run::Deferred(queue) => queue.extend(jobs),
            Run::Thread(w) => jobs.into_iter().for_each(|j| w.send(j)),
        }
        for d in done {
            self.spell_apply(d);
        }
    }

    /// Takes in the answers of the checker that are waiting: with a deferred speller, the checks
    /// asked for are done now; with one on a thread, those it has finished. The window calls it
    /// when its event loop is woken. What was found is shown if the text is still what was
    /// checked.
    pub fn finish_spelling(&mut self) {
        let Some(svc) = self.spell.as_mut() else {
            return;
        };
        let done: Vec<Done> = match &mut svc.run {
            Run::Inline => Vec::new(),
            Run::Deferred(queue) => std::mem::take(queue)
                .into_iter()
                .map(|j| j.run(svc.speller.as_ref()))
                .collect(),
            Run::Thread(w) => w.take(),
        };
        for d in done {
            self.spell_apply(d);
        }
    }

    fn spell_apply(&mut self, done: Done) {
        let Some(fi) = self.index_of(done.field) else {
            return;
        };
        if !self.spell_on(fi) {
            return;
        }
        let Some(st) = self.nodes[fi].field.as_deref_mut() else {
            return;
        };
        if st.spell.apply(done.rev, done.found) {
            self.list = None;
        }
    }

    /// Seconds on the clock until a field is due to be checked, while one waits for the pause to
    /// end: the window wakes then and calls `advance`. `None` when nothing waits.
    pub fn spell_delay(&self) -> Option<f32> {
        self.spell.as_ref()?;
        let clock = self.clock;
        self.stateful
            .iter()
            .filter(|&&fi| self.nodes[fi].field.is_some() && self.spell_on(fi))
            .filter_map(|&fi| {
                let st = self.nodes[fi].field.as_deref()?;
                st.spell.delay(clock, st.buf.is_composing())
            })
            .reduce(f32::min)
    }

    /// The field with this key.
    fn spelled_field(&mut self, key: &str) -> Option<usize> {
        self.ensure_layout();
        self.field_keyed(key)
    }

    fn field_keyed(&self, key: &str) -> Option<usize> {
        self.find_key(key)
            .filter(|&i| self.nodes[i].field.is_some())
    }

    /// The words of the field with this key that are marked as misspelled, as byte ranges of its
    /// text; the word the caret is in is not among them while the field has the focus (it is
    /// being typed). Empty for no such field, or one not checked.
    pub fn misspellings(&mut self, key: &str) -> Vec<Range<usize>> {
        let Some(fi) = self.spelled_field(key) else {
            return Vec::new();
        };
        if !self.spell_on(fi) {
            return Vec::new();
        }
        let focused = self.focus == Some(self.nodes[fi].id);
        self.nodes[fi]
            .field
            .as_deref()
            .map(|st| st.spell.visible(&st.buf, focused))
            .unwrap_or_default()
    }

    /// `misspellings` with the words, for a script; `None` when no text field has the key.
    pub(crate) fn misspelled_words(&mut self, key: &str) -> Option<Vec<(Range<usize>, String)>> {
        let fi = self.spelled_field(key)?;
        let found = self.misspellings(key);
        let text = self.nodes[fi].field.as_deref()?.buf.text();
        Some(
            found
                .into_iter()
                .map(|r| {
                    let word = text[r.clone()].to_string();
                    (r, word)
                })
                .collect(),
        )
    }

    /// The misspelled word of the field with this key that `caret` (a byte of its text) is in or
    /// at the end of: where a menu on a word begins. A word the caret is in is found though it
    /// is not marked yet.
    pub fn misspelling_at(&mut self, key: &str, caret: usize) -> Option<Range<usize>> {
        let fi = self.spelled_field(key)?;
        if !self.spell_on(fi) {
            return None;
        }
        let st = self.nodes[fi].field.as_deref()?;
        st.spell.at(&st.buf, caret)
    }

    /// What the checker suggests in the place of the misspelled word that `caret` (a byte of the
    /// field's text) is in or at the end of, best first; empty when there is no such word. The
    /// checker is asked here, for one word: this is for the moment a person asks, not for a
    /// frame.
    pub fn suggestions_at(&mut self, key: &str, caret: usize) -> Vec<String> {
        let Some(range) = self.misspelling_at(key, caret) else {
            return Vec::new();
        };
        let Some(fi) = self.spelled_field(key) else {
            return Vec::new();
        };
        let Some(svc) = &self.spell else {
            return Vec::new();
        };
        let lang = self.nodes[fi]
            .props
            .field
            .as_deref()
            .map(|f| f.spell_lang.as_str())
            .unwrap_or_default();
        let Some(st) = self.nodes[fi].field.as_deref() else {
            return Vec::new();
        };
        svc.speller.suggest(&st.buf.text()[range], lang)
    }

    /// Puts `text` in the place of the misspelled word `range` (bytes of the text of the field
    /// with this key, as `misspellings` gave them), as one change to undo: the caret goes after
    /// it and `on_change` runs once. False, and nothing is done, when `range` is not a
    /// misspelled word of the text as it is now (it changed since) or the field cannot be
    /// changed.
    pub fn replace_word(&mut self, key: &str, range: Range<usize>, text: &str) -> bool {
        self.ensure_layout();
        self.replace_word_in(key, range, text)
    }

    /// `replace_word` with the nodes as they are.
    pub(super) fn replace_word_in(&mut self, key: &str, range: Range<usize>, text: &str) -> bool {
        let Some(fi) = self.field_keyed(key) else {
            return false;
        };
        let marked = self.nodes[fi]
            .field
            .as_deref()
            .is_some_and(|st| st.spell.is_marked(&st.buf, &range));
        let editable = self.nodes[fi]
            .props
            .field
            .as_deref()
            .is_some_and(|f| !f.read_only)
            && !self.is_disabled(fi);
        if !marked || !editable {
            return false;
        }
        self.cancel_composition(fi);
        self.edit_field(fi, |b, _, now| b.replace_range_alone(range, text, now));
        true
    }
}
