//! Modules from WorkspaceSwitcher on, and every Block: one doc page per catalog entry. Each file
//! owns the demo state of its pages, gathered here in [`ModulesBState`].

mod agent_chat;
mod agent_primitives;
mod agents;
mod blocks;
mod business;
mod chrome;
mod genui_page;
mod harness_views;
mod studio;

use weft::{Cx, El};
use weft_kit::{Text, TextInk};

use crate::App;

/// The demo state of these pages: `App::modules_blocks.modules_b`.
#[derive(Default)]
pub struct ModulesBState {
    pub business: business::BusinessState,
    pub studio: studio::StudioState,
    pub genui: genui_page::GenUiPageState,
    pub agents: agents::AgentsState,
    pub agent_chat: agent_chat::AgentChatState,
    pub agent_primitives: agent_primitives::AgentPrimitivesState,
    pub chrome: chrome::ChromeState,
    pub harness: harness_views::HarnessState,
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
        "genui-view" => genui_page::genui_view(s, cx),
        "coworker-queue" => agents::coworker_queue(s, cx),
        "reasoning-card" => agents::reasoning_card(s, cx),
        "tool-call-card" => agents::tool_call_card(s, cx),
        "agent-chat" => agent_chat::agent_chat(s, cx),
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
        "trace-timeline" => agent_primitives::trace_timeline(s, cx),
        "stacktrace-view" => agent_primitives::stacktrace_view(s, cx),
        "question-wizard" => agent_primitives::question_wizard(s, cx),
        "suggestion-chips" => agent_primitives::suggestion_chips(s, cx),
        "phased-checklist" => agent_primitives::phased_checklist(s, cx),
        "subagent-row" => agent_primitives::subagent_row(s, cx),
        "agent-telemetry" => harness_views::agent_telemetry(s, cx),
        "attachment-card" => harness_views::attachment_card(s, cx),
        "catalog-picker" => harness_views::catalog_picker(s, cx),
        "prefs-tree" => harness_views::prefs_tree(s, cx),
        "annotated-image" => harness_views::annotated_image(s, cx),
        "doc-comments" => harness_views::doc_comments(s, cx),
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
        _ => return None,
    })
}

/// The slice's state, for handlers: `st(s).business.…`.
fn st(s: &mut App) -> &mut ModulesBState {
    &mut s.modules_blocks.modules_b
}

/// A short paragraph inside a demo (a wizard step's body, a block's slot).
fn words(cx: &Cx, w: &str) -> El<App> {
    Text::new(w).ink(TextInk::Muted).wrap(true).build(cx)
}
