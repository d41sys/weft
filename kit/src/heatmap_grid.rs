//! [`Heatmap`]: a grid of rows by columns, each cell's size in one of five steps of a single hue
//! against the largest value in the grid (dividends by month and year, visits by hour and
//! weekday). It sits beside the [`ContributionCalendar`](crate::ContributionCalendar) and draws
//! its cells the same way.

use std::rc::Rc;

use weft::{Act, Align, Color, Cx, El, Family, Justify, Key, KeyEvent, Role, col, el, row, text};

use crate::chart_parts::{ChartBase, chart_builders};
use crate::choice::Tone;
use crate::heatmap::{heat_cell, heat_level, heat_scale};
use crate::look::{Handler, mark_in, quick, scaled, tone_color};

/// One row of a [`Heatmap`]: its name and a value per column (`None` for no value).
#[derive(Clone, Debug, PartialEq)]
pub struct HeatmapRow {
    /// The row's name, written at its start.
    pub label: String,
    /// One value per column, left to right.
    pub values: Vec<Option<f64>>,
}

impl HeatmapRow {
    /// A row named `label` with a value in every column.
    pub fn new(label: impl Into<String>, values: impl IntoIterator<Item = f64>) -> HeatmapRow {
        HeatmapRow {
            label: label.into(),
            values: values.into_iter().map(Some).collect(),
        }
    }

    /// A row named `label` whose cells may be empty.
    pub fn sparse(
        label: impl Into<String>,
        values: impl IntoIterator<Item = Option<f64>>,
    ) -> HeatmapRow {
        HeatmapRow {
            label: label.into(),
            values: values.into_iter().collect(),
        }
    }
}

type Details = Rc<dyn Fn(usize, usize) -> Vec<String>>;

/// A grid of rows by columns, each cell in one of five steps of one hue against the largest value
/// (empty, zero and missing cells are the lightest). Every cell is focusable and named by its
/// row, its column, its value in the chart's format and any [`Heatmap::details`]; that name is
/// also its hover card. The arrow keys walk the cells, Home and End go to the ends of a row.
/// Keys: `{key}:cell:{row}:{column}`. It takes the shared chart parts: a header, the loading,
/// error and empty states, and the data theme's value format.
pub struct Heatmap<S = ()> {
    key: Key,
    label: String,
    columns: Vec<String>,
    rows: Vec<HeatmapRow>,
    tone: Tone,
    color: Option<Color>,
    scale: Option<(String, String)>,
    cell: f32,
    details: Option<Details>,
    active: Option<(usize, usize)>,
    on_hover: Option<Handler<S, Option<(usize, usize)>>>,
    on_select: Option<Handler<S, (usize, usize)>>,
    base: ChartBase<S>,
}

impl<S: 'static> Heatmap<S> {
    /// A heatmap named `label` with `columns` headings, left to right, and `rows`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        columns: impl IntoIterator<Item = impl Into<String>>,
        rows: impl IntoIterator<Item = HeatmapRow>,
    ) -> Heatmap<S> {
        Heatmap {
            key: key.into(),
            label: label.into(),
            columns: columns.into_iter().map(Into::into).collect(),
            rows: rows.into_iter().collect(),
            tone: Tone::Success,
            color: None,
            scale: None,
            cell: 28.0,
            details: None,
            active: None,
            on_hover: None,
            on_select: None,
            base: ChartBase::default(),
        }
    }

    chart_builders!();

    /// Draws the cells in this tone (the success colour by default).
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// Draws the cells in this colour, in place of the tone.
    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    /// Shows the scale under the grid with these words at its ends ("Less", "More").
    pub fn scale(mut self, less: impl Into<String>, more: impl Into<String>) -> Self {
        self.scale = Some((less.into(), more.into()));
        self
    }

    /// Sets the cell height in px (default `28`; cells share the width).
    pub fn cell_height(mut self, px: f32) -> Self {
        self.cell = px.clamp(12.0, 64.0);
        self
    }

    /// Lines of the app's own added to a cell's hover card and name, under its value; it gets
    /// the row and the column.
    pub fn details(mut self, f: impl Fn(usize, usize) -> Vec<String> + 'static) -> Self {
        self.details = Some(Rc::new(f));
        self
    }

    /// Outlines the cell at `(row, column)`.
    pub fn active(mut self, cell: Option<(usize, usize)>) -> Self {
        self.active = cell;
        self
    }

    /// Runs with the cell under the pointer, and `None` when it leaves the grid.
    pub fn on_hover(
        mut self,
        f: impl Fn(&mut S, &mut Act, Option<(usize, usize)>) + 'static,
    ) -> Self {
        self.on_hover = Some(Rc::new(f));
        self
    }

    /// Runs with a cell when it is pressed, or Space or Enter is pressed on it.
    pub fn on_select(mut self, f: impl Fn(&mut S, &mut Act, (usize, usize)) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Builds the heatmap.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let theme = self.base.theme();
        let base_color = self.color.unwrap_or_else(|| tone_color(t, self.tone));
        let max_v = grid_max(&self.rows);
        let n_cols = self.columns.len();
        let n_rows = self.rows.len();
        let no_data = n_rows == 0 || n_cols == 0;
        let height = (n_rows.max(1) as f32 + 1.0) * (self.cell + 3.0);
        let key = self.key.as_str().to_string();
        let from = (0..n_rows)
            .flat_map(|r| (0..n_cols).map(move |c| (r, c)))
            .find(|(r, c)| cx.is_focused(&cell_key(&key, *r, *c)))
            .or(self.active);

        let Heatmap {
            key: el_key,
            label,
            columns,
            rows,
            scale,
            cell,
            details,
            active,
            on_hover,
            on_select,
            base,
            ..
        } = self;

        base.frame(
            cx,
            el_key,
            label.clone(),
            Role::Group,
            no_data,
            height,
            move || {
                let c = &t.colors;
                // A chart that follows the pointer writes the lit cell under the grid, so its
                // cells need no tooltip.
                let hovers = on_hover.is_some();
                let scale_shown = scale.is_some();
                let label_w = rows
                    .iter()
                    .map(|r| r.label.chars().count())
                    .max()
                    .unwrap_or(0)
                    .clamp(2, 14) as f32
                    * t.text.xs.size
                    * 0.62
                    + 6.0;
                // The hovered cell lights its row and its column: their headings turn strong
                // and the cells outside both step back.
                let (lit_row, lit_col) = (active.map(|a| a.0), active.map(|a| a.1));
                let heading = |words: String, lit: bool| {
                    text(words)
                        .font_size(theme.tick_size(t))
                        .weight(if lit {
                            t.text.weight.semibold
                        } else {
                            t.text.weight.regular
                        })
                        .color(if lit {
                            c.text_strong
                        } else {
                            theme.tick_color(t)
                        })
                        .animate(quick(t))
                        .wrap(false)
                };
                let mut head = row()
                    .role(Role::Row)
                    .w_full()
                    .gap(3.0)
                    .child(row().w(label_w).shrink(0.0));
                for (ci, column) in columns.iter().enumerate() {
                    head = head.child(
                        row()
                            .role(Role::ColumnHeader)
                            .label(column.clone())
                            .w(0.0)
                            .grow(1.0)
                            .center()
                            .child(heading(column.clone(), lit_col == Some(ci))),
                    );
                }
                let mut grid = col()
                    .key(format!("{key}:grid"))
                    .role(Role::Grid)
                    .label(label)
                    .w_full()
                    .gap(3.0)
                    .child(head);
                let mut readout = None;
                for (ri, r) in rows.iter().enumerate() {
                    // Rows sweep in one after another: one fade per row, not one per cell.
                    let mut line = row()
                        .key(format!("{key}:row:{ri}"))
                        .role(Role::Row)
                        .w_full()
                        .gap(3.0)
                        .align(Align::Center)
                        .enter(mark_in(t, ri, 0.0, 6.0))
                        .child(
                            row()
                                .role(Role::RowHeader)
                                .w(label_w)
                                .shrink(0.0)
                                .justify(Justify::End)
                                .pad_xy(4.0, 0.0)
                                .child(heading(r.label.clone(), lit_row == Some(ri))),
                        );
                    for (ci, column) in columns.iter().enumerate() {
                        let v = r.values.get(ci).copied().flatten();
                        let lvl = v.map_or(0, |v| heat_level(v, max_v));
                        let written = v.map(|v| theme.format_value(cx, v)).unwrap_or_default();
                        let mut name = format!("{}, {column}: {written}", r.label);
                        if let Some(d) = &details {
                            for line in d(ri, ci) {
                                name.push_str("; ");
                                name.push_str(&line);
                            }
                        }
                        let lit = active == Some((ri, ci));
                        if lit {
                            readout = Some((r.label.clone(), column.clone(), written, lvl));
                        }
                        // Cells outside the lit row and column step back by their fill, a
                        // colour change that needs no layer of its own.
                        let back = active.is_some() && lit_row != Some(ri) && lit_col != Some(ci);
                        let mut cell_el = heat_cell::<S>(t, base_color, lvl, back)
                            .key(cell_key(&key, ri, ci))
                            .role(Role::Cell)
                            .label(name.clone())
                            .focusable()
                            .w(0.0)
                            .grow(1.0)
                            .h(cell)
                            .radius(t.radii.small)
                            .animate(quick(t));
                        // The lit cell is the hovered one: its strong ring, not the hover one.
                        // It lies over the cell: a wider line of the cell's own would take
                        // room from the others in the row.
                        cell_el = if lit {
                            cell_el.child(
                                el().absolute()
                                    .start(-0.5)
                                    .end(-0.5)
                                    .top(-0.5)
                                    .bottom(-0.5)
                                    .radius(t.radii.small)
                                    .border(2.0, c.text_strong),
                            )
                        } else {
                            cell_el.hover_border(c.text_muted)
                        };
                        if !hovers {
                            cell_el = cell_el.tooltip(name);
                        }
                        if let Some(h) = &on_hover {
                            let f = Rc::clone(h);
                            cell_el = cell_el.on_hover_with(move |s, a, over| {
                                if over {
                                    f(s, a, Some((ri, ci)));
                                }
                            });
                        }
                        if let Some(h) = &on_select {
                            let f = Rc::clone(h);
                            cell_el = cell_el.on_press_with(move |s, a| f(s, a, (ri, ci)));
                        }
                        line = line.child(cell_el);
                    }
                    grid = grid.child(line);
                }
                let walk_key = key.clone();
                grid = grid.on_key_with(move |_, a: &mut Act, ev: &KeyEvent| {
                    let Some(to) = grid_step(from, n_rows, n_cols, ev) else {
                        return false;
                    };
                    a.focus(cell_key(&walk_key, to.0, to.1));
                    true
                });
                if let Some(h) = on_hover {
                    grid = grid.on_hover_with(move |s, a, over| {
                        if !over {
                            h(s, a, None);
                        }
                    });
                }
                // Under the grid: the lit cell's row, column and value, then the scale. The
                // line keeps its height when nothing is lit, so the card does not jump.
                let mut said = row()
                    .key(format!("{key}:readout"))
                    .w(0.0)
                    .grow(1.0)
                    .h(scaled(t, 20.0))
                    .gap(6.0)
                    .align(Align::Center)
                    .a11y_hidden(true);
                if let Some((row_name, column, written, lvl)) = readout {
                    said = said
                        .child(
                            heat_cell::<S>(t, base_color, lvl, false)
                                .size(10.0, 10.0)
                                .radius(2.0),
                        )
                        .child(
                            text(format!("{row_name} · {column}"))
                                .font_size(t.text.xs.size)
                                .color(c.text_muted)
                                .wrap(false),
                        )
                        .child(
                            text(written)
                                .family(Family::Mono)
                                .font_size(t.text.xs.size)
                                .weight(t.text.weight.semibold)
                                .color(c.text_strong)
                                .wrap(false),
                        );
                }
                let mut foot = row().w_full().align(Align::Center).gap(8.0);
                if hovers {
                    foot = foot.child(said);
                }
                if let Some((less, more)) = scale {
                    foot = foot.child(heat_scale(cx, base_color, &less, &more).w(0.0).grow(1.0));
                }
                let body = col().w_full().gap(8.0).child(grid);
                if hovers || scale_shown {
                    body.child(foot)
                } else {
                    body
                }
            },
        )
    }
}

fn cell_key(key: &str, r: usize, c: usize) -> String {
    format!("{key}:cell:{r}:{c}")
}

/// The largest finite value in the grid, or 0.
fn grid_max(rows: &[HeatmapRow]) -> f64 {
    rows.iter()
        .flat_map(|r| r.values.iter().flatten())
        .copied()
        .filter(|v| v.is_finite())
        .fold(0.0, f64::max)
}

/// The cell an arrow, Home or End reaches from `from` in a grid of `rows` by `cols`; the walk
/// stops at the edges. With no cell yet, any of the keys goes to the first.
fn grid_step(
    from: Option<(usize, usize)>,
    rows: usize,
    cols: usize,
    ev: &KeyEvent,
) -> Option<(usize, usize)> {
    if rows == 0 || cols == 0 || ev.mods.cmd || ev.mods.ctrl || ev.mods.alt {
        return None;
    }
    let Some((r, c)) = from else {
        return matches!(
            ev.key.as_str(),
            "ArrowLeft" | "ArrowRight" | "ArrowUp" | "ArrowDown" | "Home" | "End"
        )
        .then_some((0, 0));
    };
    let to = match ev.key.as_str() {
        "ArrowLeft" => (r, c.saturating_sub(1)),
        "ArrowRight" => (r, (c + 1).min(cols - 1)),
        "ArrowUp" => (r.saturating_sub(1), c),
        "ArrowDown" => ((r + 1).min(rows - 1), c),
        "Home" => (r, 0),
        "End" => (r, cols - 1),
        _ => return None,
    };
    Some(to)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grid_max_skips_missing_and_non_finite_cells() {
        let rows = [
            HeatmapRow::sparse("a", [Some(3.0), None, Some(f64::INFINITY)]),
            HeatmapRow::new("b", [7.5, 1.0]),
        ];
        assert_eq!(grid_max(&rows), 7.5);
        assert_eq!(grid_max(&[]), 0.0);
    }

    #[test]
    fn arrows_walk_the_grid_and_stop_at_its_edges() {
        let k = |name: &str| KeyEvent::new(name);
        assert_eq!(grid_step(None, 2, 3, &k("ArrowDown")), Some((0, 0)));
        assert_eq!(grid_step(Some((0, 0)), 2, 3, &k("ArrowLeft")), Some((0, 0)));
        assert_eq!(
            grid_step(Some((0, 0)), 2, 3, &k("ArrowRight")),
            Some((0, 1))
        );
        assert_eq!(grid_step(Some((0, 1)), 2, 3, &k("ArrowDown")), Some((1, 1)));
        assert_eq!(grid_step(Some((1, 1)), 2, 3, &k("ArrowDown")), Some((1, 1)));
        assert_eq!(grid_step(Some((1, 1)), 2, 3, &k("End")), Some((1, 2)));
        assert_eq!(grid_step(Some((1, 2)), 2, 3, &k("Home")), Some((1, 0)));
        assert_eq!(grid_step(Some((1, 2)), 2, 3, &k("a")), None);
        assert_eq!(grid_step(None, 0, 3, &k("ArrowDown")), None);
    }
}
