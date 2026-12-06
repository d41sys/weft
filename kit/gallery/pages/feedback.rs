//! Feedback: progress, spinner, badge, avatar, banner, empty state, and the toast stack.

use weft::{Builtin, Cx, El, col, row, text, wrap_row};
use weft_kit::{
    Avatar, Badge, Banner, EmptyState, ProgressBar, Spinner, Toast, ToastPlace, ToastStack, Tone,
};

use super::{button, readout, specimen};
use crate::Kit;

pub fn feedback(s: &Kit, cx: &Cx) -> El<Kit> {
    let t = cx.theme();
    let gap = t.spacing.s4;

    let progress = col()
        .gap(t.spacing.s3)
        .child(
            ProgressBar::new("upload", "Upload")
                .value(Some(s.progress))
                .value_text(format!("{:.0}%", s.progress * 100.0))
                .build(cx),
        )
        .child(ProgressBar::new("loading", "Loading").value(None).build(cx))
        .child(
            ProgressBar::new("failed", "Sync")
                .value(Some(0.3))
                .tone(Tone::Danger)
                .build(cx),
        )
        .child(
            row()
                .gap(t.spacing.s2)
                .child(button(cx, "progress-more", "More", |s| {
                    s.progress = if s.progress >= 0.95 {
                        0.0
                    } else {
                        (s.progress + 0.1).min(1.0)
                    };
                })),
        );

    let spinners = row()
        .gap(t.spacing.s4)
        .align(weft::Align::Center)
        .child(Spinner::new("spin-small", "Loading").size(16.0).build(cx))
        .child(Spinner::new("spin", "Working").size(24.0).build(cx))
        .child(
            Spinner::new("spin-large", "Syncing")
                .size(36.0)
                .tone(Tone::Success)
                .build(cx),
        );

    let badges = col()
        .gap(t.spacing.s3)
        .child(
            wrap_row()
                .gap(t.spacing.s2)
                .line_gap(t.spacing.s2)
                .child(Badge::new("New").build(cx))
                .child(Badge::new("Beta").tone(Tone::Accent).build(cx))
                .child(Badge::new("Live").tone(Tone::Success).build(cx))
                .child(Badge::new("Slow").tone(Tone::Warning).build(cx))
                .child(Badge::new("99+").tone(Tone::Danger).build(cx)),
        )
        .child(
            row()
                .gap(t.spacing.s2)
                .align(weft::Align::Center)
                .child(Badge::dot("Online").tone(Tone::Success).build(cx))
                .child(
                    text("Dot with a name for tools")
                        .font_size(t.text.sm.size)
                        .color(t.colors.text_muted),
                ),
        );

    let avatars = row()
        .gap(t.spacing.s3)
        .align(weft::Align::Center)
        .child(
            Avatar::new("Ada Lovelace", "AL")
                .key("avatar-ada")
                .build(cx),
        )
        .child(
            Avatar::new("Grace Hopper", "GH")
                .status(Tone::Success, "Online")
                .key("avatar-grace")
                .build(cx),
        )
        .child(
            Avatar::new("Linus", "L")
                .size(40.0)
                .key("avatar-linus")
                .build(cx),
        )
        .child(
            Avatar::new("Margaret Hamilton", "MH")
                .size(24.0)
                .key("avatar-margaret")
                .build(cx),
        );

    let toasts = col()
        .gap(t.spacing.s2)
        .child(
            wrap_row()
                .gap(t.spacing.s2)
                .line_gap(t.spacing.s2)
                .child(button(cx, "toast-saved", "Saved", |s| s.notify_saved()))
                .child(button(cx, "toast-info", "Info", |s| {
                    s.toasts.push(
                        Toast::new(Tone::Accent, "A background sync finished.")
                            .title("Sync complete"),
                    );
                }))
                .child(button(cx, "toast-warn", "Warning", |s| {
                    s.toasts.push(
                        Toast::new(Tone::Warning, "Disk usage reached 90%.").title("Storage low"),
                    );
                }))
                .child(button(cx, "toast-error", "Error", |s| {
                    s.toasts.push(
                        Toast::new(Tone::Danger, "The upload failed.")
                            .title("Could not upload")
                            .sticky(),
                    );
                }))
                .child(button(cx, "toast-many", "Five", |s| {
                    for i in 1..=5 {
                        s.toasts
                            .push(Toast::new(Tone::Neutral, format!("Message {i}")));
                    }
                }))
                .child(button(cx, "toast-clear", "Clear", |s| s.toasts.clear())),
        )
        .child(readout(
            t,
            "toast-readout",
            format!(
                "{} waiting, {} shown, {} undone",
                s.toasts.len() - s.toasts.shown(),
                s.toasts.shown(),
                s.undone
            ),
        ));

    let empty = EmptyState::new("empty", "No results")
        .icon(Builtin::Search)
        .message("Nothing matches this search. Try a shorter word, or clear the filter.")
        .action("Clear filter", |s: &mut Kit, _| {
            s.last = "Filter cleared".into()
        })
        .build(cx);

    let mut banners = col().gap(t.spacing.s2);
    if s.banner {
        banners = banners.child(
            Banner::new(
                "banner-info",
                Tone::Accent,
                "A new version is ready to install.",
            )
            .title("Update available")
            .action("Restart", |s: &mut Kit, _| s.last = "Restarting".into())
            .dismiss("Dismiss", |s: &mut Kit, _| s.banner = false)
            .build(cx),
        );
    }
    banners = banners
        .child(
            Banner::new(
                "banner-warning",
                Tone::Warning,
                "Your storage is almost full.",
            )
            .build(cx),
        )
        .child(
            Banner::new(
                "banner-danger",
                Tone::Danger,
                "The connection was lost. Changes are kept here.",
            )
            .title("Offline")
            .build(cx),
        )
        .child(Banner::new("banner-success", Tone::Success, "Everything is up to date.").build(cx));

    col()
        .w_full()
        .h(0.0)
        .grow(1.0)
        .scroll_y()
        .gap(gap)
        .child(banners)
        .child(
            wrap_row()
                .gap(gap)
                .line_gap(gap)
                .child(specimen(t, "Progress bar", progress))
                .child(specimen(t, "Spinner", spinners))
                .child(specimen(t, "Badge", badges))
                .child(specimen(t, "Avatar", avatars))
                .child(specimen(t, "Toast", toasts))
                .child(specimen(t, "Empty state", empty)),
        )
        .child(readout(t, "banner-readout", format!("Last: {}", s.last)))
        .child(weft::el().h(16.0).shrink(0.0))
}

/// The toasts, in a corner of the window.
pub fn toasts(s: &Kit, cx: &Cx) -> El<Kit> {
    ToastStack::new(
        "toasts",
        "Notifications",
        "Close",
        &s.toasts,
        |s: &mut Kit| &mut s.toasts,
    )
    .place(ToastPlace::BottomRight)
    .on_action(|s: &mut Kit, _, _| s.undone += 1)
    .build(cx)
}
