//! Other threads reach the state through a `Proxy`: their closures run on the main thread, in
//! the order they were sent, at the next turn, and nothing runs when nothing was sent.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use weft_core::{Cx, El, Runtime, col, text};
use weft_platform::Scene;

#[derive(Default)]
struct Log {
    lines: Vec<(usize, u32)>,
}

fn view(s: &Log, _: &Cx) -> El<Log> {
    col().child(text(format!("{} lines", s.lines.len())))
}

fn runtime() -> Runtime<Log> {
    Runtime::new(Log::default(), view, (200.0, 100.0), 1.0, false)
}

/// A counter that a waker bumps.
fn counting(rt: &mut Runtime<Log>) -> Arc<AtomicUsize> {
    let wakes = Arc::new(AtomicUsize::new(0));
    let w = Arc::clone(&wakes);
    Scene::attach(
        rt,
        Arc::new(move || {
            w.fetch_add(1, Ordering::SeqCst);
        }),
    );
    wakes
}

#[test]
fn a_thread_sends_a_thousand_updates_and_they_arrive_in_order_in_one_turn() {
    let mut rt = runtime();
    rt.frame();
    let before = rt.stats();
    let proxy = rt.proxy();
    std::thread::spawn(move || {
        for i in 0..1000 {
            proxy.send(move |s: &mut Log, _| s.lines.push((0, i)));
        }
    })
    .join()
    .unwrap();
    assert!(rt.is_dirty(), "something waits for the next turn");
    assert!(
        rt.state().lines.is_empty(),
        "nothing ran on the other thread"
    );

    rt.frame();
    let got: Vec<u32> = rt.state().lines.iter().map(|&(_, i)| i).collect();
    assert_eq!(got, (0..1000).collect::<Vec<_>>());
    assert_eq!(
        rt.stats().views_run,
        before.views_run + 1,
        "all of it is one turn: the view runs once"
    );
    assert!(!rt.is_dirty());
}

#[test]
fn several_threads_each_keep_their_own_order() {
    let mut rt = runtime();
    let threads: Vec<_> = (0..4)
        .map(|t| {
            let proxy = rt.proxy();
            std::thread::spawn(move || {
                for i in 0..250 {
                    proxy.send(move |s: &mut Log, _| s.lines.push((t, i)));
                }
            })
        })
        .collect();
    for t in threads {
        t.join().unwrap();
    }
    rt.frame();
    assert_eq!(rt.state().lines.len(), 1000);
    for t in 0..4 {
        let own: Vec<u32> = rt
            .state()
            .lines
            .iter()
            .filter(|&&(from, _)| from == t)
            .map(|&(_, i)| i)
            .collect();
        assert_eq!(own, (0..250).collect::<Vec<_>>(), "thread {t}");
    }
}

#[test]
fn the_window_is_woken_once_for_what_is_sent_before_the_turn_and_not_at_all_otherwise() {
    let mut rt = runtime();
    let wakes = counting(&mut rt);
    rt.frame();
    assert_eq!(wakes.load(Ordering::SeqCst), 0, "nothing was sent: no wake");

    let proxy = rt.proxy();
    std::thread::spawn(move || {
        for i in 0..1000 {
            proxy.send(move |s: &mut Log, _| s.lines.push((0, i)));
        }
    })
    .join()
    .unwrap();
    assert_eq!(wakes.load(Ordering::SeqCst), 1, "one wake covers the burst");

    // The window's turn: it polls, and the state is what was sent.
    Scene::poll(&mut rt);
    assert_eq!(rt.state().lines.len(), 1000);
    assert!(Scene::is_dirty(&rt));

    // After a turn the next send wakes again.
    rt.proxy().send(|s: &mut Log, _| s.lines.push((0, 1000)));
    assert_eq!(wakes.load(Ordering::SeqCst), 2);
}

#[test]
fn something_sent_before_the_window_opens_wakes_it_when_it_does() {
    let mut rt = runtime();
    rt.proxy().send(|s: &mut Log, _| s.lines.push((0, 1)));
    let wakes = counting(&mut rt);
    assert_eq!(wakes.load(Ordering::SeqCst), 1);
    Scene::poll(&mut rt);
    assert_eq!(rt.state().lines, [(0, 1)]);
}

#[test]
fn with_nothing_sent_no_turn_runs_anything() {
    let mut rt = runtime();
    let wakes = counting(&mut rt);
    rt.frame();
    let _proxy = rt.proxy();
    let before = rt.stats();
    for _ in 0..100 {
        rt.frame();
        rt.advance(1.0 / 60.0);
        Scene::poll(&mut rt);
        assert!(!rt.is_dirty());
    }
    let after = rt.stats();
    assert_eq!(after.views_run, before.views_run);
    assert_eq!(after.layouts_run, before.layouts_run);
    assert_eq!(after.lists_built, before.lists_built);
    assert_eq!(wakes.load(Ordering::SeqCst), 0);
}

#[test]
fn what_is_sent_can_ask_the_window_for_things_like_a_handler() {
    let mut rt = runtime();
    rt.proxy().send(|s: &mut Log, act| {
        s.lines.push((0, 7));
        act.copy("from another thread");
    });
    rt.frame();
    assert_eq!(rt.state().lines, [(0, 7)]);
    assert_eq!(rt.clipboard().as_deref(), Some("from another thread"));
}

#[test]
fn sending_to_a_runtime_that_is_gone_does_nothing_and_does_not_panic() {
    let rt = runtime();
    let proxy = rt.proxy();
    let again = proxy.clone();
    drop(rt);
    proxy.send(|s: &mut Log, _| s.lines.push((0, 1)));
    again.send(|s: &mut Log, _| s.lines.push((0, 2)));
}
