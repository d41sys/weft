//! Finding text in a conversation, with no window: what a search finds in text that is built
//! and in rows of a long list that are not, how it folds case, accents and width, and where the
//! current match is brought to.

use std::cell::RefCell;
use std::rc::Rc;

use weft_core::{
    Align, Cx, El, FindOptions, FindStatus, KeyEvent, Rect, Runtime, col, list, row, text,
    text_field,
};
use weft_gfx::{Cmd, Paint};

struct Chat {
    count: usize,
    /// What row `i` says, for the rows that are not the usual ones.
    special: Vec<(usize, String)>,
    status: Option<FindStatus>,
}

fn says(s: &Chat, i: usize) -> String {
    s.special.iter().find(|(r, _)| *r == i).map_or_else(
        || format!("Message number {i} says hello"),
        |(_, t)| t.clone(),
    )
}

fn view(s: &Chat, _: &Cx) -> El<Chat> {
    col().w(380.0).h(400.0).pad(10.0).selectable().child(
        col()
            .key("sc")
            .w(360.0)
            .h(380.0)
            .scroll_y()
            .align(Align::Start)
            .child(
                list(
                    "l",
                    s.count,
                    |i| format!("r{i}"),
                    |s: &Chat, _: &Cx, i| {
                        row().h(30.0).child(text(says(s, i)).key(format!("t{i}")))
                    },
                )
                .row_text(|s: &Chat, i| says(s, i)),
            ),
    )
}

fn chat(count: usize, special: &[(usize, &str)]) -> Runtime<Chat> {
    Runtime::new(
        Chat {
            count,
            special: special.iter().map(|(i, t)| (*i, t.to_string())).collect(),
            status: None,
        },
        view,
        (400.0, 400.0),
        1.0,
        false,
    )
}

/// Frames go by, as they do for a person, until the row with this text is built: rows come a few
/// to a frame, and the view is brought to a match once its row is.
fn until_built<S: 'static>(rt: &mut Runtime<S>, key: &str) {
    for _ in 0..200 {
        rt.frame();
        if rt.rect_of(key).is_some() {
            rt.frame();
            return;
        }
    }
    panic!("the row with {key} was not built after 200 frames");
}

fn plain() -> FindOptions {
    FindOptions::default()
}

/// The boxes drawn for matches: (box, is it the current one).
fn marks(rt: &mut Runtime<Chat>) -> Vec<(Rect, bool)> {
    let warn = rt.theme().colors.warning;
    rt.frame()
        .cmds
        .iter()
        .filter_map(|c| match c {
            Cmd::Rect {
                rect,
                paint: Paint::Solid(p),
                ..
            } if (p.r, p.g, p.b) == (warn.r, warn.g, warn.b) => Some((*rect, p.a > 0.5)),
            _ => None,
        })
        .collect()
}

#[test]
fn rows_that_are_not_built_are_searched_by_their_text_and_the_view_goes_to_the_match() {
    let mut rt = chat(5000, &[(4321, "The needle is here")]);
    assert!(rt.rect_of("t4321").is_none(), "row 4321 is not built");
    let found = rt.find("NEEDLE", &plain());
    assert_eq!(found.len(), 1);
    assert_eq!(
        found[0].path.last().map(String::as_str),
        Some("r4321"),
        "the path names the row by its key: {:?}",
        found[0].path
    );
    assert_eq!(found[0].range, 4..10);
    // The row is built now, and its match is in the middle of the scroll view, to a row.
    until_built(&mut rt, "t4321");
    let sc = rt.rect_of("sc").unwrap();
    let boxes = marks(&mut rt);
    let (word, _) = boxes
        .iter()
        .find(|(_, c)| *c)
        .expect("the current match is drawn");
    let mid = word.y + word.h / 2.0;
    assert!(
        (mid - (sc.y + sc.h / 2.0)).abs() <= 1.0,
        "the match is at {mid}, the middle of the view is {}",
        sc.y + sc.h / 2.0
    );
    assert_eq!(
        boxes.len(),
        1,
        "one match, and it is the current one: {boxes:?}"
    );
    let node = rt.tree();
    let json = node.to_string();
    assert!(json.contains(r#""found":[[4,10,"current"]]"#), "{json}");
}

#[test]
fn the_count_does_not_depend_on_what_is_built_and_next_goes_round() {
    let mut rt = chat(
        3000,
        &[
            (2, "an apple"),
            (1500, "apple pie, apple tart"),
            (2999, "Apple"),
        ],
    );
    let found = rt.find("apple", &plain());
    assert_eq!(found.len(), 4);
    assert_eq!(rt.find_status().unwrap().current, Some(0));
    assert_eq!(rt.find_next(), Some(1));
    until_built(&mut rt, "t1500");
    assert!(
        rt.rect_of("t1500").is_some(),
        "the row of the second is built"
    );
    assert_eq!(rt.find_next(), Some(2));
    // The third is the second of that row: its second `apple` is the current one.
    let json = rt.tree().to_string();
    assert!(json.contains(r#"[0,5],[11,16,"current"]"#), "{json}");
    assert_eq!(rt.find_next(), Some(3));
    until_built(&mut rt, "t2999");
    assert!(rt.rect_of("t2999").is_some());
    assert_eq!(rt.find_next(), Some(0), "after the last, the first");
    assert_eq!(rt.find_prev(), Some(3), "and before the first, the last");
    until_built(&mut rt, "t2999");
    let sc = rt.rect_of("sc").unwrap();
    let t = rt.rect_of("t2999").unwrap();
    assert!(
        t.y + t.h <= sc.y + sc.h + 0.5,
        "the last row cannot be centred, and is at the end: {t:?} {sc:?}"
    );
}

#[test]
fn the_current_match_is_centred_once_its_row_has_been_built_and_measured() {
    // Rows that are not the height that was guessed for them: once built, the match is moved to
    // the middle again.
    struct Tall;
    let mut rt = Runtime::new(
        Tall,
        |_: &Tall, _: &Cx| {
            col().w(300.0).h(300.0).selectable().child(
                col()
                    .key("sc")
                    .w(300.0)
                    .h(300.0)
                    .scroll_y()
                    .align(Align::Start)
                    .child(
                        list(
                            "l",
                            400,
                            |i| format!("r{i}"),
                            |_: &Tall, _: &Cx, i| {
                                let lines = 1 + i % 5;
                                col().child(
                                    text(
                                        (0..lines)
                                            .map(|l| {
                                                if l == lines - 1 {
                                                    "tail marker"
                                                } else {
                                                    "filler line"
                                                }
                                            })
                                            .collect::<Vec<_>>()
                                            .join("\n"),
                                    )
                                    .key(format!("t{i}")),
                                )
                            },
                        )
                        .row_text(|_: &Tall, i| {
                            let lines = 1 + i % 5;
                            (0..lines)
                                .map(|l| {
                                    if l == lines - 1 {
                                        "tail marker"
                                    } else {
                                        "filler line"
                                    }
                                })
                                .collect::<Vec<_>>()
                                .join("\n")
                        }),
                    ),
            )
        },
        (300.0, 300.0),
        1.0,
        false,
    );
    rt.find("tail", &plain());
    for target in [3usize, 200, 399] {
        // Walk to the row whose number is `target` by the order of rows with a match: every row
        // has one.
        while rt.find_status().unwrap().current != Some(target) {
            rt.find_next();
        }
        until_built(&mut rt, &format!("t{target}"));
        let t = rt.rect_of(&format!("t{target}")).expect("built");
        let sc = rt.rect_of("sc").unwrap();
        let lines = 1 + target % 5;
        let line = t.h / lines as f32;
        let at = t.y + t.h - line / 2.0;
        let max = target == 399;
        if !max {
            assert!(
                (at - (sc.y + sc.h / 2.0)).abs() <= 2.0,
                "row {target}: its match is at {at}, the middle is {}",
                sc.y + sc.h / 2.0
            );
        }
    }
}

#[test]
fn a_query_without_accents_finds_the_accented_word_in_built_text() {
    let mut rt = Runtime::new(
        (),
        |_: &(), _: &Cx| {
            col()
                .w(300.0)
                .pad(10.0)
                .selectable()
                .child(text("Un Café, deux cafés.").key("a"))
                .child(text("ＣＡＦＥ in full width").key("b"))
                .child(text("nothing here").key("c"))
        },
        (320.0, 200.0),
        1.0,
        false,
    );
    let found = rt.find("cafe", &plain());
    let ranges: Vec<_> = found.iter().map(|m| m.range.clone()).collect();
    assert_eq!(ranges, [3..7, 14..18, 0..4]);
    let json = rt.tree().to_string();
    assert!(
        json.contains(r#""found":[[3,7,"current"],[14,18]]"#),
        "{json}"
    );
    assert!(json.contains(r#""found":[[0,4]]"#), "{json}");
    // With accents counting, the plain word is not the accented one.
    let strict = FindOptions {
        accent_sensitive: true,
        width_sensitive: true,
        ..FindOptions::default()
    };
    assert!(rt.find("cafe", &strict).is_empty());
    assert_eq!(rt.find("café", &strict).len(), 2);
}

#[test]
fn the_matches_are_drawn_where_the_text_is_and_the_text_does_not_move() {
    let mut rt = chat(20, &[(3, "find the cat, the other cat")]);
    let before = rt.rect_of("t3").unwrap();
    rt.find("cat", &plain());
    let boxes = marks(&mut rt);
    assert_eq!(boxes.len(), 2, "two matches");
    assert_eq!(
        boxes.iter().filter(|(_, c)| *c).count(),
        1,
        "one of them is the current"
    );
    assert_eq!(rt.rect_of("t3").unwrap(), before, "text stays where it was");
    let word = |r: &Rect| r.y >= before.y - 1.0 && r.y + r.h <= before.y + before.h + 1.0;
    assert!(
        boxes.iter().all(|(r, _)| word(r)),
        "{boxes:?} on {before:?}"
    );
    let first = boxes.iter().find(|(_, c)| *c).unwrap().0;
    let second = boxes
        .iter()
        .map(|(r, _)| r)
        .max_by(|a, b| a.x.total_cmp(&b.x))
        .unwrap();
    assert!(
        second.x > first.x + 40.0,
        "the other match is further along"
    );
    rt.find_clear();
    assert!(marks(&mut rt).is_empty());
    assert!(!rt.tree().to_string().contains("\"found\""));
}

#[test]
fn text_that_cannot_be_selected_is_not_searched() {
    let mut rt = Runtime::new(
        (),
        |_: &(), _: &Cx| {
            col()
                .w(300.0)
                .pad(10.0)
                .child(col().selectable().child(text("a needle").key("yes")))
                .child(text("a needle").key("no"))
                .child(text_field("f").value("needle in a field"))
        },
        (320.0, 200.0),
        1.0,
        false,
    );
    assert_eq!(rt.find("needle", &plain()).len(), 1);
}

#[test]
fn a_search_follows_the_state_and_tells_the_app_how_many_matches_it_has() {
    let mut rt = chat(100, &[(5, "a cat")]);
    let seen = Rc::new(RefCell::new(Vec::new()));
    let log = seen.clone();
    rt.on_find(move |s: &mut Chat, st: &FindStatus| {
        s.status = Some(st.clone());
        log.borrow_mut().push((st.count, st.current));
    });
    rt.find("cat", &plain());
    rt.frame();
    assert_eq!(seen.borrow().last(), Some(&(1, Some(0))));
    // A new message arrives that has the word: the count follows, and the match stays.
    rt.update(|s, _| {
        s.special.push((7, "cat and cat".into()));
    });
    rt.frame();
    assert_eq!(seen.borrow().last(), Some(&(3, Some(0))));
    let status = rt.find_status().unwrap();
    assert_eq!(status.query, "cat");
    rt.update(|_, a| a.find_next());
    rt.frame();
    assert_eq!(seen.borrow().last(), Some(&(3, Some(1))));
    // An empty query ends it.
    rt.update(|_, a| a.find("", FindOptions::default()));
    rt.frame();
    assert_eq!(rt.find_status(), None);
    assert!(marks(&mut rt).is_empty());
}

#[test]
fn a_find_field_drives_the_search_with_keys() {
    struct App {
        query: String,
        status: Option<FindStatus>,
    }
    let mut rt = Runtime::new(
        App {
            query: String::new(),
            status: None,
        },
        |s: &App, _: &Cx| {
            col()
                .w(380.0)
                .h(300.0)
                .child(
                    text_field("q")
                        .value(&s.query)
                        .on_change(|s: &mut App, a, v| {
                            s.query = v.to_string();
                            a.find(v, FindOptions::default());
                        })
                        .on_submit(|_: &mut App, a| a.find_next()),
                )
                .child(
                    text(s.status.as_ref().map_or("none".into(), |s| {
                        format!("{} of {}", s.current.map_or(0, |c| c + 1), s.count)
                    }))
                    .key("status"),
                )
                .child(
                    col()
                        .selectable()
                        .w(380.0)
                        .child(text("one two two three two").key("body")),
                )
        },
        (400.0, 300.0),
        1.0,
        false,
    );
    rt.on_find(|s: &mut App, st: &FindStatus| s.status = Some(st.clone()));
    rt.focus("q");
    rt.type_text("two");
    rt.frame();
    assert!(rt.tree().to_string().contains("1 of 3"));
    rt.key_down(&KeyEvent::new("Enter"));
    rt.frame();
    assert!(rt.tree().to_string().contains("2 of 3"));
}

/// What scrolling ten steps costs, in rows built and texts shaped.
fn scroll_cost(rt: &mut Runtime<Chat>) -> (u64, u64) {
    let before = rt.stats();
    for _ in 0..10 {
        rt.scroll_by("sc", 0.0, 90.0);
        rt.frame();
    }
    let after = rt.stats();
    assert_eq!(
        after.views_run, before.views_run,
        "scrolling does not run the view"
    );
    (
        after.rows_built - before.rows_built,
        after.texts_shaped - before.texts_shaped,
    )
}

#[test]
fn a_long_conversation_costs_a_frame_what_the_rows_in_view_cost() {
    let mut plain_rt = chat(60_000, &[(59_000, "the rare word")]);
    plain_rt.frame();
    let baseline = scroll_cost(&mut plain_rt);
    let mut rt = chat(60_000, &[(59_000, "the rare word")]);
    rt.frame();
    assert_eq!(rt.find("rare", &plain()).len(), 1);
    until_built(&mut rt, "t59000");
    assert!(
        rt.stats().elements_alive < 200,
        "elements alive: {}",
        rt.stats().elements_alive
    );
    // Back to the top, so that the scroll is the same one.
    rt.scroll_by("sc", 0.0, -1.0e9);
    until_built(&mut rt, "t0");
    let with_search = scroll_cost(&mut rt);
    assert!(
        with_search.0 <= baseline.0 + 5 && with_search.1 <= baseline.1 + 10,
        "with a search on {with_search:?}, without {baseline:?}"
    );
    assert!(with_search.0 <= 60, "rows built: {}", with_search.0);
}

#[test]
fn row_text_match_with_no_selectable_built_text_settles_idle() {
    // Row 0's `row_text` contains metadata ("needle") that does not appear in any selectable
    // built text node inside the row: `reveal_match_step` must settle cleanly without retrying
    // forever.
    let mut rt = Runtime::new(
        (),
        |_: &(), _: &Cx| {
            col().w(300.0).h(200.0).selectable().child(
                col()
                    .key("sc")
                    .w(300.0)
                    .h(200.0)
                    .scroll_y()
                    .align(Align::Start)
                    .child(
                        list(
                            "l",
                            20,
                            |i| format!("r{i}"),
                            |_: &(), _: &Cx, i| {
                                row()
                                    .h(30.0)
                                    .child(text(format!("visible row {i}")).key(format!("t{i}")))
                            },
                        )
                        .row_text(|_: &(), i| {
                            if i == 0 {
                                "metadata needle".into()
                            } else {
                                format!("visible row {i}")
                            }
                        }),
                    ),
            )
        },
        (300.0, 200.0),
        1.0,
        false,
    );
    rt.frame();
    assert!(rt.rect_of("t0").is_some(), "row 0 is already built");
    let found = rt.find("needle", &plain());
    assert_eq!(found.len(), 1);
    rt.frame();
    assert!(
        !rt.is_animating(),
        "metadata-only row match must settle to 0 Hz idle"
    );

    // An unbuilt row match in a list with no surrounding scroll view also settles cleanly.
    let mut no_scroll = Runtime::new(
        (),
        |_: &(), _: &Cx| {
            col().w(300.0).h(200.0).selectable().child(
                list(
                    "l",
                    500,
                    |i| format!("r{i}"),
                    |_: &(), _: &Cx, i| row().h(30.0).child(text(format!("row {i}"))),
                )
                .row_text(|_: &(), i| {
                    if i == 450 {
                        "far needle".into()
                    } else {
                        format!("row {i}")
                    }
                }),
            )
        },
        (300.0, 200.0),
        1.0,
        false,
    );
    no_scroll.frame();
    assert_eq!(no_scroll.find("needle", &plain()).len(), 1);
    no_scroll.frame();
    assert!(
        !no_scroll.is_animating(),
        "unbuilt row without scroller must settle to 0 Hz idle"
    );
}

#[test]
fn matches_appearing_after_zero_match_search_select_the_first_and_highlight_it() {
    let mut rt = chat(20, &[]);
    let seen = Rc::new(RefCell::new(Vec::new()));
    let log = seen.clone();
    rt.on_find(move |s: &mut Chat, st: &FindStatus| {
        s.status = Some(st.clone());
        log.borrow_mut().push((st.count, st.current));
    });

    assert!(rt.find("zebra", &plain()).is_empty());
    rt.frame();
    assert_eq!(
        rt.find_status(),
        Some(FindStatus {
            query: "zebra".into(),
            count: 0,
            current: None,
        })
    );
    assert_eq!(seen.borrow().last(), Some(&(0, None)));
    assert!(marks(&mut rt).is_empty());

    // A match appears while the search is active: index 0 becomes current and is highlighted.
    rt.update(|s, _| {
        s.special.push((2, "a zebra appears".into()));
    });
    rt.frame();
    assert_eq!(
        rt.find_status(),
        Some(FindStatus {
            query: "zebra".into(),
            count: 1,
            current: Some(0),
        })
    );
    assert_eq!(seen.borrow().last(), Some(&(1, Some(0))));
    let boxes = marks(&mut rt);
    assert_eq!(boxes.len(), 1, "one match is drawn");
    assert!(boxes[0].1, "the newly appearing match is marked current");
    assert!(rt.tree().to_string().contains(r#""current""#));

    // Matches disappear -> current becomes None; new matches appear -> current resets to Some(0).
    rt.update(|s, _| s.special.clear());
    rt.frame();
    assert_eq!(seen.borrow().last(), Some(&(0, None)));

    rt.update(|s, _| {
        s.special.push((1, "first zebra".into()));
        s.special.push((3, "second zebra".into()));
    });
    rt.frame();
    assert_eq!(
        rt.find_status(),
        Some(FindStatus {
            query: "zebra".into(),
            count: 2,
            current: Some(0),
        })
    );
    assert_eq!(seen.borrow().last(), Some(&(2, Some(0))));
    let boxes = marks(&mut rt);
    assert_eq!(boxes.len(), 2);
    assert_eq!(boxes.iter().filter(|(_, current)| *current).count(), 1);
}

#[test]
fn unbuilt_row_match_in_scroll_x_clamped_or_capped_list_settles_idle() {
    // 1. Virtual list inside a horizontal-only `.scroll_x()` container (`max_y == 0`):
    //    unbuilt row 450 cannot be scrolled into view, so find must settle cleanly to 0 Hz idle.
    let mut scroll_x_rt = Runtime::new(
        (),
        |_: &(), _: &Cx| {
            col().w(300.0).h(200.0).selectable().child(
                col()
                    .key("scx")
                    .w(300.0)
                    .h(200.0)
                    .scroll_x()
                    .align(Align::Start)
                    .child(
                        list(
                            "l",
                            500,
                            |i| format!("r{i}"),
                            |_: &(), _: &Cx, i| row().h(30.0).child(text(format!("row {i}"))),
                        )
                        .row_text(|_: &(), i| {
                            if i == 450 {
                                "horizontal needle".into()
                            } else {
                                format!("row {i}")
                            }
                        }),
                    ),
            )
        },
        (300.0, 200.0),
        1.0,
        false,
    );
    scroll_x_rt.frame();
    assert!(scroll_x_rt.rect_of("r450").is_none(), "row 450 is unbuilt");
    assert_eq!(scroll_x_rt.find("needle", &plain()).len(), 1);
    scroll_x_rt.frame();
    assert!(
        scroll_x_rt.rect_of("r450").is_none(),
        "row 450 remains unbuilt in `.scroll_x()` container"
    );
    assert!(
        !scroll_x_rt.is_animating(),
        "unbuilt row in `.scroll_x()` container must settle to 0 Hz idle"
    );

    // 2. Vertically clamped scroll region where `max_y` stops well before the matching row:
    //    the scroll view moves as far as it can and then settles to 0 Hz idle.
    let mut clamped_rt = Runtime::new(
        (),
        |_: &(), _: &Cx| {
            col().w(300.0).h(200.0).selectable().child(
                col()
                    .key("sc_clamped")
                    .w(300.0)
                    .h(200.0)
                    .scroll_y()
                    .align(Align::Start)
                    .child(
                        col().w(300.0).h(320.0).child(
                            list(
                                "l",
                                500,
                                |i| format!("r{i}"),
                                |_: &(), _: &Cx, i| row().h(30.0).child(text(format!("row {i}"))),
                            )
                            .h(320.0)
                            .row_text(|_: &(), i| {
                                if i == 450 {
                                    "clamped needle".into()
                                } else {
                                    format!("row {i}")
                                }
                            }),
                        ),
                    ),
            )
        },
        (300.0, 200.0),
        1.0,
        false,
    );
    clamped_rt.frame();
    assert!(clamped_rt.rect_of("r450").is_none(), "row 450 is unbuilt");
    assert_eq!(clamped_rt.find("needle", &plain()).len(), 1);
    for _ in 0..180 {
        clamped_rt.advance(1.0 / 30.0);
        if !clamped_rt.is_animating() {
            break;
        }
    }
    assert!(
        clamped_rt.rect_of("r450").is_none(),
        "row 450 remains unbuilt in clamped scroller"
    );
    assert!(
        !clamped_rt.is_animating(),
        "unbuilt row in vertically clamped scroller must settle to 0 Hz idle"
    );

    // 3. `MAX_BUILT`-capped virtual list (zero-height rows hit the 1024-row cap):
    //    unbuilt row 1500 beyond the cap cannot be built, so find must settle to 0 Hz idle.
    let mut capped_rt = Runtime::new(
        (),
        |_: &(), _: &Cx| {
            col().w(300.0).h(200.0).selectable().child(
                col()
                    .key("sc_capped")
                    .w(300.0)
                    .h(200.0)
                    .scroll_y()
                    .align(Align::Start)
                    .child(
                        list(
                            "l",
                            2000,
                            |i| format!("r{i}"),
                            |_: &(), _: &Cx, _| row().h(0.0),
                        )
                        .row_text(|_: &(), i| {
                            if i == 1500 {
                                "capped needle".into()
                            } else {
                                format!("row {i}")
                            }
                        }),
                    ),
            )
        },
        (300.0, 200.0),
        1.0,
        false,
    );
    capped_rt.set_row_budget(usize::MAX);
    capped_rt.frame();
    assert!(
        capped_rt.rect_of("r1023").is_some() && capped_rt.rect_of("r1500").is_none(),
        "list hit MAX_BUILT (1024) cap while row 1500 remains unbuilt"
    );
    assert_eq!(capped_rt.find("needle", &plain()).len(), 1);
    for _ in 0..180 {
        capped_rt.advance(1.0 / 30.0);
        if !capped_rt.is_animating() {
            break;
        }
    }
    assert!(
        capped_rt.rect_of("r1500").is_none(),
        "row 1500 remains unbuilt past MAX_BUILT cap"
    );
    assert!(
        !capped_rt.is_animating(),
        "unbuilt row past MAX_BUILT cap must settle to 0 Hz idle"
    );
}

#[test]
fn low_row_budget_placeholder_match_still_reveals_and_settles() {
    let mut rt = chat(
        1000,
        &[
            (750, "The budgeted needle is here"),
            (999, "The bottom placeholder needle"),
        ],
    );
    rt.set_row_budget(1);
    rt.frame();
    assert!(rt.rect_of("t750").is_none(), "row 750 starts unbuilt");

    let found = rt.find("needle", &plain());
    assert_eq!(found.len(), 2);
    until_built(&mut rt, "t750");

    let sc = rt.rect_of("sc").unwrap();
    let boxes = marks(&mut rt);
    let (word, _) = boxes
        .iter()
        .find(|(_, c)| *c)
        .expect("the current match is drawn once built");
    let mid = word.y + word.h / 2.0;
    assert!(
        (mid - (sc.y + sc.h / 2.0)).abs() <= 1.0,
        "match at {mid}, middle of view is {}",
        sc.y + sc.h / 2.0
    );

    // Jump to the last row (off-center at the bottom edge), which stays a placeholder across
    // multiple frames under `set_row_budget(1)` before being built and revealed.
    assert_eq!(rt.find_next(), Some(1));
    assert!(
        rt.rect_of("t999").is_none(),
        "row 999 starts as a placeholder on the first frame under a tight row budget"
    );
    until_built(&mut rt, "t999");
    let t = rt.rect_of("t999").unwrap();
    assert!(
        t.y + t.h <= sc.y + sc.h + 0.5 && t.y >= sc.y - 0.5,
        "last row is revealed inside the viewport: {t:?} in {sc:?}"
    );

    for _ in 0..240 {
        rt.advance(1.0 / 30.0);
        if !rt.is_animating() {
            break;
        }
    }
    assert!(
        !rt.is_animating(),
        "budgeted virtual list match must settle cleanly to 0 Hz idle"
    );
}
