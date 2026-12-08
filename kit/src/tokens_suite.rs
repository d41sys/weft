//! Multi-system design-token and enterprise dashboard components:
//! [`DesignSystemGallery`], [`TokenParityTable`],
//! [`TransactionLedger`], and [`McpCatalogCard`].

use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Color, ColorExt, Cx, El, Family, Key, Role, TextAlign, col, el, icon, row,
    text,
};

use crate::card::{CardStyle, card_frame};
use crate::choice::Tone;
use crate::divider::Divider;
use crate::look::{
    Action, Handler, held_surface, hover, pressable, quick, scaled, tone_color, tone_ink, tone_tint,
};

// ---------------------------------------------------------------------------
// 1. DesignSystemGallery (Multi-System Token & Specimen Switcher)
// ---------------------------------------------------------------------------

/// One design-system profile previewed inside [`DesignSystemGallery`].
#[derive(Clone, Debug, PartialEq)]
pub struct SystemProfile {
    /// Short system name (e.g. `"Workspace"`, `"Ledger"`, `"Console"`).
    pub name: String,
    /// One-line domain positioning.
    pub domain: String,
    /// Accent fill for this system's primary actions.
    pub accent: Color,
    /// High-contrast ink over `accent`.
    pub on_accent: Color,
    /// Hex label for `accent` (e.g. `"#15803D"`).
    pub accent_hex: String,
    /// Secondary semantic tone color.
    pub secondary: Color,
    /// Hex label for `secondary`.
    pub secondary_hex: String,
    /// Default control corner radius in logical pixels.
    pub radius_px: f32,
    /// Radius scale label (e.g. `"8 px medium"`).
    pub radius_label: String,
    /// Display type description (e.g. `"Geometric sans"`).
    pub type_voice: String,
}

impl SystemProfile {
    /// Creates a design-system profile.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        name: impl Into<String>,
        domain: impl Into<String>,
        accent: Color,
        on_accent: Color,
        accent_hex: impl Into<String>,
        secondary: Color,
        secondary_hex: impl Into<String>,
        radius_px: f32,
        radius_label: impl Into<String>,
        type_voice: impl Into<String>,
    ) -> SystemProfile {
        SystemProfile {
            name: name.into(),
            domain: domain.into(),
            accent,
            on_accent,
            accent_hex: accent_hex.into(),
            secondary,
            secondary_hex: secondary_hex.into(),
            radius_px: radius_px.clamp(0.0, 20.0),
            radius_label: radius_label.into(),
            type_voice: type_voice.into(),
        }
    }

    /// Five curated multi-system profiles spanning distinct product domains.
    pub fn presets() -> Vec<SystemProfile> {
        vec![
            SystemProfile::new(
                "Workspace",
                "SaaS operations and workflow automation",
                Color::hex(0x2563EB),
                Color::hex(0xFFFFFF),
                "#2563EB",
                Color::hex(0x0D9488),
                "#0D9488",
                8.0,
                "8 px medium",
                "Clean UI sans",
            ),
            SystemProfile::new(
                "Ledger",
                "Treasury, ledger, and corporate spend controls",
                Color::hex(0x15803D),
                Color::hex(0xFFFFFF),
                "#15803D",
                Color::hex(0xB45309),
                "#B45309",
                6.0,
                "6 px crisp",
                "Tabular finance sans",
            ),
            SystemProfile::new(
                "Console",
                "Developer infrastructure and observability",
                Color::hex(0x0E7490),
                Color::hex(0xFFFFFF),
                "#0E7490",
                Color::hex(0x475569),
                "#475569",
                4.0,
                "4 px technical",
                "Mono-paired technical",
            ),
            SystemProfile::new(
                "Editorial",
                "Transactional messaging and campaign telemetry",
                Color::hex(0xC2410C),
                Color::hex(0xFFFFFF),
                "#C2410C",
                Color::hex(0x0F766E),
                "#0F766E",
                12.0,
                "12 px soft",
                "Warm editorial sans",
            ),
            SystemProfile::new(
                "Monochrome",
                "Executive reporting and board analytics",
                Color::hex(0x18181B),
                Color::hex(0xFAFAFA),
                "#18181B",
                Color::hex(0xA16207),
                "#A16207",
                2.0,
                "2 px sharp",
                "High-contrast neutral",
            ),
        ]
    }
}

/// Interactive multi-system token switcher letting teams compare distinct design
/// systems' palettes, corner radii, typography voice, and live styled controls side by side.
pub struct DesignSystemGallery<S> {
    key: Key,
    profiles: Vec<SystemProfile>,
    selected: usize,
    on_select: Option<Handler<S, usize>>,
    on_apply: Option<Handler<S, String>>,
}

impl<S: 'static> DesignSystemGallery<S> {
    /// Creates a multi-system gallery from `profiles`.
    pub fn new(
        key: impl Into<Key>,
        profiles: impl IntoIterator<Item = SystemProfile>,
        selected: usize,
    ) -> DesignSystemGallery<S> {
        let profiles: Vec<SystemProfile> = profiles.into_iter().collect();
        let selected = if profiles.is_empty() {
            0
        } else {
            selected.min(profiles.len() - 1)
        };
        DesignSystemGallery {
            key: key.into(),
            profiles,
            selected,
            on_select: None,
            on_apply: None,
        }
    }

    /// Called when the user switches active design system.
    pub fn on_select(mut self, f: impl Fn(&mut S, &mut Act, usize) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Called when the user presses the live specimen's primary action button.
    pub fn on_apply(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_apply = Some(Rc::new(f));
        self
    }

    /// Builds the multi-system gallery element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;

        let mut tabs = row().gap(6.0).wrap(true).align(Align::Center);
        for (idx, p) in self.profiles.iter().enumerate() {
            let active = idx == self.selected;
            let dot_col = if t.scheme.is_dark() && p.accent == Color::hex(0x18181B) {
                Color::hex(0xFAFAFA)
            } else {
                p.accent
            };
            let mut tab = pressable(
                t,
                row()
                    .key(format!("{}-sys-{idx}", self.key))
                    .role(Role::Tab)
                    .selected(active)
                    .label(format!("Select {} design system", p.name))
                    .h(28.0)
                    .pad_xy(10.0, 0.0)
                    .gap(6.0)
                    .align(Align::Center)
                    .radius(t.radii.medium)
                    .fill(if active { hover(t) } else { Color::TRANSPARENT })
                    .hover_fill(hover(t))
                    .border(1.0, if active { c.line_strong } else { c.line })
                    .child(el().size(8.0, 8.0).radius(4.0).fill(dot_col))
                    .child(
                        text(p.name.clone())
                            .font_size(scaled(t, 11.5))
                            .weight(if active {
                                t.text.weight.semibold
                            } else {
                                t.text.weight.medium
                            })
                            .color(if active { c.text_strong } else { c.text_body }),
                    ),
                false,
            );
            if let Some(cb) = self.on_select.clone() {
                tab = tab.on_press_with(move |s, a| cb(s, a, idx));
            }
            tabs = tabs.child(tab);
        }

        let Some(active_sys) = self.profiles.get(self.selected) else {
            return col().key(self.key);
        };

        // Ensure primary specimen swatch stands out on dark surfaces even when accent is near-black
        let (btn_bg, btn_ink) = if t.scheme.is_dark() && active_sys.accent == Color::hex(0x18181B) {
            (Color::hex(0xFAFAFA), Color::hex(0x18181B))
        } else {
            (active_sys.accent, active_sys.on_accent)
        };

        let swatch_chip = |label: &str, hex: &str, fill: Color| {
            row()
                .grow(1.0)
                .pad_xy(10.0, 8.0)
                .gap(8.0)
                .align(Align::Center)
                .radius(t.radii.medium)
                .fill(c.sunken)
                .border(1.0, c.line)
                .child(
                    el().size(18.0, 18.0)
                        .radius(4.0)
                        .fill(fill)
                        .border(1.0, c.line_strong)
                        .shrink(0.0),
                )
                .child(
                    col()
                        .gap(1.0)
                        .child(
                            text(label)
                                .font_size(scaled(t, 11.0))
                                .weight(t.text.weight.medium)
                                .color(c.text_strong),
                        )
                        .child(
                            text(hex)
                                .family(Family::Mono)
                                .font_size(scaled(t, 11.0))
                                .color(c.text_muted),
                        ),
                )
        };

        let sys_name_apply = active_sys.name.clone();
        let mut apply_btn = pressable(
            t,
            row()
                .key(format!("{}-apply", self.key))
                .role(Role::Button)
                .pressed_scale(crate::look::PRESS_SCALE)
                .label(format!("Apply {} tokens", active_sys.name))
                .h(32.0)
                .pad_xy(14.0, 0.0)
                .align(Align::Center)
                .radius(active_sys.radius_px)
                .fill(btn_bg)
                .animate(quick(t))
                .child(
                    text(format!("Apply {} tokens", active_sys.name))
                        .font_size(scaled(t, 12.0))
                        .weight(t.text.weight.semibold)
                        .color(btn_ink),
                ),
            false,
        );
        if let Some(cb) = self.on_apply.clone() {
            apply_btn = apply_btn.on_press_with(move |s, a| cb(s, a, sys_name_apply.clone()));
        }

        let live_bar = row()
            .w_full()
            .pad_xy(14.0, 12.0)
            .gap(12.0)
            .align(Align::Center)
            .radius(active_sys.radius_px.max(4.0))
            .fill(c.sunken)
            .border(1.0, c.line)
            .child(
                col()
                    .grow(1.0)
                    .gap(2.0)
                    .child(
                        text(format!("{} system", active_sys.name))
                            .font_size(t.text.sm.size)
                            .weight(t.text.weight.semibold)
                            .color(c.text_strong),
                    )
                    .child(
                        text(active_sys.domain.clone())
                            .font_size(scaled(t, 11.5))
                            .color(c.text_muted),
                    ),
            )
            .child(
                row()
                    .pad_xy(8.0, 4.0)
                    .radius(active_sys.radius_px)
                    .fill(active_sys.secondary.with_alpha(if t.scheme.is_dark() {
                        0.22
                    } else {
                        0.12
                    }))
                    .child(
                        text(active_sys.radius_label.clone())
                            .family(Family::Mono)
                            .font_size(scaled(t, 11.0))
                            .color(c.text_strong),
                    ),
            )
            .child(apply_btn);

        card_frame(
            t,
            CardStyle::Raised,
            col()
                .key(self.key)
                .role(Role::Region)
                .label("Design system gallery")
                .w_full()
                .pad(t.spacing.s4)
                .gap(12.0)
                .child(tabs)
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .child(swatch_chip("Primary", &active_sys.accent_hex, btn_bg))
                        .child(swatch_chip(
                            "Secondary",
                            &active_sys.secondary_hex,
                            active_sys.secondary,
                        ))
                        .child(
                            row()
                                .grow(1.0)
                                .pad_xy(10.0, 8.0)
                                .gap(8.0)
                                .align(Align::Center)
                                .radius(t.radii.medium)
                                .fill(c.sunken)
                                .border(1.0, c.line)
                                .child(
                                    col()
                                        .gap(1.0)
                                        .child(
                                            text("Type voice")
                                                .font_size(scaled(t, 11.0))
                                                .weight(t.text.weight.medium)
                                                .color(c.text_strong),
                                        )
                                        .child(
                                            text(active_sys.type_voice.clone())
                                                .font_size(scaled(t, 11.0))
                                                .color(c.text_muted),
                                        ),
                                ),
                        ),
                )
                .child(live_bar),
        )
    }
}

// ---------------------------------------------------------------------------
// 2. TokenParityTable (Design ↔ Rust Variable Inspector)
// ---------------------------------------------------------------------------

/// Category of a design token in [`TokenParityTable`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TokenGroup {
    /// Color or surface token.
    Color,
    /// Spacing length token.
    Spacing,
    /// Corner radius token.
    Radius,
    /// Typography size or weight token.
    Type,
}

impl TokenGroup {
    /// Human-readable group name.
    pub fn label(self) -> &'static str {
        match self {
            TokenGroup::Color => "Color",
            TokenGroup::Spacing => "Spacing",
            TokenGroup::Radius => "Radius",
            TokenGroup::Type => "Type",
        }
    }
}

/// One design-to-code variable row inside [`TokenParityTable`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TokenVariable {
    /// Semantic token path (e.g. `"color.surface.raised"`).
    pub path: String,
    /// Category for filtering.
    pub group: TokenGroup,
    /// Resolved light-mode value.
    pub light_val: String,
    /// Resolved dark-mode value.
    pub dark_val: String,
    /// Whether the code value matches the design token specification.
    pub synced: bool,
}

impl TokenVariable {
    /// Creates a design-to-code token row.
    pub fn new(
        path: impl Into<String>,
        group: TokenGroup,
        light_val: impl Into<String>,
        dark_val: impl Into<String>,
        synced: bool,
    ) -> TokenVariable {
        TokenVariable {
            path: path.into(),
            group,
            light_val: light_val.into(),
            dark_val: dark_val.into(),
            synced,
        }
    }
}

/// Counts `(synced_count, override_count)` across `vars`.
pub fn token_parity_counts(vars: &[TokenVariable]) -> (usize, usize) {
    let synced = vars.iter().filter(|v| v.synced).count();
    (synced, vars.len() - synced)
}

/// Interactive design-to-code variable parity inspector with category filtering,
/// light/dark resolved value columns, and live sync status toggling.
pub struct TokenParityTable<S> {
    key: Key,
    vars: Vec<TokenVariable>,
    filter: Option<TokenGroup>,
    on_filter: Option<Handler<S, Option<TokenGroup>>>,
    on_toggle_sync: Option<Handler<S, String>>,
}

impl<S: 'static> TokenParityTable<S> {
    /// Creates a token parity table.
    pub fn new(
        key: impl Into<Key>,
        vars: impl IntoIterator<Item = TokenVariable>,
        filter: Option<TokenGroup>,
    ) -> TokenParityTable<S> {
        TokenParityTable {
            key: key.into(),
            vars: vars.into_iter().collect(),
            filter,
            on_filter: None,
            on_toggle_sync: None,
        }
    }

    /// Called when the user switches category filter.
    pub fn on_filter(mut self, f: impl Fn(&mut S, &mut Act, Option<TokenGroup>) + 'static) -> Self {
        self.on_filter = Some(Rc::new(f));
        self
    }

    /// Called with a token path when the user toggles its sync status.
    pub fn on_toggle_sync(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_toggle_sync = Some(Rc::new(f));
        self
    }

    /// Builds the token parity table element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let (synced_n, drift_n) = token_parity_counts(&self.vars);

        let filters: [(Option<TokenGroup>, &str); 5] = [
            (None, "All"),
            (Some(TokenGroup::Color), "Color"),
            (Some(TokenGroup::Spacing), "Spacing"),
            (Some(TokenGroup::Radius), "Radius"),
            (Some(TokenGroup::Type), "Type"),
        ];

        let mut bar = row().gap(4.0).wrap(true).align(Align::Center).grow(1.0);
        for (idx, (grp, lbl)) in filters.into_iter().enumerate() {
            let active = self.filter == grp;
            let mut btn = pressable(
                t,
                row()
                    .key(format!("{}-flt-{idx}", self.key))
                    .role(Role::Button)
                    .pressed_scale(crate::look::PRESS_SCALE)
                    .label(format!("Filter {lbl} tokens"))
                    .h(26.0)
                    .pad_xy(9.0, 0.0)
                    .align(Align::Center)
                    .radius(t.radii.medium)
                    .fill(if active { c.accent } else { Color::TRANSPARENT })
                    .hover_fill(if active { c.accent } else { hover(t) })
                    .border(1.0, if active { c.accent } else { c.line })
                    .child(
                        text(lbl)
                            .font_size(scaled(t, 11.0))
                            .weight(if active {
                                t.text.weight.semibold
                            } else {
                                t.text.weight.medium
                            })
                            .color(if active { c.on_accent } else { c.text_body }),
                    ),
                false,
            );
            if let Some(cb) = self.on_filter.clone() {
                btn = btn.on_press_with(move |s, a| cb(s, a, grp));
            }
            bar = bar.child(btn);
        }

        let header_row = row()
            .w_full()
            .pad_xy(10.0, 6.0)
            .gap(10.0)
            .align(Align::Center)
            .child(
                text("Variable")
                    .font_size(scaled(t, 11.0))
                    .weight(t.text.weight.medium)
                    .color(c.text_muted)
                    .grow(1.0),
            )
            .child(
                text("Light")
                    .font_size(scaled(t, 11.0))
                    .weight(t.text.weight.medium)
                    .color(c.text_muted)
                    .w(74.0)
                    .shrink(0.0),
            )
            .child(
                text("Dark")
                    .font_size(scaled(t, 11.0))
                    .weight(t.text.weight.medium)
                    .color(c.text_muted)
                    .w(74.0)
                    .shrink(0.0),
            )
            .child(
                text("Parity")
                    .font_size(scaled(t, 11.0))
                    .weight(t.text.weight.medium)
                    .color(c.text_muted)
                    .w(72.0)
                    .text_align(TextAlign::Right)
                    .shrink(0.0),
            );

        let mut list = col().w_full().gap(0.0);
        let visible: Vec<&TokenVariable> = self
            .vars
            .iter()
            .filter(|v| self.filter.is_none_or(|g| v.group == g))
            .collect();

        for (i, v) in visible.iter().enumerate() {
            if i > 0 {
                list = list.child(Divider::horizontal().build(cx));
            }
            let status_tone = if v.synced {
                Tone::Success
            } else {
                Tone::Warning
            };
            let path_owned = v.path.clone();
            let mut status_btn = pressable(
                t,
                row()
                    .key(format!("{}-tok-{}", self.key, v.path))
                    .role(Role::Button)
                    .pressed_scale(crate::look::PRESS_SCALE)
                    .label(format!("Toggle sync for {}", v.path))
                    .w(72.0)
                    .h(22.0)
                    .center()
                    .radius(t.radii.pill)
                    .fill(tone_tint(t, status_tone))
                    .child(
                        text(if v.synced { "Synced" } else { "Override" })
                            .font_size(scaled(t, 11.0))
                            .weight(t.text.weight.medium)
                            .color(tone_color(t, status_tone)),
                    ),
                false,
            );
            if let Some(cb) = self.on_toggle_sync.clone() {
                status_btn = status_btn.on_press_with(move |s, a| cb(s, a, path_owned.clone()));
            }
            list = list.child(
                row()
                    .w_full()
                    .pad_xy(10.0, 8.0)
                    .gap(10.0)
                    .align(Align::Center)
                    .hover_fill(hover(t))
                    .child(
                        text(v.path.clone())
                            .family(Family::Mono)
                            .font_size(scaled(t, 11.5))
                            .color(c.text_strong)
                            .grow(1.0),
                    )
                    .child(
                        text(v.light_val.clone())
                            .family(Family::Mono)
                            .font_size(scaled(t, 11.0))
                            .color(c.text_body)
                            .w(74.0)
                            .shrink(0.0),
                    )
                    .child(
                        text(v.dark_val.clone())
                            .family(Family::Mono)
                            .font_size(scaled(t, 11.0))
                            .color(c.text_body)
                            .w(74.0)
                            .shrink(0.0),
                    )
                    .child(status_btn),
            );
        }

        card_frame(
            t,
            CardStyle::Raised,
            col()
                .key(self.key)
                .role(Role::Region)
                .label("Token parity table")
                .w_full()
                .pad(t.spacing.s4)
                .gap(10.0)
                .child(
                    row()
                        .w_full()
                        .align(Align::Center)
                        .gap(10.0)
                        .child(bar)
                        .child(
                            text(format!("{synced_n} synced"))
                                .font_size(scaled(t, 11.0))
                                .color(tone_ink(t, Tone::Success)),
                        )
                        .child(
                            text(format!("{drift_n} override"))
                                .font_size(scaled(t, 11.0))
                                .color(if drift_n > 0 {
                                    tone_ink(t, Tone::Warning)
                                } else {
                                    c.text_muted
                                }),
                        ),
                )
                .child(
                    col()
                        .w_full()
                        .gap(0.0)
                        .child(Divider::horizontal().build(cx))
                        .child(header_row)
                        .child(Divider::horizontal().build(cx))
                        .child(list),
                ),
        )
    }
}

// ---------------------------------------------------------------------------
// 3. TransactionLedger (Enterprise Financial Ledger)
// ---------------------------------------------------------------------------

/// Settlement status of one row in [`TransactionLedger`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LedgerStatus {
    /// Cleared and reconciled.
    Settled,
    /// In-flight settlement.
    Pending,
    /// Requires manual review.
    Flagged,
}

impl LedgerStatus {
    /// Human-readable status label.
    pub fn label(self) -> &'static str {
        match self {
            LedgerStatus::Settled => "Settled",
            LedgerStatus::Pending => "Pending",
            LedgerStatus::Flagged => "Flagged",
        }
    }

    fn tone(self) -> Tone {
        match self {
            LedgerStatus::Settled => Tone::Success,
            LedgerStatus::Pending => Tone::Warning,
            LedgerStatus::Flagged => Tone::Danger,
        }
    }
}

/// One financial or operational entry in [`TransactionLedger`].
#[derive(Clone, Debug, PartialEq)]
pub struct LedgerEntry {
    /// Stable entry id.
    pub id: String,
    /// Counterparty or line description.
    pub merchant: String,
    /// Category tag.
    pub category: String,
    /// Short date string (e.g. `"Dec 05"`).
    pub date: String,
    /// Signed USD amount (`negative` = outflow, `positive` = inflow).
    pub amount_usd: f32,
    /// Settlement state.
    pub status: LedgerStatus,
}

impl LedgerEntry {
    /// Creates a ledger entry.
    pub fn new(
        id: impl Into<String>,
        merchant: impl Into<String>,
        category: impl Into<String>,
        date: impl Into<String>,
        amount_usd: f32,
        status: LedgerStatus,
    ) -> LedgerEntry {
        LedgerEntry {
            id: id.into(),
            merchant: merchant.into(),
            category: category.into(),
            date: date.into(),
            amount_usd,
            status,
        }
    }
}

/// Computes the net signed USD total across visible `entries` matching `filter`.
pub fn ledger_net_total(entries: &[LedgerEntry], filter: Option<LedgerStatus>) -> f32 {
    entries
        .iter()
        .filter(|e| filter.is_none_or(|st| e.status == st))
        .map(|e| e.amount_usd)
        .sum()
}

/// Dense enterprise financial and operations ledger with status
/// filter tabs, row inspection, and right-aligned tabular totals.
pub struct TransactionLedger<S> {
    key: Key,
    entries: Vec<LedgerEntry>,
    filter: Option<LedgerStatus>,
    selected: Option<String>,
    on_filter: Option<Handler<S, Option<LedgerStatus>>>,
    on_select: Option<Handler<S, String>>,
}

impl<S: 'static> TransactionLedger<S> {
    /// Creates a transaction ledger.
    pub fn new(
        key: impl Into<Key>,
        entries: impl IntoIterator<Item = LedgerEntry>,
        filter: Option<LedgerStatus>,
    ) -> TransactionLedger<S> {
        TransactionLedger {
            key: key.into(),
            entries: entries.into_iter().collect(),
            filter,
            selected: None,
            on_filter: None,
            on_select: None,
        }
    }

    /// Sets the selected row id.
    pub fn selected(mut self, id: Option<String>) -> Self {
        self.selected = id;
        self
    }

    /// Called when the user clicks a status filter tab.
    pub fn on_filter(
        mut self,
        f: impl Fn(&mut S, &mut Act, Option<LedgerStatus>) + 'static,
    ) -> Self {
        self.on_filter = Some(Rc::new(f));
        self
    }

    /// Called when the user selects a ledger row.
    pub fn on_select(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Builds the transaction ledger element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let net = ledger_net_total(&self.entries, self.filter);

        let tabs_spec: [(Option<LedgerStatus>, &str); 4] = [
            (None, "All"),
            (Some(LedgerStatus::Settled), "Settled"),
            (Some(LedgerStatus::Pending), "Pending"),
            (Some(LedgerStatus::Flagged), "Flagged"),
        ];

        let mut tabs = row().gap(4.0).align(Align::Center).grow(1.0);
        for (idx, (st, lbl)) in tabs_spec.into_iter().enumerate() {
            let active = self.filter == st;
            let mut btn = pressable(
                t,
                row()
                    .key(format!("{}-st-{idx}", self.key))
                    .role(Role::Tab)
                    .selected(active)
                    .label(format!("Filter {lbl}"))
                    .h(26.0)
                    .pad_xy(9.0, 0.0)
                    .align(Align::Center)
                    .radius(t.radii.medium)
                    .fill(if active { c.accent } else { Color::TRANSPARENT })
                    .hover_fill(if active { c.accent } else { hover(t) })
                    .border(1.0, if active { c.accent } else { c.line })
                    .child(
                        text(lbl)
                            .font_size(scaled(t, 11.0))
                            .weight(if active {
                                t.text.weight.semibold
                            } else {
                                t.text.weight.medium
                            })
                            .color(if active { c.on_accent } else { c.text_body }),
                    ),
                false,
            );
            if let Some(cb) = self.on_filter.clone() {
                btn = btn.on_press_with(move |s, a| cb(s, a, st));
            }
            tabs = tabs.child(btn);
        }

        let visible: Vec<&LedgerEntry> = self
            .entries
            .iter()
            .filter(|e| self.filter.is_none_or(|st| e.status == st))
            .collect();

        let mut rows = col().w_full().gap(0.0);
        for (i, e) in visible.iter().enumerate() {
            if i > 0 {
                rows = rows.child(Divider::horizontal().build(cx));
            }
            let is_sel = self.selected.as_deref() == Some(e.id.as_str());
            let amt_str = if e.amount_usd >= 0.0 {
                format!("+${:.2}", e.amount_usd)
            } else {
                format!("-${:.2}", e.amount_usd.abs())
            };
            let id_owned = e.id.clone();
            let mut line = pressable(
                t,
                row()
                    .key(format!("{}-row-{}", self.key, e.id))
                    .role(Role::Button)
                    .pressed_scale(crate::look::PRESS_SCALE)
                    .label(format!("Inspect {}", e.merchant))
                    .w_full()
                    .pad_xy(10.0, 9.0)
                    .gap(10.0)
                    .align(Align::Center)
                    .fill(if is_sel { hover(t) } else { Color::TRANSPARENT })
                    .hover_fill(hover(t))
                    .child(
                        col()
                            .grow(1.0)
                            .gap(1.0)
                            .child(
                                text(e.merchant.clone())
                                    .font_size(scaled(t, 12.0))
                                    .weight(t.text.weight.medium)
                                    .color(c.text_strong),
                            )
                            .child(
                                text(e.category.clone())
                                    .font_size(scaled(t, 11.0))
                                    .color(c.text_muted),
                            ),
                    )
                    .child(
                        text(e.date.clone())
                            .family(Family::Mono)
                            .font_size(scaled(t, 11.0))
                            .color(c.text_muted)
                            .w(52.0)
                            .shrink(0.0),
                    )
                    .child(
                        row()
                            .w(66.0)
                            .h(22.0)
                            .center()
                            .radius(t.radii.pill)
                            .fill(tone_tint(t, e.status.tone()))
                            .shrink(0.0)
                            .child(
                                text(e.status.label())
                                    .font_size(scaled(t, 11.0))
                                    .weight(t.text.weight.medium)
                                    .color(tone_color(t, e.status.tone())),
                            ),
                    )
                    .child(
                        text(amt_str)
                            .family(Family::Mono)
                            .font_size(scaled(t, 12.0))
                            .weight(t.text.weight.semibold)
                            .color(if e.amount_usd >= 0.0 {
                                c.success
                            } else {
                                c.text_strong
                            })
                            .w(82.0)
                            .text_align(TextAlign::Right)
                            .shrink(0.0),
                    ),
                false,
            );
            if let Some(cb) = self.on_select.clone() {
                line = line.on_press_with(move |s, a| cb(s, a, id_owned.clone()));
            }
            rows = rows.child(line);
        }

        let net_str = if net >= 0.0 {
            format!("+${net:.2}")
        } else {
            format!("-${:.2}", net.abs())
        };

        card_frame(
            t,
            CardStyle::Raised,
            col()
                .key(self.key)
                .role(Role::Region)
                .label("Transaction ledger")
                .w_full()
                .pad(t.spacing.s4)
                .gap(10.0)
                .child(
                    row()
                        .w_full()
                        .align(Align::Center)
                        .gap(10.0)
                        .child(tabs)
                        .child(
                            text(format!("{} entries", visible.len()))
                                .font_size(scaled(t, 11.5))
                                .color(c.text_muted),
                        )
                        .child(
                            text(net_str)
                                .family(Family::Mono)
                                .font_size(scaled(t, 12.5))
                                .weight(t.text.weight.semibold)
                                .color(if net >= 0.0 {
                                    tone_ink(t, Tone::Success)
                                } else {
                                    c.text_strong
                                }),
                        ),
                )
                .child(Divider::horizontal().build(cx))
                .child(rows),
        )
    }
}

// ---------------------------------------------------------------------------
// 5. McpCatalogCard (AI Coding Agent MCP Tool & QA Contract)
// ---------------------------------------------------------------------------

/// One queryable MCP design-system tool in [`McpCatalogCard`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct McpToolSpec {
    /// MCP tool name (e.g. `"get_design_tokens"`).
    pub name: String,
    /// Concise summary of what the agent tool returns.
    pub summary: String,
    /// Sample structured invocation line.
    pub invocation: String,
    /// Expected deterministic QA assertion.
    pub qa_result: String,
}

impl McpToolSpec {
    /// Creates an MCP tool descriptor.
    pub fn new(
        name: impl Into<String>,
        summary: impl Into<String>,
        invocation: impl Into<String>,
        qa_result: impl Into<String>,
    ) -> McpToolSpec {
        McpToolSpec {
            name: name.into(),
            summary: summary.into(),
            invocation: invocation.into(),
            qa_result: qa_result.into(),
        }
    }
}

/// Interactive AI-agent MCP component & token registry for inspecting structured
/// design-system tools and running deterministic visual QA checks.
pub struct McpCatalogCard<S> {
    key: Key,
    tools: Vec<McpToolSpec>,
    selected: usize,
    verified: bool,
    on_select: Option<Handler<S, usize>>,
    on_verify: Option<Action<S>>,
}

impl<S: 'static> McpCatalogCard<S> {
    /// Creates an MCP catalog card.
    pub fn new(
        key: impl Into<Key>,
        tools: impl IntoIterator<Item = McpToolSpec>,
        selected: usize,
        verified: bool,
    ) -> McpCatalogCard<S> {
        let tools: Vec<McpToolSpec> = tools.into_iter().collect();
        let selected = if tools.is_empty() {
            0
        } else {
            selected.min(tools.len() - 1)
        };
        McpCatalogCard {
            key: key.into(),
            tools,
            selected,
            verified,
            on_select: None,
            on_verify: None,
        }
    }

    /// Called when the user picks an MCP tool from the left rail.
    pub fn on_select(mut self, f: impl Fn(&mut S, &mut Act, usize) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Called when the user triggers `Run QA check`.
    pub fn on_verify(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_verify = Some(Rc::new(f));
        self
    }

    /// Builds the MCP catalog card element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;

        let mut rail = col().w(205.0).shrink(0.0).gap(4.0);
        for (i, tool) in self.tools.iter().enumerate() {
            let active = i == self.selected;
            let mut item = pressable(
                t,
                row()
                    .key(format!("{}-tool-{i}", self.key))
                    .role(Role::Button)
                    .pressed_scale(crate::look::PRESS_SCALE)
                    .label(format!("Inspect MCP tool {}", tool.name))
                    .w_full()
                    .pad_xy(10.0, 8.0)
                    .gap(8.0)
                    .align(Align::Center)
                    .radius(t.radii.medium)
                    .fill(if active { hover(t) } else { Color::TRANSPARENT })
                    .hover_fill(hover(t))
                    .border(
                        1.0,
                        if active {
                            c.line_strong
                        } else {
                            Color::TRANSPARENT
                        },
                    )
                    .child(
                        icon(Builtin::SquareTerminal)
                            .size(13.0)
                            .color(if active { c.accent } else { c.text_muted })
                            .el(),
                    )
                    .child(
                        text(tool.name.clone())
                            .family(Family::Mono)
                            .font_size(scaled(t, 11.5))
                            .weight(if active {
                                t.text.weight.semibold
                            } else {
                                t.text.weight.regular
                            })
                            .color(if active { c.text_strong } else { c.text_body }),
                    ),
                false,
            );
            if let Some(cb) = self.on_select.clone() {
                item = item.on_press_with(move |s, a| cb(s, a, i));
            }
            rail = rail.child(item);
        }

        let Some(active_tool) = self.tools.get(self.selected) else {
            return col().key(self.key);
        };

        let mut run_btn = pressable(
            t,
            row()
                .key(format!("{}-verify", self.key))
                .role(Role::Button)
                .pressed_scale(crate::look::PRESS_SCALE)
                .label("Run visual QA check")
                .h(28.0)
                .pad_xy(12.0, 0.0)
                .gap(6.0)
                .align(Align::Center)
                .radius(t.radii.medium)
                .fill(c.accent)
                .pressed_fill(held_surface(t, c.accent))
                .child(icon(Builtin::Check).size(12.0).color(c.on_accent).el())
                .child(
                    text(if self.verified {
                        "Verified"
                    } else {
                        "Run QA check"
                    })
                    .font_size(scaled(t, 11.5))
                    .weight(t.text.weight.semibold)
                    .color(c.on_accent),
                ),
            false,
        );
        if let Some(cb) = self.on_verify.clone() {
            run_btn = run_btn.on_press_with(move |s, a| cb(s, a));
        }

        let detail = col()
            .grow(1.0)
            .gap(10.0)
            .pad(12.0)
            .radius(t.radii.medium)
            .fill(c.sunken)
            .border(1.0, c.line)
            .child(
                row()
                    .w_full()
                    .align(Align::Center)
                    .gap(8.0)
                    .child(
                        text(active_tool.name.clone())
                            .family(Family::Mono)
                            .font_size(t.text.sm.size)
                            .weight(t.text.weight.semibold)
                            .color(c.text_strong)
                            .grow(1.0),
                    )
                    .child(run_btn),
            )
            .child(
                text(active_tool.summary.clone())
                    .font_size(scaled(t, 12.0))
                    .color(c.text_body),
            )
            .child(
                row()
                    .w_full()
                    .pad_xy(10.0, 8.0)
                    .radius(t.radii.small)
                    .fill(c.page)
                    .border(1.0, c.line)
                    .child(
                        text(active_tool.invocation.clone())
                            .family(Family::Mono)
                            .font_size(scaled(t, 11.5))
                            .color(c.text_strong),
                    ),
            )
            .child(
                row()
                    .w_full()
                    .align(Align::Center)
                    .gap(8.0)
                    .child(
                        icon(if self.verified {
                            Builtin::CircleCheck
                        } else {
                            Builtin::Compass
                        })
                        .size(14.0)
                        .color(if self.verified {
                            c.success
                        } else {
                            c.text_muted
                        })
                        .el(),
                    )
                    .child(
                        text(if self.verified {
                            active_tool.qa_result.clone()
                        } else {
                            "Ready to verify token contract and contrast thresholds.".to_string()
                        })
                        .font_size(scaled(t, 11.5))
                        .color(if self.verified {
                            c.success
                        } else {
                            c.text_muted
                        }),
                    ),
            );

        card_frame(
            t,
            CardStyle::Raised,
            row()
                .key(self.key)
                .role(Role::Region)
                .label("MCP design system catalog")
                .w_full()
                .pad(t.spacing.s4)
                .gap(14.0)
                .align(Align::Start)
                .child(rail)
                .child(detail),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn system_profiles_include_five_distinct_families() {
        let presets = SystemProfile::presets();
        assert_eq!(presets.len(), 5);
        assert_eq!(presets[0].name, "Workspace");
        assert_eq!(presets[1].name, "Ledger");
    }

    #[test]
    fn token_parity_counts_synced_and_overrides() {
        let vars = vec![
            TokenVariable::new(
                "color.accent",
                TokenGroup::Color,
                "#18181B",
                "#FAFAFA",
                true,
            ),
            TokenVariable::new("radius.md", TokenGroup::Radius, "6 px", "6 px", false),
            TokenVariable::new("spacing.s4", TokenGroup::Spacing, "16 px", "16 px", true),
        ];
        assert_eq!(token_parity_counts(&vars), (2, 1));
    }

    #[test]
    fn ledger_net_total_filters_by_status() {
        let entries = vec![
            LedgerEntry::new(
                "1",
                "Cloud GPU",
                "Infra",
                "Dec 05",
                -400.0,
                LedgerStatus::Settled,
            ),
            LedgerEntry::new(
                "2",
                "Enterprise Seat",
                "Revenue",
                "Dec 05",
                1200.0,
                LedgerStatus::Settled,
            ),
            LedgerEntry::new(
                "3",
                "Edge CDN",
                "Infra",
                "Dec 04",
                -150.0,
                LedgerStatus::Pending,
            ),
        ];
        assert!((ledger_net_total(&entries, None) - 650.0).abs() < 0.01);
        assert!((ledger_net_total(&entries, Some(LedgerStatus::Settled)) - 800.0).abs() < 0.01);
        assert!((ledger_net_total(&entries, Some(LedgerStatus::Pending)) + 150.0).abs() < 0.01);
    }
}
