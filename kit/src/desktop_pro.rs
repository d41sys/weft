//! Native desktop application components:
//! [`WorkspaceSwitcher`], [`ApiKeyManager`], [`UsageMeter`], [`ModelSelector`],
//! [`ChangelogFeed`], and [`BentoGrid`].

use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Cross, Cx, El, Family, Key, KeyEvent, Placement, Role, Side, TextAlign,
    col, icon, overlay, row, text,
};

use crate::brand_marks::{Brand, BrandMark, MarkInk};
use crate::button::{Button, ButtonSize, ButtonVariant, IconButton};
use crate::card::{Card, CardStyle, card_frame};
use crate::choice::Tone;
use crate::divider::Divider;
use crate::look::{
    Action, Handler, disclosure_body, disclosure_chevron, quick, scaled, tone_color, tone_ink,
    tone_tint, whole_percent,
};
use crate::option_row::{OptionRow, menu_surface};
use crate::persona::derive_initials;
use crate::tag::Tag;

// ---------------------------------------------------------------------------
// 1. WorkspaceSwitcher (Multi-tenant org/workspace switcher)
// ---------------------------------------------------------------------------

/// One workspace entry in a [`WorkspaceSwitcher`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkspaceOption {
    /// Unique workspace identifier.
    pub id: String,
    /// Workspace display name.
    pub name: String,
    /// Plan tier badge (e.g. `"PRO"`, `"TEAM"`, `"FREE"`).
    pub plan: String,
    /// Member count label (e.g. `"12 members"`).
    pub subtitle: String,
    /// Accent tone for the workspace tile.
    pub tone: Tone,
}

impl WorkspaceOption {
    /// Creates a workspace option.
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        plan: impl Into<String>,
        subtitle: impl Into<String>,
        tone: Tone,
    ) -> WorkspaceOption {
        WorkspaceOption {
            id: id.into(),
            name: name.into(),
            plan: plan.into(),
            subtitle: subtitle.into(),
            tone,
        }
    }
}

/// Multi-tenant workspace / organization switcher
/// with initials badge, plan pill, animated dropdown list, and `+ Create workspace` action.
pub struct WorkspaceSwitcher<S> {
    key: Key,
    workspaces: Vec<WorkspaceOption>,
    active: String,
    open: bool,
    on_toggle: Option<Action<S>>,
    on_select: Option<Handler<S, String>>,
    on_create: Option<Action<S>>,
}

impl<S: 'static> WorkspaceSwitcher<S> {
    /// Creates a workspace switcher with `workspaces`, `active` workspace id, and `open` state.
    pub fn new(
        key: impl Into<Key>,
        workspaces: impl IntoIterator<Item = WorkspaceOption>,
        active: impl Into<String>,
        open: bool,
    ) -> WorkspaceSwitcher<S> {
        WorkspaceSwitcher {
            key: key.into(),
            workspaces: workspaces.into_iter().collect(),
            active: active.into(),
            open,
            on_toggle: None,
            on_select: None,
            on_create: None,
        }
    }

    /// Called when the trigger header is clicked to open or close the list.
    pub fn on_toggle(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_toggle = Some(Rc::new(f));
        self
    }

    /// Called with the selected workspace id.
    pub fn on_select(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Called when the user clicks `+ Create workspace`.
    pub fn on_create(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_create = Some(Rc::new(f));
        self
    }

    /// Builds the workspace switcher element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let current = self
            .workspaces
            .iter()
            .find(|w| w.id == self.active)
            .or_else(|| self.workspaces.first())
            .cloned()
            .unwrap_or_else(|| {
                WorkspaceOption::new("default", "Workspace", "Free", "", Tone::Accent)
            });

        let badge_tile = |ws: &WorkspaceOption, sz: f32| {
            row()
                .size(sz, sz)
                .shrink(0.0)
                .center()
                .radius(t.radii.small)
                .fill(tone_tint(t, ws.tone))
                .border(1.0, tone_color(t, ws.tone).with_alpha(0.35))
                .child(
                    text(derive_initials(&ws.name))
                        .font_size(if sz >= 28.0 { 11.0 } else { 10.0 })
                        .weight(t.text.weight.bold)
                        .color(tone_ink(t, ws.tone)),
                )
        };

        let name = format!("Switch workspace: {}", current.name);
        let face = row()
            .w_full()
            .gap(10.0)
            .align(Align::Center)
            .child(badge_tile(&current, 28.0))
            .child(
                col()
                    .grow(1.0)
                    .gap(1.0)
                    .child(
                        row()
                            .align(Align::Center)
                            .gap(6.0)
                            .child(
                                text(current.name.clone())
                                    .font_size(t.text.sm.size)
                                    .weight(t.text.weight.semibold)
                                    .color(c.text_strong),
                            )
                            .child(Tag::new(current.plan.clone()).tone(current.tone).build(cx)),
                    )
                    .child(
                        text(current.subtitle.clone())
                            .font_size(t.text.xs.size)
                            .color(c.text_muted),
                    ),
            )
            .child(
                row()
                    .size(22.0, 22.0)
                    .shrink(0.0)
                    .center()
                    .child(disclosure_chevron(self.open, 13.0, c.text_muted)),
            );
        let mut trigger = Card::new()
            .key(format!("{}:trigger", self.key))
            .style(CardStyle::Panel)
            .pad(6.0)
            .expanded(self.open)
            .child(face);
        if let Some(cb) = self.on_toggle {
            trigger = trigger.on_press(name.clone(), move |s, a| cb(s, a));
        }
        let mut trigger = trigger.build(cx).label(name).w_full();
        if self.open {
            trigger = trigger.border(1.0, c.line_strong);
        }

        let mut list = col().w_full().pad(4.0).gap(2.0).hover_group();
        for ws in &self.workspaces {
            let is_cur = ws.id == self.active;
            let mut item = OptionRow::new(format!("{}:ws:{}", self.key, ws.id), ws.name.clone())
                .lead(badge_tile(ws, 24.0))
                .description(ws.subtitle.clone())
                .hint(ws.plan.clone())
                .highlighted(is_cur)
                .selected(is_cur)
                .chosen(is_cur)
                .standalone(true);
            if let Some(ref cb) = self.on_select {
                let f = Rc::clone(cb);
                let id = ws.id.clone();
                item = item.on_press(move |s, a| f(s, a, id.clone()));
            }
            list = list.child(item.build(cx));
        }

        if let Some(cb) = self.on_create {
            let add_btn = OptionRow::new(format!("{}:create", self.key), "Create workspace")
                .role(Role::Button)
                .icon(Builtin::Plus)
                .standalone(true)
                .on_press(move |s, a| cb(s, a))
                .build(cx);
            list = list
                .child(Divider::horizontal().build(cx).margin_xy(0.0, 2.0))
                .child(add_btn);
        }

        let drawer_key = format!("{}:drawer", self.key);
        let drawer = card_frame(t, CardStyle::Panel, col()).w_full().child(list);

        col()
            .key(self.key)
            .w_full()
            .gap(if self.open { 6.0 } else { 0.0 })
            .child(trigger)
            .child(disclosure_body(drawer_key, t, self.open.then_some(drawer)))
    }
}

// ---------------------------------------------------------------------------
// 2. ApiKeyManager (Developer / BYOK Secret Vault)
// ---------------------------------------------------------------------------

/// Masks an API key secret, keeping a prefix and up to the last 4 characters visible
/// (e.g. `"wft_••••9a3f"`). At least half of the secret, and at least 8 characters of it, stay
/// hidden: a short one shows less of its prefix, then less of its end.
pub fn mask_api_key(secret: &str) -> String {
    let chars: Vec<char> = secret.chars().collect();
    let shown = chars.len().saturating_sub(chars.len().div_ceil(2).max(8));
    if shown == 0 {
        return "••••••••".to_string();
    }
    let suffix_len = shown.min(4);
    let prefix_len = chars
        .iter()
        .position(|&c| c == '_')
        .map_or(4, |i| (i + 1).min(9))
        .min(shown - suffix_len);
    let prefix: String = chars[..prefix_len].iter().collect();
    let suffix: String = chars[chars.len() - suffix_len..].iter().collect();
    format!("{prefix}••••{suffix}")
}

/// One API key row in an [`ApiKeyManager`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ApiKeyEntry {
    /// Unique identifier.
    pub id: String,
    /// Human name (e.g. `"Production Metal CI"`).
    pub name: String,
    /// Full secret token string.
    pub secret: String,
    /// Scope tag (e.g. `"read/write"`, `"read-only"`).
    pub scope: String,
    /// Last used timestamp (e.g. `"2m ago"`, `"Never"`).
    pub last_used: String,
    /// Whether this row is currently unmasked.
    pub revealed: bool,
}

impl ApiKeyEntry {
    /// Creates a masked API key entry.
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        secret: impl Into<String>,
        scope: impl Into<String>,
        last_used: impl Into<String>,
    ) -> ApiKeyEntry {
        ApiKeyEntry {
            id: id.into(),
            name: name.into(),
            secret: secret.into(),
            scope: scope.into(),
            last_used: last_used.into(),
            revealed: false,
        }
    }

    /// Sets whether the full secret is revealed.
    pub fn revealed(mut self, on: bool) -> Self {
        self.revealed = on;
        self
    }
}

/// Developer API key & BYOK credential manager
/// with masking, reveal toggle, copy feedback, scope badges, revoke, and key generation.
pub struct ApiKeyManager<S> {
    key: Key,
    keys: Vec<ApiKeyEntry>,
    copied_id: Option<String>,
    on_toggle_reveal: Option<Handler<S, String>>,
    on_copy: Option<Handler<S, String>>,
    on_revoke: Option<Handler<S, String>>,
    on_create: Option<Action<S>>,
}

impl<S: 'static> ApiKeyManager<S> {
    /// Creates an API key manager displaying `keys`.
    pub fn new(
        key: impl Into<Key>,
        keys: impl IntoIterator<Item = ApiKeyEntry>,
    ) -> ApiKeyManager<S> {
        ApiKeyManager {
            key: key.into(),
            keys: keys.into_iter().collect(),
            copied_id: None,
            on_toggle_reveal: None,
            on_copy: None,
            on_revoke: None,
            on_create: None,
        }
    }

    /// Marks `id` as recently copied so its copy button displays a green checkmark.
    pub fn copied_id(mut self, id: Option<String>) -> Self {
        self.copied_id = id;
        self
    }

    /// Called when toggling reveal/mask on a key id.
    pub fn on_toggle_reveal(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_toggle_reveal = Some(Rc::new(f));
        self
    }

    /// Called when copying a key id.
    pub fn on_copy(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_copy = Some(Rc::new(f));
        self
    }

    /// Called when revoking a key id.
    pub fn on_revoke(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_revoke = Some(Rc::new(f));
        self
    }

    /// Called when clicking `+ Generate key`.
    pub fn on_create(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_create = Some(Rc::new(f));
        self
    }

    /// Builds the API key manager element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;

        let mut header = row()
            .w_full()
            .pad_xy(12.0, 8.0)
            .align(Align::Center)
            .gap(8.0)
            .child(
                icon(Builtin::KeyRound)
                    .size(14.0)
                    .color(c.text_muted)
                    .into(),
            )
            .child(
                text(format!("API keys ({})", self.keys.len()))
                    .font_size(t.text.xs.size)
                    .weight(t.text.weight.semibold)
                    .color(c.text_strong)
                    .grow(1.0),
            );
        if let Some(cb) = self.on_create {
            let btn = Button::new(format!("{}:new", self.key), "Generate key")
                .variant(ButtonVariant::Secondary)
                .size(ButtonSize::XSmall)
                .icon(Builtin::Plus)
                .on_press(move |s, a| cb(s, a))
                .build(cx);
            header = header.child(btn);
        }

        let mut list = col().w_full();
        for (idx, item) in self.keys.into_iter().enumerate() {
            if idx > 0 {
                list = list.child(Divider::horizontal().build(cx));
            }
            let shown = if item.revealed {
                item.secret.clone()
            } else {
                mask_api_key(&item.secret)
            };
            let is_copied = self.copied_id.as_deref() == Some(item.id.as_str());

            let icon_btn = |k: String, lbl: &str, glyph: Builtin, tone: Tone| {
                IconButton::new(k, lbl, glyph)
                    .size(ButtonSize::XSmall)
                    .tone(tone)
            };

            let mut rev_btn = icon_btn(
                format!("{}:rev:{}", self.key, item.id),
                if item.revealed {
                    "Hide key"
                } else {
                    "Reveal key"
                },
                if item.revealed {
                    Builtin::EyeOff
                } else {
                    Builtin::Eye
                },
                Tone::Neutral,
            );
            if let Some(ref cb) = self.on_toggle_reveal {
                let f = Rc::clone(cb);
                let id = item.id.clone();
                rev_btn = rev_btn.on_press(move |s, a| f(s, a, id.clone()));
            }

            let mut copy_btn = icon_btn(
                format!("{}:cp:{}", self.key, item.id),
                "Copy key",
                if is_copied {
                    Builtin::Check
                } else {
                    Builtin::Copy
                },
                if is_copied {
                    Tone::Success
                } else {
                    Tone::Neutral
                },
            );
            if let Some(ref cb) = self.on_copy {
                let f = Rc::clone(cb);
                let id = item.id.clone();
                copy_btn = copy_btn.on_press(move |s, a| f(s, a, id.clone()));
            }

            let mut del_btn = icon_btn(
                format!("{}:del:{}", self.key, item.id),
                "Revoke key",
                Builtin::Trash,
                Tone::Danger,
            );
            if let Some(ref cb) = self.on_revoke {
                let f = Rc::clone(cb);
                let id = item.id.clone();
                del_btn = del_btn.on_press(move |s, a| f(s, a, id.clone()));
            }

            list = list.child(
                row()
                    .w_full()
                    .pad_xy(12.0, 9.0)
                    .gap(10.0)
                    .align(Align::Center)
                    .child(
                        col()
                            .grow(1.0)
                            .gap(2.0)
                            .child(
                                row()
                                    .align(Align::Center)
                                    .gap(6.0)
                                    .child(
                                        text(item.name)
                                            .font_size(t.text.xs.size)
                                            .weight(t.text.weight.semibold)
                                            .color(c.text_strong),
                                    )
                                    .child(Tag::new(item.scope).build(cx)),
                            )
                            .child(
                                text(shown)
                                    .family(Family::Mono)
                                    .font_size(t.text.xs.size)
                                    .color(c.text_muted),
                            ),
                    )
                    .child(
                        text(item.last_used)
                            .w(52.0)
                            .shrink(0.0)
                            .text_align(TextAlign::End)
                            .font_size(t.text.xs.size)
                            .color(c.text_muted),
                    )
                    .child(
                        row()
                            .align(Align::Center)
                            .gap(2.0)
                            .child(rev_btn.build(cx))
                            .child(copy_btn.build(cx))
                            .child(del_btn.build(cx)),
                    ),
            );
        }

        card_frame(t, CardStyle::Panel, col())
            .key(self.key)
            .role(Role::Region)
            .label("API keys")
            .w_full()
            .clip()
            .child(header)
            .child(Divider::horizontal().build(cx))
            .child(list)
    }
}

// ---------------------------------------------------------------------------
// 3. UsageMeter (SaaS & AI Quota Billing Consumption Meter)
// ---------------------------------------------------------------------------

/// Computes `(ratio 0..=1, threshold_tone)` for a usage quota.
pub fn usage_ratio_and_tone(used: f64, limit: f64) -> (f32, Tone) {
    let ratio = if limit <= 0.0 {
        0.0
    } else {
        (used / limit).clamp(0.0, 1.0) as f32
    };
    let tone = if ratio >= 0.92 {
        Tone::Danger
    } else if ratio >= 0.78 {
        Tone::Warning
    } else {
        Tone::Accent
    };
    (ratio, tone)
}

/// One metered resource row in a [`UsageMeter`].
#[derive(Clone, Debug, PartialEq)]
pub struct UsageQuota {
    /// Resource name (e.g. `"AI Tokens"`, `"Build minutes"`).
    pub label: String,
    /// Current usage value.
    pub used: f64,
    /// Plan ceiling.
    pub limit: f64,
    /// Formatted display unit (e.g. `"M"`, `"min"`, `"GB"`).
    pub unit: String,
}

impl UsageQuota {
    /// Creates a usage quota row.
    pub fn new(
        label: impl Into<String>,
        used: f64,
        limit: f64,
        unit: impl Into<String>,
    ) -> UsageQuota {
        UsageQuota {
            label: label.into(),
            used: used.max(0.0),
            limit: limit.max(1e-6),
            unit: unit.into(),
        }
    }
}

/// Billing & AI token quota consumption meter with
/// threshold-aware progress bars, reset countdown footer, and upgrade CTA.
pub struct UsageMeter<S> {
    key: Key,
    plan: String,
    resets_in: String,
    quotas: Vec<UsageQuota>,
    on_upgrade: Option<Action<S>>,
}

impl<S: 'static> UsageMeter<S> {
    /// Creates a usage meter for `plan`, `resets_in` label, and `quotas`. Empty words are not
    /// shown.
    pub fn new(
        key: impl Into<Key>,
        plan: impl Into<String>,
        resets_in: impl Into<String>,
        quotas: impl IntoIterator<Item = UsageQuota>,
    ) -> UsageMeter<S> {
        UsageMeter {
            key: key.into(),
            plan: plan.into(),
            resets_in: resets_in.into(),
            quotas: quotas.into_iter().collect(),
            on_upgrade: None,
        }
    }

    /// Called when the user clicks the Upgrade CTA.
    pub fn on_upgrade(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_upgrade = Some(Rc::new(f));
        self
    }

    /// Builds the usage meter element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;

        let mut rows = col().w_full().gap(10.0);
        for q in self.quotas {
            let (ratio, tone) = usage_ratio_and_tone(q.used, q.limit);
            let pct = whole_percent(f64::from(ratio) * 100.0);
            let fmt_num = |v: f64| {
                if (v - v.round()).abs() < 1e-2 {
                    format!("{v:.0}")
                } else {
                    format!("{v:.1}")
                }
            };
            let usage_lbl = format!("{} / {} {}", fmt_num(q.used), fmt_num(q.limit), q.unit);
            let bar = crate::meter::LinearGauge::new(q.label.clone(), ratio)
                .thresholds(0.78, 0.92)
                .base_tone(Tone::Accent)
                .readout(usage_lbl.clone())
                .height(6.0)
                .bar_only(true)
                .build(cx);

            rows = rows.child(
                col()
                    .w_full()
                    .gap(5.0)
                    .child(
                        row()
                            .w_full()
                            .align(Align::Center)
                            .gap(8.0)
                            .child(
                                text(q.label)
                                    .font_size(t.text.xs.size)
                                    .weight(t.text.weight.medium)
                                    .color(c.text_strong)
                                    .grow(1.0),
                            )
                            .child(
                                text(usage_lbl)
                                    .family(Family::Mono)
                                    .font_size(t.text.xs.size)
                                    .color(c.text_muted),
                            )
                            .child(
                                text(format!("{pct:.0}%"))
                                    .w(34.0)
                                    .shrink(0.0)
                                    .text_align(TextAlign::End)
                                    .family(Family::Mono)
                                    .font_size(t.text.xs.size)
                                    .weight(t.text.weight.semibold)
                                    .color(if tone == Tone::Accent {
                                        c.text_strong
                                    } else {
                                        tone_ink(t, tone)
                                    }),
                            ),
                    )
                    .child(bar),
            );
        }

        let mut plan = self.plan;
        if !plan.is_empty() && !self.resets_in.is_empty() {
            plan.push_str(" · ");
        }
        plan.push_str(&self.resets_in);
        let has_footer = !plan.is_empty() || self.on_upgrade.is_some();
        let mut footer = row().w_full().align(Align::Center).gap(8.0).child(
            text(plan)
                .font_size(t.text.xs.size)
                .color(c.text_muted)
                .grow(1.0),
        );
        if let Some(cb) = self.on_upgrade {
            let btn = Button::new(format!("{}:upgrade", self.key), "Upgrade")
                .size(ButtonSize::XSmall)
                .on_press(move |s, a| cb(s, a))
                .build(cx)
                .label("Upgrade plan");
            footer = footer.child(btn);
        }

        let card = card_frame(t, CardStyle::Panel, col())
            .key(self.key)
            .role(Role::Region)
            .label("Usage meter")
            .w_full()
            .pad(12.0)
            .gap(12.0)
            .child(rows);
        if has_footer {
            card.child(Divider::horizontal().build(cx)).child(footer)
        } else {
            card
        }
    }
}

// ---------------------------------------------------------------------------
// 4. ModelSelector (AI Model Picker)
// ---------------------------------------------------------------------------

/// Metadata describing one AI model in a [`ModelSelector`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AiModelSpec {
    /// Model slug id (e.g. `"atlas-4.5-pro"`).
    pub id: String,
    /// Display name.
    pub name: String,
    /// Provider or family (e.g. `"Studio"`, `"Cloud"`).
    pub provider: String,
    /// Context / latency summary (e.g. `"1M ctx · fast"`).
    pub spec: String,
    /// Capability pills (e.g. `["Reasoning", "Vision"]`).
    pub tags: Vec<String>,
    /// Semantic accent tone.
    pub tone: Tone,
    /// The maker's mark, shown in place of the generic picture.
    pub mark: Option<Brand>,
    /// A word on it ("New").
    pub badge: Option<String>,
}

impl AiModelSpec {
    /// Creates a model specification.
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        provider: impl Into<String>,
        spec: impl Into<String>,
        tags: impl IntoIterator<Item = impl Into<String>>,
        tone: Tone,
    ) -> AiModelSpec {
        AiModelSpec {
            id: id.into(),
            name: name.into(),
            provider: provider.into(),
            spec: spec.into(),
            tags: tags.into_iter().map(Into::into).collect(),
            tone,
            mark: None,
            badge: None,
        }
    }

    /// The maker's mark, shown in the text's colour on a raised tile.
    pub fn mark(mut self, brand: Brand) -> Self {
        self.mark = Some(brand);
        self
    }

    /// A word on it, beside its name ("New").
    pub fn badge(mut self, words: impl Into<String>) -> Self {
        self.badge = Some(words.into());
        self
    }
}

/// Whether the list of a [`ModelSelector::menu`] is open.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ModelMenu {
    open: bool,
}

impl ModelMenu {
    /// Whether the list is open.
    pub fn is_open(&self) -> bool {
        self.open
    }
}

/// The name of the button of a [`ModelSelector::menu`], whether its list is open, and where the
/// app keeps that.
type Menu<S> = (String, bool, fn(&mut S) -> &mut ModelMenu);

/// The models to choose from: each with its maker's mark, what it can do and its context
/// window. A list on a card or, with [`ModelSelector::menu`], the model in use as a small button
/// for the line under a composer that opens the list. The arrows, Home and End walk it.
pub struct ModelSelector<S> {
    key: Key,
    models: Vec<AiModelSpec>,
    selected: String,
    on_select: Option<Handler<S, String>>,
    menu: Option<Menu<S>>,
}

impl<S: 'static> ModelSelector<S> {
    /// Creates a model selector with `models` and the currently `selected` model id.
    pub fn new(
        key: impl Into<Key>,
        models: impl IntoIterator<Item = AiModelSpec>,
        selected: impl Into<String>,
    ) -> ModelSelector<S> {
        ModelSelector {
            key: key.into(),
            models: models.into_iter().collect(),
            selected: selected.into(),
            on_select: None,
            menu: None,
        }
    }

    /// Shows only the model in use, as a small button named `label` ("Model") that opens the
    /// list over the page. A choice or Escape closes it.
    pub fn menu(
        mut self,
        label: impl Into<String>,
        model: &ModelMenu,
        get: fn(&mut S) -> &mut ModelMenu,
    ) -> Self {
        self.menu = Some((label.into(), model.open, get));
        self
    }

    /// Called when the user selects a model.
    pub fn on_select(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Builds the model selector element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let key = self.key.as_str().to_owned();
        let trigger = format!("{key}:trigger");
        let at = self.models.iter().position(|m| m.id == self.selected);
        let shown = at.map(|i| self.models[i].name.clone());
        let keys: Vec<String> = self
            .models
            .iter()
            .map(|m| format!("{key}:m:{}", m.id))
            .collect();
        let close = self.menu.as_ref().map(|m| m.2);

        let mut list = col().w_full().gap(3.0).hover_group();
        if self.menu.as_ref().is_none_or(|m| m.1) {
            for (m, row_key) in self.models.into_iter().zip(&keys) {
                let active = m.id == self.selected;
                let about = std::iter::once(m.provider)
                    .chain(m.tags)
                    .filter(|w| !w.is_empty())
                    .collect::<Vec<_>>();
                let tile = row()
                    .size(24.0, 24.0)
                    .shrink(0.0)
                    .center()
                    .radius(t.radii.small);
                // The maker's mark sits on a raised tile with a hairline, in the text's colour,
                // as in the composer's picker; without one, the tone's tint carries a generic
                // picture.
                let tile = match m.mark {
                    Some(brand) => tile.fill(t.colors.raised).border(1.0, t.colors.line).child(
                        BrandMark::new(brand, "")
                            .height(14.0)
                            .ink(MarkInk::Mono)
                            .on(t.colors.raised)
                            .build(cx),
                    ),
                    None => tile.fill(tone_tint(t, m.tone)).child(
                        icon(Builtin::Brain)
                            .size(13.0)
                            .color(tone_ink(t, m.tone))
                            .into(),
                    ),
                };
                let mut item = OptionRow::new(row_key.as_str(), m.name)
                    .lead(tile)
                    .description(about.join(" · "))
                    .hint(m.spec)
                    .highlighted(active)
                    .selected(active)
                    .chosen(active)
                    .standalone(true);
                if let Some(words) = m.badge {
                    item = item.tag(words);
                }
                let choose = self.on_select.clone();
                if choose.is_some() || close.is_some() {
                    let id = m.id;
                    let back = trigger.clone();
                    item = item.on_press(move |s, a| {
                        if let Some(get) = close {
                            get(s).open = false;
                            a.focus(back.clone());
                        }
                        if let Some(f) = &choose {
                            f(s, a, id.clone());
                        }
                    });
                }
                list = list.child(item.build(cx));
            }
        }
        let count = keys.len();
        let from = keys.iter().position(|k| cx.is_focused(k)).or(at);
        let first = keys.get(at.unwrap_or(0)).cloned();
        let list = list.on_key_with(move |_, a, ev: &KeyEvent| {
            let to = match ev.key.as_str() {
                _ if count == 0 => return false,
                "ArrowDown" => from.map_or(0, |i| (i + 1) % count),
                "ArrowUp" => from.map_or(count - 1, |i| (i + count - 1) % count),
                "Home" => 0,
                "End" => count - 1,
                _ => return false,
            };
            a.focus(keys[to].clone());
            true
        });

        let Some((label, open, get)) = self.menu else {
            return card_frame(t, CardStyle::Panel, col())
                .key(self.key)
                .role(Role::ListBox)
                .label("AI model selector")
                .w_full()
                .child(list.pad(4.0));
        };
        let button = Button::new(trigger.as_str(), shown.unwrap_or_else(|| label.clone()))
            .variant(ButtonVariant::Ghost)
            .size(ButtonSize::Compact)
            .icon(Builtin::Sparkle)
            .trailing_icon(Builtin::ChevronDown)
            .expanded(open)
            .on_press(move |s, _| get(s).open = !open)
            .build(cx)
            .describe(label.clone());
        let mut root = col().key(self.key).align(Align::Start).child(button);
        if let Some(first) = first.filter(|_| open) {
            root = root.child(
                menu_surface(t, overlay())
                    .key(format!("{key}:list"))
                    .role(Role::ListBox)
                    .label(label)
                    .anchor(trigger.as_str())
                    .placement(
                        Placement::default()
                            .side(Side::Bottom)
                            .cross(Cross::Start)
                            .gap(4.0),
                    )
                    .w(scaled(t, 300.0))
                    .initial_focus(first)
                    .on_dismiss_with(move |s, a| {
                        get(s).open = false;
                        a.focus(trigger.clone());
                    })
                    .child(list),
            );
        }
        root
    }
}

// ---------------------------------------------------------------------------
// 5. ChangelogFeed (In-App Release Notes)
// ---------------------------------------------------------------------------

/// Category tag for one bullet in a [`ChangelogEntry`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChangeKind {
    /// Newly launched capability.
    New,
    /// Enhancement to an existing feature.
    Improved,
    /// Bug fix.
    Fixed,
}

impl ChangeKind {
    fn label(self) -> &'static str {
        match self {
            ChangeKind::New => "New",
            ChangeKind::Improved => "Improved",
            ChangeKind::Fixed => "Fixed",
        }
    }

    fn tone(self) -> Tone {
        match self {
            ChangeKind::New => Tone::Accent,
            ChangeKind::Improved => Tone::Success,
            ChangeKind::Fixed => Tone::Warning,
        }
    }
}

/// One release entry in a [`ChangelogFeed`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChangelogEntry {
    /// Semantic version string (e.g. `"v0.2.4"`).
    pub version: String,
    /// Release date label (e.g. `"Dec 2026"`).
    pub date: String,
    /// Release headline.
    pub title: String,
    /// Ordered list of `(kind, description)` changes.
    pub changes: Vec<(ChangeKind, String)>,
}

impl ChangelogEntry {
    /// Creates a changelog release entry.
    pub fn new(
        version: impl Into<String>,
        date: impl Into<String>,
        title: impl Into<String>,
        changes: impl IntoIterator<Item = (ChangeKind, impl Into<String>)>,
    ) -> ChangelogEntry {
        ChangelogEntry {
            version: version.into(),
            date: date.into(),
            title: title.into(),
            changes: changes.into_iter().map(|(k, s)| (k, s.into())).collect(),
        }
    }
}

/// In-app What's New / release notes feed with version pills,
/// release dates, and categorized `New` / `Improved` / `Fixed` items.
pub struct ChangelogFeed {
    key: Key,
    entries: Vec<ChangelogEntry>,
}

impl ChangelogFeed {
    /// Creates a changelog feed from ordered release `entries`.
    pub fn new(
        key: impl Into<Key>,
        entries: impl IntoIterator<Item = ChangelogEntry>,
    ) -> ChangelogFeed {
        ChangelogFeed {
            key: key.into(),
            entries: entries.into_iter().collect(),
        }
    }

    /// Builds the changelog feed element.
    pub fn build<S: 'static>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;

        let mut list = col().w_full().gap(12.0);
        for (idx, entry) in self.entries.into_iter().enumerate() {
            if idx > 0 {
                list = list.child(Divider::horizontal().build(cx));
            }
            let mut items = col().w_full().gap(6.0);
            for (kind, desc) in entry.changes {
                items = items.child(
                    row()
                        .w_full()
                        .align(Align::Center)
                        .gap(8.0)
                        .child(
                            // One column as wide as the longest kind, its tags starting where
                            // the version over them does.
                            row()
                                .min_w(scaled(t, 72.0))
                                .shrink(0.0)
                                .child(Tag::new(kind.label()).tone(kind.tone()).build(cx)),
                        )
                        .child(
                            text(desc)
                                .font_size(t.text.xs.size)
                                .color(c.text_body)
                                .grow(1.0),
                        ),
                );
            }
            list = list.child(
                col()
                    .w_full()
                    .gap(8.0)
                    .child(
                        row()
                            .w_full()
                            .align(Align::Center)
                            .gap(8.0)
                            .child(Tag::new(entry.version).build(cx))
                            .child(
                                text(entry.title)
                                    .font_size(t.text.sm.size)
                                    .weight(t.text.weight.semibold)
                                    .color(c.text_strong)
                                    .grow(1.0),
                            )
                            .child(
                                text(entry.date)
                                    .font_size(t.text.xs.size)
                                    .color(c.text_muted),
                            ),
                    )
                    .child(items),
            );
        }

        card_frame(t, CardStyle::Panel, col())
            .key(self.key)
            .role(Role::Region)
            .label("Changelog")
            .w_full()
            .pad(12.0)
            .child(list)
    }
}

// ---------------------------------------------------------------------------
// 6. BentoGrid (Asymmetric 21st-Century Feature & KPI Card Grid)
// ---------------------------------------------------------------------------

/// One card cell inside a [`BentoGrid`].
pub struct BentoCell<S> {
    /// Short uppercase / pill eyebrow label.
    pub eyebrow: String,
    /// Card headline.
    pub title: String,
    /// Concise description.
    pub description: String,
    /// Leading vector icon.
    pub glyph: Builtin,
    /// Semantic accent tone.
    pub tone: Tone,
    /// Optional KPI metric value displayed prominently (e.g. `"2.39 ms"`).
    pub metric: Option<String>,
    /// Relative horizontal span weight (`1.0` = standard, `2.0` = wide feature tile).
    pub span: f32,
    /// Optional custom body visual slot.
    pub visual: Option<El<S>>,
}

impl<S> BentoCell<S> {
    /// Creates a standard-width Bento cell.
    pub fn new(
        eyebrow: impl Into<String>,
        title: impl Into<String>,
        description: impl Into<String>,
        glyph: Builtin,
        tone: Tone,
    ) -> BentoCell<S> {
        BentoCell {
            eyebrow: eyebrow.into(),
            title: title.into(),
            description: description.into(),
            glyph,
            tone,
            metric: None,
            span: 1.0,
            visual: None,
        }
    }

    /// Sets a prominent KPI figure, in tabular numerals.
    pub fn metric(mut self, value: impl Into<String>) -> Self {
        self.metric = Some(value.into());
        self
    }

    /// Sets the relative column span weight (`1.0`..`3.0`).
    pub fn span(mut self, weight: f32) -> Self {
        self.span = weight.clamp(1.0, 3.0);
        self
    }

    /// Attaches an embedded visual element inside the cell.
    pub fn visual(mut self, el: El<S>) -> Self {
        self.visual = Some(el);
        self
    }
}

/// Asymmetric Bento feature & metrics grid
/// organized into responsive horizontal rows of weighted [`BentoCell`] tiles.
pub struct BentoGrid<S> {
    key: Key,
    rows: Vec<Vec<BentoCell<S>>>,
}

impl<S: 'static> BentoGrid<S> {
    /// Creates an empty Bento grid.
    pub fn new(key: impl Into<Key>) -> BentoGrid<S> {
        BentoGrid {
            key: key.into(),
            rows: Vec::new(),
        }
    }

    /// Appends one horizontal row of weighted [`BentoCell`] tiles.
    pub fn row(mut self, cells: impl IntoIterator<Item = BentoCell<S>>) -> Self {
        self.rows.push(cells.into_iter().collect());
        self
    }

    /// Builds the Bento grid element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;

        let mut grid = col().key(self.key).w_full().gap(10.0);
        for row_cells in self.rows {
            let mut r = row().w_full().gap(10.0);
            for cell in row_cells {
                let mut card = card_frame(t, CardStyle::Raised, col())
                    .w(0.0)
                    .grow(cell.span)
                    .pad(14.0)
                    .gap(8.0)
                    .hover_border(c.line_strong)
                    .animate(quick(t))
                    .child(
                        row()
                            .w_full()
                            .align(Align::Center)
                            .gap(8.0)
                            .child(
                                row()
                                    .size(26.0, 26.0)
                                    .shrink(0.0)
                                    .center()
                                    .radius(t.radii.small)
                                    .fill(tone_tint(t, cell.tone))
                                    .child(
                                        icon(cell.glyph)
                                            .size(14.0)
                                            .color(tone_ink(t, cell.tone))
                                            .into(),
                                    ),
                            )
                            .child(
                                text(cell.eyebrow)
                                    .font_size(t.text.xs.size)
                                    .weight(t.text.weight.semibold)
                                    .color(tone_ink(t, cell.tone))
                                    .grow(1.0),
                            ),
                    )
                    .child(
                        text(cell.title)
                            .font_size(t.text.md.size)
                            .weight(t.text.weight.semibold)
                            .color(c.text_strong),
                    )
                    .child(
                        text(cell.description)
                            .font_size(t.text.xs.size)
                            .color(c.text_muted),
                    );
                if let Some(metric) = cell.metric {
                    card = card.child(
                        text(metric)
                            .tabular_nums()
                            .font_size(t.text.lg.size)
                            .weight(t.text.weight.bold)
                            .color(c.text_strong),
                    );
                }
                if let Some(vis) = cell.visual {
                    card = card.child(vis);
                }
                r = r.child(card);
            }
            grid = grid.child(r);
        }
        grid
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mask_api_key_preserves_prefix_and_last_four_chars() {
        assert_eq!(mask_api_key("wft_live_8392ab199a3f"), "wft_••••9a3f");
        assert_eq!(mask_api_key("short"), "••••••••");
    }

    #[test]
    fn mask_api_key_keeps_half_of_a_secret_and_at_least_eight_characters_hidden() {
        assert_eq!(mask_api_key("abcdefgh"), "••••••••");
        assert_eq!(mask_api_key("abcdefghi"), "••••i");
        assert_eq!(mask_api_key("hunter2_pass"), "••••pass");
        assert_eq!(mask_api_key("abcdefg_ijklmnop"), "abcd••••mnop");
        for n in 0..64 {
            for at in 0..n {
                let secret: String = (0..n).map(|i| if i == at { '_' } else { 'x' }).collect();
                let masked = mask_api_key(&secret);
                let shown = masked.chars().filter(|&c| c != '•').count();
                let hidden = n - shown;
                assert!(hidden >= n.min(8) && hidden * 2 >= n, "{secret}: {masked}");
            }
        }
    }

    #[test]
    fn usage_ratio_maps_thresholds_to_semantic_tones() {
        assert_eq!(usage_ratio_and_tone(50.0, 100.0), (0.5, Tone::Accent));
        assert_eq!(usage_ratio_and_tone(82.0, 100.0), (0.82, Tone::Warning));
        assert_eq!(usage_ratio_and_tone(96.0, 100.0), (0.96, Tone::Danger));
    }
}
