//! The pages of the kit's `scroll_fx`: layouts and effects that follow the scroll or the pointer.

use weft::{Align, Builtin, Cx, El, Justify, Picture, col, el, icon, row, text};
use weft_kit::{
    BeamStyle, BorderBeam, Button, ButtonSize, ButtonVariant, CornerRibbon, CursorFollower,
    CursorSparks, CursorSpotlight, DismissWay, DragDismiss, DragDismissModel, DropdownModel,
    FooterReveal, ImageTrail, InfiniteLoader, LoaderLabels, LoaderState, Magnetic, Magnifier,
    MenuOption, OverflowList, ParallaxLayers, PointerSpot, PullLabels, PullModel, PullToRefresh,
    RibbonCorner, ScratchCard, ScratchModel, ScrollSpot, ScrollStory, ScrollTimeline, SectionStack,
    StickyStack, SwipeAction, SwipeActions, SwipeConfirm, SwipeConfirmModel, SwipeDeck,
    SwipeDeckLabels, SwipeDeckModel, SwipeModel, Tag, TagSize, Tone, TrailModel, Watermark,
    ZoomReveal,
};

use crate::App;
use crate::doc::{DocPage, Example, demos, note, say, stack, stage_w};

const MAIL: [(&str, &str); 4] = [
    ("Mina Park", "The draft of the spring plan is ready"),
    ("Studio booking", "Room 4 is yours on Thursday"),
    ("Jonas Weber", "Photos from the site visit"),
    ("Accounts", "Invoice 1042 was paid"),
];

/// The demo models of these pages.
pub struct State {
    overflow: DropdownModel,
    overflow_narrow: DropdownModel,
    mail: [SwipeModel; 4],
    kept: [bool; 4],
    deck: SwipeDeckModel,
    pay: SwipeConfirmModel,
    paid: bool,
    pull: PullModel,
    refreshing: bool,
    loads: u32,
    sheet: DragDismissModel,
    sheet_open: bool,
    toast: DragDismissModel,
    toast_open: bool,
    parallax: ScrollSpot,
    zoom: ScrollSpot,
    footer: ScrollSpot,
    story: ScrollSpot,
    timeline: ScrollSpot,
    loader: LoaderState,
    magnet: [PointerSpot; 3],
    spot: PointerSpot,
    follower: PointerSpot,
    lens: PointerSpot,
    sparks: TrailModel,
    trail: TrailModel,
    scratch: ScratchModel,
    scenes: [Picture; 4],
    ranges: [Picture; 3],
}

impl Default for State {
    fn default() -> State {
        State {
            overflow: DropdownModel::default(),
            overflow_narrow: DropdownModel::default(),
            mail: [SwipeModel::default(); 4],
            kept: [true; 4],
            deck: SwipeDeckModel::default(),
            pay: SwipeConfirmModel::default(),
            paid: false,
            pull: PullModel::default(),
            refreshing: false,
            loads: 0,
            sheet: DragDismissModel::default(),
            sheet_open: true,
            toast: DragDismissModel::default(),
            toast_open: true,
            parallax: ScrollSpot::default(),
            zoom: ScrollSpot::default(),
            footer: ScrollSpot::default(),
            story: ScrollSpot::default(),
            timeline: ScrollSpot::default(),
            loader: LoaderState::Idle,
            magnet: [PointerSpot::default(); 3],
            spot: PointerSpot::default(),
            follower: PointerSpot::default(),
            lens: PointerSpot::default(),
            sparks: TrailModel::default(),
            trail: TrailModel::default(),
            scratch: ScratchModel::default(),
            scenes: [0, 1, 2, 3].map(scene),
            ranges: [0, 1, 2].map(range),
        }
    }
}

/// A small landscape drawn in code: a sky, a sun and three ranges of hills, each `seed` with
/// its own colours.
fn scene(seed: u32) -> Picture {
    const W: u32 = 480;
    const H: u32 = 320;
    let skies = [
        ([250.0, 188.0, 140.0], [112.0, 132.0, 196.0]),
        ([176.0, 214.0, 232.0], [72.0, 128.0, 180.0]),
        ([240.0, 160.0, 160.0], [96.0, 84.0, 148.0]),
        ([214.0, 232.0, 196.0], [84.0, 150.0, 160.0]),
    ];
    let hills = [
        [
            [126.0, 108.0, 150.0],
            [90.0, 78.0, 122.0],
            [52.0, 46.0, 82.0],
        ],
        [
            [108.0, 148.0, 146.0],
            [66.0, 112.0, 108.0],
            [36.0, 72.0, 72.0],
        ],
        [
            [150.0, 92.0, 122.0],
            [108.0, 62.0, 98.0],
            [64.0, 38.0, 70.0],
        ],
        [
            [132.0, 164.0, 110.0],
            [92.0, 128.0, 78.0],
            [52.0, 86.0, 54.0],
        ],
    ];
    let (low, high) = skies[seed as usize % 4];
    let ranges = hills[seed as usize % 4];
    let mut pixels = Vec::with_capacity((W * H * 4) as usize);
    let sun = (150.0 + seed as f32 * 70.0, 120.0);
    // How far down each range begins at each `x`.
    let ridges: Vec<[f32; 3]> = (0..W)
        .map(|x| {
            [0.0, 1.0, 2.0].map(|n| {
                170.0
                    + n * 44.0
                    + 30.0 * (x as f32 / (63.0 - n * 9.0) + seed as f32 * 2.1 + n * 1.7).sin()
                    + 10.0 * (x as f32 / 17.0 + n * 3.0).sin()
            })
        })
        .collect();
    for y in 0..H {
        for x in 0..W {
            let (fx, fy) = (x as f32, y as f32);
            let k = fy / H as f32;
            let mut c = [0, 1, 2].map(|i| high[i] + (low[i] - high[i]) * (k * 1.4).min(1.0));
            let d = (fx - sun.0).hypot(fy - sun.1);
            if d < 34.0 {
                c = [255.0, 236.0, 200.0];
            }
            for (ink, &ridge) in ranges.iter().zip(&ridges[x as usize]) {
                if fy > ridge {
                    c = *ink;
                }
            }
            pixels.extend([c[0] as u8, c[1] as u8, c[2] as u8, 255]);
        }
    }
    Picture::from_rgba(W, H, pixels)
}

/// One range of hills on a clear ground, nearer ones lower and darker.
fn range(n: u32) -> Picture {
    const W: u32 = 760;
    const H: u32 = 240;
    let ink = [[138, 164, 180], [88, 128, 126], [44, 88, 84]][n as usize % 3];
    let mut pixels = vec![0; (W * H * 4) as usize];
    for x in 0..W {
        let (fx, n) = (x as f32, n as f32);
        let ridge = 120.0
            + n * 38.0
            + 28.0 * (fx / (80.0 - n * 14.0) + n * 2.3).sin()
            + 9.0 * (fx / 23.0 + n).sin();
        for y in ridge as u32..H {
            let at = ((y * W + x) * 4) as usize;
            pixels[at..at + 4].copy_from_slice(&[ink[0], ink[1], ink[2], 255]);
        }
    }
    Picture::from_rgba(W, H, pixels)
}

fn st(s: &mut App) -> &mut State {
    &mut s.library.scroll_fx
}

/// The page of the entry `id`, or `None` for one that is not here.
pub fn page(id: &str, s: &App, cx: &Cx) -> Option<El<App>> {
    let examples = match id {
        "overflow-list" => overflow(s, cx),
        "watermark" => watermark(cx),
        "corner-ribbon" => ribbon(cx),
        "swipe-actions" => swipe_actions(s, cx),
        "swipe-deck" => swipe_deck(s, cx),
        "swipe-confirm" => swipe_confirm(s, cx),
        "drag-dismiss" => drag_dismiss(s, cx),
        "pull-to-refresh" => pull(s, cx),
        "sticky-stack" => sticky_stack(cx),
        "section-stack" => section_stack(cx),
        "parallax-layers" => parallax(s, cx),
        "zoom-reveal" => zoom(s, cx),
        "footer-reveal" => footer(s, cx),
        "scroll-story" => story(s, cx),
        "scroll-timeline" => timeline(s, cx),
        "infinite-loader" => loader(s, cx),
        "magnetic" => magnetic(s, cx),
        "cursor-spotlight" => spotlight(s, cx),
        "cursor-follower" => follower(s, cx),
        "cursor-sparks" => sparks(s, cx),
        "image-trail" => image_trail(s, cx),
        "magnifier" => magnifier(s, cx),
        "scratch-card" => scratch(s, cx),
        "border-beam" => beam(cx),
        _ => return None,
    };
    Some(
        examples
            .into_iter()
            .fold(DocPage::of(id), DocPage::example)
            .build(s, cx),
    )
}

/// What the page of `id` puts over the window.
pub fn overlays(_id: &str, _s: &App, _cx: &Cx) -> Vec<El<App>> {
    Vec::new()
}

// ---------------------------------------------------------------------------
// Shared demo parts
// ---------------------------------------------------------------------------

fn title<S>(cx: &Cx, words: &str) -> El<S> {
    let t = cx.theme();
    text(words)
        .font_size(t.text.sm.size)
        .weight(t.text.weight.semibold)
        .color(t.colors.text_strong)
}

fn muted<S>(cx: &Cx, words: &str) -> El<S> {
    let t = cx.theme();
    text(words)
        .font_size(t.text.xs.size)
        .color(t.colors.text_muted)
}

/// A card with a heading and a line under it.
fn sheet<S>(cx: &Cx, head: &str, body: &str) -> El<S> {
    let t = cx.theme();
    col()
        .w_full()
        .pad(t.spacing.s4)
        .gap(t.spacing.s2)
        .radius(t.radii.large)
        .fill(t.colors.raised)
        .border(1.0, t.colors.line)
        .child(title(cx, head))
        .child(muted(cx, body))
}

fn paragraphs<S>(cx: &Cx, lines: &[&str]) -> El<S> {
    let t = cx.theme();
    let mut body = col().w_full().pad(t.spacing.s4).gap(t.spacing.s3);
    for line in lines {
        body = body.child(
            text(*line)
                .font_size(t.text.sm.size)
                .color(t.colors.text_body),
        );
    }
    body
}

fn photo<S>(picture: &Picture) -> El<S> {
    weft::image(picture)
        .fit(weft::ImageFit::Cover)
        .w_full()
        .h_full()
}

/// A panel of `height` px for the pointer to move over, with words in the middle.
fn pad<S>(cx: &Cx, key: &str, height: f32, head: &str, body: &str) -> El<S> {
    let t = cx.theme();
    col()
        .key(key)
        .w_full()
        .h(height)
        .center()
        .gap(t.spacing.s2)
        .radius(t.radii.large)
        .fill(t.colors.sunken)
        .child(title(cx, head))
        .child(muted(cx, body))
}

// ---------------------------------------------------------------------------
// Layout
// ---------------------------------------------------------------------------

const TOPICS: [&str; 9] = [
    "Typography",
    "Accessibility",
    "Motion",
    "Localisation",
    "Performance",
    "Printing",
    "Dark mode",
    "Keyboard",
    "Release notes",
];

fn topics(
    cx: &Cx,
    key: &str,
    model: &DropdownModel,
    get: fn(&mut App) -> &mut DropdownModel,
) -> El<App> {
    OverflowList::new(
        key.to_owned(),
        "Topics",
        TOPICS.len(),
        |cx: &Cx, i| Tag::new(TOPICS[i]).size(TagSize::Medium).build(cx),
        |i| {
            MenuOption::new(TOPICS[i]).on_press(move |s: &mut App, _| {
                say(s, "overflow-list", format!("Opened {}", TOPICS[i]));
            })
        },
        |n| format!("{n} more topics"),
    )
    .bind(model, get)
    .build(cx)
}

fn overflow(s: &App, cx: &Cx) -> Vec<Example> {
    let d = &s.library.scroll_fx;
    let wide = topics(cx, "topics", &d.overflow, |s| &mut st(s).overflow);
    let narrow = col()
        .w(260.0)
        .child(topics(cx, "topics-narrow", &d.overflow_narrow, |s| {
            &mut st(s).overflow_narrow
        }));
    vec![
        Example::new(
            "overflow-list-main",
            "What does not fit is counted",
            stack(
                cx,
                [
                    wide,
                    narrow,
                    note(s, cx, "overflow-list", "Open the count to reach the rest."),
                ],
            ),
        )
        .description("The same nine topics in a wide row and in one 260 px wide.")
        .code(
            r#"OverflowList::new("topics", "Topics", TOPICS.len(),
    |cx, i| Tag::new(TOPICS[i]).size(TagSize::Medium).build(cx),
    |i| MenuOption::new(TOPICS[i]),
    |n| format!("{n} more topics"))
    .bind(&s.menu, |s: &mut App| &mut s.menu)
    .build(cx)"#,
        ),
    ]
}

fn watermark(cx: &Cx) -> Vec<Example> {
    let page = Watermark::new(
        "draft",
        "DRAFT",
        sheet(
            cx,
            "Quarterly review",
            "Visits rose by a tenth over the winter, mostly on Saturdays. The reading room was \
             full on nine days, and the queue at the desk was longest between noon and two.",
        )
        .key("draft-page")
        .h(200.0),
    )
    .build(cx);
    vec![
        Example::new("watermark-main", "A page marked as a draft", page)
            .description("The words lie over the content and take no presses.")
            .code(r#"Watermark::new("draft", "DRAFT", page).build(cx)"#),
    ]
}

fn ribbon(cx: &Cx) -> Vec<Example> {
    let t = cx.theme();
    let card = |key: &str, words: &str, tone: Tone, corner: RibbonCorner, name: &str| {
        col().w(220.0).child(
            CornerRibbon::new(
                key.to_owned(),
                words,
                sheet(cx, name, "Stoneware, glazed by hand. Holds 350 ml.")
                    .min_h(t.text.md.size * 9.0)
                    .justify(weft::Justify::End),
            )
            .tone(tone)
            .corner(corner)
            .build(cx),
        )
    };
    let row = demos(cx)
        .child(card(
            "ribbon-new",
            "New",
            Tone::Accent,
            RibbonCorner::End,
            "Moss mug",
        ))
        .child(card(
            "ribbon-sale",
            "Sold out",
            Tone::Danger,
            RibbonCorner::Start,
            "Salt bowl",
        ));
    vec![
        Example::new("corner-ribbon-main", "Either corner", row)
            .description("A short word across the start or the end corner.")
            .code(r#"CornerRibbon::new("new", "New", card).corner(RibbonCorner::End).build(cx)"#),
    ]
}

// ---------------------------------------------------------------------------
// Swiping and dragging
// ---------------------------------------------------------------------------

fn swipe_actions(s: &App, cx: &Cx) -> Vec<Example> {
    let t = cx.theme();
    let d = &s.library.scroll_fx;
    // Room round the rows for the focus ring of the one in hand.
    let inset = weft_kit::foundations::Inset::of(t);
    let mut list = col()
        .key("mail")
        .w_full()
        .radius(inset.outer() + 1.0)
        .pad(inset.gap)
        .border(1.0, t.colors.line)
        .clip()
        .role(weft::Role::List)
        .label("Inbox");
    for (i, (from, subject)) in MAIL.iter().enumerate() {
        if !d.kept[i] {
            continue;
        }
        let act = |word: &'static str, glyph, tone, gone: bool| {
            SwipeAction::new(word, glyph, tone, move |s: &mut App, _| {
                if gone {
                    st(s).kept[i] = false;
                }
                say(s, "swipe-actions", format!("{word}: {from}"));
            })
        };
        let face = col()
            .w_full()
            .pad_xy(t.spacing.s4, t.spacing.s3)
            .gap(t.spacing.s1)
            .child(title(cx, from))
            .child(muted(cx, subject));
        list = list.child(
            SwipeActions::new(
                format!("mail-{i}"),
                *from,
                face,
                &d.mail[i],
                move |s: &mut App| &mut st(s).mail[i],
            )
            .leading([act("Pin", Builtin::Pin, Tone::Accent, false)])
            .trailing([
                act("Flag", Builtin::Warning, Tone::Warning, false),
                act("Delete", Builtin::Trash, Tone::Danger, true),
            ])
            .menu(format!("Actions for {from}"))
            .build(cx),
        );
    }
    let restore = Button::new("mail-restore", "Restore all")
        .variant(ButtonVariant::Ghost)
        .size(ButtonSize::Small)
        .on_press(|s: &mut App, _| st(s).kept = [true; 4])
        .build(cx);
    vec![
        Example::new(
            "swipe-actions-main",
            "An inbox",
            stack(
                cx,
                [
                    list,
                    note(s, cx, "swipe-actions", "Swipe a row either way."),
                    row().child(restore),
                ],
            ),
        )
        .description(
            "Swipe to open a side; swipe most of the way to do its outer action. Arrows, Escape \
             and the menu do the same.",
        )
        .code(
            r#"SwipeActions::new("mail-1", "Mina Park", face, &s.row, |s: &mut App| &mut s.row)
    .leading([SwipeAction::new("Pin", Builtin::Pin, Tone::Accent, pin)])
    .trailing([SwipeAction::new("Delete", Builtin::Trash, Tone::Danger, delete)])
    .menu("Actions")
    .build(cx)"#,
        ),
    ]
}

const PLACES: [(&str, &str); 4] = [
    ("Harbour walk", "4 km along the water, flat all the way."),
    ("Upper meadow", "A climb of an hour to a long view."),
    ("Old mill road", "Shade, a stream and a bench at the end."),
    ("North ridge", "Windy, steep and worth it at dusk."),
];

fn deck_words() -> SwipeDeckLabels {
    SwipeDeckLabels {
        left: "Skip".into(),
        right: "Keep".into(),
        up: "Save for later".into(),
        undo: "Undo".into(),
        empty: "No more walks today".into(),
    }
}

fn swipe_deck(s: &App, cx: &Cx) -> Vec<Example> {
    let d = &s.library.scroll_fx;
    let scenes = d.scenes.clone();
    let deck = SwipeDeck::new(
        "walks",
        "Walks near you",
        PLACES.len(),
        move |cx: &Cx, i| {
            let t = cx.theme();
            col()
                .w_full()
                .h_full()
                .child(
                    col()
                        .w_full()
                        .grow(1.0)
                        .min_h(0.0)
                        .clip()
                        .child(photo(&scenes[i])),
                )
                .child(
                    col()
                        .w_full()
                        .pad(t.spacing.s3)
                        .gap(t.spacing.s1)
                        .child(title(cx, PLACES[i].0))
                        .child(muted(cx, PLACES[i].1)),
                )
        },
        deck_words(),
        &d.deck,
        |s: &mut App| &mut st(s).deck,
    )
    .up(true)
    .on_swipe(|s: &mut App, _, (i, way)| {
        say(s, "swipe-deck", format!("{}: {way:?}", PLACES[i].0));
    })
    .build(cx);
    vec![
        Example::new(
            "swipe-deck-main",
            "A pile of cards",
            stack(
                cx,
                [
                    deck,
                    note(
                        s,
                        cx,
                        "swipe-deck",
                        "Throw the top card, or use the buttons.",
                    ),
                ],
            ),
        )
        .description("Left, right and up; Backspace or the last button brings a card back.")
        .code(
            r#"SwipeDeck::new("walks", "Walks", places.len(), card, labels, &s.deck,
    |s: &mut App| &mut s.deck)
    .up(true)
    .on_swipe(|s: &mut App, _, (index, way)| s.choose(index, way))
    .build(cx)"#,
        ),
    ]
}

fn swipe_confirm(s: &App, cx: &Cx) -> Vec<Example> {
    let d = &s.library.scroll_fx;
    let track = SwipeConfirm::new(
        "pay",
        "Slide to pay 24.00",
        "Paid",
        &d.pay,
        |s: &mut App| &mut st(s).pay,
    )
    .confirmed(d.paid)
    .on_confirm(|s: &mut App, _| {
        st(s).paid = true;
        say(s, "swipe-confirm", "Payment sent");
    })
    .build(cx);
    let again = Button::new("pay-again", "Start again")
        .variant(ButtonVariant::Ghost)
        .size(ButtonSize::Small)
        .on_press(|s: &mut App, _| {
            st(s).paid = false;
            st(s).pay.reset();
            say(s, "swipe-confirm", "Slide the thumb to the end.");
        })
        .build(cx);
    vec![
        Example::new(
            "swipe-confirm-main",
            "Slide to confirm",
            stack(
                cx,
                [
                    demos(cx).child(track).child(again),
                    note(s, cx, "swipe-confirm", "Slide the thumb to the end."),
                ],
            ),
        )
        .description("Let go early and it springs back. The arrows move it a quarter at a time.")
        .code(
            r#"SwipeConfirm::new("pay", "Slide to pay", "Paid", &s.pay, |s: &mut App| &mut s.pay)
    .confirmed(s.paid)
    .on_confirm(|s: &mut App, _| s.paid = true)
    .build(cx)"#,
        ),
    ]
}

fn drag_dismiss(s: &App, cx: &Cx) -> Vec<Example> {
    let t = cx.theme();
    let d = &s.library.scroll_fx;
    let again = |key: &str, show: fn(&mut State)| {
        Button::new(key.to_owned(), "Show again")
            .variant(ButtonVariant::Secondary)
            .size(ButtonSize::Small)
            .on_press(move |s: &mut App, _| show(st(s)))
            .build(cx)
    };
    let body = |head: &str, words: &str| {
        col()
            .w_full()
            .pad_xy(t.spacing.s4, t.spacing.s3)
            .gap(t.spacing.s1)
            .child(title(cx, head))
            .child(muted(cx, words))
    };
    let sheet_demo = if d.sheet_open {
        col().w(stage_w(cx, 320.0)).child(
            DragDismiss::new(
                "share-sheet",
                "Share",
                "Close the sheet",
                body("Share this walk", "Drag the sheet down to close it."),
                &d.sheet,
                |s: &mut App| &mut st(s).sheet,
            )
            .on_dismiss(|s: &mut App, _| {
                st(s).sheet_open = false;
                say(s, "drag-dismiss", "Sheet closed");
            })
            .build(cx),
        )
    } else {
        again("sheet-again", |d| d.sheet_open = true)
    };
    let toast_demo = if d.toast_open {
        col().w(stage_w(cx, 320.0)).child(
            DragDismiss::new(
                "saved-note",
                "Saved",
                "Dismiss",
                body("Saved to your list", "Flick it to either side."),
                &d.toast,
                |s: &mut App| &mut st(s).toast,
            )
            .way(DismissWay::Sideways)
            .on_dismiss(|s: &mut App, _| {
                st(s).toast_open = false;
                say(s, "drag-dismiss", "Notice dismissed");
            })
            .build(cx),
        )
    } else {
        again("toast-again", |d| d.toast_open = true)
    };
    vec![
        Example::new(
            "drag-dismiss-main",
            "A sheet and a notice",
            stack(
                cx,
                [
                    demos(cx)
                        .ease_height(weft::motion::Motion::spring_bouncy(0.3, 0.0))
                        .child(sheet_demo)
                        .child(toast_demo),
                    note(s, cx, "drag-dismiss", "Drag one away, or focus it and press Escape."),
                ],
            ),
        )
        .description("Let go near its place and it springs back.")
        .code(
            r#"DragDismiss::new("sheet", "Share", "Close", body, &s.sheet, |s: &mut App| &mut s.sheet)
    .way(DismissWay::Down)
    .on_dismiss(|s: &mut App, _| s.open = false)
    .build(cx)"#,
        ),
    ]
}

fn pull(s: &App, cx: &Cx) -> Vec<Example> {
    let t = cx.theme();
    let d = &s.library.scroll_fx;
    let mut items = col().w_full();
    let newest = d.loads;
    for i in (0..newest + 8).rev() {
        items = items.child(
            row()
                .w_full()
                .h(44.0)
                .shrink(0.0)
                .pad_xy(t.spacing.s4, 0.0)
                .align(Align::Center)
                .gap(t.spacing.s3)
                .child(
                    icon(Builtin::Mail)
                        .size(16.0)
                        .color(t.colors.text_muted)
                        .into(),
                )
                .child(title(cx, &format!("Message {}", i + 1))),
        );
    }
    let list = PullToRefresh::new(
        "pull",
        "Messages",
        PullLabels {
            refresh: "Refresh".into(),
            busy: "Refreshing".into(),
        },
        260.0,
        items,
        &d.pull,
        |s: &mut App| &mut st(s).pull,
    )
    .refreshing(d.refreshing)
    .on_refresh(|s: &mut App, a| {
        st(s).refreshing = true;
        say(s, "pull-to-refresh", "Refreshing");
        a.after("pull-done", 1.5, |s: &mut App, _| {
            st(s).refreshing = false;
            st(s).loads += 1;
            say(s, "pull-to-refresh", "One new message");
        });
    })
    .build(cx);
    // No clip here: it would cut the list's focus ring, and the list clips itself.
    let frame = col()
        .w_full()
        .radius(t.radii.large)
        .border(1.0, t.colors.line)
        .child(list);
    vec![
        Example::new(
            "pull-to-refresh-main",
            "Pull the list down",
            stack(
                cx,
                [
                    frame,
                    note(s, cx, "pull-to-refresh", "Drag down from the top."),
                ],
            ),
        )
        .description("F5 does the same while the list has the focus.")
        .code(
            r#"PullToRefresh::new("pull", "Messages", labels, 260.0, items,
    &s.pull, |s: &mut App| &mut s.pull)
    .refreshing(s.loading)
    .on_refresh(|s: &mut App, a| s.load(a))
    .build(cx)"#,
        ),
    ]
}

// ---------------------------------------------------------------------------
// Scrolling
// ---------------------------------------------------------------------------

fn step_card(cx: &Cx, i: usize, head: &str, body: &str) -> El<App> {
    let t = cx.theme();
    let tone = [
        t.colors.accent,
        t.colors.success,
        t.colors.warning,
        t.colors.danger,
    ][i % 4];
    col()
        .w_full()
        .h(150.0)
        .pad(t.spacing.s4)
        .gap(t.spacing.s2)
        .radius(t.radii.large)
        .fill(t.colors.overlay)
        .border(1.0, t.colors.line_strong)
        .child(
            row()
                .gap(t.spacing.s2)
                .align(Align::Center)
                .child(el().size(10.0, 10.0).radius(5.0).fill(tone))
                .child(title(cx, head)),
        )
        .child(muted(cx, body))
}

const STEPS: [(&str, &str); 4] = [
    ("Gather", "Notes, photos and measurements from the site."),
    ("Sketch", "Three layouts, each on one page."),
    ("Build", "The chosen layout at full size, in card first."),
    ("Open", "A quiet week, then the doors."),
];

fn sticky_stack(cx: &Cx) -> Vec<Example> {
    let cards: Vec<_> = STEPS
        .iter()
        .enumerate()
        .map(|(i, (h, b))| step_card(cx, i, h, b))
        .collect();
    let view = StickyStack::new("stack", "Stages of the work", 300.0, cards).build(cx);
    vec![
        Example::new("sticky-stack-main", "Cards that pile up", view)
            .description("Each card stops a little below the last one as you scroll.")
            .code(r#"StickyStack::new("stack", "Stages", 300.0, cards).peek(14.0).build(cx)"#),
    ]
}

fn section_stack(cx: &Cx) -> Vec<Example> {
    let t = cx.theme();
    let fills = [t.colors.raised, t.colors.sunken, t.colors.overlay];
    let sections: Vec<El<App>> = STEPS
        .iter()
        .take(3)
        .enumerate()
        .map(|(i, (head, body))| {
            col()
                .w_full()
                .center()
                .gap(t.spacing.s2)
                .fill(fills[i])
                .child(
                    text(*head)
                        .font_size(t.text.xl.size)
                        .weight(t.text.weight.bold)
                        .color(t.colors.text_strong),
                )
                .child(muted(cx, body))
        })
        .collect();
    let view = SectionStack::new("sections", "Chapters", 260.0, sections).build(cx);
    vec![
        Example::new("section-stack-main", "One section covers the next", view)
            .description("Each section holds still while the next slides over it.")
            .code(r#"SectionStack::new("chapters", "Chapters", 260.0, sections).build(cx)"#),
    ]
}

fn parallax(s: &App, cx: &Cx) -> Vec<Example> {
    let t = cx.theme();
    let d = &s.library.scroll_fx;
    let sky = col().w_full().linear_gradient(
        180.0,
        [
            (0.0, t.colors.accent.with_alpha(0.35)),
            (1.0, t.colors.sunken),
        ],
    );
    let range = |n: usize| photo(&d.ranges[n]);
    let words = col().w_full().align(Align::Center).pad(t.spacing.s5).child(
        text("Above the valley")
            .font_size(t.text.xl.size)
            .weight(t.text.weight.bold)
            .color(t.colors.text_strong),
    );
    let view = ParallaxLayers::new("parallax", "Above the valley", 320.0, &d.parallax, |s| {
        &mut st(s).parallax
    })
    .scene(240.0)
    .layer(0.8, sky)
    .layer(0.55, words)
    .layer(0.35, range(0))
    .layer(0.2, range(1))
    .layer(0.0, range(2))
    .content(paragraphs(
        cx,
        &[
            "The path leaves the village by the old bridge and climbs through pasture.",
            "After the second gate the slope eases and the far range comes into view.",
            "There is water at the hut, and a bench that faces west.",
            "Allow three hours there and back, more if you stop to draw.",
            "The last bus leaves the square at half past six.",
        ],
    ))
    .build(cx);
    vec![
        Example::new("parallax-layers-main", "A scene with depth", view)
            .description("Far layers lag behind as the page under them is scrolled.")
            .code(
                r#"ParallaxLayers::new("hills", "Hills", 320.0, &s.spot, |s: &mut App| &mut s.spot)
    .layer(0.8, sky)
    .layer(0.35, far_hills)
    .layer(0.0, near_hills)
    .content(article)
    .build(cx)"#,
            ),
    ]
}

fn zoom(s: &App, cx: &Cx) -> Vec<Example> {
    let d = &s.library.scroll_fx;
    let view = ZoomReveal::new(
        "zoom",
        "The harbour at dusk",
        320.0,
        photo(&d.scenes[2]),
        &d.zoom,
        |s: &mut App| &mut st(s).zoom,
    )
    .before(
        90.0,
        paragraphs(
            cx,
            &["Scroll on: the picture grows to the width of the page."],
        ),
    )
    .after(paragraphs(
        cx,
        &[
            "Taken from the end of the north pier a little after sunset.",
            "The ferry had just gone, and the water was still.",
        ],
    ))
    .build(cx);
    vec![
        Example::new("zoom-reveal-main", "A picture that grows", view)
            .description("It holds still while it grows, then the page moves on.")
            .code(
                r#"ZoomReveal::new("zoom", "Harbour", 320.0, picture, &s.spot, |s: &mut App| &mut s.spot)
    .before(90.0, lead)
    .after(caption)
    .build(cx)"#,
            ),
    ]
}

fn footer(s: &App, cx: &Cx) -> Vec<Example> {
    let t = cx.theme();
    let d = &s.library.scroll_fx;
    let content = paragraphs(
        cx,
        &[
            "Opening hours change with the season.",
            "In summer the garden stays open until nine.",
            "The workshop takes six people at a time.",
            "Booking closes the evening before.",
            "Children are welcome on Saturdays.",
            "The café shuts half an hour before we do.",
            "Bring an apron if you have one.",
            "We lend the rest.",
        ],
    )
    .fill(t.colors.raised);
    let foot = col()
        .w_full()
        .center()
        .gap(t.spacing.s2)
        .fill(t.colors.sunken)
        .child(title(cx, "Kiln Yard Studio"))
        .child(muted(cx, "12 Ferry Lane, open Tuesday to Sunday"));
    let view = FooterReveal::new(
        "footer",
        "Visit",
        280.0,
        content,
        &d.footer,
        |s: &mut App| &mut st(s).footer,
    )
    .footer(120.0, foot)
    .build(cx);
    vec![
        Example::new("footer-reveal-main", "The page lifts off its footer", view)
            .description("Scroll to the end.")
            .code(
                r#"FooterReveal::new("page", "Visit", 280.0, content, &s.spot, |s: &mut App| &mut s.spot)
    .footer(120.0, footer)
    .build(cx)"#,
            ),
    ]
}

fn story(s: &App, cx: &Cx) -> Vec<Example> {
    let t = cx.theme();
    let d = &s.library.scroll_fx;
    let steps: Vec<El<App>> = STEPS
        .iter()
        .map(|(h, b)| {
            col()
                .gap(t.spacing.s2)
                .child(title(cx, h))
                .child(muted(cx, b))
        })
        .collect();
    let scenes = d.scenes.clone();
    let view = ScrollStory::new(
        "story",
        "How a room is made",
        300.0,
        steps,
        move |cx: &Cx, i| {
            col()
                .w_full()
                .h_full()
                .radius(cx.theme().radii.medium)
                .clip()
                .child(photo(&scenes[i % scenes.len()]))
        },
        &d.story,
        |s: &mut App| &mut st(s).story,
    )
    .build(cx);
    vec![
        Example::new("scroll-story-main", "Steps beside a stage", view)
            .description("The stage stays and changes as each step comes up.")
            .code(
                r#"ScrollStory::new("story", "How it works", 300.0, steps, |cx, i| stage(cx, i),
    &s.spot, |s: &mut App| &mut s.spot)
    .build(cx)"#,
            ),
    ]
}

fn timeline(s: &App, cx: &Cx) -> Vec<Example> {
    let t = cx.theme();
    let d = &s.library.scroll_fx;
    let entries: Vec<El<App>> = [
        ("March", "The lease is signed."),
        ("April", "Walls come down and the floor is laid."),
        ("May", "Benches, shelves and the first kiln."),
        ("June", "Friends test the first classes."),
        ("July", "The doors open."),
        ("August", "A second kiln arrives."),
        ("September", "Evening classes begin."),
    ]
    .iter()
    .map(|(h, b)| {
        col()
            .gap(t.spacing.s1)
            .child(title(cx, h))
            .child(muted(cx, b))
    })
    .collect();
    let view = ScrollTimeline::new(
        "timeline",
        "The first year",
        300.0,
        entries,
        &d.timeline,
        |s: &mut App| &mut st(s).timeline,
    )
    .entry_height(80.0)
    .build(cx);
    vec![
        Example::new(
            "scroll-timeline-main",
            "A line that fills as you read",
            view,
        )
        .description("Each dot lights when the line reaches it.")
        .code(
            r#"ScrollTimeline::new("year", "The first year", 300.0, entries, &s.spot,
    |s: &mut App| &mut s.spot)
    .entry_height(80.0)
    .build(cx)"#,
        ),
    ]
}

fn loader_words() -> LoaderLabels {
    LoaderLabels {
        more: "Load more".into(),
        loading: "Loading more".into(),
        failed: "Could not load more".into(),
        retry: "Try again".into(),
        end: "That is everything".into(),
    }
}

fn loader(s: &App, cx: &Cx) -> Vec<Example> {
    let t = cx.theme();
    let d = &s.library.scroll_fx;
    let live = InfiniteLoader::new("loader", d.loader, loader_words())
        .on_load(|s: &mut App, a| {
            let failed = st(s).loader == LoaderState::Failed;
            st(s).loader = LoaderState::Loading;
            say(s, "infinite-loader", "Loading");
            a.after("loader-done", 1.0, move |s: &mut App, _| {
                st(s).loader = if failed {
                    LoaderState::End
                } else {
                    LoaderState::Failed
                };
                say(s, "infinite-loader", if failed { "Done" } else { "Failed" });
            });
        })
        .build(cx);
    let mut states = col().w_full().gap(t.spacing.s2);
    for (key, state) in [
        ("loader-idle", LoaderState::Idle),
        ("loader-loading", LoaderState::Loading),
        ("loader-failed", LoaderState::Failed),
        ("loader-end", LoaderState::End),
    ] {
        states = states.child(InfiniteLoader::new(key, state, loader_words()).build(cx));
    }
    vec![
        Example::new(
            "infinite-loader-main",
            "Try it",
            stack(cx, [live, note(s, cx, "infinite-loader", "Ask for more.")]),
        )
        .description("The first try fails, the second reaches the end.")
        .code(
            r#"InfiniteLoader::new("more", s.state, labels)
    .on_load(|s: &mut App, a| s.load(a))
    .build(cx)"#,
        ),
        Example::new("infinite-loader-states", "The four states", states)
            .description("All one height, so the list above does not move."),
    ]
}

// ---------------------------------------------------------------------------
// The pointer
// ---------------------------------------------------------------------------

fn magnetic(s: &App, cx: &Cx) -> Vec<Example> {
    let t = cx.theme();
    let d = &s.library.scroll_fx;
    let mut line = demos(cx).gap(t.spacing.s7).justify(weft::Justify::Center);
    for (i, (word, variant)) in [
        ("Book a visit", ButtonVariant::Primary),
        ("See the classes", ButtonVariant::Secondary),
        ("Write to us", ButtonVariant::Outline),
    ]
    .into_iter()
    .enumerate()
    {
        let button = Button::new(format!("magnet-{i}"), word)
            .variant(variant)
            .on_press(move |s: &mut App, _| say(s, "magnetic", format!("Pressed {word}")))
            .build(cx);
        line = line.child(
            Magnetic::new(
                format!("magnet-area-{i}"),
                button,
                &d.magnet[i],
                match i {
                    0 => |s: &mut App| &mut st(s).magnet[0],
                    1 => |s: &mut App| &mut st(s).magnet[1],
                    _ => |s: &mut App| &mut st(s).magnet[2],
                },
            )
            .build(cx),
        );
    }
    vec![
        Example::new(
            "magnetic-main",
            "Buttons that lean in",
            stack(
                cx,
                [
                    col().w_full().pad_xy(0.0, t.spacing.s6).child(line),
                    note(s, cx, "magnetic", "Bring the pointer near a button."),
                ],
            ),
        )
        .description("Each leans towards the pointer and springs back.")
        .code(r#"Magnetic::new("near", button, &s.spot, |s: &mut App| &mut s.spot).build(cx)"#),
    ]
}

fn spotlight(s: &App, cx: &Cx) -> Vec<Example> {
    let d = &s.library.scroll_fx;
    let panel = pad(
        cx,
        "spot-pad",
        220.0,
        "Evening classes",
        "Move the pointer over the panel.",
    );
    let view = CursorSpotlight::new("spot", panel, &d.spot, |s: &mut App| &mut st(s).spot)
        .radius(180.0)
        .build(cx);
    vec![
        Example::new("cursor-spotlight-main", "A light on the panel", view)
            .description("A soft light goes where the pointer goes.")
            .code(r#"CursorSpotlight::new("lit", panel, &s.spot, |s: &mut App| &mut s.spot).build(cx)"#),
    ]
}

fn follower(s: &App, cx: &Cx) -> Vec<Example> {
    let d = &s.library.scroll_fx;
    let picture = col()
        .key("follow-pad")
        .w_full()
        .h(240.0)
        .radius(cx.theme().radii.large)
        .clip()
        .child(photo(&d.scenes[1]));
    let view = CursorFollower::new("follow", picture, &d.follower, |s: &mut App| {
        &mut st(s).follower
    })
    .word("View")
    .build(cx);
    vec![
        Example::new(
            "cursor-follower-main",
            "A word that trails the pointer",
            view,
        )
        .description("It follows on a spring over the area it belongs to.")
        .code(
            r#"CursorFollower::new("follow", picture, &s.spot, |s: &mut App| &mut s.spot)
    .word("View")
    .build(cx)"#,
        ),
    ]
}

fn sparks(s: &App, cx: &Cx) -> Vec<Example> {
    let d = &s.library.scroll_fx;
    let panel = pad(
        cx,
        "sparks-pad",
        220.0,
        "Sweep across",
        "Sparks fly from the pointer.",
    );
    let view =
        CursorSparks::new("sparks", panel, &d.sparks, |s: &mut App| &mut st(s).sparks).build(cx);
    vec![
        Example::new("cursor-sparks-main", "Sparks", view)
            .description("Gone within half a second; none under reduced motion.")
            .code(r#"CursorSparks::new("sparks", panel, &s.trail, |s: &mut App| &mut s.trail).build(cx)"#),
    ]
}

fn image_trail(s: &App, cx: &Cx) -> Vec<Example> {
    let d = &s.library.scroll_fx;
    let panel = pad(
        cx,
        "trail-pad",
        280.0,
        "The year in pictures",
        "Move across the panel.",
    );
    let view = ImageTrail::new("trail", panel, d.scenes.clone(), &d.trail, |s: &mut App| {
        &mut st(s).trail
    })
    .build(cx);
    vec![
        Example::new("image-trail-main", "Pictures along the way", view)
            .description("The pointer leaves pictures behind, each for a moment.")
            .code(
                r#"ImageTrail::new("trail", panel, pictures, &s.trail, |s: &mut App| &mut s.trail)
    .build(cx)"#,
            ),
    ]
}

fn magnifier(s: &App, cx: &Cx) -> Vec<Example> {
    let d = &s.library.scroll_fx;
    let w = crate::doc::stage_w(cx, 420.0);
    let view = Magnifier::new(
        "loupe",
        "Hills at dusk",
        d.scenes[0].clone(),
        w,
        w / 1.5,
        &d.lens,
        |s: &mut App| &mut st(s).lens,
    )
    .build(cx);
    vec![
        Example::new("magnifier-main", "A lens over a picture", row().child(view))
            .description("Hover, or focus it, press Enter and move with the arrows.")
            .code(
                r#"Magnifier::new("loupe", "Hills", picture, 420.0, 280.0, &s.lens,
    |s: &mut App| &mut s.lens)
    .zoom(2.5)
    .build(cx)"#,
            ),
    ]
}

fn scratch(s: &App, cx: &Cx) -> Vec<Example> {
    let t = cx.theme();
    let d = &s.library.scroll_fx;
    let warm = t.colors.warning;
    let glow = if t.scheme.is_dark() { 0.11 } else { 0.2 };
    let prize = col()
        .w_full()
        .center()
        .gap(t.spacing.s3)
        .linear_gradient(
            160.0,
            [(0.0, warm.with_alpha(glow)), (1.0, warm.with_alpha(0.03))],
        )
        .child(
            row()
                .size(44.0, 44.0)
                .center()
                .radius(22.0)
                .fill(warm.with_alpha(0.18))
                .child(icon(Builtin::Gift).size(22.0).color(warm).el()),
        )
        .child(
            col()
                .center()
                .gap(t.spacing.s1)
                .child(
                    text("A free glaze firing")
                        .font_size(t.text.lg.size)
                        .weight(t.text.weight.semibold)
                        .color(t.colors.text_strong),
                )
                .child(muted(cx, "Show this at the desk before June.")),
        );
    let card = ScratchCard::new(
        "scratch",
        "Scratch to see your prize",
        prize,
        300.0,
        180.0,
        &d.scratch,
        |s: &mut App| &mut st(s).scratch,
    )
    .on_reveal(|s: &mut App, _| say(s, "scratch-card", "Revealed"))
    .build(cx);
    let again = Button::new("scratch-again", "Cover it again")
        .variant(ButtonVariant::Secondary)
        .size(ButtonSize::Small)
        .on_press(|s: &mut App, _| {
            st(s).scratch.reset();
            say(s, "scratch-card", "Drag over the cover.");
        })
        .build(cx);
    vec![
        Example::new(
            "scratch-card-main",
            "Wipe the cover off",
            stack(
                cx,
                [
                    card,
                    // As wide as the card, so the button ends where it does.
                    row()
                        .w(300.0)
                        .align(Align::Center)
                        .justify(Justify::SpaceBetween)
                        .child(note(s, cx, "scratch-card", "Drag over the cover."))
                        .child(again),
                ],
            ),
        )
        .description("Past half, the rest goes too. Enter takes it all off.")
        .code(
            r#"ScratchCard::new("prize", "Scratch to reveal", prize, 300.0, 180.0, &s.cover,
    |s: &mut App| &mut s.cover)
    .on_reveal(|s: &mut App, _| s.won = true)
    .build(cx)"#,
        ),
    ]
}

fn beam(cx: &Cx) -> Vec<Example> {
    let t = cx.theme();
    let card = |key: &str, head: &str, body: &str, style: BeamStyle, tone: Tone| {
        let words = col()
            .w_full()
            .min_h(120.0)
            .pad(t.spacing.s4)
            .gap(t.spacing.s2)
            .child(title(cx, head))
            .child(muted(cx, body));
        col().w(250.0).child(
            BorderBeam::new(key.to_owned(), words)
                .style(style)
                .tone(tone)
                .build(cx),
        )
    };
    let line = demos(cx)
        .child(card(
            "beam",
            "Members",
            "A light runs round the card worth looking at.",
            BeamStyle::Beam,
            Tone::Accent,
        ))
        .child(card(
            "glow",
            "Season pass",
            "Or the whole border glows, two colours turning.",
            BeamStyle::Glow,
            Tone::Warning,
        ));
    vec![
        Example::new("border-beam-main", "A light and a glow", line)
            .description("Drawn by a shader on the renderer's clock; still under reduced motion.")
            .code(
                r#"BorderBeam::new("pass", content)
    .style(BeamStyle::Glow)
    .tone(Tone::Warning)
    .build(cx)"#,
            ),
    ]
}
