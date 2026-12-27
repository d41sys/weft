//! How the kit draws the menus and the lists of options whose behaviour is the toolkit's
//! ([`weft::menu_with`], [`weft::select_with`], [`weft::options_with`]).

use weft::{Cross, Cx, El, PopupKind, PopupLook, PopupRow, Role, Side, col};

use crate::divider::Divider;
use crate::look::overlay_origin;
use crate::option_row::{OptionHeading, OptionRow, menu_surface};

/// [`OptionRow`]s on the raised surface of a menu, with one light that goes from row to row.
pub(crate) struct KitLook;

impl<S: 'static> PopupLook<S> for KitLook {
    fn surface(&self, cx: &Cx, kind: PopupKind, el: El<S>, rows: El<S>) -> El<S> {
        let list = menu_surface(cx.theme(), el).hover_group().child(rows);
        match kind {
            // A context menu grows from the corner at the pointer.
            PopupKind::Menu | PopupKind::ContextMenu => {
                overlay_origin(cx, list, Side::Bottom, Cross::Start)
            }
            PopupKind::Submenu => overlay_origin(cx, list, Side::End, Cross::Start),
            PopupKind::Select => list,
        }
    }

    fn heading(&self, cx: &Cx, label: &str, lead: bool) -> El<S> {
        OptionHeading::new(label).lead_slot(lead).build(cx)
    }

    fn separator(&self, cx: &Cx) -> El<S> {
        col()
            .pad_xy(0.0, cx.theme().spacing.s1)
            .child(Divider::horizontal().build(cx).role(Role::Separator))
    }

    fn row(&self, cx: &Cx, r: PopupRow<'_>) -> El<S> {
        // The light at rest is on the row whose submenu holds the focus, or on the chosen
        // option; the row under the pointer or the keyboard takes it through the hover group.
        let mut row = OptionRow::new(r.key, r.label)
            .role(r.role)
            .in_menu(true)
            .highlighted(r.lit)
            .lead_slot(r.lead)
            .danger(r.danger)
            .disabled(r.disabled)
            .submenu(r.submenu);
        if let Some(on) = r.checked {
            row = row.check(on);
        }
        if let Some(glyph) = r.icon {
            row = row.icon(glyph.clone());
        }
        if let Some(tag) = r.badge {
            row = row.tag(tag);
        }
        if let Some(words) = r.description {
            row = row.description(words);
        }
        if !r.keys.is_empty() {
            row = row.shortcut(r.keys);
        }
        if let Some(hint) = r.hint {
            row = row.hint(hint);
        }
        row.build(cx)
    }
}
