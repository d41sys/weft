//! Arrow keys, Home, End and type-ahead inside a group made with `El::arrow_nav`.

use weft_platform::KeyEvent;

use super::{ReqKind, Runtime};
use crate::nav::{Nav, TYPE_AHEAD_PAUSE};

impl<S: 'static> Runtime<S> {
    /// The group at `group` was met on the way up from the focus. Moves the focus to another of
    /// its items when the key says so, and returns true then.
    pub(super) fn nav_key(&mut self, group: usize, focus: Option<usize>, ev: &KeyEvent) -> bool {
        let Some(nav) = self.nodes[group].props.nav else {
            return false;
        };
        let m = ev.mods;
        if m.ctrl || m.alt || m.cmd {
            return false;
        }
        let items = self.focus_order_from(group);
        if items.is_empty() {
            return false;
        }
        let at = focus.and_then(|f| items.iter().position(|&i| i == f));
        let last = items.len() - 1;
        let (back, forward) = match nav {
            Nav::Vertical => ("ArrowUp", "ArrowDown"),
            Nav::Horizontal if self.nodes[group].rtl => ("ArrowRight", "ArrowLeft"),
            Nav::Horizontal => ("ArrowLeft", "ArrowRight"),
        };
        let to = match ev.key.as_str() {
            _ if m.shift && ev.key.chars().count() > 1 => return false,
            k if k == forward => at.map_or(0, |p| if p == last { 0 } else { p + 1 }),
            k if k == back => at.map_or(last, |p| if p == 0 { last } else { p - 1 }),
            "Home" => 0,
            "End" => last,
            _ => match self.type_ahead(&items, at, ev) {
                Some(p) => p,
                None => return false,
            },
        };
        let id = self.nodes[items[to]].id;
        self.set_focus(Some(id), true);
        self.request_scroll(ReqKind::IntoNode(id));
        true
    }

    /// The position in `items` of the next whose label starts with what has been typed. Typing
    /// the same letter again goes on to the next item that starts with it.
    fn type_ahead(&mut self, items: &[usize], at: Option<usize>, ev: &KeyEvent) -> Option<usize> {
        let mut chars = ev.key.chars();
        let c = chars.next()?;
        if chars.next().is_some() || c.is_control() {
            return None;
        }
        if self.clock - self.typed.1 > TYPE_AHEAD_PAUSE {
            self.typed.0.clear();
        }
        if c == ' ' && self.typed.0.is_empty() {
            return None;
        }
        self.typed.0.extend(c.to_lowercase());
        self.typed.1 = self.clock;
        let first = self.typed.0.chars().next()?;
        let repeated = self.typed.0.chars().all(|x| x == first);
        let (needle, from) = if repeated {
            (first.to_string(), at.map_or(0, |p| p + 1))
        } else {
            (self.typed.0.clone(), at.unwrap_or(0))
        };
        (0..items.len())
            .map(|k| (from + k) % items.len())
            .find(|&k| {
                self.item_label(items[k])
                    .is_some_and(|l| l.to_lowercase().starts_with(&needle))
            })
    }

    /// What an item is called: its label, or the first text in it.
    fn item_label(&self, i: usize) -> Option<String> {
        let n = &self.nodes[i];
        if let Some(l) = &n.props.label {
            return Some(l.clone());
        }
        if let Some(t) = &n.props.text {
            return Some(t.clone());
        }
        n.children.iter().find_map(|&c| self.item_label(c))
    }
}
