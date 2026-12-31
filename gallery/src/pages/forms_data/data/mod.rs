//! The pages of Data: charts, gauges and meters, telemetry panels, and the viewers of JSON, logs
//! and diffs, one doc page per catalog entry of the group.

mod charts;
mod devtools;
mod measures;
mod org_trace;
mod schedule;
mod telemetry;

use std::collections::BTreeSet;

use weft::{Cx, El};
use weft_kit::{
    CalendarEvent, ChartZoom, Comment, ContextAttachment, DiffModel, GanttTask, GeoPoint,
    GlobeModel, HealthCheck, HealthState, LogLevel, PrStatus, PrTab, SectionKind, Side,
    SliderModel, ViewportPreset,
};

use crate::App;
use crate::doc::{captioned, demos};

/// The demo models of the Data pages: `App::forms_data.data`.
pub struct DataState {
    pub bar_hover: Option<usize>,
    pub bar_state: usize,
    pub bar_trace: Option<usize>,
    pub bar_entrance: usize,
    pub line_hidden: BTreeSet<usize>,
    pub line_hover: Option<usize>,
    pub line_curve: usize,
    pub forecast_hover: Option<usize>,
    pub forecast_hidden: BTreeSet<usize>,
    pub price_hover: Option<usize>,
    pub energy_hover: Option<usize>,
    pub energy_hidden: BTreeSet<usize>,
    pub energy_lit: Option<usize>,
    pub energy_zoom: ChartZoom,
    pub year_hover: Option<usize>,
    pub year_zoom: ChartZoom,
    pub line_state: usize,
    pub line_bar: Option<usize>,
    pub pie_hover: Option<usize>,
    pub radar_axis: Option<usize>,
    pub candle_hover: Option<usize>,
    pub stacked_hover: Option<usize>,
    pub stacked_pick: Option<usize>,
    pub stacked_layout: usize,
    pub stacked_lying: usize,
    pub stacked_hidden: BTreeSet<usize>,
    pub stacked_lit: Option<usize>,
    pub radial_hover: Option<usize>,
    pub radial_hidden: BTreeSet<usize>,
    pub diverging: Option<String>,
    pub treemap: Option<String>,
    pub heatmap: Option<(usize, usize)>,
    pub gantt: Option<String>,
    pub gantt_tasks: Vec<GanttTask>,
    pub gantt_zoom: usize,
    pub schedule_view: usize,
    pub schedule_from: Option<usize>,
    pub schedule_event: Option<String>,
    pub schedule_events: Vec<CalendarEvent>,
    pub schedule_density: usize,
    pub schedule_next_id: usize,
    pub gauge: SliderModel,
    pub linear: SliderModel,
    pub spark_hover: [Option<usize>; 3],
    pub waterfall: Option<String>,
    pub slope: Option<String>,
    pub slope_hover: Option<String>,
    pub ranking_period: usize,
    pub category: Option<usize>,
    pub delta: SliderModel,
    pub tracker: Option<usize>,
    pub petal: Option<usize>,
    pub petal_hover: Option<usize>,
    pub token_mask: Vec<bool>,
    pub token_day: usize,
    pub checks: Vec<HealthCheck>,
    pub check: Option<usize>,
    pub incident: bool,
    pub rotation: f32,
    pub section: SectionKind,
    pub viewport: ViewportPreset,
    pub chapter: usize,
    pub geo: Option<String>,
    pub globe: GlobeModel,
    pub globe_pin: Option<String>,
    pub globe_idle: GlobeModel,
    pub metric_range: usize,
    pub metric_read: Option<usize>,
    pub metric_hour: Option<usize>,
    pub org: Option<String>,
    pub org_hover: Option<String>,
    pub org_collapsed: Vec<String>,
    pub trace: Option<String>,
    pub trace_hover: Option<String>,
    pub trace_collapsed: Vec<String>,
    pub level: SliderModel,
    pub attachments: Vec<ContextAttachment>,
    pub json_open: BTreeSet<String>,
    pub log_level: Option<LogLevel>,
    pub log_query: String,
    pub log_copied: Option<usize>,
    pub diff: DiffModel,
    pub next_comment: u64,
    pub git_selected: Option<String>,
    pub pr_tab: PrTab,
    pub pr_status: PrStatus,
    pub pr_active_file: usize,
    pub pr_viewed: Vec<bool>,
    pub pr_resolved: Vec<String>,
    pub legend_hidden: Vec<usize>,
    pub legend_active: Option<usize>,
    pub status: usize,
}

impl Default for DataState {
    fn default() -> DataState {
        let mut diff = DiffModel::new(devtools::OLD, devtools::NEW).language("rs");
        diff.add_comment(Comment {
            id: 1,
            side: Side::New,
            line: 13,
            author: "Mara".into(),
            body: "Should a cache with a limit of 0 hold nothing?".into(),
        });
        DataState {
            bar_hover: None,
            bar_state: 0,
            bar_trace: None,
            bar_entrance: 0,
            line_hidden: BTreeSet::new(),
            line_hover: None,
            line_curve: 0,
            forecast_hover: None,
            forecast_hidden: BTreeSet::new(),
            price_hover: None,
            energy_hover: None,
            energy_hidden: BTreeSet::new(),
            energy_lit: None,
            energy_zoom: ChartZoom::default(),
            year_hover: None,
            year_zoom: ChartZoom::default(),
            line_state: 0,
            line_bar: None,
            pie_hover: None,
            radar_axis: None,
            candle_hover: None,
            stacked_hover: None,
            stacked_pick: None,
            stacked_layout: 1,
            stacked_lying: 0,
            stacked_hidden: BTreeSet::new(),
            stacked_lit: None,
            radial_hover: None,
            radial_hidden: BTreeSet::new(),
            diverging: None,
            treemap: None,
            heatmap: None,
            gantt: None,
            gantt_tasks: charts::default_gantt_tasks(),
            gantt_zoom: 0,
            schedule_view: 0,
            schedule_from: None,
            schedule_event: None,
            schedule_events: schedule::default_events(),
            schedule_density: 1,
            schedule_next_id: 1,
            gauge: SliderModel::new(64.0),
            linear: SliderModel::new(0.42),
            spark_hover: [None; 3],
            waterfall: None,
            slope: None,
            slope_hover: None,
            ranking_period: 0,
            category: None,
            delta: SliderModel::new(18.0),
            tracker: None,
            petal: None,
            petal_hover: None,
            token_mask: vec![true, true, true],
            token_day: 4,
            checks: [
                22, 19, 25, 18, 21, 24, 20, 17, 29, 23, 21, 18, 19, 84, 96, 26, 21, 19, 18, 20, 22,
                17, 19, 24, 21, 18, 16, 19, 20, 18,
            ]
            .into_iter()
            .enumerate()
            .map(|(i, ms)| {
                let slow = ms >= 80;
                HealthCheck::new(
                    format!("{}m ago", 30 - i),
                    ms,
                    if slow { 429 } else { 200 },
                    if slow {
                        HealthState::Degraded
                    } else {
                        HealthState::Healthy
                    },
                )
            })
            .collect(),
            check: Some(14),
            incident: false,
            rotation: -6.0,
            section: SectionKind::PortfolioOpener,
            viewport: ViewportPreset::Desktop,
            chapter: 0,
            geo: None,
            globe: GlobeModel::new(GeoPoint::new(38.0, 12.0)),
            globe_pin: Some("fra".into()),
            globe_idle: GlobeModel::new(GeoPoint::new(18.0, -70.0)),
            metric_range: 1,
            metric_read: None,
            metric_hour: None,
            org: None,
            org_hover: None,
            org_collapsed: Vec::new(),
            trace: None,
            trace_hover: None,
            trace_collapsed: Vec::new(),
            level: SliderModel::new(0.6),
            attachments: telemetry::attachments(),
            json_open: ["$", "$.metrics"].into_iter().map(String::from).collect(),
            log_level: None,
            log_query: String::new(),
            log_copied: None,
            diff,
            next_comment: 2,
            git_selected: Some("9f4a21c".into()),
            pr_tab: PrTab::Conversation,
            pr_status: PrStatus::Open,
            pr_active_file: 0,
            pr_viewed: vec![true, false],
            pr_resolved: Vec::new(),
            legend_hidden: Vec::new(),
            legend_active: None,
            status: 0,
        }
    }
}

/// The doc page of the Data entry `id`, or `None` when `id` is not one of them.
pub fn page(id: &str, s: &App, cx: &Cx) -> Option<El<App>> {
    Some(match id {
        "bar-chart" => charts::bar_chart(s, cx),
        "line-chart" => charts::line_chart(s, cx),
        "line-bar-chart" => charts::line_bar_chart(s, cx),
        "pie-chart" => charts::pie_chart(s, cx),
        "radial-bars" => charts::radial_bars(s, cx),
        "radar-chart" => charts::radar_chart(s, cx),
        "funnel-chart" => charts::funnel_chart(s, cx),
        "candlestick-chart" => charts::candlestick_chart(s, cx),
        "stacked-bar-chart" => charts::stacked_bar_chart(s, cx),
        "diverging-bars" => charts::diverging_bars(s, cx),
        "treemap" => charts::treemap(s, cx),
        "heatmap" => charts::heatmap(s, cx),
        "contribution-calendar" => charts::contribution_calendar(s, cx),
        "gantt-chart" => charts::gantt_chart(s, cx),
        "calendar-schedule" => schedule::calendar_schedule(s, cx),
        "gauge" => measures::gauge(s, cx),
        "linear-gauge" => measures::linear_gauge(s, cx),
        "sparkline" => measures::sparkline(s, cx),
        "breakdown-list" => measures::breakdown_list(s, cx),
        "bridge-waterfall" => measures::bridge_waterfall(s, cx),
        "slope-chart" => measures::slope_chart(s, cx),
        "category-bar" => measures::category_bar(s, cx),
        "delta-bar" => measures::delta_bar(s, cx),
        "tracker" => measures::tracker(s, cx),
        "stat-card" => measures::stat_card(s, cx),
        "metric-card" => measures::metric_card(s, cx),
        "level-meter" => measures::level_meter(s, cx),
        "usage-meter" => measures::usage_meter(s, cx),
        "context-meter" => measures::context_meter(s, cx),
        "ranking-chart" => measures::ranking_chart(s, cx),
        "cost-waterfall" => measures::cost_waterfall(s, cx),
        "guardrail-funnel" => measures::guardrail_funnel(s, cx),
        "petal-chart" => telemetry::petal_chart(s, cx),
        "token-usage-chart" => telemetry::token_usage_chart(s, cx),
        "api-health-monitor" => telemetry::api_health_monitor(s, cx),
        "rotation-ruler" => telemetry::rotation_ruler(s, cx),
        "section-preview" => telemetry::section_preview(s, cx),
        "geo-map" => telemetry::geo_map(s, cx),
        "dot-globe" => telemetry::dot_globe(s, cx),
        "org-chart" => org_trace::org_chart(s, cx),
        "trace-waterfall" => org_trace::trace_waterfall(s, cx),
        "json-viewer" => devtools::json_viewer(s, cx),
        "log-viewer" => devtools::log_viewer(s, cx),
        "diff" => devtools::diff(s, cx),
        "chart-parts" => devtools::chart_parts(s, cx),
        _ => return None,
    })
}

/// The state of the Data pages, from a handler's `&mut App`.
fn st(s: &mut App) -> &mut DataState {
    &mut s.forms_data.data
}

/// Variants side by side, each over its caption.
fn variants(cx: &Cx, items: Vec<(&str, El<App>)>) -> El<App> {
    demos(cx).children(
        items
            .into_iter()
            .map(|(words, demo)| captioned(cx, words, demo)),
    )
}
