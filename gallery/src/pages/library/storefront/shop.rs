use weft::{Color, ColorExt, Cx, El, Picture, col, wrap_row};
use weft_kit::{
    Button, CartLine, CartList, CartListLabels, Choice, OrderRow, OrderSummary, PlanCard,
    PlanLabels, ProductCard, ProductCardLabels, ProductColor, ProductGallery, ProductGalleryLabels,
    ProductGalleryModel, SaleCountdown, SaleLabels, Segmented, StockLabels, StockLevel, Tone,
};

use crate::App;
use crate::doc::{Example, note, say, stack};

use super::{money, st};

/// A drawn product photo: a lamp (0), a vase (1), a mug (2) or a chair (3) on a soft ground.
pub fn art(kind: u8, ground: u32, body: u32) -> Picture {
    const SIDE: u32 = 240;
    let rgb = |c: u32| [(c >> 16) as u8, (c >> 8) as u8, c as u8];
    let (ground, body) = (rgb(ground), rgb(body));
    let mut out = Vec::with_capacity((SIDE * SIDE * 4) as usize);
    for y in 0..SIDE {
        for x in 0..SIDE {
            let (u, v) = (x as f32 / SIDE as f32, y as f32 / SIDE as f32);
            let dx = u - 0.5;
            let inside = |cx: f32, cy: f32, rx: f32, ry: f32| {
                ((u - cx) / rx).powi(2) + ((v - cy) / ry).powi(2) <= 1.0
            };
            let shape = match kind {
                0 => {
                    (v > 0.2 && v < 0.45 && dx.abs() < 0.1 + (v - 0.2) * 0.6)
                        || (dx.abs() < 0.012 && (0.45..0.78).contains(&v))
                        || inside(0.5, 0.79, 0.16, 0.025)
                }
                1 => inside(0.5, 0.64, 0.2, 0.18) || (dx.abs() < 0.07 && (0.26..0.5).contains(&v)),
                2 => {
                    (dx.abs() < 0.17 && (0.42..0.76).contains(&v))
                        || (inside(0.68, 0.57, 0.1, 0.1) && !inside(0.68, 0.57, 0.055, 0.055))
                }
                _ => {
                    (dx.abs() < 0.18 && ((0.22..0.5).contains(&v) || (0.55..0.63).contains(&v)))
                        || ((dx.abs() - 0.16).abs() < 0.018 && (0.5..0.82).contains(&v))
                }
            };
            let shadow = inside(0.5, 0.82, 0.3, 0.035);
            let shade = 1.0 - v * 0.12;
            let pixel = if shape {
                let light = 1.0 + (0.5 - u) * 0.45;
                body.map(|c| (f32::from(c) * light).min(255.0) as u8)
            } else if shadow {
                ground.map(|c| (f32::from(c) * shade * 0.86) as u8)
            } else {
                ground.map(|c| (f32::from(c) * shade) as u8)
            };
            out.extend_from_slice(&[pixel[0], pixel[1], pixel[2], 255]);
        }
    }
    Picture::from_rgba(SIDE, SIDE, out)
}

pub struct State {
    pictures: Vec<Picture>,
    color: usize,
    saved: bool,
    shown: usize,
    gallery: ProductGalleryModel,
    lines: Vec<CartLine>,
    by_year: bool,
    sale: u64,
    left: u32,
}

impl State {
    fn lines(pictures: &[Picture]) -> Vec<CartLine> {
        vec![
            CartLine::new("lamp", "Arc desk lamp", 8900, 1)
                .detail("Sand, warm light")
                .picture(pictures[0].clone()),
            CartLine::new("vase", "Ridge vase", 3400, 2)
                .detail("Clay, medium")
                .picture(pictures[1].clone()),
            CartLine::new("mug", "Stoneware mug", 1800, 1)
                .detail("Moss green")
                .picture(pictures[2].clone()),
        ]
    }
}

impl Default for State {
    fn default() -> State {
        let pictures = vec![
            art(0, 0xEFE9DF, 0x8A6D4B),
            art(1, 0xE6ECE7, 0xB4603F),
            art(2, 0xEAE7F0, 0x4F6B4A),
            art(3, 0xF0E6E0, 0x3D4A63),
            art(0, 0x2E3036, 0xE8C27A),
        ];
        State {
            lines: State::lines(&pictures),
            pictures,
            color: 0,
            saved: false,
            shown: 0,
            gallery: ProductGalleryModel::default(),
            by_year: false,
            sale: 2 * 86_400 + 4 * 3_600 + 12 * 60 + 9,
            left: 3,
        }
    }
}

fn product_labels() -> ProductCardLabels {
    ProductCardLabels {
        save: "Save".into(),
        colors: "Colour".into(),
        was: "was".into(),
    }
}

pub fn examples(id: &str, s: &App, cx: &Cx) -> Option<Vec<Example>> {
    let v = &s.library.storefront.shop;
    Some(match id {
        "product-card" => {
            let colors = || {
                [
                    ProductColor::new("Sand", Color::hex(0x8A6D4B)),
                    ProductColor::new("Clay", Color::hex(0xB4603F)),
                    ProductColor::new("Ink", Color::hex(0x3D4A63)),
                ]
            };
            let cell = |el: El<App>| col().w(220.0).grow(1.0).max_w(280.0).child(el);
            vec![
                Example::new(
                    "sf-cards",
                    "In a grid",
                    stack(
                        cx,
                        [
                            wrap_row()
                                .w_full()
                                .gap(cx.theme().spacing.s3)
                                .child(cell(
                                    ProductCard::new(
                                        "lamp",
                                        product_labels(),
                                        "Arc desk lamp",
                                        v.pictures[0].clone(),
                                        money(),
                                        8900,
                                    )
                                    .detail("Brass and linen")
                                    .second(v.pictures[4].clone())
                                    .was(11900)
                                    .badge("Sale", Tone::Danger)
                                    .colors(colors(), v.color)
                                    .saved(v.saved)
                                    .on_color(|s: &mut App, _, i| {
                                        st(s).shop.color = i;
                                        say(s, "product-card", format!("Colour {}", i + 1));
                                    })
                                    .on_save(|s: &mut App, _, on| {
                                        st(s).shop.saved = on;
                                        say(
                                            s,
                                            "product-card",
                                            if on { "Saved" } else { "Removed" },
                                        );
                                    })
                                    .on_open(|s: &mut App, _| say(s, "product-card", "Opened"))
                                    .build(cx),
                                ))
                                .child(cell(
                                    ProductCard::new(
                                        "vase",
                                        product_labels(),
                                        "Ridge vase",
                                        v.pictures[1].clone(),
                                        money(),
                                        3400,
                                    )
                                    .detail("Hand thrown")
                                    .badge("New", Tone::Accent)
                                    .build(cx),
                                )),
                            note(s, cx, "product-card", "Point at a card for its second picture"),
                        ],
                    ),
                )
                .description("A second picture on hover, colours to pick and a heart to save.")
                .code(r#"ProductCard::new("lamp", labels, name, picture, money, 8900).second(other).build(cx)"#),
            ]
        }
        "product-gallery" => vec![
            Example::new(
                "sf-gallery",
                "Thumbs and zoom",
                col().w_full().max_w(440.0).child(
                    ProductGallery::new(
                        "gallery",
                        ProductGalleryLabels {
                            name: "Pictures of the lamp".into(),
                            zoom: "Zoom".into(),
                        },
                        [
                            (v.pictures[0].clone(), "The lamp in daylight".to_string()),
                            (v.pictures[4].clone(), "The lamp at night".to_string()),
                            (v.pictures[3].clone(), "Beside a chair".to_string()),
                        ],
                        v.shown,
                        &v.gallery,
                        |s: &mut App| &mut st(s).shop.gallery,
                    )
                    .on_change(|s: &mut App, _, i| st(s).shop.shown = i)
                    .build(cx),
                ),
            )
            .description("Press the picture to zoom; it follows the pointer. Arrows change it.")
            .code(r#"ProductGallery::new("g", labels, pictures, shown, &s.gallery, |s| &mut s.gallery)"#),
        ],
        "cart-list" => {
            let labels = CartListLabels {
                name: "Your cart".into(),
                remove: "Remove".into(),
                quantity: "Quantity".into(),
                increase: "One more".into(),
                decrease: "One less".into(),
                subtotal: "Subtotal".into(),
                empty: "Your cart is empty".into(),
            };
            let checkout = Button::new("cart-checkout", "Check out")
                .on_press(|s: &mut App, _| say(s, "cart-list", "Checking out"))
                .build(cx)
                .w_full();
            vec![
                Example::new(
                    "sf-cart",
                    "Lines and sum",
                    col()
                        .w_full()
                        .max_w(420.0)
                        .gap(cx.theme().spacing.s3)
                        .child(
                            CartList::new("cart", labels, money(), v.lines.clone())
                                .action(checkout)
                                .on_quantity(|s: &mut App, _, (id, n)| {
                                    let lines = &mut st(s).shop.lines;
                                    if let Some(line) = lines.iter_mut().find(|l| l.id == id) {
                                        line.quantity = n;
                                    }
                                    say(s, "cart-list", format!("{n} of {id}"));
                                })
                                .on_remove(|s: &mut App, _, id| {
                                    st(s).shop.lines.retain(|l| l.id != id);
                                    say(s, "cart-list", format!("Removed {id}"));
                                })
                                .build(cx),
                        )
                        .child(note(s, cx, "cart-list", "Three lines")),
                )
                .description("Counts and sums roll; a removed line closes its room. Put it in a sheet for a drawer.")
                .code(r#"CartList::new("cart", labels, money, lines).on_remove(..).build(cx)"#),
            ]
        }
        "order-summary" => vec![
            Example::new(
                "sf-summary",
                "The sum of an order",
                col().w_full().max_w(360.0).child(
                    OrderSummary::new(
                        "order",
                        "Summary",
                        "Total",
                        money(),
                        [
                            OrderRow::new("Subtotal", 17500),
                            OrderRow::new("Shipping", 0).words("Free"),
                            OrderRow::new("Spring code", -1750),
                            OrderRow::new("Tax", 1260),
                        ],
                    )
                    .note("Prices include all duties.")
                    .footer(Button::new("pay", "Pay now").build(cx).w_full())
                    .build(cx),
                ),
            )
            .description("A row that takes off is green; the total rolls when a row changes.")
            .code(r#"OrderSummary::new("order", "Summary", "Total", money, rows).build(cx)"#),
        ],
        "plan-card" => {
            let labels = |name: &str| PlanLabels {
                per_month: "/ month".into(),
                per_year: "/ year".into(),
                choose: format!("Choose {name}"),
                current: "Current plan".into(),
            };
            let cell = |el: El<App>| col().w(220.0).grow(1.0).child(el);
            let switch = Segmented::new(
                "plan-cycle",
                "Billing period",
                [Choice::from("Monthly"), Choice::from("Yearly")],
            )
            .selected(Some(usize::from(v.by_year)))
            .on_select(|s: &mut App, _, i| {
                st(s).shop.by_year = i == 1;
                say(s, "plan-card", if i == 1 { "Yearly" } else { "Monthly" });
            })
            .build(cx);
            let plans = wrap_row()
                .w_full()
                .gap(cx.theme().spacing.s3)
                .align(weft::Align::Stretch)
                .child(cell(
                    PlanCard::new("plan-free", labels("Solo"), "Solo", money(), 0, 0)
                        .blurb("For one person trying it out.")
                        .by_year(v.by_year)
                        .features(["3 projects", "Basic reports", "Community help"])
                        .current(true)
                        .build(cx),
                ))
                .child(cell(
                    PlanCard::new("plan-team", labels("Team"), "Team", money(), 1200, 12000)
                        .blurb("For a team that ships together.")
                        .by_year(v.by_year)
                        .saving("2 months free")
                        .features(["Unlimited projects", "Shared boards", "Priority help"])
                        .featured("Popular")
                        .on_choose(|s: &mut App, _| say(s, "plan-card", "Chose Team"))
                        .build(cx),
                ));
            vec![
                Example::new(
                    "sf-plans",
                    "Plans",
                    col()
                        .w_full()
                        .align(weft::Align::Center)
                        .gap(cx.theme().spacing.s4)
                        .child(switch)
                        .child(plans)
                        .child(note(s, cx, "plan-card", "Monthly")),
                )
                .description("The price rolls as the period changes; the saving is said with it.")
                .code(r#"PlanCard::new("team", labels, "Team", money, 1200, 12000).by_year(on).build(cx)"#),
            ]
        }
        "stock-level" => {
            let labels = || StockLabels {
                name: "Stock".into(),
                plenty: "In stock".into(),
                low: "Only {n} left".into(),
                out: "Sold out".into(),
            };
            vec![
                Example::new(
                    "sf-stock",
                    "Plenty, few, none",
                    col()
                        .w_full()
                        .max_w(320.0)
                        .gap(cx.theme().spacing.s5)
                        .child(StockLevel::new("stock-many", labels(), 42, 50).build(cx))
                        .child(StockLevel::new("stock-few", labels(), v.left, 50).build(cx))
                        .child(StockLevel::new("stock-none", labels(), 0, 50).build(cx))
                        .child(
                            Button::new("stock-take", "Buy one")
                                .on_press(|s: &mut App, _| {
                                    let left = &mut st(s).shop.left;
                                    *left = left.saturating_sub(1);
                                })
                                .build(cx),
                        ),
                )
                .description("The words say it first; the bar and its tone follow.")
                .code(r#"StockLevel::new("stock", labels, 3, 50).build(cx)"#),
            ]
        }
        "sale-countdown" => vec![
            Example::new(
                "sf-countdown",
                "A sale that ends",
                SaleCountdown::new(
                    "sale",
                    SaleLabels {
                        name: "Spring sale ends in".into(),
                        days: "days".into(),
                        hours: "hours".into(),
                        minutes: "min".into(),
                        seconds: "sec".into(),
                        ended: "The sale has ended".into(),
                    },
                    v.sale,
                )
                .on_second(|s: &mut App, _| {
                    let sale = &mut st(s).shop.sale;
                    *sale = sale.saturating_sub(1);
                })
                .build(cx),
            )
            .description("The digits roll each second.")
            .code(r#"SaleCountdown::new("sale", labels, s.left).on_second(|s, _| s.left -= 1).build(cx)"#),
        ],
        _ => return None,
    })
}
