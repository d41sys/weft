use weft::{Builtin, Cx, El, col, row};
use weft_kit::{
    ActivityEntry, ActivityFeed, AnnouncementBar, AnnouncementLabels, Button, ButtonSize,
    ButtonVariant, ChecklistItem, ChecklistLabels, DeltaLabels, FaqBlock, FaqEntry, InviteBlock,
    InviteLabels, Invitee, Metric, MetricGrid, NewsletterForm, NewsletterLabels, NewsletterState,
    OnboardingChecklist, ProfileHeader, ProfileStat, SiteStep, StatFigure, StatsBand, StepsBlock,
    TeamGrid, TeamPerson, looks_like_email,
};

use crate::App;
use crate::doc::{Example, note, say, stack};

use super::st;

pub struct State {
    faq: Vec<String>,
    news: usize,
    bar_gone: bool,
    email: String,
    signup: NewsletterState,
    tries: u64,
    metric: String,
    feed: u32,
    done: [bool; 3],
    open: String,
    invite: String,
    role: usize,
    pending: Vec<Invitee>,
    copied: bool,
}

impl Default for State {
    fn default() -> State {
        State {
            faq: vec!["trial".into()],
            news: 0,
            bar_gone: false,
            email: String::new(),
            signup: NewsletterState::Idle,
            tries: 0,
            metric: "revenue".into(),
            feed: 0,
            done: [true, false, false],
            open: "invite".into(),
            invite: String::new(),
            role: 0,
            pending: vec![Invitee::new("sam@example.org", "Member")],
            copied: false,
        }
    }
}

pub fn examples(id: &str, s: &App, cx: &Cx) -> Option<Vec<Example>> {
    let v = &s.library.storefront.page;
    let gap = cx.theme().spacing.s3;
    let narrow = |el: El<App>, w: f32| col().w_full().max_w(w).gap(gap).child(el);
    Some(match id {
        "faq-block" => vec![
            Example::new(
                "sf-faq",
                "Questions",
                FaqBlock::new(
                    "faq",
                    "Common questions",
                    [
                        FaqEntry::new("trial", "Is there a trial?", "Fourteen days, with every feature and no card."),
                        FaqEntry::new("seats", "How are seats counted?", "A seat is a person who signed in during the month."),
                        FaqEntry::new("export", "Can I take my data with me?", "Yes: everything exports as files at any time."),
                    ],
                    v.faq.clone(),
                )
                .lead("Short answers to what people ask first.")
                .aside(
                    Button::new("faq-ask", "Ask us something else")
                        .variant(ButtonVariant::Secondary)
                        .size(ButtonSize::Compact)
                        .build(cx),
                )
                .on_toggle(|s: &mut App, _, id| {
                    let open = &mut st(s).page.faq;
                    if let Some(i) = open.iter().position(|o| *o == id) {
                        open.remove(i);
                    } else {
                        open.push(id);
                    }
                })
                .build(cx),
            )
            .description("A heading beside the questions, or over them when narrow.")
            .code(r#"FaqBlock::new("faq", heading, entries, open).on_toggle(..).build(cx)"#),
        ],
        "steps-block" => vec![
            Example::new(
                "sf-how",
                "How it works",
                StepsBlock::new(
                    "how",
                    "Up and running in three steps",
                    [
                        SiteStep::new("Create a space", "Name it and pick who it is for."),
                        SiteStep::new("Bring your work", "Import a sheet or start from a template."),
                        SiteStep::new("Invite the team", "Everyone sees the same page at once."),
                    ],
                )
                .build(cx),
            )
            .description("Numbered steps across, or down when narrow.")
            .code(r#"StepsBlock::new("how", heading, steps).build(cx)"#),
        ],
        "announcement-bar" => {
            let labels = AnnouncementLabels {
                name: "Announcements".into(),
                previous: "Previous".into(),
                next: "Next".into(),
                dismiss: "Dismiss".into(),
            };
            let demo: El<App> = if v.bar_gone {
                Button::new("bar-back", "Show the bar again")
                    .variant(ButtonVariant::Secondary)
                    .size(ButtonSize::Compact)
                    .on_press(|s: &mut App, _| st(s).page.bar_gone = false)
                    .build(cx)
            } else {
                AnnouncementBar::new(
                    "news",
                    labels,
                    [
                        ("Version 4 is out with shared boards.", "Read the notes"),
                        ("Spring sale: two months free on yearly plans.", "See plans"),
                    ],
                    v.news,
                )
                .on_change(|s: &mut App, _, i| {
                    st(s).page.news = i;
                    say(s, "announcement-bar", format!("Item {}", i + 1));
                })
                .on_follow(|s: &mut App, _, i| {
                    say(s, "announcement-bar", format!("Followed {}", i + 1));
                })
                .on_dismiss(|s: &mut App, _| {
                    st(s).page.bar_gone = true;
                    say(s, "announcement-bar", "Dismissed");
                })
                .build(cx)
            };
            vec![
                Example::new(
                    "sf-bar",
                    "News over a page",
                    stack(cx, [demo, note(s, cx, "announcement-bar", "Item 1")]),
                )
                .description("One item at a time, a link and a press that puts it away.")
                .code(r#"AnnouncementBar::new("news", labels, items, shown).on_dismiss(..).build(cx)"#),
            ]
        }
        "newsletter-form" => vec![
            Example::new(
                "sf-signup",
                "Sign up",
                narrow(
                    NewsletterForm::new(
                        "letter",
                        NewsletterLabels {
                            email: "Email address".into(),
                            hint: "you@example.org".into(),
                            subscribe: "Subscribe".into(),
                            done: "Check your inbox to confirm".into(),
                            refused: "That address is not complete".into(),
                        },
                        "The monthly letter",
                        v.email.clone(),
                        v.signup,
                    )
                    .lead("One message a month. Leave at any time.")
                    .on_input(|s: &mut App, _, text| {
                        let p = &mut st(s).page;
                        p.email = text;
                        p.signup = NewsletterState::Idle;
                    })
                    .on_submit(|s: &mut App, _| {
                        let p = &mut st(s).page;
                        p.signup = if looks_like_email(&p.email) {
                            NewsletterState::Done
                        } else {
                            p.tries += 1;
                            NewsletterState::Refused(p.tries)
                        };
                    })
                    .build(cx),
                    560.0,
                ),
            )
            .description("A refusal shakes and says why; success takes the field's place.")
            .code(r#"NewsletterForm::new("n", labels, heading, value, state).on_submit(..).build(cx)"#),
        ],
        "team-grid" => vec![
            Example::new(
                "sf-team",
                "The team",
                TeamGrid::new(
                    "team",
                    "Our team",
                    [
                        TeamPerson::new("Nora Lindqvist", "Founder")
                            .about("Keeps the roadmap short and the coffee strong.")
                            .link("Email", Builtin::Mail)
                            .link("Website", Builtin::Globe),
                        TeamPerson::new("Marco Bianchi", "Engineering")
                            .about("Makes the slow parts fast.")
                            .link("Email", Builtin::Mail),
                        TeamPerson::new("Priya Raman", "Design")
                            .about("Draws it three times before anyone sees it.")
                            .link("Email", Builtin::Mail)
                            .link("Website", Builtin::Globe),
                    ],
                )
                .build(cx),
            )
            .description("As many cards across as fit.")
            .code(r#"TeamGrid::new("team", name, people).on_link(..).build(cx)"#),
        ],
        "stats-band" => vec![
            Example::new(
                "sf-band",
                "In numbers",
                StatsBand::new(
                    "stats",
                    "In numbers",
                    [
                        StatFigure::new(12400.0, "teams"),
                        StatFigure::new(99.98, "uptime over the year").decimals(2).suffix("%"),
                        StatFigure::new(38.0, "countries"),
                        StatFigure::new(4.0, "minutes to first project").suffix(" min"),
                    ],
                )
                .build(cx),
            )
            .description("Large figures that roll when they change.")
            .code(r#"StatsBand::new("s", name, figures).build(cx)"#),
        ],
        "metric-grid" => {
            let delta = DeltaLabels::new("up", "down", "no change");
            vec![
                Example::new(
                    "sf-metrics",
                    "Choose a measure",
                    stack(
                        cx,
                        [
                            MetricGrid::new(
                                "metrics",
                                "This month",
                                delta,
                                [
                                    Metric::new("revenue", "Revenue", "$48,210")
                                        .change(12.4)
                                        .course([3.0, 4.0, 3.5, 5.0, 6.2, 6.0, 7.4]),
                                    Metric::new("orders", "Orders", "1,093")
                                        .change(4.1)
                                        .course([5.0, 5.5, 5.2, 5.8, 6.0, 6.4, 6.3]),
                                    Metric::new("refunds", "Refunds", "18")
                                        .change(-22.0)
                                        .down_is_good()
                                        .course([8.0, 7.0, 7.4, 5.0, 4.0, 4.2, 3.0]),
                                    Metric::new("visits", "Visits", "92.4k")
                                        .change(-1.8)
                                        .course([6.0, 6.4, 6.1, 5.9, 6.0, 5.7, 5.8]),
                                ],
                            )
                            .selected(v.metric.clone())
                            .on_select(|s: &mut App, _, id| {
                                say(s, "metric-grid", format!("Chose {id}"));
                                st(s).page.metric = id;
                            })
                            .build(cx),
                            note(s, cx, "metric-grid", "Chose revenue"),
                        ],
                    ),
                )
                .description("One sheet divided by hairlines; the chosen measure is marked.")
                .code(r#"MetricGrid::new("m", name, delta_labels, metrics).selected(id).on_select(..)"#),
            ]
        }
        "activity-feed" => {
            let mut entries = Vec::new();
            for n in (0..v.feed).rev() {
                entries.push(
                    ActivityEntry::new(format!("new-{n}"), "Priya Raman", "closed", "a task")
                        .at("Today", "now"),
                );
            }
            entries.extend([
                ActivityEntry::new("a", "Nora Lindqvist", "commented on", "Pricing page")
                    .at("Today", "09:41")
                    .note("Can we show the yearly price first?"),
                ActivityEntry::new("b", "Marco Bianchi", "shipped", "Faster search").at("Today", "08:15"),
                ActivityEntry::new("c", "Hana Sato", "joined", "the Design space").at("Yesterday", "17:02"),
                ActivityEntry::new("d", "Sam Okafor", "uploaded", "Q4 report").at("Yesterday", "11:30"),
            ]);
            vec![
                Example::new(
                    "sf-feed",
                    "Who did what",
                    narrow(
                        ActivityFeed::new("feed", "Activity", entries)
                            .on_open(|s: &mut App, _, id| say(s, "activity-feed", format!("Opened {id}")))
                            .build(cx),
                        520.0,
                    )
                    .child(row().child(
                        Button::new("feed-add", "Something happens")
                            .variant(ButtonVariant::Secondary)
                            .size(ButtonSize::Compact)
                            .on_press(|s: &mut App, _| {
                                st(s).page.feed += 1;
                                say(s, "activity-feed", "A task was closed");
                            })
                            .build(cx),
                    ))
                    .child(note(s, cx, "activity-feed", "Four entries")),
                )
                .description("Grouped by day; a new entry slips in and the rest make room.")
                .code(r#"ActivityFeed::new("f", name, entries).on_open(..).build(cx)"#),
            ]
        }
        "onboarding-checklist" => {
            let items = [
                ("profile", "Add your photo", "People find you faster with a face.", "Upload"),
                ("invite", "Invite a teammate", "Work shows up for both of you as it happens.", "Invite"),
                ("project", "Create a project", "Start from a template or from nothing.", "New project"),
            ];
            vec![
                Example::new(
                    "sf-checklist",
                    "Get started",
                    narrow(
                        OnboardingChecklist::new(
                            "start",
                            ChecklistLabels {
                                heading: "Get started".into(),
                                progress: "{done} of {all} done".into(),
                                finished: "You are all set".into(),
                            },
                            items.iter().enumerate().map(|(i, (id, title, text, action))| {
                                ChecklistItem::new(*id, *title).about(*text, *action).done(v.done[i])
                            }),
                            v.open.clone(),
                        )
                        .on_open(|s: &mut App, _, id| st(s).page.open = id)
                        .on_act(move |s: &mut App, _, id| {
                            let p = &mut st(s).page;
                            let i = ["profile", "invite", "project"].iter().position(|k| *k == id);
                            if let Some(i) = i {
                                p.done[i] = true;
                                p.open = ["profile", "invite", "project"]
                                    .iter()
                                    .zip(p.done)
                                    .find(|(_, done)| !done)
                                    .map(|(k, _)| k.to_string())
                                    .unwrap_or_default();
                            }
                            say(s, "onboarding-checklist", format!("Did {id}"));
                        })
                        .build(cx),
                        480.0,
                    )
                    .child(note(s, cx, "onboarding-checklist", "One done")),
                )
                .description("A bar of how far, and one task open at a time.")
                .code(r#"OnboardingChecklist::new("o", labels, items, open).on_act(..).build(cx)"#),
            ]
        }
        "profile-header" => vec![
            Example::new(
                "sf-profile",
                "A profile",
                ProfileHeader::new("profile", "Nora Lindqvist")
                    .handle("@nora")
                    .about("Runs operations at Harbor Labs. Writes about calm planning.")
                    .stats([
                        ProfileStat::new("128", "projects"),
                        ProfileStat::new("2,410", "followers"),
                        ProfileStat::new("311", "following"),
                    ])
                    .action(
                        Button::new("profile-message", "Message")
                            .variant(ButtonVariant::Secondary)
                            .size(ButtonSize::Compact)
                            .build(cx),
                    )
                    .action(Button::new("profile-follow", "Follow").size(ButtonSize::Compact).build(cx))
                    .build(cx),
            )
            .description("A cover, the face over its edge, and the app's presses.")
            .code(r#"ProfileHeader::new("p", name).handle(h).stats(..).action(button).build(cx)"#),
        ],
        "invite-block" => vec![
            Example::new(
                "sf-invite",
                "Invite",
                narrow(
                    InviteBlock::new(
                        "invite",
                        InviteLabels {
                            heading: "Invite your team".into(),
                            lead: "They get an email with a link to join.".into(),
                            email: "Email".into(),
                            hint: "name@example.org".into(),
                            role: "Role".into(),
                            invite: "Send invite".into(),
                            revoke: "Revoke".into(),
                            copy: "Copy invite link".into(),
                        },
                        v.invite.clone(),
                        ["Member", "Admin"],
                        v.role,
                    )
                    .pending(v.pending.clone())
                    .link("https://example.org/join/7Q2M", v.copied)
                    .on_input(|s: &mut App, _, text| st(s).page.invite = text)
                    .on_role(|s: &mut App, _, i| st(s).page.role = i)
                    .on_invite(|s: &mut App, _| {
                        let p = &mut st(s).page;
                        let email = std::mem::take(&mut p.invite);
                        let role = ["Member", "Admin"][p.role.min(1)];
                        say(s, "invite-block", format!("Invited {email}"));
                        let p = &mut st(s).page;
                        if p.pending.iter().all(|i| i.email != email) {
                            p.pending.push(Invitee::new(email, role));
                        }
                    })
                    .on_revoke(|s: &mut App, _, email| {
                        st(s).page.pending.retain(|p| p.email != email);
                        say(s, "invite-block", format!("Revoked {email}"));
                    })
                    .on_copy(|s: &mut App, _| st(s).page.copied = true)
                    .build(cx),
                    460.0,
                )
                .child(note(s, cx, "invite-block", "One invite pending")),
            )
            .description("An address and a role, who has not joined yet, and a link.")
            .code(r#"InviteBlock::new("i", labels, value, roles, role).pending(..).build(cx)"#),
        ],
        _ => return None,
    })
}
