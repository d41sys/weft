//! Modules from WorkspaceSwitcher on, and every Block: one doc page per catalog entry. Each file
//! owns the demo state of its pages, gathered here in [`ModulesBState`].

mod agents;
mod blocks;
mod business;
mod chrome;
mod studio;

use weft::{Align, Cx, El, col, wrap_row};
use weft_kit::{Text, TextInk, TypeSize};

use crate::App;

/// The demo state of these pages: `App::modules_blocks.modules_b`.
#[derive(Default)]
pub struct ModulesBState {
    pub business: business::BusinessState,
    pub studio: studio::StudioState,
    pub agents: agents::AgentsState,
    pub chrome: chrome::ChromeState,
    pub blocks: blocks::BlocksState,
}

/// The doc page of the entry `id`, or `None` for an id of another slice.
pub fn page(id: &str, s: &App, cx: &Cx) -> Option<El<App>> {
    Some(match id {
        "workspace-switcher" => business::workspace_switcher(s, cx),
        "changelog-feed" => business::changelog_feed(s, cx),
        "wizard" => business::wizard(s, cx),
        "questionnaire" => business::questionnaire(s, cx),
        "query-builder" => business::query_builder(s, cx),
        "cron-builder" => business::cron_builder(s, cx),
        "equalizer" => business::equalizer(s, cx),
        "payment-method-card" => business::payment_method_card(s, cx),
        "team-roster" => business::team_roster(s, cx),
        "feature-matrix" => business::feature_matrix(s, cx),
        "pricing-table" => business::pricing_table(s, cx),
        "notification-center" => business::notification_center(s, cx),
        "comment-thread" => business::comment_thread(s, cx),
        "hotkey-sheet" => studio::hotkey_sheet(s, cx),
        "zoom-pan" => studio::zoom_pan(s, cx),
        "waveform" => studio::waveform(s, cx),
        "peer-cursor" => studio::peer_cursor(s, cx),
        "plan-annotator" => studio::plan_annotator(s, cx),
        "prototype-pin-stage" => studio::prototype_pin_stage(s, cx),
        "gen-ui-renderer" => studio::gen_ui_renderer(s, cx),
        "coworker-queue" => agents::coworker_queue(s, cx),
        "reasoning-card" => agents::reasoning_card(s, cx),
        "tool-call-card" => agents::tool_call_card(s, cx),
        "source-citation" => agents::source_citation(s, cx),
        "inline-citation-card" => agents::inline_citation_card(s, cx),
        "agent-handoff-card" => agents::agent_handoff_card(s, cx),
        "agent-fleet" => agents::agent_fleet(s, cx),
        "autonomy-dial" => agents::autonomy_dial(s, cx),
        "checkpoint-bar" => agents::checkpoint_bar(s, cx),
        "test-results-panel" => agents::test_results_panel(s, cx),
        "prompt-grid" => agents::prompt_grid(s, cx),
        "mcp-catalog-card" => agents::mcp_catalog_card(s, cx),
        "transaction-ledger" => chrome::transaction_ledger(s, cx),
        "status-bar" => chrome::status_bar(s, cx),
        "window-titlebar" => chrome::window_titlebar(s, cx),
        "settings-blocks" => chrome::settings_blocks(s, cx),
        "hero-section" => blocks::hero_section(s, cx),
        "cta-banner" => blocks::cta_banner(s, cx),
        "family-footer" => blocks::family_footer(s, cx),
        "testimonial-grid" => blocks::testimonial_grid(s, cx),
        "split-showcase" => blocks::split_showcase(s, cx),
        "resource-directory" => blocks::resource_directory(s, cx),
        "slide-deck-preview" => blocks::slide_deck_preview(s, cx),
        "bento-grid" => blocks::bento_grid(s, cx),
        "auth-card" => blocks::auth_card(s, cx),
        "dashboard-block" => blocks::dashboard_block(s, cx),
        "onboarding-block" => blocks::onboarding_block(s, cx),
        "settings-page-block" => blocks::settings_page_block(s, cx),
        "ai-workspace-block" => blocks::ai_workspace_block(s, cx),
        _ => return None,
    })
}

/// The slice's state, for handlers: `st(s).business.…`.
fn st(s: &mut App) -> &mut ModulesBState {
    &mut s.modules_blocks.modules_b
}

/// A line under a demo that says what the component last told the app, keyed for the scripts.
fn readout(cx: &Cx, key: &str, words: impl Into<String>) -> El<App> {
    Text::new(words)
        .size(TypeSize::Sm)
        .ink(TextInk::Muted)
        .build(cx)
        .key(key)
}

/// Demos one under another.
fn stack(cx: &Cx, items: impl IntoIterator<Item = El<App>>) -> El<App> {
    col().w_full().gap(cx.theme().spacing.s3).children(items)
}

/// Demos side by side, wrapping when the row is full.
fn line(cx: &Cx, items: impl IntoIterator<Item = El<App>>) -> El<App> {
    let t = cx.theme();
    wrap_row()
        .w_full()
        .align(Align::Start)
        .gap(t.spacing.s4)
        .line_gap(t.spacing.s3)
        .children(items)
}

/// A short paragraph inside a demo (a wizard step's body, a block's slot).
fn words(cx: &Cx, w: &str) -> El<App> {
    Text::new(w).ink(TextInk::Muted).wrap(true).build(cx)
}
