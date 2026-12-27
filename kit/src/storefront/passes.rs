//! Things torn off a roll: a coupon, a gift card, a ticket with its stub and a boarding pass.

use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Color, ColorExt, Cx, El, Family, Justify, Key, Role, col, el, icon, row,
    text, wrap_row,
};

use super::{caption, painted_width, strong, title, words};
use crate::button::CopyButton;
use crate::card::{CardStyle, card_frame};
use crate::codes::{Barcode, QrCode};
use crate::look::{Action, scaled};

/// A line across a pass where it tears off, with a bite out of each end in the colour of what
/// the pass lies on.
fn tear<S>(t: &weft::Theme, ground: Color) -> El<S> {
    // Half of a disc: the half past the pass's edge is cut off, so the edge is bitten into
    // and nothing sticks out of it.
    let bite = |left: bool| {
        let disc = el()
            .absolute()
            .top(0.0)
            .size(18.0, 18.0)
            .radius(9.0)
            .fill(ground)
            .border(1.0, t.colors.line);
        let half = el().absolute().top(-9.0).size(10.0, 18.0).clip();
        if left {
            half.left(-1.0).child(disc.left(-9.0))
        } else {
            half.right(-1.0).child(disc.right(-9.0))
        }
    };
    let mut dashes = row().w_full().h(1.0).gap(4.0).pad_xy(14.0, 0.0).clip();
    for _ in 0..48 {
        dashes = dashes.child(el().w(5.0).h(1.0).shrink(0.0).fill(t.colors.line_strong));
    }
    el().w_full()
        .h(1.0)
        .a11y_hidden(true)
        .child(dashes)
        .child(bite(true))
        .child(bite(false))
}

/// The words of a [`Coupon`].
#[derive(Clone, Debug)]
pub struct CouponLabels {
    /// The press that copies the code ("Copy code").
    pub copy: String,
}

/// A coupon: what it takes off, when it ends, and its code with a press to copy it.
pub struct Coupon<S> {
    key: Key,
    labels: CouponLabels,
    value: String,
    heading: String,
    code: String,
    terms: String,
    copied: bool,
    ground: Option<Color>,
    on_copy: Option<Action<S>>,
}

impl<S: 'static> Coupon<S> {
    /// The coupon worth `value` (as written, "20%"), for `heading`, with `code`.
    pub fn new(
        key: impl Into<Key>,
        labels: CouponLabels,
        value: impl Into<String>,
        heading: impl Into<String>,
        code: impl Into<String>,
    ) -> Coupon<S> {
        Coupon {
            key: key.into(),
            labels,
            value: value.into(),
            heading: heading.into(),
            code: code.into(),
            terms: String::new(),
            copied: false,
            ground: None,
            on_copy: None,
        }
    }

    /// When it ends and what it needs.
    pub fn terms(mut self, words: impl Into<String>) -> Self {
        self.terms = words.into();
        self
    }

    /// Whether the code was just copied.
    pub fn copied(mut self, on: bool) -> Self {
        self.copied = on;
        self
    }

    /// The colour of what the coupon lies on, for its bites (the page's by default).
    pub fn ground(mut self, color: Color) -> Self {
        self.ground = Some(color);
        self
    }

    /// Runs when the code is copied.
    pub fn on_copy(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_copy = Some(Rc::new(f));
        self
    }

    /// Builds the coupon.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str().to_string();
        let ground = self.ground.unwrap_or(c.page);
        let mut copy = CopyButton::new(
            format!("{key}:copy"),
            self.labels.copy,
            self.code.clone(),
            self.copied,
        );
        if let Some(f) = self.on_copy {
            copy = copy.on_copy(move |s, a| f(s, a));
        }
        let top = row()
            .w_full()
            .align(Align::Center)
            .gap(t.spacing.s4)
            .pad(t.spacing.s4)
            .child(
                text(self.value.clone())
                    .font_size(scaled(t, 30.0))
                    .line_height(scaled(t, 36.0))
                    .weight(t.text.weight.bold)
                    .color(c.accent)
                    .shrink(0.0),
            )
            .child(
                col()
                    .grow(1.0)
                    .min_w(0.0)
                    .child(strong(t, self.heading.clone()))
                    .child(caption(t, self.terms)),
            );
        let foot = row()
            .w_full()
            .align(Align::Center)
            .justify(Justify::SpaceBetween)
            .gap(t.spacing.s3)
            .pad_xy(t.spacing.s4, t.spacing.s3)
            .child(
                words(t, self.code, c.text_strong)
                    .family(Family::Mono)
                    .weight(t.text.weight.semibold),
            )
            .child(copy.build(cx));
        card_frame(
            t,
            CardStyle::Raised,
            col()
                .key(self.key)
                .role(Role::Group)
                .label(format!("{} {}", self.value, self.heading))
                .w_full()
                .max_w(scaled(t, 380.0))
                .child(top)
                .child(tear(t, ground))
                .child(foot),
        )
    }
}

/// A gift card: the sum on a painted card, whom it is for, and its code.
pub struct GiftCard {
    key: Key,
    heading: String,
    value: String,
    message: String,
    code: String,
    width: f32,
}

impl GiftCard {
    /// The card called `heading` ("Gift card"), worth `value` (as written).
    pub fn new(
        key: impl Into<Key>,
        heading: impl Into<String>,
        value: impl Into<String>,
    ) -> GiftCard {
        GiftCard {
            key: key.into(),
            heading: heading.into(),
            value: value.into(),
            message: String::new(),
            code: String::new(),
            width: 320.0,
        }
    }

    /// Whom it is for, or what the giver wrote.
    pub fn message(mut self, words: impl Into<String>) -> Self {
        self.message = words.into();
        self
    }

    /// Its code.
    pub fn code(mut self, code: impl Into<String>) -> Self {
        self.code = code.into();
        self
    }

    /// Its width, px.
    pub fn width(mut self, px: f32) -> Self {
        self.width = px.clamp(200.0, 480.0);
        self
    }

    /// Builds the card.
    pub fn build<S: 'static>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let w = painted_width(cx, self.width);
        let h = (w / 1.6).round();
        let ink = Color::WHITE;
        let line = |s: String, px: f32| {
            text(s)
                .font_size(px)
                .line_height((px * 1.35).round())
                .color(ink)
                .max_lines(1)
        };
        // Two soft circles off the corner: the ribbon's loops.
        let loop_of = |right: f32, top: f32, side: f32| {
            el().absolute()
                .right(right)
                .top(top)
                .size(side, side)
                .radius(side / 2.0)
                .border(14.0, ink.with_alpha(0.14))
                .a11y_hidden(true)
        };
        col()
            .key(self.key)
            .role(Role::Group)
            .label(format!("{} {}", self.heading, self.value))
            .w(w)
            .min_h(h)
            .shrink(0.0)
            .radius(t.radii.large)
            .clip()
            .linear_gradient(
                135.0,
                [(0.0, Color::hex(0x6D28D9)), (1.0, Color::hex(0xBE185D))],
            )
            .pad(t.spacing.s5)
            .justify(Justify::SpaceBetween)
            .child(loop_of(-30.0, -40.0, w * 0.4))
            .child(loop_of(w * 0.18, -60.0, w * 0.3))
            .child(
                row()
                    .align(Align::Center)
                    .gap(t.spacing.s2)
                    .child(icon(Builtin::Gift).size(20.0).color(ink).el())
                    .child(line(self.heading, t.text.md.size).weight(t.text.weight.semibold)),
            )
            .child(
                col()
                    .child(line(self.value, scaled(t, 34.0)).weight(t.text.weight.bold))
                    .child(line(self.message, t.text.sm.size))
                    .child(
                        line(self.code, t.text.xs.size)
                            .family(Family::Mono)
                            .color(ink.with_alpha(0.8)),
                    ),
            )
    }
}

/// A pair of a ticket or a pass: a small word over its value.
#[derive(Clone, Debug)]
pub struct PassField {
    /// What it is ("Seat").
    pub label: String,
    /// Its value.
    pub value: String,
}

impl PassField {
    /// `value` of `label`.
    pub fn new(label: impl Into<String>, value: impl Into<String>) -> PassField {
        PassField {
            label: label.into(),
            value: value.into(),
        }
    }
}

fn fields<S>(t: &weft::Theme, list: Vec<PassField>) -> El<S> {
    let mut out = wrap_row().w_full().gap(t.spacing.s4).line_gap(t.spacing.s3);
    for f in list {
        out = out.child(
            col()
                .role(Role::Text)
                .label(format!("{}: {}", f.label, f.value))
                .min_w(scaled(t, 56.0))
                .grow(1.0)
                .child(caption(t, f.label).a11y_hidden(true))
                .child(strong(t, f.value).tabular_nums().a11y_hidden(true)),
        );
    }
    out
}

/// A ticket to an event: what and where, the seat, and a stub with its code under the tear.
pub struct TicketStub {
    key: Key,
    event: String,
    venue: String,
    when: String,
    fields: Vec<PassField>,
    code: Option<(String, String)>,
    ground: Option<Color>,
}

impl TicketStub {
    /// The ticket to `event` at `venue`, `when` (as written).
    pub fn new(
        key: impl Into<Key>,
        event: impl Into<String>,
        venue: impl Into<String>,
        when: impl Into<String>,
    ) -> TicketStub {
        TicketStub {
            key: key.into(),
            event: event.into(),
            venue: venue.into(),
            when: when.into(),
            fields: Vec::new(),
            code: None,
            ground: None,
        }
    }

    /// The seat, the row, the door.
    pub fn fields(mut self, fields: impl IntoIterator<Item = PassField>) -> Self {
        self.fields = fields.into_iter().collect();
        self
    }

    /// The code on the stub, and its name for tools.
    pub fn code(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.code = Some((name.into(), value.into()));
        self
    }

    /// The colour of what the ticket lies on, for its bites (the page's by default).
    pub fn ground(mut self, color: Color) -> Self {
        self.ground = Some(color);
        self
    }

    /// Builds the ticket.
    pub fn build<S: 'static>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str().to_string();
        let ground = self.ground.unwrap_or(c.page);
        let mut ticket = col()
            .key(self.key)
            .role(Role::Group)
            .label(self.event.clone())
            .w_full()
            .max_w(scaled(t, 340.0))
            .child(
                col()
                    .pad(t.spacing.s5)
                    .gap(t.spacing.s4)
                    .child(
                        col()
                            .child(caption(t, self.when).color(c.accent))
                            .child(title(t, self.event))
                            .child(words(t, self.venue, c.text_muted)),
                    )
                    .child(fields(t, self.fields)),
            );
        if let Some((name, value)) = self.code {
            ticket = ticket.child(tear(t, ground)).child(
                row().justify(Justify::Center).pad(t.spacing.s4).child(
                    QrCode::new(format!("{key}:code"), name, value)
                        .size(scaled(t, 128.0))
                        .build(cx),
                ),
            );
        }
        card_frame(t, CardStyle::Raised, ticket)
    }
}

/// A boarding pass: from where to where, the gate, the seat and the time, and the bars to scan.
pub struct BoardingPass {
    key: Key,
    carrier: String,
    from: (String, String),
    to: (String, String),
    fields: Vec<PassField>,
    code: Option<(String, String)>,
    ground: Option<Color>,
}

impl BoardingPass {
    /// The pass of `carrier` from one place to another, each as its short code and its name.
    pub fn new(
        key: impl Into<Key>,
        carrier: impl Into<String>,
        from: (impl Into<String>, impl Into<String>),
        to: (impl Into<String>, impl Into<String>),
    ) -> BoardingPass {
        BoardingPass {
            key: key.into(),
            carrier: carrier.into(),
            from: (from.0.into(), from.1.into()),
            to: (to.0.into(), to.1.into()),
            fields: Vec::new(),
            code: None,
            ground: None,
        }
    }

    /// The flight, gate, seat and times.
    pub fn fields(mut self, fields: impl IntoIterator<Item = PassField>) -> Self {
        self.fields = fields.into_iter().collect();
        self
    }

    /// The bars to scan, and their name for tools.
    pub fn code(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.code = Some((name.into(), value.into()));
        self
    }

    /// The colour of what the pass lies on, for its bites (the page's by default).
    pub fn ground(mut self, color: Color) -> Self {
        self.ground = Some(color);
        self
    }

    /// Builds the pass.
    pub fn build<S: 'static>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str().to_string();
        let ground = self.ground.unwrap_or(c.page);
        let place = |(short, name): (String, String), end: bool| {
            col()
                .role(Role::Text)
                .label(format!("{short} {name}"))
                .min_w(0.0)
                .align(if end { Align::End } else { Align::Start })
                .child(
                    text(short)
                        .font_size(scaled(t, 32.0))
                        .line_height(scaled(t, 38.0))
                        .weight(t.text.weight.semibold)
                        .color(c.text_strong)
                        .a11y_hidden(true),
                )
                .child(caption(t, name).max_lines(1).a11y_hidden(true))
        };
        let way = row()
            .grow(1.0)
            .align(Align::Center)
            .gap(t.spacing.s2)
            .a11y_hidden(true)
            .child(el().grow(1.0).h(1.0).fill(c.line_strong))
            .child(
                icon(Builtin::ArrowRight)
                    .size(18.0)
                    .color(c.accent)
                    .el()
                    .mirror_rtl(),
            )
            .child(el().grow(1.0).h(1.0).fill(c.line_strong));
        let mut pass = col()
            .key(self.key)
            .role(Role::Group)
            .label(format!("{} {} {}", self.carrier, self.from.0, self.to.0))
            .w_full()
            .max_w(scaled(t, 420.0))
            .child(
                col()
                    .pad(t.spacing.s5)
                    .gap(t.spacing.s4)
                    .child(strong(t, self.carrier).color(c.accent))
                    .child(
                        row()
                            .align(Align::Center)
                            .gap(t.spacing.s3)
                            .child(place(self.from, false))
                            .child(way)
                            .child(place(self.to, true)),
                    )
                    .child(fields(t, self.fields)),
            );
        if let Some((name, value)) = self.code {
            pass = pass.child(tear(t, ground)).child(
                row().justify(Justify::Center).pad(t.spacing.s4).child(
                    Barcode::new(format!("{key}:code"), name, value)
                        .height(52.0)
                        .module(1.5)
                        .text(false)
                        .build(cx),
                ),
            );
        }
        card_frame(t, CardStyle::Raised, pass)
    }
}
