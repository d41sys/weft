//! App chrome and ledgers: TransactionLedger, StatusBar, WindowTitlebar and SettingsBlocks.

use weft::{Builtin, Cx, El};
use weft_kit::{
    Button, ButtonSize, ContextualSaveBar, IconButton, LedgerEntry, LedgerStatus, SettingsBlocks,
    SettingsCard, SettingsRow, StatusBar, StatusBarItem, Switch, TextInput, Tone,
    TransactionLedger, WindowTitlebar,
};

use super::{readout, st, stack};
use crate::App;
use crate::doc::{DocPage, Example};

/// What the chrome pages keep.
pub struct ChromeState {
    pub ledger: Vec<LedgerEntry>,
    pub ledger_filter: Option<LedgerStatus>,
    pub ledger_sel: Option<String>,
    pub ledger_note: String,
    pub status_note: String,
    pub name: String,
    pub email_alerts: bool,
    pub two_factor: bool,
    pub dirty: bool,
    pub settings_note: String,
}

impl Default for ChromeState {
    fn default() -> ChromeState {
        ChromeState {
            ledger: vec![
                LedgerEntry::new(
                    "tx-101",
                    "Enterprise annual renewal",
                    "Subscription",
                    "Dec 05",
                    4800.0,
                    LedgerStatus::Settled,
                ),
                LedgerEntry::new(
                    "tx-102",
                    "CI build cluster",
                    "Compute",
                    "Dec 05",
                    -640.0,
                    LedgerStatus::Settled,
                ),
                LedgerEntry::new(
                    "tx-103",
                    "Inference API batch",
                    "AI workload",
                    "Dec 04",
                    -218.50,
                    LedgerStatus::Pending,
                ),
                LedgerEntry::new(
                    "tx-104",
                    "Unrecognized seat spike",
                    "Security review",
                    "Dec 03",
                    -890.0,
                    LedgerStatus::Flagged,
                ),
            ],
            ledger_filter: None,
            ledger_sel: Some("tx-101".into()),
            ledger_note: "Filter: All".into(),
            status_note: "Press an item".into(),
            name: "Ada Lovelace".into(),
            email_alerts: true,
            two_factor: false,
            dirty: false,
            settings_note: "Saved".into(),
        }
    }
}

fn ch(s: &mut App) -> &mut ChromeState {
    &mut st(s).chrome
}

pub fn transaction_ledger(s: &App, cx: &Cx) -> El<App> {
    let c = &s.modules_blocks.modules_b.chrome;
    DocPage::of("transaction-ledger")
        .example(
            Example::new(
                "transaction-ledger-basic",
                "Spend and settlement",
                stack(
                    cx,
                    [
                        TransactionLedger::new("ledger", c.ledger.clone(), c.ledger_filter)
                            .selected(c.ledger_sel.clone())
                            .on_filter(|s: &mut App, _, f| {
                                let c = ch(s);
                                c.ledger_filter = f;
                                c.ledger_note = format!("Filter: {}", f.map_or("All", |f| f.label()));
                            })
                            .on_select(|s: &mut App, _, id| {
                                let c = ch(s);
                                c.ledger_note = format!("Selected {id}");
                                c.ledger_sel = Some(id);
                            })
                            .build(cx),
                        readout(cx, "ledger-note", c.ledger_note.as_str()),
                    ],
                ),
            )
            .description("Dense rows with a status per entry, filters by status, a selected row and the net total.")
            .code(
                r#"TransactionLedger::new(
    "ledger",
    vec![
        LedgerEntry::new("tx-101", "Enterprise annual renewal", "Subscription", "Dec 05", 4800.0, LedgerStatus::Settled),
        LedgerEntry::new("tx-103", "Inference API batch", "AI workload", "Dec 04", -218.50, LedgerStatus::Pending),
        LedgerEntry::new("tx-104", "Unrecognized seat spike", "Security review", "Dec 03", -890.0, LedgerStatus::Flagged),
    ],
    s.filter,
)
.selected(s.selected.clone())
.on_filter(|s: &mut App, _, f| s.filter = f)
.on_select(|s: &mut App, _, id| s.selected = Some(id))
.build(cx)"#,
            )
            .note("Amounts are signed: credits positive, debits negative."),
        )
        .build(s, cx)
}

pub fn status_bar(s: &App, cx: &Cx) -> El<App> {
    let c = &s.modules_blocks.modules_b.chrome;
    DocPage::of("status-bar")
        .example(
            Example::new(
                "status-bar-basic",
                "Editor footer",
                stack(
                    cx,
                    [
                        StatusBar::new()
                            .key("statusbar")
                            .leading(
                                StatusBarItem::new("main")
                                    .key("statusbar-branch")
                                    .icon(Builtin::GitFork)
                                    .mono(true)
                                    .on_press(|s: &mut App, _| ch(s).status_note = "Branch: main".into()),
                            )
                            .leading(
                                StatusBarItem::new("0 errors")
                                    .key("statusbar-errors")
                                    .dot(Tone::Success)
                                    .on_press(|s: &mut App, _| ch(s).status_note = "No problems".into()),
                            )
                            .trailing(StatusBarItem::new("Ln 42, Col 18").mono(true))
                            .trailing(StatusBarItem::new("UTF-8").mono(true))
                            .trailing(
                                StatusBarItem::new("120 Hz")
                                    .key("statusbar-fps")
                                    .dot(Tone::Accent)
                                    .mono(true)
                                    .on_press(|s: &mut App, _| ch(s).status_note = "Renderer: 120 Hz".into()),
                            )
                            .build(cx),
                        readout(cx, "statusbar-note", c.status_note.as_str()),
                    ],
                ),
            )
            .description("A 28 px strip: items on the left about the document, on the right about the editor.")
            .code(
                r#"StatusBar::new()
    .key("statusbar")
    .leading(
        StatusBarItem::new("main")
            .icon(Builtin::GitFork)
            .mono(true)
            .on_press(|s: &mut App, _| { /* switch branch */ }),
    )
    .leading(StatusBarItem::new("0 errors").dot(Tone::Success))
    .trailing(StatusBarItem::new("Ln 42, Col 18").mono(true))
    .trailing(StatusBarItem::new("UTF-8").mono(true))
    .build(cx)"#,
            )
            .note("An item with on_press is a button; without it, a plain label."),
        )
        .build(s, cx)
}

pub fn window_titlebar(s: &App, cx: &Cx) -> El<App> {
    let small = |key: &str, label: &str, glyph: Builtin| {
        IconButton::<App>::new(key, label, glyph)
            .size(ButtonSize::Small)
            .build(cx)
    };
    DocPage::of("window-titlebar")
        .example(
            Example::new(
                "window-titlebar-centered",
                "Centered, with controls",
                WindowTitlebar::new("titlebar", "Weft Workspace")
                    .subtitle("main · 0 warnings")
                    .centered(true)
                    .leading(small("titlebar-sidebar", "Toggle sidebar", Builtin::Sidebar))
                    .trailing(small("titlebar-search", "Search", Builtin::Search))
                    .trailing(small("titlebar-settings", "Settings", Builtin::Settings))
                    .build(cx),
            )
            .description("The title centered over the window with controls at both ends; on macOS the leading side keeps room for the traffic lights.")
            .code(
                r#"WindowTitlebar::new("titlebar", "Weft Workspace")
    .subtitle("main · 0 warnings")
    .centered(true)
    .leading(IconButton::new("sidebar", "Toggle sidebar", Builtin::Sidebar).size(ButtonSize::Small).build(cx))
    .trailing(IconButton::new("search", "Search", Builtin::Search).size(ButtonSize::Small).build(cx))
    .trailing(IconButton::new("settings", "Settings", Builtin::Settings).size(ButtonSize::Small).build(cx))
    .build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "window-titlebar-plain",
                "Leading title, no divider",
                WindowTitlebar::<App>::new("titlebar-plain", "Untitled document")
                    .divider(false)
                    .height(44.0)
                    .build(cx),
            )
            .description("A title at the start and a taller bar, without the hairline under it.")
            .code(
                r#"WindowTitlebar::new("titlebar-plain", "Untitled document")
    .divider(false)
    .height(44.0)
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}

pub fn settings_blocks(s: &App, cx: &Cx) -> El<App> {
    let c = &s.modules_blocks.modules_b.chrome;
    DocPage::of("settings-blocks")
        .once_ui("components/settingsBlocks")
        .example(
            Example::new(
                "settings-blocks-basic",
                "Profile, security and a danger zone",
                stack(
                    cx,
                    [
                        SettingsBlocks::new("settings")
                            .height(560.0)
                            .section(
                                SettingsCard::new()
                                    .key("settings-profile")
                                    .title("Profile")
                                    .description("How others see you.")
                                    .row(SettingsRow::new(
                                        "Name",
                                        TextInput::new("settings-name", "Name", c.name.as_str())
                                            .on_change(|s: &mut App, _, v| {
                                                let c = ch(s);
                                                c.name = v;
                                                c.dirty = true;
                                            })
                                            .build(cx)
                                            .w(240.0),
                                    ))
                                    .row(
                                        SettingsRow::new(
                                            "Email alerts",
                                            Switch::new("settings-alerts", "Email alerts")
                                                .on(c.email_alerts)
                                                .hide_label()
                                                .on_change(|s: &mut App, _, on| {
                                                    let c = ch(s);
                                                    c.email_alerts = on;
                                                    c.dirty = true;
                                                })
                                                .build(cx),
                                        )
                                        .hint("A message when someone mentions you."),
                                    ),
                            )
                            .section(
                                SettingsCard::new().key("settings-security").title("Sign-in and security").row(
                                    SettingsRow::new(
                                        "Two-factor authentication",
                                        Switch::new("settings-2fa", "Two-factor authentication")
                                            .on(c.two_factor)
                                            .hide_label()
                                            .on_change(|s: &mut App, _, on| {
                                                let c = ch(s);
                                                c.two_factor = on;
                                                c.dirty = true;
                                            })
                                            .build(cx),
                                    )
                                    .hint("Ask for a code from your phone at sign-in."),
                                ),
                            )
                            .danger_zone(
                                SettingsCard::new().key("settings-danger").title("Danger zone").row(
                                    SettingsRow::new(
                                        "Delete account",
                                        Button::new("settings-delete", "Delete")
                                            .danger(true)
                                            .on_press(|s: &mut App, _| {
                                                ch(s).settings_note = "Delete asked for".into()
                                            })
                                            .build(cx),
                                    )
                                    .hint("This cannot be undone.")
                                    .danger(true),
                                ),
                            )
                            .save_bar(
                                ContextualSaveBar::new("settings-save", c.dirty)
                                    .on_save(|s: &mut App, _| {
                                        let c = ch(s);
                                        c.dirty = false;
                                        c.settings_note = format!("Saved: {}", c.name);
                                    })
                                    .on_discard(|s: &mut App, _| {
                                        let c = ch(s);
                                        let d = ChromeState::default();
                                        c.name = d.name;
                                        c.email_alerts = d.email_alerts;
                                        c.two_factor = d.two_factor;
                                        c.dirty = false;
                                        c.settings_note = "Discarded".into();
                                    }),
                            )
                            .build(cx),
                        readout(
                            cx,
                            "settings-note",
                            if c.dirty { "Unsaved changes" } else { c.settings_note.as_str() },
                        ),
                    ],
                ),
            )
            .description("Sections of label-and-control rows, the danger zone last, and a save bar that shows once something changed.")
            .code(
                r#"SettingsBlocks::new("settings")
    .height(560.0)
    .section(
        SettingsCard::new()
            .title("Profile")
            .row(SettingsRow::new("Name", TextInput::new("name", "Name", s.name.as_str()).build(cx)))
            .row(SettingsRow::new("Email alerts", Switch::new("alerts", "Email alerts").on(s.alerts).hide_label().build(cx))
                .hint("A message when someone mentions you.")),
    )
    .danger_zone(
        SettingsCard::new().title("Danger zone").row(
            SettingsRow::new("Delete account", Button::new("delete", "Delete").danger(true).build(cx))
                .danger(true),
        ),
    )
    .save_bar(
        ContextualSaveBar::new("save", s.dirty)
            .on_save(|s: &mut App, _| s.dirty = false)
            .on_discard(|s: &mut App, _| s.reset()),
    )
    .build(cx)"#,
            )
            .note("With a height, the sections scroll and the save bar stays in view under them.")
            .note("Each control marks the page dirty; Save and Discard clear it."),
        )
        .build(s, cx)
}
