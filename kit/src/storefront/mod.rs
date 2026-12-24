//! What a shop, a product page, a site and an assistant need: quotes and reviews, product
//! cards, carts and receipts, payment and tickets, page blocks, and the small parts of an
//! assistant's answer.
//!
//! Every word comes from the app, and every part folds on a narrow width.

mod ai;
mod checkout;
mod page;
mod passes;
mod shop;
mod voices;

pub use ai::{
    AgentStep, AgentStepLabels, AgentSteps, AnswerActions, AnswerLabels, ApprovalCard,
    ApprovalLabels, DiffFile, DiffSummary, DiffSummaryLabels, PromptSuggestions, RunStep,
    SourceLink, SourceStack, Verdict,
};
pub use checkout::{
    CardBrand, CardFace, CheckoutLabels, CheckoutStep, CheckoutSteps, OrderStage, OrderTracker,
    PayMethod, PaymentCard, PaymentCardLabels, PaymentMethods, Receipt, ReceiptLine, card_groups,
};
pub use page::{
    ActivityEntry, ActivityFeed, AnnouncementBar, AnnouncementLabels, ChecklistItem,
    ChecklistLabels, FaqBlock, FaqEntry, InviteBlock, InviteLabels, Invitee, Metric, MetricGrid,
    NewsletterForm, NewsletterLabels, NewsletterState, OnboardingChecklist, ProfileHeader,
    ProfileStat, SiteStep, StatFigure, StatsBand, StepsBlock, TeamGrid, TeamPerson,
    looks_like_email,
};
pub use passes::{BoardingPass, Coupon, CouponLabels, GiftCard, PassField, TicketStub};
pub use shop::{
    CartLine, CartList, CartListLabels, Money, OrderRow, OrderSummary, PlanCard, PlanLabels,
    ProductCard, ProductCardLabels, ProductColor, ProductGallery, ProductGalleryLabels,
    ProductGalleryModel, StockLabels, StockLevel,
};
pub use voices::{
    Quote, QuoteCard, QuoteCarousel, QuoteCarouselLabels, QuoteWall, QuoteWallModel, ReviewCard,
    ReviewCardLabels, ReviewScore, ReviewScoreLabels, review_average,
};

use weft::{Color, Cx, El, Join, Path, Rect, Theme, col, el, path, row, text};

use crate::avatar::Avatar;
use crate::look::{scaled, text_scale};
use crate::persona::derive_initials;

/// Words of one line, or as many as it takes, in the small text.
fn words<S>(t: &Theme, s: impl Into<String>, ink: Color) -> El<S> {
    text(s.into())
        .font_size(t.text.sm.size)
        .line_height(t.text.sm.line)
        .color(ink)
}

/// The smallest words: captions, times, hints.
fn caption<S>(t: &Theme, s: impl Into<String>) -> El<S> {
    text(s.into())
        .font_size(t.text.xs.size)
        .line_height(t.text.xs.line)
        .color(t.colors.text_muted)
}

/// A name or a heading in the body size.
fn strong<S>(t: &Theme, s: impl Into<String>) -> El<S> {
    words(t, s, t.colors.text_strong).weight(t.text.weight.semibold)
}

/// The title of a block.
fn title<S>(t: &Theme, s: impl Into<String>) -> El<S> {
    text(s.into())
        .role(weft::Role::Heading)
        .font_size(t.text.lg.size)
        .line_height(t.text.lg.line)
        .weight(t.text.weight.semibold)
        .color(t.colors.text_strong)
}

/// The face of a person named `name`, `size` px at the theme's usual text size: it grows with
/// the text, so the initials keep their room.
fn face<S>(cx: &Cx, name: &str, size: f32) -> El<S> {
    Avatar::new(name, derive_initials(name))
        .size(scaled(cx.theme(), size))
        .build(cx)
}

/// The width of a painted thing made for `px` (a plastic card, a receipt): it grows with the
/// text, up to half as much again, and never past what the window leaves it.
fn painted_width(cx: &Cx, px: f32) -> f32 {
    let grow = text_scale(cx.theme()).min(1.5);
    (px * grow).min((cx.size().0 - 96.0).max(200.0))
}

/// Five stars, `value` of them filled (a part of one too), each `size` px.
fn stars<S>(t: &Theme, value: f32, size: f32) -> El<S> {
    let value = if value.is_finite() {
        value.clamp(0.0, 5.0)
    } else {
        0.0
    };
    let gap = 2.0;
    let five = |ink: Color, filled: bool| {
        let mut line = row().gap(gap).shrink(0.0);
        for _ in 0..5 {
            let mut star = path(crate::showcase::star_path())
                .view_box(Rect::new(0.0, 0.0, 24.0, 24.0))
                .size(size, size)
                .shrink(0.0)
                .path_stroke(ink, 1.0)
                .stroke_join(Join::Round);
            if filled {
                star = star.path_fill(ink);
            }
            line = line.child(star);
        }
        line
    };
    let width = size * 5.0 + gap * 4.0;
    // Whole stars and their gaps, then the share of the next.
    let lit = value.floor() * (size + gap) + value.fract() * size;
    el().w(width)
        .h(size)
        .shrink(0.0)
        .a11y_hidden(true)
        .child(five(t.colors.line_strong, false))
        .child(
            col()
                .absolute()
                .start(0.0)
                .top(0.0)
                .w(lit)
                .h(size)
                .clip()
                .child(five(t.colors.warning, true)),
        )
}

/// A thin line across.
fn rule<S>(t: &Theme) -> El<S> {
    el().w_full().h(1.0).shrink(0.0).fill(t.colors.line)
}

/// The part of `n` in `of`, 0 to 1; 0 when there is nothing to share.
fn share(n: f64, of: f64) -> f32 {
    if n.is_finite() && of.is_finite() && of > 0.0 {
        (n / of).clamp(0.0, 1.0) as f32
    } else {
        0.0
    }
}

/// A key path `d` of a path part: a line chart of nothing, a plane, a torn edge.
fn outline(points: &[(f32, f32)], close: bool) -> Path {
    let mut p = Path::new();
    for (i, (x, y)) in points.iter().enumerate() {
        let at = weft::Point::new(*x, *y);
        if i == 0 {
            p.move_to(at);
        } else {
            p.line_to(at);
        }
    }
    if close {
        p.close();
    }
    p
}
