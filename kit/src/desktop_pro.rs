//! 21st-century desktop application components inspired by Linear, Raycast, Cursor, Notion,
//! VS Code, Figma, Vercel, shadcn/ui, Origin UI, Kibo UI, and Prompt-Kit:
//! [`WorkspaceSwitcher`], [`ApiKeyManager`], [`UsageMeter`], [`ModelSelector`],
//! [`ActivityBar`], [`ChangelogFeed`], [`FloatingToolbar`], and [`BentoGrid`].

use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Color, Cx, El, Family, Justify, Key, Role, TextAlign, col, el, icon, row,
    text, wrap_row,
};

use crate::choice::Tone;
use crate::look::{
    Action, Handler, collapse_exit, expand_spring, gentle, held, held_surface, hover,
    hover_selected, hover_surface, pressable, quick, reveal_slip, selected_fill, tone_color,
    tone_ink, tone_tint,
};
use crate::persona::derive_initials;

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

/// Multi-tenant workspace / organization switcher (Linear / Slack / Notion / Vercel style)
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

        let mut trigger = row()
            .key(format!("{}:trigger", self.key))
            .role(Role::Button)
            .label(format!("Switch workspace: {}", current.name))
            .expanded(self.open)
            .w_full()
            .pad(6.0)
            .gap(10.0)
            .align(Align::Center)
            .fill(c.raised)
            .hover_fill(hover_surface(t, c.raised))
            .pressed_fill(held_surface(t, c.raised))
            .border(1.0, if self.open { c.line_strong } else { c.line })
            .radius(t.radii.medium)
            .animate(quick(t))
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
                            .child(
                                row()
                                    .h(16.0)
                                    .pad_xy(5.0, 0.0)
                                    .center()
                                    .radius(t.radii.pill)
                                    .fill(tone_tint(t, current.tone))
                                    .child(
                                        text(current.plan.clone())
                                            .font_size(11.0)
                                            .weight(t.text.weight.semibold)
                                            .color(tone_ink(t, current.tone)),
                                    ),
                            ),
                    )
                    .child(
                        text(current.subtitle.clone())
                            .font_size(11.0)
                            .color(c.text_muted),
                    ),
            )
            .child(
                row()
                    .size(22.0, 22.0)
                    .shrink(0.0)
                    .center()
                    .rotate(if self.open { 180.0 } else { 0.0 })
                    .animate(quick(t))
                    .child(
                        icon(Builtin::ChevronDown)
                            .size(13.0)
                            .color(c.text_muted)
                            .into(),
                    ),
            );
        if let Some(cb) = self.on_toggle {
            trigger = trigger.on_press_with(move |s, a| cb(s, a));
        }

        let mut list = col().w_full().pad(4.0).gap(2.0);
        for ws in &self.workspaces {
            let is_cur = ws.id == self.active;
            let mut item = row()
                .key(format!("{}:ws:{}", self.key, ws.id))
                .role(Role::Option)
                .label(ws.name.clone())
                .selected(is_cur)
                .w_full()
                .pad_xy(6.0, 6.0)
                .gap(8.0)
                .align(Align::Center)
                .radius(t.radii.small)
                .fill(if is_cur {
                    selected_fill(t)
                } else {
                    Color::TRANSPARENT
                })
                .hover_fill(if is_cur { hover_selected(t) } else { hover(t) })
                .pressed_fill(held(t))
                .animate(quick(t))
                .child(badge_tile(ws, 24.0))
                .child(
                    col()
                        .grow(1.0)
                        .gap(1.0)
                        .child(
                            text(ws.name.clone())
                                .font_size(t.text.xs.size)
                                .weight(if is_cur {
                                    t.text.weight.semibold
                                } else {
                                    t.text.weight.medium
                                })
                                .color(c.text_strong),
                        )
                        .child(
                            text(ws.subtitle.clone())
                                .font_size(11.0)
                                .color(c.text_muted),
                        ),
                )
                .child(
                    row()
                        .w(36.0)
                        .shrink(0.0)
                        .justify(Justify::End)
                        .align(Align::Center)
                        .child(if is_cur {
                            icon(Builtin::Check).size(13.0).color(c.accent).into()
                        } else {
                            text(ws.plan.clone()).font_size(11.0).color(c.text_faint)
                        }),
                );
            if let Some(ref cb) = self.on_select {
                let f = Rc::clone(cb);
                let id = ws.id.clone();
                item = item.on_press_with(move |s, a| f(s, a, id.clone()));
            }
            list = list.child(pressable(t, item, false).focus_ring(Color::TRANSPARENT));
        }

        if let Some(cb) = self.on_create {
            let add_btn = row()
                .key(format!("{}:create", self.key))
                .role(Role::Button)
                .label("Create workspace")
                .w_full()
                .h(28.0)
                .pad_xy(8.0, 0.0)
                .gap(6.0)
                .align(Align::Center)
                .radius(t.radii.small)
                .fill(Color::TRANSPARENT)
                .hover_fill(hover(t))
                .pressed_fill(held(t))
                .animate(quick(t))
                .on_press_with(move |s, a| cb(s, a))
                .child(icon(Builtin::Plus).size(12.0).color(c.text_muted).into())
                .child(
                    text("Create workspace")
                        .font_size(t.text.xs.size)
                        .weight(t.text.weight.medium)
                        .color(c.text_body),
                );
            list = list
                .child(el().w_full().h(1.0).fill(c.line).margin_xy(0.0, 2.0))
                .child(pressable(t, add_btn, false).focus_ring(Color::TRANSPARENT));
        }

        let mut root = col()
            .key(self.key)
            .w_full()
            .gap(if self.open { 6.0 } else { 0.0 })
            .child(pressable(t, trigger, false).focus_ring(c.focus_ring));

        let drawer = col()
            .w_full()
            .clip()
            .enter(reveal_slip(-6.0))
            .exit(collapse_exit(t))
            .animate(expand_spring())
            .child(
                col()
                    .w_full()
                    .fill(c.raised)
                    .border(1.0, c.line)
                    .radius(t.radii.medium)
                    .child(list),
            );
        if self.open {
            root = root.child(drawer);
        }
        root
    }
}

// ---------------------------------------------------------------------------
// 2. ApiKeyManager (Developer / BYOK Secret Vault)
// ---------------------------------------------------------------------------

/// Masks an API key secret keeping the prefix and last 4 characters visible
/// (e.g. `"wft_live_••••9a3f"`).
pub fn mask_api_key(secret: &str) -> String {
    let chars: Vec<char> = secret.chars().collect();
    if chars.len() <= 8 {
        return "••••••••".to_string();
    }
    let prefix_len = secret
        .find('_')
        .map(|i| (i + 1).min(9))
        .unwrap_or(4)
        .min(chars.len().saturating_sub(4));
    let prefix: String = chars[..prefix_len].iter().collect();
    let suffix: String = chars[chars.len() - 4..].iter().collect();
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

/// Developer API key & BYOK credential manager (Stripe / OpenAI / Vercel / Linear style)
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
            let btn = row()
                .key(format!("{}:new", self.key))
                .role(Role::Button)
                .label("Generate key")
                .h(24.0)
                .pad_xy(8.0, 0.0)
                .gap(4.0)
                .center()
                .radius(t.radii.small)
                .fill(c.sunken)
                .hover_fill(hover_surface(t, c.sunken))
                .pressed_fill(held_surface(t, c.sunken))
                .border(1.0, c.line)
                .animate(quick(t))
                .on_press_with(move |s, a| cb(s, a))
                .child(icon(Builtin::Plus).size(11.0).color(c.text_strong).into())
                .child(
                    text("Generate key")
                        .font_size(11.0)
                        .weight(t.text.weight.medium)
                        .color(c.text_strong),
                );
            header = header.child(pressable(t, btn, false).focus_ring(Color::TRANSPARENT));
        }

        let mut list = col().w_full();
        for (idx, item) in self.keys.into_iter().enumerate() {
            if idx > 0 {
                list = list.child(el().w_full().h(1.0).fill(c.line));
            }
            let shown = if item.revealed {
                item.secret.clone()
            } else {
                mask_api_key(&item.secret)
            };
            let is_copied = self.copied_id.as_deref() == Some(item.id.as_str());

            let icon_btn = |k: String, lbl: &str, glyph: Builtin, colr: Color| {
                row()
                    .key(k)
                    .role(Role::Button)
                    .label(lbl)
                    .size(24.0, 24.0)
                    .shrink(0.0)
                    .center()
                    .radius(t.radii.small)
                    .fill(Color::TRANSPARENT)
                    .hover_fill(hover(t))
                    .pressed_fill(held(t))
                    .animate(quick(t))
                    .child(icon(glyph).size(13.0).color(colr).into())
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
                c.text_muted,
            );
            if let Some(ref cb) = self.on_toggle_reveal {
                let f = Rc::clone(cb);
                let id = item.id.clone();
                rev_btn = rev_btn.on_press_with(move |s, a| f(s, a, id.clone()));
            }

            let mut copy_btn = icon_btn(
                format!("{}:cp:{}", self.key, item.id),
                "Copy key",
                if is_copied {
                    Builtin::Check
                } else {
                    Builtin::Copy
                },
                if is_copied { c.success } else { c.text_muted },
            );
            if let Some(ref cb) = self.on_copy {
                let f = Rc::clone(cb);
                let id = item.id.clone();
                copy_btn = copy_btn.on_press_with(move |s, a| f(s, a, id.clone()));
            }

            let mut del_btn = icon_btn(
                format!("{}:del:{}", self.key, item.id),
                "Revoke key",
                Builtin::Trash,
                c.danger,
            );
            if let Some(ref cb) = self.on_revoke {
                let f = Rc::clone(cb);
                let id = item.id.clone();
                del_btn = del_btn.on_press_with(move |s, a| f(s, a, id.clone()));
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
                                    .child(
                                        row()
                                            .h(16.0)
                                            .pad_xy(5.0, 0.0)
                                            .center()
                                            .radius(t.radii.pill)
                                            .fill(c.sunken)
                                            .border(1.0, c.line)
                                            .child(
                                                text(item.scope)
                                                    .font_size(11.0)
                                                    .color(c.text_muted),
                                            ),
                                    ),
                            )
                            .child(
                                text(shown)
                                    .family(Family::Mono)
                                    .font_size(11.0)
                                    .color(c.text_muted),
                            ),
                    )
                    .child(
                        text(item.last_used)
                            .w(52.0)
                            .shrink(0.0)
                            .text_align(TextAlign::End)
                            .font_size(11.0)
                            .color(c.text_faint),
                    )
                    .child(
                        row()
                            .align(Align::Center)
                            .gap(2.0)
                            .child(pressable(t, rev_btn, false).focus_ring(Color::TRANSPARENT))
                            .child(pressable(t, copy_btn, false).focus_ring(Color::TRANSPARENT))
                            .child(pressable(t, del_btn, false).focus_ring(Color::TRANSPARENT)),
                    ),
            );
        }

        col()
            .key(self.key)
            .role(Role::Region)
            .label("API keys")
            .w_full()
            .fill(c.raised)
            .border(1.0, c.line)
            .radius(t.radii.medium)
            .clip()
            .child(header)
            .child(el().w_full().h(1.0).fill(c.line))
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

/// Billing & AI token quota consumption meter (Vercel / Anthropic / Linear style) with
/// threshold-aware progress bars, reset countdown footer, and upgrade CTA.
pub struct UsageMeter<S> {
    key: Key,
    plan: String,
    resets_in: String,
    quotas: Vec<UsageQuota>,
    on_upgrade: Option<Action<S>>,
}

impl<S: 'static> UsageMeter<S> {
    /// Creates a usage meter for `plan`, `resets_in` label, and `quotas`.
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
            let bar_col = tone_color(t, tone);
            let pct = (ratio * 100.0).round() as u32;
            let fmt_num = |v: f64| {
                if (v - v.round()).abs() < 1e-2 {
                    format!("{v:.0}")
                } else {
                    format!("{v:.1}")
                }
            };
            let usage_lbl = format!("{} / {} {}", fmt_num(q.used), fmt_num(q.limit), q.unit);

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
                                    .font_size(11.0)
                                    .color(c.text_muted),
                            )
                            .child(
                                text(format!("{pct}%"))
                                    .w(34.0)
                                    .shrink(0.0)
                                    .text_align(TextAlign::End)
                                    .family(Family::Mono)
                                    .font_size(11.0)
                                    .weight(t.text.weight.semibold)
                                    .color(if tone == Tone::Accent {
                                        c.text_strong
                                    } else {
                                        tone_ink(t, tone)
                                    }),
                            ),
                    )
                    .child(
                        row()
                            .w_full()
                            .h(6.0)
                            .radius(3.0)
                            .fill(c.sunken)
                            .clip()
                            .child(
                                el().w(0.0)
                                    .grow(ratio.max(0.001))
                                    .h_full()
                                    .radius(3.0)
                                    .fill(bar_col)
                                    .animate(gentle(t)),
                            )
                            .child(el().w(0.0).grow((1.0 - ratio).max(0.0001))),
                    ),
            );
        }

        let mut footer = row().w_full().align(Align::Center).gap(8.0).child(
            text(format!("{} · {}", self.plan, self.resets_in))
                .font_size(11.0)
                .color(c.text_muted)
                .grow(1.0),
        );
        if let Some(cb) = self.on_upgrade {
            let btn = row()
                .key(format!("{}:upgrade", self.key))
                .role(Role::Button)
                .label("Upgrade plan")
                .h(26.0)
                .pad_xy(10.0, 0.0)
                .center()
                .radius(t.radii.small)
                .fill(c.accent)
                .hover_fill(hover_surface(t, c.accent))
                .pressed_fill(held_surface(t, c.accent))
                .animate(quick(t))
                .on_press_with(move |s, a| cb(s, a))
                .child(
                    text("Upgrade")
                        .font_size(11.0)
                        .weight(t.text.weight.semibold)
                        .color(c.on_accent),
                );
            footer = footer.child(pressable(t, btn, false).focus_ring(Color::TRANSPARENT));
        }

        col()
            .key(self.key)
            .role(Role::Region)
            .label("Usage meter")
            .w_full()
            .pad(12.0)
            .gap(12.0)
            .fill(c.raised)
            .border(1.0, c.line)
            .radius(t.radii.medium)
            .child(rows)
            .child(el().w_full().h(1.0).fill(c.line))
            .child(footer)
    }
}

// ---------------------------------------------------------------------------
// 4. ModelSelector (AI Model Picker — Cursor / Claude / ChatGPT Desktop)
// ---------------------------------------------------------------------------

/// Metadata describing one AI model in a [`ModelSelector`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AiModelSpec {
    /// Model slug id (e.g. `"gemini-2.5-pro"`).
    pub id: String,
    /// Display name.
    pub name: String,
    /// Provider or family (e.g. `"Google"`, `"Anthropic"`).
    pub provider: String,
    /// Context / latency summary (e.g. `"1M ctx · fast"`).
    pub spec: String,
    /// Capability pills (e.g. `["Reasoning", "Vision"]`).
    pub tags: Vec<String>,
    /// Semantic accent tone.
    pub tone: Tone,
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
        }
    }
}

/// Interactive AI model selector card (Cursor / Claude / ChatGPT Desktop style) with
/// provider indicator, context-window spec column, capability chips, and active selection.
pub struct ModelSelector<S> {
    key: Key,
    models: Vec<AiModelSpec>,
    selected: String,
    on_select: Option<Handler<S, String>>,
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
        }
    }

    /// Called when the user selects a model.
    pub fn on_select(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Builds the model selector element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;

        let mut list = col().w_full().pad(4.0).gap(3.0);
        for m in self.models {
            let active = m.id == self.selected;
            let mut tags_row = wrap_row().gap(4.0);
            for tg in m.tags {
                tags_row = tags_row.child(
                    row()
                        .h(16.0)
                        .pad_xy(5.0, 0.0)
                        .center()
                        .radius(t.radii.pill)
                        .fill(if active {
                            tone_tint(t, m.tone)
                        } else {
                            c.sunken
                        })
                        .child(text(tg).font_size(11.0).color(if active {
                            tone_ink(t, m.tone)
                        } else {
                            c.text_muted
                        })),
                );
            }

            let mut item = row()
                .key(format!("{}:m:{}", self.key, m.id))
                .role(Role::Option)
                .label(m.name.clone())
                .selected(active)
                .w_full()
                .pad_xy(8.0, 7.0)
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
                    row()
                        .size(24.0, 24.0)
                        .shrink(0.0)
                        .center()
                        .radius(t.radii.small)
                        .fill(tone_tint(t, m.tone))
                        .child(
                            icon(Builtin::Brain)
                                .size(13.0)
                                .color(tone_ink(t, m.tone))
                                .into(),
                        ),
                )
                .child(
                    col()
                        .grow(1.0)
                        .gap(3.0)
                        .child(
                            row()
                                .align(Align::Center)
                                .gap(6.0)
                                .child(
                                    text(m.name)
                                        .font_size(t.text.xs.size)
                                        .weight(t.text.weight.semibold)
                                        .color(c.text_strong),
                                )
                                .child(text(m.provider).font_size(11.0).color(c.text_faint)),
                        )
                        .child(tags_row),
                )
                .child(
                    text(m.spec)
                        .w(106.0)
                        .shrink(0.0)
                        .text_align(TextAlign::End)
                        .family(Family::Mono)
                        .font_size(11.0)
                        .color(c.text_muted),
                )
                .child(
                    row()
                        .size(16.0, 16.0)
                        .shrink(0.0)
                        .center()
                        .child(if active {
                            icon(Builtin::Check).size(13.0).color(c.accent).into()
                        } else {
                            el()
                        }),
                );
            if let Some(ref cb) = self.on_select {
                let f = Rc::clone(cb);
                let id = m.id;
                item = item.on_press_with(move |s, a| f(s, a, id.clone()));
            }
            list = list.child(pressable(t, item, false).focus_ring(Color::TRANSPARENT));
        }

        col()
            .key(self.key)
            .role(Role::ListBox)
            .label("AI model selector")
            .w_full()
            .fill(c.raised)
            .border(1.0, c.line)
            .radius(t.radii.medium)
            .child(list)
    }
}

// ---------------------------------------------------------------------------
// 5. ActivityBar (VS Code / Cursor / Zed Slim Vertical Icon Strip)
// ---------------------------------------------------------------------------

/// One icon destination inside an [`ActivityBar`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActivityBarItem {
    /// Destination id.
    pub id: String,
    /// Accessible tooltip label.
    pub label: String,
    /// Solar Linear icon glyph.
    pub glyph: Builtin,
    /// Optional counter badge (e.g. unread git changes or problems).
    pub badge: Option<u32>,
}

impl ActivityBarItem {
    /// Creates an activity bar icon item.
    pub fn new(id: impl Into<String>, label: impl Into<String>, glyph: Builtin) -> ActivityBarItem {
        ActivityBarItem {
            id: id.into(),
            label: label.into(),
            glyph,
            badge: None,
        }
    }

    /// Attaches a numeric counter badge.
    pub fn badge(mut self, count: u32) -> Self {
        self.badge = Some(count);
        self
    }
}

/// VS Code / Cursor / Zed slim vertical activity strip (`44 px`) with an active left accent bar,
/// notification badges, and optional bottom utility icons.
pub struct ActivityBar<S> {
    key: Key,
    top_items: Vec<ActivityBarItem>,
    bottom_items: Vec<ActivityBarItem>,
    active: String,
    on_select: Option<Handler<S, String>>,
}

impl<S: 'static> ActivityBar<S> {
    /// Creates an activity bar with primary `top_items` and `active` item id.
    pub fn new(
        key: impl Into<Key>,
        top_items: impl IntoIterator<Item = ActivityBarItem>,
        active: impl Into<String>,
    ) -> ActivityBar<S> {
        ActivityBar {
            key: key.into(),
            top_items: top_items.into_iter().collect(),
            bottom_items: Vec::new(),
            active: active.into(),
            on_select: None,
        }
    }

    /// Sets bottom-pinned utility items (e.g. account, settings).
    pub fn bottom_items(mut self, items: impl IntoIterator<Item = ActivityBarItem>) -> Self {
        self.bottom_items = items.into_iter().collect();
        self
    }

    /// Called when any activity bar icon is clicked.
    pub fn on_select(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Builds the activity bar element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;

        let build_item = |it: ActivityBarItem| {
            let active = it.id == self.active;
            let mut btn = row()
                .key(format!("{}:ab:{}", self.key, it.id))
                .role(Role::Tab)
                .label(it.label)
                .selected(active)
                .size(34.0, 34.0)
                .center()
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
                    icon(it.glyph)
                        .size(17.0)
                        .color(if active { c.text_strong } else { c.text_muted })
                        .into(),
                );
            if let Some(cnt) = it.badge.filter(|&n| n > 0) {
                btn = btn.child(
                    row()
                        .absolute()
                        .right(2.0)
                        .top(2.0)
                        .min_w(14.0)
                        .h(14.0)
                        .pad_xy(3.0, 0.0)
                        .center()
                        .radius(7.0)
                        .fill(c.accent)
                        .child(
                            text(format!("{cnt}"))
                                .font_size(11.0)
                                .weight(t.text.weight.bold)
                                .color(c.on_accent),
                        ),
                );
            }
            if let Some(ref cb) = self.on_select {
                let f = Rc::clone(cb);
                let id = it.id;
                btn = btn.on_press_with(move |s, a| f(s, a, id.clone()));
            }

            row()
                .w_full()
                .h(34.0)
                .align(Align::Center)
                .justify(Justify::Center)
                .child(
                    el().absolute()
                        .left(0.0)
                        .top(7.0)
                        .w(2.5)
                        .h(20.0)
                        .radius(2.0)
                        .fill(if active { c.accent } else { Color::TRANSPARENT })
                        .animate(quick(t)),
                )
                .child(pressable(t, btn, false).focus_ring(Color::TRANSPARENT))
        };

        let mut top_col = col().w_full().align(Align::Center).gap(4.0);
        for it in self.top_items {
            top_col = top_col.child(build_item(it));
        }

        let mut bot_col = col().w_full().align(Align::Center).gap(4.0);
        for it in self.bottom_items {
            bot_col = bot_col.child(build_item(it));
        }

        col()
            .key(self.key)
            .role(Role::TabList)
            .label("Activity bar")
            .w(44.0)
            .shrink(0.0)
            .pad_xy(0.0, 6.0)
            .gap(6.0)
            .fill(c.raised)
            .border(1.0, c.line)
            .radius(t.radii.medium)
            .child(top_col)
            .child(el().grow(1.0).min_h(16.0))
            .child(bot_col)
    }
}

// ---------------------------------------------------------------------------
// 6. ChangelogFeed (In-App Release Notes — Linear / Raycast / Warp)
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

/// In-app What's New / release notes feed (Linear / Raycast / Warp style) with version pills,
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
    pub fn build<S>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;

        let mut list = col().w_full().gap(12.0);
        for (idx, entry) in self.entries.into_iter().enumerate() {
            if idx > 0 {
                list = list.child(el().w_full().h(1.0).fill(c.line));
            }
            let mut items = col().w_full().gap(6.0);
            for (kind, desc) in entry.changes {
                items = items.child(
                    row()
                        .w_full()
                        .align(Align::Center)
                        .gap(8.0)
                        .child(
                            row()
                                .w(60.0)
                                .shrink(0.0)
                                .h(18.0)
                                .center()
                                .radius(t.radii.pill)
                                .fill(tone_tint(t, kind.tone()))
                                .child(
                                    text(kind.label())
                                        .font_size(11.0)
                                        .weight(t.text.weight.semibold)
                                        .color(tone_ink(t, kind.tone())),
                                ),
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
                            .child(
                                row()
                                    .h(20.0)
                                    .pad_xy(7.0, 0.0)
                                    .center()
                                    .radius(t.radii.small)
                                    .fill(c.sunken)
                                    .border(1.0, c.line)
                                    .child(
                                        text(entry.version)
                                            .family(Family::Mono)
                                            .font_size(11.0)
                                            .weight(t.text.weight.semibold)
                                            .color(c.text_strong),
                                    ),
                            )
                            .child(
                                text(entry.title)
                                    .font_size(t.text.sm.size)
                                    .weight(t.text.weight.semibold)
                                    .color(c.text_strong)
                                    .grow(1.0),
                            )
                            .child(text(entry.date).font_size(11.0).color(c.text_faint)),
                    )
                    .child(items),
            );
        }

        col()
            .key(self.key)
            .role(Role::Region)
            .label("Changelog")
            .w_full()
            .pad(12.0)
            .fill(c.raised)
            .border(1.0, c.line)
            .radius(t.radii.medium)
            .child(list)
    }
}

// ---------------------------------------------------------------------------
// 7. FloatingToolbar (Notion / Figma Contextual Selection Bar)
// ---------------------------------------------------------------------------

/// One toggleable icon action inside a [`FloatingToolbar`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FloatingToolAction {
    /// Action id.
    pub id: String,
    /// Accessible label.
    pub label: String,
    /// Solar Linear icon glyph.
    pub glyph: Builtin,
    /// Whether this tool is currently toggled active.
    pub active: bool,
}

impl FloatingToolAction {
    /// Creates a floating toolbar action.
    pub fn new(
        id: impl Into<String>,
        label: impl Into<String>,
        glyph: Builtin,
        active: bool,
    ) -> FloatingToolAction {
        FloatingToolAction {
            id: id.into(),
            label: label.into(),
            glyph,
            active,
        }
    }
}

/// Contextual floating selection toolbar (Notion / Figma / Framer style) with uniform 4 px
/// symmetric inset, icon toggles, inline dividers, and an optional trailing primary CTA.
pub struct FloatingToolbar<S> {
    key: Key,
    actions: Vec<FloatingToolAction>,
    primary_label: Option<String>,
    on_action: Option<Handler<S, String>>,
    on_primary: Option<Action<S>>,
}

impl<S: 'static> FloatingToolbar<S> {
    /// Creates a floating toolbar from `actions`.
    pub fn new(
        key: impl Into<Key>,
        actions: impl IntoIterator<Item = FloatingToolAction>,
    ) -> FloatingToolbar<S> {
        FloatingToolbar {
            key: key.into(),
            actions: actions.into_iter().collect(),
            primary_label: None,
            on_action: None,
            on_primary: None,
        }
    }

    /// Adds a trailing primary CTA pill (e.g. `"Ask AI"`).
    pub fn primary(mut self, label: impl Into<String>) -> Self {
        self.primary_label = Some(label.into());
        self
    }

    /// Called when an icon action is pressed.
    pub fn on_action(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_action = Some(Rc::new(f));
        self
    }

    /// Called when the trailing primary CTA is pressed.
    pub fn on_primary(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_primary = Some(Rc::new(f));
        self
    }

    /// Builds the floating toolbar element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;

        // 28px buttons inside 4px symmetric padding -> exact 4-way inset symmetry
        let mut bar = row()
            .key(self.key.clone())
            .role(Role::Toolbar)
            .label("Selection toolbar")
            .pad(4.0)
            .gap(2.0)
            .align(Align::Center)
            .fill(c.raised)
            .border(1.0, c.line_strong)
            .radius(t.radii.medium);

        for act in self.actions {
            let mut btn = row()
                .key(format!("{}:t:{}", self.key, act.id))
                .role(Role::Button)
                .label(act.label)
                .selected(act.active)
                .size(28.0, 28.0)
                .center()
                .radius(t.radii.small)
                .fill(if act.active {
                    selected_fill(t)
                } else {
                    Color::TRANSPARENT
                })
                .hover_fill(if act.active {
                    hover_selected(t)
                } else {
                    hover(t)
                })
                .pressed_fill(held(t))
                .animate(quick(t))
                .child(
                    icon(act.glyph)
                        .size(14.0)
                        .color(if act.active {
                            c.text_strong
                        } else {
                            c.text_body
                        })
                        .into(),
                );
            if let Some(ref cb) = self.on_action {
                let f = Rc::clone(cb);
                let id = act.id;
                btn = btn.on_press_with(move |s, a| f(s, a, id.clone()));
            }
            bar = bar.child(pressable(t, btn, false).focus_ring(Color::TRANSPARENT));
        }

        if let Some(lbl) = self.primary_label {
            let mut cta = row()
                .key(format!("{}:primary", self.key))
                .role(Role::Button)
                .label(lbl.clone())
                .h(28.0)
                .pad_xy(10.0, 0.0)
                .gap(5.0)
                .center()
                .radius(t.radii.small)
                .fill(c.accent)
                .hover_fill(hover_surface(t, c.accent))
                .pressed_fill(held_surface(t, c.accent))
                .animate(quick(t))
                .child(icon(Builtin::Zap).size(12.0).color(c.on_accent).into())
                .child(
                    text(lbl)
                        .font_size(11.5)
                        .weight(t.text.weight.semibold)
                        .color(c.on_accent),
                );
            if let Some(cb) = self.on_primary {
                cta = cta.on_press_with(move |s, a| cb(s, a));
            }
            bar = bar
                .child(el().w(1.0).h(18.0).fill(c.line).margin_xy(4.0, 0.0))
                .child(pressable(t, cta, false).focus_ring(Color::TRANSPARENT));
        }

        bar
    }
}

// ---------------------------------------------------------------------------
// 8. BentoGrid (Asymmetric 21st-Century Feature & KPI Card Grid)
// ---------------------------------------------------------------------------

/// One card cell inside a [`BentoGrid`].
pub struct BentoCell<S> {
    /// Short uppercase / pill eyebrow label.
    pub eyebrow: String,
    /// Card headline.
    pub title: String,
    /// Concise description.
    pub description: String,
    /// Leading Solar icon.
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

    /// Sets a prominent monospace KPI figure.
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

/// Asymmetric Bento feature & metrics grid (Apple / Linear / Magic UI / shadcnblocks style)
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
                let mut card = col()
                    .w(0.0)
                    .grow(cell.span)
                    .pad(14.0)
                    .gap(8.0)
                    .fill(c.raised)
                    .hover_border(c.line_strong)
                    .border(1.0, c.line)
                    .radius(t.radii.large)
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
                                    .font_size(11.0)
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
                            .family(Family::Mono)
                            .font_size(22.0)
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
    fn usage_ratio_maps_thresholds_to_semantic_tones() {
        assert_eq!(usage_ratio_and_tone(50.0, 100.0), (0.5, Tone::Accent));
        assert_eq!(usage_ratio_and_tone(82.0, 100.0), (0.82, Tone::Warning));
        assert_eq!(usage_ratio_and_tone(96.0, 100.0), (0.96, Tone::Danger));
    }
}
