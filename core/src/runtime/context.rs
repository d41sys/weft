//! Context menus: a secondary click, the Menu key and Shift+F10 ask the element under the pointer
//! or the focus for its menu (`El::on_context_menu`); a text field with no handler of its own
//! gets a menu of Cut, Copy, Paste and Select All, which the runtime keeps open itself.

use std::rc::Rc;

use weft_base::Point;
use weft_platform::EditCommand;

use super::Runtime;
use crate::cx::Cx;
use crate::el::{ContextEvent, El, KeyEvent};
use crate::field::Intent;
use crate::keep::NodeId;
use crate::popup::{MenuItem, Opens, menu_at};
use crate::strings::key;
use crate::trace::Why;

/// The key of the overlay of the menu of a field: there is one at a time.
const KEY: &str = "weft-field-menu";

/// The menu of a field that is open, and where.
pub(super) struct FieldMenu {
    pub(super) field: NodeId,
    pub(super) at: Point,
}

/// Whether a key asks for the context menu: the Menu key, or Shift+F10.
pub(super) fn is_context_key(ev: &KeyEvent) -> bool {
    let m = ev.mods;
    match ev.key.as_str() {
        "ContextMenu" => !m.cmd && !m.alt && !m.ctrl,
        "F10" => m.shift && !m.cmd && !m.alt && !m.ctrl,
        _ => false,
    }
}

impl<S: 'static> Runtime<S> {
    /// A secondary click at `(x, y)` (the right button, or Ctrl and the primary button): a
    /// press outside an open overlay closes it and goes no further; otherwise the focusable
    /// element under the point takes the focus and the innermost element with
    /// `on_context_menu` is asked for its menu. A text field that has no such element around
    /// it opens its menu of Cut, Copy, Paste and Select All, after the caret has gone to the
    /// point when the point is outside the selection. True when a handler ran or a menu opened.
    pub fn context_click(&mut self, x: f32, y: f32) -> bool {
        self.note(Why::Input);
        let done = self.secondary(x, y);
        self.settle_focus();
        done
    }

    fn secondary(&mut self, x: f32, y: f32) -> bool {
        self.ensure_layout();
        let p = Point::new(x, y);
        self.pointer = Some(p);
        let path = self.path_at(p);
        self.set_hover(&path);
        self.tip_hide();
        self.keyboard = false;
        if let Some(o) = self.top_overlay()
            && !path.contains(&o)
        {
            self.press = None;
            self.dismiss_top();
            return false;
        }
        self.dismiss_quiet(&path);
        if path.iter().any(|&i| self.nodes[i].props.disabled) {
            return false;
        }
        let quiet = path.iter().any(|&i| {
            self.nodes[i]
                .props
                .overlay
                .as_deref()
                .is_some_and(|o| o.keep_focus)
        });
        if !quiet {
            let focus = path
                .iter()
                .rev()
                .find(|&&i| self.nodes[i].props.focusable)
                .map(|&i| self.nodes[i].id);
            self.set_focus(focus, false);
        }
        // A mark of a field that has a menu of its own for marks.
        if let Some(fi) = path
            .iter()
            .rev()
            .copied()
            .find(|&i| self.nodes[i].field.is_some())
            && let Some(h) = self.nodes[fi]
                .props
                .field
                .as_deref()
                .and_then(|f| f.on_mark_context.clone())
            && let Some(mark) = self.mark_under(fi, p).cloned()
        {
            self.act(|s, a| h(s, a, &mark, p));
            return true;
        }
        let handler = path
            .iter()
            .rev()
            .find_map(|&i| self.nodes[i].props.on_context_menu.clone());
        if let Some(h) = handler {
            let ev = ContextEvent {
                at: p,
                keyboard: false,
            };
            self.act(|s, a| h(s, a, ev));
            return true;
        }
        let Some(fi) = path
            .iter()
            .rev()
            .copied()
            .find(|&i| self.nodes[i].field.is_some())
        else {
            return false;
        };
        // The caret goes where the click is, unless it is inside what is selected.
        let off = self.field_offset(fi, p);
        let sel = self.nodes[fi]
            .field
            .as_deref()
            .map(|f| f.buf.selection())
            .unwrap_or(0..0);
        if sel.is_empty() || off < sel.start || off > sel.end {
            self.edit_field(fi, |b, _, _| b.set_selection(off, off));
        }
        self.open_field_menu(fi, p);
        true
    }

    /// The Menu key or Shift+F10 with the node `focus` focused: the innermost element from the
    /// focus outward with `on_context_menu` is asked for its menu, at the lower left corner of
    /// the focused element; a focused field with none opens its own, at its caret.
    pub(super) fn context_key(&mut self, focus: Option<usize>) -> bool {
        let Some(f) = focus else { return false };
        let rect = self.on_screen(f);
        let mut at = Point::new(rect.x, rect.bottom());
        let mut up = Some(f);
        while let Some(i) = up {
            if let Some(h) = self.nodes[i].props.on_context_menu.clone() {
                let ev = ContextEvent { at, keyboard: true };
                self.act(|s, a| h(s, a, ev));
                return true;
            }
            up = self.key_parent(i);
        }
        if self.nodes[f].field.is_none() || self.nodes[f].props.disabled {
            return false;
        }
        if let Some(c) = self.ime_cursor_rect() {
            at = Point::new(c.x, c.bottom());
        }
        self.open_field_menu(f, at);
        true
    }

    fn open_field_menu(&mut self, fi: usize, at: Point) {
        self.field_menu = Some(FieldMenu {
            field: self.nodes[fi].id,
            at,
        });
        self.state_changed();
    }

    pub(super) fn close_field_menu(&mut self) {
        if self.field_menu.take().is_some() {
            self.state_changed();
        }
    }

    /// Whether the menu of a field is open.
    pub fn field_menu_open(&self) -> bool {
        self.field_menu.is_some()
    }

    /// The overlay of the menu of a field, while it is open.
    pub(super) fn field_menu_el(&self) -> Option<El<S>> {
        let m = self.field_menu.as_ref()?;
        let fi = self.index_of(m.field)?;
        let cx = Cx::new(&self.theme, self.size, self.scale, self.reduced).with_locale(
            &self.strings,
            &self.formats,
            self.direction,
        );
        let id = m.field;
        let item = |label: &str, hint: &str, command: EditCommand| {
            MenuItem::new(label)
                .hint(hint)
                .disabled(!self.can_edit_in(fi, command))
                .on_press_with(move |_, a| a.field_edit(id, command))
        };
        let items = vec![
            item(cx.text(key::EDIT_CUT), "\u{2318}X", EditCommand::Cut),
            item(cx.text(key::EDIT_COPY), "\u{2318}C", EditCommand::Copy),
            item(cx.text(key::EDIT_PASTE), "\u{2318}V", EditCommand::Paste),
            MenuItem::separator(),
            item(
                cx.text(key::EDIT_SELECT_ALL),
                "\u{2318}A",
                EditCommand::SelectAll,
            ),
        ];
        Some(
            menu_at(
                &cx,
                KEY.into(),
                Opens::At(m.at),
                items,
                Rc::new(|_, a| a.close_field_menu()),
            )
            .label(cx.text(key::FIELD_MENU)),
        )
    }

    /// The menu of the field is gone with the field.
    pub(super) fn prune_field_menu(&mut self) {
        if let Some(m) = &self.field_menu
            && self.index_of(m.field).is_none()
        {
            self.field_menu = None;
        }
    }

    /// Does what an item of the menu of a field chose, to that field, which has the focus again.
    pub(super) fn run_field_edit(&mut self, id: NodeId, command: EditCommand) {
        let Some(fi) = self.index_of(id) else { return };
        if self.focus != Some(id) {
            self.set_focus(Some(id), false);
        }
        let composing = self.nodes[fi]
            .field
            .as_deref()
            .is_some_and(|f| f.buf.is_composing());
        if composing {
            return;
        }
        self.field_intent(
            fi,
            match command {
                EditCommand::Undo => Intent::Undo,
                EditCommand::Redo => Intent::Redo,
                EditCommand::Cut => Intent::Cut,
                EditCommand::Copy => Intent::Copy,
                EditCommand::Paste => Intent::Paste,
                EditCommand::SelectAll => Intent::SelectAll,
            },
        );
    }
}
