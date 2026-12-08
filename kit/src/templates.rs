//! High-level composed page sections, heroes, and 21st-century desktop & SaaS templates
//! combining atomic `weft-kit` primitives into production-ready layouts:
//! [`HeroSection`], [`AuthCard`], [`DashboardBlock`], [`SettingsPageBlock`],
//! [`AiWorkspaceBlock`], and [`OnboardingBlock`].

use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Color, Cx, El, Family, Justify, Key, Role, TextAlign, col, el, icon, row,
    text, text_field,
};

use crate::agent_ui::{ReasoningCard, ReasoningStep, ToolCallCard, ToolStatus};
use crate::app_patterns::{NavigationRail, RailItem};
use crate::chart::{LineChart, LineSeries};
use crate::check::Switch;
use crate::choice::Tone;
use crate::desktop_pro::{ApiKeyEntry, ApiKeyManager, UsageMeter, UsageQuota};
use crate::donut_chart::{DonutChart, DonutSlice};
use crate::look::{
    Action, Handler, held, held_surface, hover, hover_selected, hover_surface, input_font_size,
    pressable, quick, selected_fill, tone_ink, tone_tint,
};
use crate::snippet::Snippet;
use crate::status_indicator::{StatusIndicator, StatusState};

// ---------------------------------------------------------------------------
// 1. HeroSection (21st-Century Product Hero + CLI Snippet + Trust Bar)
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
/// copyable CLI [`Snippet`], and a 4-up trust/metrics footer bar.
pub struct HeroSection<S> {
    key: Key,
    badge: String,
    headline: String,
    subtitle: String,
    primary_cta: String,
    secondary_cta: Option<String>,
    command: Option<String>,
    command_copied: bool,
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

    /// Embeds a copyable CLI install [`Snippet`] beneath the CTA buttons.
    pub fn command(mut self, cmd: impl Into<String>, copied: bool) -> Self {
        self.command = Some(cmd.into());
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

        let announcement = row()
            .h(24.0)
            .pad_xy(10.0, 0.0)
            .center()
            .radius(t.radii.pill)
            .fill(tone_tint(t, Tone::Accent))
            .border(1.0, c.accent.with_alpha(0.32))
            .child(
                text(self.badge)
                    .font_size(11.0)
                    .weight(t.text.weight.semibold)
                    .color(tone_ink(t, Tone::Accent)),
            );

        let mut primary = row()
            .key(format!("{}:pri", self.key))
            .role(Role::Button)
            .pressed_scale(crate::look::PRESS_SCALE)
            .label(self.primary_cta.clone())
            .h(34.0)
            .pad_xy(16.0, 0.0)
            .center()
            .radius(t.radii.medium)
            .fill(c.accent)
            .hover_fill(hover_surface(t, c.accent))
            .pressed_fill(held_surface(t, c.accent))
            .animate(quick(t))
            .child(
                text(self.primary_cta)
                    .font_size(t.text.sm.size)
                    .weight(t.text.weight.semibold)
                    .color(c.on_accent),
            );
        if let Some(cb) = self.on_primary {
            primary = primary.on_press_with(move |s, a| cb(s, a));
        }

        let mut ctas = row()
            .align(Align::Center)
            .gap(8.0)
            .child(pressable(t, primary, false).focus_ring(c.focus_ring));

        if let Some(sec_lbl) = self.secondary_cta {
            let mut sec = row()
                .key(format!("{}:sec", self.key))
                .role(Role::Button)
                .pressed_scale(crate::look::PRESS_SCALE)
                .label(sec_lbl.clone())
                .h(34.0)
                .pad_xy(14.0, 0.0)
                .center()
                .radius(t.radii.medium)
                .fill(c.sunken)
                .hover_fill(hover_surface(t, c.sunken))
                .pressed_fill(held_surface(t, c.sunken))
                .border(1.0, c.line)
                .animate(quick(t))
                .child(
                    text(sec_lbl)
                        .font_size(t.text.sm.size)
                        .weight(t.text.weight.medium)
                        .color(c.text_strong),
                );
            if let Some(cb) = self.on_secondary {
                sec = sec.on_press_with(move |s, a| cb(s, a));
            }
            ctas = ctas.child(pressable(t, sec, false).focus_ring(c.focus_ring));
        }

        let mut center_col = col()
            .w_full()
            .align(Align::Center)
            .pad_xy(24.0, 24.0)
            .gap(12.0)
            .child(announcement)
            .child(
                text(self.headline)
                    .font_size(26.0)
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
            let mut snip =
                Snippet::new(format!("{}:snip", self.key), cmd).copied(self.command_copied);
            if let Some(cb) = self.on_copy_command {
                snip = snip.on_copy(move |s, a| cb(s, a));
            }
            center_col = center_col.child(el().w_full().max_w(360.0).child(snip.build(cx)));
        }

        let mut shell = col()
            .key(self.key)
            .role(Role::Region)
            .label("Hero section")
            .w_full()
            .fill(c.raised)
            .border(1.0, c.line)
            .radius(t.radii.large)
            .clip()
            .child(center_col);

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
                                .family(Family::Mono)
                                .font_size(t.text.md.size)
                                .weight(t.text.weight.bold)
                                .color(c.text_strong),
                        )
                        .child(text(st.label).font_size(11.0).color(c.text_muted)),
                );
            }
            shell = shell.child(el().w_full().h(1.0).fill(c.line)).child(bar);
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

/// Complete authentication card block combining
/// a Sign in / Create account segmented switch, OAuth provider buttons, email & password
/// inputs with visibility toggle, and primary submit CTA.
pub struct AuthCard<S> {
    key: Key,
    mode: AuthMode,
    email: String,
    password: String,
    show_password: bool,
    on_mode: Option<Handler<S, AuthMode>>,
    on_email: Option<Handler<S, String>>,
    on_password: Option<Handler<S, String>>,
    on_toggle_password: Option<Action<S>>,
    on_oauth: Option<Handler<S, String>>,
    on_submit: Option<Action<S>>,
}

impl<S: 'static> AuthCard<S> {
    /// Creates an authentication card block.
    pub fn new(
        key: impl Into<Key>,
        mode: AuthMode,
        email: impl Into<String>,
        password: impl Into<String>,
    ) -> AuthCard<S> {
        AuthCard {
            key: key.into(),
            mode,
            email: email.into(),
            password: password.into(),
            show_password: false,
            on_mode: None,
            on_email: None,
            on_password: None,
            on_toggle_password: None,
            on_oauth: None,
            on_submit: None,
        }
    }

    /// Sets whether the password input is revealed.
    pub fn show_password(mut self, on: bool) -> Self {
        self.show_password = on;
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

    /// Called when an OAuth provider button is clicked.
    pub fn on_oauth(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_oauth = Some(Rc::new(f));
        self
    }

    /// Called when submitting the form.
    pub fn on_submit(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_submit = Some(Rc::new(f));
        self
    }

    /// Builds the authentication card element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;

        let mode_btn = |lbl: &str, m: AuthMode| {
            let active = self.mode == m;
            let mut b = row()
                .key(format!("{}:mode:{m:?}", self.key))
                .role(Role::Tab)
                .label(lbl)
                .selected(active)
                .w(0.0)
                .grow(1.0)
                .h(26.0)
                .center()
                .radius(t.radii.small)
                .fill(if active { c.raised } else { Color::TRANSPARENT })
                .hover_fill(if active {
                    hover_surface(t, c.raised)
                } else {
                    hover(t)
                })
                .animate(quick(t))
                .child(
                    text(lbl)
                        .font_size(t.text.xs.size)
                        .weight(if active {
                            t.text.weight.semibold
                        } else {
                            t.text.weight.medium
                        })
                        .color(if active { c.text_strong } else { c.text_muted }),
                );
            if let Some(ref cb) = self.on_mode {
                let f = Rc::clone(cb);
                b = b.on_press_with(move |s, a| f(s, a, m));
            }
            pressable(t, b, false)
        };

        let mode_switch = row()
            .w_full()
            .pad(3.0)
            .gap(2.0)
            .fill(c.sunken)
            .border(1.0, c.line)
            .radius(t.radii.medium)
            .child(mode_btn("Sign in", AuthMode::SignIn))
            .child(mode_btn("Create account", AuthMode::SignUp));

        let mut oauth_row = row().w_full().gap(8.0);
        for (id, lbl, glyph) in [
            ("passkey", "Passkey", Builtin::KeyRound),
            ("sso", "SAML SSO", Builtin::Shield),
        ] {
            let mut btn = row()
                .key(format!("{}:oauth:{id}", self.key))
                .role(Role::Button)
                .pressed_scale(crate::look::PRESS_SCALE)
                .label(format!("Continue with {lbl}"))
                .w(0.0)
                .grow(1.0)
                .h(32.0)
                .gap(6.0)
                .center()
                .radius(t.radii.small)
                .fill(c.sunken)
                .hover_fill(hover_surface(t, c.sunken))
                .pressed_fill(held_surface(t, c.sunken))
                .border(1.0, c.line)
                .animate(quick(t))
                .child(icon(glyph).size(13.0).color(c.text_strong).into())
                .child(
                    text(lbl)
                        .font_size(t.text.xs.size)
                        .weight(t.text.weight.medium)
                        .color(c.text_strong),
                );
            if let Some(ref cb) = self.on_oauth {
                let f = Rc::clone(cb);
                let provider = lbl.to_string();
                btn = btn.on_press_with(move |s, a| f(s, a, provider.clone()));
            }
            oauth_row = oauth_row.child(pressable(t, btn, false));
        }

        let divider = row()
            .w_full()
            .align(Align::Center)
            .gap(8.0)
            .child(el().grow(1.0).h(1.0).fill(c.line))
            .child(
                text("or continue with email")
                    .font_size(11.0)
                    .color(c.text_muted),
            )
            .child(el().grow(1.0).h(1.0).fill(c.line));

        let email_key = format!("{}:email", self.key);
        let email_focused = cx.is_focused(&email_key);
        let mut email_in = text_field(&self.email)
            .key(email_key)
            .placeholder("you@company.dev")
            .w(0.0)
            .grow(1.0)
            .font_size(input_font_size(t))
            .color(c.text_strong)
            .focus_ring(Color::TRANSPARENT);
        if let Some(cb) = self.on_email {
            email_in = email_in.on_change(move |s, a, v: &str| cb(s, a, v.to_string()));
        }
        let email_box = row()
            .w_full()
            .h(34.0)
            .pad_xy(10.0, 0.0)
            .gap(8.0)
            .align(Align::Center)
            .fill(c.sunken)
            .border(1.0, if email_focused { c.accent } else { c.line })
            .radius(t.radii.small)
            .child(icon(Builtin::Mail).size(13.0).color(c.text_muted).into())
            .child(email_in);

        let pass_display = if self.show_password {
            self.password.clone()
        } else {
            "•".repeat(self.password.chars().count())
        };
        let pass_key = format!("{}:pass", self.key);
        let pass_focused = cx.is_focused(&pass_key);
        let mut pass_in = text_field(&pass_display)
            .key(pass_key)
            .placeholder("Password")
            .w(0.0)
            .grow(1.0)
            .font_size(input_font_size(t))
            .color(c.text_strong)
            .focus_ring(Color::TRANSPARENT);
        if let Some(cb) = self.on_password {
            pass_in = pass_in.on_change(move |s, a, v: &str| cb(s, a, v.to_string()));
        }
        let mut eye_btn = row()
            .key(format!("{}:eye", self.key))
            .role(Role::Button)
            .pressed_scale(crate::look::PRESS_SCALE)
            .label("Toggle password visibility")
            .size(24.0, 24.0)
            .shrink(0.0)
            .center()
            .radius(t.radii.small)
            .fill(Color::TRANSPARENT)
            .hover_fill(hover(t))
            .pressed_fill(held(t))
            .animate(quick(t))
            .child(
                icon(if self.show_password {
                    Builtin::EyeOff
                } else {
                    Builtin::Eye
                })
                .size(13.0)
                .color(c.text_muted)
                .into(),
            );
        if let Some(cb) = self.on_toggle_password {
            eye_btn = eye_btn.on_press_with(move |s, a| cb(s, a));
        }
        // 24px eye button inside 34px bordered box (inner 32px) -> 4px symmetric inset
        let pass_box = row()
            .w_full()
            .h(34.0)
            .pad_edges(weft::Edges {
                top: 0.0,
                right: 4.0,
                bottom: 0.0,
                left: 10.0,
            })
            .gap(8.0)
            .align(Align::Center)
            .fill(c.sunken)
            .border(1.0, if pass_focused { c.accent } else { c.line })
            .radius(t.radii.small)
            .child(
                icon(Builtin::KeyRound)
                    .size(13.0)
                    .color(c.text_muted)
                    .into(),
            )
            .child(pass_in)
            .child(pressable(t, eye_btn, false));

        let submit_lbl = match self.mode {
            AuthMode::SignIn => "Sign in to workspace",
            AuthMode::SignUp => "Create workspace account",
        };
        let mut submit = row()
            .key(format!("{}:submit", self.key))
            .role(Role::Button)
            .pressed_scale(crate::look::PRESS_SCALE)
            .label(submit_lbl)
            .w_full()
            .h(34.0)
            .center()
            .radius(t.radii.small)
            .fill(c.accent)
            .hover_fill(hover_surface(t, c.accent))
            .pressed_fill(held_surface(t, c.accent))
            .animate(quick(t))
            .child(
                text(submit_lbl)
                    .font_size(t.text.xs.size)
                    .weight(t.text.weight.semibold)
                    .color(c.on_accent),
            );
        if let Some(cb) = self.on_submit {
            submit = submit.on_press_with(move |s, a| cb(s, a));
        }

        col()
            .key(self.key)
            .role(Role::Region)
            .label("Authentication")
            .w_full()
            .pad(16.0)
            .gap(12.0)
            .fill(c.raised)
            .border(1.0, c.line)
            .radius(t.radii.large)
            .child(mode_switch)
            .child(oauth_row)
            .child(divider)
            .child(col().w_full().gap(8.0).child(email_box).child(pass_box))
            .child(pressable(t, submit, false).focus_ring(c.focus_ring))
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
/// smooth [`LineChart`], and a GPU [`DonutChart`] breakdown.
pub struct DashboardBlock<S> {
    key: Key,
    title: String,
    range_idx: usize,
    kpis: Vec<DashboardKpi>,
    series: Vec<LineSeries>,
    x_labels: Vec<String>,
    slices: Vec<DonutSlice>,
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
        slices: impl IntoIterator<Item = DonutSlice>,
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

        let mut seg = row()
            .pad(3.0)
            .gap(2.0)
            .fill(c.sunken)
            .border(1.0, c.line)
            .radius(t.radii.medium);
        for (i, lbl) in ["7d", "30d", "90d"].iter().enumerate() {
            let active = self.range_idx == i;
            let mut b = row()
                .key(format!("{}:rng:{i}", self.key))
                .role(Role::Tab)
                .label(*lbl)
                .selected(active)
                .h(22.0)
                .pad_xy(8.0, 0.0)
                .center()
                .radius(t.radii.small)
                .fill(if active { c.raised } else { Color::TRANSPARENT })
                .hover_fill(if active {
                    hover_surface(t, c.raised)
                } else {
                    hover(t)
                })
                .animate(quick(t))
                .child(
                    text(*lbl)
                        .family(Family::Mono)
                        .font_size(11.0)
                        .weight(if active {
                            t.text.weight.semibold
                        } else {
                            t.text.weight.medium
                        })
                        .color(if active { c.text_strong } else { c.text_muted }),
                );
            if let Some(ref cb) = self.on_range {
                let f = Rc::clone(cb);
                b = b.on_press_with(move |s, a| f(s, a, i));
            }
            seg = seg.child(pressable(t, b, false));
        }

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
            kpi_row = kpi_row.child(
                col()
                    .w(0.0)
                    .grow(1.0)
                    .pad(10.0)
                    .gap(4.0)
                    .fill(c.sunken)
                    .border(1.0, c.line)
                    .radius(t.radii.medium)
                    .child(text(k.label).font_size(11.0).color(c.text_muted))
                    .child(
                        row()
                            .w_full()
                            .align(Align::Center)
                            .gap(6.0)
                            .child(
                                text(k.value)
                                    .family(Family::Mono)
                                    .font_size(17.0)
                                    .weight(t.text.weight.bold)
                                    .color(c.text_strong)
                                    .grow(1.0),
                            )
                            .child(
                                row()
                                    .h(18.0)
                                    .pad_xy(6.0, 0.0)
                                    .center()
                                    .radius(t.radii.pill)
                                    .fill(tone_tint(t, k.tone))
                                    .child(
                                        text(k.delta)
                                            .family(Family::Mono)
                                            .font_size(11.0)
                                            .weight(t.text.weight.semibold)
                                            .color(tone_ink(t, k.tone)),
                                    ),
                            ),
                    ),
            );
        }

        let charts_row = row()
            .w_full()
            .align(Align::Start)
            .gap(10.0)
            .child(
                col().w(0.0).grow(1.35).child(
                    LineChart::new(format!("{}:line", self.key), "Throughput", self.series)
                        .x_labels(self.x_labels)
                        .size(340.0, 148.0)
                        .build(cx),
                ),
            )
            .child(
                col()
                    .w(0.0)
                    .grow(1.0)
                    .pad(12.0)
                    .fill(c.raised)
                    .border(1.0, c.line)
                    .radius(t.radii.medium)
                    .child(
                        DonutChart::new(
                            format!("{}:donut", self.key),
                            "Runtime share",
                            self.slices,
                        )
                        .size(118.0)
                        .center("99.9%", "uptime")
                        .build(cx),
                    ),
            );

        col()
            .key(self.key)
            .role(Role::Region)
            .label("Analytics dashboard")
            .w_full()
            .pad(14.0)
            .gap(12.0)
            .fill(c.raised)
            .border(1.0, c.line)
            .radius(t.radii.large)
            .child(header)
            .child(kpi_row)
            .child(charts_row)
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

        let mut nav = col().w(144.0).shrink(0.0).gap(3.0);
        for (tb, lbl, glyph) in [
            (SettingsTab::General, "General", Builtin::Settings),
            (SettingsTab::ApiKeys, "API Keys", Builtin::KeyRound),
            (SettingsTab::Billing, "Billing & Usage", Builtin::ChartLine),
        ] {
            let active = self.tab == tb;
            let mut item = row()
                .key(format!("{}:tab:{tb:?}", self.key))
                .role(Role::Tab)
                .label(lbl)
                .selected(active)
                .w_full()
                .h(30.0)
                .pad_xy(8.0, 0.0)
                .gap(8.0)
                .align(Align::Center)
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
                    icon(glyph)
                        .size(13.0)
                        .color(if active { c.text_strong } else { c.text_muted })
                        .into(),
                )
                .child(
                    text(lbl)
                        .font_size(t.text.xs.size)
                        .weight(if active {
                            t.text.weight.semibold
                        } else {
                            t.text.weight.medium
                        })
                        .color(if active { c.text_strong } else { c.text_muted }),
                );
            if let Some(ref cb) = self.on_tab {
                let f = Rc::clone(cb);
                item = item.on_press_with(move |s, a| f(s, a, tb));
            }
            nav = nav.child(pressable(t, item, false));
        }

        let pane: El<S> = match self.tab {
            SettingsTab::General => {
                let mut rows = col()
                    .w_full()
                    .fill(c.sunken)
                    .border(1.0, c.line)
                    .radius(t.radii.medium);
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
                        rows = rows.child(el().w_full().h(1.0).fill(c.line));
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
                                    .child(text(desc).font_size(11.0).color(c.text_muted)),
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

        row()
            .key(self.key)
            .role(Role::Region)
            .label("Settings page")
            .w_full()
            .pad(14.0)
            .gap(14.0)
            .align(Align::Start)
            .fill(c.raised)
            .border(1.0, c.line)
            .radius(t.radii.large)
            .child(nav)
            .child(el().w(1.0).h(176.0).fill(c.line).shrink(0.0))
            .child(col().w(0.0).grow(1.0).child(pane))
    }
}

// ---------------------------------------------------------------------------
// 5. AiWorkspaceBlock (AI Desktop Shell)
// ---------------------------------------------------------------------------

/// Complete 21st-century AI desktop client layout combining [`NavigationRail`], a collapsible
/// conversation thread list, an active model badge, live [`ReasoningCard`] + [`ToolCallCard`],
/// and an inline prompt composer.
pub struct AiWorkspaceBlock<S> {
    key: Key,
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
    /// Creates an interactive AI desktop workspace shell.
    pub fn new(
        key: impl Into<Key>,
        active_rail: impl Into<String>,
        active_thread: usize,
        reasoning_open: bool,
        draft: impl Into<String>,
    ) -> AiWorkspaceBlock<S> {
        AiWorkspaceBlock {
            key: key.into(),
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
                .font_size(11.0)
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
                        .font_size(11.5)
                        .weight(if active {
                            t.text.weight.semibold
                        } else {
                            t.text.weight.medium
                        })
                        .color(c.text_strong),
                )
                .child(text(*meta).font_size(11.0).color(c.text_muted));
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
        )
        .latency("2.39 ms")
        .args("crate = \"weft-kit\", target = \"metal\"")
        .result("120.0 FPS, 2.39 ms p99, 0 drops")
        .build(cx);

        let input_key = format!("{}:draft", self.key);
        let draft_focused = cx.is_focused(&input_key);
        let mut field = text_field(&self.draft)
            .key(input_key)
            .placeholder("Ask Weft Agent anything…")
            .w(0.0)
            .grow(1.0)
            .font_size(input_font_size(t))
            .color(c.text_strong)
            .focus_ring(Color::TRANSPARENT);
        if let Some(cb) = self.on_draft {
            field = field.on_change(move |s, a, v: &str| cb(s, a, v.to_string()));
        }
        let mut send_btn = row()
            .key(format!("{}:send", self.key))
            .role(Role::Button)
            .pressed_scale(crate::look::PRESS_SCALE)
            .label("Send prompt")
            .size(26.0, 26.0)
            .shrink(0.0)
            .center()
            .radius(t.radii.small)
            .fill(c.accent)
            .hover_fill(hover_surface(t, c.accent))
            .pressed_fill(held_surface(t, c.accent))
            .animate(quick(t))
            .child(icon(Builtin::Send).size(12.0).color(c.on_accent).into());
        if let Some(cb) = self.on_send {
            send_btn = send_btn.on_press_with(move |s, a| cb(s, a));
        }

        // 26px send button inside 36px bordered box (inner 34px) -> 4px symmetric inset
        let composer = row()
            .w_full()
            .h(36.0)
            .pad_edges(weft::Edges {
                top: 0.0,
                right: 4.0,
                bottom: 0.0,
                left: 10.0,
            })
            .gap(8.0)
            .align(Align::Center)
            .fill(c.sunken)
            .border(1.0, if draft_focused { c.accent } else { c.line })
            .radius(t.radii.medium)
            .child(field)
            .child(pressable(t, send_btn, false));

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
                        row()
                            .h(20.0)
                            .pad_xy(7.0, 0.0)
                            .gap(4.0)
                            .center()
                            .radius(t.radii.pill)
                            .fill(tone_tint(t, Tone::Accent))
                            .child(
                                icon(Builtin::Brain)
                                    .size(11.0)
                                    .color(tone_ink(t, Tone::Accent))
                                    .into(),
                            )
                            .child(
                                text("Atlas 4.5 Pro")
                                    .font_size(11.0)
                                    .weight(t.text.weight.semibold)
                                    .color(tone_ink(t, Tone::Accent)),
                            ),
                    ),
            )
            .child(reasoning.build(cx))
            .child(tool_card)
            .child(composer);

        row()
            .key(self.key)
            .role(Role::Region)
            .label("AI desktop workspace")
            .w_full()
            .pad(10.0)
            .gap(10.0)
            .align(Align::Start)
            .fill(c.raised)
            .border(1.0, c.line)
            .radius(t.radii.large)
            .child(rail.build(cx))
            .child(threads)
            .child(el().w(1.0).h(220.0).fill(c.line).shrink(0.0))
            .child(stage)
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

/// Interactive onboarding & workspace setup block combining
/// step indicators, selectable role cards, a workspace name field, and a primary Launch CTA.
pub struct OnboardingBlock<S> {
    key: Key,
    workspace_name: String,
    roles: Vec<OnboardingRole>,
    selected_role: String,
    on_workspace: Option<Handler<S, String>>,
    on_role: Option<Handler<S, String>>,
    on_launch: Option<Action<S>>,
}

impl<S: 'static> OnboardingBlock<S> {
    /// Creates an onboarding setup block.
    pub fn new(
        key: impl Into<Key>,
        workspace_name: impl Into<String>,
        roles: impl IntoIterator<Item = OnboardingRole>,
        selected_role: impl Into<String>,
    ) -> OnboardingBlock<S> {
        OnboardingBlock {
            key: key.into(),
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

        let ws_key = format!("{}:ws", self.key);
        let ws_focused = cx.is_focused(&ws_key);
        let mut ws_in = text_field(&self.workspace_name)
            .key(ws_key)
            .placeholder("Workspace name")
            .w(0.0)
            .grow(1.0)
            .font_size(input_font_size(t))
            .color(c.text_strong)
            .focus_ring(Color::TRANSPARENT);
        if let Some(cb) = self.on_workspace {
            ws_in = ws_in.on_change(move |s, a, v: &str| cb(s, a, v.to_string()));
        }

        let mut cards = row().w_full().gap(8.0);
        for r in self.roles {
            let active = r.id == self.selected_role;
            let mut card = col()
                .key(format!("{}:r:{}", self.key, r.id))
                .role(Role::Radio)
                .label(r.title.clone())
                .selected(active)
                .w(0.0)
                .grow(1.0)
                .pad(10.0)
                .gap(5.0)
                .radius(t.radii.medium)
                .fill(if active { c.sunken } else { Color::TRANSPARENT })
                .hover_fill(if active {
                    hover_surface(t, c.sunken)
                } else {
                    hover(t)
                })
                .border(1.0, if active { c.accent } else { c.line })
                .animate(quick(t))
                .child(
                    row()
                        .w_full()
                        .align(Align::Center)
                        .child(
                            icon(r.glyph)
                                .size(15.0)
                                .color(if active { c.accent } else { c.text_muted })
                                .into(),
                        )
                        .child(el().grow(1.0))
                        .child(if active {
                            icon(Builtin::CircleCheck).size(14.0).color(c.accent).into()
                        } else {
                            el()
                        }),
                )
                .child(
                    text(r.title)
                        .font_size(t.text.xs.size)
                        .weight(t.text.weight.semibold)
                        .color(c.text_strong),
                )
                .child(text(r.detail).font_size(11.0).color(c.text_muted));
            if let Some(ref cb) = self.on_role {
                let f = Rc::clone(cb);
                let id = r.id;
                card = card.on_press_with(move |s, a| f(s, a, id.clone()));
            }
            cards = cards.child(pressable(t, card, false));
        }

        let mut launch = row()
            .key(format!("{}:launch", self.key))
            .role(Role::Button)
            .pressed_scale(crate::look::PRESS_SCALE)
            .label("Launch workspace")
            .h(32.0)
            .pad_xy(14.0, 0.0)
            .gap(6.0)
            .center()
            .radius(t.radii.small)
            .fill(c.accent)
            .hover_fill(hover_surface(t, c.accent))
            .pressed_fill(held_surface(t, c.accent))
            .animate(quick(t))
            .child(
                text("Launch workspace")
                    .font_size(t.text.xs.size)
                    .weight(t.text.weight.semibold)
                    .color(c.on_accent),
            )
            .child(icon(Builtin::Rocket).size(12.0).color(c.on_accent).into());
        if let Some(cb) = self.on_launch {
            launch = launch.on_press_with(move |s, a| cb(s, a));
        }

        col()
            .key(self.key)
            .role(Role::Region)
            .label("Workspace onboarding")
            .w_full()
            .pad(16.0)
            .gap(12.0)
            .fill(c.raised)
            .border(1.0, c.line)
            .radius(t.radii.large)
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
                                .font_size(11.0)
                                .color(c.text_muted),
                            ),
                    )
                    .child(
                        text("Step 2 of 2")
                            .family(Family::Mono)
                            .font_size(11.0)
                            .color(c.text_muted),
                    ),
            )
            .child(
                row()
                    .w_full()
                    .h(34.0)
                    .pad_xy(10.0, 0.0)
                    .gap(8.0)
                    .align(Align::Center)
                    .fill(c.sunken)
                    .border(1.0, if ws_focused { c.accent } else { c.line })
                    .radius(t.radii.small)
                    .child(icon(Builtin::Blocks).size(13.0).color(c.text_muted).into())
                    .child(ws_in),
            )
            .child(cards)
            .child(
                row()
                    .w_full()
                    .justify(Justify::End)
                    .child(pressable(t, launch, false).focus_ring(c.focus_ring)),
            )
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
