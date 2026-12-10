//! Verifies WCAG 2.2 SC 2.4.7 (Focus Visible) across `templates`, `app_patterns`,
//! `desktop_pro`, and `enterprise`:
//! - Every interactive `pressable` control keeps a non-transparent `focus_ring` painted
//!   around its bounds on keyboard focus (and paints none at rest).
//! - Wrapped `text_field` controls whose inner ring is suppressed switch their outer
//!   input container border to `c.accent` while focused.

#![forbid(unsafe_code)]

use weft::{Builtin, Cx, El, KeyEvent, Rect, Runtime, col, text};
use weft_gfx::Cmd;
use weft_kit::{
    AiModelSpec, AiWorkspaceBlock, AiWorkspaceLabels, AnchorToc, ApiKeyEntry, ApiKeyManager,
    AuthCard, AuthCardLabels, AuthMode, AuthProvider, BillingCycle, CommentEntry, CommentThread,
    CommentThreadLabels, CronBuilder, Currency, CurrencyInput, DashboardBlock, DashboardKpi,
    EqBand, Equalizer, LineSeries, ModelSelector, NavigationRail, NotifFilter, NotificationCenter,
    NotificationCenterLabels, NotificationItem, OnboardingBlock, OnboardingLabels, OnboardingRole,
    PieSlice, PinPad, PricingTable, PricingTableLabels, PricingTier, QueryBuilder, QueryCombinator,
    QueryRule, RailItem, ReactionBar, ReactionItem, RichAction, RichTextToolbar, SettingsPageBlock,
    SettingsTab, SpeedDial, SpeedDialAction, TocHeading, Tone, UsageMeter, UsageQuota, Wizard,
    WizardStep, WorkspaceOption, WorkspaceSwitcher,
};

fn rect_encloses(outer: Rect, inner: Rect) -> bool {
    const EPS: f32 = 1.0;
    outer.x <= inner.x + EPS
        && outer.y <= inner.y + EPS
        && outer.x + outer.w >= inner.x + inner.w - EPS
        && outer.y + outer.h >= inner.y + inner.h - EPS
}

fn assert_focus_ring_visible<S: 'static>(rt: &mut Runtime<S>, key: &str) {
    let ring = rt.theme().colors.focus_ring;
    assert!(ring.a > 0.0, "theme focus_ring must be visible");

    rt.blur();
    let rest_rings = rt
        .frame()
        .cmds
        .iter()
        .filter(|c| matches!(c, Cmd::Border { colors, .. } if colors.top == ring))
        .count();
    assert_eq!(rest_rings, 0, "{key}: no focus ring should paint at rest");

    rt.key_down(&KeyEvent::new("Tab"));
    assert!(rt.focus(key), "{key}: control must accept focus");
    assert_eq!(
        rt.focused().as_ref().map(|k| k.as_str()),
        Some(key),
        "{key}: control must hold focus"
    );
    let target = rt
        .rect_of(key)
        .unwrap_or_else(|| panic!("{key}: missing layout rect"));
    let focused_rings = rt
        .frame()
        .cmds
        .iter()
        .filter(|c| {
            matches!(
                c,
                Cmd::Border { rect, colors, .. }
                    if colors.top == ring && rect_encloses(*rect, target)
            )
        })
        .count();
    assert_eq!(
        focused_rings, 1,
        "{key}: expected 1 visible focus ring around focused control bounds {target:?}"
    );
}

fn assert_wrapped_input_focus_border<S: 'static>(rt: &mut Runtime<S>, key: &str) {
    let accent = rt.theme().colors.accent;
    assert!(accent.a > 0.0, "theme accent must be visible");

    rt.blur();
    rt.frame();
    rt.advance(0.5);
    let target = rt
        .rect_of(key)
        .unwrap_or_else(|| panic!("{key}: missing layout rect"));
    let rest_accent = rt
        .frame()
        .cmds
        .iter()
        .filter(|c| {
            matches!(
                c,
                Cmd::Border { rect, colors, .. }
                    if colors.top == accent && rect_encloses(*rect, target)
            )
        })
        .count();

    rt.key_down(&KeyEvent::new("Tab"));
    assert!(rt.focus(key), "{key}: text_field must accept focus");
    assert_eq!(
        rt.focused().as_ref().map(|k| k.as_str()),
        Some(key),
        "{key}: text_field must hold focus"
    );
    rt.frame();
    rt.advance(0.5);
    let focused_accent = rt
        .frame()
        .cmds
        .iter()
        .filter(|c| {
            matches!(
                c,
                Cmd::Border { rect, colors, .. }
                    if colors.top == accent && rect_encloses(*rect, target)
            )
        })
        .count();
    assert_eq!(
        focused_accent,
        rest_accent + 1,
        "{key}: expected outer input wrapper to switch its border to accent when focused"
    );
}

#[test]
fn templates_controls_show_visible_focus_indicators() {
    fn view(_: &(), cx: &Cx) -> El<()> {
        let t = cx.theme();
        col()
            .fill(t.colors.page)
            .w_full()
            .pad(12.0)
            .gap(12.0)
            .child(
                AuthCard::new(
                    "auth",
                    AuthCardLabels::default(),
                    AuthMode::SignIn,
                    "dev@weft.rs",
                    "secret",
                )
                .providers([AuthProvider::new("passkey", "Passkey", Builtin::KeyRound)])
                .on_toggle_password(|_, _| {})
                .build(cx),
            )
            .child(
                DashboardBlock::new(
                    "dash",
                    "Telemetry",
                    0,
                    [DashboardKpi::new("FPS", "120", "+2%", Tone::Success)],
                    [LineSeries::new("Frame", [1.0, 2.0, 3.0])],
                    ["1m", "2m", "3m"],
                    [PieSlice::new("GPU", 80.0, Tone::Accent)],
                )
                .build(cx),
            )
            .child(
                SettingsPageBlock::new(
                    "set",
                    SettingsTab::General,
                    true,
                    true,
                    false,
                    Vec::new(),
                    Vec::new(),
                )
                .build(cx),
            )
            .child(
                AiWorkspaceBlock::new(
                    "ai",
                    AiWorkspaceLabels {
                        prompt: "Prompt".into(),
                        send: "Send".into(),
                        done: "Done".into(),
                    },
                    "chat",
                    0,
                    false,
                    "hello",
                )
                .build(cx),
            )
            .child(
                OnboardingBlock::new(
                    "onb",
                    OnboardingLabels {
                        workspace: "Workspace name".into(),
                    },
                    "Weft Studio",
                    [OnboardingRole::new(
                        "eng",
                        "Engineer",
                        "Build native apps",
                        Builtin::CodeXml,
                    )],
                    "eng",
                )
                .build(cx),
            )
    }

    let mut rt = Runtime::new((), view, (960.0, 2200.0), 1.0, false);
    rt.frame();

    for key in [
        "auth:mode:SignIn",
        "auth:provider:passkey",
        "auth:pass:reveal",
        "dash:rng:0",
        "set:tab:General",
        "ai:th:0",
        "ai:send",
        "onb:r:0",
    ] {
        assert_focus_ring_visible(&mut rt, key);
    }

    for field_key in [
        "auth:email:input",
        "auth:pass:input",
        "ai:draft:input",
        "onb:ws:input",
    ] {
        assert_wrapped_input_focus_border(&mut rt, field_key);
    }
}

#[test]
fn app_patterns_controls_show_visible_focus_indicators() {
    fn view(_: &(), cx: &Cx) -> El<()> {
        let t = cx.theme();
        col()
            .fill(t.colors.page)
            .w_full()
            .pad(12.0)
            .gap(12.0)
            .child(
                NotificationCenter::new(
                    "nc",
                    NotificationCenterLabels::default(),
                    [NotificationItem::new(
                        "1",
                        "Build passed",
                        "All checks green",
                        "2m",
                        Tone::Success,
                    )],
                    NotifFilter::All,
                )
                .build(cx),
            )
            .child(
                ReactionBar::new(
                    "rxbar",
                    [ReactionItem::new(
                        "rocket",
                        "Rocket",
                        Builtin::Rocket,
                        3,
                        false,
                    )],
                )
                .on_toggle(|_, _, _| {})
                .build(cx),
            )
            .child(
                CommentThread::new(
                    "ct",
                    CommentThreadLabels::default(),
                    [CommentEntry::new("Ada", "1m", "Looks clean", Tone::Accent)],
                )
                .draft("Ship it")
                .build(cx),
            )
            .child(
                PricingTable::new(
                    "price",
                    PricingTableLabels::default(),
                    [PricingTier::new("pro", "Pro", 20, 16, ["GPU rendering"])],
                    BillingCycle::Monthly,
                    "pro",
                )
                .build(cx),
            )
            .child(
                NavigationRail::new(
                    "rail",
                    "Navigation rail",
                    [RailItem::new("home", "Home", Builtin::Folder)],
                    "home",
                )
                .build(cx),
            )
            .child(
                NavigationRail::new(
                    "crail",
                    "Navigation rail",
                    [RailItem::new("chat", "Chats", Builtin::Bot)],
                    "chat",
                )
                .compact(true)
                .build(cx),
            )
            .child(
                SpeedDial::new(
                    "sd",
                    true,
                    [SpeedDialAction::new("new", "New doc", Builtin::Plus)],
                )
                .build(cx),
            )
            .child(
                AnchorToc::new(
                    "toc",
                    [TocHeading::new("intro", "Introduction", 0)],
                    "intro",
                )
                .build(cx),
            )
    }

    let mut rt = Runtime::new((), view, (960.0, 2000.0), 1.0, false);
    rt.frame();

    for key in [
        "nc:tab:All",
        "nc:mark-all",
        "nc:n:1",
        "rxbar:rocket",
        "ct:resolve",
        "ct:send",
        "price:cyc:Monthly",
        "price:pick:pro",
        "rail:r:home",
        "crail:r:chat",
        "sd:a:new",
        "sd:fab",
        "toc:h:intro",
    ] {
        assert_focus_ring_visible(&mut rt, key);
    }

    assert_wrapped_input_focus_border(&mut rt, "ct:reply");
}

#[test]
fn desktop_pro_controls_show_visible_focus_indicators() {
    fn view(_: &(), cx: &Cx) -> El<()> {
        let t = cx.theme();
        col()
            .fill(t.colors.page)
            .w_full()
            .pad(12.0)
            .gap(12.0)
            .child(
                WorkspaceSwitcher::new(
                    "ws",
                    [WorkspaceOption::new(
                        "acme",
                        "Acme Corp",
                        "Pro",
                        "12 members",
                        Tone::Accent,
                    )],
                    "acme",
                    true,
                )
                .on_create(|_, _| {})
                .build(cx),
            )
            .child(
                ApiKeyManager::new(
                    "ak",
                    [ApiKeyEntry::new(
                        "k1",
                        "CI Key",
                        "wft_live_1234567890abcd",
                        "read/write",
                        "2m",
                    )],
                )
                .on_create(|_, _| {})
                .build(cx),
            )
            .child(
                UsageMeter::new(
                    "um",
                    "Pro",
                    "14d",
                    [UsageQuota::new("Tokens", 20.0, 100.0, "M")],
                )
                .on_upgrade(|_, _| {})
                .build(cx),
            )
            .child(
                ModelSelector::new(
                    "ms",
                    [AiModelSpec::new(
                        "pro",
                        "Weft Pro",
                        "Weft",
                        "200k ctx",
                        ["Fast"],
                        Tone::Accent,
                    )],
                    "pro",
                )
                .build(cx),
            )
    }

    let mut rt = Runtime::new((), view, (960.0, 1600.0), 1.0, false);
    rt.frame();

    for key in [
        "ws:ws:acme",
        "ws:create",
        "ak:new",
        "ak:rev:k1",
        "ak:cp:k1",
        "ak:del:k1",
        "um:upgrade",
        "ms:m:pro",
    ] {
        assert_focus_ring_visible(&mut rt, key);
    }
}

#[test]
fn enterprise_controls_show_visible_focus_indicators() {
    fn view(_: &(), cx: &Cx) -> El<()> {
        let t = cx.theme();
        col()
            .fill(t.colors.page)
            .w_full()
            .pad(12.0)
            .gap(12.0)
            .child(
                QueryBuilder::new(
                    "qb",
                    QueryCombinator::And,
                    [QueryRule::new("status", "=", "500")],
                )
                .build(cx),
            )
            .child(CronBuilder::new("cron", "*/5 * * * *").build(cx))
            .child(
                Wizard::new(
                    "wiz",
                    [
                        WizardStep::new("First", text("One")),
                        WizardStep::new("Second", text("Two")),
                    ],
                    1,
                )
                .on_step(|_, _, _| {})
                .build(cx),
            )
            .child(CurrencyInput::new("cur", "Amount", Currency::Usd, "100.00").build(cx))
            .child(
                RichTextToolbar::new("rtb", "Formatting")
                    .item(RichAction::Bold, "Bold")
                    .build(cx),
            )
            .child(Equalizer::new("eq", [EqBand::new("60Hz", 0.0)]).build(cx))
            .child(PinPad::new("pin", 4, "12").build(cx))
    }

    let mut rt = Runtime::new((), view, (960.0, 1800.0), 1.0, false);
    rt.frame();

    for key in [
        "qb:comb",
        "qb:add",
        "qb:op0",
        "qb:rm0",
        "cron:p0",
        "wiz:steps:st0",
        "wiz:back",
        "wiz:next",
        "cur:curr",
        "cur:q25",
        "rtb:bold",
        "eq:pre0",
        "pin:1",
        "pin:clear",
        "pin:0",
        "pin:bs",
    ] {
        assert_focus_ring_visible(&mut rt, key);
    }

    assert_wrapped_input_focus_border(&mut rt, "cur:field");
}
