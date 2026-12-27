use weft::{Builtin, Cx, El, col, row, wrap_row};
use weft_kit::{
    BoardingPass, Button, ButtonSize, ButtonVariant, CardBrand, CardFace, CheckoutLabels,
    CheckoutStep, CheckoutSteps, Coupon, CouponLabels, GiftCard, OrderStage, OrderTracker,
    PassField, PayMethod, PaymentCard, PaymentCardLabels, PaymentMethods, Receipt, ReceiptLine,
    Text, TextInk, TicketStub, TypeSize,
};

use crate::App;
use crate::doc::{Example, note, say, stack};

use super::{money, st};

pub struct State {
    turned: bool,
    method: String,
    step: usize,
    stage: usize,
    print: u64,
    copied: bool,
}

impl Default for State {
    fn default() -> State {
        State {
            turned: false,
            method: "card".into(),
            step: 1,
            stage: 2,
            print: 0,
            copied: false,
        }
    }
}

fn words(cx: &Cx, s: &str) -> El<App> {
    Text::new(s)
        .size(TypeSize::Sm)
        .ink(TextInk::Muted)
        .build(cx)
}

fn card_labels() -> PaymentCardLabels {
    PaymentCardLabels {
        name: "Payment card".into(),
        holder: "Card holder".into(),
        expires: "Expires".into(),
        code: "Security code".into(),
        turn: "Turn the card over".into(),
    }
}

pub fn examples(id: &str, s: &App, cx: &Cx) -> Option<Vec<Example>> {
    let v = &s.library.storefront.pay;
    let gap = cx.theme().spacing.s3;
    Some(match id {
        "payment-card" => {
            let main = PaymentCard::new(
                "pay-card",
                card_labels(),
                "4000 1234 5678 9010",
                "Nora Lindqvist",
                "08/29",
            )
            .code("482")
            .brand(CardBrand::new("Card network A"))
            .turned(v.turned)
            .on_turn(|s: &mut App, _| {
                let t = &mut st(s).pay.turned;
                *t = !*t;
                let side = if *t { "Back" } else { "Front" };
                say(s, "payment-card", side);
            })
            .build(cx);
            let mut faces = wrap_row().w_full().gap(gap);
            for (i, face) in CardFace::ALL.into_iter().enumerate().skip(1) {
                faces = faces.child(
                    PaymentCard::new(
                        format!("face-{i}"),
                        card_labels(),
                        "•••• •••••• 31005",
                        "Sam Okafor",
                        "11/28",
                    )
                    .brand(CardBrand::new("Bank B"))
                    .face(face)
                    .width(240.0)
                    .build(cx),
                );
            }
            vec![
                Example::new(
                    "sf-turn",
                    "Turns for the code",
                    stack(cx, [main, note(s, cx, "payment-card", "Front")]),
                )
                .description("Press the card to see its back.")
                .code(r#"PaymentCard::new("c", labels, number, holder, expires).code("482").turned(on)"#),
                Example::new("sf-faces", "Faces", faces)
                    .description("Four more paints; the kit draws no network's mark.")
                    .code(r#".face(CardFace::Tide).brand(CardBrand::new(name).mark(icon))"#),
            ]
        }
        "payment-methods" => {
            let fields = col()
                .w_full()
                .gap(gap)
                .child(words(cx, "The card's fields go here."))
                .child(
                    Button::new("use-card", "Use this card")
                        .size(ButtonSize::Compact)
                        .build(cx),
                );
            vec![
                Example::new(
                    "sf-methods",
                    "Choice rows that open",
                    col()
                        .w_full()
                        .max_w(460.0)
                        .gap(gap)
                        .child(
                            PaymentMethods::new(
                                "methods",
                                "Payment method",
                                [
                                    PayMethod::new("card", "Card", Builtin::CreditCard)
                                        .note("Debit or credit")
                                        .body(fields),
                                    PayMethod::new("bank", "Bank transfer", Builtin::Building)
                                        .note("Takes one to two days")
                                        .body(words(cx, "The account details arrive by email.")),
                                    PayMethod::new("gift", "Gift card", Builtin::Gift)
                                        .note("Use a balance")
                                        .body(words(cx, "Enter the code from your card.")),
                                ],
                                v.method.clone(),
                            )
                            .on_choose(|s: &mut App, _, id| {
                                say(s, "payment-methods", format!("Paying by {id}"));
                                st(s).pay.method = id;
                            })
                            .build(cx),
                        )
                        .child(note(s, cx, "payment-methods", "Paying by card")),
                )
                .description("One row is chosen and shows its fields.")
                .code(
                    r#"PaymentMethods::new("pay", name, methods, chosen).on_choose(..).build(cx)"#,
                ),
            ]
        }
        "checkout-steps" => {
            let next = |key: &str, label: &str, to: usize| {
                Button::new(key.to_string(), label.to_string())
                    .size(ButtonSize::Compact)
                    .on_press(move |s: &mut App, _| {
                        st(s).pay.step = to;
                        say(s, "checkout-steps", format!("Step {}", to + 1));
                    })
                    .build(cx)
            };
            let form = |text: &str, press: El<App>| {
                col()
                    .w_full()
                    .gap(gap)
                    .child(words(cx, text))
                    .child(row().child(press))
            };
            vec![
                Example::new(
                    "sf-steps",
                    "One step at a time",
                    col()
                        .w_full()
                        .max_w(460.0)
                        .gap(gap)
                        .child(
                            CheckoutSteps::new(
                                "checkout",
                                CheckoutLabels {
                                    name: "Checkout".into(),
                                    edit: "Edit".into(),
                                    done: "Done".into(),
                                },
                                [
                                    CheckoutStep::new(
                                        "Contact",
                                        form("Where to send the receipt.", next("to-ship", "Continue", 1)),
                                    )
                                    .summary("nora@example.org"),
                                    CheckoutStep::new(
                                        "Delivery",
                                        form("Where the parcel goes.", next("to-pay", "Continue to payment", 2)),
                                    )
                                    .summary("12 Harbour Lane, standard"),
                                    CheckoutStep::new(
                                        "Payment",
                                        form("How to pay.", next("place", "Place order", 3)),
                                    )
                                    .summary("Card ending 9010"),
                                ],
                                v.step,
                            )
                            .on_edit(|s: &mut App, _, i| {
                                st(s).pay.step = i;
                                say(s, "checkout-steps", format!("Step {}", i + 1));
                            })
                            .build(cx),
                        )
                        .child(note(s, cx, "checkout-steps", "Step 2")),
                )
                .description("Done steps close to what was chosen there, with a press to change it.")
                .code(r#"CheckoutSteps::new("checkout", labels, steps, current).on_edit(..).build(cx)"#),
            ]
        }
        "order-tracker" => {
            let stages = || {
                [
                    OrderStage::new("Ordered", "Mon 09:12"),
                    OrderStage::new("Packed", "Mon 16:40"),
                    OrderStage::new("Shipped", "Tue 07:05"),
                    OrderStage::new("Delivered", "Expected Thu"),
                ]
            };
            vec![
                Example::new(
                    "sf-tracker",
                    "Where it is",
                    col()
                        .w_full()
                        .gap(cx.theme().spacing.s4)
                        .child(
                            OrderTracker::new("track", "Order 4821", stages(), v.stage).build(cx),
                        )
                        .child(
                            row().child(
                                Button::new("track-on", "Next stage")
                                    .variant(ButtonVariant::Secondary)
                                    .size(ButtonSize::Compact)
                                    .on_press(|s: &mut App, _| {
                                        let stage = &mut st(s).pay.stage;
                                        *stage = (*stage + 1) % 4;
                                    })
                                    .build(cx),
                            ),
                        ),
                )
                .description("The line fills as far as the order has come.")
                .code(r#"OrderTracker::new("t", "Order 4821", stages, 2).build(cx)"#),
                Example::new(
                    "sf-down",
                    "Down the side",
                    col().w_full().max_w(300.0).child(
                        OrderTracker::new("track-down", "Order 4822", stages(), 1)
                            .width(300.0)
                            .build(cx),
                    ),
                )
                .description("Where there is no room across.")
                .code(r#"OrderTracker::new(..).width(300.0)"#),
            ]
        }
        "receipt" => vec![
            Example::new(
                "sf-receipt",
                "Printed",
                col()
                    .w_full()
                    .align(weft::Align::Center)
                    .gap(gap)
                    .child(
                        Receipt::new(
                            "receipt",
                            "Harbor Goods",
                            "Total",
                            money(),
                            [
                                ReceiptLine::new("Arc desk lamp", 8900),
                                ReceiptLine::new("Ridge vase x2", 6800),
                                ReceiptLine::new("Stoneware mug", 1800),
                                ReceiptLine::new("Discount", -1750),
                            ],
                        )
                        .meta("Order", "#4821")
                        .meta("Date", "2026-12-23")
                        .foot("Thank you for your order")
                        .print(v.print)
                        .build(cx),
                    )
                    .child(
                        Button::new("print", "Print again")
                            .variant(ButtonVariant::Secondary)
                            .size(ButtonSize::Compact)
                            .on_press(|s: &mut App, _| st(s).pay.print += 1)
                            .build(cx),
                    ),
            )
            .description("A torn edge; a new print number prints it in again.")
            .code(r#"Receipt::new("r", shop, "Total", money, lines).print(n).build(cx)"#),
        ],
        "coupon" => vec![
            Example::new(
                "sf-coupon",
                "A code to copy",
                stack(
                    cx,
                    [
                        Coupon::new(
                            "spring",
                            CouponLabels {
                                copy: "Copy code".into(),
                            },
                            "20%",
                            "off everything in the spring range",
                            "SPRING-20",
                        )
                        .terms("Until 30 April, orders over $40")
                        .copied(v.copied)
                        .ground(cx.theme().colors.raised)
                        .on_copy(|s: &mut App, _| {
                            st(s).pay.copied = true;
                            say(s, "coupon", "Copied SPRING-20");
                        })
                        .build(cx),
                        note(s, cx, "coupon", "Not copied"),
                    ],
                ),
            )
            .description("The value, the terms and the code over a tear line.")
            .code(r#"Coupon::new("c", labels, "20%", heading, code).on_copy(..).build(cx)"#),
        ],
        "gift-card" => vec![
            Example::new(
                "sf-gift",
                "A gift",
                GiftCard::new("gift", "Gift card", "$50")
                    .message("Happy birthday, Hana")
                    .code("GIFT-7Q2M-9KD4")
                    .build(cx),
            )
            .description("The sum, whom it is for and its code.")
            .code(r#"GiftCard::new("g", "Gift card", "$50").message(words).code(code).build(cx)"#),
        ],
        "ticket-stub" => vec![
            Example::new(
                "sf-ticket",
                "Admission",
                TicketStub::new(
                    "ticket",
                    "The Night Orchestra",
                    "North Hall, Gothenburg",
                    "Fri 14 May, 19:30",
                )
                .fields([
                    PassField::new("Section", "B"),
                    PassField::new("Row", "12"),
                    PassField::new("Seat", "7"),
                    PassField::new("Door", "East"),
                ])
                .code("Ticket code", "TKT-4821-B12-07")
                .ground(cx.theme().colors.raised)
                .build(cx),
            )
            .description("The event over the tear, the code on the stub.")
            .code(r#"TicketStub::new("t", event, venue, when).fields(..).code(name, value)"#),
        ],
        "boarding-pass" => vec![
            Example::new(
                "sf-pass",
                "Boarding",
                BoardingPass::new(
                    "pass",
                    "Northwind Air",
                    ("GOT", "Gothenburg"),
                    ("LIS", "Lisbon"),
                )
                .fields([
                    PassField::new("Flight", "NW 208"),
                    PassField::new("Gate", "14"),
                    PassField::new("Seat", "23A"),
                    PassField::new("Boarding", "07:35"),
                ])
                .code("Boarding code", "NW208-23A-4821")
                .ground(cx.theme().colors.raised)
                .build(cx),
            )
            .description("From, to, the fields and bars to scan.")
            .code(r#"BoardingPass::new("p", carrier, ("GOT", city), ("LIS", city)).fields(..)"#),
        ],
        _ => return None,
    })
}
