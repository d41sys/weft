//! Enterprise & pro-workflow native controls:
//! [`QueryBuilder`], [`CronBuilder`], [`Wizard`], [`CurrencyInput`], [`RichTextToolbar`],
//! [`Equalizer`], and [`PinPad`].

use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Color, Cursor, Cx, El, Family, Justify, Key, Role, TextAlign, col, el,
    icon, row, text, text_field, wrap_row,
};

use crate::choice::Tone;
use crate::look::{
    Action, Handler, held, held_surface, hover, hover_selected, hover_surface, input_font_size,
    pressable, quick, reveal_slip, selected_fill, slip_spring, tone_color, tone_tint,
};

// ---------------------------------------------------------------------------
// 1. QueryBuilder (Visual AND/OR boolean rule builder + live SQL expression)
// ---------------------------------------------------------------------------

/// Boolean combinator joining [`QueryRule`] rows in a [`QueryBuilder`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum QueryCombinator {
    /// Every rule must match (`AND`).
    #[default]
    And,
    /// Any rule may match (`OR`).
    Or,
}

impl QueryCombinator {
    /// SQL keyword form (`"AND"` / `"OR"`).
    pub fn as_str(self) -> &'static str {
        match self {
            QueryCombinator::And => "AND",
            QueryCombinator::Or => "OR",
        }
    }

    /// Toggles between `And` and `Or`.
    pub fn toggled(self) -> QueryCombinator {
        match self {
            QueryCombinator::And => QueryCombinator::Or,
            QueryCombinator::Or => QueryCombinator::And,
        }
    }
}

/// One predicate rule inside a [`QueryBuilder`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QueryRule {
    /// Field name (e.g. `"status"`, `"latency_ms"`).
    pub field: String,
    /// Comparison operator (e.g. `"="`, `">"`, `"contains"`).
    pub op: String,
    /// Value literal (e.g. `"error"`, `"8.33"`).
    pub value: String,
}

impl QueryRule {
    /// Creates a predicate rule.
    pub fn new(
        field: impl Into<String>,
        op: impl Into<String>,
        value: impl Into<String>,
    ) -> QueryRule {
        QueryRule {
            field: field.into(),
            op: op.into(),
            value: value.into(),
        }
    }
}

/// Formats a list of rules and combinator into a concise query preview string.
pub fn format_query(combinator: QueryCombinator, rules: &[QueryRule]) -> String {
    if rules.is_empty() {
        return "* (match all)".to_string();
    }
    let sep = format!(" {} ", combinator.as_str());
    rules
        .iter()
        .map(|r| format!("{} {} '{}'", r.field, r.op, r.value))
        .collect::<Vec<_>>()
        .join(&sep)
}

/// Visual boolean rule builder (Retool / Linear / Datadog style) with `AND` / `OR` toggle,
/// operator cycling, add/remove rows, and live filter expression preview.
pub struct QueryBuilder<S> {
    key: Key,
    combinator: QueryCombinator,
    rules: Vec<QueryRule>,
    on_toggle_combinator: Option<Action<S>>,
    on_cycle_op: Option<Handler<S, usize>>,
    on_remove: Option<Handler<S, usize>>,
    on_add: Option<Action<S>>,
}

impl<S: 'static> QueryBuilder<S> {
    /// Creates a query builder displaying `combinator` and `rules`.
    pub fn new(
        key: impl Into<Key>,
        combinator: QueryCombinator,
        rules: impl IntoIterator<Item = QueryRule>,
    ) -> QueryBuilder<S> {
        QueryBuilder {
            key: key.into(),
            combinator,
            rules: rules.into_iter().collect(),
            on_toggle_combinator: None,
            on_cycle_op: None,
            on_remove: None,
            on_add: None,
        }
    }

    /// Called when toggling `AND` / `OR`.
    pub fn on_toggle_combinator(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_toggle_combinator = Some(Rc::new(f));
        self
    }

    /// Called when clicking a rule's operator chip to cycle operators.
    pub fn on_cycle_op(mut self, f: impl Fn(&mut S, &mut Act, usize) + 'static) -> Self {
        self.on_cycle_op = Some(Rc::new(f));
        self
    }

    /// Called when removing rule `index`.
    pub fn on_remove(mut self, f: impl Fn(&mut S, &mut Act, usize) + 'static) -> Self {
        self.on_remove = Some(Rc::new(f));
        self
    }

    /// Called when pressing `+ Add rule`.
    pub fn on_add(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_add = Some(Rc::new(f));
        self
    }

    /// Builds the query builder element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let preview = format_query(self.combinator, &self.rules);

        let mut comb_btn = row()
            .key(format!("{}:comb", self.key))
            .role(Role::Button)
            .label("Toggle combinator")
            .h(24.0)
            .pad_xy(8.0, 0.0)
            .center()
            .radius(t.radii.small)
            .fill(tone_tint(t, Tone::Accent))
            .hover_fill(hover_surface(t, tone_tint(t, Tone::Accent)))
            .border(1.0, c.accent.with_alpha(0.45))
            .animate(quick(t))
            .child(
                text(self.combinator.as_str())
                    .family(Family::Mono)
                    .font_size(11.0)
                    .weight(t.text.weight.semibold)
                    .color(c.accent),
            );
        if let Some(cb) = self.on_toggle_combinator {
            comb_btn = comb_btn.on_press_with(move |s, a| cb(s, a));
        }

        let mut add_btn = row()
            .key(format!("{}:add", self.key))
            .role(Role::Button)
            .label("Add rule")
            .h(24.0)
            .pad_xy(8.0, 0.0)
            .gap(4.0)
            .align(Align::Center)
            .radius(t.radii.small)
            .fill(c.sunken)
            .hover_fill(hover_surface(t, c.sunken))
            .pressed_fill(held_surface(t, c.sunken))
            .border(1.0, c.line)
            .animate(quick(t))
            .child(icon(Builtin::Plus).size(11.0).color(c.text_muted).el())
            .child(
                text("Add rule")
                    .font_size(11.0)
                    .weight(t.text.weight.medium)
                    .color(c.text_strong),
            );
        if let Some(cb) = self.on_add {
            add_btn = add_btn.on_press_with(move |s, a| cb(s, a));
        }

        let header = row()
            .w_full()
            .align(Align::Center)
            .gap(8.0)
            .child(text("Match").font_size(t.text.xs.size).color(c.text_muted))
            .child(pressable(t, comb_btn, false).focus_ring(Color::TRANSPARENT))
            .child(el().grow(1.0))
            .child(pressable(t, add_btn, false).focus_ring(Color::TRANSPARENT));

        let mut list = col().w_full().gap(6.0);
        for (i, rule) in self.rules.iter().enumerate() {
            let mut op_chip = row()
                .key(format!("{}:op{i}", self.key))
                .role(Role::Button)
                .label(format!("Operator {}", rule.op))
                .h(24.0)
                .min_w(54.0)
                .pad_xy(8.0, 0.0)
                .center()
                .radius(t.radii.small)
                .fill(c.sunken)
                .hover_fill(hover_surface(t, c.sunken))
                .border(1.0, c.line)
                .animate(quick(t))
                .child(
                    text(rule.op.clone())
                        .family(Family::Mono)
                        .font_size(11.0)
                        .weight(t.text.weight.medium)
                        .color(c.accent),
                );
            if let Some(ref cb) = self.on_cycle_op {
                let f = Rc::clone(cb);
                op_chip = op_chip.on_press_with(move |s, a| f(s, a, i));
            }

            let mut rm = row()
                .key(format!("{}:rm{i}", self.key))
                .role(Role::Button)
                .label("Remove rule")
                .size(24.0, 24.0)
                .shrink(0.0)
                .center()
                .radius(t.radii.small)
                .fill(Color::TRANSPARENT)
                .hover_fill(hover(t))
                .pressed_fill(held(t))
                .animate(quick(t))
                .child(icon(Builtin::Close).size(12.0).color(c.text_muted).el());
            if let Some(ref cb) = self.on_remove {
                let f = Rc::clone(cb);
                rm = rm.on_press_with(move |s, a| f(s, a, i));
            }

            // Symmetric 5px inset around 24px controls inside 36px bordered row (inner 34px)
            let rule_row = row()
                .key(format!("{}:r{i}", self.key))
                .w_full()
                .h(36.0)
                .pad_edges(weft::Edges {
                    top: 0.0,
                    right: 5.0,
                    bottom: 0.0,
                    left: 8.0,
                })
                .gap(6.0)
                .align(Align::Center)
                .fill(c.raised)
                .border(1.0, c.line)
                .radius(t.radii.small)
                .enter(reveal_slip(-3.0))
                .child(
                    text(rule.field.clone())
                        .family(Family::Mono)
                        .font_size(input_font_size(t))
                        .weight(t.text.weight.medium)
                        .color(c.text_strong)
                        .w(84.0)
                        .shrink(0.0),
                )
                .child(pressable(t, op_chip, false).focus_ring(Color::TRANSPARENT))
                .child(
                    text(rule.value.clone())
                        .family(Family::Mono)
                        .font_size(input_font_size(t))
                        .color(c.text_body)
                        .grow(1.0),
                )
                .child(pressable(t, rm, false).focus_ring(Color::TRANSPARENT));
            list = list.child(rule_row);
        }

        let preview_bar = row()
            .w_full()
            .pad_xy(10.0, 7.0)
            .fill(c.sunken)
            .border(1.0, c.line)
            .radius(t.radii.small)
            .child(
                text(preview)
                    .family(Family::Mono)
                    .font_size(11.0)
                    .color(c.text_muted),
            );

        col()
            .key(self.key)
            .role(Role::Group)
            .label("Query builder")
            .w_full()
            .gap(8.0)
            .child(header)
            .child(list)
            .child(preview_bar)
    }
}

// ---------------------------------------------------------------------------
// 2. CronBuilder (Visual 5-field Cron schedule editor)
// ---------------------------------------------------------------------------

/// Human-readable description for common 5-field cron expressions.
pub fn describe_cron(expr: &str) -> String {
    match expr.trim() {
        "*/5 * * * *" => "Every 5 minutes".to_string(),
        "0 * * * *" => "Every hour at :00".to_string(),
        "0 9 * * *" => "Every day at 09:00".to_string(),
        "0 9 * * 1-5" => "Weekdays (Mon–Fri) at 09:00".to_string(),
        "0 0 * * 0" => "Every Sunday at midnight".to_string(),
        other => format!("Custom schedule ({other})"),
    }
}

/// Visual 5-field Cron schedule builder with segmented field tiles, quick presets,
/// and live human-readable schedule translation.
pub struct CronBuilder<S> {
    key: Key,
    expression: String,
    on_change: Option<Handler<S, String>>,
}

impl<S: 'static> CronBuilder<S> {
    /// Creates a cron builder showing `expression`.
    pub fn new(key: impl Into<Key>, expression: impl Into<String>) -> CronBuilder<S> {
        CronBuilder {
            key: key.into(),
            expression: expression.into(),
            on_change: None,
        }
    }

    /// Called when the user selects a preset schedule.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Builds the cron builder element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let parts: Vec<&str> = self.expression.split_whitespace().collect();
        let fields = ["Min", "Hour", "Day", "Month", "Weekday"];

        let mut cells = row().w_full().gap(6.0);
        for (i, label) in fields.iter().enumerate() {
            let val = parts.get(i).copied().unwrap_or("*");
            cells = cells.child(
                col()
                    .w(0.0)
                    .grow(1.0)
                    .pad_xy(6.0, 7.0)
                    .gap(2.0)
                    .align(Align::Center)
                    .fill(c.sunken)
                    .border(1.0, c.line)
                    .radius(t.radii.small)
                    .child(
                        text(val)
                            .family(Family::Mono)
                            .font_size(t.text.sm.size)
                            .weight(t.text.weight.semibold)
                            .color(c.text_strong),
                    )
                    .child(
                        text(*label)
                            .font_size(11.0)
                            .weight(t.text.weight.medium)
                            .color(c.text_muted),
                    ),
            );
        }

        let presets = [
            ("Every 5m", "*/5 * * * *"),
            ("Hourly", "0 * * * *"),
            ("Daily 9am", "0 9 * * *"),
            ("Weekdays", "0 9 * * 1-5"),
            ("Weekly", "0 0 * * 0"),
        ];
        let mut preset_row = wrap_row().w_full().gap(6.0);
        for (i, (name, expr)) in presets.into_iter().enumerate() {
            let active = self.expression.trim() == expr;
            let mut chip = row()
                .key(format!("{}:p{i}", self.key))
                .role(Role::Button)
                .label(name)
                .h(26.0)
                .pad_xy(9.0, 0.0)
                .center()
                .radius(t.radii.small)
                .fill(if active { c.accent } else { c.sunken })
                .border(1.0, if active { c.accent } else { c.line })
                .hover_fill(if active {
                    c.accent_hover
                } else {
                    hover_surface(t, c.sunken)
                })
                .pressed_fill(if active {
                    c.accent_hover
                } else {
                    held_surface(t, c.sunken)
                })
                .animate(quick(t))
                .child(
                    text(name)
                        .font_size(t.text.xs.size)
                        .weight(t.text.weight.medium)
                        .color(if active { c.on_accent } else { c.text_body }),
                );
            if let Some(ref cb) = self.on_change {
                let f = Rc::clone(cb);
                let next = expr.to_string();
                chip = chip.on_press_with(move |s, a| f(s, a, next.clone()));
            }
            preset_row = preset_row.child(pressable(t, chip, false).focus_ring(Color::TRANSPARENT));
        }

        let summary = row()
            .w_full()
            .align(Align::Center)
            .gap(6.0)
            .child(icon(Builtin::Clock).size(13.0).color(c.accent).el())
            .child(
                text(describe_cron(&self.expression))
                    .font_size(t.text.xs.size)
                    .weight(t.text.weight.medium)
                    .color(c.text_strong)
                    .grow(1.0),
            );

        col()
            .key(self.key)
            .role(Role::Group)
            .label("Cron schedule")
            .w_full()
            .gap(10.0)
            .child(cells)
            .child(summary)
            .child(preset_row)
    }
}

// ---------------------------------------------------------------------------
// 3. Wizard (Multi-step guided form shell with progress bar & transitions)
// ---------------------------------------------------------------------------

/// One step inside a [`Wizard`].
pub struct WizardStep<S> {
    /// Short step title.
    pub title: String,
    /// Step body element.
    pub body: El<S>,
}

impl<S> WizardStep<S> {
    /// Creates a wizard step with `title` and `body`.
    pub fn new(title: impl Into<String>, body: El<S>) -> WizardStep<S> {
        WizardStep {
            title: title.into(),
            body,
        }
    }
}

/// Multi-step guided workflow shell with step indicator strip, smooth progress bar,
/// animated step panel reveal, and Back / Next / Finish controls.
pub struct Wizard<S> {
    key: Key,
    steps: Vec<WizardStep<S>>,
    current: usize,
    on_step: Option<Handler<S, usize>>,
    on_finish: Option<Action<S>>,
}

impl<S: 'static> Wizard<S> {
    /// Creates a wizard with `steps` and active index `current`.
    pub fn new(
        key: impl Into<Key>,
        steps: impl IntoIterator<Item = WizardStep<S>>,
        current: usize,
    ) -> Wizard<S> {
        Wizard {
            key: key.into(),
            steps: steps.into_iter().collect(),
            current,
            on_step: None,
            on_finish: None,
        }
    }

    /// Called when moving to step `index`.
    pub fn on_step(mut self, f: impl Fn(&mut S, &mut Act, usize) + 'static) -> Self {
        self.on_step = Some(Rc::new(f));
        self
    }

    /// Called when pressing Finish on the final step.
    pub fn on_finish(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_finish = Some(Rc::new(f));
        self
    }

    /// Builds the wizard element.
    pub fn build(mut self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let total = self.steps.len().max(1);
        let cur = self.current.min(total - 1);
        let frac = (cur + 1) as f32 / total as f32;

        let mut head = row().w_full().align(Align::Center).gap(6.0);
        for (i, st) in self.steps.iter().enumerate() {
            let done = i < cur;
            let active = i == cur;
            let badge_bg = if done {
                c.success
            } else if active {
                c.accent
            } else {
                c.sunken
            };
            let mut pill = row()
                .key(format!("{}:st{i}", self.key))
                .role(Role::Button)
                .label(st.title.clone())
                .h(26.0)
                .pad_xy(8.0, 0.0)
                .gap(6.0)
                .align(Align::Center)
                .radius(t.radii.small)
                .fill(if active {
                    selected_fill(t)
                } else {
                    Color::TRANSPARENT
                })
                .hover_fill(if active { hover_selected(t) } else { hover(t) })
                .animate(quick(t))
                .child(
                    el().size(16.0, 16.0)
                        .radius(8.0)
                        .fill(badge_bg)
                        .center()
                        .child(if done {
                            icon(Builtin::Check).size(10.0).color(Color::WHITE).el()
                        } else {
                            text(format!("{}", i + 1))
                                .font_size(11.0)
                                .weight(t.text.weight.semibold)
                                .color(if active { c.on_accent } else { c.text_muted })
                        }),
                )
                .child(
                    text(st.title.clone())
                        .font_size(t.text.xs.size)
                        .weight(if active {
                            t.text.weight.semibold
                        } else {
                            t.text.weight.medium
                        })
                        .color(if active || done {
                            c.text_strong
                        } else {
                            c.text_muted
                        }),
                );
            if let Some(ref cb) = self.on_step {
                let f = Rc::clone(cb);
                pill = pill.on_press_with(move |s, a| f(s, a, i));
            }
            head = head.child(pressable(t, pill, false).focus_ring(Color::TRANSPARENT));
        }

        let bar = row()
            .w_full()
            .h(3.0)
            .radius(1.5)
            .clip()
            .fill(c.sunken)
            .child(
                el().w(0.0)
                    .grow(frac)
                    .h_full()
                    .fill(c.accent)
                    .animate(slip_spring()),
            )
            .child(el().w(0.0).grow((1.0 - frac).max(0.0)));

        let active_body = if cur < self.steps.len() {
            self.steps.swap_remove(cur).body
        } else {
            el()
        };
        let stage = col()
            .key(format!("{}:stage:{cur}", self.key))
            .w_full()
            .pad(12.0)
            .fill(c.sunken)
            .border(1.0, c.line)
            .radius(t.radii.small)
            .enter(reveal_slip(4.0))
            .child(active_body);

        let is_first = cur == 0;
        let is_last = cur + 1 >= total;
        let mut back_btn = row()
            .key(format!("{}:back", self.key))
            .role(Role::Button)
            .label("Back")
            .h(30.0)
            .pad_xy(12.0, 0.0)
            .center()
            .radius(t.radii.small)
            .fill(c.raised)
            .hover_fill(hover_surface(t, c.raised))
            .pressed_fill(held_surface(t, c.raised))
            .border(1.0, c.line)
            .animate(quick(t))
            .child(
                text("Back")
                    .font_size(t.text.xs.size)
                    .weight(t.text.weight.medium)
                    .color(c.text_strong),
            );
        if !is_first && let Some(ref cb) = self.on_step {
            let f = Rc::clone(cb);
            back_btn = back_btn.on_press_with(move |s, a| f(s, a, cur - 1));
        }

        let mut next_btn = row()
            .key(format!("{}:next", self.key))
            .role(Role::Button)
            .label(if is_last { "Finish" } else { "Next" })
            .h(30.0)
            .pad_xy(14.0, 0.0)
            .center()
            .radius(t.radii.small)
            .fill(c.accent)
            .hover_fill(c.accent_hover)
            .pressed_fill(held_surface(t, c.accent))
            .animate(quick(t))
            .child(
                text(if is_last { "Finish" } else { "Next" })
                    .font_size(t.text.xs.size)
                    .weight(t.text.weight.semibold)
                    .color(c.on_accent),
            );
        if is_last {
            if let Some(cb) = self.on_finish {
                next_btn = next_btn.on_press_with(move |s, a| cb(s, a));
            }
        } else if let Some(ref cb) = self.on_step {
            let f = Rc::clone(cb);
            next_btn = next_btn.on_press_with(move |s, a| f(s, a, cur + 1));
        }

        let footer = row()
            .w_full()
            .align(Align::Center)
            .child(
                text(format!("Step {} of {total}", cur + 1))
                    .font_size(t.text.xs.size)
                    .color(c.text_muted)
                    .grow(1.0),
            )
            .child(pressable(t, back_btn, is_first).focus_ring(Color::TRANSPARENT))
            .child(el().w(6.0))
            .child(pressable(t, next_btn, false).focus_ring(Color::TRANSPARENT));

        col()
            .key(self.key)
            .role(Role::Group)
            .label("Guided wizard")
            .w_full()
            .gap(10.0)
            .child(head)
            .child(bar)
            .child(stage)
            .child(footer)
    }
}

// ---------------------------------------------------------------------------
// 4. CurrencyInput (Formatted multi-currency money input + quick amounts)
// ---------------------------------------------------------------------------

/// Supported ISO currency codes for [`CurrencyInput`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Currency {
    /// US Dollar (`$`).
    #[default]
    Usd,
    /// Euro (`€`).
    Eur,
    /// British Pound (`£`).
    Gbp,
    /// Japanese Yen (`¥`).
    Jpy,
}

impl Currency {
    /// Currency symbol prefix.
    pub fn symbol(self) -> &'static str {
        match self {
            Currency::Usd => "$",
            Currency::Eur => "€",
            Currency::Gbp => "£",
            Currency::Jpy => "¥",
        }
    }

    /// Three-letter ISO code.
    pub fn code(self) -> &'static str {
        match self {
            Currency::Usd => "USD",
            Currency::Eur => "EUR",
            Currency::Gbp => "GBP",
            Currency::Jpy => "JPY",
        }
    }

    /// Advances to the next currency.
    pub fn next(self) -> Currency {
        match self {
            Currency::Usd => Currency::Eur,
            Currency::Eur => Currency::Gbp,
            Currency::Gbp => Currency::Jpy,
            Currency::Jpy => Currency::Usd,
        }
    }
}

/// Formats a numeric amount with thousands separators.
pub fn format_currency(currency: Currency, amount: f64) -> String {
    let decimals = if currency == Currency::Jpy { 0 } else { 2 };
    let formatted = format!("{:.*}", decimals, amount.abs());
    let (int_part, frac_part) = match formatted.split_once('.') {
        Some((i, f)) => (i, Some(f)),
        None => (formatted.as_str(), None),
    };
    let mut grouped = String::new();
    for (idx, ch) in int_part.chars().rev().enumerate() {
        if idx > 0 && idx % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(ch);
    }
    let int_grouped: String = grouped.chars().rev().collect();
    let sign = if amount < 0.0 { "-" } else { "" };
    match frac_part {
        Some(f) => format!("{sign}{}{int_grouped}.{f}", currency.symbol()),
        None => format!("{sign}{}{int_grouped}", currency.symbol()),
    }
}

/// Formatted multi-currency input with clickable currency switcher pill and quick amount chips.
pub struct CurrencyInput<S> {
    key: Key,
    label: String,
    currency: Currency,
    draft: String,
    on_change_draft: Option<Handler<S, String>>,
    on_cycle_currency: Option<Action<S>>,
    on_preset: Option<Handler<S, f64>>,
}

impl<S: 'static> CurrencyInput<S> {
    /// Creates a currency input showing `currency` and raw text `draft`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        currency: Currency,
        draft: impl Into<String>,
    ) -> CurrencyInput<S> {
        CurrencyInput {
            key: key.into(),
            label: label.into(),
            currency,
            draft: draft.into(),
            on_change_draft: None,
            on_cycle_currency: None,
            on_preset: None,
        }
    }

    /// Called when the numeric draft text changes.
    pub fn on_change_draft(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_change_draft = Some(Rc::new(f));
        self
    }

    /// Called when the user clicks the currency code pill (`USD`/`EUR`/`GBP`/`JPY`).
    pub fn on_cycle_currency(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_cycle_currency = Some(Rc::new(f));
        self
    }

    /// Called when the user clicks a quick amount chip.
    pub fn on_preset(mut self, f: impl Fn(&mut S, &mut Act, f64) + 'static) -> Self {
        self.on_preset = Some(Rc::new(f));
        self
    }

    /// Builds the currency input element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let field_key = format!("{}:field", self.key);
        let focused = cx.is_focused(&field_key);
        let parsed = self.draft.replace(',', "").parse::<f64>().unwrap_or(0.0);

        let mut field = text_field(field_key)
            .label(self.label.clone())
            .value(&self.draft)
            .placeholder("0.00")
            .grow(1.0)
            .h_full()
            .align(Align::Center)
            .font_size(input_font_size(t))
            .family(Family::Mono)
            .color(c.text_strong)
            .focus_ring(Color::TRANSPARENT);
        if let Some(cb) = self.on_change_draft {
            field = field.on_change(move |s, a, v: &str| cb(s, a, v.to_string()));
        }

        // 24px pill inside 36px bordered box (inner 34px) -> 5px symmetric top/bottom/right inset
        let mut curr_btn = row()
            .key(format!("{}:curr", self.key))
            .role(Role::Button)
            .label("Switch currency")
            .h(24.0)
            .pad_xy(8.0, 0.0)
            .center()
            .radius(t.radii.small)
            .fill(c.sunken)
            .hover_fill(hover_surface(t, c.sunken))
            .pressed_fill(held_surface(t, c.sunken))
            .border(1.0, c.line)
            .animate(quick(t))
            .child(
                text(self.currency.code())
                    .family(Family::Mono)
                    .font_size(11.0)
                    .weight(t.text.weight.semibold)
                    .color(c.text_strong),
            );
        if let Some(cb) = self.on_cycle_currency {
            curr_btn = curr_btn.on_press_with(move |s, a| cb(s, a));
        }

        let shell = row()
            .w_full()
            .h(36.0)
            .pad_edges(weft::Edges {
                top: 0.0,
                right: 5.0,
                bottom: 0.0,
                left: 10.0,
            })
            .gap(6.0)
            .align(Align::Center)
            .fill(c.raised)
            .border(1.0, if focused { c.accent } else { c.line })
            .hover_border(if focused { c.accent } else { c.line_strong })
            .radius(t.radii.medium)
            .animate(quick(t))
            .child(
                text(self.currency.symbol())
                    .family(Family::Mono)
                    .font_size(t.text.sm.size)
                    .weight(t.text.weight.semibold)
                    .color(c.text_muted),
            )
            .child(field)
            .child(pressable(t, curr_btn, false).focus_ring(Color::TRANSPARENT));

        let mut presets = row().w_full().align(Align::Center).gap(6.0);
        for amt in [25.0, 100.0, 500.0, 2500.0] {
            let mut chip = row()
                .key(format!("{}:q{}", self.key, amt as i32))
                .role(Role::Button)
                .label(format!("Set {}", amt as i32))
                .h(22.0)
                .pad_xy(7.0, 0.0)
                .center()
                .radius(t.radii.small)
                .fill(c.sunken)
                .hover_fill(hover_surface(t, c.sunken))
                .border(1.0, c.line)
                .animate(quick(t))
                .child(
                    text(format!("{}{}", self.currency.symbol(), amt as i32))
                        .family(Family::Mono)
                        .font_size(11.0)
                        .color(c.text_body),
                );
            if let Some(ref cb) = self.on_preset {
                let f = Rc::clone(cb);
                chip = chip.on_press_with(move |s, a| f(s, a, amt));
            }
            presets = presets.child(pressable(t, chip, false).focus_ring(Color::TRANSPARENT));
        }
        presets = presets.child(el().grow(1.0)).child(
            text(format_currency(self.currency, parsed))
                .family(Family::Mono)
                .font_size(t.text.xs.size)
                .weight(t.text.weight.semibold)
                .color(c.text_strong),
        );

        col()
            .key(self.key)
            .role(Role::Group)
            .label(self.label)
            .w_full()
            .gap(8.0)
            .child(shell)
            .child(presets)
    }
}

// ---------------------------------------------------------------------------
// 5. RichTextToolbar (WYSIWYG formatting bar + live preview)
// ---------------------------------------------------------------------------

/// Active inline/block formatting flags for [`RichTextToolbar`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RichFormat {
    /// Bold active.
    pub bold: bool,
    /// Italic active.
    pub italic: bool,
    /// Underline active.
    pub underline: bool,
    /// Inline monospace code active.
    pub code: bool,
    /// Heading level (`0` = paragraph, `1` = H1, `2` = H2).
    pub heading: u8,
    /// Blockquote active.
    pub quote: bool,
    /// Bullet list active.
    pub list: bool,
}

/// WYSIWYG formatting ribbon (Notion / Tiptap / Linear style) with toggleable inline &
/// block controls and a live formatted preview box.
pub struct RichTextToolbar<S> {
    key: Key,
    format: RichFormat,
    sample_text: String,
    on_toggle: Option<Handler<S, &'static str>>,
}

impl<S: 'static> RichTextToolbar<S> {
    /// Creates a rich-text toolbar reflecting `format`.
    pub fn new(key: impl Into<Key>, format: RichFormat) -> RichTextToolbar<S> {
        RichTextToolbar {
            key: key.into(),
            format,
            sample_text: "Native Metal typography with live formatting tokens.".to_string(),
            on_toggle: None,
        }
    }

    /// Sets the sample copy rendered in the live preview strip.
    pub fn sample_text(mut self, words: impl Into<String>) -> Self {
        self.sample_text = words.into();
        self
    }

    /// Called with the toggled control slug (`"bold"`, `"italic"`, `"underline"`, `"code"`,
    /// `"heading"`, `"quote"`, `"list"`).
    pub fn on_toggle(mut self, f: impl Fn(&mut S, &mut Act, &'static str) + 'static) -> Self {
        self.on_toggle = Some(Rc::new(f));
        self
    }

    /// Builds the rich-text toolbar element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let f = self.format;

        let make_btn = |slug: &'static str, lbl: &str, on: bool, glyph: Option<Builtin>| {
            let mut b = row()
                .key(format!("{}:{slug}", self.key))
                .role(Role::Button)
                .label(lbl)
                .checked(on)
                .h(26.0)
                .min_w(26.0)
                .pad_xy(7.0, 0.0)
                .center()
                .radius(t.radii.small)
                .fill(if on {
                    selected_fill(t)
                } else {
                    Color::TRANSPARENT
                })
                .hover_fill(if on { hover_selected(t) } else { hover(t) })
                .pressed_fill(held(t))
                .animate(quick(t));
            if let Some(g) = glyph {
                b = b.child(
                    icon(g)
                        .size(13.0)
                        .color(if on { c.text_strong } else { c.text_muted })
                        .el(),
                );
            } else {
                b = b.child(
                    text(lbl)
                        .font_size(11.5)
                        .weight(if slug == "bold" || on {
                            t.text.weight.semibold
                        } else {
                            t.text.weight.medium
                        })
                        .color(if on { c.text_strong } else { c.text_muted }),
                );
            }
            if let Some(ref cb) = self.on_toggle {
                let h = Rc::clone(cb);
                b = b.on_press_with(move |s, a| h(s, a, slug));
            }
            pressable(t, b, false).focus_ring(Color::TRANSPARENT)
        };

        let h_lbl = match f.heading {
            1 => "H1",
            2 => "H2",
            _ => "P",
        };
        // 26px buttons inside 34px bordered bar (inner 32px) -> exact 3px top/bottom/left/right inset
        let bar = row()
            .w_full()
            .h(34.0)
            .pad_xy(3.0, 0.0)
            .gap(2.0)
            .align(Align::Center)
            .fill(c.sunken)
            .border(1.0, c.line)
            .radius(t.radii.medium)
            .child(make_btn("heading", h_lbl, f.heading > 0, None))
            .child(el().w(1.0).h(16.0).margin_xy(3.0, 0.0).fill(c.line))
            .child(make_btn("bold", "B", f.bold, None))
            .child(make_btn("italic", "I", f.italic, None))
            .child(make_btn("underline", "U", f.underline, None))
            .child(make_btn("code", "Code", f.code, Some(Builtin::CodeXml)))
            .child(el().w(1.0).h(16.0).margin_xy(3.0, 0.0).fill(c.line))
            .child(make_btn("list", "List", f.list, Some(Builtin::ListChecks)))
            .child(make_btn("quote", "Quote", f.quote, Some(Builtin::BookOpen)));

        let font_sz = match f.heading {
            1 => t.text.lg.size,
            2 => t.text.md.size,
            _ => t.text.sm.size,
        };
        let mut preview_line = text(if f.list {
            format!("• {}", self.sample_text)
        } else {
            self.sample_text
        })
        .font_size(font_sz)
        .weight(if f.bold || f.heading > 0 {
            t.text.weight.semibold
        } else {
            t.text.weight.regular
        })
        .color(if f.code { c.accent } else { c.text_strong });
        if f.code {
            preview_line = preview_line.family(Family::Mono);
        }
        let mut preview = row()
            .w_full()
            .pad_xy(12.0, 10.0)
            .gap(10.0)
            .align(Align::Center)
            .fill(c.raised)
            .border(1.0, c.line)
            .radius(t.radii.small);
        if f.quote {
            preview = preview.child(el().w(3.0).h(22.0).radius(1.5).fill(c.accent));
        }
        preview = preview.child(preview_line.grow(1.0));

        col()
            .key(self.key)
            .role(Role::Toolbar)
            .label("Rich text formatting")
            .w_full()
            .gap(8.0)
            .child(bar)
            .child(preview)
    }
}

// ---------------------------------------------------------------------------
// 6. Equalizer (5-band pro-audio vertical dB fader bank + presets)
// ---------------------------------------------------------------------------

/// One frequency band in an [`Equalizer`].
#[derive(Clone, Debug, PartialEq)]
pub struct EqBand {
    /// Frequency label (e.g. `"60 Hz"`, `"3.6 kHz"`).
    pub freq: String,
    /// Gain in decibels (`-12.0..=12.0`).
    pub db: f32,
}

impl EqBand {
    /// Creates an EQ band clamped to `-12.0..=12.0` dB.
    pub fn new(freq: impl Into<String>, db: f32) -> EqBand {
        EqBand {
            freq: freq.into(),
            db: db.clamp(-12.0, 12.0),
        }
    }
}

/// Multi-band pro-audio vertical equalizer faders with dB readout and curve presets.
pub struct Equalizer<S> {
    key: Key,
    bands: Vec<EqBand>,
    on_set_band: Option<Handler<S, (usize, f32)>>,
    on_preset: Option<Handler<S, Vec<f32>>>,
}

impl<S: 'static> Equalizer<S> {
    /// Creates an equalizer displaying `bands`.
    pub fn new(key: impl Into<Key>, bands: impl IntoIterator<Item = EqBand>) -> Equalizer<S> {
        Equalizer {
            key: key.into(),
            bands: bands.into_iter().collect(),
            on_set_band: None,
            on_preset: None,
        }
    }

    /// Called when stepping band `index` to `db`.
    pub fn on_set_band(mut self, f: impl Fn(&mut S, &mut Act, (usize, f32)) + 'static) -> Self {
        self.on_set_band = Some(Rc::new(f));
        self
    }

    /// Called when picking an EQ curve preset.
    pub fn on_preset(mut self, f: impl Fn(&mut S, &mut Act, Vec<f32>) + 'static) -> Self {
        self.on_preset = Some(Rc::new(f));
        self
    }

    /// Builds the equalizer element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let track_h = 96.0f32;
        let levels = [12.0f32, 6.0, 0.0, -6.0, -12.0];

        let mut bank = row().w_full().justify(Justify::SpaceAround).gap(8.0);
        for (bi, band) in self.bands.iter().enumerate() {
            let norm = ((band.db + 12.0) / 24.0).clamp(0.0, 1.0);
            let thumb_y = (1.0 - norm) * (track_h - 12.0);
            let fill_top = thumb_y.min(track_h * 0.5);
            let fill_h = (thumb_y - track_h * 0.5).abs().max(2.0);

            let mut track = el()
                .w(28.0)
                .h(track_h)
                .center()
                .child(el().w(4.0).h_full().radius(2.0).fill(c.sunken))
                .child(
                    el().absolute()
                        .left(12.0)
                        .top(fill_top)
                        .w(4.0)
                        .h(fill_h)
                        .radius(2.0)
                        .fill(c.accent)
                        .animate(slip_spring()),
                )
                .child(
                    el().absolute()
                        .left(6.0)
                        .top(thumb_y)
                        .size(16.0, 12.0)
                        .radius(4.0)
                        .fill(c.raised)
                        .border(1.5, c.accent)
                        .animate(slip_spring()),
                );

            // Clickable discrete vertical snap zones for zero-friction mouse adjustment
            if let Some(ref cb) = self.on_set_band {
                let mut zones = col()
                    .absolute()
                    .left(0.0)
                    .top(0.0)
                    .size(28.0, track_h)
                    .cursor(Cursor::Pointer);
                for (li, &db_val) in levels.iter().enumerate() {
                    let f = Rc::clone(cb);
                    zones = zones.child(
                        el().key(format!("{}:b{bi}:z{li}", self.key))
                            .w_full()
                            .h(0.0)
                            .grow(1.0)
                            .on_press_with(move |s, a| f(s, a, (bi, db_val))),
                    );
                }
                track = track.child(zones);
            }

            let db_lbl = if band.db > 0.0 {
                format!("+{:.0}", band.db)
            } else {
                format!("{:.0}", band.db)
            };
            bank = bank.child(
                col()
                    .align(Align::Center)
                    .gap(5.0)
                    .child(
                        text(db_lbl)
                            .family(Family::Mono)
                            .font_size(11.0)
                            .weight(t.text.weight.semibold)
                            .color(if band.db.abs() > 0.5 {
                                c.accent
                            } else {
                                c.text_muted
                            }),
                    )
                    .child(track)
                    .child(
                        text(band.freq.clone())
                            .family(Family::Mono)
                            .font_size(11.0)
                            .color(c.text_muted),
                    ),
            );
        }

        let presets: [(&str, [f32; 5]); 4] = [
            ("Flat", [0.0, 0.0, 0.0, 0.0, 0.0]),
            ("Bass", [8.0, 5.0, 0.0, -2.0, 1.0]),
            ("Vocal", [-2.0, 1.0, 6.0, 5.0, 2.0]),
            ("Studio", [3.0, 1.0, -1.0, 3.0, 5.0]),
        ];
        let mut p_row = row().w_full().gap(6.0);
        for (i, (name, vals)) in presets.into_iter().enumerate() {
            let mut chip = row()
                .key(format!("{}:pre{i}", self.key))
                .role(Role::Button)
                .label(name)
                .h(24.0)
                .pad_xy(8.0, 0.0)
                .center()
                .radius(t.radii.small)
                .fill(c.sunken)
                .hover_fill(hover_surface(t, c.sunken))
                .pressed_fill(held_surface(t, c.sunken))
                .border(1.0, c.line)
                .animate(quick(t))
                .child(
                    text(name)
                        .font_size(t.text.xs.size)
                        .weight(t.text.weight.medium)
                        .color(c.text_body),
                );
            if let Some(ref cb) = self.on_preset {
                let f = Rc::clone(cb);
                let v = vals.to_vec();
                chip = chip.on_press_with(move |s, a| f(s, a, v.clone()));
            }
            p_row = p_row.child(pressable(t, chip, false).focus_ring(Color::TRANSPARENT));
        }

        col()
            .key(self.key)
            .role(Role::Group)
            .label("Audio equalizer")
            .w_full()
            .gap(10.0)
            .child(bank)
            .child(p_row)
    }
}

// ---------------------------------------------------------------------------
// 7. PinPad (Tactile 3x4 numeric keypad with masked PIN dots)
// ---------------------------------------------------------------------------

/// Tactile 3×4 numeric PIN keypad with masked dot display, clear, backspace, and submit.
pub struct PinPad<S> {
    key: Key,
    length: usize,
    digits: String,
    on_digit: Option<Handler<S, char>>,
    on_backspace: Option<Action<S>>,
    on_clear: Option<Action<S>>,
}

impl<S: 'static> PinPad<S> {
    /// Creates a PIN pad expecting `length` digits (default `4`) with current `digits`.
    pub fn new(key: impl Into<Key>, length: usize, digits: impl Into<String>) -> PinPad<S> {
        PinPad {
            key: key.into(),
            length: length.clamp(4, 8),
            digits: digits.into(),
            on_digit: None,
            on_backspace: None,
            on_clear: None,
        }
    }

    /// Called when pressing numeric key `0..=9`.
    pub fn on_digit(mut self, f: impl Fn(&mut S, &mut Act, char) + 'static) -> Self {
        self.on_digit = Some(Rc::new(f));
        self
    }

    /// Called when pressing Backspace.
    pub fn on_backspace(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_backspace = Some(Rc::new(f));
        self
    }

    /// Called when pressing Clear (`C`).
    pub fn on_clear(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_clear = Some(Rc::new(f));
        self
    }

    /// Builds the PIN pad element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let filled = self.digits.chars().count();

        let mut dots = row()
            .w_full()
            .justify(Justify::Center)
            .gap(10.0)
            .pad_xy(0.0, 4.0);
        for i in 0..self.length {
            let on = i < filled;
            dots = dots.child(
                el().size(10.0, 10.0)
                    .radius(5.0)
                    .fill(if on { c.accent } else { Color::TRANSPARENT })
                    .border(1.5, if on { c.accent } else { c.line_strong })
                    .animate(quick(t)),
            );
        }

        let key_btn = |id: &str, child: El<S>, lbl: &str| {
            row()
                .key(format!("{}:{id}", self.key))
                .role(Role::Button)
                .label(lbl)
                .w(0.0)
                .grow(1.0)
                .h(34.0)
                .center()
                .radius(t.radii.small)
                .fill(c.sunken)
                .hover_fill(hover_surface(t, c.sunken))
                .pressed_fill(held_surface(t, c.sunken))
                .pressed_scale(0.95)
                .border(1.0, c.line)
                .animate(quick(t))
                .child(child)
        };

        let mut grid = col().w_full().gap(6.0);
        for row_digits in [['1', '2', '3'], ['4', '5', '6'], ['7', '8', '9']] {
            let mut r = row().w_full().gap(6.0);
            for ch in row_digits {
                let mut b = key_btn(
                    &ch.to_string(),
                    text(ch.to_string())
                        .family(Family::Mono)
                        .font_size(t.text.sm.size)
                        .weight(t.text.weight.semibold)
                        .color(c.text_strong),
                    &format!("Digit {ch}"),
                );
                if let Some(ref cb) = self.on_digit {
                    let f = Rc::clone(cb);
                    b = b.on_press_with(move |s, a| f(s, a, ch));
                }
                r = r.child(pressable(t, b, false).focus_ring(Color::TRANSPARENT));
            }
            grid = grid.child(r);
        }

        let mut clear_b = key_btn(
            "clear",
            text("C")
                .font_size(t.text.xs.size)
                .weight(t.text.weight.semibold)
                .color(c.text_muted),
            "Clear PIN",
        );
        if let Some(cb) = self.on_clear {
            clear_b = clear_b.on_press_with(move |s, a| cb(s, a));
        }

        let mut zero_b = key_btn(
            "0",
            text("0")
                .family(Family::Mono)
                .font_size(t.text.sm.size)
                .weight(t.text.weight.semibold)
                .color(c.text_strong),
            "Digit 0",
        );
        if let Some(ref cb) = self.on_digit {
            let f = Rc::clone(cb);
            zero_b = zero_b.on_press_with(move |s, a| f(s, a, '0'));
        }

        let mut bs_b = key_btn(
            "bs",
            icon(Builtin::ArrowLeft).size(13.0).color(c.text_muted).el(),
            "Backspace",
        );
        if let Some(cb) = self.on_backspace {
            bs_b = bs_b.on_press_with(move |s, a| cb(s, a));
        }

        grid = grid.child(
            row()
                .w_full()
                .gap(6.0)
                .child(pressable(t, clear_b, false).focus_ring(Color::TRANSPARENT))
                .child(pressable(t, zero_b, false).focus_ring(Color::TRANSPARENT))
                .child(pressable(t, bs_b, false).focus_ring(Color::TRANSPARENT)),
        );

        let _ = (TextAlign::End, tone_color(t, Tone::Accent));

        col()
            .key(self.key)
            .role(Role::Group)
            .label("PIN keypad")
            .w_full()
            .max_w(220.0)
            .gap(8.0)
            .child(dots)
            .child(grid)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn query_formatter_joins_rules_with_combinator() {
        let rules = [
            QueryRule::new("status", "=", "500"),
            QueryRule::new("region", "=", "us-east"),
        ];
        assert_eq!(
            format_query(QueryCombinator::And, &rules),
            "status = '500' AND region = 'us-east'"
        );
        assert_eq!(format_query(QueryCombinator::Or, &[]), "* (match all)");
    }

    #[test]
    fn currency_formatter_groups_thousands_and_respects_jpy() {
        assert_eq!(format_currency(Currency::Usd, 12345.5), "$12,345.50");
        assert_eq!(format_currency(Currency::Jpy, 9800.0), "¥9,800");
        assert_eq!(Currency::Usd.next(), Currency::Eur);
    }

    #[test]
    fn cron_describer_translates_standard_presets() {
        assert_eq!(describe_cron("0 9 * * 1-5"), "Weekdays (Mon–Fri) at 09:00");
        assert_eq!(describe_cron("*/5 * * * *"), "Every 5 minutes");
    }
}
