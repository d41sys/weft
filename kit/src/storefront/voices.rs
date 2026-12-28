//! What people say: one quote, a carousel of them, a wall that drifts, the score of reviews and
//! one review.

use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Color, Cx, El, Justify, Key, KeyEvent, Role, col, el, row, text, wrap_row,
};

use super::{caption, face, rule, share, stars, strong, words};
use crate::button::{Button, ButtonSize, ButtonVariant, IconButton};
use crate::card::{CardStyle, card_frame};
use crate::effects::frames;
use crate::fade::{Fade, FadeEdge};
use crate::look::{Handler, Press, Pressing, Travel, pressable, scaled, switch_in};
use crate::scroller::marquee_step;
use crate::tag::{Tag, TagSize};
use crate::typography::TypeSize;

/// What one person said.
#[derive(Clone, Debug, PartialEq)]
pub struct Quote {
    /// The words, without quote marks.
    pub body: String,
    /// Who said them.
    pub name: String,
    /// What they do, or where.
    pub role: String,
    /// Stars out of five, when they gave any.
    pub stars: Option<u8>,
}

impl Quote {
    /// `body` as said by `name`.
    pub fn new(body: impl Into<String>, name: impl Into<String>) -> Quote {
        Quote {
            body: body.into(),
            name: name.into(),
            role: String::new(),
            stars: None,
        }
    }

    /// What they do, or where.
    pub fn role(mut self, role: impl Into<String>) -> Self {
        self.role = role.into();
        self
    }

    /// The stars they gave, out of five.
    pub fn stars(mut self, n: u8) -> Self {
        self.stars = Some(n.min(5));
        self
    }
}

/// Who said it: the face, the name and the role.
fn byline<S>(cx: &Cx, q: &Quote) -> El<S> {
    let t = cx.theme();
    let mut who = col().min_w(0.0).child(strong(t, q.name.clone()));
    if !q.role.is_empty() {
        who = who.child(caption(t, q.role.clone()));
    }
    row()
        .align(Align::Center)
        .gap(t.spacing.s3)
        .child(face(cx, &q.name, 36.0))
        .child(who)
}

fn quote_body<S>(cx: &Cx, q: &Quote, size: TypeSize) -> El<S> {
    let t = cx.theme();
    let s = size.of(t);
    text(q.body.clone())
        .font_size(s.size)
        .line_height(s.line.max(s.size * 1.5).round())
        .color(t.colors.text_strong)
}

fn quote_card<S: 'static>(cx: &Cx, q: &Quote, size: TypeSize) -> El<S> {
    let t = cx.theme();
    let mut card = col()
        .role(Role::Group)
        .label(q.name.clone())
        .pad(t.spacing.s5)
        .gap(t.spacing.s4)
        .min_w(0.0);
    if let Some(n) = q.stars {
        card = card.child(stars(t, f32::from(n), 14.0));
    }
    card_frame(
        t,
        CardStyle::Raised,
        card.child(quote_body(cx, q, size)).child(byline(cx, q)),
    )
}

/// One quote with who said it, in a card.
pub struct QuoteCard {
    key: Key,
    quote: Quote,
    size: TypeSize,
}

impl QuoteCard {
    /// The card of `quote`.
    pub fn new(key: impl Into<Key>, quote: Quote) -> QuoteCard {
        QuoteCard {
            key: key.into(),
            quote,
            size: TypeSize::Md,
        }
    }

    /// The size of the quoted words.
    pub fn size(mut self, size: TypeSize) -> Self {
        self.size = size;
        self
    }

    /// Builds the card.
    pub fn build<S: 'static>(self, cx: &Cx) -> El<S> {
        quote_card(cx, &self.quote, self.size).key(self.key)
    }
}

/// The words of a [`QuoteCarousel`].
#[derive(Clone, Debug)]
pub struct QuoteCarouselLabels {
    /// The carousel's name ("What people say").
    pub name: String,
    /// The press back.
    pub previous: String,
    /// The press on.
    pub next: String,
}

/// One large quote at a time, with the faces of all who spoke under it to choose from. Left and
/// Right, Home and End move when the keyboard is in it.
pub struct QuoteCarousel<S> {
    key: Key,
    labels: QuoteCarouselLabels,
    quotes: Vec<Quote>,
    shown: usize,
    before: Option<usize>,
    on_change: Option<Handler<S, usize>>,
}

impl<S: 'static> QuoteCarousel<S> {
    /// The quotes, showing the one at `shown`.
    pub fn new(
        key: impl Into<Key>,
        labels: QuoteCarouselLabels,
        quotes: impl IntoIterator<Item = Quote>,
        shown: usize,
    ) -> QuoteCarousel<S> {
        QuoteCarousel {
            key: key.into(),
            labels,
            quotes: quotes.into_iter().collect(),
            shown,
            before: None,
            on_change: None,
        }
    }

    /// The one shown before this, so the new one comes in from the right side.
    pub fn previous(mut self, before: usize) -> Self {
        self.before = Some(before);
        self
    }

    /// Told the quote asked for.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, usize) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Builds the carousel.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let key = self.key.as_str().to_string();
        let count = self.quotes.len();
        let root = col()
            .key(self.key)
            .role(Role::Group)
            .label(self.labels.name)
            .w_full()
            .align(Align::Center)
            .gap(t.spacing.s4);
        if count == 0 {
            return root;
        }
        let at = self.shown.min(count - 1);
        let q = &self.quotes[at];
        let size = if cx.size().0 < 560.0 {
            TypeSize::Md
        } else {
            TypeSize::Lg
        };
        let mut said = col()
            .w_full()
            .align(Align::Center)
            .gap(t.spacing.s3)
            .live(weft::Live::Polite);
        if let Some(n) = q.stars {
            said = said.child(stars(t, f32::from(n), 16.0));
        }
        said = said
            .child(quote_body(cx, q, size).text_align(weft::TextAlign::Center))
            .child(
                col()
                    .align(Align::Center)
                    .child(strong(t, q.name.clone()))
                    .child(caption(t, q.role.clone())),
            );
        let travel = Travel::between(self.before, at);
        let change = self.on_change.clone();
        let step = |suffix: &str, label: String, glyph: Builtin, to: usize| {
            let change = change.clone();
            IconButton::new(format!("{key}:{suffix}"), label, glyph)
                .size(ButtonSize::Compact)
                .on_press(move |s, a| {
                    if let Some(f) = &change {
                        f(s, a, to);
                    }
                })
                .build(cx)
        };
        let mut faces = wrap_row().justify(Justify::Center).gap(t.spacing.s1);
        for (i, q) in self.quotes.iter().enumerate() {
            let on = i == at;
            let mut pick = row()
                .key(format!("{key}:face:{i}"))
                .role(Role::Tab)
                .label(q.name.clone())
                .selected(on)
                .pad(3.0)
                .radius(t.radii.pill)
                .border(
                    2.0,
                    if on {
                        t.colors.accent
                    } else {
                        t.colors.accent.with_alpha(0.0)
                    },
                )
                .hover_fill(crate::look::hover(t))
                .pressed_fill(crate::look::held(t))
                .child(face(cx, &q.name, 28.0))
                .press(t, Press::Compact);
            if let Some(f) = self.on_change.clone() {
                pick = pick.on_press_with(move |s, a| f(s, a, i));
            }
            faces = faces.child(pressable(t, pick, false));
        }
        let controls = row()
            .align(Align::Center)
            .gap(t.spacing.s2)
            .child(step(
                "previous",
                self.labels.previous,
                Builtin::ChevronLeft,
                (at + count - 1) % count,
            ))
            .child(faces)
            .child(step(
                "next",
                self.labels.next,
                Builtin::ChevronRight,
                (at + 1) % count,
            ));
        let slot = el()
            .w_full()
            .child(switch_in(format!("{key}:quote:{at}"), travel, t, said));
        let mut root = root.child(crate::look::eased_height(slot)).child(controls);
        if let Some(f) = self.on_change {
            root = root.on_key_with(move |s, a, ev: &KeyEvent| {
                let ahead = if a.rtl() { "ArrowLeft" } else { "ArrowRight" };
                let back = if a.rtl() { "ArrowRight" } else { "ArrowLeft" };
                let to = match ev.key.as_str() {
                    k if k == ahead => (at + 1) % count,
                    k if k == back => (at + count - 1) % count,
                    "Home" => 0,
                    "End" => count - 1,
                    _ => return false,
                };
                f(s, a, to);
                true
            });
        }
        root
    }
}

/// How far a [`QuoteWall`]'s columns have drifted, and whether the pointer is on the wall.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct QuoteWallModel {
    offsets: [f32; 3],
    hovered: bool,
}

impl QuoteWallModel {
    /// Whether the pointer is over the wall (it stands still then).
    pub fn is_hovered(&self) -> bool {
        self.hovered
    }
}

/// Columns of quotes that drift upward, each at its own pace, and stand still while the pointer
/// is on the wall or the keyboard is in it. Under reduced motion they stand still and scroll by
/// hand. One, two or three columns by the width.
pub struct QuoteWall<S> {
    key: Key,
    label: String,
    quotes: Vec<Quote>,
    model: QuoteWallModel,
    get: fn(&mut S) -> &mut QuoteWallModel,
    height: f32,
    width: Option<f32>,
    surface: Option<Color>,
}

impl<S: 'static> QuoteWall<S> {
    /// A wall named `label` of `quotes`, moving as `model` (found by `get`) says.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        quotes: impl IntoIterator<Item = Quote>,
        model: &QuoteWallModel,
        get: fn(&mut S) -> &mut QuoteWallModel,
    ) -> QuoteWall<S> {
        QuoteWall {
            key: key.into(),
            label: label.into(),
            quotes: quotes.into_iter().collect(),
            model: *model,
            get,
            height: 420.0,
            width: None,
            surface: None,
        }
    }

    /// The colour behind the wall, which its top and bottom dissolve into: the page's by
    /// default. On a card, give the card's.
    pub fn surface(mut self, color: Color) -> Self {
        self.surface = Some(color);
        self
    }

    /// The height of the wall, px.
    pub fn height(mut self, px: f32) -> Self {
        self.height = px.max(120.0);
        self
    }

    /// The width it has, px, which says how many columns: by default the window's.
    pub fn width(mut self, px: f32) -> Self {
        self.width = Some(px);
        self
    }

    /// Builds the wall.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let key = self.key.as_str().to_string();
        let width = self
            .width
            .or_else(|| cx.horizontal_viewport(&key).map(|v| v.1))
            .unwrap_or_else(|| (cx.size().0 - 96.0).min(720.0));
        let columns = if width < scaled(t, 440.0) {
            1
        } else if width < scaled(t, 660.0) {
            2
        } else {
            3
        };
        let gap = t.spacing.s3;
        let still = self.model.hovered || cx.focus_within(&key);
        let reduced = cx.reduced_motion();
        let mut wall = row().w_full().gap(gap).h(self.height);
        let mut periods = [0.0_f32; 3];
        for (c, period) in periods.iter_mut().enumerate().take(columns) {
            let track = format!("{key}:column:{c}");
            let mine: Vec<&Quote> = self.quotes.iter().skip(c).step_by(columns).collect();
            let stack = |prefix: &str, shift: f32| {
                let mut stack = col().gap(gap).translate(0.0, -shift);
                for (i, q) in mine.iter().enumerate() {
                    stack = stack
                        .child(quote_card(cx, q, TypeSize::Sm).key(format!("{track}:{prefix}{i}")));
                }
                stack
            };
            *period = cx
                .scroll(&track)
                .map(|s| (s.content.h + gap) / 2.0)
                .unwrap_or(0.0);
            let offset = if reduced { 0.0 } else { self.model.offsets[c] };
            let mut both = col().gap(gap).child(stack("card", offset));
            if !reduced && !mine.is_empty() {
                both = both.child(stack("copy", offset).a11y_hidden(true));
            }
            wall = wall.child(
                col()
                    .key(track.as_str())
                    .w(0.0)
                    .grow(1.0)
                    .min_w(0.0)
                    .h(self.height)
                    .scroll_y()
                    .hide_bar_y()
                    .child(both),
            );
        }
        let get = self.get;
        let depth = scaled(t, 40.0);
        let base = self.surface.unwrap_or(t.colors.page);
        let root = el()
            .key(self.key)
            .role(Role::Group)
            .label(self.label)
            .w_full()
            .clip()
            .on_hover(move |s, over| get(s).hovered = over)
            .child(wall)
            .child(Fade::new(FadeEdge::Top).size(depth).base(base).build(cx))
            .child(Fade::new(FadeEdge::Bottom).size(depth).base(base).build(cx));
        frames(root, cx, !still && periods[0] > 0.0, move |s, dt| {
            let model = get(s);
            // Pixels a second, a little different in each column.
            for (c, speed) in [18.0, 26.0, 14.0].into_iter().enumerate() {
                if periods[c] > 0.0 {
                    model.offsets[c] = marquee_step(model.offsets[c], dt, speed, periods[c]);
                }
            }
        })
    }
}

/// The mean of the counts of one to five stars (`counts[0]` is one star), 0 with no reviews.
pub fn review_average(counts: [u32; 5]) -> f64 {
    let total: u64 = counts.iter().map(|&n| u64::from(n)).sum();
    if total == 0 {
        return 0.0;
    }
    let sum: u64 = counts
        .iter()
        .zip(1u64..)
        .map(|(&n, stars)| u64::from(n) * stars)
        .sum();
    sum as f64 / total as f64
}

/// The words of a [`ReviewScore`].
#[derive(Clone, Debug)]
pub struct ReviewScoreLabels {
    /// What is scored ("Customer rating").
    pub name: String,
    /// How many reviews there are, as the app writes it ("1,284 reviews").
    pub total: String,
    /// The name of each row, one star first ("1 star" to "5 stars").
    pub rows: [String; 5],
}

/// The average of the reviews, its stars, and a bar for each number of stars. With
/// [`ReviewScore::on_pick`] a bar is pressed to show only those reviews.
pub struct ReviewScore<S> {
    key: Key,
    labels: ReviewScoreLabels,
    counts: [u32; 5],
    picked: Option<u8>,
    on_pick: Option<Handler<S, Option<u8>>>,
}

impl<S: 'static> ReviewScore<S> {
    /// The score of `counts`, one star first.
    pub fn new(key: impl Into<Key>, labels: ReviewScoreLabels, counts: [u32; 5]) -> ReviewScore<S> {
        ReviewScore {
            key: key.into(),
            labels,
            counts,
            picked: None,
            on_pick: None,
        }
    }

    /// The number of stars whose reviews are shown.
    pub fn picked(mut self, stars: Option<u8>) -> Self {
        self.picked = stars;
        self
    }

    /// Told the number of stars pressed, `None` when the picked one is pressed again.
    pub fn on_pick(mut self, f: impl Fn(&mut S, &mut Act, Option<u8>) + 'static) -> Self {
        self.on_pick = Some(Rc::new(f));
        self
    }

    /// Builds the score.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str().to_string();
        let average = review_average(self.counts);
        let total: f64 = self.counts.iter().map(|&n| f64::from(n)).sum();
        let shown = cx.number(average, 1);
        let head = col()
            .gap(t.spacing.s1)
            .shrink(0.0)
            .role(Role::Text)
            .label(format!("{shown}, {}", self.labels.total))
            .child(
                text(shown)
                    .font_size(scaled(t, 40.0))
                    .line_height(scaled(t, 46.0))
                    .weight(t.text.weight.semibold)
                    .color(c.text_strong)
                    .tabular_nums()
                    .a11y_hidden(true),
            )
            .child(stars(t, average as f32, 16.0))
            .child(caption(t, self.labels.total).a11y_hidden(true));
        let mut bars = col().w(scaled(t, 200.0)).grow(1.0).gap(2.0);
        for stars_count in (1..=5u8).rev() {
            let i = usize::from(stars_count - 1);
            let part = share(f64::from(self.counts[i]), total);
            let on = self.picked == Some(stars_count);
            let percent = format!("{}%", cx.number(f64::from(part) * 100.0, 0));
            let mut line = row()
                .key(format!("{key}:row:{stars_count}"))
                .align(Align::Center)
                .gap(t.spacing.s2)
                .h(24.0)
                .pad_xy(t.spacing.s2, 0.0)
                .radius(t.radii.small)
                .label(self.labels.rows[i].clone())
                .value_text(percent.clone())
                .child(
                    caption(t, stars_count.to_string())
                        .w(scaled(t, 8.0))
                        .tabular_nums()
                        .a11y_hidden(true),
                )
                .child(
                    el().grow(1.0)
                        .h(6.0)
                        .radius(t.radii.pill)
                        .fill(c.line)
                        .child(
                            el().w_frac(part)
                                .h(6.0)
                                .radius(t.radii.pill)
                                .fill(c.warning)
                                .key(format!("{key}:fill:{stars_count}"))
                                .animate(crate::look::gentle(t)),
                        ),
                )
                .child(
                    row()
                        .w(scaled(t, 34.0))
                        .justify(Justify::End)
                        .a11y_hidden(true)
                        .child(caption(t, percent).tabular_nums()),
                );
            if let Some(f) = self.on_pick.clone() {
                let next = (!on).then_some(stars_count);
                line = line
                    .role(Role::Button)
                    .checked(on)
                    .animate(crate::look::quick(t))
                    .hover_fill(if on {
                        crate::look::hover_selected(t)
                    } else {
                        crate::look::hover(t)
                    })
                    .pressed_fill(crate::look::held(t))
                    .on_press_with(move |s, a| f(s, a, next));
                line = pressable(t, line, false);
                if on {
                    line = line.fill(crate::look::selected_fill(t));
                }
            } else {
                line = line.role(Role::Text);
            }
            bars = bars.child(line);
        }
        wrap_row()
            .key(self.key)
            .role(Role::Group)
            .label(self.labels.name)
            .w_full()
            .gap(t.spacing.s5)
            .align(Align::Center)
            .child(head)
            .child(bars)
    }
}

/// The words of a [`ReviewCard`].
#[derive(Clone, Debug)]
pub struct ReviewCardLabels {
    /// What the stars say ("4 out of 5 stars").
    pub stars: String,
    /// The mark of a buyer the shop knows ("Verified buyer"), shown when the review is.
    pub verified: String,
    /// The press that says the review helped ("Helpful").
    pub helpful: String,
}

/// One review: who, when, the stars, a title, the words, and how many found it helpful.
pub struct ReviewCard<S> {
    key: Key,
    labels: ReviewCardLabels,
    name: String,
    when: String,
    stars: u8,
    title: String,
    body: String,
    verified: bool,
    helpful: u32,
    voted: bool,
    on_helpful: Option<Handler<S, bool>>,
}

impl<S: 'static> ReviewCard<S> {
    /// The review by `name` with `stars` of five.
    pub fn new(
        key: impl Into<Key>,
        labels: ReviewCardLabels,
        name: impl Into<String>,
        stars: u8,
        body: impl Into<String>,
    ) -> ReviewCard<S> {
        ReviewCard {
            key: key.into(),
            labels,
            name: name.into(),
            when: String::new(),
            stars: stars.min(5),
            title: String::new(),
            body: body.into(),
            verified: false,
            helpful: 0,
            voted: false,
            on_helpful: None,
        }
    }

    /// When it was written, in the app's words.
    pub fn when(mut self, when: impl Into<String>) -> Self {
        self.when = when.into();
        self
    }

    /// Its headline.
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }

    /// Whether the shop knows the writer bought it.
    pub fn verified(mut self, on: bool) -> Self {
        self.verified = on;
        self
    }

    /// How many found it helpful, and whether this person is one of them.
    pub fn helpful(mut self, count: u32, mine: bool) -> Self {
        self.helpful = count;
        self.voted = mine;
        self
    }

    /// Told whether this person now finds it helpful.
    pub fn on_helpful(mut self, f: impl Fn(&mut S, &mut Act, bool) + 'static) -> Self {
        self.on_helpful = Some(Rc::new(f));
        self
    }

    /// Builds the review.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let key = self.key.as_str().to_string();
        let mut who = col()
            .min_w(0.0)
            .grow(1.0)
            .child(strong(t, self.name.clone()));
        if !self.when.is_empty() {
            who = who.child(caption(t, self.when));
        }
        let mut head = row()
            .align(Align::Center)
            .gap(t.spacing.s3)
            .child(face(cx, &self.name, 36.0))
            .child(who);
        if self.verified {
            head = head.child(
                Tag::new(self.labels.verified)
                    .size(TagSize::Small)
                    .icon(Builtin::Check)
                    .tone(crate::choice::Tone::Success)
                    .build(cx),
            );
        }
        let mut card = col()
            .key(self.key)
            .role(Role::Group)
            .label(self.name)
            .w_full()
            .pad(t.spacing.s4)
            .gap(t.spacing.s3)
            .child(head)
            .child(
                row()
                    .role(Role::Image)
                    .label(self.labels.stars)
                    .child(stars(t, f32::from(self.stars), 14.0)),
            );
        if !self.title.is_empty() {
            card = card.child(strong(t, self.title));
        }
        card = card.child(words(t, self.body, t.colors.text_body));
        if let Some(f) = self.on_helpful {
            let voted = self.voted;
            card = card.child(rule(t)).child(
                row().child(
                    Button::new(
                        format!("{key}:helpful"),
                        format!(
                            "{} ({})",
                            self.labels.helpful,
                            cx.number(f64::from(self.helpful), 0)
                        ),
                    )
                    .variant(ButtonVariant::Ghost)
                    .size(ButtonSize::Compact)
                    .icon(Builtin::ThumbsUp)
                    .selected(voted)
                    .on_press(move |s, a| f(s, a, !voted))
                    .build(cx),
                ),
            );
        }
        card_frame(t, CardStyle::Raised, card)
    }
}
