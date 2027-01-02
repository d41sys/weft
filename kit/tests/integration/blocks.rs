//! The composed blocks and panels with no window: what they say, what a press or a key does in
//! them, and how they lay out words and items that do not fit on one line.

use crate::common;

use std::rc::Rc;

use common::{focused, key, rect};
use serde_json::Value;
use weft::{Align, Builtin, Cx, Direction, El, Formats, Mods, Point, Runtime, col};
use weft_kit::{
    AnchorToc, BillingCycle, CommentEntry, CommentThread, CommentThreadLabels, ConfirmButton,
    ContextMeter, ContextSegment, Currency, CurrencyInput, DashboardBlock, DashboardKpi, DeckSlide,
    EmojiCategory, EmojiPicker, FooterBlock, FooterColumn, LineSeries, List, ListItem,
    PaymentMethodCard, PhotoViewer, PhotoViewerItem, PhotoViewerLabels, PieSlice, PricingTable,
    PricingTableLabels, PricingTier, QueryBuilder, QueryCombinator, QueryRule, Rating, RollStyle,
    RollingText, SavedCard, Scrubber, ScrubberBlock, ScrubberModel, ScrubberTrack,
    SettingsPageBlock, SettingsTab, ShowcaseStep, SlideDeckPreview, SplitShowcase, StatusState,
    TestCaseEntry, TestCaseStatus, TestResultsPanel, TocHeading, TokenDay, TokenModel,
    TokenUsageChart, Tone, UsageQuota,
};

/// Every text in the window.
fn texts<S: 'static>(rt: &mut Runtime<S>) -> Vec<String> {
    fn walk(v: &Value, out: &mut Vec<String>) {
        match v {
            Value::Object(m) => {
                if let Some(Value::String(t)) = m.get("text") {
                    out.push(t.clone());
                }
                m.values().for_each(|v| walk(v, out));
            }
            Value::Array(a) => a.iter().for_each(|v| walk(v, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    walk(&rt.tree(), &mut out);
    out
}

fn says<S: 'static>(rt: &mut Runtime<S>, words: &str) -> bool {
    texts(rt).iter().any(|t| t == words)
}

fn run<S: 'static>(state: S, view: fn(&S, &Cx) -> El<S>, size: (f32, f32)) -> Runtime<S> {
    let mut rt = Runtime::new(state, view, size, 1.0, false);
    settle(&mut rt);
    rt
}

fn settle<S: 'static>(rt: &mut Runtime<S>) {
    rt.frame();
    for _ in 0..60 {
        rt.advance(1.0 / 30.0);
        rt.frame();
    }
}

// ---- ConfirmButton ----

#[derive(Default)]
struct Asked {
    armed: bool,
    confirmed: u32,
}

fn asked_view(s: &Asked, cx: &Cx) -> El<Asked> {
    col().pad(20.0).align(Align::Start).child(
        ConfirmButton::new("rm", "Delete", "Really?", s.armed)
            .on_arm(|s: &mut Asked, _| s.armed = true)
            .on_cancel(|s: &mut Asked, _| s.armed = false)
            .on_confirm(|s: &mut Asked, _| {
                s.armed = false;
                s.confirmed += 1;
            })
            .build(cx),
    )
}

#[test]
fn a_double_click_on_a_confirm_button_only_asks() {
    let mut rt = run(Asked::default(), asked_view, (400.0, 200.0));
    let r = rect(&mut rt, "rm");
    let (x, y) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
    rt.press_at_with(x, y, 1, Mods::default());
    rt.frame();
    assert!(
        rect(&mut rt, "rm:confirm").contains(Point::new(x, y)),
        "the question stands under the pointer"
    );
    for clicks in 2..=3 {
        rt.press_at_with(x, y, clicks, Mods::default());
        rt.frame();
    }
    assert!(rt.state().armed, "it still asks");
    assert_eq!(rt.state().confirmed, 0);
    rt.press_at_with(x, y, 1, Mods::default());
    rt.frame();
    assert_eq!(rt.state().confirmed, 1, "a click of its own answers");
}

#[test]
fn the_keyboard_answers_a_confirm_button_and_comes_back_to_it() {
    let mut rt = run(Asked::default(), asked_view, (400.0, 200.0));
    rt.focus("rm");
    assert!(key(&mut rt, "Enter"));
    rt.frame();
    assert!(rt.state().armed);
    assert_eq!(focused(&rt), "rm:cancel", "Enter again does no harm");
    assert!(key(&mut rt, "Escape"));
    rt.frame();
    assert!(!rt.state().armed);
    assert_eq!(focused(&rt), "rm");

    assert!(key(&mut rt, "Enter"));
    rt.frame();
    rt.focus("rm:confirm");
    assert!(key(&mut rt, "Enter"));
    rt.frame();
    assert_eq!(rt.state().confirmed, 1);
    assert_eq!(focused(&rt), "rm");
}

// ---- Scrubber ----

struct Player {
    at: f64,
    model: ScrubberModel,
    bound: bool,
}

fn player_view(s: &Player, cx: &Cx) -> El<Player> {
    let mut scrubber = Scrubber::new(
        "sc",
        "Cut",
        10_000.0,
        s.at,
        [ScrubberTrack::new(
            "t",
            "Video",
            [
                ScrubberBlock::new("first", "First", 3_000.0, 4_000.0),
                ScrubberBlock::new("last", "Last", 5_000.0, 7_000.0),
                ScrubberBlock::new("mark", "Mark", 7_500.0, 7_500.0),
                ScrubberBlock::new("far", "Far", 9_000.0, 9_000.0),
                ScrubberBlock::new("before", "Before", 0.0, 2_500.0),
            ],
        )],
    )
    .zoom(2.0)
    .on_seek(|s: &mut Player, _, at| s.at = at);
    if s.bound {
        scrubber = scrubber.bind(&s.model, |s| &mut s.model);
    }
    col().w_full().child(scrubber.build(cx))
}

fn player(bound: bool) -> Runtime<Player> {
    let state = Player {
        at: 5_000.0,
        model: ScrubberModel::new(),
        bound,
    };
    run(state, player_view, (700.0, 400.0))
}

/// The point on the ruler at a share of the time shown.
fn on_ruler(rt: &mut Runtime<Player>, share: f32) -> (f32, f32) {
    let r = rect(rt, "sc:ruler");
    // The names of the tracks and a line come before the time.
    let names = 105.0;
    (r.x + names + share * (r.w - names), r.y + r.h / 2.0)
}

#[test]
fn a_click_on_a_zoomed_timeline_lands_where_it_was_made() {
    for bound in [false, true] {
        let mut rt = player(bound);
        // 2.5 s to 7.5 s show.
        let (x, y) = on_ruler(&mut rt, 0.75);
        rt.pointer_down(x, y);
        rt.frame();
        rt.pointer_up(x, y);
        rt.frame();
        let at = rt.state().at;
        assert!((at - 6_250.0).abs() < 50.0, "bound {bound}: {at}");
    }
}

#[test]
fn a_timeline_runs_from_left_to_right_in_a_right_to_left_window() {
    let mut rt = player(false);
    rt.set_direction(Direction::Rtl);
    settle(&mut rt);
    let first = rect(&mut rt, "sc:block-first");
    let last = rect(&mut rt, "sc:block-last");
    assert!(first.x < last.x, "{first:?} {last:?}");
    let (x, y) = on_ruler(&mut rt, 0.75);
    rt.press_at(x, y);
    let at = rt.state().at;
    assert!((at - 6_250.0).abs() < 50.0, "{at}");
}

#[test]
fn a_clip_out_of_the_time_shown_is_not_drawn_and_a_mark_on_its_edge_is() {
    let mut rt = player(false);
    assert!(rt.rect_of("sc:block-mark").is_some(), "on the edge");
    assert!(rt.rect_of("sc:block-far").is_none(), "past it");
    assert!(rt.rect_of("sc:block-before").is_none(), "it only touches");
}

// ---- PhotoViewer ----

struct Photos {
    current: usize,
    open: bool,
}

fn photos_view(s: &Photos, cx: &Cx) -> El<Photos> {
    let viewer = || {
        PhotoViewer::new(
            "ph",
            PhotoViewerLabels::default(),
            (0..40).map(|i| PhotoViewerItem::new(format!("p{i}"), format!("Photo {i}"))),
            s.current,
        )
        .on_select(|s: &mut Photos, _, i| s.current = i)
        .on_close(|s: &mut Photos, _| s.open = false)
    };
    let root = col().w_full().child(viewer().build(cx));
    if s.open {
        root.children(viewer().build_overlay(cx))
    } else {
        root
    }
}

#[test]
fn many_photos_keep_a_thumbnail_to_press_and_the_chosen_one_comes_into_view() {
    let state = Photos {
        current: 0,
        open: true,
    };
    let mut rt = run(state, photos_view, (900.0, 900.0));
    for thumb in ["ph:strip-0", "ph:thumb-0"] {
        let w = rect(&mut rt, thumb).w;
        assert!(w >= 71.5, "{thumb} is {w} px wide");
    }
    rt.focus("ph:thumb-0");
    assert!(key(&mut rt, "ArrowLeft"), "back from the first to the last");
    settle(&mut rt);
    assert_eq!(rt.state().current, 39);
    let strip = rect(&mut rt, "ph:thumbs");
    let thumb = rect(&mut rt, "ph:thumb-39");
    assert!(
        thumb.x >= strip.x - 0.5 && thumb.right() <= strip.right() + 0.5,
        "{thumb:?} is in {strip:?}"
    );
}

// ---- Blocks that say only what the app gives ----

fn bare_blocks(_: &(), cx: &Cx) -> El<()> {
    blocks(cx, false)
}

fn told_blocks(_: &(), cx: &Cx) -> El<()> {
    blocks(cx, true)
}

/// Each block with only what it must be given, or with its words too.
fn blocks(cx: &Cx, told: bool) -> El<()> {
    let mut dash = DashboardBlock::new(
        "dash",
        "Orders",
        0,
        [DashboardKpi::new("Sold", "12", "+2", Tone::Success)],
        [LineSeries::new("Sold", [1.0, 2.0, 3.0])],
        ["a", "b", "c"],
        [PieSlice::new("Web", 80.0, Tone::Accent)],
    );
    let mut settings = SettingsPageBlock::new(
        "set",
        SettingsTab::Billing,
        true,
        true,
        false,
        Vec::new(),
        [UsageQuota::new("Seats", 2.0, 10.0, "")],
    );
    let mut footer = FooterBlock::new(
        "foot",
        "Acme",
        "Anvils",
        [FooterColumn::new("Product", ["Docs"])],
    );
    let mut step = ShowcaseStep::new("Step", "Detail", "Preview", "Live", Tone::Accent);
    let mut deck = SlideDeckPreview::new("deck", [DeckSlide::new("One", "Two", Tone::Accent)], 0);
    let mut pay = PaymentMethodCard::new(
        "pay",
        [SavedCard::new("v", "Visa", "4242", "08/28", "Infra")],
        "v",
        true,
    );
    if told {
        dash = dash
            .status(StatusState::Degraded, "Orders are late")
            .center("80%", "online");
        settings = settings.plan("Team", "Renews in May");
        footer = footer
            .legal("© Acme")
            .status(StatusState::Error, "Anvils are down");
        step = step.metric("Weight", "12 kg");
        deck = deck.note("Saved today");
        pay = pay.add_note("A new card", "It is checked first.");
    }
    col()
        .w_full()
        .child(dash.build(cx))
        .child(settings.build(cx))
        .child(footer.build(cx))
        .child(SplitShowcase::new("tour", [step], 0).build(cx))
        .child(deck.build(cx))
        .child(pay.build(cx))
}

#[test]
fn a_block_claims_nothing_the_app_did_not_say() {
    let mut rt = run((), bare_blocks, (900.0, 2000.0));
    let all = texts(&mut rt).join("\n");
    for claim in [
        "Live telemetry",
        "uptime",
        "Pro Plan",
        "14 days",
        "License",
        "operational",
        "WCAG",
        "synced",
        "3DS",
    ] {
        assert!(!all.contains(claim), "{claim} in {all}");
    }
    assert!(rt.rect_of("pay-add-panel").is_none(), "no empty panel");
}

#[test]
fn a_block_says_the_words_of_the_app() {
    let mut rt = run((), told_blocks, (900.0, 2000.0));
    for words in [
        "Orders are late",
        "80%",
        "online",
        "Team · Renews in May",
        "© Acme",
        "Anvils are down",
        "Weight",
        "12 kg",
        "Saved today",
        "A new card",
        "It is checked first.",
    ] {
        assert!(says(&mut rt, words), "{words} in {:?}", texts(&mut rt));
    }
}

// ---- CommentThread, PricingTable ----

#[derive(Default)]
struct Reply {
    draft: String,
    sent: u32,
}

fn reply_view(s: &Reply, cx: &Cx) -> El<Reply> {
    col().w_full().child(
        CommentThread::new(
            "ct",
            CommentThreadLabels::default(),
            [CommentEntry::new("Ada", "now", "Hello", Tone::Accent)],
        )
        .draft(s.draft.as_str())
        .on_submit(|s: &mut Reply, _| s.sent += 1)
        .build(cx),
    )
}

#[test]
fn enter_sends_a_reply_only_when_there_is_one() {
    let mut rt = run(Reply::default(), reply_view, (500.0, 400.0));
    rt.focus("ct:reply");
    for (draft, sent) in [("", 0), ("   ", 0), ("Yes", 1)] {
        rt.update(|s, _| s.draft = draft.into());
        rt.frame();
        key(&mut rt, "Enter");
        rt.frame();
        assert_eq!(rt.state().sent, sent, "{draft:?}");
    }
}

fn dear_view(_: &(), cx: &Cx) -> El<()> {
    let labels = PricingTableLabels {
        billed: Rc::new(|_, total| format!("{total} a year")),
        ..PricingTableLabels::default()
    };
    let tiers = [PricingTier::new(
        "a",
        "Fleet",
        500_000_000,
        400_000_000,
        ["All"],
    )];
    PricingTable::new("pt", labels, tiers, BillingCycle::Annual, "a").build(cx)
}

#[test]
fn the_year_of_a_plan_too_dear_to_count_is_not_wrapped_round() {
    let mut rt = run((), dear_view, (900.0, 600.0));
    assert!(says(&mut rt, "4294967295 a year"), "{:?}", texts(&mut rt));
}

// ---- Percentages and totals ----

fn meters_view(_: &(), cx: &Cx) -> El<()> {
    let meter = |key: &str, tokens: &[u32]| {
        let parts = tokens
            .iter()
            .map(|&n| ContextSegment::new("Part", n, Tone::Accent));
        ContextMeter::new(key, "Model", 128_000, parts.collect::<Vec<_>>()).build(cx)
    };
    let case = |i: usize| {
        let status = if i == 0 {
            TestCaseStatus::Failed
        } else {
            TestCaseStatus::Passed
        };
        TestCaseEntry::new(format!("t{i}"), "Case", status, 1)
    };
    col()
        .w_full()
        .child(meter("nearly", &[127_999]))
        .child(meter("over", &[u32::MAX, u32::MAX]))
        .child(TestResultsPanel::new("suite", "Suite", (0..300).map(case), None).build(cx))
        .child(TestResultsPanel::new("none", "Nothing", [], None).build(cx))
}

#[test]
fn a_hundred_percent_is_said_only_of_the_whole() {
    let mut rt = run((), meters_view, (900.0, 2000.0));
    for words in ["99% used", "100% used", "99% passed", "—"] {
        assert!(says(&mut rt, words), "{words}");
    }
    assert!(!says(&mut rt, "100% passed"));
}

fn usage_view(_: &(), cx: &Cx) -> El<()> {
    TokenUsageChart::new(
        "use",
        [TokenModel::new("Large", Tone::Accent, 3.0)],
        [TokenDay::new("Mon", vec![12.0])],
    )
    .enabled(vec![false])
    .build(cx)
}

#[test]
fn a_day_with_every_model_off_used_nothing_and_not_minus_nothing() {
    let mut rt = run((), usage_view, (700.0, 500.0));
    assert!(says(&mut rt, "0k tokens"));
    assert!(says(&mut rt, "$0.00"));
    assert!(!texts(&mut rt).iter().any(|t| t.contains("-0")));
}

// ---- CurrencyInput, QueryBuilder ----

struct Typed(String);

fn amount_view(s: &Typed, cx: &Cx) -> El<Typed> {
    CurrencyInput::new("amt", "Amount", Currency::Eur, s.0.as_str()).build(cx)
}

/// The amount the field shows as it reads it.
fn amount(rt: &mut Runtime<Typed>) -> Option<String> {
    texts(rt)
        .into_iter()
        .find(|t| t.contains('€') && t.contains('.'))
}

#[test]
fn a_typed_amount_is_read_as_the_window_writes_numbers() {
    let mut rt = run(Typed("1,5".into()), amount_view, (600.0, 300.0));
    assert_eq!(amount(&mut rt), None, "two readings, so none is shown");
    rt.set_formats(Formats::for_locale("de-DE"));
    settle(&mut rt);
    assert_eq!(amount(&mut rt).as_deref(), Some("€1.50"));
    rt.update(|s, _| s.0.clear());
    settle(&mut rt);
    assert_eq!(amount(&mut rt).as_deref(), Some("€0.00"));
}

fn query_view(_: &(), cx: &Cx) -> El<()> {
    let zones = "us-east-1 us-west-2 ap-southeast-1 eu-central-1 eu-west-3";
    col().w(360.0).child(
        QueryBuilder::new(
            "q",
            QueryCombinator::And,
            [
                QueryRule::new("status", "=", "500"),
                QueryRule::new("region", "in", zones),
                QueryRule::new("deployment region", "=", "eu"),
            ],
        )
        .build(cx),
    )
}

#[test]
fn a_rule_whose_words_wrap_is_as_tall_as_they_are() {
    let mut rt = run((), query_view, (400.0, 600.0));
    let rows = ["q:r0", "q:r1", "q:r2"].map(|k| rect(&mut rt, k));
    assert!((rows[0].h - 36.0).abs() < 0.5, "{:?}", rows[0]);
    assert!(rows[1].h > 50.0, "{:?}", rows[1]);
    assert!(rows[1].y >= rows[0].bottom() && rows[2].y >= rows[1].bottom());
}

// ---- EmojiPicker, AnchorToc, List, Rating, RollingText ----

fn emoji_view(_: &(), cx: &Cx) -> El<()> {
    col().w(300.0).child(
        EmojiPicker::new("e", EmojiCategory::Smileys, "")
            .recent(vec!["🙂"; 24])
            .build(cx),
    )
}

#[test]
fn recent_emojis_wrap_inside_the_picker() {
    let mut rt = run((), emoji_view, (700.0, 900.0));
    let picker = rect(&mut rt, "e");
    for i in 0..24 {
        let r = rect(&mut rt, &format!("e:recent-{i}"));
        assert!(
            r.x >= picker.x && r.right() <= picker.right(),
            "{i}: {r:?} in {picker:?}"
        );
    }
}

fn toc_view(_: &(), cx: &Cx) -> El<()> {
    col().child(
        col().w(160.0).child(
            AnchorToc::new(
                "toc",
                [
                    TocHeading::new("a", "A heading with more words than one line holds", 0),
                    TocHeading::new("b", "Short", 0),
                ],
                "a",
            )
            .build(cx),
        ),
    )
}

#[test]
fn a_long_heading_in_a_table_of_contents_takes_the_lines_it_needs() {
    let mut rt = run((), toc_view, (400.0, 400.0));
    let (long, short) = (rect(&mut rt, "toc:h:a"), rect(&mut rt, "toc:h:b"));
    assert!((short.h - 26.0).abs() < 0.5, "{short:?}");
    assert!(long.h > 36.0, "{long:?}");
    assert!(short.y >= long.bottom());
}

fn list_view(_: &(), cx: &Cx) -> El<()> {
    List::new("l", "Items")
        .item(ListItem::new("a", "A").on_press(|_, _| {}))
        .item(ListItem::new("b", "B").on_press(|_, _| {}).disabled(true))
        .item(ListItem::new("c", "C").on_press(|_, _| {}))
        .item(ListItem::new("d", "D").on_press(|_, _| {}).disabled(true))
        .build(cx)
}

#[test]
fn the_arrows_pass_over_the_disabled_rows_of_a_list() {
    let mut rt = run((), list_view, (400.0, 400.0));
    rt.focus("l:a");
    for (name, to) in [
        ("ArrowDown", "l:c"),
        ("ArrowDown", "l:a"),
        ("End", "l:c"),
        ("ArrowUp", "l:a"),
    ] {
        assert!(key(&mut rt, name));
        rt.frame();
        assert_eq!(focused(&rt), to, "{name}");
    }
}

fn rating_view(s: &u8, cx: &Cx) -> El<u8> {
    Rating::new("r", "Stars", *s)
        .on_change(|s: &mut u8, _, n| *s = n)
        .build(cx)
}

#[test]
fn the_arrows_of_a_rating_follow_the_way_its_stars_run() {
    for (direction, more, less) in [
        (Direction::Ltr, "ArrowRight", "ArrowLeft"),
        (Direction::Rtl, "ArrowLeft", "ArrowRight"),
    ] {
        let mut rt = run(3, rating_view, (400.0, 200.0));
        rt.set_direction(direction);
        settle(&mut rt);
        rt.focus("r");
        for (name, stars) in [(more, 4), (less, 3), ("ArrowUp", 4), ("ArrowDown", 3)] {
            assert!(key(&mut rt, name));
            rt.frame();
            assert_eq!(*rt.state(), stars, "{direction:?} {name}");
        }
    }
}

fn accents_view(s: &RollStyle, cx: &Cx) -> El<RollStyle> {
    RollingText::new("n", "e\u{301}5").style(*s).build(cx)
}

#[test]
fn a_letter_keeps_its_marks_in_text_that_rolls() {
    for style in [
        RollStyle::Odometer,
        RollStyle::Spring,
        RollStyle::SplitFlap,
        RollStyle::Soft,
    ] {
        let mut rt = run(style, accents_view, (400.0, 200.0));
        assert!(says(&mut rt, "e\u{301}"), "{style:?}: {:?}", texts(&mut rt));
    }
}

#[test]
fn a_photo_strip_of_few_photos_still_fills_its_row() {
    fn view(_: &(), cx: &Cx) -> El<()> {
        let items = ["A", "B"].map(|n| PhotoViewerItem::new(n, n).icon(Builtin::Camera));
        PhotoViewer::new("few", PhotoViewerLabels::default(), items, 0).build(cx)
    }
    let mut rt = run((), view, (600.0, 500.0));
    let strip = rect(&mut rt, "few:strip");
    let (a, b) = (rect(&mut rt, "few:strip-0"), rect(&mut rt, "few:strip-1"));
    // The one shown has a wider edge.
    assert!((a.w - b.w).abs() <= 1.0, "{a:?} {b:?}");
    assert!((a.x - strip.x).abs() < 0.5 && (b.right() - strip.right()).abs() < 0.5);
}
