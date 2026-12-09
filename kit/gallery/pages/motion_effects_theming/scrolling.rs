//! Scrolling: strips, carousels, feeds, and the parts that show or stop the scrolling.

use weft::{Align, Builtin, Cx, El, col, el, row};
use weft_kit::{
    Card, CardStyle, Carousel, CarouselMode, Heading, InfiniteScroll, MarqueeItem, MarqueeStrip,
    ScrollAxis, ScrollBar, ScrollLock, ScrollProgress, ScrollProgressEdge, Scroller, ScrollerModel,
    Switch, Text, TextInk, Tone, TypeSize,
};

use super::{action, play_pause, staged};
use crate::App;
use crate::doc::{DocPage, Example, readout};

/// The models of the Scrolling pages.
pub struct Scrolling {
    pub marquee: ScrollerModel,
    pub ticker: ScrollerModel,
    pub carousel: [usize; 3],
    /// The slide each carousel showed before, so a slide comes in from the way it went.
    pub carousel_from: [Option<usize>; 3],
    pub strip_offset: usize,
    pub strip_picked: Option<usize>,
    pub feed_len: usize,
    pub locked: bool,
    pub progress: f32,
}

impl Default for Scrolling {
    fn default() -> Scrolling {
        Scrolling {
            marquee: ScrollerModel::new(),
            ticker: ScrollerModel::new(),
            carousel: [0; 3],
            carousel_from: [None; 3],
            strip_offset: 0,
            strip_picked: None,
            feed_len: 6,
            locked: false,
            progress: 0.4,
        }
    }
}

const TOPICS: [&str; 12] = [
    "Rendering",
    "Layout",
    "Text",
    "Motion",
    "Themes",
    "Icons",
    "Input",
    "Scripts",
    "Charts",
    "Media",
    "Access",
    "Shaders",
];

/// One tile of a strip: a number and a word.
fn tile(cx: &Cx, i: usize) -> El<App> {
    let t = cx.theme();
    Card::new()
        .style(CardStyle::Sunken)
        .pad(t.spacing.s3)
        .child(
            col()
                .gap(t.spacing.s1)
                .child(
                    Heading::new(format!("{:02}", i + 1))
                        .size(TypeSize::Lg)
                        .build(cx),
                )
                .child(
                    Text::new(TOPICS[i % TOPICS.len()])
                        .ink(TextInk::Muted)
                        .build(cx),
                ),
        )
        .build(cx)
        .w(136.0)
        .shrink(0.0)
}

pub fn scroller(s: &App, cx: &Cx) -> El<App> {
    let st = &s.motion_effects_theming.scrolling;
    let paused = st.marquee.is_paused();
    DocPage::of("scroller")
        .once_ui("components/scroller")
        .example(
            Example::new(
                "scroller-arrows",
                "Arrows and fades",
                Scroller::new("scroller-row", "Topics", 12, tile)
                    .arrows("Back", "Forward")
                    .fade(true)
                    .build(cx),
            )
            .description("The bar hides; a button at each end pages through the items.")
            .code(
                r#"Scroller::new("topics", "Topics", 12, |cx, i| tile(cx, i))
    .arrows("Back", "Forward")
    .fade(true)
    .build(cx)"#,
            )
            .note("The arrows are keyed <key>:prev and <key>:next, and grey out at the ends.")
            .note("The fade dissolves only an edge that has more beyond it."),
        )
        .example(
            Example::new(
                "scroller-column",
                "A column",
                Scroller::new("scroller-col", "Topics down", 12, tile)
                    .axis(ScrollAxis::Column)
                    .length(220.0)
                    .fade(true)
                    .build(cx),
            )
            .description("Up and down; a column needs a length.")
            .code(
                r#"Scroller::new("topics", "Topics", 12, |cx, i| tile(cx, i))
    .axis(ScrollAxis::Column)
    .length(220.0)
    .fade(true)
    .build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "scroller-marquee",
                "Marquee",
                staged(
                    cx,
                    Scroller::new("scroller-auto", "Moving topics", 12, tile)
                        .marquee(
                            &st.marquee,
                            |s: &mut App| &mut s.motion_effects_theming.scrolling.marquee,
                            40.0,
                        )
                        .build(cx),
                    [play_pause("scroller-marquee-play", !paused)
                        .on_press(|s: &mut App, _| {
                            let m = &mut s.motion_effects_theming.scrolling.marquee;
                            m.set_paused(!m.is_paused());
                        })
                        .build(cx)],
                ),
            )
            .description("Moves on its own, round and round, and holds still under the pointer.")
            .code(
                r#"Scroller::new("ticker", "Moving topics", 12, |cx, i| tile(cx, i))
    .marquee(&s.ticker, |s: &mut App| &mut s.ticker, 40.0)
    .build(cx)

// Pause it while it is out of view:
s.ticker.set_paused(true);"#,
            )
            .note("Speed is in px a second; the strip wraps round without a seam."),
        )
        .example(
            Example::new(
                "scroller-ticker",
                "Ticker",
                staged(
                    cx,
                    Scroller::new("scroller-tick", "Topic of the moment", 12, tile)
                        .axis(ScrollAxis::Column)
                        .ticker(
                            &st.ticker,
                            |s: &mut App| &mut s.motion_effects_theming.scrolling.ticker,
                            2.4,
                        )
                        .build(cx),
                    [action("scroller-ticker-next", "Next")
                        .on_press(|s: &mut App, _| s.motion_effects_theming.scrolling.ticker.next())
                        .build(cx)],
                ),
            )
            .description(
                "One item at a time: the next rises into place as the one before fades. A row \
                 slips in from the end side instead.",
            )
            .code(
                r#"Scroller::new("headline", "Topic of the moment", 12, |cx, i| tile(cx, i))
    .axis(ScrollAxis::Column)
    .ticker(&s.headline, |s: &mut App| &mut s.headline, 2.4)
    .build(cx)

// Step it from the app:
s.headline.next();"#,
            )
            .note("It holds still under the pointer and while something in it has the focus."),
        )
        .build(s, cx)
}

fn slide(cx: &Cx, i: usize) -> El<App> {
    let t = cx.theme();
    let (title, words, tone) = [
        (
            "Design once",
            "One Button, reused by every part that needs one.",
            Tone::Accent,
        ),
        (
            "Theme live",
            "Accent, corners and scale change as you look.",
            Tone::Success,
        ),
        (
            "Script it",
            "Every page is driven and pictured by a script.",
            Tone::Warning,
        ),
        (
            "Ship it",
            "Light, dark and portable goldens on every run.",
            Tone::Neutral,
        ),
    ][i];
    Card::new()
        .style(CardStyle::Tone(tone))
        .pad(t.spacing.s4)
        .child(
            col()
                .gap(t.spacing.s2)
                .child(Heading::new(title).size(TypeSize::Lg).build(cx))
                .child(Text::new(words).wrap(true).build(cx)),
        )
        .build(cx)
        .w_full()
        .h_full()
}

pub fn carousel(s: &App, cx: &Cx) -> El<App> {
    let st = &s.motion_effects_theming.scrolling;
    let modes = [
        ("carousel-slide", "Slide", CarouselMode::Slide),
        ("carousel-fade", "Fade", CarouselMode::Fade),
        ("carousel-snap", "Snap", CarouselMode::Snap),
    ];
    let mut page = DocPage::of("carousel").once_ui("components/carousel");
    for (i, (key, title, mode)) in modes.into_iter().enumerate() {
        let demo = Carousel::new(
            format!("{key}-demo"),
            format!("{title} carousel"),
            (0..4).map(|n| slide(cx, n)).collect(),
            st.carousel[i],
        )
        .previous(st.carousel_from[i])
        .height(160.0)
        .mode(mode)
        .on_change(move |s: &mut App, _, n| {
            let st = &mut s.motion_effects_theming.scrolling;
            st.carousel_from[i] = Some(st.carousel[i]);
            st.carousel[i] = n;
        })
        .build(cx);
        let mut ex = Example::new(key, title, demo).code(format!(
            r#"Carousel::new("tour", "Tour", slides, s.slide)
    .previous(s.slide_before)
    .height(160.0)
    .mode(CarouselMode::{title})
    .on_change(|s: &mut App, _, i| {{
        s.slide_before = Some(s.slide);
        s.slide = i;
    }})
    .build(cx)"#
        ));
        ex = match mode {
            CarouselMode::Slide => ex
                .description("The strip slides to the next slide.")
                .note("Left and Right step it once it has the focus; the dots jump."),
            CarouselMode::Fade => ex.description("The next slide fades in over the one before."),
            CarouselMode::Snap => ex
                .description("A scrolling strip that snaps to the nearest slide.")
                .note(
                    "Scrolling the strip (keyed <key>:track) to another slide runs on_change too.",
                ),
        };
        page = page.example(ex);
    }
    page.build(s, cx)
}

pub fn marquee(s: &App, cx: &Cx) -> El<App> {
    let st = &s.motion_effects_theming.scrolling;
    let items = || {
        [
            MarqueeItem::new("Engine", "GPU paths", "120 fps", Builtin::Zap),
            MarqueeItem::new("Layout", "One-pass flex", "0.4 ms", Builtin::Blocks),
            MarqueeItem::new("Themes", "Live tokens", "3 sets", Builtin::Sun),
            MarqueeItem::new("Scripts", "Goldens", "340 runs", Builtin::FlaskConical),
            MarqueeItem::new("Agents", "Tool calls", "12 live", Builtin::Bot),
            MarqueeItem::new("Access", "Screen readers", "100%", Builtin::Users),
        ]
    };
    let picked = match st.strip_picked {
        Some(i) => format!("Picked card {}, from card {}", i + 1, st.strip_offset + 1),
        None => format!("From card {}", st.strip_offset + 1),
    };
    DocPage::of("marquee")
        .once_ui("components/scroller")
        .example(
            Example::new(
                "marquee-strip",
                "Showcase strip",
                staged(
                    cx,
                    MarqueeStrip::new("marquee-demo", items(), st.strip_offset)
                        .on_shift(|s: &mut App, _, at| {
                            s.motion_effects_theming.scrolling.strip_offset = at
                        })
                        .on_select(|s: &mut App, _, i| {
                            s.motion_effects_theming.scrolling.strip_picked = Some(i)
                        })
                        .build(cx),
                    [readout(cx, "marquee-note", picked)],
                ),
            )
            .description("Steps a card at a time on a spring, and draws nothing while it rests.")
            .code(
                r#"MarqueeStrip::new("showcase", items, s.offset)
    .on_shift(|s: &mut App, _, at| s.offset = at)
    .on_select(|s: &mut App, _, i| s.picked = Some(i))
    .build(cx)"#,
            )
            .note("The step buttons are keyed <key>-left and <key>-right; it wraps round."),
        )
        .example(
            Example::new(
                "marquee-two",
                "Two at a time",
                MarqueeStrip::new("marquee-narrow", items(), st.strip_offset)
                    .visible_count(2)
                    .on_shift(|s: &mut App, _, at| {
                        s.motion_effects_theming.scrolling.strip_offset = at
                    })
                    .build(cx),
            )
            .description("visible_count sets how many cards show at once (3 by default).")
            .code(
                r#"MarqueeStrip::new("showcase", items, s.offset)
    .visible_count(2)
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}

fn post(cx: &Cx, i: usize) -> El<App> {
    let t = cx.theme();
    Card::new()
        .style(CardStyle::Sunken)
        .pad(t.spacing.s3)
        .child(
            row()
                .align(Align::Center)
                .gap(t.spacing.s2)
                .child(Text::new(format!("Post {}", i + 1)).build(cx).grow(1.0))
                .child(
                    Text::new(TOPICS[i % TOPICS.len()])
                        .size(TypeSize::Xs)
                        .ink(TextInk::Muted)
                        .build(cx),
                ),
        )
        .build(cx)
        .w_full()
}

pub fn infinite_scroll(s: &App, cx: &Cx) -> El<App> {
    let st = &s.motion_effects_theming.scrolling;
    let n = st.feed_len;
    DocPage::of("infinite-scroll")
        .once_ui("components/infiniteScroll")
        .example(
            Example::new(
                "infinite-scroll-feed",
                "A feed",
                staged(
                    cx,
                    InfiniteScroll::new(
                        "infinite-scroll-demo",
                        "Posts",
                        "Loading more posts",
                        (0..n).map(|i| post(cx, i)).collect(),
                    )
                    .height(240.0)
                    .threshold(80.0)
                    .done(n >= 30)
                    .done_label("You're all caught up")
                    .on_load_more(|s: &mut App, _| {
                        let st = &mut s.motion_effects_theming.scrolling;
                        st.feed_len = (st.feed_len + 6).min(30);
                    })
                    .build(cx),
                    [
                        readout(cx, "infinite-scroll-count", format!("{n} of 30 posts")),
                        action("infinite-scroll-reset", "Start over")
                            .on_press(|s: &mut App, _| {
                                s.motion_effects_theming.scrolling.feed_len = 6
                            })
                            .build(cx),
                    ],
                ),
            )
            .description("Scroll near the end and six more posts come in, up to thirty.")
            .code(
                r#"InfiniteScroll::new("feed", "Posts", "Loading more posts", posts)
    .height(240.0)
    .threshold(80.0)
    .loading(s.loading)
    .done(s.posts.len() >= 30)
    .done_label("You're all caught up")
    .on_load_more(|s: &mut App, a| s.fetch_more(a))
    .build(cx)"#,
            )
            .note("It asks on its first layout too, so a short feed fills its own view.")
            .note("No more is asked for while it is loading or done."),
        )
        .example(
            Example::new(
                "infinite-scroll-loading",
                "While it loads",
                InfiniteScroll::new(
                    "infinite-scroll-busy",
                    "Posts loading",
                    "Loading more posts",
                    (0..2).map(|i| post(cx, i)).collect(),
                )
                .loading(true)
                .build(cx),
            )
            .description("A spinner shows under the items while more is on its way.")
            .code(
                r#"InfiniteScroll::new("feed", "Posts", "Loading more posts", posts)
    .loading(true)
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}

pub fn scroll_lock(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let locked = s.motion_effects_theming.scrolling.locked;
    let view = col()
        .key("scroll-lock-view")
        .w_full()
        .h(200.0)
        .scroll_y()
        .child(
            ScrollLock::new(
                col()
                    .w_full()
                    .gap(t.spacing.s2)
                    .children((0..12).map(|i| post(cx, i))),
            )
            .locked(locked)
            .build(),
        );
    DocPage::of("scroll-lock")
        .once_ui("components/scrollLock")
        .example(
            Example::new(
                "scroll-lock-basic",
                "Lock a view",
                staged(
                    cx,
                    view,
                    [Switch::new("scroll-lock-switch", "Lock the scrolling")
                        .on(locked)
                        .on_change(|s: &mut App, _, on| {
                            s.motion_effects_theming.scrolling.locked = on
                        })
                        .build(cx)],
                ),
            )
            .description("While locked the wheel and the trackpad leave the view where it is.")
            .code(
                r#"col()
    .scroll_y()
    .child(ScrollLock::new(content).locked(s.sheet_open).build())"#,
            )
            .note("Wrap the content of the scroll view, not the view.")
            .note("Lock the page while an overlay is open; the overlay itself still scrolls."),
        )
        .build(s, cx)
}

pub fn scroll_bar(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let vertical = row()
        .w_full()
        .h(200.0)
        .gap(t.spacing.s1)
        .child(
            col()
                .key("scroll-bar-view")
                .w(0.0)
                .grow(1.0)
                .h_full()
                .scroll_y()
                .hide_bar_y()
                .gap(t.spacing.s2)
                .children((0..12).map(|i| post(cx, i))),
        )
        .child(match cx.scroll("scroll-bar-view") {
            Some(state) => ScrollBar::vertical("scroll-bar-thumb", state).build(cx),
            None => el(),
        });
    let horizontal = col()
        .w_full()
        .gap(t.spacing.s1)
        .child(
            row()
                .key("scroll-bar-strip")
                .w_full()
                .scroll_x()
                .hide_bar_x()
                .gap(t.spacing.s2)
                .children((0..12).map(|i| tile(cx, i))),
        )
        .child(match cx.scroll("scroll-bar-strip") {
            Some(state) => ScrollBar::horizontal("scroll-bar-thumb-x", state)
                .thickness(4.0)
                .build(cx),
            None => el(),
        });
    DocPage::of("scroll-bar")
        .example(
            Example::new("scroll-bar-vertical", "Vertical", vertical)
                .description("A thin thumb beside a view whose own bar is hidden.")
                .code(
                    r#"let view = col().key("list").scroll_y().hide_bar_y().children(rows);
let bar = match cx.scroll("list") {
    Some(state) => ScrollBar::vertical("list-bar", state).build(cx),
    None => el(),
};
row().h(200.0).child(view.grow(1.0)).child(bar)"#,
                )
                .note("cx.scroll reads the view as the last frame laid it out; the view runs again as it scrolls.")
                .note("Content that fits draws no thumb."),
        )
        .example(
            Example::new("scroll-bar-horizontal", "Horizontal", horizontal)
                .description("Under a strip that scrolls sideways, 4 px thick.")
                .code(
                    r#"ScrollBar::horizontal("strip-bar", cx.scroll("strip").unwrap_or_default())
    .thickness(4.0)
    .build(cx)"#,
                ),
        )
        .build(s, cx)
}

pub fn scroll_progress(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let ratio = s.motion_effects_theming.scrolling.progress;
    let live = col()
        .w_full()
        .gap(t.spacing.s2)
        .child(match cx.scroll("scroll-progress-view") {
            Some(state) => ScrollProgress::new("scroll-progress-live", "Reading progress", state)
                .milestones([0.25, 0.5, 0.75])
                .show_percent(true)
                .build(cx),
            None => ScrollProgress::from_ratio("scroll-progress-live", "Reading progress", 0.0)
                .show_percent(true)
                .build(cx),
        })
        .child(
            col()
                .key("scroll-progress-view")
                .w_full()
                .h(180.0)
                .scroll_y()
                .gap(t.spacing.s2)
                .children((0..12).map(|i| post(cx, i))),
        );
    let set = |key: &str, label: &str, to: f32| {
        action(key, label)
            .on_press(move |s: &mut App, _| s.motion_effects_theming.scrolling.progress = to)
            .build(cx)
    };
    let edges = row()
        .w_full()
        .align(Align::Center)
        .gap(t.spacing.s4)
        .child(
            col()
                .w(0.0)
                .grow(1.0)
                .gap(t.spacing.s3)
                .child(
                    ScrollProgress::from_ratio("scroll-progress-success", "Build", ratio)
                        .tone(Tone::Success)
                        .show_percent(true)
                        .build(cx),
                )
                .child(
                    ScrollProgress::from_ratio("scroll-progress-thick", "Upload", ratio)
                        .edge(ScrollProgressEdge::Bottom)
                        .thickness(8.0)
                        .tone(Tone::Warning)
                        .build(cx),
                ),
        )
        .child(
            ScrollProgress::from_ratio("scroll-progress-side", "Chapter", ratio)
                .edge(ScrollProgressEdge::Right)
                .thickness(4.0)
                .length(80.0)
                .build(cx),
        );
    DocPage::of("scroll-progress")
        .example(
            Example::new("scroll-progress-scroll", "Bound to a view", live)
                .description("Follows the scrolling of a view, with marks at each quarter.")
                .code(
                    r#"let state = cx.scroll("article").unwrap_or_default();
ScrollProgress::new("reading", "Reading progress", state)
    .milestones([0.25, 0.5, 0.75])
    .show_percent(true)
    .build(cx)"#,
                )
                .note("Tools hear it as a progress bar from 0 to 100."),
        )
        .example(
            Example::new(
                "scroll-progress-ratio",
                "Tones, edges and thickness",
                staged(
                    cx,
                    edges,
                    [
                        set("scroll-progress-25", "25%", 0.25),
                        set("scroll-progress-60", "60%", 0.6),
                        set("scroll-progress-100", "100%", 1.0),
                    ],
                ),
            )
            .description("from_ratio takes any reading from 0 to 1.")
            .code(
                r#"ScrollProgress::from_ratio("build", "Build", 0.6)
    .tone(Tone::Success)
    .show_percent(true)
    .build(cx)

ScrollProgress::from_ratio("chapter", "Chapter", 0.6)
    .edge(ScrollProgressEdge::Right)
    .thickness(4.0)
    .length(80.0)
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}
