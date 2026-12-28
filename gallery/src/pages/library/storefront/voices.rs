use weft::{Cx, col};
use weft_kit::{
    Quote, QuoteCard, QuoteCarousel, QuoteCarouselLabels, QuoteWall, QuoteWallModel, ReviewCard,
    ReviewCardLabels, ReviewScore, ReviewScoreLabels,
};

use crate::App;
use crate::doc::{Example, note, say, stack};

use super::st;

#[derive(Default)]
pub struct State {
    shown: usize,
    before: usize,
    wall: QuoteWallModel,
    picked: Option<u8>,
    helpful: bool,
}

fn quotes() -> Vec<Quote> {
    vec![
        Quote::new(
            "We moved our whole planning week into it and nobody asked to move back.",
            "Nora Lindqvist",
        )
        .role("Head of operations, Harbor Labs")
        .stars(5),
        Quote::new(
            "The first tool our support team learned without a training session.",
            "Sam Okafor",
        )
        .role("Support lead, Fieldnote")
        .stars(5),
        Quote::new(
            "Fast on an old laptop. That is the whole review, and it is enough.",
            "Priya Raman",
        )
        .role("Independent designer")
        .stars(4),
        Quote::new(
            "Our month end close went from four days to an afternoon.",
            "Marco Bianchi",
        )
        .role("Finance, Orchard & Co")
        .stars(5),
        Quote::new("I stopped keeping a second list on paper.", "Hana Sato").role("Producer"),
        Quote::new(
            "Clear enough that new hires find things on their own, which saves me an hour a day.",
            "Lena Fischer",
        )
        .role("Studio manager")
        .stars(4),
    ]
}

fn review_labels(stars: u8) -> ReviewCardLabels {
    ReviewCardLabels {
        stars: format!("{stars} out of 5 stars"),
        verified: "Verified buyer".into(),
        helpful: "Helpful".into(),
    }
}

pub fn examples(id: &str, s: &App, cx: &Cx) -> Option<Vec<Example>> {
    let v = &s.library.storefront.voices;
    Some(match id {
        "quote-card" => vec![
            Example::new(
                "sf-card",
                "A quote",
                col()
                    .w_full()
                    .max_w(420.0)
                    .child(QuoteCard::new("quote-one", quotes().remove(0)).build(cx)),
            )
            .description("The words, the stars when there are any, and who said it.")
            .code(r#"QuoteCard::new("quote", Quote::new(words, name).role(role).stars(5)).build(cx)"#),
        ],
        "quote-carousel" => vec![
            Example::new(
                "sf-carousel",
                "One at a time",
                stack(
                    cx,
                    [
                        QuoteCarousel::new(
                            "quotes",
                            QuoteCarouselLabels {
                                name: "What people say".into(),
                                previous: "Previous quote".into(),
                                next: "Next quote".into(),
                            },
                            quotes().into_iter().take(4),
                            v.shown,
                        )
                        .previous(v.before)
                        .on_change(|s: &mut App, _, i| {
                            let v = &mut st(s).voices;
                            v.before = v.shown;
                            v.shown = i;
                            say(s, "quote-carousel", format!("Showing quote {}", i + 1));
                        })
                        .build(cx),
                        note(s, cx, "quote-carousel", "Showing quote 1"),
                    ],
                ),
            )
            .description("Faces under the quote choose whose words are shown; arrows step.")
            .code(r#"QuoteCarousel::new("quotes", labels, quotes, shown).on_change(..).build(cx)"#),
        ],
        "quote-wall" => vec![
            Example::new(
                "sf-wall",
                "Columns that drift",
                QuoteWall::new("wall", "Customer quotes", quotes(), &v.wall, |s: &mut App| {
                    &mut st(s).voices.wall
                })
                .height(380.0)
                .surface(cx.theme().colors.raised)
                .build(cx),
            )
            .description("Each column moves at its own pace and holds still under the pointer.")
            .code(r#"QuoteWall::new("wall", name, quotes, &s.wall, |s| &mut s.wall).build(cx)"#),
        ],
        "review-score" => {
            let labels = ReviewScoreLabels {
                name: "Customer rating".into(),
                total: "1,284 reviews".into(),
                rows: ["1 star", "2 stars", "3 stars", "4 stars", "5 stars"].map(String::from),
            };
            vec![
                Example::new(
                    "sf-score",
                    "Score and spread",
                    stack(
                        cx,
                        [
                            ReviewScore::new("score", labels, [31, 24, 96, 281, 852])
                                .picked(v.picked)
                                .on_pick(|s: &mut App, _, stars| {
                                    st(s).voices.picked = stars;
                                    let words = stars.map_or_else(
                                        || "All reviews".to_string(),
                                        |n| format!("Only {n} star reviews"),
                                    );
                                    say(s, "review-score", words);
                                })
                                .build(cx),
                            note(s, cx, "review-score", "All reviews"),
                        ],
                    ),
                )
                .description("The average, and a bar for each number of stars to filter by.")
                .code(r#"ReviewScore::new("score", labels, [31, 24, 96, 281, 852]).build(cx)"#),
            ]
        }
        "review-card" => vec![
            Example::new(
                "sf-reviews",
                "Reviews",
                stack(
                    cx,
                    [
                        ReviewCard::new(
                            "review-a",
                            review_labels(5),
                            "Jonas Berg",
                            5,
                            "Warm light without glare, and the dimmer goes low enough to read in bed.",
                        )
                        .title("Exactly what the desk needed")
                        .when("3 days ago")
                        .verified(true)
                        .helpful(12 + u32::from(v.helpful), v.helpful)
                        .on_helpful(|s: &mut App, _, on| st(s).voices.helpful = on)
                        .build(cx),
                        ReviewCard::new(
                            "review-b",
                            review_labels(3),
                            "Amara Diallo",
                            3,
                            "Good lamp, but the cable is shorter than I expected.",
                        )
                        .when("Last week")
                        .build(cx),
                    ],
                ),
            )
            .description("A buyer the shop knows is marked; anyone can say a review helped.")
            .code(r#"ReviewCard::new("r", labels, name, 5, body).verified(true).build(cx)"#),
        ],
        _ => return None,
    })
}
