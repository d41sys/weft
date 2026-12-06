//! Patterns & Ops showcase (inspired by Vercel Geist, Chakra UI v3, Ant Design 5, HeroUI &
//! Mantine): [`Gauge`], [`Sparkline`], [`StatusDot`], [`Snippet`], [`ActionBar`], [`Popconfirm`],
//! [`DateRangePicker`], [`Transfer`], and [`ResultView`].

use weft::{Align, Builtin, Cx, El, Family, Role, Side, col, row, text, wrap_row};
use weft_kit::{
    ActionBar, ActionBarItem, Button, ButtonSize, ButtonVariant, DateRange, DateRangePicker,
    DateValue, Gauge, Popconfirm, ResultKind, ResultView, Snippet, Sparkline, StatusDot,
    StatusState, Toggle, ToggleSize, ToggleVariant, Tone, Transfer, TransferItem,
};

use super::readout;
use crate::Kit;

pub fn patterns(s: &Kit, cx: &Cx) -> El<Kit> {
    let t = cx.theme();
    let c = &t.colors;

    let panel = |title: &str, sub: &str, body: El<Kit>| -> El<Kit> {
        col()
            .w(0.0)
            .grow(1.0)
            .min_w(320.0)
            .pad(t.spacing.s4)
            .gap(t.spacing.s3)
            .fill(c.raised)
            .border(1.0, c.line)
            .radius(t.radii.large)
            .child(
                col()
                    .gap(2.0)
                    .child(
                        text(title.to_string())
                            .role(Role::Heading)
                            .font_size(t.text.md.size)
                            .weight(t.text.weight.semibold)
                            .color(c.text_strong),
                    )
                    .child(
                        text(sub.to_string())
                            .font_size(t.text.xs.size)
                            .color(c.text_muted),
                    ),
            )
            .child(body)
    };

    // 1. Telemetry: Gauge & Sparkline
    let gauges_row = row()
        .w_full()
        .gap(t.spacing.s3)
        .align(Align::Center)
        .child(
            Gauge::new("pat-g-cpu", "CPU", 42.0)
                .unit("%")
                .size(106.0)
                .build(cx),
        )
        .child(
            Gauge::new("pat-g-mem", "Memory", 71.0)
                .unit("%")
                .size(106.0)
                .build(cx),
        )
        .child(
            Gauge::new("pat-g-vram", "VRAM", 91.0)
                .unit("%")
                .size(106.0)
                .build(cx),
        );
    let spark_row = |idx: usize,
                     label: &str,
                     key: &str,
                     data: [f64; 9],
                     delta: &str,
                     tone: Tone,
                     stepped: bool| {
        row()
            .w_full()
            .h(34.0)
            .pad_xy(t.spacing.s2, 0.0)
            .align(Align::Center)
            .fill(c.sunken)
            .border(1.0, c.line)
            .radius(t.radii.small)
            .child(
                text(label.to_string())
                    .font_size(t.text.xs.size)
                    .weight(t.text.weight.medium)
                    .color(c.text_body)
                    .grow(1.0),
            )
            .child(
                Sparkline::new(key, label, data)
                    .size(116.0, 24.0)
                    .stepped(stepped)
                    .tone(tone)
                    .delta(delta)
                    .active(s.spark_hover[idx])
                    .on_hover(move |k: &mut Kit, _, h| k.spark_hover[idx] = h)
                    .build(cx),
            )
    };
    let telemetry_panel = panel(
        "Gauge & Sparkline",
        "220° GPU arc gauges with scale ticks and interactive ezcross-curve sparklines.",
        col().w_full().gap(t.spacing.s3).child(gauges_row).child(
            col()
                .w_full()
                .gap(6.0)
                .child(spark_row(
                    0,
                    "Metal FPS",
                    "pat-sp-fps",
                    [
                        116.0, 118.0, 119.0, 120.0, 118.5, 120.0, 120.0, 119.5, 120.0,
                    ],
                    "+3.4%",
                    Tone::Success,
                    false,
                ))
                .child(spark_row(
                    1,
                    "Frame p99",
                    "pat-sp-p99",
                    [4.8, 4.4, 3.9, 3.5, 3.1, 2.9, 2.7, 2.5, 2.39],
                    "2.39ms",
                    Tone::Accent,
                    true,
                ))
                .child(spark_row(
                    2,
                    "Drop spikes",
                    "pat-sp-err",
                    [1.0, 1.0, 2.0, 1.0, 3.0, 4.0, 3.0, 5.0, 6.0],
                    "+4",
                    Tone::Danger,
                    false,
                )),
        ),
    );

    // 2. StatusDot & Snippet (Vercel Geist)
    let statuses = wrap_row()
        .w_full()
        .gap(14.0)
        .line_gap(8.0)
        .child(
            StatusDot::state(StatusState::Online)
                .key("pat-st-online")
                .detail("99.98%")
                .pulse(false)
                .build(cx),
        )
        .child(
            StatusDot::state(StatusState::Building)
                .key("pat-st-build")
                .detail("2m 14s")
                .pulse(false)
                .build(cx),
        )
        .child(
            StatusDot::state(StatusState::Degraded)
                .key("pat-st-deg")
                .build(cx),
        )
        .child(
            StatusDot::state(StatusState::Offline)
                .key("pat-st-off")
                .build(cx),
        );
    let snippet_single = Snippet::new("pat-snip-1", "cargo add weft-kit")
        .copied(s.pat_snip_copied)
        .on_copy(|k: &mut Kit, _| {
            k.pat_snip_copied = true;
            k.pat_note = "Copied CLI install command".into();
        })
        .build(cx);
    let snippet_multi = Snippet::multi(
        "pat-snip-2",
        ["cargo test -p weft-kit", "cargo run --bin kit-gallery"],
    )
    .tone(Tone::Accent)
    .on_copy(|k: &mut Kit, _| k.pat_note = "Copied test + gallery commands".into())
    .build(cx);
    let status_panel = panel(
        "StatusDot & Snippet",
        "Semantic live pulse dots and copyable monospace CLI command snippets.",
        col()
            .w_full()
            .gap(t.spacing.s3)
            .child(statuses)
            .child(snippet_single)
            .child(snippet_multi),
    );

    // 3. ActionBar & Popconfirm (Chakra v3 + Ant Design 5)
    let mut item_chips = wrap_row().w_full().gap(6.0);
    for (idx, name) in ["main.rs", "theme.rs", "paint.rs", "layout.rs"]
        .into_iter()
        .enumerate()
    {
        let on = s.pat_selected.contains(&idx);
        item_chips = item_chips.child(
            Toggle::new(format!("pat-sel-{idx}"), name, on)
                .variant(ToggleVariant::Outline)
                .size(ToggleSize::Small)
                .on_change(move |k: &mut Kit, _, next| {
                    if next {
                        if !k.pat_selected.contains(&idx) {
                            k.pat_selected.push(idx);
                        }
                    } else if let Some(pos) = k.pat_selected.iter().position(|&x| x == idx) {
                        k.pat_selected.remove(pos);
                    }
                })
                .build(cx),
        );
    }

    let action_bar = ActionBar::new("pat-actionbar", s.pat_selected.len())
        .action(
            ActionBarItem::new("archive", "Archive")
                .icon(Builtin::Inbox)
                .on_press(|k: &mut Kit, _| {
                    k.pat_note = format!("Archived {} items", k.pat_selected.len());
                }),
        )
        .action(
            ActionBarItem::new("delete", "Delete")
                .icon(Builtin::Trash)
                .danger(true)
                .on_press(|k: &mut Kit, _| {
                    k.pat_note = format!("Deleted {} items", k.pat_selected.len());
                    k.pat_selected.clear();
                }),
        )
        .on_clear(|k: &mut Kit, _| {
            k.pat_selected.clear();
            k.pat_note = "Selection cleared".into();
        })
        .build(cx);

    let mut revoke_row = row()
        .w_full()
        .pad(t.spacing.s3)
        .align(Align::Center)
        .gap(t.spacing.s3)
        .fill(c.sunken)
        .border(1.0, c.line)
        .radius(t.radii.medium)
        .child(
            col()
                .grow(1.0)
                .gap(2.0)
                .child(
                    text("Production API key")
                        .font_size(t.text.sm.size)
                        .weight(t.text.weight.medium)
                        .color(c.text_strong),
                )
                .child(
                    text("weft_live_9a4f••••••8c21")
                        .family(Family::Mono)
                        .font_size(t.text.xs.size)
                        .color(c.text_muted),
                ),
        )
        .child(
            Button::new("pat-pop-trigger", "Revoke")
                .variant(ButtonVariant::Outline)
                .danger(true)
                .icon(Builtin::Trash)
                .size(ButtonSize::Small)
                .on_press(|k: &mut Kit, _| k.pat_popconfirm = !k.pat_popconfirm)
                .build(cx),
        );
    if s.pat_popconfirm {
        revoke_row = revoke_row.child(
            Popconfirm::new(
                "pat-popconfirm",
                "pat-pop-trigger",
                "Revoke production key?",
            )
            .description("Active clients using this key will immediately receive 401.")
            .confirm_label("Revoke")
            .side(Side::Top)
            .on_confirm(|k: &mut Kit, _| {
                k.pat_popconfirm = false;
                k.pat_note = "API key revoked".into();
            })
            .on_cancel(|k: &mut Kit, _| k.pat_popconfirm = false)
            .build(cx),
        );
    }
    let actions_panel = panel(
        "ActionBar & Popconfirm",
        "Contextual bulk-selection command bar and lightweight inline confirmation popover.",
        col()
            .w_full()
            .gap(t.spacing.s3)
            .child(item_chips)
            .child(action_bar)
            .child(revoke_row),
    );

    // 4. DateRangePicker (HeroUI & Mantine)
    let today = DateValue::new(2026, 12, 5);
    let range_panel = panel(
        "DateRangePicker",
        "Two-click Gregorian range selection with continuous span tint and quick presets.",
        DateRangePicker::new("pat-range", s.pat_range)
            .today(today)
            .presets([
                (
                    "7d",
                    DateRange::new(DateValue::new(2026, 12, 5), DateValue::new(2026, 12, 11)),
                ),
                (
                    "Sprint",
                    DateRange::new(DateValue::new(2026, 12, 7), DateValue::new(2026, 12, 18)),
                ),
                (
                    "Holiday",
                    DateRange::new(DateValue::new(2026, 12, 22), DateValue::new(2026, 12, 31)),
                ),
            ])
            .bind(&s.pat_range_model, |k: &mut Kit| &mut k.pat_range_model)
            .on_change(|k: &mut Kit, _, next| {
                k.pat_range = next;
                k.pat_note = format!("Range {} → {}", next.start.to_iso(), next.end.to_iso());
            })
            .build(cx),
    );

    // 5. Transfer (Ant Design 5)
    let transfer_panel = panel(
        "Transfer (Dual-Pane List)",
        "Searchable shuttling list for permissions, columns, and workspace roles.",
        Transfer::new(
            "pat-transfer",
            [
                TransferItem::new("metal", "Metal GPU").detail("macOS"),
                TransferItem::new("vulkan", "Vulkan").detail("Linux"),
                TransferItem::new("a11y", "AccessKit").detail("a11y"),
                TransferItem::new("md", "Markdown").detail("weft-md"),
                TransferItem::new("media", "Video").detail("AVFound"),
                TransferItem::new("ime", "IME / CJK").detail("Input"),
            ],
            s.pat_transfer_target.clone(),
        )
        .titles("Available", "Enabled")
        .height(172.0)
        .bind(&s.pat_transfer, |k: &mut Kit| &mut k.pat_transfer)
        .on_change(|k: &mut Kit, _, next| {
            k.pat_note = format!("Enabled {} modules", next.len());
            k.pat_transfer_target = next;
        })
        .build(cx),
    );

    // 6. ResultView (Ant Design 5)
    let result_panel = panel(
        "ResultView",
        "Structured outcome state with tonal medallion, detail summary, and actions.",
        ResultView::new("pat-result", ResultKind::Success, "Release published")
            .subtitle("weft-kit v0.1.0 passed all 15 visual suites and zero-unsafe checks.")
            .detail(
                row()
                    .w_full()
                    .align(Align::Center)
                    .gap(8.0)
                    .child(
                        text("macOS Metal · 151 crates")
                            .family(Family::Mono)
                            .font_size(t.text.xs.size)
                            .color(c.text_body)
                            .grow(1.0),
                    )
                    .child(
                        text("2.39 ms p99")
                            .family(Family::Mono)
                            .font_size(t.text.xs.size)
                            .weight(t.text.weight.semibold)
                            .color(c.success)
                            .wrap(false),
                    ),
            )
            .action(
                Button::new("pat-res-logs", "View logs")
                    .variant(ButtonVariant::Outline)
                    .size(ButtonSize::Small)
                    .on_press(|k: &mut Kit, _| k.pat_note = "Opened release logs".into())
                    .build(cx),
            )
            .action(
                Button::new("pat-res-done", "Done")
                    .variant(ButtonVariant::Primary)
                    .size(ButtonSize::Small)
                    .on_press(|k: &mut Kit, _| k.pat_note = "Acknowledged release".into())
                    .build(cx),
            )
            .build(cx),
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
                .align(Align::Stretch)
                .gap(t.spacing.s4)
                .child(telemetry_panel)
                .child(status_panel),
        )
        .child(
            row()
                .w_full()
                .align(Align::Stretch)
                .gap(t.spacing.s4)
                .child(actions_panel)
                .child(range_panel),
        )
        .child(
            row()
                .w_full()
                .align(Align::Stretch)
                .gap(t.spacing.s4)
                .child(transfer_panel.grow(1.22))
                .child(result_panel.grow(0.88)),
        )
        .child(readout(
            t,
            "pat-note",
            if s.pat_note.is_empty() {
                "Click a snippet, chip, or confirmation trigger".into()
            } else {
                s.pat_note.clone()
            },
        ))
}
