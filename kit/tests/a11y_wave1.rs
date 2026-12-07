//! Behavioral WAI-ARIA APG roles, states, controls relations, and keyboard navigation tests
//! for `ai_ops`, `motion_kit`, and `commerce_nav` (Issue #212).

#![forbid(unsafe_code)]

mod common;

use common::{focused, has, key, list, node};
use weft::{Builtin, Cx, El, Runtime, col};
use weft_kit::{
    AutonomyDial, AutonomyLevel, CheckpointBar, CheckpointEntry, CitationSource, CodeTabItem,
    CodeTabs, ExpandableToolbar, FeatureMatrix, FeedbackMood, InlineCitationCard, MatrixCell,
    MatrixRow, MatrixTier, MultiViewSheet, NavMenuLink, NavMenuSection, NavigationMenu,
    PaymentMethodCard, PopoverForm, PopoverFormState, SavedCard, SheetAction, SheetView,
    StackFrame, TestCaseEntry, TestCaseStatus, TestResultsPanel, ToolbarSection,
};

struct Ui {
    autonomy: AutonomyLevel,
    checkpoint: String,
    expanded_test: Option<String>,
    citation: usize,
    code_tab: usize,
    toolbar_open: Option<usize>,
    popover_state: PopoverFormState,
    sheet_depth: usize,
    nav_open: Option<usize>,
    default_card: String,
    tier: usize,
}

impl Ui {
    fn new() -> Self {
        Self {
            autonomy: AutonomyLevel::SafeEdits,
            checkpoint: "cp-1".into(),
            expanded_test: None,
            citation: 0,
            code_tab: 0,
            toolbar_open: None,
            popover_state: PopoverFormState::Closed,
            sheet_depth: 1,
            nav_open: None,
            default_card: "pm-visa".into(),
            tier: 1,
        }
    }
}

fn view(s: &Ui, cx: &Cx) -> El<Ui> {
    let sheet_view = if s.sheet_depth == 0 {
        SheetView::new(
            "root",
            "Root",
            "Top level",
            [SheetAction::new(
                "sec",
                "Security",
                "Keys",
                Builtin::Shield,
                true,
            )],
        )
    } else {
        SheetView::new(
            "sec",
            "Security",
            "Hardware keys",
            [SheetAction::new(
                "touch",
                "Touch ID",
                "Active",
                Builtin::KeyRound,
                false,
            )],
        )
    };

    col()
        .key("root")
        .w(800.0)
        .gap(12.0)
        .child(
            AutonomyDial::new("auto", s.autonomy)
                .on_change(|s: &mut Ui, _, lvl| s.autonomy = lvl)
                .build(cx),
        )
        .child(
            CheckpointBar::new(
                "cp",
                [
                    CheckpointEntry::new("cp-1", "r1", "Init", "10m", 1, 10, 0),
                    CheckpointEntry::new("cp-2", "r2", "Tokens", "5m", 2, 24, 3),
                    CheckpointEntry::new("cp-3", "r3", "Tests", "1m", 3, 40, 2),
                ],
                s.checkpoint.clone(),
            )
            .on_select(|s: &mut Ui, _, id| s.checkpoint = id)
            .build(cx),
        )
        .child(
            TestResultsPanel::new(
                "tests",
                "kit suite",
                [
                    TestCaseEntry::new("t-pass", "layout::basic", TestCaseStatus::Passed, 4),
                    TestCaseEntry::new("t-fail", "layout::wrap", TestCaseStatus::Failed, 18)
                        .with_failure(
                            "assertion failed: width <= 800",
                            [StackFrame::new("wrap_row", "core/src/layout.rs:42")],
                        ),
                ],
                None,
            )
            .expanded(s.expanded_test.clone())
            .on_toggle(|s: &mut Ui, _, id| {
                if s.expanded_test.as_deref() == Some(id.as_str()) {
                    s.expanded_test = None;
                } else {
                    s.expanded_test = Some(id);
                }
            })
            .build(cx),
        )
        .child(
            InlineCitationCard::new(
                "cite",
                "Retained layout keeps idle CPU at 0 Hz.",
                [
                    CitationSource::new("Arch", "docs.weft.dev", "Retained tree", "2026"),
                    CitationSource::new("WCAG", "w3.org", "Contrast ratios", "2025"),
                    CitationSource::new("Metal", "apple.com", "Pipeline cache", "2026"),
                ],
                s.citation,
            )
            .on_select(|s: &mut Ui, _, idx| s.citation = idx)
            .build(cx),
        )
        .child(
            CodeTabs::new(
                "code",
                [
                    CodeTabItem::new("Rust", "rust", "let x = 1;"),
                    CodeTabItem::new("Cargo", "toml", "[package]"),
                    CodeTabItem::new("Shell", "bash", "cargo test"),
                ],
                s.code_tab,
            )
            .on_select(|s: &mut Ui, _, idx| s.code_tab = idx)
            .build(cx),
        )
        .child(
            ExpandableToolbar::new(
                "bar",
                [
                    ToolbarSection::new("Search", Builtin::Search, "Jump to symbols", ["Find"]),
                    ToolbarSection::new("Layout", Builtin::Blocks, "Split panes", ["Split"]),
                    ToolbarSection::new("Share", Builtin::Send, "Export link", ["Copy"]),
                ],
                s.toolbar_open,
            )
            .on_toggle(|s: &mut Ui, _, idx| s.toolbar_open = idx)
            .build(cx),
        )
        .child(
            PopoverForm::new(
                "pop",
                "Send feedback",
                s.popover_state,
                FeedbackMood::Helpful,
                "Looks crisp.",
            )
            .on_state(|s: &mut Ui, _, st| s.popover_state = st)
            .build(cx),
        )
        .child(
            MultiViewSheet::new("sheet", sheet_view, s.sheet_depth)
                .on_back(|s: &mut Ui, _| s.sheet_depth = s.sheet_depth.saturating_sub(1))
                .build(cx),
        )
        .child(
            NavigationMenu::new(
                "nav",
                [
                    NavMenuSection::new(
                        "Platform",
                        "Engine",
                        "GPU rendering",
                        [NavMenuLink::new("kit", "Kit", "Controls", Builtin::Blocks)],
                    ),
                    NavMenuSection::new(
                        "Developers",
                        "SDK",
                        "Typed Rust",
                        [NavMenuLink::new(
                            "docs",
                            "Docs",
                            "API reference",
                            Builtin::BookOpen,
                        )],
                    ),
                    NavMenuSection::new(
                        "Company",
                        "Craft",
                        "Desktop speed",
                        [NavMenuLink::new(
                            "sec",
                            "Security",
                            "Memory safety",
                            Builtin::Shield,
                        )],
                    ),
                ],
                s.nav_open,
            )
            .on_open(|s: &mut Ui, _, idx| s.nav_open = idx)
            .build(cx),
        )
        .child(
            PaymentMethodCard::new(
                "pay",
                [
                    SavedCard::new("pm-visa", "Visa", "4242", "08/28", "Infra"),
                    SavedCard::new("pm-mc", "Mastercard", "8819", "11/27", "Design"),
                    SavedCard::new("pm-amex", "Amex", "1004", "04/29", "Research"),
                ],
                s.default_card.clone(),
                false,
            )
            .on_select(|s: &mut Ui, _, id| s.default_card = id)
            .build(cx),
        )
        .child(
            FeatureMatrix::new(
                "matrix",
                [
                    MatrixTier::new("Starter", "$0", false),
                    MatrixTier::new("Growth", "$49", true),
                    MatrixTier::new("Enterprise", "Custom", false),
                ],
                [MatrixRow::new(
                    "Snapshots",
                    [
                        MatrixCell::Text("25".into()),
                        MatrixCell::Included,
                        MatrixCell::Included,
                    ],
                )],
                s.tier,
            )
            .on_select_tier(|s: &mut Ui, _, idx| s.tier = idx)
            .build(cx),
        )
}

fn runtime() -> Runtime<Ui> {
    let mut rt = Runtime::new(Ui::new(), view, (800.0, 2400.0), 1.0, false);
    rt.frame();
    rt
}

#[test]
fn code_tabs_exposes_tablist_roles_controls_and_keyboard_navigation() {
    let mut rt = runtime();

    let tablist = node(&mut rt, "code-tablist");
    assert_eq!(tablist["role"], "tab-list");
    assert_eq!(tablist["name"], "Code language");

    let t0 = node(&mut rt, "code-tab-0");
    assert_eq!(t0["role"], "tab");
    assert!(has(&t0, "selected"));
    assert_eq!(list(&t0, "controls"), ["code-panel-0"]);
    assert!(!has(&node(&mut rt, "code-tab-1"), "selected"));
    assert_eq!(node(&mut rt, "code-panel-0")["role"], "tab-panel");

    assert!(rt.focus("code-tab-0"));
    assert!(key(&mut rt, "ArrowRight"));
    assert_eq!(rt.state().code_tab, 1);
    assert_eq!(focused(&rt), "code-tab-1");
    assert!(has(&node(&mut rt, "code-tab-1"), "selected"));
    assert_eq!(
        list(&node(&mut rt, "code-tab-1"), "controls"),
        ["code-panel-1"]
    );
    assert_eq!(node(&mut rt, "code-panel-1")["role"], "tab-panel");

    assert!(key(&mut rt, "End"));
    assert_eq!(rt.state().code_tab, 2);
    assert_eq!(focused(&rt), "code-tab-2");

    assert!(key(&mut rt, "ArrowRight"));
    assert_eq!(rt.state().code_tab, 0);
    assert_eq!(focused(&rt), "code-tab-0");

    assert!(key(&mut rt, "ArrowLeft"));
    assert_eq!(rt.state().code_tab, 2);
    assert_eq!(focused(&rt), "code-tab-2");

    assert!(key(&mut rt, "Home"));
    assert_eq!(rt.state().code_tab, 0);
    assert_eq!(focused(&rt), "code-tab-0");
}

#[test]
fn autonomy_dial_exposes_radiogroup_and_arrow_home_end_navigation() {
    let mut rt = runtime();

    let group = node(&mut rt, "auto-group");
    assert_eq!(group["role"], "radio-group");
    assert_eq!(group["name"], "Agent autonomy");

    let r1 = node(&mut rt, "auto-lvl-1");
    assert_eq!(r1["role"], "radio-button");
    assert!(has(&r1, "checked"));
    assert!(has(&node(&mut rt, "auto-lvl-0"), "unchecked"));

    assert!(rt.focus("auto-lvl-1"));
    assert!(key(&mut rt, "ArrowRight"));
    assert_eq!(rt.state().autonomy, AutonomyLevel::Supervised);
    assert_eq!(focused(&rt), "auto-lvl-2");
    assert!(has(&node(&mut rt, "auto-lvl-2"), "checked"));

    assert!(key(&mut rt, "ArrowDown"));
    assert_eq!(rt.state().autonomy, AutonomyLevel::Autonomous);
    assert_eq!(focused(&rt), "auto-lvl-3");

    // Wraps cleanly from Autonomous -> AskAlways.
    assert!(key(&mut rt, "ArrowRight"));
    assert_eq!(rt.state().autonomy, AutonomyLevel::AskAlways);
    assert_eq!(focused(&rt), "auto-lvl-0");

    // Wraps cleanly backwards with ArrowUp.
    assert!(key(&mut rt, "ArrowUp"));
    assert_eq!(rt.state().autonomy, AutonomyLevel::Autonomous);
    assert_eq!(focused(&rt), "auto-lvl-3");

    assert!(key(&mut rt, "Home"));
    assert_eq!(rt.state().autonomy, AutonomyLevel::AskAlways);
    assert_eq!(focused(&rt), "auto-lvl-0");

    assert!(key(&mut rt, "End"));
    assert_eq!(rt.state().autonomy, AutonomyLevel::Autonomous);
    assert_eq!(focused(&rt), "auto-lvl-3");
}

#[test]
fn test_results_panel_exposes_expanded_controls_and_escape_collapse() {
    let mut rt = runtime();

    // Passing row without details has no expanded state; failing row starts collapsed.
    let pass_row = node(&mut rt, "tests-row-t-pass");
    assert!(!has(&pass_row, "expanded"));
    assert!(!has(&pass_row, "collapsed"));

    let fail_row = node(&mut rt, "tests-row-t-fail");
    assert!(has(&fail_row, "collapsed"));
    assert!(list(&fail_row, "controls").is_empty());

    assert!(rt.press_key("tests-row-t-fail"));
    assert_eq!(rt.state().expanded_test.as_deref(), Some("t-fail"));

    let fail_open = node(&mut rt, "tests-row-t-fail");
    assert!(has(&fail_open, "expanded"));
    assert_eq!(list(&fail_open, "controls"), ["tests-trace-t-fail:body"]);

    assert!(rt.focus("tests-row-t-fail"));
    assert!(key(&mut rt, "Escape"));
    assert_eq!(rt.state().expanded_test, None);
    assert!(has(&node(&mut rt, "tests-row-t-fail"), "collapsed"));
}

#[test]
fn checkpoint_bar_and_inline_citation_card_support_selected_state_and_keyboard_nav() {
    let mut rt = runtime();

    assert!(has(&node(&mut rt, "cp-cp-cp-1"), "selected"));
    assert!(!has(&node(&mut rt, "cp-cp-cp-2"), "selected"));
    assert!(rt.focus("cp-cp-cp-1"));
    assert!(key(&mut rt, "ArrowRight"));
    assert_eq!(rt.state().checkpoint, "cp-2");
    assert_eq!(focused(&rt), "cp-cp-cp-2");
    assert!(has(&node(&mut rt, "cp-cp-cp-2"), "selected"));
    assert!(key(&mut rt, "End"));
    assert_eq!(rt.state().checkpoint, "cp-3");
    assert!(key(&mut rt, "Home"));
    assert_eq!(rt.state().checkpoint, "cp-1");

    assert!(has(&node(&mut rt, "cite-cite-0"), "selected"));
    assert!(rt.focus("cite-cite-0"));
    assert!(key(&mut rt, "ArrowRight"));
    assert_eq!(rt.state().citation, 1);
    assert_eq!(focused(&rt), "cite-cite-1");
    assert!(has(&node(&mut rt, "cite-cite-1"), "selected"));
    assert!(key(&mut rt, "End"));
    assert_eq!(rt.state().citation, 2);
    assert!(key(&mut rt, "ArrowLeft"));
    assert_eq!(rt.state().citation, 1);
    assert!(key(&mut rt, "Home"));
    assert_eq!(rt.state().citation, 0);
}

#[test]
fn expandable_toolbar_exposes_toolbar_role_expanded_controls_and_keyboard_navigation() {
    let mut rt = runtime();

    let bar = node(&mut rt, "bar-toolbar");
    assert_eq!(bar["role"], "toolbar");
    assert_eq!(bar["name"], "Quick actions");
    assert!(has(&node(&mut rt, "bar-tool-0"), "collapsed"));

    assert!(rt.focus("bar-tool-0"));
    assert!(key(&mut rt, "ArrowRight"));
    assert_eq!(focused(&rt), "bar-tool-1");
    assert!(key(&mut rt, "End"));
    assert_eq!(focused(&rt), "bar-tool-2");
    assert!(key(&mut rt, "Home"));
    assert_eq!(focused(&rt), "bar-tool-0");

    // Expand tool 1 and verify expanded + controls, then collapse with Escape.
    assert!(rt.press_key("bar-tool-1"));
    assert_eq!(rt.state().toolbar_open, Some(1));
    let tool1 = node(&mut rt, "bar-tool-1");
    assert!(has(&tool1, "expanded"));
    assert_eq!(list(&tool1, "controls"), ["bar-panel-1"]);

    assert!(rt.focus("bar-tool-1"));
    assert!(key(&mut rt, "Escape"));
    assert_eq!(rt.state().toolbar_open, None);
    assert!(has(&node(&mut rt, "bar-tool-1"), "collapsed"));
}

#[test]
fn popover_form_and_multi_view_sheet_support_expanded_state_and_escape() {
    let mut rt = runtime();

    assert!(has(&node(&mut rt, "pop-trigger"), "collapsed"));
    assert!(rt.press_key("pop-trigger"));
    assert_eq!(rt.state().popover_state, PopoverFormState::Open);
    assert!(rt.focus("pop-cancel"));
    assert!(key(&mut rt, "Escape"));
    assert_eq!(rt.state().popover_state, PopoverFormState::Closed);
    assert_eq!(focused(&rt), "pop-trigger");

    assert_eq!(rt.state().sheet_depth, 1);
    assert!(rt.focus("sheet-item-touch"));
    assert!(key(&mut rt, "Escape"));
    assert_eq!(rt.state().sheet_depth, 0);
}

#[test]
fn navigation_menu_exposes_navigation_role_expanded_controls_and_keyboard_navigation() {
    let mut rt = runtime();

    let bar = node(&mut rt, "nav-bar");
    assert_eq!(bar["role"], "navigation");
    assert_eq!(bar["name"], "Primary navigation");
    assert!(has(&node(&mut rt, "nav-trig-0"), "collapsed"));

    assert!(rt.focus("nav-trig-0"));
    assert!(key(&mut rt, "ArrowRight"));
    assert_eq!(focused(&rt), "nav-trig-1");
    assert!(key(&mut rt, "End"));
    assert_eq!(focused(&rt), "nav-trig-2");
    assert!(key(&mut rt, "ArrowLeft"));
    assert_eq!(focused(&rt), "nav-trig-1");
    assert!(key(&mut rt, "Home"));
    assert_eq!(focused(&rt), "nav-trig-0");

    assert!(rt.press_key("nav-trig-1"));
    assert_eq!(rt.state().nav_open, Some(1));
    let trig1 = node(&mut rt, "nav-trig-1");
    assert!(has(&trig1, "expanded"));
    assert_eq!(list(&trig1, "controls"), ["nav-panel-1"]);

    assert!(rt.focus("nav-link-docs"));
    assert!(key(&mut rt, "Escape"));
    assert_eq!(rt.state().nav_open, None);
    assert_eq!(focused(&rt), "nav-trig-1");
    assert!(has(&node(&mut rt, "nav-trig-1"), "collapsed"));
}

#[test]
fn payment_method_card_and_feature_matrix_expose_roles_states_and_keyboard_navigation() {
    let mut rt = runtime();

    let group = node(&mut rt, "pay-group");
    assert_eq!(group["role"], "radio-group");
    assert_eq!(node(&mut rt, "pay-card-pm-visa")["role"], "radio-button");
    assert!(has(&node(&mut rt, "pay-card-pm-visa"), "checked"));
    assert!(has(&node(&mut rt, "pay-card-pm-mc"), "unchecked"));

    assert!(rt.focus("pay-card-pm-visa"));
    assert!(key(&mut rt, "ArrowDown"));
    assert_eq!(rt.state().default_card, "pm-mc");
    assert_eq!(focused(&rt), "pay-card-pm-mc");
    assert!(has(&node(&mut rt, "pay-card-pm-mc"), "checked"));

    assert!(key(&mut rt, "End"));
    assert_eq!(rt.state().default_card, "pm-amex");
    assert_eq!(focused(&rt), "pay-card-pm-amex");

    assert!(key(&mut rt, "Home"));
    assert_eq!(rt.state().default_card, "pm-visa");
    assert_eq!(focused(&rt), "pay-card-pm-visa");

    assert!(has(&node(&mut rt, "matrix-tier-1"), "selected"));
    assert!(rt.focus("matrix-tier-1"));
    assert!(key(&mut rt, "ArrowRight"));
    assert_eq!(rt.state().tier, 2);
    assert_eq!(focused(&rt), "matrix-tier-2");
    assert!(has(&node(&mut rt, "matrix-tier-2"), "selected"));

    assert!(key(&mut rt, "Home"));
    assert_eq!(rt.state().tier, 0);
    assert_eq!(focused(&rt), "matrix-tier-0");

    assert!(key(&mut rt, "End"));
    assert_eq!(rt.state().tier, 2);
    assert_eq!(focused(&rt), "matrix-tier-2");
}
