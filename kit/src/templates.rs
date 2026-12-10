//! High-level composed page sections, heroes, and 21st-century desktop & SaaS templates
//! combining atomic `weft-kit` primitives into production-ready layouts:
//! [`HeroSection`], [`AuthCard`], [`DashboardBlock`], [`SettingsPageBlock`],
//! [`AiWorkspaceBlock`], and [`OnboardingBlock`].

use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Color, Cx, El, Icon, Justify, Key, Role, TextAlign, col, el, row, text,
};

use crate::agent_ui::{ReasoningCard, ReasoningStep, ToolCallCard, ToolStatus};
use crate::app_patterns::{NavigationRail, RailItem};
use crate::button::{Button, ButtonSize, ButtonVariant, IconButton};
use crate::card::{CardStyle, card_frame};
use crate::chart::{LineChart, LineSeries};
use crate::check::Switch;
use crate::choice::Tone;
use crate::code_block::CodeBlock;
use crate::desktop_pro::{ApiKeyEntry, ApiKeyManager, UsageMeter, UsageQuota};
use crate::divider::Divider;
use crate::donut_chart::{PieChart, PieSlice};
use crate::look::{Action, Handler, held, hover, hover_selected, pressable, quick, selected_fill};
use crate::radio_cards::{RadioCard, RadioCards};
use crate::segment_track::{Segment, SegmentTrack};
use crate::status_indicator::{StatusIndicator, StatusState};
use crate::tabs::{TabItem, Tabs};
use crate::tag::{Tag, TagSize};
use crate::text_input::TextInput;

// ---------------------------------------------------------------------------
// 1. HeroSection (21st-Century Product Hero + CLI Command + Trust Bar)
// ---------------------------------------------------------------------------

/// One metric pill shown in the bottom trust bar of a [`HeroSection`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeroStat {
    /// Highlighted figure (e.g. `"120 Hz"`).
    pub value: String,
    /// Short descriptor (e.g. `"Metal GPU"`).
    pub label: String,
}

impl HeroStat {
    /// Creates a hero trust metric.
    pub fn new(value: impl Into<String>, label: impl Into<String>) -> HeroStat {
        HeroStat {
            value: value.into(),
            label: label.into(),
        }
    }
}

/// Composed product / welcome hero section
/// combining an announcement pill, display typography, dual primary/secondary CTAs, a live
/// copyable CLI [`CodeBlock::command`], and a 4-up trust/metrics footer bar.
pub struct HeroSection<S> {
    key: Key,
    badge: String,
    headline: String,
    subtitle: String,
    primary_cta: String,
    secondary_cta: Option<String>,
    command: Option<String>,
    command_copied: bool,
    command_copy: String,
    stats: Vec<HeroStat>,
    on_primary: Option<Action<S>>,
    on_secondary: Option<Action<S>>,
    on_copy_command: Option<Action<S>>,
}

impl<S: 'static> HeroSection<S> {
    /// Creates a hero section with announcement `badge`, `headline`, `subtitle`, and `primary_cta`.
    pub fn new(
        key: impl Into<Key>,
        badge: impl Into<String>,
        headline: impl Into<String>,
        subtitle: impl Into<String>,
        primary_cta: impl Into<String>,
    ) -> HeroSection<S> {
        HeroSection {
            key: key.into(),
            badge: badge.into(),
            headline: headline.into(),
            subtitle: subtitle.into(),
            primary_cta: primary_cta.into(),
            secondary_cta: None,
            command: None,
            command_copied: false,
            command_copy: String::new(),
            stats: Vec::new(),
            on_primary: None,
            on_secondary: None,
            on_copy_command: None,
        }
    }

    /// Adds a secondary ghost/bordered CTA button next to the primary action.
    pub fn secondary_cta(mut self, label: impl Into<String>) -> Self {
        self.secondary_cta = Some(label.into());
        self
    }

    /// Embeds a copyable CLI install command ([`CodeBlock::command`]) beneath the CTA buttons:
    /// `copy` names its copy button, `copied` shows the button's check.
    pub fn command(
        mut self,
        cmd: impl Into<String>,
        copy: impl Into<String>,
        copied: bool,
    ) -> Self {
        self.command = Some(cmd.into());
        self.command_copy = copy.into();
        self.command_copied = copied;
        self
    }

    /// Sets the bottom KPI / trust metrics row.
    pub fn stats(mut self, stats: impl IntoIterator<Item = HeroStat>) -> Self {
        self.stats = stats.into_iter().collect();
        self
    }

    /// Called when the primary CTA is pressed.
    pub fn on_primary(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_primary = Some(Rc::new(f));
        self
    }

    /// Called when the secondary CTA is pressed.
    pub fn on_secondary(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_secondary = Some(Rc::new(f));
        self
    }

    /// Called when the embedded CLI snippet copy button is pressed.
    pub fn on_copy_command(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_copy_command = Some(Rc::new(f));
        self
    }

    /// Builds the hero section element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;

        let announcement = Tag::new(self.badge)
            .tone(Tone::Accent)
            .size(TagSize::Medium)
            .build(cx);

        let mut primary = Button::new(format!("{}:pri", self.key), self.primary_cta)
            .variant(ButtonVariant::Primary)
            .size(ButtonSize::Medium);
        if let Some(cb) = self.on_primary {
            primary = primary.on_press(move |s, a| cb(s, a));
        }

        let mut ctas = row().align(Align::Center).gap(8.0).child(primary.build(cx));

        if let Some(sec_lbl) = self.secondary_cta {
            let mut sec = Button::new(format!("{}:sec", self.key), sec_lbl)
                .variant(ButtonVariant::Secondary)
                .size(ButtonSize::Medium);
            if let Some(cb) = self.on_secondary {
                sec = sec.on_press(move |s, a| cb(s, a));
            }
            ctas = ctas.child(sec.build(cx));
        }

        let mut center_col = col()
            .w_full()
            .align(Align::Center)
            .pad_xy(24.0, 24.0)
            .gap(12.0)
            .child(announcement)
            .child(
                text(self.headline)
                    .font_size(t.text.xl.size)
                    .weight(t.text.weight.bold)
                    .text_align(TextAlign::Center)
                    .color(c.text_strong),
            )
            .child(
                text(self.subtitle)
                    .max_w(540.0)
                    .font_size(t.text.sm.size)
                    .text_align(TextAlign::Center)
                    .color(c.text_muted),
            )
            .child(ctas);

        if let Some(cmd) = self.command {
            let mut snip = CodeBlock::new(format!("{}:snip", self.key), "sh", cmd)
                .command("$")
                .copy(self.command_copy, self.command_copied);
            if let Some(cb) = self.on_copy_command {
                snip = snip.on_copy(move |s, a| cb(s, a));
            }
            center_col = center_col.child(el().w_full().max_w(360.0).child(snip.build(cx)));
        }

        let mut shell = card_frame(
            t,
            CardStyle::Raised,
            col()
                .key(self.key)
                .role(Role::Region)
                .label("Hero section")
                .w_full()
                .clip()
                .child(center_col),
        );

        if !self.stats.is_empty() {
            let mut bar = row().w_full().fill(c.sunken).pad_xy(16.0, 12.0).gap(12.0);
            for st in self.stats {
                bar = bar.child(
                    col()
                        .w(0.0)
                        .grow(1.0)
                        .align(Align::Center)
                        .gap(2.0)
                        .child(
                            text(st.value)
                                .tabular_nums()
                                .font_size(t.text.md.size)
                                .weight(t.text.weight.bold)
                                .color(c.text_strong),
                        )
                        .child(text(st.label).font_size(t.text.xs.size).color(c.text_muted)),
                );
            }
            shell = shell.child(Divider::horizontal().build(cx)).child(bar);
        }
        shell
    }
}

// ---------------------------------------------------------------------------
// 2. AuthCard (Desktop / SaaS Sign In & Create Account Flow)
// ---------------------------------------------------------------------------

/// Active tab of an [`AuthCard`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AuthMode {
    /// Existing account sign-in.
    #[default]
    SignIn,
    /// New account registration.
    SignUp,
}

/// One way to sign in other than the email form (a passkey, single sign-on, a brand's account).
#[derive(Clone, Debug, PartialEq)]
pub struct AuthProvider {
    /// What [`AuthCard::on_provider`] is called with (`"github"`).
    pub id: String,
    /// The button's words (`"GitHub"`).
    pub label: String,
    /// The button's picture: a [`Brand`](crate::Brand) mark or any icon.
    pub icon: Icon,
}

impl AuthProvider {
    /// A provider `id`, shown as `label` with `icon` (`Brand::GitHub`, `Builtin::KeyRound`).
    pub fn new(id: impl Into<String>, label: impl Into<String>, icon: impl Into<Icon>) -> Self {
        AuthProvider {
            id: id.into(),
            label: label.into(),
            icon: icon.into(),
        }
    }
}

/// The words an [`AuthCard`] says, which the app gives (the kit has none of its own). An empty
/// title, subtitle or divider shows none.
#[derive(Clone)]
pub struct AuthCardLabels {
    /// The card's name for tools ("Authentication").
    pub name: String,
    /// The heading ("Welcome back").
    pub title: String,
    /// The line under the heading ("Sign in to your workspace").
    pub subtitle: String,
    /// The mode switch's name for tools ("Authentication mode").
    pub mode: String,
    /// The two modes ("Sign in", "Create account").
    pub sign_in: String,
    /// See `sign_in`.
    pub sign_up: String,
    /// The rule between the providers and the form ("or continue with email").
    pub divider: String,
    /// The email field's name ("Email") and its placeholder ("you@company.dev").
    pub email: String,
    /// See `email`.
    pub email_hint: String,
    /// The password field's name and placeholder ("Password").
    pub password: String,
    /// The submit button in each mode ("Sign in", "Create account").
    pub submit_sign_in: String,
    /// See `submit_sign_in`.
    pub submit_sign_up: String,
    /// A provider button's name for tools, for the provider's words ("Continue with GitHub").
    pub continue_with: Rc<dyn Fn(&str) -> String>,
}

impl Default for AuthCardLabels {
    /// No words; a provider button is named by the provider.
    fn default() -> AuthCardLabels {
        AuthCardLabels {
            name: String::new(),
            title: String::new(),
            subtitle: String::new(),
            mode: String::new(),
            sign_in: String::new(),
            sign_up: String::new(),
            divider: String::new(),
            email: String::new(),
            email_hint: String::new(),
            password: String::new(),
            submit_sign_in: String::new(),
            submit_sign_up: String::new(),
            continue_with: Rc::new(str::to_string),
        }
    }
}

/// A sign-in card: an optional heading, a Sign in / Create account switch, the app's
/// providers, an email field and a masked password field with a reveal button, and the
/// submit button. The card holds no state.
pub struct AuthCard<S> {
    key: Key,
    labels: AuthCardLabels,
    mode: AuthMode,
    email: String,
    password: String,
    show_password: bool,
    providers: Vec<AuthProvider>,
    on_mode: Option<Handler<S, AuthMode>>,
    on_email: Option<Handler<S, String>>,
    on_password: Option<Handler<S, String>>,
    on_toggle_password: Option<Action<S>>,
    on_provider: Option<Handler<S, String>>,
    on_submit: Option<Action<S>>,
}

impl<S: 'static> AuthCard<S> {
    /// An authentication card saying `labels`, in `mode`, with the fields' values.
    pub fn new(
        key: impl Into<Key>,
        labels: AuthCardLabels,
        mode: AuthMode,
        email: impl Into<String>,
        password: impl Into<String>,
    ) -> AuthCard<S> {
        AuthCard {
            key: key.into(),
            labels,
            mode,
            email: email.into(),
            password: password.into(),
            show_password: false,
            providers: Vec::new(),
            on_mode: None,
            on_email: None,
            on_password: None,
            on_toggle_password: None,
            on_provider: None,
            on_submit: None,
        }
    }

    /// Sets whether the password input is revealed.
    pub fn show_password(mut self, on: bool) -> Self {
        self.show_password = on;
        self
    }

    /// The buttons above the form, two to a row, each keyed `{key}:provider:{id}`.
    pub fn providers(mut self, providers: impl IntoIterator<Item = AuthProvider>) -> Self {
        self.providers = providers.into_iter().collect();
        self
    }

    /// Called when switching between Sign in and Sign up.
    pub fn on_mode(mut self, f: impl Fn(&mut S, &mut Act, AuthMode) + 'static) -> Self {
        self.on_mode = Some(Rc::new(f));
        self
    }

    /// Called when the email input changes.
    pub fn on_email(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_email = Some(Rc::new(f));
        self
    }

    /// Called when the password input changes.
    pub fn on_password(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_password = Some(Rc::new(f));
        self
    }

    /// Called when toggling password visibility.
    pub fn on_toggle_password(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_toggle_password = Some(Rc::new(f));
        self
    }

    /// Called with a provider's `id` when its button is pressed.
    pub fn on_provider(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_provider = Some(Rc::new(f));
        self
    }

    /// Called when submitting the form (the button, or Enter in either field).
    pub fn on_submit(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_submit = Some(Rc::new(f));
        self
    }

    /// Builds the authentication card element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let l = self.labels;
        let k = self.key.as_str().to_owned();

        let mut card = col()
            .key(self.key)
            .role(Role::Region)
            .label(l.name)
            .w_full()
            .pad(t.spacing.s5)
            .gap(t.spacing.s4);

        if !l.title.is_empty() || !l.subtitle.is_empty() {
            let mut head = col().w_full().gap(4.0);
            if !l.title.is_empty() {
                head = head.child(
                    text(l.title)
                        .role(Role::Heading)
                        .font_size(t.text.lg.size)
                        .weight(t.text.weight.semibold)
                        .color(c.text_strong),
                );
            }
            if !l.subtitle.is_empty() {
                head = head.child(
                    text(l.subtitle)
                        .font_size(t.text.sm.size)
                        .color(c.text_muted),
                );
            }
            card = card.child(head);
        }

        let modes = [(l.sign_in, AuthMode::SignIn), (l.sign_up, AuthMode::SignUp)];
        let mut mode_track = SegmentTrack::new(format!("{k}:mode"), l.mode)
            .role(Role::TabList)
            .size(ButtonSize::Small)
            .equal(true)
            .selected(modes.iter().position(|(_, m)| *m == self.mode));
        for (lbl, _) in &modes {
            mode_track = mode_track.segment(Segment::new(lbl.clone()));
        }
        card = card.child(
            mode_track
                .build_with(cx, |i, cell| {
                    let (lbl, m) = &modes[i];
                    let m = *m;
                    let mut cell = cell
                        .key(format!("{k}:mode:{m:?}"))
                        .role(Role::Tab)
                        .label(lbl.clone())
                        .selected(self.mode == m)
                        .focusable();
                    if let Some(cb) = &self.on_mode {
                        let f = Rc::clone(cb);
                        cell = cell.on_press_with(move |s, a| f(s, a, m));
                    }
                    cell
                })
                .w_full(),
        );

        if !self.providers.is_empty() {
            let mut grid = col().w_full().gap(t.spacing.s2);
            for pair in self.providers.chunks(2) {
                let mut line = row().w_full().gap(t.spacing.s2);
                for p in pair {
                    let mut btn = Button::new(format!("{k}:provider:{}", p.id), p.label.clone())
                        .variant(ButtonVariant::Secondary)
                        .size(ButtonSize::Medium)
                        .icon(p.icon.clone());
                    if let Some(cb) = &self.on_provider {
                        let f = Rc::clone(cb);
                        let id = p.id.clone();
                        btn = btn.on_press(move |s, a| f(s, a, id.clone()));
                    }
                    line = line.child(
                        btn.build(cx)
                            .label((l.continue_with)(&p.label))
                            .w(0.0)
                            .grow(1.0)
                            .min_w(0.0),
                    );
                }
                grid = grid.child(line);
            }
            card = card.child(grid);
            if !l.divider.is_empty() {
                card = card.child(Divider::horizontal().label(l.divider).build(cx));
            }
        }

        let submit = self.on_submit;
        let mut email = TextInput::new(format!("{k}:email"), l.email, self.email)
            .placeholder(l.email_hint)
            .leading_icon(Builtin::Mail);
        if let Some(cb) = self.on_email {
            email = email.on_change(move |s, a, v| cb(s, a, v));
        }
        if let Some(cb) = &submit {
            let f = Rc::clone(cb);
            email = email.on_submit(move |s, a| f(s, a));
        }
        let mut password = TextInput::new(format!("{k}:pass"), l.password.clone(), self.password)
            .placeholder(l.password)
            .leading_icon(Builtin::KeyRound)
            .password(true)
            .revealed(self.show_password);
        if let Some(cb) = self.on_password {
            password = password.on_change(move |s, a, v| cb(s, a, v));
        }
        if let Some(cb) = self.on_toggle_password {
            password = password.on_toggle_reveal(move |s, a| cb(s, a));
        }
        if let Some(cb) = &submit {
            let f = Rc::clone(cb);
            password = password.on_submit(move |s, a| f(s, a));
        }

        let submit_lbl = match self.mode {
            AuthMode::SignIn => l.submit_sign_in,
            AuthMode::SignUp => l.submit_sign_up,
        };
        let mut submit_btn = Button::new(format!("{k}:submit"), submit_lbl)
            .variant(ButtonVariant::Primary)
            .size(ButtonSize::Large);
        if let Some(cb) = submit {
            submit_btn = submit_btn.on_press(move |s, a| cb(s, a));
        }

        card_frame(
            t,
            CardStyle::Raised,
            card.child(
                col()
                    .w_full()
                    .gap(t.spacing.s2)
                    .child(email.build(cx))
                    .child(password.build(cx)),
            )
            .child(submit_btn.build(cx).w_full()),
        )
    }
}

// ---------------------------------------------------------------------------
// 3. DashboardBlock (Full Composed SaaS Telemetry Dashboard)
// ---------------------------------------------------------------------------

/// One KPI tile inside a [`DashboardBlock`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DashboardKpi {
    /// Metric title.
    pub label: String,
    /// Primary formatted figure.
    pub value: String,
    /// Delta pill text (e.g. `"+14.2%"`).
    pub delta: String,
    /// Semantic tone for the delta pill.
    pub tone: Tone,
}

impl DashboardKpi {
    /// Creates a dashboard KPI card.
    pub fn new(
        label: impl Into<String>,
        value: impl Into<String>,
        delta: impl Into<String>,
        tone: Tone,
    ) -> DashboardKpi {
        DashboardKpi {
            label: label.into(),
            value: value.into(),
            delta: delta.into(),
            tone,
        }
    }
}

/// Complete composed SaaS analytics dashboard block combining a header with live
/// [`StatusIndicator`] and timeframe switch (`7d`/`30d`/`90d`), a 4-up KPI strip, an interactive
/// smooth [`LineChart`], and a GPU [`PieChart`] breakdown.
pub struct DashboardBlock<S> {
    key: Key,
    title: String,
    range_idx: usize,
    kpis: Vec<DashboardKpi>,
    series: Vec<LineSeries>,
    x_labels: Vec<String>,
    slices: Vec<PieSlice>,
    on_range: Option<Handler<S, usize>>,
}

impl<S: 'static> DashboardBlock<S> {
    /// Creates a composed dashboard block.
    pub fn new(
        key: impl Into<Key>,
        title: impl Into<String>,
        range_idx: usize,
        kpis: impl IntoIterator<Item = DashboardKpi>,
        series: impl IntoIterator<Item = LineSeries>,
        x_labels: impl IntoIterator<Item = impl Into<String>>,
        slices: impl IntoIterator<Item = PieSlice>,
    ) -> DashboardBlock<S> {
        DashboardBlock {
            key: key.into(),
            title: title.into(),
            range_idx: range_idx.min(2),
            kpis: kpis.into_iter().collect(),
            series: series.into_iter().collect(),
            x_labels: x_labels.into_iter().map(Into::into).collect(),
            slices: slices.into_iter().collect(),
            on_range: None,
        }
    }

    /// Called when switching the timeframe (`0` = 7d, `1` = 30d, `2` = 90d).
    pub fn on_range(mut self, f: impl Fn(&mut S, &mut Act, usize) + 'static) -> Self {
        self.on_range = Some(Rc::new(f));
        self
    }

    /// Builds the dashboard block element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;

        let ranges = ["7d", "30d", "90d"];
        let mut track = SegmentTrack::new(format!("{}:rng", self.key), "Time range")
            .role(Role::TabList)
            .size(ButtonSize::Compact)
            .selected(Some(self.range_idx));
        for lbl in ranges {
            track = track.segment(Segment::new(lbl));
        }
        let seg = track.build_with(cx, |i, cell| {
            let mut cell = cell
                .key(format!("{}:rng:{i}", self.key))
                .role(Role::Tab)
                .label(ranges[i])
                .selected(self.range_idx == i)
                .focusable();
            if let Some(cb) = &self.on_range {
                let f = Rc::clone(cb);
                cell = cell.on_press_with(move |s, a| f(s, a, i));
            }
            cell
        });

        let header = row()
            .w_full()
            .align(Align::Center)
            .gap(10.0)
            .child(
                col()
                    .grow(1.0)
                    .gap(2.0)
                    .child(
                        text(self.title)
                            .font_size(t.text.md.size)
                            .weight(t.text.weight.semibold)
                            .color(c.text_strong),
                    )
                    .child(
                        StatusIndicator::state(StatusState::Online)
                            .pulse(false)
                            .label("Live telemetry · 120 Hz Metal")
                            .build(cx),
                    ),
            )
            .child(seg);

        let mut kpi_row = row().w_full().gap(8.0);
        for k in self.kpis {
            kpi_row = kpi_row.child(card_frame(
                t,
                CardStyle::Sunken,
                col()
                    .w(0.0)
                    .grow(1.0)
                    .pad(10.0)
                    .gap(4.0)
                    .child(text(k.label).font_size(t.text.xs.size).color(c.text_muted))
                    .child(
                        row()
                            .w_full()
                            .align(Align::Center)
                            .gap(6.0)
                            .child(
                                text(k.value)
                                    .tabular_nums()
                                    .font_size(t.text.lg.size)
                                    .weight(t.text.weight.bold)
                                    .color(c.text_strong)
                                    .grow(1.0),
                            )
                            .child(Tag::new(k.delta).tone(k.tone).build(cx)),
                    ),
            ));
        }

        let charts_row = row()
            .w_full()
            .align(Align::Stretch)
            .gap(10.0)
            .child(
                col().w(0.0).grow(1.35).child(
                    LineChart::new(format!("{}:line", self.key), "Throughput", self.series)
                        .x_labels(self.x_labels)
                        .height(148.0)
                        .build(cx),
                ),
            )
            .child(card_frame(
                t,
                CardStyle::Panel,
                col()
                    .w(0.0)
                    .grow(1.0)
                    .pad(12.0)
                    .justify(Justify::Center)
                    .child(
                        PieChart::new(format!("{}:donut", self.key), "Runtime share", self.slices)
                            .size(118.0)
                            .framed(false)
                            .center("99.9%", "uptime")
                            .build(cx),
                    ),
            ));

        card_frame(
            t,
            CardStyle::Raised,
            col()
                .key(self.key)
                .role(Role::Region)
                .label("Analytics dashboard")
                .w_full()
                .pad(14.0)
                .gap(12.0)
                .child(header)
                .child(kpi_row)
                .child(charts_row),
        )
    }
}

// ---------------------------------------------------------------------------
// 4. SettingsPageBlock (Full Desktop Preferences Shell)
// ---------------------------------------------------------------------------

/// Active preferences tab in a [`SettingsPageBlock`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SettingsTab {
    /// Core workspace preferences & switches.
    #[default]
    General,
    /// Embedded live [`ApiKeyManager`].
    ApiKeys,
    /// Embedded live [`UsageMeter`].
    Billing,
}

/// Complete desktop Preferences / Settings page block with
/// left category navigation and live composed General toggles, [`ApiKeyManager`], and
/// [`UsageMeter`] panes.
pub struct SettingsPageBlock<S> {
    key: Key,
    tab: SettingsTab,
    gpu_accel: bool,
    auto_update: bool,
    telemetry: bool,
    keys: Vec<ApiKeyEntry>,
    quotas: Vec<UsageQuota>,
    on_tab: Option<Handler<S, SettingsTab>>,
    on_toggle_setting: Option<Handler<S, &'static str>>,
}

impl<S: 'static> SettingsPageBlock<S> {
    /// Creates a desktop settings page composition.
    pub fn new(
        key: impl Into<Key>,
        tab: SettingsTab,
        gpu_accel: bool,
        auto_update: bool,
        telemetry: bool,
        keys: impl IntoIterator<Item = ApiKeyEntry>,
        quotas: impl IntoIterator<Item = UsageQuota>,
    ) -> SettingsPageBlock<S> {
        SettingsPageBlock {
            key: key.into(),
            tab,
            gpu_accel,
            auto_update,
            telemetry,
            keys: keys.into_iter().collect(),
            quotas: quotas.into_iter().collect(),
            on_tab: None,
            on_toggle_setting: None,
        }
    }

    /// Called when switching preferences categories.
    pub fn on_tab(mut self, f: impl Fn(&mut S, &mut Act, SettingsTab) + 'static) -> Self {
        self.on_tab = Some(Rc::new(f));
        self
    }

    /// Called when toggling one of the General preference switches (`"gpu"`, `"update"`, `"telemetry"`).
    pub fn on_toggle_setting(
        mut self,
        f: impl Fn(&mut S, &mut Act, &'static str) + 'static,
    ) -> Self {
        self.on_toggle_setting = Some(Rc::new(f));
        self
    }

    /// Builds the settings page block element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;

        let sections = [
            (SettingsTab::General, "General", Builtin::Settings),
            (SettingsTab::ApiKeys, "API Keys", Builtin::KeyRound),
            (SettingsTab::Billing, "Billing & Usage", Builtin::ChartLine),
        ];
        let mut nav = Tabs::new(
            format!("{}:tab", self.key),
            "Settings sections",
            sections
                .iter()
                .map(|&(tb, lbl, glyph)| TabItem::new(lbl).icon(glyph).id(format!("{tb:?}"))),
        )
        .vertical(true)
        .selected(
            sections
                .iter()
                .position(|&(tb, ..)| tb == self.tab)
                .unwrap_or(0),
        );
        if let Some(cb) = &self.on_tab {
            let f = Rc::clone(cb);
            nav = nav.on_select(move |s, a, i| f(s, a, sections[i].0));
        }
        let nav = nav.build(cx).w(164.0).shrink(0.0).align_self(Align::Start);

        let pane: El<S> = match self.tab {
            SettingsTab::General => {
                let mut rows = card_frame(t, CardStyle::Sunken, col().w_full());
                for (i, (slug, title, desc, val)) in [
                    (
                        "gpu",
                        "Metal 120 Hz acceleration",
                        "Use unified GPU instancing for text, SDF shapes, and springs.",
                        self.gpu_accel,
                    ),
                    (
                        "update",
                        "Automatic delta updates",
                        "Download verified background updates without interrupting work.",
                        self.auto_update,
                    ),
                    (
                        "telemetry",
                        "Anonymous crash diagnostics",
                        "Send anonymized panic backtraces to improve stability.",
                        self.telemetry,
                    ),
                ]
                .into_iter()
                .enumerate()
                {
                    if i > 0 {
                        rows = rows.child(Divider::horizontal().build(cx));
                    }
                    let mut sw = Switch::new(format!("{}:sw:{slug}", self.key), title)
                        .on(val)
                        .hide_label();
                    if let Some(ref cb) = self.on_toggle_setting {
                        let f = Rc::clone(cb);
                        sw = sw.on_change(move |s, a, _| f(s, a, slug));
                    }
                    rows = rows.child(
                        row()
                            .w_full()
                            .pad_xy(12.0, 10.0)
                            .gap(12.0)
                            .align(Align::Center)
                            .child(
                                col()
                                    .grow(1.0)
                                    .gap(2.0)
                                    .child(
                                        text(title)
                                            .font_size(t.text.xs.size)
                                            .weight(t.text.weight.semibold)
                                            .color(c.text_strong),
                                    )
                                    .child(
                                        text(desc).font_size(t.text.xs.size).color(c.text_muted),
                                    ),
                            )
                            .child(sw.build(cx)),
                    );
                }
                rows
            }
            SettingsTab::ApiKeys => {
                ApiKeyManager::new(format!("{}:ak", self.key), self.keys).build(cx)
            }
            SettingsTab::Billing => UsageMeter::new(
                format!("{}:um", self.key),
                "Pro Plan",
                "Resets in 14 days",
                self.quotas,
            )
            .build(cx),
        };

        card_frame(
            t,
            CardStyle::Raised,
            row()
                .key(self.key)
                .role(Role::Region)
                .label("Settings page")
                .w_full()
                .pad(14.0)
                .gap(14.0)
                .align(Align::Start)
                .child(nav)
                .child(col().w(0.0).grow(1.0).child(pane)),
        )
    }
}

// ---------------------------------------------------------------------------
// 5. AiWorkspaceBlock (AI Desktop Shell)
// ---------------------------------------------------------------------------

/// The words an [`AiWorkspaceBlock`]'s composer says, which the app gives (the kit has none of
/// its own).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AiWorkspaceLabels {
    /// The prompt field's name and placeholder ("Ask Weft Agent anything…").
    pub prompt: String,
    /// The send button's name for tools ("Send prompt").
    pub send: String,
    /// What the tool call's finished status is called ("Done").
    pub done: String,
}

/// Complete 21st-century AI desktop client layout combining [`NavigationRail`], a collapsible
/// conversation thread list, an active model badge, live [`ReasoningCard`] + [`ToolCallCard`],
/// and an inline prompt composer.
pub struct AiWorkspaceBlock<S> {
    key: Key,
    labels: AiWorkspaceLabels,
    active_rail: String,
    active_thread: usize,
    reasoning_open: bool,
    draft: String,
    on_rail: Option<Handler<S, String>>,
    on_thread: Option<Handler<S, usize>>,
    on_toggle_reasoning: Option<Action<S>>,
    on_draft: Option<Handler<S, String>>,
    on_send: Option<Action<S>>,
}

impl<S: 'static> AiWorkspaceBlock<S> {
    /// Creates an interactive AI desktop workspace shell whose composer says `labels`.
    pub fn new(
        key: impl Into<Key>,
        labels: AiWorkspaceLabels,
        active_rail: impl Into<String>,
        active_thread: usize,
        reasoning_open: bool,
        draft: impl Into<String>,
    ) -> AiWorkspaceBlock<S> {
        AiWorkspaceBlock {
            key: key.into(),
            labels,
            active_rail: active_rail.into(),
            active_thread,
            reasoning_open,
            draft: draft.into(),
            on_rail: None,
            on_thread: None,
            on_toggle_reasoning: None,
            on_draft: None,
            on_send: None,
        }
    }

    /// Called when an activity bar icon is clicked.
    pub fn on_rail(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_rail = Some(Rc::new(f));
        self
    }

    /// Called when switching threads.
    pub fn on_thread(mut self, f: impl Fn(&mut S, &mut Act, usize) + 'static) -> Self {
        self.on_thread = Some(Rc::new(f));
        self
    }

    /// Called when expanding/collapsing the Chain-of-Thought reasoning card.
    pub fn on_toggle_reasoning(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_toggle_reasoning = Some(Rc::new(f));
        self
    }

    /// Called when typing in the prompt composer.
    pub fn on_draft(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_draft = Some(Rc::new(f));
        self
    }

    /// Called when pressing Send.
    pub fn on_send(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_send = Some(Rc::new(f));
        self
    }

    /// Builds the AI desktop workspace element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;

        let mut rail = NavigationRail::new(
            format!("{}:rail", self.key),
            "Navigation rail",
            [
                RailItem::new("chat", "Chats", Builtin::Bot).badge(2),
                RailItem::new("files", "Files", Builtin::Folder),
                RailItem::new("search", "Search", Builtin::Search),
            ],
            &self.active_rail,
        )
        .compact(true)
        .bottom_items([RailItem::new("cfg", "Settings", Builtin::Settings)]);
        if let Some(cb) = self.on_rail {
            rail = rail.on_select(move |s, a, id| cb(s, a, id));
        }

        let mut threads = col().w(156.0).shrink(0.0).gap(3.0).child(
            text("Threads")
                .font_size(t.text.xs.size)
                .weight(t.text.weight.semibold)
                .color(c.text_muted)
                .pad_xy(6.0, 2.0),
        );
        for (i, (title, meta)) in [
            ("Metal 120Hz shader", "2m ago"),
            ("Zinc token audit", "1h ago"),
            ("Release v0.2 notes", "Yesterday"),
        ]
        .iter()
        .enumerate()
        {
            let active = self.active_thread == i;
            let mut row_el = col()
                .key(format!("{}:th:{i}", self.key))
                .role(Role::ListItem)
                .label(*title)
                .selected(active)
                .w_full()
                .pad_xy(8.0, 6.0)
                .gap(1.0)
                .radius(t.radii.small)
                .fill(if active {
                    selected_fill(t)
                } else {
                    Color::TRANSPARENT
                })
                .hover_fill(if active { hover_selected(t) } else { hover(t) })
                .pressed_fill(held(t))
                .animate(quick(t))
                .child(
                    text(*title)
                        .font_size(t.text.xs.size)
                        .weight(if active {
                            t.text.weight.semibold
                        } else {
                            t.text.weight.medium
                        })
                        .color(c.text_strong),
                )
                .child(text(*meta).font_size(t.text.xs.size).color(c.text_muted));
            if let Some(ref cb) = self.on_thread {
                let f = Rc::clone(cb);
                row_el = row_el.on_press_with(move |s, a| f(s, a, i));
            }
            threads = threads.child(pressable(t, row_el, false));
        }

        let mut reasoning = ReasoningCard::new(
            format!("{}:reason", self.key),
            "Thought for 1.1s · 2 steps",
            "Verified GPU SDF shader batching.",
        )
        .steps([
            ReasoningStep::done("Inspect Metal instanced vertex buffer").duration("0.5s"),
            ReasoningStep::done("Verify 120 Hz frame pacing (< 2.4 ms)").duration("0.6s"),
        ])
        .open(self.reasoning_open);
        if let Some(cb) = self.on_toggle_reasoning {
            reasoning = reasoning.on_toggle(move |s, a| cb(s, a));
        }

        let tool_card = ToolCallCard::new(
            format!("{}:tool", self.key),
            "cargo_bench",
            ToolStatus::Done,
            self.labels.done.clone(),
        )
        .latency("2.39 ms")
        .args("crate = \"weft-kit\", target = \"metal\"")
        .result("120.0 FPS, 2.39 ms p99, 0 drops")
        .build(cx);

        let l = self.labels;
        let mut field = TextInput::new(format!("{}:draft", self.key), l.prompt.clone(), self.draft)
            .placeholder(l.prompt);
        if let Some(cb) = self.on_draft {
            field = field.on_change(move |s, a, v| cb(s, a, v));
        }
        let mut send_btn = IconButton::new(format!("{}:send", self.key), l.send, Builtin::Send)
            .variant(ButtonVariant::Primary)
            .size(ButtonSize::Medium);
        if let Some(cb) = self.on_send {
            let f = Rc::clone(&cb);
            field = field.on_submit(move |s, a| f(s, a));
            send_btn = send_btn.on_press(move |s, a| cb(s, a));
        }

        let composer = row()
            .w_full()
            .align(Align::Center)
            .gap(t.spacing.s2)
            .child(field.build(cx).w(0.0).grow(1.0).min_w(0.0))
            .child(send_btn.build(cx));

        let stage = col()
            .w(0.0)
            .grow(1.0)
            .gap(8.0)
            .child(
                row()
                    .w_full()
                    .align(Align::Center)
                    .gap(8.0)
                    .child(
                        text("Metal 120Hz shader")
                            .font_size(t.text.sm.size)
                            .weight(t.text.weight.semibold)
                            .color(c.text_strong)
                            .grow(1.0),
                    )
                    .child(
                        Tag::new("Atlas 4.5 Pro")
                            .tone(Tone::Accent)
                            .icon(Builtin::Brain)
                            .build(cx),
                    ),
            )
            .child(reasoning.build(cx))
            .child(tool_card)
            .child(composer);

        card_frame(
            t,
            CardStyle::Raised,
            row()
                .key(self.key)
                .role(Role::Region)
                .label("AI desktop workspace")
                .w_full()
                .pad(10.0)
                .gap(10.0)
                .align(Align::Start)
                .child(rail.build(cx))
                .child(threads)
                .child(Divider::vertical().build(cx))
                .child(stage),
        )
    }
}

// ---------------------------------------------------------------------------
// 6. OnboardingBlock (Interactive Multi-Step Workspace Setup)
// ---------------------------------------------------------------------------

/// One selectable role tile inside an [`OnboardingBlock`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OnboardingRole {
    /// Role id.
    pub id: String,
    /// Display title.
    pub title: String,
    /// One-line description.
    pub detail: String,
    /// Leading vector icon.
    pub glyph: Builtin,
}

impl OnboardingRole {
    /// Creates an onboarding role card option.
    pub fn new(
        id: impl Into<String>,
        title: impl Into<String>,
        detail: impl Into<String>,
        glyph: Builtin,
    ) -> OnboardingRole {
        OnboardingRole {
            id: id.into(),
            title: title.into(),
            detail: detail.into(),
            glyph,
        }
    }
}

/// The words an [`OnboardingBlock`]'s workspace field says, which the app gives (the kit has
/// none of its own).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OnboardingLabels {
    /// The workspace field's name and placeholder ("Workspace name").
    pub workspace: String,
}

/// Interactive onboarding & workspace setup block combining
/// step indicators, selectable role cards, a workspace name field, and a primary Launch CTA.
pub struct OnboardingBlock<S> {
    key: Key,
    labels: OnboardingLabels,
    workspace_name: String,
    roles: Vec<OnboardingRole>,
    selected_role: String,
    on_workspace: Option<Handler<S, String>>,
    on_role: Option<Handler<S, String>>,
    on_launch: Option<Action<S>>,
}

impl<S: 'static> OnboardingBlock<S> {
    /// Creates an onboarding setup block whose workspace field says `labels`.
    pub fn new(
        key: impl Into<Key>,
        labels: OnboardingLabels,
        workspace_name: impl Into<String>,
        roles: impl IntoIterator<Item = OnboardingRole>,
        selected_role: impl Into<String>,
    ) -> OnboardingBlock<S> {
        OnboardingBlock {
            key: key.into(),
            labels,
            workspace_name: workspace_name.into(),
            roles: roles.into_iter().collect(),
            selected_role: selected_role.into(),
            on_workspace: None,
            on_role: None,
            on_launch: None,
        }
    }

    /// Called when the workspace name changes.
    pub fn on_workspace(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_workspace = Some(Rc::new(f));
        self
    }

    /// Called when selecting a role card.
    pub fn on_role(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_role = Some(Rc::new(f));
        self
    }

    /// Called when clicking Launch workspace.
    pub fn on_launch(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_launch = Some(Rc::new(f));
        self
    }

    /// Builds the onboarding block element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;

        let hint = self.labels.workspace;
        let mut ws_in = TextInput::new(
            format!("{}:ws", self.key),
            hint.clone(),
            self.workspace_name,
        )
        .placeholder(hint)
        .leading_icon(Builtin::Blocks);
        if let Some(cb) = self.on_workspace {
            ws_in = ws_in.on_change(move |s, a, v| cb(s, a, v));
        }
        let ws_in = ws_in.build(cx);

        let selected = self.roles.iter().position(|r| r.id == self.selected_role);
        let ids: Vec<String> = self.roles.iter().map(|r| r.id.clone()).collect();
        let mut cards = RadioCards::new(
            format!("{}:r", self.key),
            "Workspace role",
            self.roles
                .into_iter()
                .map(|r| RadioCard::new(r.title).description(r.detail).icon(r.glyph)),
        )
        .selected(selected);
        if let Some(cb) = self.on_role {
            cards = cards.on_select(move |s, a, i| cb(s, a, ids[i].clone()));
        }
        let cards = cards.build(cx);

        let mut launch = Button::new(format!("{}:launch", self.key), "Launch workspace")
            .variant(ButtonVariant::Primary)
            .size(ButtonSize::Small)
            .icon(Builtin::Rocket);
        if let Some(cb) = self.on_launch {
            launch = launch.on_press(move |s, a| cb(s, a));
        }

        card_frame(t, CardStyle::Raised, col()
            .key(self.key)
            .role(Role::Region)
            .label("Workspace onboarding")
            .w_full()
            .pad(16.0)
            .gap(12.0)
            .child(
                row()
                    .w_full()
                    .align(Align::Center)
                    .gap(8.0)
                    .child(
                        col()
                            .grow(1.0)
                            .gap(2.0)
                            .child(
                                text("Set up your workspace")
                                    .font_size(t.text.md.size)
                                    .weight(t.text.weight.semibold)
                                    .color(c.text_strong),
                            )
                            .child(
                                text(
                                    "Tailor default shortcuts, layout density, and starter panels.",
                                )
                                .font_size(t.text.xs.size)
                                .color(c.text_muted),
                            ),
                    )
                    .child(
                        text("Step 2 of 2")
                            .tabular_nums()
                            .font_size(t.text.xs.size)
                            .color(c.text_muted),
                    ),
            )
            .child(ws_in)
            .child(cards)
            .child(row().w_full().justify(Justify::End).child(launch.build(cx))))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hero_stat_and_dashboard_kpi_store_fields() {
        let st = HeroStat::new("120 Hz", "Metal GPU");
        assert_eq!(st.value, "120 Hz");
        let kpi = DashboardKpi::new("Frame p99", "2.39 ms", "-12%", Tone::Success);
        assert_eq!(kpi.tone, Tone::Success);
    }

    #[test]
    fn auth_mode_and_settings_tab_have_sensible_defaults() {
        assert_eq!(AuthMode::default(), AuthMode::SignIn);
        assert_eq!(SettingsTab::default(), SettingsTab::General);
    }
}
