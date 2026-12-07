//! World-class SaaS, social, and navigation app patterns:
//! [`NotificationCenter`], [`ReactionBar`], [`CommentThread`], [`PricingTable`],
//! [`NavigationRail`], [`SpeedDial`], [`AnchorToc`], and [`Countdown`].

use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Color, Cx, El, Family, Justify, Key, Role, TextAlign, col, el, icon, row,
    text, text_field, wrap_row,
};

use crate::choice::Tone;
use crate::look::{
    Action, Handler, collapse_exit, held, held_surface, hover, hover_selected, hover_surface,
    input_font_size, pressable, quick, reveal_slip, selected_fill, slip_spring, solid_danger_fill,
    tone_color, tone_ink, tone_tint,
};
use crate::persona::derive_initials;

// ---------------------------------------------------------------------------
// 1. NotificationCenter (Filterable All/Unread inbox + Mark all read)
// ---------------------------------------------------------------------------

/// Filter tab for [`NotificationCenter`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NotifFilter {
    /// Show every notification.
    #[default]
    All,
    /// Show only unread notifications.
    Unread,
}

/// One inbox notification entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotificationItem {
    /// Unique identifier.
    pub id: String,
    /// Headline text.
    pub title: String,
    /// Secondary detail line.
    pub body: String,
    /// Relative timestamp (e.g. `"2m ago"`).
    pub time: String,
    /// Semantic tone for the leading icon badge.
    pub tone: Tone,
    /// Whether the item is still unread.
    pub unread: bool,
}

impl NotificationItem {
    /// Creates an unread notification entry.
    pub fn new(
        id: impl Into<String>,
        title: impl Into<String>,
        body: impl Into<String>,
        time: impl Into<String>,
        tone: Tone,
    ) -> NotificationItem {
        NotificationItem {
            id: id.into(),
            title: title.into(),
            body: body.into(),
            time: time.into(),
            tone,
            unread: true,
        }
    }

    /// Sets the unread state.
    pub fn unread(mut self, on: bool) -> Self {
        self.unread = on;
        self
    }
}

/// Filterable inbox panel with `All` / `Unread` tabs,
/// unread indicators, `Mark all read`, and single-click read toggle.
pub struct NotificationCenter<S> {
    key: Key,
    items: Vec<NotificationItem>,
    filter: NotifFilter,
    on_filter: Option<Handler<S, NotifFilter>>,
    on_mark_read: Option<Handler<S, String>>,
    on_mark_all: Option<Action<S>>,
}

impl<S: 'static> NotificationCenter<S> {
    /// Creates a notification center displaying `items` under `filter`.
    pub fn new(
        key: impl Into<Key>,
        items: impl IntoIterator<Item = NotificationItem>,
        filter: NotifFilter,
    ) -> NotificationCenter<S> {
        NotificationCenter {
            key: key.into(),
            items: items.into_iter().collect(),
            filter,
            on_filter: None,
            on_mark_read: None,
            on_mark_all: None,
        }
    }

    /// Called when switching between `All` and `Unread`.
    pub fn on_filter(mut self, f: impl Fn(&mut S, &mut Act, NotifFilter) + 'static) -> Self {
        self.on_filter = Some(Rc::new(f));
        self
    }

    /// Called with an item's `id` when clicked to mark read.
    pub fn on_mark_read(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_mark_read = Some(Rc::new(f));
        self
    }

    /// Called when pressing `Mark all read`.
    pub fn on_mark_all(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_mark_all = Some(Rc::new(f));
        self
    }

    /// Builds the notification center element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let unread_count = self.items.iter().filter(|i| i.unread).count();

        let tab_btn = |lbl: String, target: NotifFilter| {
            let active = self.filter == target;
            let mut b = row()
                .key(format!("{}:tab:{target:?}", self.key))
                .role(Role::Tab)
                .label(lbl.clone())
                .selected(active)
                .h(24.0)
                .pad_xy(8.0, 0.0)
                .center()
                .radius(t.radii.small)
                .fill(if active {
                    selected_fill(t)
                } else {
                    Color::TRANSPARENT
                })
                .hover_fill(if active { hover_selected(t) } else { hover(t) })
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
            if let Some(ref cb) = self.on_filter {
                let f = Rc::clone(cb);
                b = b.on_press_with(move |s, a| f(s, a, target));
            }
            pressable(t, b, false).focus_ring(Color::TRANSPARENT)
        };

        let mut mark_all = row()
            .key(format!("{}:mark-all", self.key))
            .role(Role::Button)
            .pressed_scale(crate::look::PRESS_SCALE)
            .label("Mark all read")
            .h(24.0)
            .pad_xy(8.0, 0.0)
            .center()
            .radius(t.radii.small)
            .fill(Color::TRANSPARENT)
            .hover_fill(hover(t))
            .pressed_fill(held(t))
            .animate(quick(t))
            .child(
                text("Mark all read")
                    .font_size(11.0)
                    .color(if unread_count > 0 {
                        c.accent
                    } else {
                        c.text_muted
                    }),
            );
        if let Some(cb) = self.on_mark_all {
            mark_all = mark_all.on_press_with(move |s, a| cb(s, a));
        }

        let header = row()
            .w_full()
            .h(36.0)
            .pad_xy(6.0, 0.0)
            .gap(4.0)
            .align(Align::Center)
            .fill(c.sunken)
            .child(tab_btn("All".into(), NotifFilter::All))
            .child(tab_btn(
                format!("Unread ({unread_count})"),
                NotifFilter::Unread,
            ))
            .child(el().grow(1.0))
            .child(pressable(t, mark_all, unread_count == 0).focus_ring(Color::TRANSPARENT));

        let shown: Vec<NotificationItem> = self
            .items
            .into_iter()
            .filter(|i| self.filter == NotifFilter::All || i.unread)
            .collect();

        let mut list = col().w_full();
        if shown.is_empty() {
            list = list.child(
                row().w_full().h(76.0).center().child(
                    text("All caught up.")
                        .font_size(t.text.xs.size)
                        .color(c.text_muted),
                ),
            );
        } else {
            for (idx, it) in shown.into_iter().enumerate() {
                if idx > 0 {
                    list = list.child(el().w_full().h(1.0).fill(c.line));
                }
                let tone_col = tone_color(t, it.tone);
                let mut item_row = row()
                    .key(format!("{}:n:{}", self.key, it.id))
                    .role(Role::ListItem)
                    .label(it.title.clone())
                    .w_full()
                    .pad_xy(12.0, 9.0)
                    .gap(10.0)
                    .align(Align::Start)
                    .fill(Color::TRANSPARENT)
                    .hover_fill(hover(t))
                    .pressed_fill(held(t))
                    .animate(quick(t))
                    .child(
                        el().size(7.0, 7.0)
                            .margin_xy(0.0, 5.0)
                            .shrink(0.0)
                            .radius(3.5)
                            .fill(if it.unread {
                                tone_col
                            } else {
                                Color::TRANSPARENT
                            }),
                    )
                    .child(
                        col()
                            .grow(1.0)
                            .gap(2.0)
                            .child(
                                text(it.title)
                                    .font_size(t.text.xs.size)
                                    .weight(if it.unread {
                                        t.text.weight.semibold
                                    } else {
                                        t.text.weight.medium
                                    })
                                    .color(c.text_strong),
                            )
                            .child(text(it.body).font_size(11.0).color(c.text_muted)),
                    )
                    .child(
                        text(it.time)
                            .w(44.0)
                            .shrink(0.0)
                            .text_align(TextAlign::End)
                            .font_size(11.0)
                            .color(c.text_muted),
                    );
                if let Some(ref cb) = self.on_mark_read {
                    let f = Rc::clone(cb);
                    let id = it.id;
                    item_row = item_row.on_press_with(move |s, a| f(s, a, id.clone()));
                }
                list = list.child(pressable(t, item_row, false).focus_ring(Color::TRANSPARENT));
            }
        }

        col()
            .key(self.key)
            .role(Role::Region)
            .label("Notifications")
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
// 2. ReactionBar (Interactive reaction chips)
// ---------------------------------------------------------------------------

/// One reaction chip in a [`ReactionBar`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReactionItem {
    /// Unique slug (e.g. `"rocket"`, `"zap"`).
    pub id: String,
    /// Short label / symbol.
    pub label: String,
    /// Leading vector icon.
    pub icon: Builtin,
    /// Reaction count.
    pub count: u32,
    /// Whether the current user has toggled this reaction on.
    pub reacted: bool,
}

impl ReactionItem {
    /// Creates a reaction item.
    pub fn new(
        id: impl Into<String>,
        label: impl Into<String>,
        icon: Builtin,
        count: u32,
        reacted: bool,
    ) -> ReactionItem {
        ReactionItem {
            id: id.into(),
            label: label.into(),
            icon,
            count,
            reacted,
        }
    }
}

/// Interactive reaction chip bar with live toggle counts.
pub struct ReactionBar<S> {
    key: Key,
    items: Vec<ReactionItem>,
    on_toggle: Option<Handler<S, String>>,
}

impl<S: 'static> ReactionBar<S> {
    /// Creates a reaction bar from `items`.
    pub fn new(
        key: impl Into<Key>,
        items: impl IntoIterator<Item = ReactionItem>,
    ) -> ReactionBar<S> {
        ReactionBar {
            key: key.into(),
            items: items.into_iter().collect(),
            on_toggle: None,
        }
    }

    /// Called with the toggled reaction's `id`.
    pub fn on_toggle(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_toggle = Some(Rc::new(f));
        self
    }

    /// Builds the reaction bar element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let mut bar = wrap_row().key(self.key).gap(6.0).align(Align::Center);
        for item in self.items {
            let on = item.reacted;
            let base = if on {
                tone_tint(t, Tone::Accent)
            } else {
                c.sunken
            };
            let mut chip = row()
                .key(format!("rx:{}", item.id))
                .role(Role::Button)
                .label(format!("{} ({})", item.label, item.count))
                .checked(on)
                .h(24.0)
                .pad_xy(8.0, 0.0)
                .gap(5.0)
                .align(Align::Center)
                .radius(t.radii.pill)
                .fill(base)
                .hover_fill(hover_surface(t, base))
                .pressed_fill(held_surface(t, base))
                .pressed_scale(crate::look::PRESS_SCALE_COMPACT)
                .border(
                    1.0,
                    if on {
                        c.accent.with_alpha(0.55)
                    } else {
                        c.line
                    },
                )
                .animate(quick(t))
                .child(
                    icon(item.icon)
                        .size(12.0)
                        .color(if on { c.accent } else { c.text_muted })
                        .el(),
                )
                .child(
                    text(item.count.to_string())
                        .family(Family::Mono)
                        .font_size(11.0)
                        .weight(t.text.weight.medium)
                        .color(if on { c.accent } else { c.text_body }),
                );
            if let Some(ref cb) = self.on_toggle {
                let f = Rc::clone(cb);
                let id = item.id;
                chip = chip.on_press_with(move |s, a| f(s, a, id.clone()));
            }
            bar = bar.child(pressable(t, chip, false).focus_ring(Color::TRANSPARENT));
        }
        bar
    }
}

// ---------------------------------------------------------------------------
// 3. CommentThread (Nested collaboration thread + ReactionBar + inline reply)
// ---------------------------------------------------------------------------

/// One message in a [`CommentThread`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommentEntry {
    /// Author name (initials derived automatically).
    pub author: String,
    /// Relative timestamp.
    pub time: String,
    /// Message copy.
    pub body: String,
    /// Avatar tone.
    pub tone: Tone,
}

impl CommentEntry {
    /// Creates a comment entry.
    pub fn new(
        author: impl Into<String>,
        time: impl Into<String>,
        body: impl Into<String>,
        tone: Tone,
    ) -> CommentEntry {
        CommentEntry {
            author: author.into(),
            time: time.into(),
            body: body.into(),
            tone,
        }
    }
}

/// Collaborative comment thread with initials avatars,
/// resolved status badge, optional [`ReactionBar`], and inline reply composer.
pub struct CommentThread<S> {
    key: Key,
    entries: Vec<CommentEntry>,
    reactions: Vec<ReactionItem>,
    resolved: bool,
    draft: String,
    on_toggle_resolved: Option<Action<S>>,
    on_toggle_reaction: Option<Handler<S, String>>,
    on_draft: Option<Handler<S, String>>,
    on_submit: Option<Action<S>>,
}

impl<S: 'static> CommentThread<S> {
    /// Creates a comment thread displaying `entries`.
    pub fn new(
        key: impl Into<Key>,
        entries: impl IntoIterator<Item = CommentEntry>,
    ) -> CommentThread<S> {
        CommentThread {
            key: key.into(),
            entries: entries.into_iter().collect(),
            reactions: Vec::new(),
            resolved: false,
            draft: String::new(),
            on_toggle_resolved: None,
            on_toggle_reaction: None,
            on_draft: None,
            on_submit: None,
        }
    }

    /// Attaches reaction chips beneath the thread.
    pub fn reactions(mut self, items: impl IntoIterator<Item = ReactionItem>) -> Self {
        self.reactions = items.into_iter().collect();
        self
    }

    /// Marks the thread resolved when `true`.
    pub fn resolved(mut self, on: bool) -> Self {
        self.resolved = on;
        self
    }

    /// Sets the inline reply draft text.
    pub fn draft(mut self, words: impl Into<String>) -> Self {
        self.draft = words.into();
        self
    }

    /// Called when toggling the Resolve button.
    pub fn on_toggle_resolved(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_toggle_resolved = Some(Rc::new(f));
        self
    }

    /// Called when toggling a reaction chip.
    pub fn on_toggle_reaction(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_toggle_reaction = Some(Rc::new(f));
        self
    }

    /// Called when editing the reply input.
    pub fn on_draft(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_draft = Some(Rc::new(f));
        self
    }

    /// Called when submitting a reply.
    pub fn on_submit(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_submit = Some(Rc::new(f));
        self
    }

    /// Builds the comment thread element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;

        let mut resolve_btn = row()
            .key(format!("{}:resolve", self.key))
            .role(Role::Button)
            .pressed_scale(crate::look::PRESS_SCALE)
            .label(if self.resolved { "Reopen" } else { "Resolve" })
            .h(24.0)
            .pad_xy(8.0, 0.0)
            .gap(4.0)
            .align(Align::Center)
            .radius(t.radii.small)
            .fill(if self.resolved {
                tone_tint(t, Tone::Success)
            } else {
                c.sunken
            })
            .hover_fill(hover_surface(
                t,
                if self.resolved {
                    tone_tint(t, Tone::Success)
                } else {
                    c.sunken
                },
            ))
            .border(
                1.0,
                if self.resolved {
                    c.success.with_alpha(0.5)
                } else {
                    c.line
                },
            )
            .animate(quick(t))
            .child(
                icon(Builtin::CircleCheck)
                    .size(12.0)
                    .color(if self.resolved {
                        c.success
                    } else {
                        c.text_muted
                    })
                    .el(),
            )
            .child(
                text(if self.resolved { "Resolved" } else { "Resolve" })
                    .font_size(11.0)
                    .weight(t.text.weight.medium)
                    .color(if self.resolved {
                        tone_ink(t, Tone::Success)
                    } else {
                        c.text_body
                    }),
            );
        if let Some(cb) = self.on_toggle_resolved {
            resolve_btn = resolve_btn.on_press_with(move |s, a| cb(s, a));
        }

        let header = row()
            .w_full()
            .h(36.0)
            .pad_edges(weft::Edges {
                top: 0.0,
                right: 6.0,
                bottom: 0.0,
                left: 12.0,
            })
            .align(Align::Center)
            .fill(c.sunken)
            .child(
                text(format!("{} comments", self.entries.len()))
                    .font_size(t.text.xs.size)
                    .weight(t.text.weight.semibold)
                    .color(c.text_strong)
                    .grow(1.0),
            )
            .child(pressable(t, resolve_btn, false).focus_ring(Color::TRANSPARENT));

        let mut thread = col().w_full().pad(12.0).gap(10.0);
        for e in self.entries {
            let initials = derive_initials(&e.author);
            let avatar = el()
                .size(26.0, 26.0)
                .shrink(0.0)
                .radius(13.0)
                .fill(tone_tint(t, e.tone))
                .border(1.0, tone_color(t, e.tone).with_alpha(0.35))
                .center()
                .child(
                    text(initials)
                        .font_size(11.0)
                        .weight(t.text.weight.semibold)
                        .color(tone_ink(t, e.tone)),
                );
            thread = thread.child(
                row()
                    .w_full()
                    .align(Align::Start)
                    .gap(8.0)
                    .child(avatar)
                    .child(
                        col()
                            .grow(1.0)
                            .gap(2.0)
                            .child(
                                row()
                                    .align(Align::Center)
                                    .gap(6.0)
                                    .child(
                                        text(e.author)
                                            .font_size(t.text.xs.size)
                                            .weight(t.text.weight.semibold)
                                            .color(c.text_strong),
                                    )
                                    .child(text(e.time).font_size(11.0).color(c.text_muted)),
                            )
                            .child(text(e.body).font_size(t.text.xs.size).color(c.text_body)),
                    ),
            );
        }

        if !self.reactions.is_empty() {
            let mut rx = ReactionBar::new(format!("{}:rx", self.key), self.reactions);
            if let Some(cb) = self.on_toggle_reaction {
                rx = rx.on_toggle(move |s, a, id| cb(s, a, id));
            }
            thread = thread.child(rx.build(cx));
        }

        let reply_key = format!("{}:reply", self.key);
        let can_send = !self.draft.trim().is_empty();
        let mut reply_field = text_field(reply_key)
            .label("Reply to thread")
            .value(&self.draft)
            .placeholder("Write a reply…")
            .grow(1.0)
            .h_full()
            .align(Align::Center)
            .font_size(input_font_size(t))
            .color(c.text_strong)
            .focus_ring(Color::TRANSPARENT);
        if let Some(cb) = self.on_draft {
            reply_field = reply_field.on_change(move |s, a, v: &str| cb(s, a, v.to_string()));
        }
        if let Some(ref cb) = self.on_submit {
            let f = Rc::clone(cb);
            reply_field = reply_field.on_submit(move |s, a| f(s, a));
        }

        let mut send_btn = row()
            .key(format!("{}:send", self.key))
            .role(Role::Button)
            .pressed_scale(crate::look::PRESS_SCALE)
            .label("Send reply")
            .size(24.0, 24.0)
            .shrink(0.0)
            .center()
            .radius(t.radii.small)
            .fill(if can_send { c.accent } else { c.raised })
            .border(1.0, if can_send { c.accent } else { c.line })
            .hover_fill(if can_send {
                c.accent_hover
            } else {
                hover_surface(t, c.raised)
            })
            .animate(quick(t))
            .child(
                icon(Builtin::Send)
                    .size(12.0)
                    .color(if can_send { c.on_accent } else { c.text_body })
                    .el(),
            );
        if can_send && let Some(cb) = self.on_submit {
            send_btn = send_btn.on_press_with(move |s, a| cb(s, a));
        }

        // 24px send button inside 36px bordered box (inner 34px) -> 5px symmetric inset
        let composer = row()
            .w_full()
            .h(36.0)
            .pad_edges(weft::Edges {
                top: 0.0,
                right: 5.0,
                bottom: 0.0,
                left: 10.0,
            })
            .gap(6.0)
            .align(Align::Center)
            .fill(c.sunken)
            .border(1.0, c.line)
            .radius(t.radii.small)
            .child(reply_field)
            .child(pressable(t, send_btn, !can_send).focus_ring(Color::TRANSPARENT));

        col()
            .key(self.key)
            .role(Role::Group)
            .label("Comment thread")
            .w_full()
            .fill(c.raised)
            .border(1.0, c.line)
            .radius(t.radii.medium)
            .clip()
            .child(header)
            .child(el().w_full().h(1.0).fill(c.line))
            .child(thread.child(composer))
    }
}

// ---------------------------------------------------------------------------
// 4. PricingTable (Monthly / Annual toggle + multi-tier comparison cards)
// ---------------------------------------------------------------------------

/// Billing cadence for [`PricingTable`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BillingCycle {
    /// Billed monthly.
    #[default]
    Monthly,
    /// Billed annually with discount.
    Annual,
}

/// One tier card inside a [`PricingTable`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PricingTier {
    /// Tier id (e.g. `"starter"`, `"pro"`, `"scale"`).
    pub id: String,
    /// Tier heading.
    pub name: String,
    /// Monthly price in whole dollars.
    pub monthly_price: u32,
    /// Discounted monthly-equivalent price when billed annually.
    pub annual_price: u32,
    /// Highlight badge (e.g. `"Popular"`).
    pub badge: Option<String>,
    /// Bullet checklist of included features.
    pub features: Vec<String>,
}

impl PricingTier {
    /// Creates a pricing tier.
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        monthly_price: u32,
        annual_price: u32,
        features: impl IntoIterator<Item = impl Into<String>>,
    ) -> PricingTier {
        PricingTier {
            id: id.into(),
            name: name.into(),
            monthly_price,
            annual_price,
            badge: None,
            features: features.into_iter().map(Into::into).collect(),
        }
    }

    /// Marks this tier with a highlight badge.
    pub fn badge(mut self, words: impl Into<String>) -> Self {
        self.badge = Some(words.into());
        self
    }
}

/// SaaS pricing comparison table with Monthly / Annual
/// toggle, savings badge, highlighted popular tier, and active plan selection.
pub struct PricingTable<S> {
    key: Key,
    tiers: Vec<PricingTier>,
    cycle: BillingCycle,
    selected: String,
    on_cycle: Option<Handler<S, BillingCycle>>,
    on_select: Option<Handler<S, String>>,
}

impl<S: 'static> PricingTable<S> {
    /// Creates a pricing table displaying `tiers` under `cycle` with `selected` tier id.
    pub fn new(
        key: impl Into<Key>,
        tiers: impl IntoIterator<Item = PricingTier>,
        cycle: BillingCycle,
        selected: impl Into<String>,
    ) -> PricingTable<S> {
        PricingTable {
            key: key.into(),
            tiers: tiers.into_iter().collect(),
            cycle,
            selected: selected.into(),
            on_cycle: None,
            on_select: None,
        }
    }

    /// Called when toggling Monthly / Annual billing.
    pub fn on_cycle(mut self, f: impl Fn(&mut S, &mut Act, BillingCycle) + 'static) -> Self {
        self.on_cycle = Some(Rc::new(f));
        self
    }

    /// Called with the chosen tier `id`.
    pub fn on_select(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Builds the pricing table element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;

        let cycle_btn = |lbl: &str, cyc: BillingCycle| {
            let active = self.cycle == cyc;
            let mut b = row()
                .key(format!("{}:cyc:{cyc:?}", self.key))
                .role(Role::Tab)
                .label(lbl)
                .selected(active)
                .h(26.0)
                .pad_xy(10.0, 0.0)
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
            if let Some(ref cb) = self.on_cycle {
                let f = Rc::clone(cb);
                b = b.on_press_with(move |s, a| f(s, a, cyc));
            }
            pressable(t, b, false).focus_ring(Color::TRANSPARENT)
        };

        let toggle = row()
            .align(Align::Center)
            .gap(8.0)
            .child(
                row()
                    .pad(3.0)
                    .gap(2.0)
                    .fill(c.sunken)
                    .border(1.0, c.line)
                    .radius(t.radii.medium)
                    .child(cycle_btn("Monthly", BillingCycle::Monthly))
                    .child(cycle_btn("Annual", BillingCycle::Annual)),
            )
            .child(
                row()
                    .h(20.0)
                    .pad_xy(7.0, 0.0)
                    .center()
                    .radius(t.radii.pill)
                    .fill(tone_tint(t, Tone::Success))
                    .child(
                        text("Save 20%")
                            .font_size(11.0)
                            .weight(t.text.weight.semibold)
                            .color(tone_ink(t, Tone::Success)),
                    ),
            );

        let mut cards = row().w_full().gap(10.0).align(Align::Stretch);
        for tier in self.tiers {
            let is_sel = tier.id == self.selected;
            let price = match self.cycle {
                BillingCycle::Monthly => tier.monthly_price,
                BillingCycle::Annual => tier.annual_price,
            };
            let mut head = row().w_full().align(Align::Center).child(
                text(tier.name.clone())
                    .font_size(t.text.sm.size)
                    .weight(t.text.weight.semibold)
                    .color(c.text_strong)
                    .grow(1.0),
            );
            if let Some(badge) = tier.badge {
                head = head.child(
                    row()
                        .h(18.0)
                        .pad_xy(6.0, 0.0)
                        .center()
                        .radius(t.radii.pill)
                        .fill(tone_tint(t, Tone::Accent))
                        .child(
                            text(badge)
                                .font_size(11.0)
                                .weight(t.text.weight.semibold)
                                .color(c.accent),
                        ),
                );
            }

            let mut feats = col().w_full().gap(5.0).grow(1.0);
            for feat in tier.features {
                feats = feats.child(
                    row()
                        .align(Align::Center)
                        .gap(6.0)
                        .child(icon(Builtin::Check).size(12.0).color(c.success).el())
                        .child(text(feat).font_size(11.5).color(c.text_body)),
                );
            }

            let mut cta = row()
                .key(format!("{}:pick:{}", self.key, tier.id))
                .role(Role::Button)
                .pressed_scale(crate::look::PRESS_SCALE)
                .label(format!("Choose {}", tier.name))
                .w_full()
                .h(30.0)
                .center()
                .radius(t.radii.small)
                .fill(if is_sel { c.accent } else { c.sunken })
                .hover_fill(if is_sel {
                    c.accent_hover
                } else {
                    hover_surface(t, c.sunken)
                })
                .pressed_fill(if is_sel {
                    held_surface(t, c.accent)
                } else {
                    held_surface(t, c.sunken)
                })
                .border(1.0, if is_sel { c.accent } else { c.line })
                .animate(quick(t))
                .child(
                    text(if is_sel { "Current plan" } else { "Select" })
                        .font_size(t.text.xs.size)
                        .weight(t.text.weight.semibold)
                        .color(if is_sel { c.on_accent } else { c.text_strong }),
                );
            if let Some(ref cb) = self.on_select {
                let f = Rc::clone(cb);
                let id = tier.id;
                cta = cta.on_press_with(move |s, a| f(s, a, id.clone()));
            }

            cards = cards.child(
                col()
                    .w(0.0)
                    .grow(1.0)
                    .pad(12.0)
                    .gap(10.0)
                    .fill(c.raised)
                    .border(
                        if is_sel { 1.5 } else { 1.0 },
                        if is_sel { c.accent } else { c.line },
                    )
                    .radius(t.radii.medium)
                    .child(head)
                    .child(
                        row()
                            .align(Align::End)
                            .gap(4.0)
                            .child(
                                text(format!("${price}"))
                                    .family(Family::Mono)
                                    .font_size(20.0)
                                    .weight(t.text.weight.bold)
                                    .color(c.text_strong)
                                    .wrap(false),
                            )
                            .child(
                                text("/mo")
                                    .font_size(11.0)
                                    .color(c.text_muted)
                                    .pad_xy(0.0, 2.0)
                                    .wrap(false),
                            ),
                    )
                    .child(feats)
                    .child(pressable(t, cta, false).focus_ring(Color::TRANSPARENT)),
            );
        }

        col()
            .key(self.key)
            .role(Role::Group)
            .label("Pricing plans")
            .w_full()
            .gap(12.0)
            .child(toggle)
            .child(cards)
    }
}

// ---------------------------------------------------------------------------
// 5. NavigationRail & SpeedDial (Material 3 compact vertical rail + FAB)
// ---------------------------------------------------------------------------

/// One destination item in a [`NavigationRail`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RailItem {
    /// Destination id.
    pub id: String,
    /// Short label rendered under the icon.
    pub label: String,
    /// Leading vector icon.
    pub icon: Builtin,
    /// Optional badge count.
    pub badge: Option<u32>,
}

impl RailItem {
    /// Creates a navigation rail item.
    pub fn new(id: impl Into<String>, label: impl Into<String>, icon: Builtin) -> RailItem {
        RailItem {
            id: id.into(),
            label: label.into(),
            icon,
            badge: None,
        }
    }

    /// Attaches a numeric badge dot.
    pub fn badge(mut self, n: u32) -> Self {
        self.badge = Some(n);
        self
    }
}

/// Compact vertical icon rail with active pill (or compact
/// 44 px icon-only strip with left accent bar), badge dots, and optional bottom-pinned utility
/// items.
pub struct NavigationRail<S> {
    key: Key,
    items: Vec<RailItem>,
    bottom_items: Vec<RailItem>,
    active: String,
    compact: bool,
    on_select: Option<Handler<S, String>>,
}

impl<S: 'static> NavigationRail<S> {
    /// Creates a navigation rail with `items` and `active` id.
    pub fn new(
        key: impl Into<Key>,
        items: impl IntoIterator<Item = RailItem>,
        active: impl Into<String>,
    ) -> NavigationRail<S> {
        NavigationRail {
            key: key.into(),
            items: items.into_iter().collect(),
            bottom_items: Vec::new(),
            active: active.into(),
            compact: false,
            on_select: None,
        }
    }

    /// Switches to a slim `44 px` icon-only activity strip with a 2.5 px left
    /// accent indicator bar.
    pub fn compact(mut self, on: bool) -> Self {
        self.compact = on;
        self
    }

    /// Sets bottom-pinned utility destinations (e.g. account, settings).
    pub fn bottom_items(mut self, items: impl IntoIterator<Item = RailItem>) -> Self {
        self.bottom_items = items.into_iter().collect();
        self
    }

    /// Called when selecting a rail destination.
    pub fn on_select(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Builds the navigation rail element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;

        if self.compact {
            let build_compact_item = |it: RailItem| {
                let on = it.id == self.active;
                let mut btn = row()
                    .key(format!("{}:r:{}", self.key, it.id))
                    .role(Role::Tab)
                    .label(it.label)
                    .selected(on)
                    .size(34.0, 34.0)
                    .center()
                    .radius(t.radii.small)
                    .fill(if on {
                        selected_fill(t)
                    } else {
                        Color::TRANSPARENT
                    })
                    .hover_fill(if on { hover_selected(t) } else { hover(t) })
                    .pressed_fill(held(t))
                    .animate(quick(t))
                    .child(
                        icon(it.icon)
                            .size(17.0)
                            .color(if on { c.text_strong } else { c.text_muted })
                            .el(),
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
                            .fill(if on { c.accent } else { Color::TRANSPARENT })
                            .animate(quick(t)),
                    )
                    .child(pressable(t, btn, false).focus_ring(Color::TRANSPARENT))
            };

            let mut top_col = col().w_full().align(Align::Center).gap(4.0);
            for it in self.items {
                top_col = top_col.child(build_compact_item(it));
            }
            let mut bot_col = col().w_full().align(Align::Center).gap(4.0);
            for it in self.bottom_items {
                bot_col = bot_col.child(build_compact_item(it));
            }

            return col()
                .key(self.key)
                .role(Role::Navigation)
                .label("Navigation rail")
                .w(44.0)
                .shrink(0.0)
                .pad_xy(0.0, 6.0)
                .gap(6.0)
                .fill(c.raised)
                .border(1.0, c.line)
                .radius(t.radii.medium)
                .child(top_col)
                .child(el().grow(1.0).min_h(16.0))
                .child(bot_col);
        }

        let build_item = |it: RailItem| {
            let on = it.id == self.active;
            let mut pill = el()
                .w(44.0)
                .h(28.0)
                .radius(14.0)
                .center()
                .fill(if on {
                    selected_fill(t)
                } else {
                    Color::TRANSPARENT
                })
                .hover_fill(if on { hover_selected(t) } else { hover(t) })
                .animate(quick(t))
                .child(
                    icon(it.icon)
                        .size(16.0)
                        .color(if on { c.text_strong } else { c.text_muted })
                        .el(),
                );
            if let Some(n) = it.badge {
                pill = pill.child(
                    row()
                        .absolute()
                        .top(-2.0)
                        .right(2.0)
                        .h(14.0)
                        .min_w(14.0)
                        .pad_xy(3.5, 0.0)
                        .center()
                        .radius(7.0)
                        .fill(solid_danger_fill(t))
                        .child(
                            text(n.to_string())
                                .font_size(11.0)
                                .weight(t.text.weight.bold)
                                .color(Color::WHITE),
                        ),
                );
            }
            let mut btn = col()
                .key(format!("{}:r:{}", self.key, it.id))
                .role(Role::Button)
                .pressed_scale(crate::look::PRESS_SCALE)
                .label(it.label.clone())
                .selected(on)
                .w_full()
                .pad_xy(0.0, 4.0)
                .gap(3.0)
                .align(Align::Center)
                .radius(t.radii.small)
                .child(pill)
                .child(
                    text(it.label)
                        .font_size(11.0)
                        .weight(if on {
                            t.text.weight.semibold
                        } else {
                            t.text.weight.medium
                        })
                        .color(if on { c.text_strong } else { c.text_muted }),
                );
            if let Some(ref cb) = self.on_select {
                let f = Rc::clone(cb);
                let id = it.id;
                btn = btn.on_press_with(move |s, a| f(s, a, id.clone()));
            }
            pressable(t, btn, false).focus_ring(Color::TRANSPARENT)
        };

        let mut rail = col()
            .key(self.key.clone())
            .role(Role::Navigation)
            .label("Navigation rail")
            .w(68.0)
            .shrink(0.0)
            .pad(6.0)
            .gap(4.0)
            .align(Align::Center)
            .fill(c.sunken)
            .border(1.0, c.line)
            .radius(t.radii.medium);

        for it in self.items {
            rail = rail.child(build_item(it));
        }
        if !self.bottom_items.is_empty() {
            rail = rail.child(el().grow(1.0).min_h(12.0));
            for it in self.bottom_items {
                rail = rail.child(build_item(it));
            }
        }
        rail
    }
}

/// One expandable action inside a [`SpeedDial`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpeedDialAction {
    /// Action id.
    pub id: String,
    /// Short label shown beside the action button.
    pub label: String,
    /// Action vector icon.
    pub icon: Builtin,
}

impl SpeedDialAction {
    /// Creates a speed-dial sub-action.
    pub fn new(id: impl Into<String>, label: impl Into<String>, icon: Builtin) -> SpeedDialAction {
        SpeedDialAction {
            id: id.into(),
            label: label.into(),
            icon,
        }
    }
}

/// Expandable Material 3 Floating Action Button (`SpeedDial`) with rotating `+` trigger
/// and animated action pills.
pub struct SpeedDial<S> {
    key: Key,
    open: bool,
    actions: Vec<SpeedDialAction>,
    on_toggle: Option<Action<S>>,
    on_action: Option<Handler<S, String>>,
}

impl<S: 'static> SpeedDial<S> {
    /// Creates a speed-dial FAB with `open` state and `actions`.
    pub fn new(
        key: impl Into<Key>,
        open: bool,
        actions: impl IntoIterator<Item = SpeedDialAction>,
    ) -> SpeedDial<S> {
        SpeedDial {
            key: key.into(),
            open,
            actions: actions.into_iter().collect(),
            on_toggle: None,
            on_action: None,
        }
    }

    /// Called when pressing the main `+` trigger.
    pub fn on_toggle(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_toggle = Some(Rc::new(f));
        self
    }

    /// Called when pressing one of the fanned sub-actions.
    pub fn on_action(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_action = Some(Rc::new(f));
        self
    }

    /// Builds the speed-dial element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let mut stack = col().key(self.key.clone()).align(Align::End).gap(8.0);

        if self.open {
            let mut items = col()
                .key(format!("{}:items", self.key))
                .align(Align::End)
                .gap(6.0)
                .enter(reveal_slip(8.0))
                .exit(collapse_exit(t));
            for act in self.actions {
                let mut item_btn = row()
                    .key(format!("{}:a:{}", self.key, act.id))
                    .role(Role::Button)
                    .pressed_scale(crate::look::PRESS_SCALE)
                    .label(act.label.clone())
                    .h(32.0)
                    .pad_edges(weft::Edges {
                        top: 0.0,
                        right: 10.0,
                        bottom: 0.0,
                        left: 10.0,
                    })
                    .gap(8.0)
                    .align(Align::Center)
                    .radius(16.0)
                    .fill(c.raised)
                    .hover_fill(hover_surface(t, c.raised))
                    .pressed_fill(held_surface(t, c.raised))
                    .border(1.0, c.line)
                    .animate(quick(t))
                    .child(
                        text(act.label)
                            .font_size(t.text.xs.size)
                            .weight(t.text.weight.medium)
                            .color(c.text_strong),
                    )
                    .child(icon(act.icon).size(14.0).color(c.accent).el());
                if let Some(ref cb) = self.on_action {
                    let f = Rc::clone(cb);
                    let id = act.id;
                    item_btn = item_btn.on_press_with(move |s, a| f(s, a, id.clone()));
                }
                items = items.child(pressable(t, item_btn, false).focus_ring(Color::TRANSPARENT));
            }
            stack = stack.child(items);
        }

        let mut fab = el()
            .key(format!("{}:fab", self.key))
            .role(Role::Button)
            .label("Quick actions")
            .expanded(self.open)
            .size(40.0, 40.0)
            .radius(20.0)
            .center()
            .fill(c.accent)
            .hover_fill(c.accent_hover)
            .pressed_fill(held_surface(t, c.accent))
            .pressed_scale(crate::look::PRESS_SCALE_COMPACT)
            .animate(quick(t))
            .child(
                icon(Builtin::Plus)
                    .size(18.0)
                    .color(c.on_accent)
                    .el()
                    .key(format!("{}:plus", self.key))
                    .rotate(if self.open { 45.0 } else { 0.0 })
                    .animate(slip_spring()),
            );
        if let Some(cb) = self.on_toggle {
            fab = fab.on_press_with(move |s, a| cb(s, a));
        }

        stack.child(pressable(t, fab, false).focus_ring(Color::TRANSPARENT))
    }
}

// ---------------------------------------------------------------------------
// 6. AnchorToc & Countdown (Gliding Table of Contents + DD:HH:MM:SS clock)
// ---------------------------------------------------------------------------

/// One heading entry in an [`AnchorToc`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TocHeading {
    /// Section slug.
    pub id: String,
    /// Heading label.
    pub label: String,
    /// Nesting level (`0` = H2, `1` = H3).
    pub depth: usize,
}

impl TocHeading {
    /// Creates a table-of-contents heading.
    pub fn new(id: impl Into<String>, label: impl Into<String>, depth: usize) -> TocHeading {
        TocHeading {
            id: id.into(),
            label: label.into(),
            depth: depth.min(2),
        }
    }
}

/// Interactive document Table of Contents with
/// nested heading indentation and a crisp left active indicator bar.
pub struct AnchorToc<S> {
    key: Key,
    headings: Vec<TocHeading>,
    active: String,
    on_select: Option<Handler<S, String>>,
}

impl<S: 'static> AnchorToc<S> {
    /// Creates a table of contents with `headings` and `active` heading id.
    pub fn new(
        key: impl Into<Key>,
        headings: impl IntoIterator<Item = TocHeading>,
        active: impl Into<String>,
    ) -> AnchorToc<S> {
        AnchorToc {
            key: key.into(),
            headings: headings.into_iter().collect(),
            active: active.into(),
            on_select: None,
        }
    }

    /// Called when clicking a heading entry.
    pub fn on_select(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Builds the anchor TOC element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let mut list = col()
            .key(self.key.clone())
            .role(Role::Navigation)
            .label("On this page")
            .w_full()
            .gap(2.0);
        for h in self.headings {
            let on = h.id == self.active;
            let indent = (h.depth as f32) * 12.0;
            let mut item = row()
                .key(format!("{}:h:{}", self.key, h.id))
                .role(Role::Link)
                .label(h.label.clone())
                .selected(on)
                .w_full()
                .h(26.0)
                .align(Align::Center)
                .gap(8.0)
                .pad_edges(weft::Edges {
                    top: 0.0,
                    right: 8.0,
                    bottom: 0.0,
                    left: 0.0,
                })
                .radius(4.0)
                .fill(Color::TRANSPARENT)
                .hover_fill(hover(t))
                .animate(quick(t))
                .child(
                    el().w(2.0)
                        .h(18.0)
                        .radius(1.0)
                        .fill(if on { c.accent } else { c.line })
                        .animate(slip_spring()),
                )
                .child(el().w(indent))
                .child(
                    text(h.label)
                        .font_size(t.text.xs.size)
                        .weight(if on {
                            t.text.weight.semibold
                        } else {
                            t.text.weight.regular
                        })
                        .color(if on { c.text_strong } else { c.text_muted }),
                );
            if let Some(ref cb) = self.on_select {
                let f = Rc::clone(cb);
                let id = h.id;
                item = item.on_press_with(move |s, a| f(s, a, id.clone()));
            }
            list = list.child(pressable(t, item, false).focus_ring(Color::TRANSPARENT));
        }
        list
    }
}

/// Splits total remaining seconds into `(days, hours, minutes, seconds)`.
pub fn split_countdown(total_secs: u64) -> (u64, u64, u64, u64) {
    let days = total_secs / 86_400;
    let rem = total_secs % 86_400;
    let hours = rem / 3_600;
    let rem = rem % 3_600;
    let mins = rem / 60;
    let secs = rem % 60;
    (days, hours, mins, secs)
}

/// Modular `DD : HH : MM : SS` countdown timer tiles for launches, maintenance windows,
/// and SLA deadlines.
pub struct Countdown {
    key: Key,
    remaining_secs: u64,
    label: String,
}

impl Countdown {
    /// Creates a countdown displaying `remaining_secs`.
    pub fn new(key: impl Into<Key>, label: impl Into<String>, remaining_secs: u64) -> Countdown {
        Countdown {
            key: key.into(),
            remaining_secs,
            label: label.into(),
        }
    }

    /// Builds the countdown timer element.
    pub fn build<S>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let (d, h, m, s) = split_countdown(self.remaining_secs);
        let units = [(d, "Days"), (h, "Hrs"), (m, "Min"), (s, "Sec")];

        let mut strip = row()
            .key(self.key)
            .role(Role::Status)
            .label(self.label)
            .align(Align::Center)
            .gap(6.0);
        for (i, (val, unit)) in units.into_iter().enumerate() {
            if i > 0 {
                strip = strip.child(
                    text(":")
                        .family(Family::Mono)
                        .font_size(t.text.md.size)
                        .weight(t.text.weight.bold)
                        .color(c.text_muted),
                );
            }
            strip = strip.child(
                col()
                    .w(48.0)
                    .pad_xy(0.0, 8.0)
                    .gap(2.0)
                    .align(Align::Center)
                    .fill(c.sunken)
                    .border(1.0, c.line)
                    .radius(t.radii.small)
                    .child(
                        text(format!("{val:02}"))
                            .family(Family::Mono)
                            .font_size(t.text.lg.size)
                            .weight(t.text.weight.bold)
                            .color(c.text_strong),
                    )
                    .child(
                        text(unit)
                            .font_size(11.0)
                            .weight(t.text.weight.medium)
                            .color(c.text_muted),
                    ),
            );
        }
        strip
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn countdown_splits_days_hours_minutes_seconds() {
        assert_eq!(split_countdown(90_061), (1, 1, 1, 1));
        assert_eq!(split_countdown(0), (0, 0, 0, 0));
    }

    #[test]
    fn pricing_tier_stores_monthly_and_annual_prices() {
        let tier = PricingTier::new("pro", "Pro", 29, 23, ["Unlimited projects"]).badge("Popular");
        assert_eq!(tier.monthly_price, 29);
        assert_eq!(tier.annual_price, 23);
        assert_eq!(tier.badge.as_deref(), Some("Popular"));
    }
}
