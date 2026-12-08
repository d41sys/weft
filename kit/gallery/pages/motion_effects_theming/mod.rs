//! The pages of Scrolling, Motion, Theming, Behaviour and Effects: one doc page per catalog entry of these groups. Only this directory
//! and `kit/scripts/motion_effects_theming-*.weft` (with their goldens) are edited by the agent of these groups.

mod behaviour;
mod effects;
mod effects_ambient;
mod motion;
mod scrolling;
mod theming;

use weft::{Align, Builtin, Cx, El, Runtime, Shortcuts, col, wrap_row};
use weft_kit::{Button, ButtonSize, ButtonVariant, Text, TextInk, TypeSize};

use crate::App;

/// The demo models of these pages: `App::motion_effects_theming`. A page binds a part to one with
/// `|s: &mut App| &mut s.motion_effects_theming.<field>`.
#[derive(Default)]
pub struct State {
    pub scrolling: scrolling::Scrolling,
    pub motion: motion::Motion,
    pub theming: theming::Theming,
    pub behaviour: behaviour::Behaviour,
    pub effects: effects::Effects,
    pub ambient: effects_ambient::Ambient,
}

/// The doc page of the entry `id`, or `None` while it is not built (the shell shows the
/// "not built yet" page).
pub fn page(id: &str, s: &App, cx: &Cx) -> Option<El<App>> {
    Some(match id {
        "scroller" => scrolling::scroller(s, cx),
        "carousel" => scrolling::carousel(s, cx),
        "marquee" => scrolling::marquee(s, cx),
        "infinite-scroll" => scrolling::infinite_scroll(s, cx),
        "scroll-lock" => scrolling::scroll_lock(s, cx),
        "scroll-bar" => scrolling::scroll_bar(s, cx),
        "scroll-progress" => scrolling::scroll_progress(s, cx),
        "animation" => motion::animation(s, cx),
        "reveal-fx" => motion::reveal_fx(s, cx),
        "scrubber" => motion::scrubber(s, cx),
        "card-stack" => motion::card_stack(s, cx),
        "card-folder" => motion::card_folder(s, cx),
        "dynamic-island" => motion::dynamic_island(s, cx),
        "orbit-diagram" => motion::orbit_diagram(s, cx),
        "drilldown-panel" => motion::drilldown_panel(s, cx),
        "expandable-toolbar" => motion::expandable_toolbar(s, cx),
        "rolling-text" => motion::rolling_text(s, cx),
        "theme-switcher" => theming::theme_switcher(s, cx),
        "style-panel" => theming::style_panel(s, cx),
        "style-overlay" => theming::style_overlay(s, cx),
        "setting" => theming::setting(s, cx),
        "data-theme-provider" => theming::data_theme_provider(s, cx),
        "focus-trap" => behaviour::focus_trap(s, cx),
        "arrow-navigation" => behaviour::arrow_navigation(s, cx),
        "visually-hidden" => behaviour::visually_hidden(s, cx),
        "count-fx" => effects::count_fx(s, cx),
        "countdown-fx" => effects::countdown_fx(s, cx),
        "flip-fx" => effects::flip_fx(s, cx),
        "glitch-fx" => effects::glitch_fx(s, cx),
        "holo-fx" => effects::holo_fx(s, cx),
        "letter-fx" => effects::letter_fx(s, cx),
        "shine-fx" => effects::shine_fx(s, cx),
        "tilt-fx" => effects::tilt_fx(s, cx),
        "type-fx" => effects::type_fx(s, cx),
        "border-beam-card" => effects::border_beam_card(s, cx),
        "interactive-grid" => effects::interactive_grid(s, cx),
        "effect" => effects_ambient::effect(s, cx),
        "blob-fx" => effects_ambient::blob_fx(s, cx),
        "celebration-fx" => effects_ambient::celebration_fx(s, cx),
        "gradient-fx" => effects_ambient::gradient_fx(s, cx),
        "matrix-fx" => effects_ambient::matrix_fx(s, cx),
        "particle-fx" => effects_ambient::particle_fx(s, cx),
        "weather-fx" => effects_ambient::weather_fx(s, cx),
        "shader-backdrop" => effects_ambient::shader_backdrop(s, cx),
        "animated-beam" => effects_ambient::animated_beam(s, cx),
        "shader-studio" => effects_ambient::shader_studio(s, cx),
        _ => return None,
    })
}

/// What the page of `id` puts over the window: dialogs, sheets, toasts.
pub fn overlays(id: &str, s: &App, cx: &Cx) -> Vec<El<App>> {
    match id {
        "style-overlay" => theming::overlays(s, cx),
        _ => Vec::new(),
    }
}

/// Adds these pages' shortcuts.
pub fn shortcuts(keys: Shortcuts<App>) -> Shortcuts<App> {
    keys
}

/// Sets the runtime's hooks these pages need.
pub fn setup(rt: &mut Runtime<App>) {
    let _ = rt;
}

/// A demo over the row of controls that drive it.
fn staged(cx: &Cx, demo: El<App>, controls: impl IntoIterator<Item = El<App>>) -> El<App> {
    let t = cx.theme();
    col()
        .w_full()
        .gap(t.spacing.s3)
        .child(demo)
        .child(controls_row(cx, controls))
}

/// A wrapping row of the controls under a demo.
fn controls_row(cx: &Cx, controls: impl IntoIterator<Item = El<App>>) -> El<App> {
    wrap_row()
        .w_full()
        .align(Align::Center)
        .gap(cx.theme().spacing.s2)
        .children(controls)
}

/// A small secondary button that drives a demo.
fn action(key: impl Into<String>, label: impl Into<String>) -> Button<App> {
    Button::new(key.into(), label)
        .size(ButtonSize::Small)
        .variant(ButtonVariant::Secondary)
}

/// "Replay": starts an effect's clock again from zero.
fn replay(key: impl Into<String>) -> Button<App> {
    action(key, "Replay").icon(Builtin::RotateCcw)
}

/// "Pause" while `playing`, "Play" while paused.
fn play_pause(key: impl Into<String>, playing: bool) -> Button<App> {
    if playing {
        action(key, "Pause").icon(Builtin::Pause)
    } else {
        action(key, "Play").icon(Builtin::Play)
    }
}

/// A line that reads back what a demo did, keyed for scripts.
fn readout(cx: &Cx, key: &str, words: impl Into<String>) -> El<App> {
    Text::new(words)
        .size(TypeSize::Xs)
        .ink(TextInk::Muted)
        .mono(true)
        .build(cx)
        .key(key.to_string())
}
