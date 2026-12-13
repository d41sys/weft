//! Composable inline Table cell helpers: TableCellMeter, TableCellSpark, TableCellStatus,
//! TableCellBadge, and TableCellAction.

use weft::{Builtin, Cx, El};
use weft_kit::{
    ButtonVariant, Column, MeterPart, Table, TableCellAction, TableCellBadge, TableCellMeter,
    TableCellSpark, TableCellStatus, TableModel, Text, TextInk, Tone, TypeSize, TypeWeight,
};

use super::st;
use crate::App;
use crate::doc::{DocPage, Example, readout, stack};

/// Demo row shown in the `table-cells` gallery page.
pub struct ServiceRow {
    pub id: u64,
    pub name: &'static str,
    pub region: &'static str,
    pub status_tone: Tone,
    pub status_label: &'static str,
    pub uptime: &'static str,
    pub load: f32,
    pub load_readout: &'static str,
    pub trend: Vec<f64>,
    pub delta: &'static str,
    pub parts: Vec<MeterPart>,
}

pub fn default_rows() -> Vec<ServiceRow> {
    vec![
        ServiceRow {
            id: 1,
            name: "scheduler-eu",
            region: "eu-west-1",
            status_tone: Tone::Success,
            status_label: "Healthy",
            uptime: "99.98%",
            load: 0.42,
            load_readout: "42%",
            trend: vec![38.0, 41.0, 39.0, 44.0, 40.0, 42.0],
            delta: "+2.1%",
            parts: vec![
                MeterPart::new("Compute", 0.30, Tone::Accent),
                MeterPart::new("Cache", 0.12, Tone::Success),
            ],
        },
        ServiceRow {
            id: 2,
            name: "router-us",
            region: "us-east-1",
            status_tone: Tone::Warning,
            status_label: "Warm",
            uptime: "99.41%",
            load: 0.78,
            load_readout: "78%",
            trend: vec![55.0, 62.0, 68.0, 74.0, 76.0, 78.0],
            delta: "+11.4%",
            parts: vec![
                MeterPart::new("Compute", 0.52, Tone::Warning),
                MeterPart::new("Queue", 0.26, Tone::Accent),
            ],
        },
        ServiceRow {
            id: 3,
            name: "worker-ap",
            region: "ap-south-1",
            status_tone: Tone::Danger,
            status_label: "Saturated",
            uptime: "98.10%",
            load: 0.94,
            load_readout: "94%",
            trend: vec![81.0, 86.0, 88.0, 91.0, 95.0, 94.0],
            delta: "+16.0%",
            parts: vec![
                MeterPart::new("Compute", 0.68, Tone::Danger),
                MeterPart::new("IO", 0.26, Tone::Warning),
            ],
        },
    ]
}

pub fn columns() -> Vec<Column> {
    vec![
        Column::new("service", "Service")
            .width(128.0)
            .sortable(false),
        Column::new("region", "Region").width(110.0).sortable(false),
        Column::new("status", "Status").width(146.0).sortable(false),
        Column::new("load", "Utilization")
            .width(124.0)
            .sortable(false),
        Column::new("trend", "Latency").width(150.0).sortable(false),
        Column::new("action", "Action").width(96.0).sortable(false),
    ]
}

pub fn default_table_model() -> TableModel {
    TableModel::new(&columns(), false)
}

pub fn table_cells(s: &App, cx: &Cx) -> El<App> {
    let d = &s.forms_data.data;
    let rows = default_rows();
    let cols = columns();

    let table = Table::new(
        "tc-grid",
        "Cluster nodes",
        &cols,
        rows.len(),
        move |pos| rows[pos].id,
        |s: &App, cx: &Cx, pos, col_idx| {
            let _ = s;
            let row_data = &default_rows()[pos];
            match col_idx {
                0 => Text::new(row_data.name)
                    .size(TypeSize::Sm)
                    .weight(TypeWeight::Medium)
                    .ink(TextInk::Strong)
                    .mono(true)
                    .build(cx),
                1 => TableCellBadge::new(row_data.region)
                    .key(format!("tc-badge-{}", row_data.id))
                    .tone(Tone::Neutral)
                    .icon(Builtin::Globe)
                    .build(cx),
                2 => TableCellStatus::new(row_data.status_tone, row_data.status_label)
                    .key(format!("tc-status-{}", row_data.id))
                    .detail(row_data.uptime)
                    .build(cx),
                3 => TableCellMeter::new(row_data.name, row_data.load)
                    .key(format!("tc-meter-{}", row_data.id))
                    .readout(row_data.load_readout)
                    .build(cx),
                4 => TableCellSpark::new(
                    format!("tc-spark-{}", row_data.id),
                    row_data.name,
                    row_data.trend.iter().copied(),
                )
                .tone(row_data.status_tone)
                .delta(row_data.delta)
                .build(cx),
                _ => {
                    let name = row_data.name;
                    TableCellAction::new(format!("tc-act-{}", row_data.id), "Inspect")
                        .icon(Builtin::Eye)
                        .variant(ButtonVariant::Ghost)
                        .tooltip(format!("Inspect {name}"))
                        .on_press(move |s: &mut App, _| {
                            st(s).table_cell_note = format!("Inspected {name}");
                        })
                        .build(cx)
                }
            }
        },
        &d.table_cells_model,
        |s: &App| &s.forms_data.data.table_cells_model,
        |s: &mut App| &mut s.forms_data.data.table_cells_model,
    )
    .height(180.0)
    .build(cx);

    let multi_part = stack(
        cx,
        default_rows().into_iter().map(|r| {
            TableCellMeter::new(r.name, r.load)
                .key(format!("tc-multi-{}", r.id))
                .parts(r.parts)
                .bar_width(120.0)
                .readout(format!("{} ({})", r.name, r.load_readout))
                .build(cx)
        }),
    );

    DocPage::of("table-cells")
        .example(
            Example::new(
                "table-cells-grid",
                "Inline table cells",
                stack(
                    cx,
                    [
                        table,
                        readout(cx, "tc-note", d.table_cell_note.as_str()),
                    ],
                ),
            )
            .description("Badge, status dot, threshold meter, read-only sparkline and action helpers composed directly inside Table cells.")
            .code(
                r#"TableCellMeter::new("scheduler-eu", 0.42).readout("42%").build(cx);
TableCellSpark::new("spark-1", "Latency", [38.0, 41.0, 42.0]).delta("+2.1%").build(cx);
TableCellStatus::new(Tone::Success, "Healthy").detail("99.98%").build(cx);
TableCellBadge::new("eu-west-1").icon(Builtin::Globe).build(cx);
TableCellAction::new("act-1", "Inspect").icon(Builtin::Eye).on_press(|s, _| { ... }).build(cx);"#,
            ),
        )
        .example(
            Example::new("table-cells-multipart", "Multi-part meter cells", multi_part)
                .description("Stacked breakdown bars built from weighted MeterPart segments."),
        )
        .build(s, cx)
}
