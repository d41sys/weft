//! The parts of `micro`: what a person sees and can do with them.

use crate::common;

use common::{focused, has, key, node, rect};
use weft::{Cx, El, Runtime, col};
use weft_kit::{
    ActionButton, ActionLabels, ActionState, CartButton, CartLabels, ClapButton, ClapLabels,
    CooldownModel, FollowButton, FollowLabels, IconSwapButton, PromoCode, PromoLabels, PromoModel,
    PromoStatus, PulseModel, QuantityStepper, RefreshButton, ResendButton, ResendLabels, RestModel,
    RevealKey, RevealKeyLabels, RevealKeyModel, SortButton, SortLabels, SortState, SpinModel,
    StepperLabels, UndoButton, UndoLabels, Vote, VoteButtons, VoteLabels, clock_words, short_count,
    step_quantity,
};

struct Ui {
    action: ActionState,
    presses: u32,
    playing: bool,
    saved: bool,
    sort: SortState,
    busy: bool,
    spin: SpinModel,
    undo: CooldownModel,
    log: Vec<&'static str>,
    resend: CooldownModel,
    secret: RevealKeyModel,
    promo: PromoModel,
    code: String,
    cart: u32,
    flash: PulseModel,
    qty: u32,
    claps: u64,
    mine: u32,
    burst: PulseModel,
    following: bool,
    rest: RestModel,
    vote: Vote,
}

impl Ui {
    fn new() -> Ui {
        Ui {
            action: ActionState::Idle,
            presses: 0,
            playing: false,
            saved: false,
            sort: SortState::None,
            busy: false,
            spin: SpinModel::default(),
            undo: CooldownModel::default(),
            log: Vec::new(),
            resend: CooldownModel::default(),
            secret: RevealKeyModel::default(),
            promo: PromoModel::default(),
            code: String::new(),
            cart: 0,
            flash: PulseModel::default(),
            qty: 2,
            claps: 10,
            mine: 0,
            burst: PulseModel::default(),
            following: false,
            rest: RestModel::default(),
            vote: Vote::None,
        }
    }
}

fn action_labels() -> ActionLabels {
    ActionLabels {
        idle: "Save".into(),
        busy: "Saving now".into(),
        done: "Saved".into(),
        failed: "Retry".into(),
    }
}

fn view(s: &Ui, cx: &Cx) -> El<Ui> {
    col()
        .gap(12.0)
        .pad(20.0)
        .align(weft::Align::Start)
        .child(
            ActionButton::new("action", action_labels(), s.action)
                .on_press(|s: &mut Ui, _| s.presses += 1)
                .build(cx),
        )
        .child(
            IconSwapButton::play_pause("play", "Play", "Pause", s.playing)
                .on_change(|s: &mut Ui, _, i| s.playing = i == 1)
                .build(cx),
        )
        .child(
            IconSwapButton::bookmark("mark", "Bookmark", s.saved)
                .on_change(|s: &mut Ui, _, i| s.saved = i == 1)
                .build(cx),
        )
        .child(
            SortButton::new(
                "sort",
                "Name",
                s.sort,
                SortLabels {
                    none: "Not sorted".into(),
                    ascending: "Ascending".into(),
                    descending: "Descending".into(),
                },
            )
            .on_change(|s: &mut Ui, _, next| s.sort = next)
            .build(cx),
        )
        .child(
            RefreshButton::new("refresh", "Refresh", s.busy, &s.spin, |s: &mut Ui| {
                &mut s.spin
            })
            .on_refresh(|s: &mut Ui, _| s.presses += 1)
            .build(cx),
        )
        .child(
            UndoButton::new(
                "undo",
                UndoLabels {
                    action: "Archive".into(),
                    undo: "Undo".into(),
                },
                &s.undo,
                |s: &mut Ui| &mut s.undo,
            )
            .window(3.0)
            .on_act(|s: &mut Ui, _| s.log.push("act"))
            .on_undo(|s: &mut Ui, _| s.log.push("undo"))
            .on_expire(|s: &mut Ui, _| s.log.push("expire"))
            .build(cx),
        )
        .child(
            ResendButton::new(
                "resend",
                ResendLabels {
                    resend: "Resend code".into(),
                    waiting: "Resend in".into(),
                },
                &s.resend,
                |s: &mut Ui| &mut s.resend,
            )
            .cooldown(2.0)
            .on_resend(|s: &mut Ui, _| s.log.push("sent"))
            .build(cx),
        )
        .child(
            RevealKey::new(
                "secret",
                RevealKeyLabels {
                    name: "Secret key".into(),
                    reveal: "Show".into(),
                    hide: "Hide".into(),
                    copy: "Copy".into(),
                    copied: "Copied".into(),
                },
                "sk_abcdef123456",
                &s.secret,
                |s: &mut Ui| &mut s.secret,
            )
            .reveal_for(3.0)
            .build(cx),
        )
        .child(
            PromoCode::new(
                "promo",
                PromoLabels {
                    add: "Add promo code".into(),
                    field: "Promo code".into(),
                    apply: "Apply".into(),
                    remove: "Remove".into(),
                },
                &s.promo,
                |s: &mut Ui| &mut s.promo,
            )
            .on_apply(|s: &mut Ui, _, code| s.code = code)
            .build(cx),
        )
        .child(
            CartButton::new(
                "cart",
                CartLabels {
                    add: "Add to cart".into(),
                    quantity: "In cart".into(),
                    increase: "More".into(),
                    decrease: "Less".into(),
                    remove: "Take out".into(),
                },
                s.cart,
                &s.flash,
                |s: &mut Ui| &mut s.flash,
            )
            .on_change(|s: &mut Ui, _, n| s.cart = n)
            .build(cx),
        )
        .child(
            QuantityStepper::new(
                "qty",
                StepperLabels {
                    name: "Copies".into(),
                    increase: "More copies".into(),
                    decrease: "Fewer copies".into(),
                },
                s.qty,
            )
            .max(20)
            .on_change(|s: &mut Ui, _, n| s.qty = n)
            .build(cx),
        )
        .child(
            ClapButton::new(
                "clap",
                ClapLabels {
                    clap: "Clap".into(),
                    thousand: "K".into(),
                    million: "M".into(),
                },
                s.claps,
                &s.burst,
                |s: &mut Ui| &mut s.burst,
            )
            .mine(s.mine, 3)
            .on_clap(|s: &mut Ui, _| {
                s.claps += 1;
                s.mine += 1;
            })
            .build(cx),
        )
        .child(
            FollowButton::new(
                "follow",
                FollowLabels {
                    follow: "Follow".into(),
                    following: "Following".into(),
                    unfollow: "Unfollow".into(),
                },
                s.following,
                &s.rest,
                |s: &mut Ui| &mut s.rest,
            )
            .on_change(|s: &mut Ui, _, on| s.following = on)
            .build(cx),
        )
        .child(
            VoteButtons::new(
                "vote",
                VoteLabels {
                    score: "Score".into(),
                    up: "Upvote".into(),
                    down: "Downvote".into(),
                },
                7 + s.vote.delta(),
                s.vote,
            )
            .on_change(|s: &mut Ui, _, v| s.vote = v)
            .build(cx),
        )
}

fn app() -> Runtime<Ui> {
    let mut rt = Runtime::new(Ui::new(), view, (600.0, 900.0), 1.0, false);
    rt.frame();
    rt
}

fn press(rt: &mut Runtime<Ui>, name: &str) {
    assert!(rt.press_key(name), "{name} is pressed");
    rt.frame();
}

fn run(rt: &mut Runtime<Ui>, seconds: f32) {
    let steps = (seconds / 0.1).round() as usize;
    for _ in 0..steps {
        rt.advance(0.1);
        rt.frame();
    }
}

fn name_of(rt: &mut Runtime<Ui>, key: &str) -> String {
    node(rt, key)["name"].as_str().unwrap_or("").to_string()
}

#[test]
fn an_action_button_keeps_its_width_and_takes_presses_only_when_it_can() {
    let mut rt = app();
    let idle = rect(&mut rt, "action");
    press(&mut rt, "action");
    assert_eq!(rt.state().presses, 1);
    for (state, name) in [
        (ActionState::Busy, "Saving now"),
        (ActionState::Done, "Saved"),
        (ActionState::Failed, "Retry"),
    ] {
        rt.update(|s, _| s.action = state);
        rt.frame();
        assert_eq!(rect(&mut rt, "action").w, idle.w, "{name}: same width");
        assert_eq!(name_of(&mut rt, "action"), name);
        assert_eq!(
            has(&node(&mut rt, "action"), "busy"),
            state == ActionState::Busy
        );
        let before = rt.state().presses;
        rt.press_key("action");
        let taken = u32::from(state == ActionState::Failed);
        assert_eq!(rt.state().presses, before + taken, "{name}");
    }
}

#[test]
fn swap_and_sort_buttons_say_where_they_are_and_ask_for_the_next() {
    let mut rt = app();
    assert_eq!(name_of(&mut rt, "play"), "Play");
    assert!(rt.focus("play"));
    assert!(key(&mut rt, "Enter"));
    rt.frame();
    assert!(rt.state().playing);
    assert_eq!(name_of(&mut rt, "play"), "Pause");

    assert!(!has(&node(&mut rt, "mark"), "checked"));
    press(&mut rt, "mark");
    assert!(has(&node(&mut rt, "mark"), "checked"));
    assert_eq!(name_of(&mut rt, "mark"), "Bookmark");

    for next in [SortState::Ascending, SortState::Descending, SortState::None] {
        press(&mut rt, "sort");
        assert_eq!(rt.state().sort, next);
    }
    assert_eq!(node(&mut rt, "sort")["value"], "Not sorted");
}

#[test]
fn a_refresh_turns_while_busy_and_takes_no_second_press() {
    let mut rt = app();
    press(&mut rt, "refresh");
    assert_eq!(rt.state().spin.turns(), 1);
    rt.update(|s, _| s.busy = true);
    rt.frame();
    rt.press_key("refresh");
    assert_eq!(rt.state().presses, 1, "busy takes no press");
    run(&mut rt, 1.7);
    assert_eq!(
        rt.state().spin.turns(),
        3,
        "one more round each time one ends"
    );
    rt.update(|s, _| s.busy = false);
    rt.frame();
    run(&mut rt, 2.0);
    assert_eq!(rt.state().spin.turns(), 3);
}

#[test]
fn an_undo_button_can_be_taken_back_until_the_time_is_up() {
    let mut rt = app();
    press(&mut rt, "undo");
    assert_eq!(name_of(&mut rt, "undo"), "Undo");
    assert_eq!(node(&mut rt, "undo")["value"], "3");
    run(&mut rt, 1.1);
    assert_eq!(node(&mut rt, "undo")["value"], "2");
    press(&mut rt, "undo");
    assert_eq!(rt.state().log, ["act", "undo"]);
    run(&mut rt, 5.0);
    assert_eq!(rt.state().log, ["act", "undo"], "taken back: no expiry");

    press(&mut rt, "undo");
    run(&mut rt, 5.0);
    assert_eq!(rt.state().log, ["act", "undo", "act", "expire"]);
    assert_eq!(name_of(&mut rt, "undo"), "Archive");
}

#[test]
fn resend_rests_while_it_counts_down() {
    let mut rt = app();
    press(&mut rt, "resend");
    assert_eq!(name_of(&mut rt, "resend"), "Resend in 0:02");
    rt.press_key("resend");
    assert_eq!(rt.state().log, ["sent"], "no second send while it waits");
    run(&mut rt, 2.5);
    assert_eq!(name_of(&mut rt, "resend"), "Resend code");
    press(&mut rt, "resend");
    assert_eq!(rt.state().log, ["sent", "sent"]);
}

#[test]
fn a_secret_is_not_in_the_tree_until_shown_and_hides_itself() {
    let mut rt = app();
    let width = rect(&mut rt, "secret").w;
    let shown = |rt: &mut Runtime<Ui>| {
        rt.set_a11y_active(true);
        rt.a11y_json()
            .unwrap()
            .to_string()
            .contains("sk_abcdef123456")
    };
    assert!(!shown(&mut rt));
    press(&mut rt, "secret:copy");
    assert_eq!(rt.clipboard().as_deref(), Some("sk_abcdef123456"));
    assert!(!shown(&mut rt), "copying does not show it");
    press(&mut rt, "secret:eye");
    assert!(shown(&mut rt));
    assert_eq!(
        rect(&mut rt, "secret").w,
        width,
        "same width shown and hidden"
    );
    run(&mut rt, 4.0);
    assert!(!shown(&mut rt));
}

#[test]
fn a_promo_code_opens_checks_refuses_and_applies() {
    let mut rt = app();
    press(&mut rt, "promo:add");
    assert_eq!(focused(&rt), "promo:field:input");
    assert!(key(&mut rt, "Escape"));
    rt.frame();
    assert!(!rt.state().promo.is_open());

    press(&mut rt, "promo:add");
    press(&mut rt, "promo:apply");
    assert_eq!(rt.state().code, "", "nothing typed: nothing sent");
    rt.type_text(" NOPE ");
    rt.frame();
    assert!(key(&mut rt, "Enter"));
    rt.frame();
    assert_eq!(rt.state().code, "NOPE");
    assert_eq!(*rt.state().promo.status(), PromoStatus::Checking);
    rt.update(|s, _| s.promo.refuse("Not valid"));
    rt.frame();
    run(&mut rt, 0.5);
    rt.set_a11y_active(true);
    rt.frame();
    assert!(rt.a11y_json().unwrap().to_string().contains("Not valid"));

    assert!(rt.focus("promo:field:input"));
    rt.type_text("X");
    rt.frame();
    assert_eq!(*rt.state().promo.status(), PromoStatus::Editing);
    rt.update(|s, _| s.promo.accept("10% off"));
    rt.frame();
    press(&mut rt, "promo:remove");
    assert!(!rt.state().promo.is_open());
    assert_eq!(rt.state().promo.draft(), "");
}

#[test]
fn a_cart_button_becomes_a_stepper_and_back() {
    let mut rt = app();
    press(&mut rt, "cart:add");
    assert_eq!(rt.state().cart, 1);
    assert_eq!(
        focused(&rt),
        "cart:step:up",
        "the focus goes on to add more"
    );
    press(&mut rt, "cart:step:up");
    assert_eq!(rt.state().cart, 2);
    run(&mut rt, 1.5);
    assert_eq!(rt.state().flash.burst(), 0);
    press(&mut rt, "cart:step:down");
    assert_eq!(name_of(&mut rt, "cart:step:down"), "Take out");
    press(&mut rt, "cart:step:down");
    assert_eq!(rt.state().cart, 0);
    assert_eq!(focused(&rt), "cart:add");
}

#[test]
fn a_stepper_takes_the_keys_of_a_spin_button_and_stays_in_range() {
    let mut rt = app();
    assert!(rt.focus("qty:value"));
    for (name, want) in [
        ("ArrowUp", 3),
        ("ArrowDown", 2),
        ("PageUp", 12),
        ("PageUp", 20),
        ("Home", 1),
        ("ArrowDown", 1),
        ("End", 20),
    ] {
        assert!(key(&mut rt, name), "{name}");
        rt.frame();
        assert_eq!(rt.state().qty, want, "{name}");
    }
    let n = node(&mut rt, "qty:value");
    assert_eq!(n["value"], "20");
    assert_eq!(step_quantity(0, -5, 0, 9), 0);
    assert_eq!(step_quantity(u32::MAX, i64::MAX, 3, 1), 3);
}

#[test]
fn claps_stop_at_one_persons_most_and_the_burst_ends() {
    let mut rt = app();
    for _ in 0..5 {
        press(&mut rt, "clap:press");
    }
    assert_eq!(rt.state().mine, 3);
    assert_eq!(rt.state().claps, 13);
    assert_eq!(rt.state().burst.burst(), 5);
    run(&mut rt, 1.2);
    assert_eq!(rt.state().burst.burst(), 0);
}

#[test]
fn follow_keeps_its_width_and_vote_takes_back_and_uses_arrows() {
    let mut rt = app();
    let width = rect(&mut rt, "follow").w;
    press(&mut rt, "follow");
    assert!(rt.state().following);
    assert_eq!(rect(&mut rt, "follow").w, width);
    assert_eq!(name_of(&mut rt, "follow"), "Following");
    assert!(has(&node(&mut rt, "follow"), "checked"));
    press(&mut rt, "follow");
    assert!(!rt.state().following);

    press(&mut rt, "vote:up");
    assert_eq!(rt.state().vote, Vote::Up);
    assert_eq!(node(&mut rt, "vote")["value"], "8");
    press(&mut rt, "vote:up");
    assert_eq!(rt.state().vote, Vote::None);
    assert!(rt.focus("vote:up"));
    assert!(key(&mut rt, "ArrowDown"));
    rt.frame();
    assert_eq!(rt.state().vote, Vote::Down);
}

#[test]
fn counts_and_times_are_written_short() {
    assert_eq!(short_count(999), (999.0, 0, 0));
    assert_eq!(short_count(1000), (1.0, 0, 1));
    assert_eq!(short_count(1250), (1.3, 1, 1));
    assert_eq!(short_count(999_949), (999.9, 0, 1));
    assert_eq!(short_count(999_950), (1.0, 0, 2));
    assert_eq!(clock_words(0), "0:00");
    assert_eq!(clock_words(75), "1:15");
    assert_eq!(clock_words(3723), "1:02:03");
    let mut m = CooldownModel::default();
    for bad in [f64::NAN, f64::INFINITY, -1.0, 0.0] {
        m.start(bad);
        assert!(!m.is_running(), "{bad}");
    }
}
