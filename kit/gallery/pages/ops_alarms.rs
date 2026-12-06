//! Once: Ops & Alarms gallery page (Tier 3): ISA-18.2 `AlarmMark`, `Annunciator`, `AlarmList`,
//! and two-click inline `ConfirmButton`.

use weft::{Align, Builtin, Cx, El, Family, Justify, Role, col, el, row, text};
use weft_kit::{
    Alarm, AlarmList, AlarmMark, AlarmPriority, AlarmState, Annunciator, Button, ButtonSize,
    ButtonVariant, ConfirmButton, Tone, acknowledge_alarm, needs_acknowledge,
};

use super::readout;
use crate::Kit;

/// Sample ISA-18.2 telemetry points shared between [`Annunciator`] and [`AlarmList`].
pub fn sample_ops_alarms() -> Vec<Alarm> {
    vec![
        Alarm::new(
            "gpu-01",
            "GPU-01",
            "Metal command queue stall",
            AlarmPriority::Emergency,
            AlarmState::ActiveUnack,
        )
        .area("Renderer")
        .value("18.4 ms")
        .timestamp("21:42:08"),
        Alarm::new(
            "therm-04",
            "THERM-04",
            "Die temp threshold exceeded",
            AlarmPriority::High,
            AlarmState::ActiveUnack,
        )
        .area("Thermal")
        .value("91.2 °C")
        .timestamp("21:41:53"),
        Alarm::new(
            "mem-02",
            "MEM-02",
            "Atlas slab pressure returned",
            AlarmPriority::Medium,
            AlarmState::ClearedUnseen,
        )
        .area("Memory")
        .value("64.2 %")
        .timestamp("21:40:19"),
        Alarm::new(
            "sync-07",
            "SYNC-07",
            "VBlank phase drift",
            AlarmPriority::High,
            AlarmState::ActiveAck,
        )
        .area("Display")
        .value("0.42 ms")
        .timestamp("21:39:04"),
        Alarm::new(
            "io-03",
            "IO-03",
            "Shader cache miss burst",
            AlarmPriority::Low,
            AlarmState::ClearedUnseen,
        )
        .area("Storage")
        .value("14 / s")
        .timestamp("21:37:41"),
        Alarm::new(
            "net-11",
            "NET-11",
            "Telemetry uplink nominal",
            AlarmPriority::Low,
            AlarmState::Normal,
        )
        .area("Network")
        .value("12 ms")
        .timestamp("21:35:00"),
        Alarm::new(
            "pwr-02",
            "PWR-02",
            "Rail voltage nominal",
            AlarmPriority::Medium,
            AlarmState::Normal,
        )
        .area("Power")
        .value("12.01 V")
        .timestamp("21:30:12"),
        Alarm::new(
            "fan-01",
            "FAN-01",
            "Intake RPM steady",
            AlarmPriority::Low,
            AlarmState::Normal,
        )
        .area("Thermal")
        .value("1840 rpm")
        .timestamp("21:28:45"),
    ]
}

/// Builds the Once: Ops & Alarms gallery page showcasing Tier 3 ISA-18.2 alarm telemetry and
/// two-click inline destructive confirmation.
pub fn ops_alarms(s: &Kit, cx: &Cx) -> El<Kit> {
    let t = cx.theme();
    let c = &t.colors;

    let section = |title: &str, blurb: &str, extra: Option<El<Kit>>, body: El<Kit>| {
        let mut head = row().w_full().align(Align::Center).gap(8.0).child(
            col()
                .grow(1.0)
                .gap(2.0)
                .child(
                    text(title)
                        .role(Role::Heading)
                        .font_size(t.text.md.size)
                        .weight(t.text.weight.semibold)
                        .color(c.text_strong),
                )
                .child(text(blurb).font_size(t.text.xs.size).color(c.text_muted)),
        );
        if let Some(right) = extra {
            head = head.child(right);
        }
        col().w_full().gap(8.0).child(head).child(body)
    };

    // 1. AlarmMark WCAG 1.4.1 Color-Independent Legend Matrix (4 priorities × 4 states)
    let mut legend_header = row()
        .w_full()
        .align(Align::Center)
        .gap(8.0)
        .pad_xy(12.0, 6.0)
        .fill(c.sunken)
        .child(
            row().w(188.0).shrink(0.0).child(
                text("Priority & Shape")
                    .font_size(11.0)
                    .weight(t.text.weight.semibold)
                    .color(c.text_muted),
            ),
        );
    for st in AlarmState::ALL {
        legend_header = legend_header.child(
            row().w(0.0).grow(1.0).justify(Justify::Center).child(
                text(st.badge_label())
                    .font_size(11.0)
                    .family(Family::Mono)
                    .weight(t.text.weight.semibold)
                    .color(c.text_muted),
            ),
        );
    }

    let mut legend_rows = col().w_full();
    let shape_names = [
        (AlarmPriority::Emergency, "Star-octagon"),
        (AlarmPriority::High, "Triangle"),
        (AlarmPriority::Medium, "Diamond"),
        (AlarmPriority::Low, "Square"),
    ];
    for (idx, (priority, shape_name)) in shape_names.into_iter().enumerate() {
        let mut r = row()
            .w_full()
            .align(Align::Center)
            .gap(8.0)
            .pad_xy(12.0, 7.0)
            .child(
                row()
                    .w(188.0)
                    .shrink(0.0)
                    .align(Align::Center)
                    .gap(6.0)
                    .child(
                        text(priority.label())
                            .font_size(11.5)
                            .weight(t.text.weight.semibold)
                            .color(c.text_strong)
                            .wrap(false),
                    )
                    .child(
                        text(format!("· {shape_name}"))
                            .font_size(11.0)
                            .color(c.text_muted)
                            .wrap(false),
                    ),
            );
        for st in AlarmState::ALL {
            r = r.child(
                row()
                    .w(0.0)
                    .grow(1.0)
                    .justify(Justify::Center)
                    .align(Align::Center)
                    .child(AlarmMark::new(priority, st).size(18.0).build(cx)),
            );
        }
        legend_rows = legend_rows.child(r);
        if idx + 1 < shape_names.len() {
            legend_rows = legend_rows.child(el().w_full().h(1.0).fill(c.line).a11y_hidden(true));
        }
    }

    let mark_card = col()
        .w_full()
        .fill(c.raised)
        .border(1.0, c.line)
        .radius(t.radii.large)
        .clip()
        .child(legend_header)
        .child(el().w_full().h(1.0).fill(c.line).a11y_hidden(true))
        .child(legend_rows);

    let mark_sec = section(
        "AlarmMark",
        "Color-independent GPU vector geometry (shape = priority, core/halo/hollow = ISA-18.2 state, WCAG 1.4.1).",
        None,
        mark_card,
    );

    // 2. Annunciator (fixed-order 4-column board)
    let reset_btn = Button::new("oo-reset-alarms", "Reset alarms")
        .icon(Builtin::RotateCcw)
        .variant(ButtonVariant::Outline)
        .size(ButtonSize::Small)
        .on_press(|k: &mut Kit, _| {
            k.oo_alarms = sample_ops_alarms();
            k.oo_filter = weft_kit::AlarmFilter::All;
            k.oo_note = "Reset ops alarms".into();
        })
        .build(cx);

    let annunciator_sec = section(
        "Annunciator",
        "ISA-18.2 fixed-order tiled panel; press any waiting tile (UNACK or RTN) to acknowledge.",
        Some(reset_btn),
        Annunciator::new(
            "oo-annunciator",
            "Node Telemetry Board",
            s.oo_alarms.clone(),
        )
        .columns(4)
        .on_acknowledge(|k: &mut Kit, _, id| {
            if let Some(a) = k.oo_alarms.iter_mut().find(|a| a.id == id) {
                a.state = acknowledge_alarm(a.state);
                k.oo_note = format!("Acknowledged {}", a.tag);
            }
        })
        .build(cx),
    );

    // 3. AlarmList (operator alarm console table)
    let list_sec = section(
        "AlarmList",
        "Urgency-sorted operator console with waiting/priority filter pills, per-row Ack, and bulk Acknowledge all.",
        None,
        AlarmList::new("oo-list", "Operator Alarm Console", s.oo_alarms.clone())
            .filter(s.oo_filter)
            .on_filter(|k: &mut Kit, _, f| {
                k.oo_filter = f;
                k.oo_note = format!("Alarm filter: {}", f.label());
            })
            .on_acknowledge(|k: &mut Kit, _, id| {
                if let Some(a) = k.oo_alarms.iter_mut().find(|a| a.id == id) {
                    a.state = acknowledge_alarm(a.state);
                    k.oo_note = format!("Acknowledged {}", a.tag);
                }
            })
            .on_acknowledge_all(|k: &mut Kit, _| {
                let mut count = 0usize;
                for a in &mut k.oo_alarms {
                    if needs_acknowledge(a.state) {
                        a.state = acknowledge_alarm(a.state);
                        count += 1;
                    }
                }
                k.oo_note = format!("Acknowledged {count} alarms");
            })
            .build(cx),
    );

    // 4. ConfirmButton (two-click inline destructive confirmation)
    let confirm_card = col()
        .w_full()
        .pad(14.0)
        .gap(12.0)
        .fill(c.raised)
        .border(1.0, c.line)
        .radius(t.radii.large)
        .child(
            row()
                .w_full()
                .align(Align::Center)
                .justify(Justify::SpaceBetween)
                .gap(12.0)
                .child(
                    col()
                        .grow(1.0)
                        .gap(2.0)
                        .child(
                            text("Destroy production cluster")
                                .font_size(t.text.sm.size)
                                .weight(t.text.weight.medium)
                                .color(c.text_strong),
                        )
                        .child(
                            text("Permanently tears down prod-us-west compute pool (Escape or Cancel disarms).")
                                .font_size(11.5)
                                .color(c.text_muted),
                        ),
                )
                .child(
                    ConfirmButton::new(
                        "oo-confirm-cluster",
                        "Delete cluster",
                        "Confirm delete?",
                        s.oo_arm_cluster,
                    )
                    .icon(Builtin::Trash)
                    .tone(Tone::Danger)
                    .size(ButtonSize::Small)
                    .on_arm(|k: &mut Kit, _| {
                        k.oo_arm_cluster = true;
                        k.oo_note = "Armed delete cluster".into();
                    })
                    .on_cancel(|k: &mut Kit, _| {
                        k.oo_arm_cluster = false;
                        k.oo_note = "Cancelled delete cluster".into();
                    })
                    .on_confirm(|k: &mut Kit, _| {
                        k.oo_arm_cluster = false;
                        k.oo_note = "Deleted cluster prod-us-west".into();
                    })
                    .build(cx),
                ),
        )
        .child(el().w_full().h(1.0).fill(c.line))
        .child(
            row()
                .w_full()
                .align(Align::Center)
                .justify(Justify::SpaceBetween)
                .gap(12.0)
                .child(
                    col()
                        .grow(1.0)
                        .gap(2.0)
                        .child(
                            text("Flush Metal shader pipeline cache")
                                .font_size(t.text.sm.size)
                                .weight(t.text.weight.medium)
                                .color(c.text_strong),
                        )
                        .child(
                            text("Forces cold pipeline recompilation across active worker nodes.")
                                .font_size(11.5)
                                .color(c.text_muted),
                        ),
                )
                .child(
                    ConfirmButton::new(
                        "oo-confirm-cache",
                        "Flush cache",
                        "Confirm flush?",
                        s.oo_arm_cache,
                    )
                    .icon(Builtin::RotateCcw)
                    .tone(Tone::Warning)
                    .size(ButtonSize::Small)
                    .on_arm(|k: &mut Kit, _| {
                        k.oo_arm_cache = true;
                        k.oo_note = "Armed flush cache".into();
                    })
                    .on_cancel(|k: &mut Kit, _| {
                        k.oo_arm_cache = false;
                        k.oo_note = "Cancelled flush cache".into();
                    })
                    .on_confirm(|k: &mut Kit, _| {
                        k.oo_arm_cache = false;
                        k.oo_note = "Flushed shader cache".into();
                    })
                    .build(cx),
                ),
        )
        .child(el().w_full().h(1.0).fill(c.line))
        .child(
            row()
                .w_full()
                .align(Align::Center)
                .justify(Justify::SpaceBetween)
                .gap(12.0)
                .child(
                    col()
                        .grow(1.0)
                        .gap(2.0)
                        .child(
                            text("Drain telemetry collector node")
                                .font_size(t.text.sm.size)
                                .weight(t.text.weight.medium)
                                .color(c.text_strong),
                        )
                        .child(
                            text("Pre-armed example illustrating the inline confirm + cancel pair.")
                                .font_size(11.5)
                                .color(c.text_muted),
                        ),
                )
                .child(
                    ConfirmButton::new(
                        "oo-confirm-drain",
                        "Drain node",
                        "Confirm drain?",
                        s.oo_arm_drain,
                    )
                    .icon(Builtin::Zap)
                    .tone(Tone::Danger)
                    .size(ButtonSize::Small)
                    .on_arm(|k: &mut Kit, _| {
                        k.oo_arm_drain = true;
                        k.oo_note = "Armed drain node".into();
                    })
                    .on_cancel(|k: &mut Kit, _| {
                        k.oo_arm_drain = false;
                        k.oo_note = "Cancelled drain node".into();
                    })
                    .on_confirm(|k: &mut Kit, _| {
                        k.oo_arm_drain = false;
                        k.oo_note = "Drained telemetry node".into();
                    })
                    .build(cx),
                ),
        );

    let confirm_sec = section(
        "ConfirmButton",
        "Compact two-click inline destructive confirmation: single press arms, second press confirms, Cancel or Escape disarms (0 Hz idle).",
        None,
        confirm_card,
    );

    col()
        .w_full()
        .h(0.0)
        .grow(1.0)
        .scroll_y()
        .gap(t.spacing.s5)
        .child(mark_sec)
        .child(annunciator_sec)
        .child(list_sec)
        .child(confirm_sec)
        .child(el().h(2.0))
        .child(readout(
            t,
            "oo-note",
            if s.oo_note.is_empty() {
                "Press any waiting annunciator tile, filter or acknowledge alarms in the console, or arm ConfirmButton."
                    .into()
            } else {
                s.oo_note.clone()
            },
        ))
}
