//! Pasting into a field: what the clipboard holds, and which of its forms the field takes.
//!
//! A field takes text: the plain text when there is some, else the text of HTML, else the text
//! of RTF (cleaned, never interpreted: `weft_platform::html_to_text`). A picture or files go to
//! the field's `on_paste` when it has one, and are dropped when it has not. A paste with a form
//! over the limit (`CLIPBOARD_LIMIT`) is refused whole.
//!
//! With the focus in no field, the text goes to the nearest element around the focus that
//! takes it (`El::on_text_paste`).

use weft_platform::ClipboardItem;

use super::RuntimeCore;

impl RuntimeCore {
    /// Pastes what the clipboard holds into the field that has the focus, as Cmd+V does, or its
    /// text into the element around the focus that takes a paste. False when neither has it.
    pub fn paste(&mut self) -> bool {
        self.ensure_layout();
        let Some(fi) = self.focused_field() else {
            return self.paste_outside_fields(None);
        };
        if self.editable_field() == Some(fi) {
            self.cancel_composition(fi);
            self.paste_clipboard(fi);
        }
        self.settle_focus();
        true
    }

    /// The nearest element from the focus outward that takes a paste (`El::on_text_paste`),
    /// when no text field has the focus; a disabled one takes none.
    pub(super) fn text_paste_target(&self) -> Option<usize> {
        let mut at = self.focus.and_then(|id| self.index_of(id));
        while let Some(i) = at {
            if self.nodes[i].props.disabled {
                return None;
            }
            if self.nodes[i].props.on_text_paste.is_some() {
                return Some(i);
            }
            at = self.key_parent(i);
        }
        None
    }

    /// Gives `text` (the clipboard's when `None`) to the element that takes a paste outside
    /// fields. False when there is none.
    pub(super) fn paste_outside_fields(&mut self, text: Option<&str>) -> bool {
        let Some(h) = self
            .text_paste_target()
            .and_then(|i| self.nodes[i].props.on_text_paste.clone())
        else {
            return false;
        };
        let owned;
        let text = match text {
            Some(t) => t,
            None => {
                let item = self.clipboard_item_without_picture();
                if item.is_oversized() {
                    return true;
                }
                let Some(t) = item.plain_text() else {
                    return true;
                };
                owned = t;
                &owned
            }
        };
        self.act(|s, a| h(s, a, text));
        self.settle_focus();
        true
    }

    /// Pastes what the clipboard holds into field `fi`, which is in focus and can be changed.
    pub(super) fn paste_clipboard(&mut self, fi: usize) {
        let wants_more = self.nodes[fi]
            .props
            .field
            .as_deref()
            .is_some_and(|f| f.on_paste.is_some());
        // Reading a picture is not free: only a field that asks for one gets it read.
        let item = if wants_more {
            self.clipboard_item()
        } else {
            self.clipboard_item_without_picture()
        };
        self.paste_item(fi, item);
    }

    /// Puts `item` in field `fi`; see the module.
    fn paste_item(&mut self, fi: usize, item: ClipboardItem) {
        if item.is_oversized() {
            return;
        }
        let text = item.plain_text();
        let handler = self.nodes[fi]
            .props
            .field
            .as_deref()
            .and_then(|f| f.on_paste.clone());
        // Files are never text, even when the program that copied them also wrote their names;
        // a picture is when it has no text with it.
        if !item.files.is_empty() || (item.image.is_some() && text.is_none()) {
            if let Some(h) = handler {
                self.act(|s, a| h(s, a, item));
            }
            return;
        }
        if let Some(t) = text {
            let t = self.paste_hook(fi, t);
            self.edit_field(fi, |b, _, now| b.insert(&t, now));
        }
    }
}
