//! One function for each page of the gallery; each returns the body under the page's title.

mod actions;
mod agent_studio;
mod ai_ops;
mod ai_spatial;
mod app_patterns;
mod blocks;
mod chat;
mod commerce_nav;
mod controls;
mod controls_ext;
mod creative;
mod data;
mod data_chat;
mod dataviz;
mod desktop_pro;
mod devtools;
mod display;
mod enterprise;
mod feedback;
mod foundations;
mod inputs;
mod kinetic;
mod media;
mod motion_kit;
mod ops_alarms;
mod patterns;
mod pro;
mod shaders;
mod shell;
mod showcase_blocks;
mod studio;
mod studio_media;
mod systems;
mod tactile;
mod telemetry_deck;
mod templates;
mod tokens_suite;
mod workspace;

pub use actions::{actions, files};
pub use agent_studio::agent_studio;
pub use ai_ops::ai_ops;
pub use ai_spatial::ai_spatial;
pub use app_patterns::app_patterns;
pub use blocks::{blocks, blocks_overlays};
pub use chat::{Msg, chat, conversation, open_find};
pub use commerce_nav::commerce_nav;
pub use controls::controls;
pub use controls_ext::controls_ext;
pub use creative::creative;
pub use data::{DataState, data};
pub use data_chat::data_chat;
pub use dataviz::dataviz;
pub use desktop_pro::desktop_pro;
pub use devtools::devtools;
pub use display::display;
pub use enterprise::{editor_shortcuts, enterprise};
pub use feedback::{feedback, toasts};
pub use foundations::foundations;
pub use inputs::inputs;
pub use kinetic::kinetic;
pub use media::{full_window, media};
pub use motion_kit::motion_kit;
pub use ops_alarms::{ops_alarms, sample_ops_alarms};
pub use patterns::patterns;
pub use pro::pro;
pub use shaders::shaders;
pub use shell::{shell, shell_overlays};
pub use showcase_blocks::showcase_blocks;
pub use studio::studio;
pub use studio_media::{sample_peer_cursors, studio_media, studio_media_overlays};
pub use systems::systems;
pub use tactile::tactile;
pub use telemetry_deck::telemetry_deck;
pub use templates::templates;
pub use tokens_suite::tokens_suite;
pub use workspace::workspace;

use weft::{Color, Cx, El, Role, Theme, col, text};
use weft_kit::{Button, ButtonVariant};

use crate::Kit;

/// Translucent hover veil matching `weft_kit`'s canonical hover treatment across all surfaces.
pub fn hover(t: &Theme) -> Color {
    weft_kit::hover_veil(t)
}

/// The English words of the calendars on these pages.
pub fn en_calendar() -> weft_kit::CalendarLabels {
    weft_kit::CalendarLabels::new(
        [
            "January",
            "February",
            "March",
            "April",
            "May",
            "June",
            "July",
            "August",
            "September",
            "October",
            "November",
            "December",
        ],
        ["Su", "Mo", "Tu", "We", "Th", "Fr", "Sa"],
    )
    .navigation("Previous month", "Next month")
    .today("Today")
    .calendar("Calendar")
    .views(["Month", "Week", "Day", "Agenda"])
    .no_events("Nothing planned")
}

/// How wide a specimen card is.
pub const SPECIMEN_W: f32 = 270.0;

/// A card with a title over `body`: one specimen of a group.
pub fn specimen(t: &Theme, title: &str, body: El<Kit>) -> El<Kit> {
    col()
        .w(SPECIMEN_W)
        .shrink(0.0)
        .pad(t.spacing.s4)
        .gap(t.spacing.s3)
        .fill(t.colors.raised)
        .border(1.0, t.colors.line)
        .radius(t.radii.large)
        .child(
            text(title)
                .role(Role::Heading)
                .font_size(t.text.md.size)
                .weight(t.text.weight.semibold)
                .color(t.colors.text_strong),
        )
        .child(body)
}

/// Canonical full-width raised card panel with title, subtitle, and body used across gallery pages.
pub fn panel(t: &Theme, title: &str, subtitle: &str, body: El<Kit>) -> El<Kit> {
    let c = &t.colors;
    col()
        .w_full()
        .pad(t.spacing.s4)
        .gap(t.spacing.s3)
        .fill(c.raised)
        .border(1.0, c.line)
        .radius(t.radii.large)
        .child(
            col()
                .gap(2.0)
                .child(
                    text(title)
                        .role(Role::Heading)
                        .font_size(t.text.md.size)
                        .weight(t.text.weight.semibold)
                        .color(c.text_strong),
                )
                .child(text(subtitle).font_size(t.text.xs.size).color(c.text_muted)),
        )
        .child(body)
}

/// Single-layer section header for self-carded modules (avoids card-in-card nesting).
pub fn section(t: &Theme, title: &str, subtitle: &str, body: El<Kit>) -> El<Kit> {
    let c = &t.colors;
    col()
        .w_full()
        .gap(t.spacing.s2)
        .child(
            col()
                .gap(2.0)
                .child(
                    text(title)
                        .role(Role::Heading)
                        .font_size(t.text.md.size)
                        .weight(t.text.weight.semibold)
                        .color(c.text_strong),
                )
                .child(text(subtitle).font_size(t.text.xs.size).color(c.text_muted)),
        )
        .child(body)
}

/// A line of what the page last heard from a part, for scripts to read.
pub fn readout(t: &Theme, key: &str, words: String) -> El<Kit> {
    text(words)
        .key(key)
        .font_size(t.text.sm.size)
        .color(t.colors.text_muted)
}

/// A plain button: the kit's outline button, pressed to run `f`.
pub fn button(cx: &Cx, key: &str, label: &str, f: impl Fn(&mut Kit) + 'static) -> El<Kit> {
    Button::new(key, label)
        .variant(ButtonVariant::Outline)
        .on_press(move |s, _| f(s))
        .build(cx)
}

/// A text field in the look of the page's inputs (36 px height, medium radius, single-line focus border).
pub fn input(cx: &Cx, key: &str, field: El<Kit>) -> El<Kit> {
    let t = cx.theme();
    let c = &t.colors;
    let focused = cx.is_focused(key);
    let rest_border = if t.scheme.is_dark() {
        c.text_faint
    } else {
        c.line_strong
    };
    field
        .h(36.0)
        .pad_xy(t.spacing.s3, 0.0)
        .fill(c.raised)
        .border(1.0, if focused { c.accent } else { rest_border })
        .hover_border(if focused { c.accent } else { c.text_muted })
        .focus_ring(Color::TRANSPARENT)
        .radius(t.radii.medium)
        .font_size((t.text.sm.size - 1.0).max(11.0))
        .color(c.text_strong)
}
