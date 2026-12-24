//! The pages of the kit's `micro`: buttons that act out what they do: a busy button, a stepper,
//! a clap, an undo ring.

use weft::{Act, Align, Builtin, Cx, El, col, el, row, wrap_row};
use weft_kit::{
    ActionButton, ActionLabels, ActionState, Button, ButtonSize, ButtonVariant, CallButton,
    CallLabels, CallState, CartButton, CartLabels, ClapButton, ClapLabels, ConnectButton,
    ConnectLabels, ConnectState, CooldownModel, FollowButton, FollowLabels, GenerateButton,
    GenerateLabels, IconSwapButton, LikeButton, MergeButton, MergeLabels, MergeState, PromoCode,
    PromoLabels, PromoModel, PulseModel, QuantityStepper, RecordButton, RecordLabels,
    RefreshButton, ResendButton, ResendLabels, RestModel, RevealKey, RevealKeyLabels,
    RevealKeyModel, SortButton, SortLabels, SortState, SpinModel, StepperLabels, Text, TextInk,
    TypeSize, UndoButton, UndoLabels, Vote, VoteButtons, VoteLabels,
};

use crate::App;
use crate::doc::{DocPage, Example, captioned, demos, note, say, stack};

/// The demo models of these pages.
pub struct State {
    save: ActionState,
    publish: ActionState,
    publish_failures: u64,
    quick: ActionState,
    playing: bool,
    locked: bool,
    muted: bool,
    expanded: bool,
    full: bool,
    saved: bool,
    sort_name: SortState,
    sort_size: SortState,
    refreshing: bool,
    spin: SpinModel,
    archive: CooldownModel,
    delete: CooldownModel,
    resend: CooldownModel,
    resend_short: CooldownModel,
    key: RevealKeyModel,
    promo: PromoModel,
    cart: u32,
    cart_flash: PulseModel,
    copies: u32,
    seats: u32,
    claps: u64,
    my_claps: u32,
    clap_burst: PulseModel,
    liked: bool,
    like_burst: PulseModel,
    starred: bool,
    star_burst: PulseModel,
    following: [bool; 2],
    follow_rest: [RestModel; 2],
    recording: bool,
    record_ticks: u32,
    call: CallState,
    generating: bool,
    merge: MergeState,
    link: ConnectState,
    link_rest: RestModel,
    vote: Vote,
}

impl Default for State {
    fn default() -> State {
        let mut resend = CooldownModel::default();
        resend.start(28.0);
        State {
            save: ActionState::Idle,
            publish: ActionState::Idle,
            publish_failures: 0,
            quick: ActionState::Idle,
            playing: false,
            locked: false,
            muted: false,
            expanded: false,
            full: false,
            saved: false,
            sort_name: SortState::Ascending,
            sort_size: SortState::None,
            refreshing: false,
            spin: SpinModel::default(),
            archive: CooldownModel::default(),
            delete: CooldownModel::default(),
            resend,
            resend_short: CooldownModel::default(),
            key: RevealKeyModel::default(),
            promo: PromoModel::default(),
            cart: 0,
            cart_flash: PulseModel::default(),
            copies: 2,
            seats: 5,
            claps: 1284,
            my_claps: 0,
            clap_burst: PulseModel::default(),
            liked: false,
            like_burst: PulseModel::default(),
            starred: true,
            star_burst: PulseModel::default(),
            following: [false, true],
            follow_rest: [RestModel::default(); 2],
            recording: false,
            record_ticks: 0,
            call: CallState::Idle,
            generating: false,
            merge: MergeState::Checking {
                passed: 3,
                total: 5,
            },
            link: ConnectState::Off,
            link_rest: RestModel::default(),
            vote: Vote::None,
        }
    }
}

fn st(s: &mut App) -> &mut State {
    &mut s.library.micro
}

/// A page of one or more examples.
fn page_of(id: &str, s: &App, cx: &Cx, examples: Vec<Example>) -> El<App> {
    examples
        .into_iter()
        .fold(DocPage::of(id), DocPage::example)
        .build(s, cx)
}

/// The page of the entry `id`, or `None` for one that is not here.
pub fn page(id: &str, s: &App, cx: &Cx) -> Option<El<App>> {
    let examples = match id {
        "action-button" => action(s, cx),
        "icon-swap-button" => swap(s, cx),
        "sort-button" => sort(s, cx),
        "refresh-button" => refresh(s, cx),
        "undo-button" => undo(s, cx),
        "resend-button" => resend(s, cx),
        "reveal-key" => reveal(s, cx),
        "promo-code" => promo(s, cx),
        "cart-button" => cart(s, cx),
        "quantity-stepper" => stepper(s, cx),
        "clap-button" => clap(s, cx),
        "like-button" => like(s, cx),
        "follow-button" => follow(s, cx),
        "record-button" => record(s, cx),
        "call-button" => call(s, cx),
        "generate-button" => generate(s, cx),
        "merge-button" => merge(s, cx),
        "connect-button" => connect(s, cx),
        "vote-buttons" => votes(s, cx),
        _ => return None,
    };
    Some(page_of(id, s, cx, examples))
}

/// What the page of `id` puts over the window.
pub fn overlays(_id: &str, _s: &App, _cx: &Cx) -> Vec<El<App>> {
    Vec::new()
}

fn labels(idle: &str, busy: &str, done: &str, failed: &str) -> ActionLabels {
    ActionLabels {
        idle: idle.into(),
        busy: busy.into(),
        done: done.into(),
        failed: failed.into(),
    }
}

/// Runs the demo's work: busy for a while, then `end`, then idle again after a success.
fn work(
    a: &mut Act,
    name: &'static str,
    secs: f32,
    state: fn(&mut State) -> &mut ActionState,
    end: ActionState,
    id: &'static str,
    said: &'static str,
) {
    a.after(name, secs, move |s: &mut App, a| {
        *state(st(s)) = end;
        say(s, id, said);
        if end == ActionState::Failed {
            st(s).publish_failures += 1;
        } else {
            a.after(name, 1.8, move |s: &mut App, _| {
                *state(st(s)) = ActionState::Idle
            });
        }
    });
}

fn action(s: &App, cx: &Cx) -> Vec<Example> {
    let d = &s.library.micro;
    let save = ActionButton::new(
        "action-save",
        labels("Save changes", "Saving", "Saved", "Try again"),
        d.save,
    )
    .on_press(|s: &mut App, a| {
        st(s).save = ActionState::Busy;
        say(s, "action-button", "Saving");
        work(
            a,
            "action-save",
            1.4,
            |d| &mut d.save,
            ActionState::Done,
            "action-button",
            "Changes saved",
        );
    })
    .build(cx);
    let publish = ActionButton::new(
        "action-publish",
        labels("Publish", "Publishing", "Published", "Retry"),
        d.publish,
    )
    .icon(Builtin::Upload)
    .variant(ButtonVariant::Secondary)
    .failures(d.publish_failures)
    .on_press(|s: &mut App, a| {
        // The first try fails, the next one goes through.
        let end = if st(s).publish == ActionState::Failed {
            ActionState::Done
        } else {
            ActionState::Failed
        };
        st(s).publish = ActionState::Busy;
        say(s, "action-button", "Publishing");
        work(
            a,
            "action-publish",
            1.0,
            |d| &mut d.publish,
            end,
            "action-button",
            if end == ActionState::Done {
                "Published"
            } else {
                "The server did not answer"
            },
        );
    })
    .build(cx);
    let quick = ActionButton::new(
        "action-quick",
        labels("Copy link", "Copying", "Copied", "Try again"),
        d.quick,
    )
    .icon(Builtin::Link)
    .variant(ButtonVariant::Outline)
    .on_press(|s: &mut App, a| {
        st(s).quick = ActionState::Busy;
        work(
            a,
            "action-quick",
            0.06,
            |d| &mut d.quick,
            ActionState::Done,
            "action-button",
            "Link copied",
        );
    })
    .build(cx);
    vec![
        Example::new(
            "action-button-main",
            "Idle, busy, done",
            stack(
                cx,
                [
                    demos(cx).child(save).child(publish).child(quick),
                    note(s, cx, "action-button", "Press a button."),
                ],
            ),
        )
        .description(
            "The width holds through every state. The spinner waits a moment, so quick work \
             shows none; a failure shakes and offers to try again.",
        )
        .code(
            r#"ActionButton::new("save", labels, s.save)
    .failures(s.failures)
    .on_press(|s: &mut App, a| {
        s.save = ActionState::Busy;
        a.after("save", 1.4, |s: &mut App, _| s.save = ActionState::Done);
    })
    .build(cx)"#,
        ),
    ]
}

fn swap(s: &App, cx: &Cx) -> Vec<Example> {
    let d = &s.library.micro;
    let play = IconSwapButton::play_pause("swap-play", "Play", "Pause", d.playing)
        .variant(ButtonVariant::Secondary)
        .on_change(|s: &mut App, _, i| {
            st(s).playing = i == 1;
            say(
                s,
                "icon-swap-button",
                if i == 1 { "Playing" } else { "Paused" },
            );
        })
        .build(cx);
    let lock = IconSwapButton::lock("swap-lock", "Lock", "Unlock", d.locked)
        .variant(ButtonVariant::Secondary)
        .on_change(|s: &mut App, _, i| {
            st(s).locked = i == 1;
            say(
                s,
                "icon-swap-button",
                if i == 1 { "Locked" } else { "Unlocked" },
            );
        })
        .build(cx);
    let sound = IconSwapButton::sound("swap-sound", "Mute", "Unmute", d.muted)
        .variant(ButtonVariant::Secondary)
        .on_change(|s: &mut App, _, i| {
            st(s).muted = i == 1;
            say(
                s,
                "icon-swap-button",
                if i == 1 { "Muted" } else { "Sound on" },
            );
        })
        .build(cx);
    let expand = IconSwapButton::expand("swap-expand", "Expand", "Collapse", d.expanded)
        .variant(ButtonVariant::Secondary)
        .on_change(|s: &mut App, _, i| {
            st(s).expanded = i == 1;
            say(
                s,
                "icon-swap-button",
                if i == 1 { "Expanded" } else { "Collapsed" },
            );
        })
        .build(cx);
    let full = IconSwapButton::fullscreen("swap-full", "Full screen", "Exit full screen", d.full)
        .variant(ButtonVariant::Secondary)
        .on_change(|s: &mut App, _, i| {
            st(s).full = i == 1;
            say(
                s,
                "icon-swap-button",
                if i == 1 { "Full screen" } else { "In a window" },
            );
        })
        .build(cx);
    let mark = IconSwapButton::bookmark("swap-bookmark", "Bookmark", d.saved)
        .variant(ButtonVariant::Secondary)
        .on_change(|s: &mut App, _, i| {
            st(s).saved = i == 1;
            say(
                s,
                "icon-swap-button",
                if i == 1 {
                    "Bookmarked"
                } else {
                    "Bookmark removed"
                },
            );
        })
        .build(cx);
    vec![
        Example::new(
            "icon-swap-main",
            "Two states in one place",
            stack(
                cx,
                [
                    demos(cx)
                        .child(captioned(cx, "play_pause", play))
                        .child(captioned(cx, "lock", lock))
                        .child(captioned(cx, "sound", sound))
                        .child(captioned(cx, "expand", expand)),
                    note(s, cx, "icon-swap-button", "Press a button."),
                ],
            ),
        )
        .description("The old picture shrinks out of focus as the new one grows in.")
        .code(
            r#"IconSwapButton::play_pause("play", "Play", "Pause", s.playing)
    .on_change(|s: &mut App, _, face| s.playing = face == 1)
    .build(cx)"#,
        ),
        Example::new(
            "icon-swap-presets",
            "FullscreenButton and BookmarkButton",
            demos(cx)
                .child(captioned(cx, "fullscreen", full))
                .child(captioned(cx, "bookmark", mark)),
        )
        .description(
            "A fullscreen button is named by what a press does; a bookmark keeps its name and \
             tells tools whether it is on.",
        )
        .code(r#"IconSwapButton::bookmark("save", "Bookmark", s.saved).build(cx)"#),
    ]
}

fn sort_labels() -> SortLabels {
    SortLabels {
        none: "Not sorted".into(),
        ascending: "Ascending".into(),
        descending: "Descending".into(),
    }
}

fn sort(s: &App, cx: &Cx) -> Vec<Example> {
    let d = &s.library.micro;
    let name = SortButton::new("sort-name", "Name", d.sort_name, sort_labels())
        .on_change(|s: &mut App, _, next| {
            st(s).sort_name = next;
            st(s).sort_size = SortState::None;
            say(s, "sort-button", format!("Name: {next:?}"));
        })
        .build(cx);
    let size = SortButton::new("sort-size", "Size", d.sort_size, sort_labels())
        .on_change(|s: &mut App, _, next| {
            st(s).sort_size = next;
            st(s).sort_name = SortState::None;
            say(s, "sort-button", format!("Size: {next:?}"));
        })
        .build(cx);
    vec![
        Example::new(
            "sort-button-main",
            "Column headings",
            stack(
                cx,
                [
                    demos(cx).child(name).child(size),
                    note(s, cx, "sort-button", "Press a heading."),
                ],
            ),
        )
        .description("Not sorted, ascending, descending, and round again.")
        .code(
            r#"SortButton::new("name", "Name", s.sort, labels)
    .on_change(|s: &mut App, _, next| s.sort = next)
    .build(cx)"#,
        ),
    ]
}

fn refresh(s: &App, cx: &Cx) -> Vec<Example> {
    let d = &s.library.micro;
    let button = RefreshButton::new(
        "refresh-inbox",
        "Refresh",
        d.refreshing,
        &d.spin,
        |s: &mut App| &mut st(s).spin,
    )
    .variant(ButtonVariant::Secondary)
    .on_refresh(|s: &mut App, a| {
        st(s).refreshing = true;
        say(s, "refresh-button", "Refreshing");
        a.after("refresh", 2.0, |s: &mut App, _| {
            st(s).refreshing = false;
            say(s, "refresh-button", "Up to date");
        });
    })
    .build(cx);
    vec![
        Example::new(
            "refresh-button-main",
            "Turns while busy",
            stack(
                cx,
                [
                    demos(cx).child(button),
                    note(s, cx, "refresh-button", "Press to refresh."),
                ],
            ),
        )
        .description("It always finishes its turn, so it never stops crooked.")
        .code(
            r#"RefreshButton::new("sync", "Refresh", s.busy, &s.spin, |s: &mut App| &mut s.spin)
    .on_refresh(|s: &mut App, _| s.busy = true)
    .build(cx)"#,
        ),
    ]
}

fn undo(s: &App, cx: &Cx) -> Vec<Example> {
    let d = &s.library.micro;
    let words = |action: &str| UndoLabels {
        action: action.into(),
        undo: "Undo".into(),
    };
    let archive = UndoButton::new(
        "undo-archive",
        words("Archive"),
        &d.archive,
        |s: &mut App| &mut st(s).archive,
    )
    .icon(Builtin::Inbox)
    .on_act(|s: &mut App, _| say(s, "undo-button", "Conversation archived"))
    .on_undo(|s: &mut App, _| say(s, "undo-button", "Back in the inbox"))
    .on_expire(|s: &mut App, _| say(s, "undo-button", "Archived for good"))
    .build(cx);
    let delete = UndoButton::new(
        "undo-delete",
        words("Delete draft"),
        &d.delete,
        |s: &mut App| &mut st(s).delete,
    )
    .danger(true)
    .window(3.0)
    .on_act(|s: &mut App, _| say(s, "undo-button", "Draft deleted"))
    .on_undo(|s: &mut App, _| say(s, "undo-button", "Draft restored"))
    .on_expire(|s: &mut App, _| say(s, "undo-button", "Draft gone"))
    .build(cx);
    vec![
        Example::new(
            "undo-button-main",
            "Act, then a chance to undo",
            stack(
                cx,
                [
                    demos(cx).child(archive).child(delete),
                    note(s, cx, "undo-button", "Archive or delete, then think again."),
                ],
            ),
        )
        .description("The ring drains while the chance lasts; when it is up, on_expire runs.")
        .code(
            r#"UndoButton::new("archive", labels, &s.archive, |s: &mut App| &mut s.archive)
    .window(5.0)
    .on_act(|s: &mut App, _| s.hide_thread())
    .on_undo(|s: &mut App, _| s.show_thread())
    .on_expire(|s: &mut App, _| s.archive_thread())
    .build(cx)"#,
        ),
    ]
}

fn resend(s: &App, cx: &Cx) -> Vec<Example> {
    let d = &s.library.micro;
    let words = || ResendLabels {
        resend: "Resend code".into(),
        waiting: "Resend in".into(),
    };
    let long = ResendButton::new("resend-code", words(), &d.resend, |s: &mut App| {
        &mut st(s).resend
    })
    .on_resend(|s: &mut App, _| say(s, "resend-button", "A new code is on its way"))
    .build(cx);
    let short = ResendButton::new("resend-short", words(), &d.resend_short, |s: &mut App| {
        &mut st(s).resend_short
    })
    .cooldown(4.0)
    .on_resend(|s: &mut App, _| say(s, "resend-button", "Sent again"))
    .build(cx);
    vec![
        Example::new(
            "resend-button-main",
            "Resend a code",
            stack(
                cx,
                [
                    demos(cx)
                        .child(captioned(cx, "just sent", long))
                        .child(captioned(cx, "ready", short)),
                    note(s, cx, "resend-button", "The first code has just been sent."),
                ],
            ),
        )
        .description("It rests while the wait counts down, then is ready again.")
        .code(
            r#"ResendButton::new("resend", labels, &s.wait, |s: &mut App| &mut s.wait)
    .cooldown(30.0)
    .on_resend(|s: &mut App, _| s.send_code())
    .build(cx)"#,
        ),
    ]
}

fn reveal(s: &App, cx: &Cx) -> Vec<Example> {
    let d = &s.library.micro;
    let key = RevealKey::new(
        "reveal-secret",
        RevealKeyLabels {
            name: "Secret key".into(),
            reveal: "Show key".into(),
            hide: "Hide key".into(),
            copy: "Copy key".into(),
            copied: "Copied".into(),
        },
        "sk_live_9Qx2mVb71Lp4Rt8e",
        &d.key,
        |s: &mut App| &mut st(s).key,
    )
    .build(cx);
    vec![
        Example::new("reveal-key-main", "A secret", demos(cx).child(key))
            .description(
                "Hidden but for its end; shown for a few seconds while the ring drains; copied \
                 without being shown.",
            )
            .code(
                r#"RevealKey::new("secret", labels, &s.secret, &s.reveal, |s: &mut App| &mut s.reveal)
    .reveal_for(8.0)
    .build(cx)"#,
            ),
    ]
}

fn promo(s: &App, cx: &Cx) -> Vec<Example> {
    let d = &s.library.micro;
    let code = PromoCode::new(
        "promo-field",
        PromoLabels {
            add: "Add promo code".into(),
            field: "Promo code".into(),
            apply: "Apply".into(),
            remove: "Remove code".into(),
        },
        &d.promo,
        |s: &mut App| &mut st(s).promo,
    )
    .on_apply(|s: &mut App, a, code| {
        say(s, "promo-code", format!("Checking {code}"));
        a.after("promo", 0.8, move |s: &mut App, _| {
            if code.eq_ignore_ascii_case("save10") {
                st(s).promo.accept("SAVE10: 10% off");
                say(s, "promo-code", "Code applied");
            } else {
                st(s).promo.refuse("That code is not valid");
                say(s, "promo-code", "Code refused");
            }
        });
    })
    .on_remove(|s: &mut App, _| say(s, "promo-code", "Code removed"))
    .build(cx);
    vec![
        Example::new(
            "promo-code-main",
            "A chip that opens",
            stack(
                cx,
                [
                    code,
                    note(s, cx, "promo-code", "Try SAVE10, or anything else."),
                ],
            ),
        )
        .description(
            "Enter checks the code and Escape closes the field. A refused code shakes and says \
             why.",
        )
        .code(
            r#"PromoCode::new("promo", labels, &s.promo, |s: &mut App| &mut s.promo)
    .on_apply(|s: &mut App, _, code| s.check(code))   // then accept() or refuse()
    .build(cx)"#,
        ),
    ]
}

fn cart_labels() -> CartLabels {
    CartLabels {
        add: "Add to cart".into(),
        quantity: "Quantity".into(),
        increase: "Add one".into(),
        decrease: "Take one away".into(),
        remove: "Remove from cart".into(),
    }
}

fn cart(s: &App, cx: &Cx) -> Vec<Example> {
    let t = cx.theme();
    let d = &s.library.micro;
    let button = CartButton::new(
        "cart-mug",
        cart_labels(),
        d.cart,
        &d.cart_flash,
        |s: &mut App| &mut st(s).cart_flash,
    )
    .max(9)
    .on_change(|s: &mut App, _, n| {
        st(s).cart = n;
        say(s, "cart-button", format!("{n} in the cart"));
    })
    .build(cx);
    // The button goes under the name where there is no room beside it.
    let product = wrap_row()
        .w_full()
        .max_w(420.0)
        .align(Align::Center)
        .gap(t.spacing.s3)
        .child(
            col()
                .grow(1.0)
                .child(Text::new("Stoneware mug").build(cx))
                .child(
                    Text::new("$18.00")
                        .size(TypeSize::Sm)
                        .ink(TextInk::Muted)
                        .build(cx),
                ),
        )
        .child(button);
    vec![
        Example::new(
            "cart-button-main",
            "Add, check, count",
            stack(
                cx,
                [product, note(s, cx, "cart-button", "The cart is empty.")],
            ),
        )
        .description("At one, the take-away button is a bin; at none the button returns.")
        .code(
            r#"CartButton::new("mug", labels, s.count, &s.flash, |s: &mut App| &mut s.flash)
    .on_change(|s: &mut App, _, n| s.count = n)
    .build(cx)"#,
        ),
    ]
}

fn stepper_labels(name: &str) -> StepperLabels {
    StepperLabels {
        name: name.into(),
        increase: "Increase".into(),
        decrease: "Decrease".into(),
    }
}

fn stepper(s: &App, cx: &Cx) -> Vec<Example> {
    let d = &s.library.micro;
    let copies = QuantityStepper::new("stepper-copies", stepper_labels("Copies"), d.copies)
        .on_change(|s: &mut App, _, n| {
            st(s).copies = n;
            say(s, "quantity-stepper", format!("Copies: {n}"));
        })
        .build(cx);
    let seats = QuantityStepper::new("stepper-seats", stepper_labels("Seats"), d.seats)
        .min(5)
        .max(500)
        .on_change(|s: &mut App, _, n| {
            st(s).seats = n;
            say(s, "quantity-stepper", format!("Seats: {n}"));
        })
        .build(cx);
    vec![
        Example::new(
            "quantity-stepper-main",
            "Counts",
            stack(
                cx,
                [
                    demos(cx)
                        .child(captioned(cx, "1 to 99", copies))
                        .child(captioned(cx, "5 to 500", seats)),
                    note(s, cx, "quantity-stepper", "Press, or use the arrow keys."),
                ],
            ),
        )
        .description("Arrows step by one, Page Up and Down by ten, Home and End take the ends.")
        .code(
            r#"QuantityStepper::new("copies", labels, s.copies)
    .on_change(|s: &mut App, _, n| s.copies = n)
    .build(cx)"#,
        ),
    ]
}

fn clap(s: &App, cx: &Cx) -> Vec<Example> {
    let d = &s.library.micro;
    let button = ClapButton::new(
        "clap-post",
        ClapLabels {
            clap: "Clap".into(),
            thousand: "K".into(),
            million: "M".into(),
        },
        d.claps,
        &d.clap_burst,
        |s: &mut App| &mut st(s).clap_burst,
    )
    .mine(d.my_claps, 50)
    .on_clap(|s: &mut App, _| {
        st(s).claps += 1;
        st(s).my_claps += 1;
        let mine = st(s).my_claps;
        say(s, "clap-button", format!("Your claps: {mine}"));
    })
    .build(cx);
    vec![
        Example::new(
            "clap-button-main",
            "Press many times",
            stack(
                cx,
                [
                    el().pad_edges(weft::Edges::top(28.0)).child(button),
                    note(s, cx, "clap-button", "Each press counts, up to fifty."),
                ],
            ),
        )
        .description("A +n floats up with the presses of the burst, and the count rolls.")
        .code(
            r#"ClapButton::new("clap", labels, s.claps, &s.burst, |s: &mut App| &mut s.burst)
    .mine(s.mine, 50)
    .on_clap(|s: &mut App, _| { s.claps += 1; s.mine += 1 })
    .build(cx)"#,
        ),
    ]
}

fn like(s: &App, cx: &Cx) -> Vec<Example> {
    let d = &s.library.micro;
    let post = LikeButton::new(
        "like-post",
        "Like",
        d.liked,
        &d.like_burst,
        |s: &mut App| &mut st(s).like_burst,
    )
    .count(128 + u64::from(d.liked))
    .on_change(|s: &mut App, _, on| {
        st(s).liked = on;
        say(
            s,
            "like-button",
            if on { "Liked" } else { "Like taken back" },
        );
    })
    .build(cx);
    let photo = LikeButton::new(
        "like-photo",
        "Love",
        d.starred,
        &d.star_burst,
        |s: &mut App| &mut st(s).star_burst,
    )
    .count(12_400 + u64::from(d.starred))
    .short("K", "M")
    .on_change(|s: &mut App, _, on| {
        st(s).starred = on;
        say(
            s,
            "like-button",
            if on { "Liked" } else { "Like taken back" },
        );
    })
    .build(cx);
    let bare = LikeButton::new(
        "like-bare",
        "Favourite",
        d.liked,
        &d.like_burst,
        |s: &mut App| &mut st(s).like_burst,
    )
    .on_change(|s: &mut App, _, on| st(s).liked = on)
    .build(cx);
    vec![
        Example::new(
            "like-button-main",
            "A heart with a burst",
            stack(
                cx,
                [
                    demos(cx).child(post).child(photo).child(bare),
                    note(s, cx, "like-button", "Press a heart."),
                ],
            ),
        )
        .code(
            r#"LikeButton::new("like", "Like", s.liked, &s.burst, |s: &mut App| &mut s.burst)
    .count(s.likes)
    .on_change(|s: &mut App, _, on| s.liked = on)
    .build(cx)"#,
        ),
    ]
}

fn follow(s: &App, cx: &Cx) -> Vec<Example> {
    let t = cx.theme();
    let d = &s.library.micro;
    let people = [
        ("follow-ada", "Ada Okafor", "Typography and type tools"),
        ("follow-lin", "Lin Moreau", "Maps, mostly of rivers"),
    ];
    let get: [fn(&mut App) -> &mut RestModel; 2] =
        [|s| &mut st(s).follow_rest[0], |s| &mut st(s).follow_rest[1]];
    let mut list = col().w_full().max_w(420.0).gap(t.spacing.s3);
    for (i, (key, name, about)) in people.into_iter().enumerate() {
        let button = FollowButton::new(
            key,
            FollowLabels {
                follow: "Follow".into(),
                following: "Following".into(),
                unfollow: "Unfollow".into(),
            },
            d.following[i],
            &d.follow_rest[i],
            get[i],
        )
        .on_change(move |s: &mut App, _, on| {
            st(s).following[i] = on;
            say(
                s,
                "follow-button",
                format!("{} {name}", if on { "Following" } else { "Unfollowed" }),
            );
        })
        .build(cx);
        list = list.child(
            row()
                .w_full()
                .align(Align::Center)
                .gap(t.spacing.s3)
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .child(Text::new(name).build(cx))
                        .child(
                            Text::new(about)
                                .size(TypeSize::Sm)
                                .ink(TextInk::Muted)
                                .build(cx),
                        ),
                )
                .child(button),
        );
    }
    vec![
        Example::new(
            "follow-button-main",
            "Follow, following, unfollow",
            stack(cx, [list, note(s, cx, "follow-button", "Press to follow.")]),
        )
        .description("On a followed person, the pointer or the keyboard offers to unfollow.")
        .code(
            r#"FollowButton::new("follow", labels, s.following, &s.rest, |s: &mut App| &mut s.rest)
    .on_change(|s: &mut App, _, on| s.following = on)
    .build(cx)"#,
        ),
    ]
}

fn record(s: &App, cx: &Cx) -> Vec<Example> {
    let d = &s.library.micro;
    let ticks = d.record_ticks;
    // A made-up voice.
    let level = 0.55 + 0.45 * (ticks as f32 * 1.7).sin() * (ticks as f32 * 0.53).cos();
    let button = RecordButton::new(
        "record-memo",
        RecordLabels {
            start: "Record".into(),
            stop: "Stop recording".into(),
        },
        d.recording,
    )
    .level(level)
    .seconds(u64::from(ticks / 8))
    .on_change(|s: &mut App, _, on| {
        st(s).recording = on;
        st(s).record_ticks = 0;
        say(
            s,
            "record-button",
            if on { "Recording" } else { "Memo saved" },
        );
    })
    .build(cx);
    let mut stage = demos(cx).child(button);
    if d.recording {
        stage = stage.on_interval(0.125, |s: &mut App| st(s).record_ticks += 1);
    }
    vec![
        Example::new(
            "record-button-main",
            "Record",
            stack(
                cx,
                [stage, note(s, cx, "record-button", "Press to record.")],
            ),
        )
        .description("The dot becomes a square; the meter follows the level the app reports.")
        .code(
            r#"RecordButton::new("memo", labels, s.recording)
    .level(s.level)
    .seconds(s.seconds)
    .on_change(|s: &mut App, _, on| s.recording = on)
    .build(cx)"#,
        ),
    ]
}

fn call(s: &App, cx: &Cx) -> Vec<Example> {
    let d = &s.library.micro;
    let button = CallButton::new(
        "call-sam",
        CallLabels {
            call: "Call".into(),
            ringing: "Calling".into(),
            end: "End call".into(),
        },
        d.call,
    )
    .on_call(|s: &mut App, a| {
        st(s).call = CallState::Ringing;
        say(s, "call-button", "Calling Sam");
        a.after("call", 2.5, |s: &mut App, _| {
            st(s).call = CallState::Talking(0);
            say(s, "call-button", "Sam answered");
        });
    })
    .on_end(|s: &mut App, a| {
        a.cancel_after("call");
        st(s).call = CallState::Idle;
        say(s, "call-button", "Call ended");
    })
    .build(cx);
    let mut stage = demos(cx).child(button);
    if matches!(d.call, CallState::Talking(_)) {
        stage = stage.on_interval(1.0, |s: &mut App| {
            if let CallState::Talking(n) = st(s).call {
                st(s).call = CallState::Talking(n + 1);
            }
        });
    }
    vec![
        Example::new(
            "call-button-main",
            "Call, ringing, in a call",
            stack(cx, [stage, note(s, cx, "call-button", "Press to call.")]),
        )
        .code(
            r#"CallButton::new("call", labels, s.call)
    .on_call(|s: &mut App, _| s.call = CallState::Ringing)
    .on_end(|s: &mut App, _| s.call = CallState::Idle)
    .build(cx)"#,
        ),
    ]
}

fn generate(s: &App, cx: &Cx) -> Vec<Example> {
    let d = &s.library.micro;
    let button = GenerateButton::new(
        "generate-summary",
        GenerateLabels {
            generate: "Generate summary".into(),
            stop: "Stop generating".into(),
        },
        d.generating,
    )
    .on_generate(|s: &mut App, a| {
        st(s).generating = true;
        say(s, "generate-button", "Writing");
        a.after("generate", 6.0, |s: &mut App, _| {
            st(s).generating = false;
            say(s, "generate-button", "Summary ready");
        });
    })
    .on_stop(|s: &mut App, a| {
        a.cancel_after("generate");
        st(s).generating = false;
        say(s, "generate-button", "Stopped");
    })
    .build(cx);
    vec![
        Example::new(
            "generate-button-main",
            "Start and stop",
            stack(
                cx,
                [
                    demos(cx).child(button),
                    note(s, cx, "generate-button", "Press to generate."),
                ],
            ),
        )
        .code(
            r#"GenerateButton::new("summary", labels, s.working)
    .on_generate(|s: &mut App, _| s.start())
    .on_stop(|s: &mut App, _| s.stop())
    .build(cx)"#,
        ),
    ]
}

fn merge(s: &App, cx: &Cx) -> Vec<Example> {
    let d = &s.library.micro;
    let button = MergeButton::new(
        "merge-pr",
        MergeLabels {
            merge: "Merge pull request".into(),
            checking: "Checks running".into(),
            merged: "Merged".into(),
        },
        d.merge,
    )
    .on_merge(|s: &mut App, _| {
        st(s).merge = MergeState::Merged;
        say(s, "merge-button", "Merged into main");
    })
    .build(cx);
    let pass = Button::new("merge-pass", "Pass a check")
        .variant(ButtonVariant::Ghost)
        .size(ButtonSize::Compact)
        .on_press(|s: &mut App, _| {
            st(s).merge = match st(s).merge {
                MergeState::Checking { passed, total } if passed + 1 < total => {
                    MergeState::Checking {
                        passed: passed + 1,
                        total,
                    }
                }
                MergeState::Checking { .. } => MergeState::Ready,
                _ => MergeState::Checking {
                    passed: 0,
                    total: 5,
                },
            };
            say(s, "merge-button", "A check reported");
        })
        .build(cx);
    vec![
        Example::new(
            "merge-button-main",
            "Checks, ready, merged",
            stack(
                cx,
                [
                    demos(cx).child(button).child(pass),
                    note(s, cx, "merge-button", "Two checks are still running."),
                ],
            ),
        )
        .code(
            r#"MergeButton::new("merge", labels, MergeState::Checking { passed: 3, total: 5 })
    .on_merge(|s: &mut App, _| s.merge())
    .build(cx)"#,
        ),
    ]
}

fn connect(s: &App, cx: &Cx) -> Vec<Example> {
    let d = &s.library.micro;
    let button = ConnectButton::new(
        "connect-calendar",
        ConnectLabels {
            connect: "Connect".into(),
            connecting: "Connecting".into(),
            connected: "Connected".into(),
            disconnect: "Disconnect".into(),
        },
        d.link,
        &d.link_rest,
        |s: &mut App| &mut st(s).link_rest,
    )
    .on_connect(|s: &mut App, a| {
        st(s).link = ConnectState::Connecting;
        say(s, "connect-button", "Connecting the calendar");
        a.after("connect", 1.2, |s: &mut App, _| {
            st(s).link = ConnectState::On;
            say(s, "connect-button", "Calendar connected");
        });
    })
    .on_disconnect(|s: &mut App, a| {
        a.cancel_after("connect");
        st(s).link = ConnectState::Off;
        say(s, "connect-button", "Calendar disconnected");
    })
    .build(cx);
    vec![
        Example::new(
            "connect-button-main",
            "Connect a service",
            stack(
                cx,
                [
                    demos(cx).child(button),
                    note(s, cx, "connect-button", "Not connected."),
                ],
            ),
        )
        .description("On a connected one, the pointer or the keyboard offers to disconnect.")
        .code(
            r#"ConnectButton::new("cal", labels, s.link, &s.rest, |s: &mut App| &mut s.rest)
    .on_connect(|s: &mut App, _| s.link = ConnectState::Connecting)
    .on_disconnect(|s: &mut App, _| s.link = ConnectState::Off)
    .build(cx)"#,
        ),
    ]
}

fn votes(s: &App, cx: &Cx) -> Vec<Example> {
    let d = &s.library.micro;
    let buttons = VoteButtons::new(
        "vote-answer",
        VoteLabels {
            score: "Score".into(),
            up: "Upvote".into(),
            down: "Downvote".into(),
        },
        41 + d.vote.delta(),
        d.vote,
    )
    .on_change(|s: &mut App, _, v| {
        st(s).vote = v;
        say(s, "vote-buttons", format!("Your vote: {v:?}"));
    })
    .build(cx);
    vec![
        Example::new(
            "vote-buttons-main",
            "Up or down",
            stack(
                cx,
                [
                    demos(cx).child(buttons),
                    note(s, cx, "vote-buttons", "Cast a vote."),
                ],
            ),
        )
        .description("A press on the vote cast takes it back.")
        .code(
            r#"VoteButtons::new("answer", labels, s.score, s.vote)
    .on_change(|s: &mut App, _, v| s.vote = v)
    .build(cx)"#,
        ),
    ]
}
