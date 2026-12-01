//! The system clipboard of a phone: text and HTML. A picture or a list of files is not exchanged:
//! a phone's pasteboard hands those over through providers and URIs a window cannot read from
//! here, so a copy of them puts the text it has, and a paste has no picture or files.

use crate::clipboard::{CLIPBOARD_LIMIT, ClipboardItem};

pub(crate) fn read_text() -> Option<String> {
    super::system::clipboard_text().filter(|t| t.len() <= CLIPBOARD_LIMIT)
}

pub(crate) fn read(_picture: bool) -> ClipboardItem {
    match super::system::clipboard_text() {
        Some(t) if t.len() > CLIPBOARD_LIMIT => ClipboardItem {
            oversized: true,
            ..ClipboardItem::default()
        },
        Some(t) => ClipboardItem::text(t),
        None => ClipboardItem::default(),
    }
}

pub(crate) fn write(item: &ClipboardItem) {
    let text = item.text.as_deref().filter(|t| !t.is_empty());
    let html = item.html.as_deref().filter(|h| !h.is_empty());
    super::system::set_clipboard(text, html);
}
