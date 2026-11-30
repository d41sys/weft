//! Layers, Performance and Sheets panels.

use std::collections::HashMap;
use std::time::Instant;

use weft_gfx::FrameStats;
use weft_ui::{NodeId, Ui};

use crate::util::{count_rules, describe, num, push_esc};
use crate::{BARS, Devtools, Tab};

/// Height of the chart's drawing area in px (the chart box minus its border).
const CHART_H: f32 = 94.0;
const BUDGET_MS: f32 = 16.7;

impl Devtools {
    // ---- layers ----

    pub(crate) fn refresh_layers(&mut self, own: &mut Ui, insp: &Ui) {
        if self.tab != Tab::Layers {
            return;
        }
        let layers = insp.layers();
        if self.layers_built && layers == self.layers_cache {
            return;
        }
        self.layers_built = true;
        let mut html = String::new();
        if layers.is_empty() {
            html.push_str("<div class=\"empty\">No compositing layers in the last paint.</div>");
        }
        for (i, (node, rect, reason)) in layers.iter().enumerate() {
            html.push_str(&format!("<div class=\"row\" data-action=\"goto\"><span class=\"li\">{i}</span><span class=\"tag\">"));
            push_esc(&mut html, &describe(insp, *node));
            html.push_str(&format!(
                "</span><span class=\"lr\">{},{}  {} × {}</span><span class=\"lw\">",
                num(rect.x),
                num(rect.y),
                num(rect.w),
                num(rect.h)
            ));
            push_esc(&mut html, reason);
            html.push_str("</span></div>");
        }
        own.set_inner_html(self.layers_list, &html);
        let mut map = HashMap::new();
        for ((node, _, _), &k) in layers.iter().zip(own.children(self.layers_list)) {
            map.insert(k, *node);
        }
        self.layer_rows = map;
        own.set_text(self.layers_count, &layers.len().to_string());
        self.layers_cache = layers;
    }

    // ---- performance ----

    /// Records one frame-time sample per new inspected frame.
    pub(crate) fn record_sample(&mut self, insp: &Ui, render: &FrameStats) {
        let st = insp.stats();
        if self.last_frame == Some(st.frame) {
            return;
        }
        self.last_frame = Some(st.frame);
        let ms = st.style_ms + st.layout_ms + st.paint_ms + render.cpu_ms;
        if self.samples.len() == BARS {
            self.samples.pop_front();
            self.sample_times.pop_front();
        }
        self.samples.push_back(ms);
        self.sample_times.push_back(Instant::now());
        self.chart_dirty = true;
    }

    pub(crate) fn refresh_perf(&mut self, own: &mut Ui, insp: &Ui, render: &FrameStats) {
        if self.tab != Tab::Performance {
            return;
        }
        if self.chart_dirty {
            self.chart_dirty = false;
            self.paint_chart(own);
        }
        let st = insp.stats();
        let n = self.samples.len().max(1) as f32;
        let avg = self.samples.iter().sum::<f32>() / n;
        let max = self.samples.iter().copied().fold(0.0, f32::max);
        let fps = match (self.sample_times.front(), self.sample_times.back()) {
            (Some(a), Some(b)) if self.sample_times.len() > 1 => {
                let secs = b.duration_since(*a).as_secs_f32();
                if secs > 0.0 {
                    (self.sample_times.len() - 1) as f32 / secs
                } else {
                    0.0
                }
            }
            _ => 0.0,
        };
        let damage = match render.damage {
            Some(r) => format!("{},{} {}×{}", num(r.x), num(r.y), num(r.w), num(r.h)),
            None => "none".to_string(),
        };
        let values = [
            format!("{avg:.2}"),
            format!("{max:.2}"),
            format!("{fps:.0}"),
            st.nodes.to_string(),
            st.restyled.to_string(),
            st.relaid.to_string(),
            format!("{:.2}", st.style_ms),
            format!("{:.2}", st.layout_ms),
            format!("{:.2}", st.paint_ms),
            st.animations.to_string(),
            st.frame.to_string(),
            render.cmds.to_string(),
            render.draw_calls.to_string(),
            render.layers.to_string(),
            render.backdrops.to_string(),
            render.glyphs.to_string(),
            render.atlas_pages.to_string(),
            damage,
            format!("{:.2}", render.cpu_ms),
        ];
        for (i, v) in values.into_iter().enumerate() {
            if self.perf_text[i] != v {
                own.set_text(self.perf_cells[i], &v);
                self.perf_text[i] = v;
            }
        }
    }

    /// Draws the last 120 frame times as bars (right-aligned, newest last).
    fn paint_chart(&mut self, own: &mut Ui) {
        let n = self.samples.len();
        let max = self.samples.iter().copied().fold(0.0, f32::max);
        let scale = max.max(2.0 * BUDGET_MS);
        if (scale - self.chart_scale).abs() > 0.01 {
            self.chart_scale = scale;
            let bottom = BUDGET_MS / scale * CHART_H;
            own.set_style(self.guide, &format!("bottom:{}px", bottom.round()));
            own.set_style(
                self.guide_label,
                &format!("bottom:{}px", bottom.round() + 2.0),
            );
        }
        for i in 0..BARS {
            let (h, class) = match (i + n).checked_sub(BARS) {
                Some(si) => {
                    let v = self.samples[si];
                    (
                        (v / scale * CHART_H).max(1.0).round() as i32,
                        if v > BUDGET_MS {
                            2
                        } else if v > BUDGET_MS / 2.0 {
                            1
                        } else {
                            0
                        },
                    )
                }
                None => (0, 0),
            };
            let bar = self.bars[i];
            if self.bar_h[i] != h {
                self.bar_h[i] = h;
                own.set_style(bar, &format!("height:{h}px"));
            }
            if self.bar_class[i] != class {
                self.bar_class[i] = class;
                own.set_class(bar, "warn", class == 1);
                own.set_class(bar, "bad", class == 2);
            }
        }
    }

    // ---- sheets ----

    pub(crate) fn refresh_sheets(&mut self, own: &mut Ui, insp: &Ui) {
        if self.tab != Tab::Sheets {
            return;
        }
        let engine = insp.styles();
        let sheets = engine.sheets();
        if !self
            .sheet_sel
            .is_some_and(|s| sheets.iter().any(|(id, _, _)| *id == s))
        {
            self.sheet_sel = sheets.first().map(|(id, _, _)| *id);
        }
        let key = (engine.generation(), self.sheet_sel);
        if self.sheets_key == Some(key) {
            return;
        }
        self.sheets_key = Some(key);

        let mut html = String::new();
        if sheets.is_empty() {
            html.push_str("<div class=\"empty\">No author sheets.</div>");
        }
        for (id, name, src) in &sheets {
            let sel = if self.sheet_sel == Some(*id) {
                " sel"
            } else {
                ""
            };
            html.push_str(&format!(
                "<div class=\"row{sel}\" data-action=\"sheet\"><span class=\"sn\">"
            ));
            push_esc(&mut html, name);
            html.push_str(&format!(
                "</span><span class=\"sc\">~{} rules</span></div>",
                count_rules(src)
            ));
        }
        own.set_inner_html(self.sheet_list, &html);
        let mut map = HashMap::new();
        for ((id, _, _), &k) in sheets.iter().zip(own.children(self.sheet_list)) {
            map.insert(k, *id);
        }
        self.sheet_rows = map;

        match sheets.iter().find(|(id, _, _)| Some(*id) == self.sheet_sel) {
            Some((_, name, src)) => {
                let lines = src.lines().count();
                own.set_text(
                    self.sheet_title,
                    &format!("{name}  ·  {lines} lines  ·  ~{} rules", count_rules(src)),
                );
                own.set_text(self.sheet_src, if src.is_empty() { "(empty)" } else { src });
            }
            None => {
                own.set_text(self.sheet_title, "");
                own.set_text(self.sheet_src, "");
            }
        }
    }

    /// Node of the layer or accessibility row under `row`, for clicks and hover.
    pub(crate) fn goto_target(&self, own: &Ui, node: NodeId) -> Option<NodeId> {
        let row = own.closest(node, ".row")?;
        self.layer_rows
            .get(&row)
            .or_else(|| self.a11y_rows.get(&row))
            .copied()
    }
}
