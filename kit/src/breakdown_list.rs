//! [`BreakdownList`]: the parts of a whole as a ranked list (top pages, referrers, spend by
//! category), each row a name and its amount over a bar as long as its share. It reads as a list,
//! not a chart, and every amount is written, so the bar is never the only cue.

use std::rc::Rc;

use weft::{Act, Align, Color, Cx, El, Key, Role, col, el, row};

use crate::chart_parts::{ChartBase, chart_builders};
use crate::look::Handler;
use crate::option_row::OptionRow;
use crate::typography::{Text, TextInk, TypeSize};

/// One row of a [`BreakdownList`]: a name and an amount, with an optional picture before the name
/// (a favicon, a flag, an icon).
pub struct BreakdownItem<S> {
    label: String,
    value: f64,
    prefix: Option<El<S>>,
}

impl<S> BreakdownItem<S> {
    /// A row named `label` worth `value` (negative and non-finite amounts count as 0).
    pub fn new(label: impl Into<String>, value: f64) -> BreakdownItem<S> {
        BreakdownItem {
            label: label.into(),
            value: if value.is_finite() {
                value.max(0.0)
            } else {
                0.0
            },
            prefix: None,
        }
    }

    /// Puts `prefix` before the name.
    pub fn prefix(mut self, prefix: El<S>) -> Self {
        self.prefix = Some(prefix);
        self
    }
}

/// What a [`BreakdownList`]'s bars measure against.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BreakdownScale {
    /// The largest row is a full bar, so the ranking reads at a glance (default).
    #[default]
    Max,
    /// Each bar is its share of the whole, for a breakdown that adds up to 100 %.
    Total,
}

/// One drawn row of a breakdown, as [`breakdown_lines`] lays it out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BreakdownLine {
    /// The item's place in the given data, or `None` for the row the rest fold into.
    pub item: Option<usize>,
    /// The row's amount (for the folded row, the sum of the rest).
    pub value: f64,
    /// The row's share of the whole, `0..=1`.
    pub share: f64,
    /// The bar's length, `0..=1`, against the scale.
    pub bar: f32,
}

/// Lays out a breakdown of `values`: largest first when `sort` is on (ties keep their order),
/// then, when `limit` is set and there are more rows than it, the first `limit` rows and one
/// row that folds the rest. Bars measure against the largest drawn row or the whole.
pub fn breakdown_lines(
    values: &[f64],
    sort: bool,
    limit: Option<usize>,
    scale: BreakdownScale,
) -> Vec<BreakdownLine> {
    let total: f64 = values.iter().sum();
    let mut order: Vec<usize> = (0..values.len()).collect();
    if sort {
        order.sort_by(|a, b| values[*b].total_cmp(&values[*a]));
    }
    let mut lines: Vec<(Option<usize>, f64)> =
        order.iter().map(|&i| (Some(i), values[i])).collect();
    if let Some(n) = limit
        && lines.len() > n
    {
        let rest: f64 = lines[n..].iter().map(|(_, v)| v).sum();
        lines.truncate(n);
        lines.push((None, rest));
    }
    let max = lines.iter().map(|(_, v)| *v).fold(0.0_f64, f64::max);
    let against = match scale {
        BreakdownScale::Max => max,
        BreakdownScale::Total => total,
    };
    lines
        .into_iter()
        .map(|(item, value)| BreakdownLine {
            item,
            value,
            share: if total > 0.0 { value / total } else { 0.0 },
            bar: if against > 0.0 {
                (value / against).clamp(0.0, 1.0) as f32
            } else {
                0.0
            },
        })
        .collect()
}

/// A ranked list of the parts of a whole: each row a name, its amount in the chart's value format
/// and, with [`BreakdownList::show_share`], its share, over a bar as long as its part. Rows go
/// largest first unless [`BreakdownList::sort`] is off, and [`BreakdownList::limit`] folds the
/// rest into one row. [`BreakdownList::on_press`] makes each row a link. It takes the shared
/// chart parts: a header, the loading, error and empty states, and the data theme. Keys:
/// `{key}:row:{i}` for the item at `i`, `{key}:other` for the folded row.
pub struct BreakdownList<S> {
    key: Key,
    label: String,
    items: Vec<BreakdownItem<S>>,
    headings: Option<(String, String)>,
    scale: BreakdownScale,
    show_share: bool,
    limit: Option<usize>,
    other_label: String,
    sort: bool,
    color: Option<Color>,
    on_press: Option<Handler<S, usize>>,
    base: ChartBase<S>,
}

impl<S: 'static> BreakdownList<S> {
    /// A breakdown named `label` of `items`; `other_label` names the row the rest fold into.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        items: impl IntoIterator<Item = BreakdownItem<S>>,
    ) -> BreakdownList<S> {
        BreakdownList {
            key: key.into(),
            label: label.into(),
            items: items.into_iter().collect(),
            headings: None,
            scale: BreakdownScale::Max,
            show_share: false,
            limit: None,
            other_label: String::new(),
            sort: true,
            color: None,
            on_press: None,
            base: ChartBase::default(),
        }
    }

    chart_builders!();

    /// Writes column headings over the names and the amounts.
    pub fn headings(mut self, name: impl Into<String>, amount: impl Into<String>) -> Self {
        self.headings = Some((name.into(), amount.into()));
        self
    }

    /// Measures the bars against the largest row (default) or the whole.
    pub fn scale(mut self, scale: BreakdownScale) -> Self {
        self.scale = scale;
        self
    }

    /// Writes each row's share beside its amount.
    pub fn show_share(mut self, on: bool) -> Self {
        self.show_share = on;
        self
    }

    /// Shows `n` rows and folds the rest into one named `other_label`.
    pub fn limit(mut self, n: usize, other_label: impl Into<String>) -> Self {
        self.limit = Some(n.max(1));
        self.other_label = other_label.into();
        self
    }

    /// Keeps the given order instead of largest first when `false`.
    pub fn sort(mut self, on: bool) -> Self {
        self.sort = on;
        self
    }

    /// Draws the bars in this colour (the data theme's first series colour by default).
    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    /// Makes every row a link: runs with the item's place in the given data when it is pressed.
    pub fn on_press(mut self, f: impl Fn(&mut S, &mut Act, usize) + 'static) -> Self {
        self.on_press = Some(Rc::new(f));
        self
    }

    /// Builds the list.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let theme = self.base.theme();
        let values: Vec<f64> = self.items.iter().map(|i| i.value).collect();
        let lines = breakdown_lines(&values, self.sort, self.limit, self.scale);
        let bar_color = self
            .color
            .unwrap_or_else(|| theme.series_color(t, 0, 1))
            .with_alpha(if t.scheme.is_dark() { 0.22 } else { 0.14 });
        let no_data = self.items.is_empty();
        let height = (self.limit.unwrap_or(5).min(8) as f32 + 1.0) * 32.0;
        let key = self.key.as_str().to_string();
        let BreakdownList {
            key: el_key,
            label,
            items,
            headings,
            show_share,
            other_label,
            on_press,
            base,
            ..
        } = self;
        let mut items: Vec<Option<BreakdownItem<S>>> = items.into_iter().map(Some).collect();

        base.frame(
            cx,
            el_key,
            label.clone(),
            Role::Group,
            no_data,
            height,
            move || {
                let mut list = col()
                    .key(format!("{key}:list"))
                    .role(Role::List)
                    .label(label)
                    .w_full()
                    .gap(2.0);
                for line in &lines {
                    let (row_key, name, prefix) = match line.item {
                        Some(i) => {
                            let it = items[i].take().expect("each item is drawn once");
                            (format!("{key}:row:{i}"), it.label, it.prefix)
                        }
                        None => (format!("{key}:other"), other_label.clone(), None),
                    };
                    let mut amount = theme.format_value(cx, line.value);
                    if show_share {
                        amount = format!("{amount} · {}", cx.percent(line.share, 0));
                    }
                    let mut option = OptionRow::new(row_key, name)
                        .role(Role::ListItem)
                        .hint(amount);
                    if let Some(p) = prefix {
                        option = option.lead(p);
                    }
                    if let (Some(i), Some(f)) = (line.item, &on_press) {
                        let f = Rc::clone(f);
                        option = option
                            .role(Role::Link)
                            .focusable(true)
                            .on_press(move |s, a| f(s, a, i));
                    }
                    list = list.child(
                        el().w_full()
                            .child(
                                row()
                                    .absolute()
                                    .left(0.0)
                                    .top(0.0)
                                    .bottom(0.0)
                                    .right(0.0)
                                    .child(
                                        el().w(0.0)
                                            .grow(line.bar)
                                            .h_full()
                                            .radius(t.radii.small)
                                            .fill(bar_color),
                                    )
                                    .child(el().w(0.0).grow(1.0 - line.bar)),
                            )
                            .child(option.build(cx).focus_ring(t.colors.focus_ring)),
                    );
                }
                let mut body = col().w_full().gap(t.spacing.s1);
                if let Some((name, amount)) = headings {
                    body = body.child(
                        row()
                            .w_full()
                            .align(Align::Center)
                            .pad_xy(t.spacing.s2 + 2.0, 0.0)
                            .child(
                                Text::new(name)
                                    .size(TypeSize::Xs)
                                    .ink(TextInk::Muted)
                                    .build(cx)
                                    .grow(1.0),
                            )
                            .child(
                                Text::new(amount)
                                    .size(TypeSize::Xs)
                                    .ink(TextInk::Muted)
                                    .build(cx),
                            ),
                    );
                }
                body.child(list)
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_go_largest_first_and_the_rest_fold_into_one() {
        let lines = breakdown_lines(
            &[10.0, 40.0, 20.0, 5.0, 25.0],
            true,
            Some(3),
            BreakdownScale::Max,
        );
        let items: Vec<_> = lines.iter().map(|l| l.item).collect();
        assert_eq!(items, vec![Some(1), Some(4), Some(2), None]);
        assert_eq!(lines[3].value, 15.0);
        assert_eq!(lines[0].bar, 1.0);
        assert_eq!(lines[1].bar, 25.0 / 40.0);
        assert!((lines[0].share - 0.4).abs() < 1e-9);
    }

    #[test]
    fn unsorted_keeps_the_order_and_total_scale_draws_shares() {
        let lines = breakdown_lines(&[1.0, 3.0], false, None, BreakdownScale::Total);
        assert_eq!(lines[0].item, Some(0));
        assert_eq!(lines[0].bar, 0.25);
        assert_eq!(lines[1].bar, 0.75);
    }

    #[test]
    fn a_limit_at_or_over_the_count_folds_nothing_and_zeros_draw_no_bar() {
        let lines = breakdown_lines(&[0.0, 0.0], true, Some(2), BreakdownScale::Max);
        assert_eq!(lines.len(), 2);
        assert!(lines.iter().all(|l| l.bar == 0.0 && l.share == 0.0));
    }
}
