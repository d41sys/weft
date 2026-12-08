//! App patterns & social page: NotificationCenter, CommentThread, ReactionBar, PricingTable,
//! NavigationRail, SpeedDial, AnchorToc, and CountdownFx.

use std::rc::Rc;

use weft::{Align, Builtin, Cx, El, col, row};
use weft_kit::{
    AnchorToc, CommentEntry, CommentThread, CommentThreadLabels, CountdownFx, CountdownLabels,
    NavigationRail, NotificationCenter, NotificationCenterLabels, PricingTable, PricingTableLabels,
    PricingTier, RailItem, SpeedDial, SpeedDialAction, TocHeading, Tone,
};

use super::readout;
use crate::Kit;

/// Builds the App patterns & social gallery page.
pub fn app_patterns(s: &Kit, cx: &Cx) -> El<Kit> {
    let t = cx.theme();

    let panel = |title: &str, subtitle: &str, body: El<Kit>| super::panel(t, title, subtitle, body);

    let notif_panel = panel(
        "NotificationCenter (Activity Inbox)",
        "Filterable All / Unread inbox with semantic unread dots, timestamps, and Mark all read.",
        NotificationCenter::new(
            "app-notif",
            NotificationCenterLabels {
                name: "Notifications".into(),
                filter: "Filter notifications".into(),
                all: "All".into(),
                unread_tab: Rc::new(|n| format!("Unread ({n})")),
                unread: "Unread".into(),
                mark_all: "Mark all read".into(),
                empty: "All caught up.".into(),
            },
            s.app_notifs.clone(),
            s.app_notif_filter,
        )
        .on_filter(|k: &mut Kit, _, f| k.app_notif_filter = f)
        .on_mark_read(|k: &mut Kit, _, id| {
            if let Some(n) = k.app_notifs.iter_mut().find(|n| n.id == id) {
                n.unread = false;
                k.app_note = format!("Read {}", n.title);
            }
        })
        .on_mark_all(|k: &mut Kit, _| {
            for n in &mut k.app_notifs {
                n.unread = false;
            }
            k.app_note = "Marked all notifications read".into();
        })
        .build(cx),
    );

    let comment_panel = panel(
        "CommentThread & ReactionBar",
        "Collaborative thread with initials avatars, interactive reaction chips, resolve state, and inline reply.",
        CommentThread::new(
            "app-thread",
            CommentThreadLabels {
                name: "Comments".into(),
                count: std::rc::Rc::new(|n| format!("{n} comments")),
                resolve: "Resolve".into(),
                resolved: "Resolved".into(),
                reply: "Reply".into(),
                placeholder: "Write a reply…".into(),
                send: "Send".into(),
            },
            s.app_comments.clone(),
        )
        .reactions(s.app_reactions.clone())
        .resolved(s.app_thread_resolved)
        .draft(&s.app_reply_draft)
        .on_toggle_resolved(|k: &mut Kit, _| {
            k.app_thread_resolved = !k.app_thread_resolved;
            k.app_note = if k.app_thread_resolved {
                "Thread resolved".into()
            } else {
                "Thread reopened".into()
            };
        })
        .on_toggle_reaction(|k: &mut Kit, _, id| {
            if let Some(rx) = k.app_reactions.iter_mut().find(|r| r.id == id) {
                rx.reacted = !rx.reacted;
                if rx.reacted {
                    rx.count += 1;
                } else {
                    rx.count = rx.count.saturating_sub(1);
                }
                k.app_note = format!("Reaction {}: {}", rx.label, rx.count);
            }
        })
        .on_draft(|k: &mut Kit, _, v| k.app_reply_draft = v)
        .on_submit(|k: &mut Kit, _| {
            let body = k.app_reply_draft.trim().to_string();
            if !body.is_empty() {
                k.app_comments
                    .push(CommentEntry::new("You", "now", body, Tone::Accent));
                k.app_reply_draft.clear();
                k.app_note = format!("{} comments in thread", k.app_comments.len());
            }
        })
        .build(cx),
    );

    let pricing_panel = panel(
        "PricingTable (SaaS Plan Comparison)",
        "Monthly / Annual billing switch with savings pill, popular badge, feature checklists, and plan selection.",
        PricingTable::new(
            "app-pricing",
            PricingTableLabels {
                name: "Pricing plans".into(),
                cycle: "Billing cycle".into(),
                monthly: "Monthly".into(),
                annual: "Annual".into(),
                savings: "Save 20%".into(),
                current: "Current plan".into(),
                select: "Select".into(),
                choose: Rc::new(|tier| format!("Choose {tier}")),
                price: Rc::new(|n| format!("${n}")),
                per_month: "/mo".into(),
            },
            [
                PricingTier::new(
                    "starter",
                    "Starter",
                    0,
                    0,
                    ["1 workspace", "Metal 120 Hz", "MIT license"],
                ),
                PricingTier::new(
                    "pro",
                    "Pro",
                    29,
                    23,
                    [
                        "Unlimited workspaces",
                        "Custom design tokens",
                        "Priority support",
                    ],
                )
                .badge("Popular"),
                PricingTier::new(
                    "scale",
                    "Enterprise",
                    99,
                    79,
                    ["SSO & audit logs", "Dedicated SLA", "Custom Metal shaders"],
                ),
            ],
            s.app_billing,
            &s.app_plan,
        )
        .on_cycle(|k: &mut Kit, _, cyc| {
            k.app_billing = cyc;
            k.app_note = format!("Billing: {cyc:?}");
        })
        .on_select(|k: &mut Kit, _, id| {
            k.app_plan = id.clone();
            k.app_note = format!("Selected plan: {id}");
        })
        .build(cx),
    );

    let rail_and_fab_panel = panel(
        "NavigationRail & SpeedDial",
        "Compact vertical icon rail paired with an expandable rotating Floating Action Button.",
        row()
            .w_full()
            .align(Align::End)
            .gap(16.0)
            .child(
                NavigationRail::new(
                    "app-rail",
                    "Navigation rail",
                    [
                        RailItem::new("inbox", "Inbox", Builtin::Inbox).badge(3),
                        RailItem::new("code", "Code", Builtin::CodeXml),
                        RailItem::new("ship", "Ship", Builtin::Rocket),
                        RailItem::new("cfg", "Prefs", Builtin::Settings),
                    ],
                    &s.app_rail_active,
                )
                .on_select(|k: &mut Kit, _, id| {
                    k.app_rail_active = id.clone();
                    k.app_note = format!("Rail destination: {id}");
                })
                .build(cx),
            )
            .child(
                col()
                    .grow(1.0)
                    .gap(12.0)
                    .child(
                        AnchorToc::new(
                            "app-toc",
                            [
                                TocHeading::new("intro", "Overview", 0),
                                TocHeading::new("tokens", "Design tokens", 0),
                                TocHeading::new("surfaces", "Surface hierarchy", 1),
                                TocHeading::new("motion", "Spring physics", 1),
                                TocHeading::new("a11y", "Accessibility", 0),
                            ],
                            &s.app_toc_active,
                        )
                        .on_select(|k: &mut Kit, _, id| {
                            k.app_toc_active = id.clone();
                            k.app_note = format!("Jumped to #{id}");
                        })
                        .build(cx),
                    )
                    .child(
                        CountdownFx::new("app-cd", "v0.2 launch", 185_429.0)
                            .font_size(t.text.lg.size)
                            .labels(CountdownLabels {
                                days: "Days".into(),
                                hours: "Hrs".into(),
                                minutes: "Min".into(),
                                seconds: "Sec".into(),
                            })
                            .build(cx),
                    ),
            )
            .child(
                SpeedDial::new(
                    "app-fab",
                    s.app_fab_open,
                    [
                        SpeedDialAction::new("doc", "New doc", Builtin::File),
                        SpeedDialAction::new("task", "New issue", Builtin::Bug),
                        SpeedDialAction::new("deploy", "Deploy", Builtin::Rocket),
                    ],
                )
                .on_toggle(|k: &mut Kit, _| k.app_fab_open = !k.app_fab_open)
                .on_action(|k: &mut Kit, _, id| {
                    k.app_fab_open = false;
                    k.app_note = format!("Quick action: {id}");
                })
                .build(cx),
            ),
    );

    col()
        .w_full()
        .h(0.0)
        .grow(1.0)
        .scroll_y()
        .gap(t.spacing.s4)
        .child(
            row()
                .w_full()
                .align(Align::Start)
                .gap(t.spacing.s4)
                .child(col().w(0.0).grow(1.0).child(notif_panel))
                .child(col().w(0.0).grow(1.0).child(comment_panel)),
        )
        .child(pricing_panel)
        .child(rail_and_fab_panel)
        .child(readout(
            t,
            "app-note",
            if s.app_note.is_empty() {
                "Interact with notifications, threads, plans, rail, or FAB".into()
            } else {
                s.app_note.clone()
            },
        ))
        .child(weft::el().h(16.0).shrink(0.0))
}
