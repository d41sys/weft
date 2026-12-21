//! What the runtime can be asked of text fields beyond their text: where the caret and the
//! selection are (`on_select`, `Cx::selection`, `Runtime::selection_of`) and what an input
//! method composes in them (`Cx::composing`).

use super::RuntimeCore;
use crate::el::Key;
use crate::field::{FieldComposition, FieldSelection, History};
use crate::keep::Node;

/// Where the caret and the selection of a field are. A masked field keeps them to itself: they
/// would give away how long the secret is.
fn selection_in(n: &Node) -> Option<FieldSelection> {
    let st = n.field.as_deref()?;
    if st.buf.is_secure() {
        return None;
    }
    Some(FieldSelection {
        anchor: st.buf.anchor(),
        head: st.buf.head(),
    })
}

/// What an input method is composing in a field; nothing for a masked one, which turns
/// compositions away.
fn composition_in(n: &Node) -> Option<FieldComposition> {
    let st = n.field.as_deref()?;
    if st.buf.is_secure() {
        return None;
    }
    Some(FieldComposition {
        over: st.buf.preedit_over()?,
        text: st.buf.preedit_text()?.to_string(),
    })
}

impl RuntimeCore {
    /// Where the caret and the selection of the text field or area with this key are, in bytes of
    /// its text. `None` when there is none, or it is masked.
    pub fn selection_of(&mut self, key: &str) -> Option<FieldSelection> {
        self.ensure_layout();
        let i = self.find_key(key)?;
        selection_in(&self.nodes[i])
    }

    /// Where the keyed fields have their carets, for a view to ask about (`Cx::selection`).
    pub(super) fn selection_snapshot(&self) -> Vec<(Key, FieldSelection)> {
        self.nodes
            .iter()
            .filter(|n| !n.leaving)
            .filter_map(|n| Some((n.props.key.clone()?, selection_in(n)?)))
            .collect()
    }

    /// What input methods are composing in the keyed fields, for a view to ask about
    /// (`Cx::composing`).
    pub(super) fn composition_snapshot(&self) -> Vec<(Key, FieldComposition)> {
        self.nodes
            .iter()
            .filter(|n| !n.leaving)
            .filter_map(|n| Some((n.props.key.clone()?, composition_in(n)?)))
            .collect()
    }

    /// Tells `on_select` where a field has its caret now, where that is not what it was last
    /// told, and the view that asked (`Cx::selection`) that its answer has changed. The first
    /// time a field is seen it is told nothing: that is where it starts. True when a handler ran
    /// or the view is to run again, which asks for another pass.
    pub(super) fn report_selections(&mut self) -> bool {
        let mut told = Vec::new();
        let mut history = Vec::new();
        let stateful = self.stateful_nodes();
        for &i in &stateful {
            let n = &mut self.nodes[i];
            if n.leaving {
                continue;
            }
            let now = selection_in(n);
            let Some(st) = n.field.as_deref_mut() else {
                continue;
            };
            if let Some(h) = n.props.field.as_deref().and_then(|f| f.on_history.clone()) {
                let now = History {
                    can_undo: st.buf.can_undo(),
                    can_redo: st.buf.can_redo(),
                };
                if st.history.replace(now) != Some(now) {
                    history.push((h, now));
                }
            }
            let Some(now) = now else { continue };
            match st.reported.replace(now) {
                Some(was) if was != now => {
                    if let Some(h) = n.props.field.as_deref().and_then(|f| f.on_select.clone()) {
                        told.push((h, now));
                    }
                }
                _ => {}
            }
        }
        self.keep_stateful(stateful);
        let mut changed = !told.is_empty() || !history.is_empty();
        for (h, now) in told {
            self.act(|s, a| h(s, a, now));
        }
        for (h, now) in history {
            self.act(|s, a| h(s, a, now));
        }
        if !self.selection_asks.is_empty() {
            let now = self.selection_snapshot();
            let moved = self.selection_asks.iter().any(|a| {
                let have = now
                    .iter()
                    .find(|(k, _)| k.as_str() == a.key)
                    .map(|(_, s)| *s);
                have != a.answer
            });
            if moved {
                self.view_asked();
                changed = true;
            }
        }
        if !self.composition_asks.is_empty() {
            let now = self.composition_snapshot();
            let moved = self.composition_asks.iter().any(|a| {
                let have = now
                    .iter()
                    .find(|(k, _)| k.as_str() == a.key)
                    .map(|(_, c)| c);
                have != a.answer.as_ref()
            });
            if moved {
                self.view_asked();
                changed = true;
            }
        }
        changed
    }
}
