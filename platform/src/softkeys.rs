//! The soft keyboard's side of text input: the model of what its input connection holds, and what
//! the scene is told when it changes.
//!
//! A phone's keyboard does not send keys. It edits a small document it is given (the text of the
//! field, where the selection is, which part of it is still being composed) and reports the
//! document it has afterwards: Android's input connection (`TextInputState`) hands over the whole
//! state each time it changes, and iOS's `UITextInput` calls `setMarkedText`, `insertText` and
//! `deleteBackward`. The scene understands the second form (`Scene::ime_marked`, `ime_insert`,
//! `ime_unmark`, counted in UTF-16 units of the document), so for a keyboard of the first kind
//! `edits` finds what changed between the state the keyboard was last given and the one it
//! reports, and `Link` keeps the two documents (the keyboard's and the scene's) the same: what the
//! keyboard did goes to the scene, and what the app did to the field (its value was set, a handler
//! changed it) goes back to the keyboard.
//!
//! Plain Rust over a `Document` the scene or a test provides; no system is named here.

use std::ops::Range;

use crate::scene::Scene;

/// The document a keyboard edits, counted in UTF-16 units: the text, the selection (a caret when
/// empty) and the composition when there is one.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Snapshot {
    pub text: String,
    pub selection: Range<usize>,
    pub compose: Option<Range<usize>>,
}

/// UTF-16 units before byte `at` of `text`.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
fn units(text: &str, at: usize) -> usize {
    let mut at = at.min(text.len());
    while !text.is_char_boundary(at) {
        at -= 1;
    }
    text[..at].encode_utf16().count()
}

#[cfg_attr(not(target_os = "android"), allow(dead_code))]
impl Snapshot {
    /// A document whose places are UTF-8 byte offsets (Android's `TextInputState`): a span with
    /// its ends the other way round is the same span, an empty composition is none, and places
    /// past the end are the end.
    pub(crate) fn from_bytes(
        text: &str,
        selection: Range<usize>,
        compose: Option<Range<usize>>,
    ) -> Snapshot {
        let span = |r: Range<usize>| {
            let (a, b) = if r.start <= r.end {
                (r.start, r.end)
            } else {
                (r.end, r.start)
            };
            units(text, a)..units(text, b)
        };
        Snapshot {
            text: text.to_string(),
            selection: span(selection),
            compose: compose.map(span).filter(|r| !r.is_empty()),
        }
    }

    /// The byte offset of UTF-16 unit `at`, for handing the document back to a keyboard that
    /// counts bytes. A place inside a surrogate pair is the one before it.
    pub(crate) fn byte_of(&self, at: usize) -> usize {
        let mut seen = 0;
        for (i, c) in self.text.char_indices() {
            if seen >= at {
                return i;
            }
            seen += c.len_utf16();
            if seen > at {
                return i;
            }
        }
        self.text.len()
    }
}

/// What the keyboard did, as the scene hears it (see `Scene::ime_marked`, `ime_insert`,
/// `ime_unmark`).
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Edit {
    /// The text is being composed: it is drawn in place and is not yet the field's. `selected` is
    /// the keyboard's caret inside `text`; `replace` the part of the document it stands in for.
    Marked {
        text: String,
        selected: Range<usize>,
        replace: Option<Range<usize>>,
    },
    /// The text is final: it takes the place of `replace`.
    Insert {
        text: String,
        replace: Option<Range<usize>>,
    },
    /// The composition ended with its text as it was.
    Unmark,
}

#[cfg_attr(not(target_os = "android"), allow(dead_code))]
fn utf16(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

#[cfg_attr(not(target_os = "android"), allow(dead_code))]
fn string(units: &[u16]) -> String {
    String::from_utf16_lossy(units)
}

/// The changed range of `a` between `a` and `b`: what is left when the common prefix and suffix
/// are taken away, without cutting a surrogate pair in two.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
fn diff_range(a: &[u16], b: &[u16]) -> Range<usize> {
    let mut start = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    if start > 0 && (0xD800..0xDC00).contains(&a[start - 1]) {
        start -= 1;
    }
    let max_tail = a.len().min(b.len()) - start;
    let mut tail = a
        .iter()
        .rev()
        .zip(b.iter().rev())
        .take(max_tail)
        .take_while(|(x, y)| x == y)
        .count();
    if tail > 0 && (0xDC00..0xE000).contains(&a[a.len() - tail]) {
        tail -= 1;
    }
    start..a.len() - tail
}

/// Edits that commit any active composition in `a` and leave the document equal to `target` with
/// no composition.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
fn commit_diff(a: &[u16], prev_compose: Option<&Range<usize>>, target: &[u16]) -> Vec<Edit> {
    if a == target {
        return if prev_compose.is_some() {
            vec![Edit::Unmark]
        } else {
            Vec::new()
        };
    }
    let mut replace = diff_range(a, target);
    if let Some(old) = prev_compose {
        replace = replace.start.min(old.start)..replace.end.max(old.end);
    }
    // The new text is what stands in that range of the new document: the range, moved by how much
    // the document grew.
    let grown = target.len() as isize - a.len() as isize;
    let end = (replace.end as isize + grown).clamp(replace.start as isize, target.len() as isize)
        as usize;
    vec![Edit::Insert {
        text: string(&target[replace.start.min(target.len())..end]),
        replace: Some(replace),
    }]
}

/// What the keyboard did to get from `prev`, the document it was given, to `next`, the one it
/// reports. Nothing for a change of the selection alone: the scene has no call to move it, and a
/// keyboard that moves the caret does it with keys.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub(crate) fn edits(prev: &Snapshot, next: &Snapshot) -> Vec<Edit> {
    let (a, b) = (utf16(&prev.text), utf16(&next.text));
    // Normalize empty compositions to `None` before branching so a commit or unmark with an empty
    // composing range (e.g. `Some(1..1)`) is never dropped.
    let prev_compose = prev
        .compose
        .as_ref()
        .map(|c| c.start.min(a.len())..c.end.min(a.len()))
        .filter(|c| !c.is_empty());
    let next_compose = next
        .compose
        .as_ref()
        .map(|c| c.start.min(b.len())..c.end.min(b.len()))
        .filter(|c| !c.is_empty());

    let Some(c) = next_compose else {
        // No composition now. What was composed is final, with whatever the keyboard made of it.
        return commit_diff(&a, prev_compose.as_ref(), &b);
    };

    if a == b && prev_compose.as_ref() == Some(&c) {
        return Vec::new();
    }

    let sel = next.selection.start.clamp(c.start, c.end) - c.start
        ..next.selection.end.clamp(c.start, c.end) - c.start;

    let suffix = b.len() - c.end;
    let within_c = c.start + suffix <= a.len()
        && a[..c.start] == b[..c.start]
        && a[a.len() - suffix..] == b[c.end..];

    if within_c {
        let rep = c.start..(a.len() - suffix);
        match &prev_compose {
            // Fresh composition inserted at the current caret: omit `replace` so the scene
            // composes at its selection.
            None if rep.is_empty() && rep == prev.selection => {
                return vec![Edit::Marked {
                    text: string(&b[c]),
                    selected: sel,
                    replace: None,
                }];
            }
            // No prior composition (tap-to-compose, moved caret, or replacing text), or the prior
            // composition sits inside `rep`: update the composition directly.
            None => {
                return vec![Edit::Marked {
                    text: string(&b[c]),
                    selected: sel,
                    replace: Some(rep),
                }];
            }
            Some(old) if rep.start <= old.start && old.end <= rep.end => {
                return vec![Edit::Marked {
                    text: string(&b[c]),
                    selected: sel,
                    replace: Some(rep),
                }];
            }
            // Prior composition is disjoint from `rep` while text outside `c` is unchanged: commit
            // the prior composition first, then mark the new span over `rep`.
            Some(old) if old.end <= rep.start || old.start >= rep.end => {
                return vec![
                    Edit::Unmark,
                    Edit::Marked {
                        text: string(&b[c]),
                        selected: sel,
                        replace: Some(rep),
                    },
                ];
            }
            // Prior composition partially overlaps `rep` (e.g. a prefix was committed while the
            // tail stayed marked): commit the non-composed text first, then mark `c`.
            Some(_) => {}
        }
    }

    // Edits also occurred outside `c` (e.g. commit + recompose in one snapshot): commit the diff
    // to `b` without `b[c]`, then mark `b[c]` at `c.start`.
    let mut without_c = Vec::with_capacity(b.len() - (c.end - c.start));
    without_c.extend_from_slice(&b[..c.start]);
    without_c.extend_from_slice(&b[c.end..]);
    let mut out = commit_diff(&a, prev_compose.as_ref(), &without_c);
    out.push(Edit::Marked {
        text: string(&b[c.clone()]),
        selected: sel,
        replace: Some(c.start..c.start),
    });
    out
}

/// The document of a focused text field, as a keyboard sees it, and the three ways it is changed.
/// The scene's is `SceneDocument`; the tests have their own.
pub(crate) trait Document {
    /// The field's document, `None` when no field that can be edited has the focus.
    fn snapshot(&mut self) -> Option<Snapshot>;
    fn marked(&mut self, text: &str, selected: Range<usize>, replace: Option<Range<usize>>);
    fn insert(&mut self, text: &str, replace: Option<Range<usize>>);
    fn unmark(&mut self);
}

/// A scene's field, as a document.
pub(crate) struct SceneDocument<'a>(pub &'a mut dyn Scene);

impl Document for SceneDocument<'_> {
    fn snapshot(&mut self) -> Option<Snapshot> {
        let scene = &mut *self.0;
        let selection = scene.ime_selected_range()?;
        let (text, _) = scene.ime_text(0..usize::MAX)?;
        Some(Snapshot {
            text,
            selection,
            compose: scene.ime_marked_range(),
        })
    }

    fn marked(&mut self, text: &str, selected: Range<usize>, replace: Option<Range<usize>>) {
        self.0.ime_marked(text, selected, replace);
    }

    fn insert(&mut self, text: &str, replace: Option<Range<usize>>) {
        self.0.ime_insert(text, replace);
    }

    fn unmark(&mut self) {
        self.0.ime_unmark();
    }
}

/// The keyboard's document and the scene's, kept the same.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
#[derive(Default)]
pub(crate) struct Link {
    /// The document the keyboard has: what it was last given or last told.
    mirror: Option<Snapshot>,
}

#[cfg_attr(not(target_os = "android"), allow(dead_code))]
impl Link {
    /// The keyboard reports `reported`. What it did goes to the field, and the document the
    /// keyboard should have after it is returned when that is not the one it reported (the field
    /// refused or changed what it was given: a limit, a mask).
    pub(crate) fn apply_keyboard(
        &mut self,
        doc: &mut dyn Document,
        reported: Snapshot,
    ) -> Option<Snapshot> {
        let Some(prev) = self.mirror.take() else {
            // The first thing a keyboard says is the document it was given.
            self.mirror = Some(reported);
            return None;
        };
        for edit in edits(&prev, &reported) {
            match edit {
                Edit::Marked {
                    text,
                    selected,
                    replace,
                } => doc.marked(&text, selected, replace),
                Edit::Insert { text, replace } => doc.insert(&text, replace),
                Edit::Unmark => doc.unmark(),
            }
        }
        self.settle(doc, reported)
    }

    /// The app changed the field, or it was focused: the keyboard is given the document when it
    /// is not the one it has. `None` when there is nothing to say (the same, or no field).
    pub(crate) fn sync_field(&mut self, doc: &mut dyn Document) -> Option<Snapshot> {
        let now = doc.snapshot();
        match (&self.mirror, now) {
            (_, None) => {
                self.mirror = None;
                None
            }
            (Some(have), Some(now)) if *have == now => None,
            (_, Some(now)) => {
                self.mirror = Some(now.clone());
                Some(now)
            }
        }
    }

    /// The document after the keyboard's edits was applied: the keyboard's, or the field's when
    /// they differ.
    fn settle(&mut self, doc: &mut dyn Document, reported: Snapshot) -> Option<Snapshot> {
        match doc.snapshot() {
            Some(now) if now != reported => {
                self.mirror = Some(now.clone());
                Some(now)
            }
            _ => {
                self.mirror = Some(reported);
                None
            }
        }
    }

    /// The keyboard is shown for a new field (or hidden): what it knew is not what the next
    /// field has.
    pub(crate) fn reset(&mut self) {
        self.mirror = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A field the way the runtime's is: one document with the composition shown in it, a caret,
    /// and a change (what the app hears) only when text becomes final.
    #[derive(Default)]
    struct Field {
        doc: Vec<u16>,
        compose: Option<Range<usize>>,
        caret: usize,
        changes: Vec<String>,
    }

    impl Field {
        fn typed(text: &str) -> Field {
            let doc = utf16(text);
            Field {
                caret: doc.len(),
                doc,
                ..Field::default()
            }
        }

        fn over(&self, replace: Option<Range<usize>>) -> Range<usize> {
            replace
                .or_else(|| self.compose.clone())
                .unwrap_or(self.caret..self.caret)
        }
    }

    impl Document for Field {
        fn snapshot(&mut self) -> Option<Snapshot> {
            Some(Snapshot {
                text: string(&self.doc),
                selection: self.caret..self.caret,
                compose: self.compose.clone(),
            })
        }

        fn marked(&mut self, text: &str, _selected: Range<usize>, replace: Option<Range<usize>>) {
            let over = self.over(replace);
            let m = utf16(text);
            self.doc.splice(over.clone(), m.iter().copied());
            self.compose = (!m.is_empty()).then(|| over.start..over.start + m.len());
            self.caret = over.start + m.len();
        }

        fn insert(&mut self, text: &str, replace: Option<Range<usize>>) {
            let over = self.over(replace);
            let m = utf16(text);
            self.doc.splice(over.clone(), m.iter().copied());
            self.compose = None;
            self.caret = over.start + m.len();
            self.changes.push(string(&self.doc));
        }

        fn unmark(&mut self) {
            if self.compose.take().is_some() {
                self.changes.push(string(&self.doc));
            }
        }
    }

    fn snap(text: &str, caret: usize, compose: Option<Range<usize>>) -> Snapshot {
        Snapshot {
            text: text.into(),
            selection: caret..caret,
            compose,
        }
    }

    #[test]
    fn typing_letters_with_no_composition_inserts_them_where_they_went() {
        let e = edits(&snap("hel", 3, None), &snap("hell", 4, None));
        assert_eq!(
            e,
            vec![Edit::Insert {
                text: "l".into(),
                replace: Some(3..3)
            }]
        );
        // In the middle.
        let e = edits(&snap("hllo", 1, None), &snap("hello", 2, None));
        assert_eq!(
            e,
            vec![Edit::Insert {
                text: "e".into(),
                replace: Some(1..1)
            }]
        );
    }

    #[test]
    fn deleting_replaces_the_range_with_nothing() {
        let e = edits(&snap("hello", 5, None), &snap("hell", 4, None));
        assert_eq!(
            e,
            vec![Edit::Insert {
                text: "".into(),
                replace: Some(4..5)
            }]
        );
        let e = edits(&snap("a😀b", 3, None), &snap("ab", 1, None));
        assert_eq!(
            e,
            vec![Edit::Insert {
                text: "".into(),
                replace: Some(1..3)
            }],
            "an emoji is two units and goes whole"
        );
    }

    #[test]
    fn a_composition_is_marked_then_marked_again_then_committed() {
        // Typing "ni" of a pinyin keyboard: the letters are composed, not yet text.
        let e = edits(&snap("", 0, None), &snap("n", 1, Some(0..1)));
        assert_eq!(
            e,
            vec![Edit::Marked {
                text: "n".into(),
                selected: 1..1,
                replace: None
            }]
        );
        let e = edits(&snap("n", 1, Some(0..1)), &snap("ni", 2, Some(0..2)));
        assert_eq!(
            e,
            vec![Edit::Marked {
                text: "ni".into(),
                selected: 2..2,
                replace: Some(0..1)
            }]
        );
        // The person picks a candidate: the letters become the characters, final.
        let e = edits(&snap("ni", 2, Some(0..2)), &snap("你", 1, None));
        assert_eq!(
            e,
            vec![Edit::Insert {
                text: "你".into(),
                replace: Some(0..2)
            }]
        );
        // Ended with the text as it is (the space or the next field).
        assert_eq!(
            edits(&snap("ni", 2, Some(0..2)), &snap("ni", 2, None)),
            vec![Edit::Unmark]
        );
    }

    #[test]
    fn the_selection_inside_the_composition_is_the_keyboards_own_caret() {
        let e = edits(&snap("", 0, None), &snap("hello", 2, Some(0..5)));
        let Edit::Marked { selected, .. } = &e[0] else {
            panic!("{e:?}");
        };
        assert_eq!(*selected, 2..2);
        // A keyboard that says the same again, or only moves the caret, says nothing new.
        assert!(edits(&snap("hello", 2, Some(0..5)), &snap("hello", 4, Some(0..5))).is_empty());
        assert!(edits(&snap("x", 0, None), &snap("x", 1, None)).is_empty());
    }

    #[test]
    fn a_correction_replaces_the_word_it_corrected_and_the_composition_with_it() {
        // "teh" is composed; the keyboard turns it into "the" when the space is typed.
        let e = edits(&snap("a teh", 5, Some(2..5)), &snap("a the ", 6, None));
        assert_eq!(
            e,
            vec![Edit::Insert {
                text: "the ".into(),
                replace: Some(2..5)
            }]
        );
    }

    // A selection with its ends the other way round is what the test is about.
    #[allow(clippy::reversed_empty_ranges)]
    #[test]
    fn a_keyboard_positions_in_bytes_are_units_of_the_scene() {
        // "é" is two bytes and one unit; the emoji four bytes and two units.
        let s = Snapshot::from_bytes("é😀x", 6..6, Some(2..6));
        assert_eq!(s.selection, 3..3);
        assert_eq!(s.compose, Some(1..3));
        // Ends the other way round are the same span, and nothing composed is no composition.
        let s = Snapshot::from_bytes("abc", 3..1, Some(2..2));
        assert_eq!(s.selection, 1..3);
        assert_eq!(s.compose, None);
        // A place inside a character is the one before it, and one past the end the end.
        assert_eq!(Snapshot::from_bytes("é", 1..99, None).selection, 0..1);
        // And back.
        let s = Snapshot::from_bytes("é😀x", 0..0, None);
        assert_eq!(
            [0, 1, 2, 3, 4, 99].map(|u| s.byte_of(u)),
            [0, 2, 2, 6, 7, 7]
        );
    }

    /// A keyboard that holds a document and says it back after it edits it.
    fn keyboard_types(link: &mut Link, field: &mut Field, reported: Snapshot) -> Option<Snapshot> {
        link.apply_keyboard(field, reported)
    }

    #[test]
    fn a_whole_composition_through_the_link_ends_as_one_change_in_the_field() {
        let mut field = Field::typed("hi ");
        let mut link = Link::default();
        // The keyboard is given the field when it is shown.
        let given = link.sync_field(&mut field).unwrap();
        assert_eq!(given, snap("hi ", 3, None));

        // n, ni, then the candidate.
        for (typed, caret, compose) in [("hi n", 4, Some(3..4)), ("hi ni", 5, Some(3..5))] {
            let back = keyboard_types(&mut link, &mut field, snap(typed, caret, compose.clone()));
            assert!(back.is_none(), "the field took it as it was");
            assert_eq!(string(&field.doc), typed);
            assert_eq!(field.compose, compose);
            assert!(
                field.changes.is_empty(),
                "a composition is not yet a change"
            );
        }
        let back = keyboard_types(&mut link, &mut field, snap("hi 你", 4, None));
        assert!(back.is_none());
        assert_eq!(string(&field.doc), "hi 你");
        assert!(field.compose.is_none());
        assert_eq!(field.changes, vec!["hi 你".to_string()], "one change");
    }

    #[test]
    fn the_keyboard_is_given_back_what_the_field_made_of_what_it_said() {
        // A field that keeps its text as it is (a limit of length, a mask): the keyboard says it
        // typed "b", the field refuses it, and the keyboard has the field's document again.
        struct Refuses(Field);
        impl Document for Refuses {
            fn snapshot(&mut self) -> Option<Snapshot> {
                self.0.snapshot()
            }
            fn marked(&mut self, t: &str, s: Range<usize>, r: Option<Range<usize>>) {
                self.0.marked(t, s, r);
            }
            fn insert(&mut self, _: &str, _: Option<Range<usize>>) {}
            fn unmark(&mut self) {
                self.0.unmark();
            }
        }
        let mut field = Refuses(Field::typed("a"));
        let mut link = Link::default();
        link.sync_field(&mut field);
        let back = link.apply_keyboard(&mut field, snap("ab", 2, None));
        assert_eq!(back, Some(snap("a", 1, None)));
        // Said again, the same: nothing more to tell it.
        assert_eq!(link.sync_field(&mut field), None);
    }

    #[test]
    fn what_the_app_did_to_the_field_goes_to_the_keyboard_once() {
        let mut field = Field::typed("one");
        let mut link = Link::default();
        assert!(link.sync_field(&mut field).is_some());
        assert_eq!(link.sync_field(&mut field), None, "unchanged: no message");
        // The app set the value.
        field = Field::typed("two!");
        assert_eq!(link.sync_field(&mut field), Some(snap("two!", 4, None)));
        assert_eq!(link.sync_field(&mut field), None);
        // The focus left the field: the keyboard has nothing, and the next field starts afresh.
        struct None_;
        impl Document for None_ {
            fn snapshot(&mut self) -> Option<Snapshot> {
                None
            }
            fn marked(&mut self, _: &str, _: Range<usize>, _: Option<Range<usize>>) {}
            fn insert(&mut self, _: &str, _: Option<Range<usize>>) {}
            fn unmark(&mut self) {}
        }
        assert_eq!(link.sync_field(&mut None_), None);
        assert_eq!(
            link.sync_field(&mut Field::typed("two!")),
            Some(snap("two!", 4, None))
        );
    }

    #[test]
    fn the_first_report_is_the_document_the_keyboard_was_given_and_changes_nothing() {
        let mut field = Field::typed("abc");
        let mut link = Link::default();
        assert_eq!(link.apply_keyboard(&mut field, snap("abc", 3, None)), None);
        assert!(field.changes.is_empty());
        link.reset();
        assert_eq!(link.sync_field(&mut field), Some(snap("abc", 3, None)));
    }

    /// A model of `weft_edit` + `RuntimeCore::ime_*`: committed text separate from an active
    /// preedit (`over` in committed UTF-16 units, `text`, and `cursor` inside `text`).
    struct EditModel {
        committed: Vec<u16>,
        selection: Range<usize>,
        preedit: Option<(Range<usize>, Vec<u16>, Range<usize>)>,
        changes: Vec<String>,
    }

    impl EditModel {
        fn from_snapshot(s: &Snapshot) -> Self {
            let units = utf16(&s.text);
            let compose = s
                .compose
                .as_ref()
                .map(|c| c.start.min(units.len())..c.end.min(units.len()))
                .filter(|c| !c.is_empty());
            match compose {
                Some(c) => {
                    let mut committed = Vec::with_capacity(units.len() - (c.end - c.start));
                    committed.extend_from_slice(&units[..c.start]);
                    committed.extend_from_slice(&units[c.end..]);
                    let marked = units[c.clone()].to_vec();
                    let cur = s.selection.start.clamp(c.start, c.end) - c.start
                        ..s.selection.end.clamp(c.start, c.end) - c.start;
                    Self {
                        committed,
                        selection: c.start..c.start,
                        preedit: Some((c.start..c.start, marked, cur)),
                        changes: Vec::new(),
                    }
                }
                None => Self {
                    committed: units,
                    selection: s.selection.clone(),
                    preedit: None,
                    changes: Vec::new(),
                },
            }
        }

        fn display(&self) -> Vec<u16> {
            let Some((over, text, _)) = &self.preedit else {
                return self.committed.clone();
            };
            let mut out = Vec::with_capacity(self.committed.len() - over.len() + text.len());
            out.extend_from_slice(&self.committed[..over.start]);
            out.extend_from_slice(text);
            out.extend_from_slice(&self.committed[over.end..]);
            out
        }

        fn marked_range(&self) -> Option<Range<usize>> {
            self.preedit
                .as_ref()
                .map(|(over, text, _)| over.start..over.start + text.len())
        }

        fn display_to_committed(&self, at: usize) -> usize {
            let Some((over, text, _)) = &self.preedit else {
                return at.min(self.committed.len());
            };
            let marked_end = over.start + text.len();
            if at <= over.start {
                at
            } else if at >= marked_end {
                (over.end + (at - marked_end)).min(self.committed.len())
            } else {
                over.start
            }
        }

        /// Mirrors `RuntimeCore::ime_region`: maps display UTF-16 `range` into committed UTF-16
        /// units, expanding to cover `preedit.over` if `range` touches the marked span.
        fn ime_region(&self, range: Range<usize>) -> Range<usize> {
            let shown = range.start.min(self.display().len())..range.end.min(self.display().len());
            let region =
                self.display_to_committed(shown.start)..self.display_to_committed(shown.end);
            match (&self.preedit, self.marked_range()) {
                (Some((over, _, _)), Some(marked))
                    if shown.start <= marked.end && marked.start <= shown.end =>
                {
                    region.start.min(over.start)..region.end.max(over.end)
                }
                _ => region,
            }
        }

        fn apply_all(&mut self, list: &[Edit]) {
            for edit in list {
                match edit {
                    Edit::Marked {
                        text,
                        selected,
                        replace,
                    } => self.marked(text, selected.clone(), replace.clone()),
                    Edit::Insert { text, replace } => self.insert(text, replace.clone()),
                    Edit::Unmark => self.unmark(),
                }
            }
        }
    }

    impl Document for EditModel {
        fn snapshot(&mut self) -> Option<Snapshot> {
            let selection = match &self.preedit {
                Some((over, _, cur)) => over.start + cur.start..over.start + cur.end,
                None => self.selection.clone(),
            };
            Some(Snapshot {
                text: string(&self.display()),
                selection,
                compose: self.marked_range(),
            })
        }

        fn marked(&mut self, text: &str, selected: Range<usize>, replace: Option<Range<usize>>) {
            let over = replace
                .map(|r| self.ime_region(r))
                .or_else(|| self.preedit.as_ref().map(|(o, _, _)| o.clone()))
                .unwrap_or_else(|| self.selection.clone());
            let m = utf16(text);
            if m.is_empty() {
                self.preedit = None;
                return;
            }
            let cur = selected.start.min(m.len())..selected.end.min(m.len());
            self.preedit = Some((over, m, cur));
        }

        fn insert(&mut self, text: &str, replace: Option<Range<usize>>) {
            let region = replace
                .map(|r| self.ime_region(r))
                .or_else(|| self.preedit.as_ref().map(|(o, _, _)| o.clone()))
                .unwrap_or_else(|| self.selection.clone());
            self.preedit = None;
            let m = utf16(text);
            self.committed.splice(region.clone(), m.iter().copied());
            let end = region.start + m.len();
            self.selection = end..end;
            self.changes.push(string(&self.committed));
        }

        fn unmark(&mut self) {
            if let Some((over, text, _)) = self.preedit.take() {
                self.committed.splice(over.clone(), text.iter().copied());
                let end = over.start + text.len();
                self.selection = end..end;
                self.changes.push(string(&self.committed));
            }
        }
    }

    fn apply_roundtrip(prev: &Snapshot, next: &Snapshot) -> (Snapshot, Vec<String>) {
        let e = edits(prev, next);
        let mut model = EditModel::from_snapshot(prev);
        model.apply_all(&e);
        let after = model.snapshot().unwrap();
        let expected_compose = next
            .compose
            .as_ref()
            .map(|c| {
                let len = utf16(&next.text).len();
                c.start.min(len)..c.end.min(len)
            })
            .filter(|c| !c.is_empty());
        assert_eq!(
            after.text, next.text,
            "text mismatch for {prev:?} -> {next:?}, edits={e:?}"
        );
        assert_eq!(
            after.compose, expected_compose,
            "compose mismatch for {prev:?} -> {next:?}, edits={e:?}"
        );
        if let Some(c) = &expected_compose
            && !e.is_empty()
        {
            let want_sel = next.selection.start.clamp(c.start, c.end)
                ..next.selection.end.clamp(c.start, c.end);
            assert_eq!(
                after.selection, want_sel,
                "selection mismatch for {prev:?} -> {next:?}, edits={e:?}"
            );
        }
        (after, model.changes)
    }

    #[test]
    fn tap_to_compose_replaces_word_instead_of_duplicating_it() {
        let prev = snap("hello", 5, None);
        let next = snap("hello", 5, Some(0..5));
        assert_eq!(
            edits(&prev, &next),
            vec![Edit::Marked {
                text: "hello".into(),
                selected: 5..5,
                replace: Some(0..5),
            }]
        );
        let (after, changes) = apply_roundtrip(&prev, &next);
        assert_eq!(after.text, "hello");
        assert_eq!(after.compose, Some(0..5));
        assert!(
            changes.is_empty(),
            "tapping to compose does not fire a change"
        );
    }

    #[test]
    fn commit_and_recompose_in_one_snapshot_preserves_committed_text() {
        let prev = snap("hi n", 4, Some(3..4));
        let next = snap("hi 你 h", 6, Some(5..6));
        assert_eq!(
            edits(&prev, &next),
            vec![
                Edit::Insert {
                    text: "你 ".into(),
                    replace: Some(3..4),
                },
                Edit::Marked {
                    text: "h".into(),
                    selected: 1..1,
                    replace: Some(5..5),
                },
            ]
        );
        let (after, changes) = apply_roundtrip(&prev, &next);
        assert_eq!(after, next);
        assert_eq!(changes, vec!["hi 你 ".to_string()]);
    }

    #[test]
    fn moved_caret_composition_inserts_at_composition_start_not_old_caret() {
        let prev = snap("hello world", 11, None);
        let next = snap("helloa world", 6, Some(5..6));
        assert_eq!(
            edits(&prev, &next),
            vec![Edit::Marked {
                text: "a".into(),
                selected: 1..1,
                replace: Some(5..5),
            }]
        );
        let (after, changes) = apply_roundtrip(&prev, &next);
        assert_eq!(after, next);
        assert!(changes.is_empty());
    }

    #[test]
    fn empty_next_compose_commits_text_and_unmarks() {
        // Commit with empty composing span `Some(1..1)`.
        let prev = snap("ni", 2, Some(0..2));
        let next = snap("你", 1, Some(1..1));
        assert_eq!(
            edits(&prev, &next),
            vec![Edit::Insert {
                text: "你".into(),
                replace: Some(0..2),
            }]
        );
        let (after, changes) = apply_roundtrip(&prev, &next);
        assert_eq!(after, snap("你", 1, None));
        assert_eq!(changes, vec!["你".to_string()]);

        // Unmark with empty composing span `Some(2..2)` and unchanged text.
        let next_unmark = snap("ni", 2, Some(2..2));
        assert_eq!(edits(&prev, &next_unmark), vec![Edit::Unmark]);
        let (after, changes) = apply_roundtrip(&prev, &next_unmark);
        assert_eq!(after, snap("ni", 2, None));
        assert_eq!(changes, vec!["ni".to_string()]);
    }

    #[test]
    fn edits_roundtrip_matches_field_semantics_across_all_transitions() {
        let cases: Vec<(Snapshot, Snapshot)> = vec![
            // Plain typing and deletion.
            (snap("hel", 3, None), snap("hell", 4, None)),
            (snap("hllo", 1, None), snap("hello", 2, None)),
            (snap("hello", 5, None), snap("hell", 4, None)),
            (snap("a😀b", 3, None), snap("ab", 1, None)),
            // Standard composition lifecycle.
            (snap("", 0, None), snap("n", 1, Some(0..1))),
            (snap("n", 1, Some(0..1)), snap("ni", 2, Some(0..2))),
            (snap("ni", 2, Some(0..2)), snap("你", 1, None)),
            (snap("ni", 2, Some(0..2)), snap("ni", 2, None)),
            (snap("a teh", 5, Some(2..5)), snap("a the ", 6, None)),
            // Bug 1: tap-to-compose (full word and middle word).
            (snap("hello", 5, None), snap("hello", 5, Some(0..5))),
            (
                snap("hello world", 11, None),
                snap("hello world", 5, Some(0..5)),
            ),
            // Bug 2: commit + recompose (at end and in middle).
            (snap("hi n", 4, Some(3..4)), snap("hi 你 h", 6, Some(5..6))),
            (
                snap("hi n!", 4, Some(3..4)),
                snap("hi 你 h!", 6, Some(5..6)),
            ),
            // Bug 3: moved caret insert while starting composition.
            (
                snap("hello world", 11, None),
                snap("helloa world", 6, Some(5..6)),
            ),
            // Bug 4: empty compose commit & unmark.
            (snap("ni", 2, Some(0..2)), snap("你", 1, Some(1..1))),
            (snap("ni", 2, Some(0..2)), snap("ni", 2, Some(2..2))),
            // Tap another word while composing (disjoint old/new compose).
            (
                snap("hello world", 5, Some(0..5)),
                snap("hello world", 11, Some(6..11)),
            ),
            // Partial commit of composition prefix, keeping tail marked.
            (snap("nihao", 5, Some(0..5)), snap("nihao", 5, Some(2..5))),
            // Commit + recompose with emoji (UTF-16 surrogate pair).
            (snap("a n", 3, Some(2..3)), snap("a 😀 b", 6, Some(5..6))),
            // Replacing non-empty selection with composition.
            (
                Snapshot {
                    text: "hello world".into(),
                    selection: 0..5,
                    compose: None,
                },
                snap("a world", 1, Some(0..1)),
            ),
            // No-op transitions.
            (snap("hello", 2, Some(0..5)), snap("hello", 4, Some(0..5))),
            (snap("x", 0, None), snap("x", 1, None)),
        ];
        for (prev, next) in &cases {
            apply_roundtrip(prev, next);
        }
    }
}
