//! Oversight Supply & 60fps.design gallery page: PetalChart, RotationRuler, ApiHealthMonitor,
//! TokenUsageChart, NotificationStack, and interactive SectionPreview.

use weft::{Cx, El, Role, col, row, text};
use weft_kit::{
    ApiHealthMonitor, HealthCheck, HealthState, NotificationStack, PetalChart, PetalSlice,
    RotationRuler, SectionPreview, StackAlert, TokenDay, TokenModel, TokenUsageChart, Tone,
};

use super::readout;
use crate::Kit;

/// Builds the Oversight & 60fps gallery page using single-layer Hallmark section framing
/// (section heading directly above each component surface, zero card-inside-card nesting).
pub fn oversight(s: &Kit, cx: &Cx) -> El<Kit> {
    let t = cx.theme();
    let c = &t.colors;

    let section = |title: &str, blurb: &str, body: El<Kit>| {
        col()
            .w_full()
            .gap(8.0)
            .child(
                col()
                    .gap(2.0)
                    .child(
                        text(title)
                            .role(Role::Heading)
                            .font_size(t.text.md.size)
                            .weight(t.text.weight.semibold)
                            .color(c.text_strong),
                    )
                    .child(text(blurb).font_size(t.text.xs.size).color(c.text_muted)),
            )
            .child(body)
    };

    let petal_section = section(
        "PetalChart",
        "Rounded GPU vector petals on concentric ruler-ringed tracks with click focus.",
        PetalChart::new(
            "ov-petal",
            "Runtime budgets",
            [
                PetalSlice::new("Layout", 92.0, "0.34 ms", Tone::Accent),
                PetalSlice::new("Text", 78.0, "0.52 ms", Tone::Success),
                PetalSlice::new("Shaders", 86.0, "0.61 ms", Tone::Warning),
                PetalSlice::new("Input", 96.0, "0.14 ms", Tone::Accent),
                PetalSlice::new("Audio", 68.0, "0.88 ms", Tone::Neutral),
                PetalSlice::new("Idle", 100.0, "0.00 ms", Tone::Success),
            ],
        )
        .focused(s.ov_petal)
        .on_focus(|k: &mut Kit, _, idx| {
            k.ov_petal = idx;
            k.ov_note = match idx {
                Some(i) => format!("Focused petal #{i}"),
                None => "Cleared petal focus".into(),
            };
        })
        .build(cx),
    );

    let ruler_section = section(
        "RotationRuler",
        "Straightening ruler with 0° center detent and live horizon preview.",
        RotationRuler::new("ov-ruler", "Horizon angle", s.ov_rotation)
            .on_change(|k: &mut Kit, _, deg| {
                k.ov_rotation = deg;
                k.ov_note = format!("Rotation angle: {deg:.1}°");
            })
            .build(cx),
    );

    let health_section = section(
        "ApiHealthMonitor",
        "30-check endpoint latency strip with live uptime, p95 telemetry, ping, and outage toggle.",
        ApiHealthMonitor::new("ov-health", "api.weft.dev/v2/render", s.ov_checks.clone())
            .selected(s.ov_check_idx)
            .incident_active(s.ov_incident)
            .on_select(|k: &mut Kit, _, idx| {
                k.ov_check_idx = Some(idx);
                if let Some(ch) = k.ov_checks.get(idx) {
                    k.ov_note = format!("Inspected check #{} ({} ms)", idx + 1, ch.latency_ms);
                }
            })
            .on_ping(|k: &mut Kit, _| {
                let next_ms = if k.ov_incident { 248 } else { 19 };
                let next_code = if k.ov_incident { 503 } else { 200 };
                let next_state = if k.ov_incident {
                    HealthState::Outage
                } else {
                    HealthState::Healthy
                };
                if k.ov_checks.len() >= 30 {
                    k.ov_checks.remove(0);
                }
                k.ov_checks
                    .push(HealthCheck::new("Just now", next_ms, next_code, next_state));
                k.ov_check_idx = Some(k.ov_checks.len() - 1);
                k.ov_note = format!("Pinged endpoint: {next_ms} ms (HTTP {next_code})");
            })
            .on_toggle_incident(|k: &mut Kit, _| {
                k.ov_incident = !k.ov_incident;
                k.ov_note = if k.ov_incident {
                    "Incident simulation active".into()
                } else {
                    "Incident resolved".into()
                };
            })
            .build(cx),
    );

    let token_section = section(
        "TokenUsageChart",
        "Daily stacked LLM token consumption with interactive model series filters and spend readout.",
        TokenUsageChart::new(
            "ov-tokens",
            [
                TokenModel::new("Pro", Tone::Accent, 3.50),
                TokenModel::new("Flash", Tone::Success, 0.45),
                TokenModel::new("Local", Tone::Warning, 0.00),
            ],
            [
                TokenDay::new("Mon", vec![180.0, 410.0, 220.0]),
                TokenDay::new("Tue", vec![240.0, 520.0, 190.0]),
                TokenDay::new("Wed", vec![210.0, 480.0, 260.0]),
                TokenDay::new("Thu", vec![310.0, 560.0, 210.0]),
                TokenDay::new("Fri", vec![285.0, 610.0, 240.0]),
                TokenDay::new("Sat", vec![140.0, 320.0, 180.0]),
                TokenDay::new("Sun", vec![195.0, 390.0, 205.0]),
            ],
        )
        .enabled(s.ov_model_mask.clone())
        .selected_day(s.ov_token_day)
        .on_toggle_model(|k: &mut Kit, _, idx| {
            if let Some(flag) = k.ov_model_mask.get_mut(idx) {
                *flag = !*flag;
                let active = k.ov_model_mask.iter().filter(|&&b| b).count();
                k.ov_note = format!("Active model series: {active}");
            }
        })
        .on_select_day(|k: &mut Kit, _, idx| {
            k.ov_token_day = idx;
            k.ov_note = format!("Selected token day index {idx}");
        })
        .build(cx),
    );

    let stack_section = section(
        "NotificationStack",
        "Depth-layered alert deck that fans out smoothly on expand with dismiss and push actions.",
        NotificationStack::new("ov-stack", s.ov_alerts.clone(), s.ov_stack_open)
            .on_toggle(|k: &mut Kit, _| {
                k.ov_stack_open = !k.ov_stack_open;
                k.ov_note = if k.ov_stack_open {
                    "Notification stack expanded".into()
                } else {
                    "Notification stack collapsed".into()
                };
            })
            .on_dismiss(|k: &mut Kit, _, id| {
                k.ov_alerts.retain(|a| a.id != id);
                k.ov_note = format!("Dismissed alert {id}");
            })
            .on_push(|k: &mut Kit, _| {
                let n = k.ov_alerts.len() + 1;
                k.ov_alerts.insert(
                    0,
                    StackAlert::new(
                        format!("al-live-{n}"),
                        "Metal shader cache warm",
                        "Compiled 12 pipeline states in 1.4 ms.",
                        "Just now",
                        Tone::Success,
                    ),
                );
                k.ov_note = format!("Queued alert #{n}");
            })
            .build(cx),
    );

    let preview_section = section(
        "SectionPreview",
        "Live interactive website sections with Desktop, Tablet, and Mobile viewport presets.",
        SectionPreview::new("ov-preview", s.ov_section, s.ov_viewport)
            .chapter(s.ov_chapter)
            .on_section(|k: &mut Kit, _, kind| {
                k.ov_section = kind;
                k.ov_note = format!("Section: {}", kind.label());
            })
            .on_viewport(|k: &mut Kit, _, vp| {
                k.ov_viewport = vp;
                k.ov_note = format!("Viewport: {}", vp.label());
            })
            .on_chapter(|k: &mut Kit, _, ch| {
                k.ov_chapter = ch;
                k.ov_note = format!("Chapter {}", ch + 1);
            })
            .on_action(|k: &mut Kit, _, msg| {
                k.ov_note = msg;
            })
            .build(cx),
    );

    col()
        .w_full()
        .gap(t.spacing.s5)
        .child(
            row()
                .w_full()
                .gap(t.spacing.s4)
                .child(petal_section.grow(1.0).w(0.0))
                .child(ruler_section.grow(1.0).w(0.0)),
        )
        .child(health_section)
        .child(
            row()
                .w_full()
                .gap(t.spacing.s4)
                .child(token_section.grow(1.0).w(0.0))
                .child(stack_section.grow(1.0).w(0.0)),
        )
        .child(preview_section)
        .child(readout(
            t,
            "ov-note",
            if s.ov_note.is_empty() {
                "Interact with petals, ruler, latency bars, model pills, stack, or viewport presets."
                    .into()
            } else {
                s.ov_note.clone()
            },
        ))
}
