//! Context menus: a secondary click, the Menu key and Shift+F10 ask the element under the pointer
//! or the focus for its menu (`El::on_context_menu`). What has no handler of its own gets the
//! menu of its kind, which the runtime keeps open itself: a text field's (the spelling
//! suggestions for the word it is on, then Cut, Copy, Paste and Select All), a link's (Open
//! Link, Copy Link), a picture's (Copy Image, Save Image) and selected text's (Copy, what the
//! element it is in adds with `El::selection_action`, and Look Up and Share where the system has
//! them).

use std::ops::Range;
use std::rc::Rc;

use weft_base::Point;
use weft_platform::EditCommand;

use super::RuntimeCore;
use crate::cx::Cx;
use crate::el::{ContextEvent, KeyEvent, RawEl};
use crate::field::Intent;
use crate::image::Picture;
use crate::keep::NodeId;
use crate::popup::{MenuAt, PlainLook, RawMenuItem, menu_el};
use crate::rich::LinkHandler;
use crate::strings::key;
use crate::trace::Why;

/// The key of the overlay of the menu of a field: there is one at a time.
const FIELD_KEY: &str = "weft-field-menu";

/// The key of the overlay of the menu of a link, a picture or selected text.
const OTHER_KEY: &str = "weft-context-menu";

/// How many spelling suggestions a field's menu shows at most.
const SUGGESTIONS: usize = 5;

/// How many letters of the selected text the Look Up item quotes.
const QUOTED: usize = 24;

/// What an automatic menu is for.
pub(super) enum Target {
    /// A text field, the word under the point that is misspelled (where the field keeps its
    /// text), and what the checker suggests for it.
    Field {
        id: NodeId,
        word: Option<Range<usize>>,
        suggestions: Vec<String>,
    },
    /// A link: its address, and what the paragraph does with a press on a link.
    Link {
        url: String,
        open: LinkHandler,
    },
    Picture(Picture),
    /// Selected text outside a field, and the element whose `selection_action` is for it, with
    /// the name of that.
    Text {
        text: String,
        action: Option<(NodeId, String)>,
    },
}

/// The menu the runtime opened, and where.
pub(super) struct AutoMenu {
    pub(super) target: Target,
    pub(super) at: Point,
}

impl AutoMenu {
    /// The field the menu is for, when it is for one.
    pub(super) fn field(&self) -> Option<NodeId> {
        match &self.target {
            Target::Field { id, .. } => Some(*id),
            _ => None,
        }
    }

    /// The element whose `selection_action` the menu has.
    pub(super) fn action_of(&self) -> Option<NodeId> {
        match &self.target {
            Target::Text { action, .. } => action.as_ref().map(|(id, _)| *id),
            _ => None,
        }
    }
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

impl RuntimeCore {
    /// A secondary click at `(x, y)` (the right button, or Ctrl and the primary button): a
    /// press outside an open overlay closes it and goes no further; otherwise the focusable
    /// element under the point takes the focus and the innermost element with
    /// `on_context_menu` is asked for its menu. A text field that has no such element around
    /// it opens its menu of Cut, Copy, Paste and Select All, after the caret has gone to the
    /// point when the point is outside the selection. Selected text under the point opens its own
    /// menu when an element nearer to it than any handler adds an item to that
    /// (`selection_action`). True when a handler ran or a menu opened.
    pub fn context_click(&mut self, x: f32, y: f32) -> bool {
        self.note(Why::Input);
        if self.inspect_press(weft_base::Point::new(x, y)) {
            return true;
        }
        let done = self.secondary(x, y);
        self.settle_focus();
        done
    }

    fn resolve_path(&self, ids: &[NodeId]) -> Vec<usize> {
        ids.iter().filter_map(|&id| self.index_of(id)).collect()
    }

    fn secondary(&mut self, x: f32, y: f32) -> bool {
        self.ensure_layout();
        let p = Point::new(x, y);
        self.pointer = Some(p);
        let mut path = self.path_at(p);
        let mut path_ids: Vec<NodeId> = path
            .iter()
            .filter_map(|&i| self.nodes.get(i).map(|n| n.id))
            .collect();
        self.set_hover(&path);
        path = self.resolve_path(&path_ids);
        self.tip_hide();
        self.keyboard = false;
        if let Some(o) = self.top_overlay()
            && !self.in_top(&path, o)
        {
            self.press = None;
            if !self.dismiss_outside(p) {
                return false;
            }
            self.ensure_layout();
            path = self.path_at(p);
            path_ids = path
                .iter()
                .filter_map(|&i| self.nodes.get(i).map(|n| n.id))
                .collect();
            self.set_hover(&path);
            path = self.resolve_path(&path_ids);
            if let Some(o) = self.top_overlay()
                && !self.in_top(&path, o)
            {
                return false;
            }
        }
        self.dismiss_quiet(&path);
        // What a handler asked that needs a layout is done here, where the path is found again.
        self.settle_focus();
        path = self.resolve_path(&path_ids);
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
            self.settle_focus();
            path = self.resolve_path(&path_ids);
            if path.iter().any(|&i| self.nodes[i].props.disabled) {
                return false;
            }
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
        // Selected text an element adds an item for, nearer than any handler.
        if let action @ Some(_) = self.selection_action_over(&path)
            && let Some(text) = self.selection_under(&path, p)
        {
            self.open_auto_menu(Target::Text { text, action }, p);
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
            return self.open_other_menu(&path, p);
        };
        let id = self.nodes[fi].id;
        if self.cancel_composition(fi) {
            // The click is on the text as it is without what was being composed.
            self.ensure_layout();
        }
        let Some(fi) = self.index_of(id) else {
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
        self.open_field_menu(fi, p, off);
        true
    }

    /// The menu of a link, a picture or selected text under `p`, when there is one: selected
    /// text first (a person who selected words and asks for a menu on them wants to copy them),
    /// then a link, then a picture.
    fn open_other_menu(&mut self, path: &[usize], p: Point) -> bool {
        let target = if let Some(text) = self.selection_under(path, p) {
            Target::Text { text, action: None }
        } else if let Some(t) = self.link_target(path.iter().rev().copied()) {
            t
        } else if let Some(t) = self.picture_target(path.iter().rev().copied()) {
            t
        } else {
            return false;
        };
        self.open_auto_menu(target, p);
        true
    }

    /// The selection, when `p` is on text that it covers.
    fn selection_under(&self, path: &[usize], p: Point) -> Option<String> {
        let flags = self.flags();
        let i = path
            .iter()
            .rev()
            .copied()
            .find(|&i| flags.unit[i] && self.nodes[i].text.is_some())?;
        let covered = self.nodes[i].selected.clone()?;
        let at = self.offset_in(i, p);
        if at < covered.start || at > covered.end {
            return None;
        }
        self.selection_string(false).filter(|t| !t.is_empty())
    }

    /// The link of the first of `nodes` that is one.
    fn link_target(&self, mut nodes: impl Iterator<Item = usize>) -> Option<Target> {
        let i = nodes.find(|&i| self.nodes[i].props.link.is_some())?;
        let n = &self.nodes[i].props;
        Some(Target::Link {
            url: n.link.as_ref()?.url.clone(),
            open: n.on_link.clone().unwrap_or(LinkHandler::Open),
        })
    }

    /// The picture of the first of `nodes` that shows one.
    fn picture_target(&self, mut nodes: impl Iterator<Item = usize>) -> Option<Target> {
        let i = nodes.find(|&i| self.nodes[i].props.image.is_some())?;
        let spec = self.nodes[i].props.image.as_deref()?;
        Some(Target::Picture(spec.picture.clone()))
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
        if self.nodes[f].props.disabled {
            return false;
        }
        if self.nodes[f].field.is_none() {
            let nodes = [f];
            let target = self
                .link_target(nodes.iter().copied())
                .or_else(|| self.picture_target(nodes.iter().copied()));
            return match target {
                Some(t) => {
                    self.open_auto_menu(t, at);
                    true
                }
                None => false,
            };
        }
        let focus_id = self.nodes[f].id;
        if let Some(c) = self.ime_cursor_rect() {
            at = Point::new(c.x, c.bottom());
        }
        let Some(f) = self.index_of(focus_id) else {
            return false;
        };
        let head = self.nodes[f]
            .field
            .as_deref()
            .map_or(0, |st| st.buf.selection().end);
        self.open_field_menu(f, at, head);
        true
    }

    /// Opens the menu of field `fi` at `at`, for the word the checker finds wrong at `caret` (a
    /// byte of the text), if there is one.
    fn open_field_menu(&mut self, fi: usize, at: Point, caret: usize) {
        let (word, suggestions) = self.suggestions_in(fi, caret);
        self.open_auto_menu(
            Target::Field {
                id: self.nodes[fi].id,
                word,
                suggestions,
            },
            at,
        );
    }

    /// The word of field `fi` the checker finds wrong at `caret`, and what it suggests for it,
    /// best first. The checker is asked here, for the one word: it is the moment a person asks.
    fn suggestions_in(&self, fi: usize, caret: usize) -> (Option<Range<usize>>, Vec<String>) {
        let Some(svc) = &self.spell else {
            return (None, Vec::new());
        };
        let (Some(st), Some(props)) = (
            self.nodes[fi].field.as_deref(),
            self.nodes[fi].props.field.as_deref(),
        ) else {
            return (None, Vec::new());
        };
        if props.read_only || self.nodes[fi].props.key.is_none() {
            return (None, Vec::new());
        }
        let Some(word) = st.spell.at(&st.buf, caret) else {
            return (None, Vec::new());
        };
        let mut found = svc
            .speller
            .suggest(&st.buf.text()[word.clone()], &props.spell_lang);
        found.truncate(SUGGESTIONS);
        (Some(word), found)
    }

    fn open_auto_menu(&mut self, target: Target, at: Point) {
        self.auto_menu = Some(AutoMenu { target, at });
        self.state_changed();
    }

    pub(super) fn close_auto_menu(&mut self) {
        if self.auto_menu.take().is_some() {
            self.state_changed();
        }
    }

    /// Whether the menu of a text field is open.
    pub fn field_menu_open(&self) -> bool {
        self.auto_menu.as_ref().is_some_and(|m| m.field().is_some())
    }

    /// Whether a menu the runtime opened is open: for a text field, a link, a picture or
    /// selected text.
    pub fn context_menu_open(&self) -> bool {
        self.auto_menu.is_some()
    }

    /// The overlay of the menu the runtime opened, while it is open.
    pub(super) fn auto_menu_el(&self) -> Option<RawEl> {
        let m = self.auto_menu.as_ref()?;
        let cx = Cx::new(&self.theme, self.size, self.scale, self.reduced).with_locale(
            &self.strings,
            &self.formats,
            self.direction,
        );
        let (menu_key, name, items) = match &m.target {
            Target::Field {
                id,
                word,
                suggestions,
            } => (
                FIELD_KEY,
                key::FIELD_MENU,
                self.field_items(&cx, *id, word.as_ref(), suggestions)?,
            ),
            Target::Link { url, open } => (OTHER_KEY, key::LINK_MENU, link_items(&cx, url, open)),
            Target::Picture(picture) => (OTHER_KEY, key::IMAGE, picture_items(&cx, picture)),
            Target::Text { text, action } => (
                OTHER_KEY,
                key::TEXT_MENU,
                self.text_items(&cx, text, action.as_ref()),
            ),
        };
        let mut raw = menu_el::<()>(
            &cx,
            &PlainLook,
            menu_key.into(),
            MenuAt::Point(m.at),
            items,
            Rc::new(|_, a| a.close_context_menu()),
        )
        .into_raw();
        raw.props.label = Some(cx.text(name).to_string());
        Some(raw)
    }

    /// The items of a field's menu: what the checker suggests for the word the menu was asked
    /// on, then Cut, Copy, Paste and Select All.
    fn field_items(
        &self,
        cx: &Cx,
        id: NodeId,
        word: Option<&Range<usize>>,
        suggestions: &[String],
    ) -> Option<Vec<RawMenuItem>> {
        let fi = self.index_of(id)?;
        let item = |label: &str, hint: &str, command: EditCommand| {
            RawMenuItem::new(label)
                .hint(hint)
                .disabled(!self.can_edit_in(fi, command))
                .on_press_raw(Rc::new(move |_, a| a.field_edit(id, command)))
        };
        let mut items = Vec::new();
        if let (Some(word), Some(field)) = (word, self.nodes[fi].props.key.clone()) {
            if suggestions.is_empty() {
                items.push(RawMenuItem::new(cx.text(key::SPELL_NONE)).disabled(true));
            }
            for s in suggestions {
                let (field, word, s) = (field.clone(), word.clone(), s.clone());
                items.push(
                    RawMenuItem::new(s.clone()).on_press_raw(Rc::new(move |_, a| {
                        a.replace_word(field.clone(), word.clone(), s.clone());
                    })),
                );
            }
            items.push(RawMenuItem::separator());
        }
        items.extend([
            item(cx.text(key::EDIT_CUT), "\u{2318}X", EditCommand::Cut),
            item(cx.text(key::EDIT_COPY), "\u{2318}C", EditCommand::Copy),
            item(cx.text(key::EDIT_PASTE), "\u{2318}V", EditCommand::Paste),
            RawMenuItem::separator(),
            item(
                cx.text(key::EDIT_SELECT_ALL),
                "\u{2318}A",
                EditCommand::SelectAll,
            ),
        ]);
        Some(items)
    }

    /// The items of the menu of selected text: Copy, the one of the element `action`, and, where
    /// the system has them, Look Up and Share.
    fn text_items(
        &self,
        cx: &Cx,
        text: &str,
        action: Option<&(NodeId, String)>,
    ) -> Vec<RawMenuItem> {
        let mut items = vec![
            RawMenuItem::new(cx.text(key::EDIT_COPY))
                .on_press_raw(Rc::new(|_, a| a.copy_selection())),
        ];
        if let Some((id, label)) = action {
            let id = *id;
            items.push(
                RawMenuItem::new(label.as_str())
                    .on_press_raw(Rc::new(move |_, a| a.run_selection_action(id))),
            );
        }
        let (look_up, share) = self.text_services();
        if look_up || share {
            items.push(RawMenuItem::separator());
        }
        if look_up {
            let mut quoted: String = text.trim().chars().take(QUOTED).collect();
            if text.trim().chars().count() > QUOTED {
                quoted.push('\u{2026}');
            }
            let owned = text.to_string();
            items.push(
                RawMenuItem::new(cx.format(key::LOOK_UP, &[("text", &quoted)]))
                    .on_press_raw(Rc::new(move |_, a| a.look_up(owned.clone()))),
            );
        }
        if share {
            let owned = text.to_string();
            items.push(
                RawMenuItem::new(cx.text(key::SHARE))
                    .on_press_raw(Rc::new(move |_, a| a.share(owned.clone()))),
            );
        }
        items
    }

    /// What the system can do with selected text: look it up, share it.
    fn text_services(&self) -> (bool, bool) {
        if self.system_files {
            (weft_platform::can_look_up(), weft_platform::can_share())
        } else {
            // With no window the requests are kept, to be looked at.
            (true, true)
        }
    }

    /// The menu of the field is gone with the field.
    pub(super) fn prune_auto_menu(&mut self) {
        if let Some(Target::Field { id, .. }) = self.auto_menu.as_ref().map(|m| &m.target)
            && self.index_of(*id).is_none()
        {
            self.auto_menu = None;
        }
    }

    /// Does what an item of the menu of a field chose, to that field, which has the focus again.
    pub(super) fn run_field_edit(&mut self, id: NodeId, command: EditCommand) {
        if self.index_of(id).is_none() {
            return;
        }
        if self.focus != Some(id) {
            self.set_focus(Some(id), false);
        }
        let Some(fi) = self.index_of(id) else { return };
        let Some(field) = self.nodes[fi].field.as_deref() else {
            return;
        };
        if field.buf.is_composing() {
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

/// The items of the menu of a link: Open Link, which does what a press on the link does (the
/// paragraph's `on_link`, else [`Act::open_link`](crate::Act::open_link)), and Copy Link.
fn link_items(cx: &Cx, url: &str, open: &LinkHandler) -> Vec<RawMenuItem> {
    let (to_open, to_copy) = (url.to_string(), url.to_string());
    let handler = open.clone();
    vec![
        RawMenuItem::new(cx.text(key::OPEN_LINK))
            .disabled(!open.takes(url))
            .on_press_raw(Rc::new(move |s, a| handler.run(s, a, &to_open))),
        RawMenuItem::new(cx.text(key::COPY_LINK))
            .on_press_raw(Rc::new(move |_, a| a.copy(to_copy.clone()))),
    ]
}

/// The items of the menu of a picture: Copy Image and Save Image.
fn picture_items(cx: &Cx, picture: &Picture) -> Vec<RawMenuItem> {
    let (to_copy, to_save) = (picture.clone(), picture.clone());
    vec![
        RawMenuItem::new(cx.text(key::COPY_IMAGE))
            .on_press_raw(Rc::new(move |_, a| a.copy_picture(&to_copy))),
        RawMenuItem::new(cx.text(key::SAVE_IMAGE))
            .on_press_raw(Rc::new(move |_, a| a.save_picture(&to_save))),
    ]
}
