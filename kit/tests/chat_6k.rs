//! 6,000-message virtualized chat `Role::Feed` & 0 Hz idle gate (#218).
//!
//! Verifies that a 6,000-message conversation backed by `list(..)` with `Role::Feed` and
//! `.a11y_items(..)` keeps live elements well below 400 across start/middle/end scroll positions,
//! exposes `Role::Feed` with `set_size == 6000` in the accessibility tree, and rests at 0 Hz idle.

#![forbid(unsafe_code)]

mod common;

use accesskit::Role as AkRole;
use weft::{Align, Cx, El, Role, Runtime, col, list, text};

const MESSAGE_COUNT: usize = 6_000;

struct Msg {
    who: &'static str,
    body: String,
    time: String,
}

struct Chat6k {
    messages: Vec<Msg>,
    views: std::cell::Cell<u32>,
}

fn make_messages() -> Vec<Msg> {
    const PEOPLE: [&str; 3] = ["Ada", "Abel", "Zed"];
    const LINES: [&str; 4] = [
        "Can you send the résumé before Friday?",
        "The new build is green, ship it.",
        "Reviewing the virtualized feed layout and accessibility metrics now.",
        "Confirmed 0 Hz idle after scrolling across 6,000 messages.",
    ];
    (0..MESSAGE_COUNT)
        .map(|i| Msg {
            who: PEOPLE[i % PEOPLE.len()],
            body: format!("#{i}: {}", LINES[i % LINES.len()]),
            time: format!("{}:{:02}", 9 + (i / 60) % 12, i % 60),
        })
        .collect()
}

fn message_row(s: &Chat6k, cx: &Cx, i: usize) -> El<Chat6k> {
    let t = cx.theme();
    let c = &t.colors;
    let m = &s.messages[i];
    let time = text(m.time.clone())
        .font_size(t.text.sm.size)
        .color(c.text_faint)
        .margin_start(t.spacing.s2);
    col()
        .key(format!("msg-{i}"))
        .w_full()
        .pad_xy(t.spacing.s3, t.spacing.s2)
        .child(
            text(m.who)
                .font_size(t.text.sm.size)
                .weight(t.text.weight.semibold)
                .color(c.text_strong),
        )
        .child(
            text(m.body.clone())
                .key(format!("body-{i}"))
                .w_full()
                .font_size(t.text.md.size)
                .color(c.text_body)
                .trailing(time),
        )
}

fn view(s: &Chat6k, cx: &Cx) -> El<Chat6k> {
    s.views.set(s.views.get() + 1);
    let t = cx.theme();
    let c = &t.colors;
    let count = s.messages.len();
    col()
        .w_full()
        .h(410.0)
        .fill(c.raised)
        .border(1.0, c.line)
        .radius(t.radii.large)
        .clip()
        .child(
            col()
                .key("chat-6k-scroll")
                .w_full()
                .grow(1.0)
                .scroll_y()
                .pad_xy(0.0, t.spacing.s1)
                .child(
                    list(
                        "chat-6k",
                        count,
                        |i| format!("m{i}"),
                        |s: &Chat6k, cx: &Cx, i| message_row(s, cx, i),
                    )
                    .w_full()
                    .role(Role::Feed)
                    .label("Conversation")
                    .a11y_items(count, Some)
                    .estimate(|_| 50.0)
                    .row_text(|s: &Chat6k, i| {
                        format!("{}\n{}", s.messages[i].who, s.messages[i].body)
                    }),
                ),
        )
}

fn settle(rt: &mut Runtime<Chat6k>) {
    rt.frame();
    for _ in 0..120 {
        if !rt.is_settling() {
            break;
        }
        rt.advance(1.0 / 60.0);
        rt.frame();
    }
    assert!(!rt.is_settling(), "6k chat feed must settle cleanly");
}

fn assert_idle(rt: &mut Runtime<Chat6k>, stage: &str) {
    assert!(!rt.is_settling(), "{stage}: runtime must not be settling");
    assert!(!rt.is_animating(), "{stage}: runtime must not be animating");
    assert!(!rt.is_dirty(), "{stage}: runtime must not be dirty");
    assert!(
        rt.frame_delay().is_none(),
        "{stage}: frame_delay must be None at idle"
    );
    assert!(
        rt.a11y_delay().is_none(),
        "{stage}: a11y_delay must be None at idle"
    );
    assert!(
        rt.spell_delay().is_none(),
        "{stage}: spell_delay must be None at idle"
    );
    assert!(
        rt.media_delay().is_none(),
        "{stage}: media_delay must be None at idle"
    );

    let views_before = rt.state().views.get();
    for _ in 0..60 {
        rt.advance(1.0 / 60.0);
    }
    assert_eq!(
        rt.state().views.get(),
        views_before,
        "{stage}: idle frames must not re-run view (0 Hz idle)"
    );
}

fn assert_feed_a11y(rt: &mut Runtime<Chat6k>, expected_row: usize, stage: &str) {
    let update = rt.a11y_tree_update();
    let feed_ak = update
        .nodes
        .iter()
        .find(|(_, n)| n.role() == AkRole::Feed && n.label() == Some("Conversation"))
        .unwrap_or_else(|| panic!("{stage}: AccessKit tree must expose Role::Feed"));
    assert_eq!(
        feed_ak.1.size_of_set(),
        Some(MESSAGE_COUNT),
        "{stage}: AccessKit Feed node must report size_of_set == {MESSAGE_COUNT}"
    );

    let feed = common::node(rt, "chat-6k");
    assert_eq!(feed["role"], "feed", "{stage}: role must be feed");
    assert_eq!(feed["name"], "Conversation", "{stage}: label must match");
    assert_eq!(
        feed["set_size"], MESSAGE_COUNT,
        "{stage}: set_size must equal {MESSAGE_COUNT}"
    );

    let row_key = format!("m{expected_row}");
    let row = common::node(rt, &row_key);
    assert_eq!(
        row["position"],
        expected_row + 1,
        "{stage}: row {row_key} must expose 1-based position"
    );
    assert_eq!(
        row["set_size"], MESSAGE_COUNT,
        "{stage}: row {row_key} must expose set_size == {MESSAGE_COUNT}"
    );
}

#[test]
fn six_thousand_message_chat_feed_stays_virtualized_accessible_and_idle() {
    let mut rt = Runtime::new(
        Chat6k {
            messages: make_messages(),
            views: std::cell::Cell::new(0),
        },
        view,
        (760.0, 500.0),
        1.0,
        false,
    );
    settle(&mut rt);

    // 1. Start of the 6,000-message feed.
    let alive_start = rt.stats().elements_alive;
    assert!(
        alive_start < 400,
        "start: elements_alive must stay < 400 (got {alive_start})"
    );
    assert_feed_a11y(&mut rt, 0, "start");
    assert_idle(&mut rt, "start");

    // 2. Middle of the 6,000-message feed.
    rt.update(|_, a| a.scroll_to_row("chat-6k", 3_000, Align::Center));
    settle(&mut rt);
    let alive_mid = rt.stats().elements_alive;
    assert!(
        alive_mid < 400,
        "middle: elements_alive must stay < 400 (got {alive_mid})"
    );
    assert!(
        rt.rect_of("m3000").is_some(),
        "middle: row 3000 should be mounted after scroll_to_row"
    );
    assert_feed_a11y(&mut rt, 3_000, "middle");
    assert_idle(&mut rt, "middle");

    // 3. End of the 6,000-message feed.
    rt.update(|_, a| a.scroll_to_row("chat-6k", MESSAGE_COUNT - 1, Align::End));
    settle(&mut rt);
    let alive_end = rt.stats().elements_alive;
    assert!(
        alive_end < 400,
        "end: elements_alive must stay < 400 (got {alive_end})"
    );
    assert!(
        rt.rect_of("m5999").is_some(),
        "end: row 5999 should be mounted after scroll_to_row"
    );
    assert_feed_a11y(&mut rt, MESSAGE_COUNT - 1, "end");
    assert_idle(&mut rt, "end");
}
