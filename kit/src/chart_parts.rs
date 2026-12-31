//! The pieces every chart is made of, for the app's own visuals too: [`ChartHeader`] (title,
//! description and an action such as a date-range picker), [`ChartStatus`] (the loading, error
//! and empty states, which keep the plot's height), [`ChartSwatch`] (the colour sample of a
//! legend or a readout) and [`ChartLegend`] (the series with their colours, each a toggle when
//! there are two or more). Every chart in the kit builds its frame, its states and its legend
//! from these, so a custom visual beside a [`LineChart`](crate::LineChart) reads as one system.

use std::collections::BTreeSet;
use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Color, Cx, El, Family, Key, Path, Point, Rect, Role, col, el, icon, path,
    row, wrap_row,
};

use crate::button::{Button, ButtonSize, ButtonVariant};
use crate::card::{CardStyle, card_frame};
use crate::choice::Tone;
use crate::containers::RollingText;
use crate::data_theme::{DataTheme, DataVariant, ValueFormat};
use crate::look::loaded_exit;
use crate::look::{Handler, Press, Pressing, hover, pressable, quick};
use crate::progress::Skeleton;
use crate::typography::{Heading, Text, TextInk, TypeSize, TypeWeight};

/// The title, the line under it and an action (a date-range picker, a menu) on top of a chart.
/// It builds nothing visible when it has none of them.
pub struct ChartHeader<S> {
    key: Key,
    title: Option<String>,
    description: Option<String>,
    action: Option<El<S>>,
}

impl<S: 'static> ChartHeader<S> {
    /// An empty header; give it a title, a description or an action.
    pub fn new(key: impl Into<Key>) -> ChartHeader<S> {
        ChartHeader {
            key: key.into(),
            title: None,
            description: None,
            action: None,
        }
    }

    /// The heading.
    pub fn title(mut self, words: impl Into<String>) -> Self {
        self.title = Some(words.into());
        self
    }

    /// The line under the heading.
    pub fn description(mut self, words: impl Into<String>) -> Self {
        self.description = Some(words.into());
        self
    }

    /// Something at the end of the header, such as a date-range picker.
    pub fn action(mut self, action: El<S>) -> Self {
        self.action = Some(action);
        self
    }

    /// Whether the header has anything to show.
    pub fn is_empty(&self) -> bool {
        self.title.is_none() && self.description.is_none() && self.action.is_none()
    }

    /// Builds the header: a heading role for the title, the description under it.
    pub fn build(self, cx: &Cx) -> El<S> {
        if self.is_empty() {
            return el().key(self.key);
        }
        let t = cx.theme();
        let key = self.key.as_str().to_string();
        let mut words = col().grow(1.0).gap(2.0);
        if let Some(title) = self.title {
            words = words.child(
                Heading::new(title)
                    .size(TypeSize::Sm)
                    .weight(TypeWeight::Semibold)
                    .build(cx)
                    .key(format!("{key}:title")),
            );
        }
        if let Some(description) = self.description {
            words = words.child(
                Text::new(description)
                    .size(TypeSize::Xs)
                    .ink(TextInk::Muted)
                    .build(cx)
                    .key(format!("{key}:description")),
            );
        }
        let mut header = row()
            .key(self.key)
            .w_full()
            .align(Align::Start)
            .gap(t.spacing.s3)
            .child(words);
        if let Some(action) = self.action {
            header = header.child(action);
        }
        header
    }
}

/// Which state a [`ChartStatus`] shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChartStatusKind {
    /// The data is on its way.
    Loading,
    /// The data could not be had.
    Error,
    /// The data came and holds nothing.
    Empty,
}

/// The loading, error and empty states of a chart, centred in its box. Loading wins over an
/// error, and an error over empty; with none of them it builds nothing. The words are the
/// app's: say what failed and what to do.
#[derive(Clone, Debug, Default)]
pub struct ChartStatus {
    key: Option<Key>,
    loading: bool,
    error: bool,
    empty: bool,
    loading_label: String,
    error_state: String,
    empty_state: String,
    height: Option<f32>,
}

impl ChartStatus {
    /// No state set.
    pub fn new(key: impl Into<Key>) -> ChartStatus {
        ChartStatus {
            key: Some(key.into()),
            ..ChartStatus::default()
        }
    }

    /// Shows the loading state: bars that pulse where the plot will be.
    pub fn loading(mut self, on: bool) -> Self {
        self.loading = on;
        self
    }

    /// Shows the error state.
    pub fn error(mut self, on: bool) -> Self {
        self.error = on;
        self
    }

    /// Shows the empty state.
    pub fn empty(mut self, on: bool) -> Self {
        self.empty = on;
        self
    }

    /// What tools hear while loading.
    pub fn loading_label(mut self, words: impl Into<String>) -> Self {
        self.loading_label = words.into();
        self
    }

    /// The error message.
    pub fn error_state(mut self, words: impl Into<String>) -> Self {
        self.error_state = words.into();
        self
    }

    /// The empty message.
    pub fn empty_state(mut self, words: impl Into<String>) -> Self {
        self.empty_state = words.into();
        self
    }

    /// Holds the state at this height, so the page does not jump when data lands.
    pub fn height(mut self, px: f32) -> Self {
        self.height = Some(px);
        self
    }

    /// The state that shows, if any.
    pub fn kind(&self) -> Option<ChartStatusKind> {
        if self.loading {
            Some(ChartStatusKind::Loading)
        } else if self.error {
            Some(ChartStatusKind::Error)
        } else if self.empty {
            Some(ChartStatusKind::Empty)
        } else {
            None
        }
    }

    /// Builds the state: a busy status drawn as a row of pulsing bars, an alert with the error,
    /// or a status with the empty message inside a dashed outline. An empty element when no
    /// state is set.
    pub fn build<S: 'static>(self, cx: &Cx) -> El<S> {
        self.build_with(cx, None)
    }

    /// [`ChartStatus::build`], with `action` (a retry button) under the error.
    pub(crate) fn build_with<S: 'static>(self, cx: &Cx, action: Option<El<S>>) -> El<S> {
        let key = self
            .key
            .clone()
            .unwrap_or_else(|| Key::from("chart:status"));
        let Some(kind) = self.kind() else {
            return el().key(key);
        };
        let t = cx.theme();
        let k = key.as_str().to_string();
        let mut body = col()
            .key(key)
            .w_full()
            .center()
            .gap(t.spacing.s2)
            .pad(t.spacing.s4);
        if let Some(h) = self.height {
            body = body.h(h);
        }
        match kind {
            ChartStatusKind::Loading => {
                // Bars of the plot's rough shape pulse where it will be.
                const SHAPE: [f32; 12] = [
                    0.45, 0.62, 0.38, 0.7, 0.55, 0.82, 0.5, 0.66, 0.42, 0.74, 0.58, 0.48,
                ];
                let tall = (self.height.unwrap_or(120.0) - t.spacing.s4 * 2.0).max(24.0);
                let mut bars = row()
                    .key(format!("{k}:skeleton"))
                    .exit(loaded_exit(t))
                    .w_full()
                    .h(tall)
                    .gap(t.spacing.s2)
                    .align(Align::End)
                    .a11y_hidden(true);
                for share in SHAPE {
                    let bar = tall * share;
                    bars = bars.child(
                        el().w(0.0)
                            .grow(1.0)
                            .h(bar)
                            .child(Skeleton::rect(bar).radius(2.0).build(cx)),
                    );
                }
                body.role(Role::Status)
                    .label(self.loading_label)
                    .busy(true)
                    .child(bars)
            }
            ChartStatusKind::Error => {
                let mut body = body
                    .role(Role::Alert)
                    .label(self.error_state.clone())
                    .child(
                        icon(Builtin::CircleAlert)
                            .size(16.0)
                            .color(t.colors.danger)
                            .el(),
                    )
                    .child(
                        Text::new(self.error_state)
                            .size(TypeSize::Sm)
                            .tone(Tone::Danger)
                            .wrap(true)
                            .build(cx),
                    );
                if let Some(a) = action {
                    body = body.child(a);
                }
                body
            }
            ChartStatusKind::Empty => {
                // A dashed outline where the plot would be, over the whole box at any size.
                let view = Rect::new(0.0, 0.0, 1000.0, 1000.0);
                let mut outline = Path::new();
                outline.move_to(Point::new(0.5, 0.5));
                outline.line_to(Point::new(999.5, 0.5));
                outline.line_to(Point::new(999.5, 999.5));
                outline.line_to(Point::new(0.5, 999.5));
                outline.close();
                body.role(Role::Status)
                    .label(self.empty_state.clone())
                    .child(
                        path(outline)
                            .view_box_stretched(view)
                            .path_round_corners(t.radii.medium)
                            .path_stroke(t.colors.line_strong, 1.0)
                            .stroke_dash([4.0, 3.0])
                            .absolute()
                            .left(0.0)
                            .top(0.0)
                            .w_full()
                            .h_full()
                            .a11y_hidden(true),
                    )
                    .child(
                        Text::new(self.empty_state)
                            .size(TypeSize::Sm)
                            .ink(TextInk::Muted)
                            .wrap(true)
                            .build(cx),
                    )
            }
        }
    }
}

/// How big a [`ChartSwatch`] is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SwatchSize {
    /// 8 px, for legends.
    #[default]
    Small,
    /// 12 px, for readouts and larger legends.
    Medium,
}

impl SwatchSize {
    /// The side in px.
    pub fn px(self) -> f32 {
        match self {
            SwatchSize::Small => 8.0,
            SwatchSize::Medium => 12.0,
        }
    }
}

/// The colour sample in legends and readouts, filled the way the chart variant fills its bars.
pub struct ChartSwatch {
    color: Color,
    size: SwatchSize,
    variant: Option<DataVariant>,
    dimmed: bool,
}

impl ChartSwatch {
    /// A swatch of `color`.
    pub fn new(color: Color) -> ChartSwatch {
        ChartSwatch {
            color,
            size: SwatchSize::Small,
            variant: None,
            dimmed: false,
        }
    }

    /// Sets the size.
    pub fn size(mut self, size: SwatchSize) -> Self {
        self.size = size;
        self
    }

    /// Fills it as this variant does, in place of the data theme's.
    pub fn variant(mut self, variant: DataVariant) -> Self {
        self.variant = Some(variant);
        self
    }

    /// Draws it faint, for a series that is hidden.
    pub fn dimmed(mut self, on: bool) -> Self {
        self.dimmed = on;
        self
    }

    /// Builds the swatch; tools do not hear it (its series is named beside it).
    pub fn build<S>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let mut theme = DataTheme::current();
        if let Some(v) = self.variant {
            theme.variant = v;
        }
        let px = self.size.px();
        let fill = theme.fill_of(t, self.color);
        let mut sw = fill
            .on(el(), 0.0)
            .size(px, px)
            .shrink(0.0)
            .radius(px * 0.3)
            .a11y_hidden(true);
        if self.dimmed {
            sw = sw.opacity(0.3);
        }
        sw
    }
}

/// One entry of a [`ChartLegend`].
#[derive(Clone, Debug, PartialEq)]
pub struct LegendEntry {
    /// The series' name.
    pub label: String,
    /// Its colour.
    pub color: Color,
    /// A value written after the name (a share, the value under the cursor).
    pub value: Option<String>,
    /// The unit written after the value, quieter (`kW`, `EUR/kWh`).
    pub unit: Option<String>,
    /// The width kept for the value, in figures: the value stands by the name and the rest of
    /// the room is after it, so a value that changes never moves what follows it. `0` fits
    /// the value.
    pub slot: usize,
}

impl LegendEntry {
    /// An entry named `label` in `color`.
    pub fn new(label: impl Into<String>, color: Color) -> LegendEntry {
        LegendEntry {
            label: label.into(),
            color,
            value: None,
            unit: None,
            slot: 0,
        }
    }

    /// Writes `value` after the name.
    pub fn value(mut self, value: impl Into<String>) -> Self {
        self.value = Some(value.into());
        self
    }

    /// Writes `unit` after the value.
    pub fn unit(mut self, unit: impl Into<String>) -> Self {
        self.unit = Some(unit.into());
        self
    }

    /// Keeps room for a value `figures` wide, the widest it can be.
    pub fn slot(mut self, figures: usize) -> Self {
        self.slot = figures;
        self
    }
}

/// The series of a chart with their colours. With [`ChartLegend::on_toggle`] each entry is a
/// quiet toggle button that hides and shows its series (pressed while shown, faded while
/// hidden); with [`ChartLegend::on_hover`] the entries report the pointer and the focus, for a
/// chart that lights the series under it. Keys: `{key}:{i}` per entry, `{key}:{i}:value` on its
/// value.
pub struct ChartLegend<S> {
    key: Key,
    entries: Vec<LegendEntry>,
    hidden: BTreeSet<usize>,
    active: Option<usize>,
    column: bool,
    series_ink: bool,
    on_toggle: Option<Handler<S, usize>>,
    on_hover: Option<Handler<S, Option<usize>>>,
}

impl<S: 'static> ChartLegend<S> {
    /// A legend of `entries`, side by side.
    pub fn new(key: impl Into<Key>, entries: impl IntoIterator<Item = LegendEntry>) -> Self {
        ChartLegend {
            key: key.into(),
            entries: entries.into_iter().collect(),
            hidden: BTreeSet::new(),
            active: None,
            column: false,
            series_ink: false,
            on_toggle: None,
            on_hover: None,
        }
    }

    /// Writes each entry's name and value in its series' colour, so the legend reads as a key
    /// of the lines beside it.
    pub fn series_ink(mut self, on: bool) -> Self {
        self.series_ink = on;
        self
    }

    /// The entries whose series are hidden.
    pub fn hidden(mut self, hidden: impl IntoIterator<Item = usize>) -> Self {
        self.hidden = hidden.into_iter().collect();
        self
    }

    /// Lights the entry at this position.
    pub fn active(mut self, idx: Option<usize>) -> Self {
        self.active = idx;
        self
    }

    /// Stacks the entries, names left and values right, as beside a pie.
    pub fn column(mut self, on: bool) -> Self {
        self.column = on;
        self
    }

    /// Makes each entry a toggle; runs with its position when pressed.
    pub fn on_toggle(mut self, f: impl Fn(&mut S, &mut Act, usize) + 'static) -> Self {
        self.on_toggle = Some(Rc::new(f));
        self
    }

    /// Runs with `Some(position)` when the pointer enters an entry and `None` when it leaves the
    /// legend.
    pub fn on_hover(mut self, f: impl Fn(&mut S, &mut Act, Option<usize>) + 'static) -> Self {
        self.on_hover = Some(Rc::new(f));
        self
    }

    /// Builds the legend: a list with an item per entry.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let key = self.key.as_str().to_string();
        let mut list = if self.column {
            col().gap(2.0)
        } else {
            wrap_row().gap(t.spacing.s3).align(Align::Center)
        }
        .key(self.key.clone())
        .role(Role::List);
        for (i, entry) in self.entries.into_iter().enumerate() {
            let hidden = self.hidden.contains(&i);
            let lit = self.active == Some(i);
            let ink = self.series_ink.then_some(entry.color);
            let value = legend_value(cx, &format!("{key}:{i}:value"), &entry, lit, ink);
            let name_ink = |e: El<S>| match ink {
                Some(c) => e.color(c),
                None => e,
            };
            let mut item = if let Some(toggle) = &self.on_toggle {
                // A quiet toggle: the swatch, the name and its value in one press target that
                // tools hear as pressed while the series shows; a hidden series' entry fades.
                let f = Rc::clone(toggle);
                let swatch = ChartSwatch::new(entry.color).build(cx);
                let mut b = row()
                    .key(format!("{key}:{i}"))
                    .role(Role::Button)
                    .label(entry.label.clone())
                    .checked(!hidden)
                    .align(Align::Center)
                    .gap(6.0)
                    .h(ButtonSize::XSmall.resolved_height(t))
                    .pad_xy(t.spacing.s2, 0.0)
                    .radius(t.radii.small)
                    .fill(if lit { hover(t) } else { Color::TRANSPARENT })
                    .hover_fill(hover(t))
                    .animate(quick(t))
                    .press(t, Press::Standard)
                    .on_press_with(move |s, a| f(s, a, i))
                    .child(swatch)
                    .child(name_ink(
                        Text::new(entry.label)
                            .size(TypeSize::Xs)
                            .weight(TypeWeight::Medium)
                            .ink(if lit { TextInk::Strong } else { TextInk::Body })
                            .build(cx)
                            .grow(if self.column { 1.0 } else { 0.0 }),
                    ));
                if let Some(v) = value {
                    b = b.child(v);
                }
                if self.column {
                    b = b.w_full();
                }
                pressable(t, b, false).opacity(if hidden { 0.4 } else { 1.0 })
            } else {
                let swatch = ChartSwatch::new(entry.color).dimmed(hidden).build(cx);
                let mut r = row()
                    .key(format!("{key}:{i}"))
                    .align(Align::Center)
                    .gap(6.0)
                    .radius(t.radii.small)
                    .label(entry.label.clone())
                    .child(swatch)
                    .child(name_ink(
                        Text::new(entry.label)
                            .size(if self.column {
                                TypeSize::Sm
                            } else {
                                TypeSize::Xs
                            })
                            .weight(if lit {
                                TypeWeight::Semibold
                            } else {
                                TypeWeight::Medium
                            })
                            .ink(if lit { TextInk::Strong } else { TextInk::Body })
                            .build(cx)
                            .grow(if self.column { 1.0 } else { 0.0 }),
                    ));
                if let Some(v) = value {
                    r = r.child(v);
                }
                if self.column {
                    r = r
                        .w_full()
                        .pad_xy(6.0, 3.0)
                        .fill(if lit { hover(t) } else { Color::TRANSPARENT })
                        .animate(quick(t));
                }
                r
            };
            if let Some(h) = &self.on_hover {
                // The keyboard lights an entry's series as the pointer does.
                let (f, g) = (Rc::clone(h), Rc::clone(h));
                item = item
                    .on_hover_with(move |s, a, over| {
                        if over {
                            f(s, a, Some(i));
                        }
                    })
                    .on_focus_change_with(move |s, a, within| {
                        g(s, a, within.then_some(i));
                    });
            }
            // A toggle is a button, so the list item is the row round it.
            list = list.child(if self.on_toggle.is_some() {
                let line = row().role(Role::ListItem).child(item);
                if self.column { line.w_full() } else { line }
            } else {
                item.role(Role::ListItem)
            });
        }
        if let Some(h) = self.on_hover {
            list = list.on_hover_with(move |s, a, over| {
                if !over {
                    h(s, a, None);
                }
            });
        }
        list
    }
}

/// What a legend entry writes after its name: its value, its figures rolling to a new one (a
/// dash while it has none), then its unit, muted, in room as wide as the widest value when the
/// entry keeps some.
fn legend_value<S: 'static>(
    cx: &Cx,
    key: &str,
    entry: &LegendEntry,
    lit: bool,
    ink: Option<Color>,
) -> Option<El<S>> {
    if entry.value.is_none() && entry.slot == 0 && entry.unit.is_none() {
        return None;
    }
    let t = cx.theme();
    let value = match &entry.value {
        Some(v) => {
            let mut roll = RollingText::new(key.to_string(), v.clone()).font_size(t.text.xs.size);
            if lit {
                roll = roll.bold();
            }
            if let Some(c) = ink {
                roll = roll.color(c);
            }
            roll.build(cx)
        }
        None => Text::new("—")
            .size(TypeSize::Xs)
            .mono(true)
            .ink(TextInk::Muted)
            .build(cx),
    };
    if entry.slot == 0 && entry.unit.is_none() {
        return Some(value);
    }
    // The value stands by its name; the room kept for a wider one is after it (and its unit),
    // so the value never reads as the next entry's.
    let mut out = row().align(Align::Center).gap(3.0).shrink(0.0).child(value);
    if entry.slot > 0 {
        // The figures of a mono face are all one width, so the slot holds the widest value.
        let unit = entry.unit.as_ref().map_or(0.0, |u| {
            let regular = t.text.weight.regular;
            let wide = cx.measure_text(u, t.text.xs.size, regular, Family::default(), None);
            wide.width.ceil() + 3.0
        });
        out = out.min_w(entry.slot as f32 * t.text.xs.size * 0.62 + 2.0 + unit);
    }
    if let Some(unit) = &entry.unit {
        out = out.child(
            Text::new(unit.clone())
                .size(TypeSize::Xs)
                .ink(TextInk::Muted)
                .build(cx),
        );
    }
    Some(out)
}

/// What every chart takes besides its data: its header, its states, the series hidden from the
/// legend, a summary for tools and the data theme it draws with.
pub(crate) struct ChartBase<S> {
    pub(crate) title: Option<String>,
    pub(crate) description: Option<String>,
    pub(crate) action: Option<El<S>>,
    pub(crate) status: ChartStatus,
    pub(crate) summary: Option<String>,
    pub(crate) data_theme: Option<DataTheme>,
    pub(crate) value_format: Option<ValueFormat>,
    pub(crate) hidden: BTreeSet<usize>,
    pub(crate) on_toggle: Option<Handler<S, usize>>,
    /// The error state's retry button: its words and what it runs.
    pub(crate) retry: Option<(String, Handler<S, ()>)>,
    pub(crate) framed: bool,
}

impl<S: 'static> Default for ChartBase<S> {
    fn default() -> Self {
        Self::framed(true)
    }
}

impl<S> ChartBase<S> {
    /// A base in a card (`true`) or bare, as the chart's own default.
    pub(crate) fn framed(framed: bool) -> Self {
        ChartBase {
            title: None,
            description: None,
            action: None,
            status: ChartStatus::default(),
            summary: None,
            data_theme: None,
            value_format: None,
            hidden: BTreeSet::new(),
            on_toggle: None,
            retry: None,
            framed,
        }
    }
}

impl<S: 'static> ChartBase<S> {
    /// The data theme the chart draws with: its own, else the provider's, with its own value
    /// format on top.
    pub(crate) fn theme(&self) -> DataTheme {
        let mut theme = self.data_theme.clone().unwrap_or_else(DataTheme::current);
        if let Some(f) = &self.value_format {
            theme.value_format = f.clone();
        }
        theme
    }

    /// Whether series `i` is hidden.
    pub(crate) fn is_hidden(&self, i: usize) -> bool {
        self.hidden.contains(&i)
    }

    /// The legend for `entries`: toggles when the chart has a toggle handler and two or more
    /// entries.
    pub(crate) fn legend(&self, key: impl Into<Key>, entries: Vec<LegendEntry>) -> ChartLegend<S> {
        let toggles = entries.len() >= 2;
        let mut legend = ChartLegend::new(key, entries).hidden(self.hidden.iter().copied());
        if toggles && let Some(f) = &self.on_toggle {
            let f = Rc::clone(f);
            legend = legend.on_toggle(move |s, a, i| f(s, a, i));
        }
        legend
    }

    /// The chart's card: the header, then `body` (with `label` and the summary as its name, in
    /// `role`: an image for a plot, a group for one whose parts are controls), or, when a state
    /// is set or there is no data, the state at `height`.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn frame(
        self,
        cx: &Cx,
        key: Key,
        label: String,
        role: Role,
        no_data: bool,
        height: f32,
        body: impl FnOnce() -> El<S>,
    ) -> El<S> {
        let t = cx.theme();
        let k = key.as_str().to_string();
        let mut header = ChartHeader::new(format!("{k}:header"));
        if let Some(title) = self.title {
            header = header.title(title);
        }
        if let Some(d) = self.description {
            header = header.description(d);
        }
        if let Some(a) = self.action {
            header = header.action(a);
        }
        let empty = self.status.empty || no_data;
        let mut status = self.status.empty(empty);
        status.key = Some(Key::from(format!("{k}:status")));
        let mut card = if self.framed {
            card_frame(t, CardStyle::Panel, col()).pad(t.spacing.s3)
        } else {
            col()
        }
        .key(key)
        .w_full()
        .gap(t.spacing.s2);
        if !header.is_empty() {
            card = card.child(header.build(cx));
        }
        if let Some(kind) = status.kind() {
            let retry = self
                .retry
                .filter(|_| kind == ChartStatusKind::Error)
                .map(|(words, f)| {
                    Button::new(format!("{k}:retry"), words)
                        .variant(ButtonVariant::Outline)
                        .size(ButtonSize::Small)
                        .on_press(move |s, a| f(s, a, ()))
                        .build(cx)
                });
            return card
                .role(Role::Group)
                .label(label)
                .child(status.height(height).build_with(cx, retry));
        }
        let name = match self.summary {
            Some(summary) => format!("{label}. {summary}"),
            None => label,
        };
        card.role(role).label(name).child(body())
    }
}

/// The builders every chart shares, written once: header, states, summary, data theme, value
/// format, and hiding series from the legend. The chart keeps a `base: ChartBase<S>`
/// field, or names the way to it.
macro_rules! chart_builders {
    () => {
        $crate::chart_parts::chart_builders!(base);
    };
    ($($base:ident).+) => {
        /// The heading above the chart.
        pub fn title(mut self, words: impl Into<String>) -> Self {
            self.$($base).+.title = Some(words.into());
            self
        }

        /// The line under the heading.
        pub fn description(mut self, words: impl Into<String>) -> Self {
            self.$($base).+.description = Some(words.into());
            self
        }

        /// Something at the end of the header, such as a date-range picker.
        pub fn header_action(mut self, action: weft::El<S>) -> Self {
            self.$($base).+.action = Some(action);
            self
        }

        /// Shows the loading state in place of the plot; `label` is what tools hear.
        pub fn loading(mut self, on: bool, label: impl Into<String>) -> Self {
            self.$($base).+.status = self.$($base).+.status.loading(on).loading_label(label);
            self
        }

        /// Shows the error state, with `message`, in place of the plot when `on`.
        pub fn error(mut self, on: bool, message: impl Into<String>) -> Self {
            self.$($base).+.status = self.$($base).+.status.error(on).error_state(message);
            self
        }

        /// What the chart says when it has no data.
        pub fn empty_state(mut self, words: impl Into<String>) -> Self {
            self.$($base).+.status = self.$($base).+.status.empty_state(words);
            self
        }

        /// What tools hear after the chart's name, such as the point the chart makes.
        pub fn summary(mut self, words: impl Into<String>) -> Self {
            self.$($base).+.summary = Some(words.into());
            self
        }

        /// Draws with this data theme in place of the provider's.
        pub fn data_theme(mut self, theme: $crate::data_theme::DataTheme) -> Self {
            self.$($base).+.data_theme = Some(theme);
            self
        }

        /// Writes values in this format in place of the data theme's.
        pub fn value_format(mut self, format: $crate::data_theme::ValueFormat) -> Self {
            self.$($base).+.value_format = Some(format);
            self
        }

        /// The series (or slices) hidden from the plot.
        pub fn hidden(mut self, hidden: impl IntoIterator<Item = usize>) -> Self {
            self.$($base).+.hidden = hidden.into_iter().collect();
            self
        }

        /// Draws the chart in its own card, or bare, to sit inside the app's card. Most charts
        /// are framed by default; the radar, funnel, candlestick and stacked bar charts are bare.
        pub fn framed(mut self, on: bool) -> Self {
            self.$($base).+.framed = on;
            self
        }

        /// Puts a button with `words` under the error state, which runs `f`: load again.
        pub fn on_retry(
            mut self,
            words: impl Into<String>,
            f: impl Fn(&mut S, &mut weft::Act) + 'static,
        ) -> Self {
            self.$($base).+.retry = Some((words.into(), std::rc::Rc::new(move |s, a, ()| f(s, a))));
            self
        }

        /// Makes each legend entry a toggle (with two or more); runs with its position.
        pub fn on_toggle(mut self, f: impl Fn(&mut S, &mut weft::Act, usize) + 'static) -> Self {
            self.$($base).+.on_toggle = Some(std::rc::Rc::new(f));
            self
        }
    };
}

pub(crate) use chart_builders;

/// Flips `i` in `hidden`: the usual body of a legend's toggle handler.
pub fn toggle_hidden(hidden: &mut BTreeSet<usize>, i: usize) {
    if !hidden.remove(&i) {
        hidden.insert(i);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_precedence_is_loading_then_error_then_empty() {
        let s = ChartStatus::new("s");
        assert_eq!(s.kind(), None);
        assert_eq!(
            s.clone().empty(true).error(true).kind(),
            Some(ChartStatusKind::Error)
        );
        assert_eq!(
            s.clone().empty(true).error(true).loading(true).kind(),
            Some(ChartStatusKind::Loading)
        );
        assert_eq!(s.empty(true).kind(), Some(ChartStatusKind::Empty));
    }

    #[test]
    fn toggling_hides_then_shows() {
        let mut h = BTreeSet::new();
        toggle_hidden(&mut h, 2);
        assert!(h.contains(&2));
        toggle_hidden(&mut h, 2);
        assert!(h.is_empty());
    }
}
