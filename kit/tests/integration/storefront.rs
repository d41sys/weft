//! The parts of `storefront`: what a person sees and can do with them.

use crate::common;

use common::{focused, has, key, node};
use weft::{Cx, El, Picture, Runtime, col};
use weft_kit::{
    AgentStepLabels, AgentSteps, AiModelSpec, AnnouncementBar, AnnouncementLabels, ApprovalCard,
    ApprovalLabels, CartLine, CartList, CartListLabels, ContextMeter, ContextSegment, Countdown,
    CountdownModel, ModelMenu, ModelSelector, Money, OrderStage, OrderTracker, PayMethod,
    PaymentCard, PaymentCardLabels, PaymentMethods, ProductCard, ProductCardLabels, ProductColor,
    QuoteCarousel, QuoteCarouselLabels, ReviewScore, ReviewScoreLabels, SourceLink, SourceStack,
    StockLabels, StockLevel, TimeUnits, Tone, Verdict, card_groups, looks_like_email,
    review_average,
};

#[derive(Default)]
struct Ui {
    color: usize,
    saved: bool,
    turned: bool,
    method: String,
    lines: Vec<(&'static str, u32)>,
    picker: ModelMenu,
    model: String,
    sources: bool,
    opened: String,
    verdict: Option<Verdict>,
    dismissed: bool,
}

fn view(s: &Ui, cx: &Cx) -> El<Ui> {
    let picture = Picture::from_rgba(2, 2, vec![255; 16]);
    let lines = s.lines.iter().map(|&(id, n)| CartLine::new(id, id, 500, n));
    let mut root = col()
        .gap(12.0)
        .pad(20.0)
        .child(
            ProductCard::new(
                "product",
                ProductCardLabels {
                    save: "Save".into(),
                    colors: "Colour".into(),
                    was: "was".into(),
                },
                "Lamp",
                picture,
                Money::new("$"),
                8900,
            )
            .colors(
                [
                    ProductColor::new("Sand", weft::Color::WHITE),
                    ProductColor::new("Clay", weft::Color::BLACK),
                ],
                s.color,
            )
            .saved(s.saved)
            .on_color(|s: &mut Ui, _, i| s.color = i)
            .on_save(|s: &mut Ui, _, on| s.saved = on)
            .build(cx),
        )
        .child(
            PaymentCard::new(
                "card",
                PaymentCardLabels {
                    name: "Payment card".into(),
                    holder: "Holder".into(),
                    expires: "Expires".into(),
                    code: "Code".into(),
                    turn: "Turn".into(),
                },
                "4000123456789010",
                "Nora",
                "08/29",
            )
            .turned(s.turned)
            .on_turn(|s: &mut Ui, _| s.turned = !s.turned)
            .build(cx),
        )
        .child(
            PaymentMethods::new(
                "pay",
                "Payment method",
                [
                    PayMethod::new("card", "Card", weft::Builtin::CreditCard),
                    PayMethod::new("bank", "Bank", weft::Builtin::Building),
                ],
                s.method.clone(),
            )
            .on_choose(|s: &mut Ui, _, id| s.method = id)
            .build(cx),
        )
        .child(
            CartList::new(
                "cart",
                CartListLabels {
                    name: "Cart".into(),
                    remove: "Remove".into(),
                    quantity: "Quantity".into(),
                    increase: "More".into(),
                    decrease: "Less".into(),
                    subtotal: "Subtotal".into(),
                    empty: "Nothing here".into(),
                },
                Money::new("$"),
                lines,
            )
            .on_remove(|s: &mut Ui, _, id| s.lines.retain(|l| l.0 != id))
            .build(cx),
        )
        .child(
            ModelSelector::new(
                "model",
                [("swift", "Swift"), ("deep", "Deep")]
                    .map(|(id, name)| AiModelSpec::new(id, name, "", "", [""; 0], Tone::Accent)),
                s.model.clone(),
            )
            .menu("Model", &s.picker, |s: &mut Ui| &mut s.picker)
            .on_select(|s: &mut Ui, _, id| s.model = id)
            .build(cx),
        )
        .child(
            SourceStack::new(
                "sources",
                "2 sources",
                [
                    SourceLink::new("a", "First", "a.example"),
                    SourceLink::new("b", "Second", "b.example"),
                ],
                s.sources,
            )
            .on_toggle(|s: &mut Ui, _, open| s.sources = open)
            .on_open(|s: &mut Ui, _, id| s.opened = id)
            .build(cx),
        )
        .child(
            ApprovalCard::new(
                "approve",
                ApprovalLabels {
                    title: "Run this?".into(),
                    once: "Allow once".into(),
                    always: "Always".into(),
                    deny: "Deny".into(),
                    allowed: "Allowed".into(),
                    allowed_always: "Always allowed".into(),
                    denied: "Denied".into(),
                },
                "ls",
            )
            .verdict(s.verdict)
            .on_answer(|s: &mut Ui, _, v| s.verdict = Some(v))
            .build(cx),
        );
    if !s.dismissed {
        root = root.child(
            AnnouncementBar::new(
                "bar",
                AnnouncementLabels {
                    name: "News".into(),
                    previous: "Previous".into(),
                    next: "Next".into(),
                    dismiss: "Dismiss".into(),
                },
                [("Out now", "Read")],
                0,
            )
            .on_dismiss(|s: &mut Ui, _| s.dismissed = true)
            .build(cx),
        );
    }
    root
}

fn app() -> Runtime<Ui> {
    let ui = Ui {
        method: "card".into(),
        model: "swift".into(),
        lines: vec![("mug", 1), ("vase", 2)],
        ..Ui::default()
    };
    let mut rt = Runtime::new(ui, view, (600.0, 2000.0), 1.0, false);
    rt.frame();
    rt
}

fn press(rt: &mut Runtime<Ui>, name: &str) {
    assert!(rt.press_key(name), "{name} is pressed");
    rt.frame();
}

fn settle(rt: &mut Runtime<Ui>) {
    for _ in 0..10 {
        rt.advance(0.1);
        rt.frame();
    }
}

fn arrow(rt: &mut Runtime<Ui>, name: &str) {
    assert!(key(rt, name), "{name} is taken");
    rt.frame();
}

#[test]
fn card_numbers_are_grouped_by_their_length() {
    assert_eq!(
        card_groups("4000 1234-5678 9010"),
        ["4000", "1234", "5678", "9010"]
    );
    assert_eq!(card_groups("378282246310005"), ["3782", "822463", "10005"]);
    assert_eq!(card_groups("30569309025904"), ["3056", "930902", "5904"]);
    assert_eq!(card_groups("••••1234"), ["••••", "1234"]);
    assert!(card_groups("no digits").is_empty());
    assert_eq!(card_groups(&"1".repeat(400)).concat().len(), 19);
}

#[test]
fn averages_and_addresses_hold_at_their_edges() {
    assert_eq!(review_average([0; 5]), 0.0);
    assert_eq!(review_average([0, 0, 0, 0, 3]), 5.0);
    assert_eq!(review_average([1, 0, 0, 0, 1]), 3.0);
    assert_eq!(review_average([u32::MAX; 5]), 3.0);
    for good in ["a@b.co", " name@mail.example.org "] {
        assert!(looks_like_email(good), "{good}");
    }
    for bad in ["", "a@b", "@b.co", "a b@c.de", "a@.de", "a@b.", "a@@b.co"] {
        assert!(!looks_like_email(bad), "{bad}");
    }
}

#[test]
fn a_product_takes_a_save_and_arrows_pick_its_colour() {
    let mut rt = app();
    press(&mut rt, "product:save");
    assert!(rt.state().saved);
    assert!(has(&node(&mut rt, "product:save"), "checked"));
    assert!(rt.focus("product:color:0"));
    arrow(&mut rt, "ArrowRight");
    assert_eq!(rt.state().color, 1);
    assert_eq!(focused(&rt), "product:color:1");
    arrow(&mut rt, "ArrowRight");
    assert_eq!(rt.state().color, 0, "the last colour wraps to the first");
}

#[test]
fn the_card_turns_and_the_payment_rows_move_with_arrows() {
    let mut rt = app();
    assert!(rt.focus("card"));
    arrow(&mut rt, "Enter");
    assert!(rt.state().turned);
    assert!(rt.focus("pay:card:head"));
    arrow(&mut rt, "ArrowDown");
    assert_eq!(rt.state().method, "bank");
    assert_eq!(focused(&rt), "pay:bank:head");
    assert!(has(&node(&mut rt, "pay:bank:head"), "checked"));
}

#[test]
fn a_removed_cart_line_goes_and_the_last_leaves_the_empty_words() {
    let mut rt = app();
    press(&mut rt, "cart:line:mug:remove");
    settle(&mut rt);
    assert_eq!(rt.state().lines, [("vase", 2)]);
    assert!(rt.rect_of("cart:line:mug").is_none());
    press(&mut rt, "cart:line:vase:remove");
    settle(&mut rt);
    assert!(rt.rect_of("cart:empty").is_some());
}

#[test]
fn the_model_menu_opens_walks_with_arrows_and_chooses() {
    let mut rt = app();
    press(&mut rt, "model:trigger");
    settle(&mut rt);
    assert_eq!(focused(&rt), "model:m:swift");
    arrow(&mut rt, "ArrowDown");
    assert_eq!(focused(&rt), "model:m:deep");
    arrow(&mut rt, "Enter");
    settle(&mut rt);
    assert_eq!(rt.state().model, "deep");
    assert!(!rt.state().picker.is_open());
    assert!(rt.rect_of("model:list").is_none());
    assert_eq!(focused(&rt), "model:trigger");
    press(&mut rt, "model:trigger");
    settle(&mut rt);
    assert_eq!(focused(&rt), "model:m:deep", "opens on the model in use");
    arrow(&mut rt, "Escape");
    settle(&mut rt);
    assert!(rt.rect_of("model:list").is_none());
    assert_eq!(focused(&rt), "model:trigger");
}

#[test]
fn sources_open_and_escape_closes_them() {
    let mut rt = app();
    press(&mut rt, "sources:trigger");
    settle(&mut rt);
    assert!(rt.rect_of("sources:source:1").is_some());
    arrow(&mut rt, "Escape");
    assert!(!rt.state().sources);
}

#[test]
fn an_answer_to_approval_replaces_the_buttons_and_a_bar_can_be_put_away() {
    let mut rt = app();
    press(&mut rt, "approve:once");
    settle(&mut rt);
    assert_eq!(rt.state().verdict, Some(Verdict::Once));
    assert!(rt.rect_of("approve:once").is_none());
    assert!(rt.rect_of("approve:answered").is_some());
    press(&mut rt, "bar:dismiss");
    assert!(rt.state().dismissed);
}

fn broken(_: &(), cx: &Cx) -> El<()> {
    let stock = || StockLabels {
        name: "Stock".into(),
        plenty: "In".into(),
        low: "{n} left".into(),
        out: "Out".into(),
    };
    col()
        .child(StockLevel::new("none", stock(), 0, 0).build(cx))
        .child(StockLevel::new("over", stock(), u32::MAX, 1).build(cx))
        .children(
            [("zero", 9, 0), ("over-full", u32::MAX, 1)].map(|(key, used, limit)| {
                let used = [ContextSegment::new("Used", used, Tone::Accent)];
                ContextMeter::new(key, "Context", limit, used)
                    .compact(true)
                    .build(cx)
            }),
        )
        .child(
            QuoteCarousel::new(
                "quotes",
                QuoteCarouselLabels {
                    name: "Quotes".into(),
                    previous: "Previous".into(),
                    next: "Next".into(),
                },
                [],
                7,
            )
            .build(cx),
        )
        .child(
            ReviewScore::new(
                "score",
                ReviewScoreLabels {
                    name: "Rating".into(),
                    total: "0".into(),
                    rows: std::array::from_fn(|i| format!("{i}")),
                },
                [u32::MAX; 5],
            )
            .build(cx),
        )
        .child(OrderTracker::new("track", "Order", [] as [OrderStage; 0], 9).build(cx))
        .child(OrderTracker::new("far", "Order", [OrderStage::new("A", "")], usize::MAX).build(cx))
        .child(
            Countdown::new(
                "sale",
                "Ends",
                &CountdownModel::new(f64::MAX),
                &TimeUnits::new("d", "h", "m", "s"),
            )
            .boxes(true)
            .build(cx),
        )
        .child(
            AgentSteps::new(
                "run",
                AgentStepLabels {
                    waiting: "W".into(),
                    running: "R".into(),
                    done: "D".into(),
                    failed: "F".into(),
                    retry: "Retry".into(),
                },
                "Run",
                [],
                true,
            )
            .build(cx),
        )
}

#[test]
fn empty_huge_and_out_of_range_inputs_still_draw() {
    let mut rt = Runtime::new((), broken, (320.0, 2000.0), 1.0, false);
    rt.frame();
    rt.advance(0.5);
    rt.frame();
}
