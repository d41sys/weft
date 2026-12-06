//! Charts, code editor, sortable list, and zoom/pan canvas.

use weft::{Align, Builtin, Cx, El, col, icon, move_item, row, text, wrap_row};
use weft_kit::{
    Badge, BarChart, BarPoint, CodeEditor, IndentStyle, LineChart, LineSeries, Note,
    NoteStepStatus, SortableItem, SortableList, ZoomPan,
};

use crate::Kit;
use crate::pages::specimen;

const SAMPLE_RUST: &str = r#"use weft::prelude::*;

fn card(cx: &Cx, label: &str) -> El<()> {
    let t = cx.theme();
    let c = &t.colors;
    col().pad(t.spacing.s4)
        .fill(c.raised)
        .border(1.0, c.line)
        .radius(t.radii.medium)
        .child(text(label).color(c.text_strong))
}"#;

pub fn studio(s: &Kit, cx: &Cx) -> El<Kit> {
    let t = cx.theme();
    let c = &t.colors;

    let bar_card = specimen(
        t,
        "Bar chart (p99 GPU scroll ms)",
        BarChart::new(
            "ds-bars",
            "GPU scroll p99 latency",
            [
                BarPoint::new("Metal", 2.39),
                BarPoint::new("wgpu", 4.49).color(c.success),
                BarPoint::new("Budget", 8.33).color(c.text_muted),
            ],
        )
        .unit("ms")
        .height(160.0)
        .active(s.bar_hover)
        .on_hover(|k: &mut Kit, _, idx| k.bar_hover = idx)
        .build(cx),
    )
    .w(360.0);

    let line_card = specimen(
        t,
        "Line chart (throughput)",
        LineChart::new(
            "ds-lines",
            "Frame throughput",
            [
                LineSeries::new("Metal FPS", [118.0, 120.0, 120.0, 119.8, 120.0, 120.0]).area(true),
                LineSeries::new("CPU headroom", [92.0, 94.0, 96.0, 95.5, 97.0, 98.0]),
            ],
        )
        .x_labels(["0s", "1s", "2s", "3s", "4s", "5s"])
        .size(356.0, 150.0)
        .active(s.line_hover)
        .on_hover(|k: &mut Kit, _, idx| k.line_hover = idx)
        .build(cx),
    )
    .w(416.0);

    let code_card = specimen(
        t,
        "Code editor",
        CodeEditor::new("ds-code", "Rust snippet", SAMPLE_RUST)
            .language("rust")
            .indent(IndentStyle::Spaces(4))
            .read_only(true)
            .min_height(180.0)
            .build(cx),
    )
    .w(500.0);

    let mut sortable =
        SortableList::new("ds-sortable", "Pipeline stages").on_move(|k: &mut Kit, mv| {
            move_item(&mut k.sort_items, mv.from, mv.to);
        });
    for (label, note, tone) in &s.sort_items {
        sortable = sortable.item(
            SortableItem::new(label.clone(), label.clone())
                .subtitle(note.clone())
                .trailing(Badge::new("Stage").tone(*tone).build(cx)),
        );
    }
    let sort_card = specimen(t, "Sortable list", sortable.build(cx)).w(312.0);

    let diagram = row()
        .pad(24.0)
        .gap(20.0)
        .align(Align::Center)
        .child(
            col()
                .pad(12.0)
                .gap(4.0)
                .fill(c.raised)
                .border(1.0, c.accent)
                .radius(t.radii.medium)
                .child(
                    row()
                        .gap(6.0)
                        .align(Align::Center)
                        .child(icon(Builtin::CodeXml).size(14.0).color(c.accent).el())
                        .child(
                            text("DisplayList")
                                .font_size(t.text.sm.size)
                                .weight(t.text.weight.semibold)
                                .color(c.text_strong),
                        ),
                )
                .child(
                    text("128 B PrimInst")
                        .font_size(t.text.xs.size)
                        .color(c.text_muted),
                ),
        )
        .child(
            icon(Builtin::ArrowRight)
                .size(16.0)
                .color(c.text_muted)
                .el(),
        )
        .child(
            col()
                .pad(12.0)
                .gap(4.0)
                .fill(c.raised)
                .border(1.0, c.success)
                .radius(t.radii.medium)
                .child(
                    row()
                        .gap(6.0)
                        .align(Align::Center)
                        .child(icon(Builtin::Zap).size(14.0).color(c.success).el())
                        .child(
                            text("MetalRenderer")
                                .font_size(t.text.sm.size)
                                .weight(t.text.weight.semibold)
                                .color(c.text_strong),
                        ),
                )
                .child(
                    text("Unified memory")
                        .font_size(t.text.xs.size)
                        .color(c.text_muted),
                ),
        );

    let canvas_card = specimen(
        t,
        "Zoom & pan canvas",
        ZoomPan::new(
            "ds-canvas",
            "Interactive diagram",
            &s.zoom_canvas,
            |k: &mut Kit| &mut k.zoom_canvas,
            diagram,
        )
        .height(190.0)
        .build(cx),
    )
    .w(440.0);

    let note_card = specimen(
        t,
        "Structured note",
        Note::new("ds-note")
            .facts([("Icons", "Solar Linear 1.5px"), ("Crates", "151 native")])
            .steps([
                (
                    NoteStepStatus::Done,
                    "Design tokens",
                    Some("zero unsafe".into()),
                ),
                (NoteStepStatus::Active, "Visual audit", None),
            ])
            .size("kit/src", 384, 18)
            .build(cx),
    )
    .w(336.0);

    col().w_full().grow(1.0).scroll_y().gap(t.spacing.s4).child(
        wrap_row()
            .w_full()
            .align(Align::Start)
            .gap(t.spacing.s4)
            .child(bar_card)
            .child(line_card)
            .child(code_card)
            .child(sort_card)
            .child(canvas_card)
            .child(note_card),
    )
}
