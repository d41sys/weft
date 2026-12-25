//! World-class SaaS, social, and navigation app patterns:
//! [`NotificationCenter`], [`ReactionBar`], [`CommentThread`], [`PricingTable`],
//! [`NavigationRail`], [`SpeedDial`], and [`AnchorToc`].

use std::rc::Rc;

use weft::motion::Transition;
use weft::{
    Act, Align, Builtin, Color, Cx, El, Justify, Key, Role, TextAlign, col, el, icon, row, text,
    text_field, wrap_row,
};

use crate::avatar::Avatar;
use crate::breakpoint::{Breakpoint, Layout};
use crate::button::{Button, ButtonSize, ButtonVariant, IconButton};
use crate::card::{CardStyle, card_frame};
use crate::choice::Tone;
use crate::containers::RollingText;
use crate::data_theme::{DataMode, series_color};
use crate::divider::Divider;
use crate::input_shell::{InputShell, InputSize};
use crate::look::{
    Action, Handler, Inset, held, hover, input_font_size, pressable, quick, reveal_slip,
    selected_fill, selection_mark, slip_spring, tone_color, tone_ink, tone_tint,
};
use crate::persona::derive_initials;
use crate::segment_track::{Segment, SegmentTrack};
use crate::status_indicator::StatusIndicator;
use crate::tag::{Tag, TagSize, corner_count};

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

/// The words a [`NotificationCenter`] says, which the app gives (the kit has none of its own).
#[derive(Clone)]
pub struct NotificationCenterLabels {
    /// The panel's name for tools ("Notifications").
    pub name: String,
    /// The filter tabs' name for tools ("Filter notifications").
    pub filter: String,
    /// The tab that shows everything ("All").
    pub all: String,
    /// The tab that shows the unread ones, for this many of them ("Unread (3)").
    pub unread_tab: Rc<dyn Fn(usize) -> String>,
    /// The dot on an unread notification, for tools ("Unread").
    pub unread: String,
    /// The button that marks every one read ("Mark all read").
    pub mark_all: String,
    /// What the list says with nothing in it ("All caught up.").
    pub empty: String,
}

impl Default for NotificationCenterLabels {
    /// No words; the unread tab is the bare count.
    fn default() -> NotificationCenterLabels {
        NotificationCenterLabels {
            name: String::new(),
            filter: String::new(),
            all: String::new(),
            unread_tab: Rc::new(|n| n.to_string()),
            unread: String::new(),
            mark_all: String::new(),
            empty: String::new(),
        }
    }
}

/// Filterable inbox panel with `All` / `Unread` tabs,
/// unread indicators, `Mark all read`, and single-click read toggle.
pub struct NotificationCenter<S> {
    key: Key,
    labels: NotificationCenterLabels,
    items: Vec<NotificationItem>,
    filter: NotifFilter,
    on_filter: Option<Handler<S, NotifFilter>>,
    on_mark_read: Option<Handler<S, String>>,
    on_mark_all: Option<Action<S>>,
}

impl<S: 'static> NotificationCenter<S> {
    /// Creates a notification center saying `labels`, displaying `items` under `filter`.
    pub fn new(
        key: impl Into<Key>,
        labels: NotificationCenterLabels,
        items: impl IntoIterator<Item = NotificationItem>,
        filter: NotifFilter,
    ) -> NotificationCenter<S> {
        NotificationCenter {
            key: key.into(),
            labels,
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

        let filters = [
            (self.labels.all.clone(), NotifFilter::All),
            ((self.labels.unread_tab)(unread_count), NotifFilter::Unread),
        ];
        let mut tabs = SegmentTrack::new(format!("{}:tabs", self.key), self.labels.filter.clone())
            .role(Role::TabList)
            .size(ButtonSize::Compact)
            .equal(false)
            .selected(filters.iter().position(|(_, f)| *f == self.filter));
        for (lbl, _) in &filters {
            tabs = tabs.segment(Segment::new(lbl.clone()));
        }
        let tabs = tabs.build_with(cx, |i, cell| {
            let (lbl, target) = &filters[i];
            let target = *target;
            let mut cell = cell
                .key(format!("{}:tab:{target:?}", self.key))
                .role(Role::Tab)
                .label(lbl.clone())
                .selected(self.filter == target)
                .focusable();
            if let Some(cb) = &self.on_filter {
                let f = Rc::clone(cb);
                cell = cell.on_press_with(move |s, a| f(s, a, target));
            }
            cell
        });

        let mut mark_all = Button::new(
            format!("{}:mark-all", self.key),
            self.labels.mark_all.clone(),
        )
        .variant(ButtonVariant::Ghost)
        .size(ButtonSize::XSmall)
        .disabled(unread_count == 0);
        if unread_count > 0 {
            mark_all = mark_all.tone(Tone::Accent);
        }
        if let Some(cb) = self.on_mark_all {
            mark_all = mark_all.on_press(move |s, a| cb(s, a));
        }

        let header = row()
            .w_full()
            .h(36.0)
            .pad_xy(6.0, 0.0)
            .gap(4.0)
            .align(Align::Center)
            .fill(c.sunken)
            .child(tabs)
            .child(el().grow(1.0))
            .child(mark_all.build(cx));

        let shown: Vec<NotificationItem> = self
            .items
            .into_iter()
            .filter(|i| self.filter == NotifFilter::All || i.unread)
            .collect();

        let mut list = col().w_full().hover_group();
        if shown.is_empty() {
            list = list.child(
                row().w_full().h(76.0).center().child(
                    text(self.labels.empty.clone())
                        .font_size(t.text.xs.size)
                        .color(c.text_muted),
                ),
            );
        } else {
            for (idx, it) in shown.into_iter().enumerate() {
                if idx > 0 {
                    list = list.child(Divider::horizontal().build(cx));
                }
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
                    .child(if it.unread {
                        StatusIndicator::tone(it.tone)
                            .label(self.labels.unread.clone())
                            .dot_only()
                            .build(cx)
                            .margin_xy(0.0, 1.0)
                    } else {
                        el().size(14.0, 14.0).margin_xy(0.0, 1.0).shrink(0.0)
                    })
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
                            .child(text(it.body).font_size(t.text.xs.size).color(c.text_muted)),
                    )
                    .child(
                        text(it.time)
                            .w(44.0)
                            .shrink(0.0)
                            .text_align(TextAlign::End)
                            .font_size(t.text.xs.size)
                            .color(c.text_muted),
                    );
                if let Some(cb) = &self.on_mark_read {
                    let f = Rc::clone(cb);
                    let id = it.id;
                    item_row = item_row.on_press_with(move |s, a| f(s, a, id.clone()));
                }
                list = list.child(pressable(t, item_row, false));
            }
        }

        card_frame(t, CardStyle::Panel, col())
            .key(self.key)
            .role(Role::Region)
            .label(self.labels.name)
            .w_full()
            .clip()
            .child(header)
            .child(Divider::horizontal().build(cx))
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
    /// The reaction's hue; `None` takes the next colour of the theme's categorical palette.
    pub tone: Option<Tone>,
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
            tone: None,
        }
    }

    /// Gives the reaction the hue of `tone` instead of its place in the palette.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = Some(tone);
        self
    }
}

/// Interactive reaction chip bar with live toggle counts. Each chip is a toggle [`Tag`] keyed
/// `{key}:{id}`, in the reaction's own hue (its [`ReactionItem::tone`], or the theme's
/// categorical palette in turn): the icon is always in it, and a reaction the user made is
/// washed in it. A toggled count rolls to its new number (up when added, down when taken back)
/// and the icon pops.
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
        let n = self.items.len();
        let mut bar = wrap_row()
            .key(self.key.clone())
            .gap(6.0)
            .align(Align::Center);
        for (i, item) in self.items.into_iter().enumerate() {
            let hue = item.tone.map_or_else(
                || series_color(t, DataMode::Categorical, i, n),
                |tone| tone_color(t, tone),
            );
            let mut chip = Tag::new(item.count.to_string())
                .key(format!("{}:{}", self.key, item.id))
                .size(TagSize::Medium)
                .icon(item.icon)
                .hue(hue)
                .selected(item.reacted)
                .roll(item.reacted);
            if let Some(cb) = &self.on_toggle {
                let f = Rc::clone(cb);
                let id = item.id;
                chip = chip.on_press(move |s, a| f(s, a, id.clone()));
            }
            bar = bar.child(
                chip.build(cx)
                    .label(format!("{} ({})", item.label, item.count)),
            );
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

/// The words a [`CommentThread`] says, which the app gives (the kit has none of its own).
#[derive(Clone)]
pub struct CommentThreadLabels {
    /// The thread's name for tools ("Comments").
    pub name: String,
    /// The header for this many comments ("3 comments").
    pub count: Rc<dyn Fn(usize) -> String>,
    /// The toggle that resolves the thread, while open ("Resolve").
    pub resolve: String,
    /// The same toggle while the thread is resolved ("Resolved").
    pub resolved: String,
    /// The reply field's name ("Reply").
    pub reply: String,
    /// What the empty reply field says ("Write a reply…").
    pub placeholder: String,
    /// The button that sends the reply ("Send").
    pub send: String,
}

impl Default for CommentThreadLabels {
    /// No words; the header is the bare count.
    fn default() -> CommentThreadLabels {
        CommentThreadLabels {
            name: String::new(),
            count: Rc::new(|n| n.to_string()),
            resolve: String::new(),
            resolved: String::new(),
            reply: String::new(),
            placeholder: String::new(),
            send: String::new(),
        }
    }
}

/// Collaborative comment thread with initials avatars,
/// resolved status badge, optional [`ReactionBar`], and inline reply composer.
pub struct CommentThread<S> {
    key: Key,
    labels: CommentThreadLabels,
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
    /// Creates a comment thread saying `labels`, displaying `entries`.
    pub fn new(
        key: impl Into<Key>,
        labels: CommentThreadLabels,
        entries: impl IntoIterator<Item = CommentEntry>,
    ) -> CommentThread<S> {
        CommentThread {
            key: key.into(),
            labels,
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

        let mut resolve_btn = Button::new(
            format!("{}:resolve", self.key),
            if self.resolved {
                self.labels.resolved.clone()
            } else {
                self.labels.resolve.clone()
            },
        )
        .variant(ButtonVariant::Secondary)
        .size(ButtonSize::XSmall)
        .icon(Builtin::CircleCheck);
        if self.resolved {
            resolve_btn = resolve_btn.tone(Tone::Success);
        }
        if let Some(cb) = self.on_toggle_resolved {
            resolve_btn = resolve_btn.on_press(move |s, a| cb(s, a));
        }
        let resolve_btn = resolve_btn
            .build(cx)
            .label(self.labels.resolve.clone())
            .checked(self.resolved);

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
                text((self.labels.count)(self.entries.len()))
                    .font_size(t.text.xs.size)
                    .weight(t.text.weight.semibold)
                    .color(c.text_strong)
                    .grow(1.0),
            )
            .child(resolve_btn);

        let mut thread = col().w_full().pad(12.0).gap(10.0);
        for e in self.entries {
            let avatar = Avatar::new(e.author.clone(), derive_initials(&e.author))
                .size(26.0)
                .tone(e.tone)
                .build(cx);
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
                                    .child(
                                        text(e.time).font_size(t.text.xs.size).color(c.text_muted),
                                    ),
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
        let reply_focused = cx.is_focused(&reply_key);
        let can_send = !self.draft.trim().is_empty();
        let mut reply_field = text_field(reply_key)
            .label(self.labels.reply.clone())
            .value(&self.draft)
            .placeholder(&self.labels.placeholder)
            .grow(1.0)
            .h_full()
            .align(Align::Center)
            .font_size(input_font_size(t))
            .color(c.text_strong)
            .focus_ring(Color::TRANSPARENT);
        if let Some(cb) = self.on_draft {
            reply_field = reply_field.on_change(move |s, a, v: &str| cb(s, a, v.to_string()));
        }
        if let Some(cb) = &self.on_submit {
            let f = Rc::clone(cb);
            reply_field = reply_field.on_submit(move |s, a| f(s, a));
        }

        let mut send_btn = IconButton::new(
            format!("{}:send", self.key),
            self.labels.send.clone(),
            Builtin::Send,
        )
        .variant(if can_send {
            ButtonVariant::Primary
        } else {
            ButtonVariant::Outline
        })
        .size(InputSize::Medium.action())
        .disabled(!can_send);
        if can_send && let Some(cb) = self.on_submit {
            send_btn = send_btn.on_press(move |s, a| cb(s, a));
        }

        let composer = InputShell::new()
            .focused(reply_focused)
            .gap(6.0)
            .child(reply_field)
            .trailing(send_btn.build(cx))
            .build(cx)
            .w_full();

        card_frame(t, CardStyle::Panel, col())
            .key(self.key)
            .role(Role::Group)
            .label(self.labels.name)
            .w_full()
            .clip()
            .child(header)
            .child(Divider::horizontal().build(cx))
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
    /// One line under the name on who the tier is for.
    pub description: Option<String>,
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
            description: None,
            features: features.into_iter().map(Into::into).collect(),
        }
    }

    /// Marks this tier with a highlight badge: the tier the table leads with.
    pub fn badge(mut self, words: impl Into<String>) -> Self {
        self.badge = Some(words.into());
        self
    }

    /// One line under the name on who the tier is for ("For teams shipping weekly").
    pub fn description(mut self, words: impl Into<String>) -> Self {
        self.description = Some(words.into());
        self
    }
}

/// The words a [`PricingTable`] says, which the app gives (the kit has none of its own).
#[derive(Clone)]
pub struct PricingTableLabels {
    /// The table's name for tools ("Pricing plans").
    pub name: String,
    /// The billing toggle's name for tools ("Billing cycle").
    pub cycle: String,
    /// The toggle's two sides ("Monthly", "Annual").
    pub monthly: String,
    /// See `monthly`.
    pub annual: String,
    /// The tag beside the toggle ("Save 20%"); empty shows none.
    pub savings: String,
    /// The button on the chosen tier ("Current plan").
    pub current: String,
    /// The button on every other tier ("Select").
    pub select: String,
    /// A tier button's name for tools, for the tier's name ("Choose Pro").
    pub choose: Rc<dyn Fn(&str) -> String>,
    /// A price as it is written, for the whole amount ("$12").
    pub price: Rc<dyn Fn(u32) -> String>,
    /// What follows the price ("/mo").
    pub per_month: String,
    /// The line under the price, for the cycle shown and the amount it bills at once (the
    /// year's total when annual, else the month's): "$276 billed yearly". Empty shows none.
    pub billed: Rc<dyn Fn(BillingCycle, u32) -> String>,
}

impl Default for PricingTableLabels {
    /// No words; prices are bare numbers and tier buttons are named by the tier.
    fn default() -> PricingTableLabels {
        PricingTableLabels {
            name: String::new(),
            cycle: String::new(),
            monthly: String::new(),
            annual: String::new(),
            savings: String::new(),
            current: String::new(),
            select: String::new(),
            choose: Rc::new(str::to_string),
            price: Rc::new(|n| n.to_string()),
            per_month: String::new(),
            billed: Rc::new(|_, _| String::new()),
        }
    }
}

/// SaaS pricing comparison table with Monthly / Annual
/// toggle, savings badge, highlighted popular tier, and active plan selection.
pub struct PricingTable<S> {
    key: Key,
    labels: PricingTableLabels,
    tiers: Vec<PricingTier>,
    cycle: BillingCycle,
    selected: String,
    on_cycle: Option<Handler<S, BillingCycle>>,
    on_select: Option<Handler<S, String>>,
}

impl<S: 'static> PricingTable<S> {
    /// Creates a pricing table saying `labels`, displaying `tiers` under `cycle` with `selected`
    /// tier id.
    pub fn new(
        key: impl Into<Key>,
        labels: PricingTableLabels,
        tiers: impl IntoIterator<Item = PricingTier>,
        cycle: BillingCycle,
        selected: impl Into<String>,
    ) -> PricingTable<S> {
        PricingTable {
            key: key.into(),
            labels,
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

        let l = &self.labels;
        let cycles = [
            (l.monthly.clone(), BillingCycle::Monthly),
            (l.annual.clone(), BillingCycle::Annual),
        ];
        let mut track = SegmentTrack::new(format!("{}:cycle", self.key), l.cycle.clone())
            .role(Role::TabList)
            .size(ButtonSize::Small)
            .equal(false)
            .selected(cycles.iter().position(|(_, cyc)| *cyc == self.cycle));
        for (lbl, _) in &cycles {
            track = track.segment(Segment::new(lbl.clone()));
        }
        let track = track.build_with(cx, |i, cell| {
            let (lbl, cyc) = &cycles[i];
            let cyc = *cyc;
            let mut cell = cell
                .key(format!("{}:cyc:{cyc:?}", self.key))
                .role(Role::Tab)
                .label(lbl.clone())
                .selected(self.cycle == cyc)
                .focusable();
            if let Some(cb) = &self.on_cycle {
                let f = Rc::clone(cb);
                cell = cell.on_press_with(move |s, a| f(s, a, cyc));
            }
            cell
        });

        let mut toggle = row().align(Align::Center).gap(8.0).child(track);
        if !l.savings.is_empty() {
            toggle = toggle.child(Tag::new(l.savings.clone()).tone(Tone::Success).build(cx));
        }

        let stacked = Layout::of(cx).at_most(Breakpoint::S);
        let mut cards = if stacked { col() } else { row() }
            .w_full()
            .gap(t.spacing.s3)
            .align(Align::Stretch);
        for tier in &self.tiers {
            let is_sel = tier.id == self.selected;
            let featured = tier.badge.is_some();
            let (price, billed_at_once) = match self.cycle {
                BillingCycle::Monthly => (tier.monthly_price, tier.monthly_price),
                BillingCycle::Annual => (tier.annual_price, tier.annual_price * 12),
            };
            // At least one height whether or not the tier wears a badge, so the cards line up;
            // a larger text size grows it.
            let mut head = row()
                .w_full()
                .min_h(24.0)
                .align(Align::Center)
                .gap(8.0)
                .child(
                    text(tier.name.clone())
                        .font_size(t.text.md.size)
                        .weight(t.text.weight.semibold)
                        .color(if featured {
                            tone_ink(t, Tone::Accent)
                        } else {
                            c.text_strong
                        })
                        .grow(1.0)
                        .min_w(0.0),
                );
            if let Some(badge) = &tier.badge {
                head = head.child(
                    Tag::new(badge.clone())
                        .tone(Tone::Accent)
                        .size(TagSize::Small)
                        .build(cx),
                );
            }
            let mut intro = col().w_full().gap(2.0).child(head);
            if let Some(words) = &tier.description {
                intro = intro.child(
                    text(words.clone())
                        .font_size(t.text.xs.size)
                        .color(c.text_muted),
                );
            }

            // The figures roll to the other cycle's price on the theme's spring.
            let price_size = t.prose.h1.size;
            let mut price_block = col().w_full().gap(2.0).child(
                row()
                    .align(Align::End)
                    .gap(4.0)
                    .child(
                        RollingText::new(
                            format!("{}:price:{}", self.key, tier.id),
                            (l.price)(price),
                        )
                        .font_size(price_size)
                        .bold()
                        .build(cx),
                    )
                    .child(
                        text(l.per_month.clone())
                            .font_size(t.text.sm.size)
                            .color(c.text_muted)
                            .pad_xy(0.0, (price_size * 0.18).round())
                            .wrap(false),
                    ),
            );
            let billed = (l.billed)(self.cycle, billed_at_once);
            if !billed.is_empty() {
                price_block = price_block.child(
                    text(billed)
                        .key(format!("{}:billed:{}", self.key, tier.id))
                        .font_size(t.text.xs.size)
                        .tabular_nums()
                        .color(c.text_muted),
                );
            }

            let mut feats = col().w_full().gap(8.0).grow(1.0);
            for feat in &tier.features {
                feats = feats.child(
                    row()
                        .w_full()
                        .align(Align::Start)
                        .gap(8.0)
                        .child(
                            el().size(16.0, 16.0)
                                .shrink(0.0)
                                .center()
                                .radius(8.0)
                                .fill(tone_tint(t, Tone::Success))
                                .child(
                                    icon(Builtin::Check)
                                        .size(11.0)
                                        .color(tone_ink(t, Tone::Success))
                                        .el(),
                                ),
                        )
                        .child(
                            text(feat.clone())
                                .font_size(t.text.sm.size)
                                .color(c.text_body)
                                .grow(1.0)
                                .min_w(0.0),
                        ),
                );
            }

            let mut cta = Button::new(
                format!("{}:pick:{}", self.key, tier.id),
                if is_sel {
                    l.current.clone()
                } else {
                    l.select.clone()
                },
            )
            .size(ButtonSize::Small)
            // The popular tier's tint is as dark as a secondary button's fill (the accent is
            // ink in the light theme), so its chosen button is outlined to stay a button.
            .variant(match (featured, is_sel) {
                (true, false) => ButtonVariant::Primary,
                (true, true) => ButtonVariant::Outline,
                (false, _) => ButtonVariant::Secondary,
            });
            if is_sel {
                cta = cta.icon(Builtin::Check);
            }
            if let Some(cb) = &self.on_select {
                let f = Rc::clone(cb);
                let id = tier.id.clone();
                cta = cta.on_press(move |s, a| f(s, a, id.clone()));
            }
            let cta = cta.build(cx).w_full().label((l.choose)(&tier.name));

            let mut card = card_frame(t, CardStyle::Panel, col())
                .key(format!("{}:tier:{}", self.key, tier.id))
                .pad(t.spacing.s4)
                .gap(t.spacing.s4);
            card = if stacked {
                card.w_full()
            } else {
                card.w(0.0).grow(1.0).min_w(0.0)
            };
            // The popular tier leads with a tint; the chosen one wears the accent frame, so the
            // two never read the same. The frame lies over the card's own border, out of the
            // flow, so choosing a plan moves nothing, and it slides to the plan chosen next.
            if featured {
                card = card
                    .fill(tone_tint(t, Tone::Accent))
                    .border(1.0, c.accent.with_alpha(0.35));
            }
            card = card
                .child(intro)
                .child(price_block)
                .child(Divider::horizontal().build(cx))
                .child(feats)
                .child(cta);
            if is_sel {
                // Placed from inside the card's 1 px border: out by 1 px to lie over it.
                card = card.child(selection_mark(
                    format!("{}:mark", self.key),
                    el().absolute()
                        .left(-1.0)
                        .right(-1.0)
                        .top(-1.0)
                        .bottom(-1.0)
                        .radius(t.radii.medium)
                        .border(1.5, c.accent)
                        .a11y_hidden(true),
                ));
            }
            cards = cards.child(card);
        }

        col()
            .key(self.key)
            .role(Role::Group)
            .label(self.labels.name)
            .w_full()
            .gap(t.spacing.s4)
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

    /// Its name for tools: the label, and the count when there is one.
    fn spoken(&self) -> String {
        match self.badge {
            Some(n) if n > 0 => format!("{}, {n}", self.label),
            _ => self.label.clone(),
        }
    }
}

/// How far in from a [`NavigationRail`]'s edge its destinations sit, in px.
const RAIL_PAD: f32 = 6.0;

/// Compact vertical icon rail: each destination a rounded tile of its icon over its label,
/// concentric with the rail, and a mark that slides to the chosen one (or a compact 40 px
/// icon-only strip with a left accent bar that slides), badge dots, and optional bottom-pinned
/// utility items.
pub struct NavigationRail<S> {
    key: Key,
    label: String,
    items: Vec<RailItem>,
    bottom_items: Vec<RailItem>,
    active: String,
    compact: bool,
    on_select: Option<Handler<S, String>>,
}

impl<S: 'static> NavigationRail<S> {
    /// Creates a navigation rail named `label` for tools ("Navigation rail"), with `items` and
    /// `active` id.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        items: impl IntoIterator<Item = RailItem>,
        active: impl Into<String>,
    ) -> NavigationRail<S> {
        NavigationRail {
            key: key.into(),
            label: label.into(),
            items: items.into_iter().collect(),
            bottom_items: Vec::new(),
            active: active.into(),
            compact: false,
            on_select: None,
        }
    }

    /// Switches to a slim `40 px` icon-only activity strip with a 2.5 px left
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

        let mark_group = format!("{}:mark", self.key);
        if self.compact {
            // Each destination is a square tile of its picture, at the kit's one inset in the rail
            // and concentric with it; like a link of a nav it only highlights when pressed, never sinks. The
            // chosen one carries a fill and an accent bar, which slide to the next one chosen.
            let nest = Inset::of(t);
            let tile_radius = nest.radius;
            let side = ButtonSize::Small.height();
            let build_compact_item = |it: RailItem| {
                let on = it.id == self.active;
                let mut tile = col()
                    .key(format!("{}:r:{}", self.key, it.id))
                    .role(Role::Link)
                    .label(it.spoken())
                    .selected(on)
                    .size(side, side)
                    .shrink(0.0)
                    .center()
                    .radius(tile_radius)
                    .hover_fill(hover(t))
                    .pressed_fill(held(t))
                    .animate(quick(t));
                if on {
                    tile = tile.current().child(selection_mark(
                        mark_group.clone(),
                        el().absolute()
                            .left(0.0)
                            .top(0.0)
                            .right(0.0)
                            .bottom(0.0)
                            .radius(tile_radius)
                            .fill(selected_fill(t))
                            .yield_fill(Color::TRANSPARENT),
                    ));
                }
                let ink = if on { c.text_strong } else { c.text_muted };
                tile = tile.child(
                    icon(it.icon)
                        .size(ButtonSize::Small.glyph())
                        .color(ink)
                        .el(),
                );
                if let Some(cnt) = it.badge.filter(|&n| n > 0) {
                    let count = corner_count(cx, it.id.to_string(), cnt, TagSize::XSmall, c.raised);
                    // Over the corner of its tile, inside the rail's frame.
                    tile = tile.child(count.end(-nest.pad(1.0)).top(-4.0));
                }
                if let Some(cb) = &self.on_select {
                    let f = Rc::clone(cb);
                    let id = it.id;
                    tile = tile.on_press_with(move |s, a| f(s, a, id.clone()));
                }

                let mut item = row()
                    .w_full()
                    .h(34.0)
                    .align(Align::Center)
                    .justify(Justify::Center);
                if on {
                    // The accent bar slides to the chosen item.
                    item = item.child(selection_mark(
                        format!("{}:bar", self.key),
                        el().absolute()
                            .start(0.0)
                            .top(7.0)
                            .w(2.5)
                            .h(20.0)
                            .radius(2.0)
                            .fill(c.accent),
                    ));
                }
                item.child(pressable(t, tile, false))
            };

            let mut top_col = col().w_full().align(Align::Center).gap(nest.pad(1.0));
            for it in self.items {
                top_col = top_col.child(build_compact_item(it));
            }
            let mut bot_col = col().w_full().align(Align::Center).gap(nest.pad(1.0));
            for it in self.bottom_items {
                bot_col = bot_col.child(build_compact_item(it));
            }

            // The tiles sit the one inset in from every side, the rail's corners theirs plus it.
            return card_frame(t, CardStyle::Panel, col())
                .radius(nest.outer())
                .key(self.key)
                .role(Role::Navigation)
                .label(self.label)
                .hover_group()
                .w(nest.frame(side))
                .shrink(0.0)
                .pad_xy(0.0, nest.pad(1.0))
                .gap(6.0)
                .child(top_col)
                .child(el().grow(1.0).min_h(16.0))
                .child(bot_col);
        }

        // Each destination is a tile, its icon over its label, rounded concentric with the rail
        // that holds it `RAIL_PAD` in past its 1 px border; the tile of the chosen one carries a
        // mark that slides to the next one chosen.
        let rail_radius = t.radii.large;
        let tile_radius = Inset::at(rail_radius, RAIL_PAD + 1.0).radius;
        let build_item = |it: RailItem| {
            let on = it.id == self.active;
            let ink = if on { c.text_strong } else { c.text_muted };
            let mut glyph = el()
                .size(16.0, 16.0)
                .child(icon(it.icon).size(16.0).color(ink).el());
            if let Some(n) = it.badge.filter(|&n| n > 0) {
                // A corner badge: it rides over the icon's top right corner and leaves the
                // rest of the icon to be read.
                let count = corner_count(cx, it.id.to_string(), n, TagSize::XSmall, c.sunken);
                glyph = glyph.child(count.left(10.0).top(-8.0));
            }
            let mut tile = col()
                .key(format!("{}:r:{}", self.key, it.id))
                .role(Role::Link)
                .label(it.spoken())
                .selected(on)
                .w_full()
                .pad_xy(0.0, 8.0)
                .gap(4.0)
                .align(Align::Center)
                .radius(tile_radius)
                .hover_fill(hover(t))
                .pressed_fill(held(t))
                .animate(quick(t));
            if on {
                tile = tile.current().child(selection_mark(
                    mark_group.clone(),
                    el().absolute()
                        .left(0.0)
                        .top(0.0)
                        .right(0.0)
                        .bottom(0.0)
                        .radius(tile_radius)
                        .fill(selected_fill(t))
                        .yield_fill(Color::TRANSPARENT),
                ));
            }
            tile = tile.child(glyph).child(
                text(it.label)
                    .font_size(t.text.xs.size)
                    .weight(if on {
                        t.text.weight.semibold
                    } else {
                        t.text.weight.medium
                    })
                    .color(ink),
            );
            if let Some(cb) = &self.on_select {
                let f = Rc::clone(cb);
                let id = it.id;
                tile = tile.on_press_with(move |s, a| f(s, a, id.clone()));
            }
            pressable(t, tile, false)
        };

        let mut rail = card_frame(t, CardStyle::Sunken, col())
            .radius(rail_radius)
            .key(self.key.clone())
            .role(Role::Navigation)
            .label(self.label)
            .hover_group()
            .w(68.0)
            .shrink(0.0)
            .pad(RAIL_PAD)
            .gap(2.0)
            .align(Align::Center);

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
    ///
    /// The element is the size of the floating button alone: the actions hang above it, out of
    /// the layout, so opening them never moves the button. Each action rises out of the button,
    /// the farther ones from farther down, and they sink back into it together.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let fab_size = ButtonSize::Large;
        let gap = t.spacing.s2;
        let mut stack = col().key(self.key.clone()).align(Align::End);

        if self.open {
            let mut items = col()
                .key(format!("{}:items", self.key))
                .absolute()
                .right(0.0)
                .bottom(fab_size.height() + gap)
                .align(Align::End)
                .gap(6.0)
                .exit(Transition::fade(quick(t)).offset(0.0, gap).scale(0.92));
            let count = self.actions.len();
            for (i, act) in self.actions.into_iter().enumerate() {
                // The nearest action to the button rises the least.
                let rise = 8.0 * (count - i) as f32;
                let mut item_btn = Button::new(format!("{}:a:{}", self.key, act.id), act.label)
                    .variant(ButtonVariant::Outline)
                    .size(ButtonSize::Small)
                    .icon(act.icon);
                if let Some(cb) = &self.on_action {
                    let f = Rc::clone(cb);
                    let id = act.id;
                    item_btn = item_btn.on_press(move |s, a| f(s, a, id.clone()));
                }
                items = items.child(item_btn.build(cx).enter(reveal_slip(rise).scale(0.92)));
            }
            stack = stack.child(items);
        }

        let mut fab = IconButton::new(format!("{}:fab", self.key), "Quick actions", Builtin::Plus)
            .variant(ButtonVariant::Primary)
            .size(fab_size)
            .expanded(self.open)
            .turn(if self.open { 45.0 } else { 0.0 });
        if let Some(cb) = self.on_toggle {
            fab = fab.on_press(move |s, a| cb(s, a));
        }

        stack.child(fab.build(cx).radius(t.radii.pill))
    }
}

// ---------------------------------------------------------------------------
// 6. AnchorToc (Gliding Table of Contents)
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

    /// The entry for a heading of a Markdown document ([`weft_md::Markdown::headings`]): its
    /// id is the heading's key, so `on_select` can hand it to `Act::glide_into_view`, and its
    /// depth counts from `top` (the level of the document's highest headings, often 2).
    pub fn from_doc(heading: &weft_md::DocHeading, top: u8) -> TocHeading {
        TocHeading::new(
            heading.key.as_str(),
            heading.text.clone(),
            heading.level.saturating_sub(top) as usize,
        )
    }
}

/// Interactive document Table of Contents with
/// nested heading indentation and a crisp left active indicator bar.
pub struct AnchorToc<S> {
    key: Key,
    headings: Vec<TocHeading>,
    active: String,
    on_select: Option<Handler<S, String>>,
    label: Option<String>,
}

impl<S: 'static> AnchorToc<S> {
    /// What assistive tools call the list (`"On this page"`).
    pub fn label(mut self, words: impl Into<String>) -> Self {
        self.label = Some(words.into());
        self
    }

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
            label: None,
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
            .label(self.label.unwrap_or_else(|| "On this page".into()))
            .hover_group()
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
                .radius(t.radii.small)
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
            if let Some(cb) = &self.on_select {
                let f = Rc::clone(cb);
                let id = h.id;
                item = item.on_press_with(move |s, a| f(s, a, id.clone()));
            }
            list = list.child(pressable(t, item, false));
        }
        list
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pricing_tier_stores_monthly_and_annual_prices() {
        let tier = PricingTier::new("pro", "Pro", 29, 23, ["Unlimited projects"]).badge("Popular");
        assert_eq!(tier.monthly_price, 29);
        assert_eq!(tier.annual_price, 23);
        assert_eq!(tier.badge.as_deref(), Some("Popular"));
    }
}
