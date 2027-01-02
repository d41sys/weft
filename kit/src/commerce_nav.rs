//! Onboarding, billing, and showcase components: [`Questionnaire`], [`FeatureMatrix`],
//! [`PaymentMethodCard`], [`TeamRoster`], and [`MarqueeStrip`].

use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Cursor, Cx, El, Family, Key, KeyEvent, Role, TextAlign, col, el, icon,
    row, text, wrap_row,
};

use crate::avatar::Avatar;
use crate::brand_marks::{Brand, BrandMark};
use crate::button::{Button, ButtonSize, ButtonVariant, IconButton};
use crate::card::{Card, CardStyle, card_frame};
use crate::choice::{Axis, Choice, Tone, key_move, reach};
use crate::divider::Divider;
use crate::look::{
    Action, Handler, Inset, Press, Pressing, Travel, collapse_exit, hover, pressable, reveal_slip,
    selection_mark, slip_spring, switch_in, tone_ink, tone_tint,
};
use crate::persona::derive_initials;
use crate::progress::ProgressBar;
use crate::tag::{Tag, TagSize};

// ---------------------------------------------------------------------------
// 2. Questionnaire (Multi-Step Interactive Survey Flow)
// ---------------------------------------------------------------------------

/// Selection mode for one step inside [`Questionnaire`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuestionKind {
    /// Only one choice can be selected at a time.
    Single,
    /// Multiple choices may be selected simultaneously.
    Multi,
}

/// One step definition in [`Questionnaire`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuestionStep {
    /// Question prompt headline.
    pub prompt: String,
    /// Supporting guidance line.
    pub hint: String,
    /// Single-select or multi-select mode.
    pub kind: QuestionKind,
    /// Available choices for this step.
    pub options: Vec<String>,
}

impl QuestionStep {
    /// Creates a questionnaire step.
    pub fn new(
        prompt: impl Into<String>,
        hint: impl Into<String>,
        kind: QuestionKind,
        options: impl IntoIterator<Item = impl Into<String>>,
    ) -> QuestionStep {
        QuestionStep {
            prompt: prompt.into(),
            hint: hint.into(),
            kind,
            options: options.into_iter().map(Into::into).collect(),
        }
    }
}

/// Computes questionnaire completion percentage (`0.0..=100.0`).
pub fn questionnaire_progress_pct(step: usize, total: usize, completed: bool) -> f32 {
    if total == 0 {
        return 100.0;
    }
    if completed {
        return 100.0;
    }
    (((step + 1).min(total) as f32) / (total as f32) * 100.0).clamp(0.0, 100.0)
}

/// Multi-step interactive survey flow with progress track and summary view.
pub struct Questionnaire<S> {
    key: Key,
    steps: Vec<QuestionStep>,
    current: usize,
    completed: bool,
    selected_options: Vec<Vec<usize>>,
    on_toggle_option: Option<Handler<S, (usize, usize)>>,
    on_step: Option<Handler<S, usize>>,
    on_finish: Option<Action<S>>,
    on_reset: Option<Action<S>>,
}

impl<S: 'static> Questionnaire<S> {
    /// Creates a questionnaire rendered at `current` step index.
    pub fn new(
        key: impl Into<Key>,
        steps: impl IntoIterator<Item = QuestionStep>,
        current: usize,
        completed: bool,
        selected_options: Vec<Vec<usize>>,
    ) -> Questionnaire<S> {
        Questionnaire {
            key: key.into(),
            steps: steps.into_iter().collect(),
            current,
            completed,
            selected_options,
            on_toggle_option: None,
            on_step: None,
            on_finish: None,
            on_reset: None,
        }
    }

    /// Called with `(step_index, option_index)` when a choice is clicked.
    pub fn on_toggle_option(
        mut self,
        f: impl Fn(&mut S, &mut weft::Act, (usize, usize)) + 'static,
    ) -> Self {
        self.on_toggle_option = Some(Rc::new(f));
        self
    }

    /// Called with the destination step index when Back or Next is pressed.
    pub fn on_step(mut self, f: impl Fn(&mut S, &mut weft::Act, usize) + 'static) -> Self {
        self.on_step = Some(Rc::new(f));
        self
    }

    /// Called when Finish is pressed on the final step.
    pub fn on_finish(mut self, f: impl Fn(&mut S, &mut weft::Act) + 'static) -> Self {
        self.on_finish = Some(Rc::new(f));
        self
    }

    /// Called when Restart is pressed on the summary view.
    pub fn on_reset(mut self, f: impl Fn(&mut S, &mut weft::Act) + 'static) -> Self {
        self.on_reset = Some(Rc::new(f));
        self
    }

    /// Builds the questionnaire element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let k = self.key.as_str().to_owned();
        let total = self.steps.len();
        if total == 0 {
            return col().key(self.key);
        }
        let step_idx = self.current.min(total - 1);
        let pct = questionnaire_progress_pct(step_idx, total, self.completed);
        let filled_frac = pct / 100.0;

        let progress_bar = ProgressBar::new(format!("{k}-progress"), "Questionnaire progress")
            .value(Some(filled_frac as f64))
            .value_text(format!("{pct:.0}%"))
            .build(cx)
            .w_full();

        let header = row()
            .w_full()
            .align(Align::Center)
            .gap(8.0)
            .child(icon(Builtin::ListChecks).size(15.0).color(c.accent).el())
            .child(
                text(if self.completed {
                    "Responses recorded".to_string()
                } else {
                    format!("Step {} of {}", step_idx + 1, total)
                })
                .font_size(t.text.sm.size)
                .weight(t.text.weight.semibold)
                .color(c.text_strong),
            )
            .child(el().grow(1.0))
            .child(
                text(format!("{pct:.0}%"))
                    .family(Family::Mono)
                    .font_size(t.text.xs.size)
                    .color(c.text_muted),
            );

        let body = if self.completed {
            let mut summary = col()
                .key(format!("{k}-summary"))
                .w_full()
                .gap(8.0)
                .enter(reveal_slip(5.0));
            for (si, st) in self.steps.iter().enumerate() {
                let chosen: Vec<&str> = self
                    .selected_options
                    .get(si)
                    .map(|indices| {
                        indices
                            .iter()
                            .filter_map(|&oi| st.options.get(oi).map(String::as_str))
                            .collect()
                    })
                    .unwrap_or_default();
                let answer = if chosen.is_empty() {
                    "Skipped".to_string()
                } else {
                    chosen.join(", ")
                };
                summary = summary.child(
                    card_frame(t, CardStyle::Sunken, row())
                        .w_full()
                        .align(Align::Center)
                        .gap(8.0)
                        .pad_xy(10.0, 8.0)
                        .child(
                            text(st.prompt.clone())
                                .font_size(t.text.sm.size)
                                .color(c.text_muted)
                                .grow(1.0)
                                .min_w(0.0),
                        )
                        .child(
                            text(answer)
                                .font_size(t.text.sm.size)
                                .weight(t.text.weight.semibold)
                                .color(c.text_strong),
                        ),
                );
            }
            if let Some(on_reset) = self.on_reset {
                let reset_btn = Button::new(format!("{k}-reset"), "Start over")
                    .variant(ButtonVariant::Secondary)
                    .size(ButtonSize::Small)
                    .icon(Builtin::RotateCcw)
                    .on_press(move |s, a| on_reset(s, a))
                    .build(cx);
                summary = summary.child(row().w_full().child(el().grow(1.0)).child(reset_btn));
            }
            summary
        } else {
            let st = &self.steps[step_idx];
            let chosen = self
                .selected_options
                .get(step_idx)
                .map(Vec::as_slice)
                .unwrap_or(&[]);

            let mut opts = col().w_full().gap(6.0);
            for (oi, opt) in st.options.iter().enumerate() {
                let is_sel = chosen.contains(&oi);
                let on_tog = self.on_toggle_option.clone();
                let mut item = Card::new()
                    .key(format!("{k}-opt-{oi}"))
                    .style(CardStyle::Sunken)
                    .selected(is_sel)
                    .pad(0.0)
                    .child(
                        row()
                            .w_full()
                            .align(Align::Center)
                            .gap(10.0)
                            .pad_xy(t.spacing.s3, 9.0)
                            .child(
                                icon(if is_sel {
                                    Builtin::CircleCheck
                                } else {
                                    Builtin::Circle
                                })
                                .size(14.0)
                                .color(if is_sel { c.accent } else { c.text_muted })
                                .el(),
                            )
                            .child(
                                text(opt.clone())
                                    .font_size(t.text.sm.size)
                                    .weight(if is_sel {
                                        t.text.weight.semibold
                                    } else {
                                        t.text.weight.regular
                                    })
                                    .color(c.text_strong),
                            ),
                    );
                if let Some(cb) = on_tog {
                    item = item.on_press(opt.clone(), move |s, a| cb(s, a, (step_idx, oi)));
                }
                opts = opts.child(item.build(cx).w_full().checked(is_sel));
            }

            let is_last = step_idx + 1 >= total;
            let mut footer = row().w_full().align(Align::Center).gap(8.0);
            if step_idx > 0 {
                let on_st = self.on_step.clone();
                let mut back = Button::new(format!("{k}-back"), "Back")
                    .variant(ButtonVariant::Secondary)
                    .size(ButtonSize::Small);
                if let Some(cb) = on_st {
                    back = back.on_press(move |s, a| cb(s, a, step_idx - 1));
                }
                footer = footer.child(back.build(cx));
            }
            footer = footer.child(el().grow(1.0));

            let next_lbl = if is_last { "Finish" } else { "Next step" };
            let mut next_btn = Button::new(format!("{k}-next"), next_lbl)
                .size(ButtonSize::Small)
                .trailing_icon(if is_last {
                    Builtin::Check
                } else {
                    Builtin::ArrowRight
                });
            if is_last {
                if let Some(cb) = self.on_finish {
                    next_btn = next_btn.on_press(move |s, a| cb(s, a));
                }
            } else if let Some(cb) = self.on_step {
                next_btn = next_btn.on_press(move |s, a| cb(s, a, step_idx + 1));
            }
            footer = footer.child(next_btn.build(cx));

            col()
                .key(format!("{k}-step-{step_idx}"))
                .w_full()
                .gap(10.0)
                .enter(reveal_slip(5.0))
                .child(
                    col()
                        .gap(3.0)
                        .child(
                            text(st.prompt.clone())
                                .font_size(t.text.md.size)
                                .weight(t.text.weight.semibold)
                                .color(c.text_strong),
                        )
                        .child(
                            text(format!(
                                "{} ({})",
                                st.hint,
                                match st.kind {
                                    QuestionKind::Single => "Select one",
                                    QuestionKind::Multi => "Select any",
                                }
                            ))
                            .font_size(t.text.xs.size)
                            .color(c.text_muted),
                        ),
                )
                .child(opts)
                .child(footer)
        };

        card_frame(t, CardStyle::Raised, col())
            .key(self.key)
            .w_full()
            .pad(t.spacing.s4)
            .gap(12.0)
            .child(header)
            .child(progress_bar)
            .child(body)
    }
}

// ---------------------------------------------------------------------------
// 3. FeatureMatrix (Multi-Tier Plan Capability Comparison Table)
// ---------------------------------------------------------------------------

/// One cell value inside [`FeatureMatrix`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MatrixCell {
    /// Feature included (check icon).
    Included,
    /// Feature unavailable (muted dash).
    Excluded,
    /// Explicit value label (e.g. `"50 GB"`, `"99.99%"`).
    Text(String),
}

/// One tier column header in [`FeatureMatrix`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MatrixTier {
    /// Plan title (e.g. `"Starter"`, `"Growth"`, `"Enterprise"`).
    pub name: String,
    /// Price line (e.g. `"$0 / mo"`).
    pub price: String,
    /// Highlights this tier as recommended.
    pub recommended: bool,
}

impl MatrixTier {
    /// Creates a plan tier column header.
    pub fn new(name: impl Into<String>, price: impl Into<String>, recommended: bool) -> MatrixTier {
        MatrixTier {
            name: name.into(),
            price: price.into(),
            recommended,
        }
    }
}

/// One feature row inside [`FeatureMatrix`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MatrixRow {
    /// Capability name.
    pub feature: String,
    /// Values aligned with the tiers slice.
    pub cells: Vec<MatrixCell>,
}

impl MatrixRow {
    /// Creates a feature comparison row.
    pub fn new(
        feature: impl Into<String>,
        cells: impl IntoIterator<Item = MatrixCell>,
    ) -> MatrixRow {
        MatrixRow {
            feature: feature.into(),
            cells: cells.into_iter().collect(),
        }
    }
}

/// The words a [`FeatureMatrix`] says, which the app gives (the kit has none of its own).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FeatureMatrixLabels {
    /// The table's name for tools ("Plan comparison").
    pub name: String,
    /// The header over the feature names ("Capability"); empty shows none.
    pub capability: String,
    /// What a [`MatrixCell::Included`] cell says to tools ("Included").
    pub included: String,
    /// What a [`MatrixCell::Excluded`] cell says to tools ("Not included").
    pub excluded: String,
}

/// Multi-tier plan capability comparison table with highlighted recommended column.
pub struct FeatureMatrix<S> {
    key: Key,
    labels: FeatureMatrixLabels,
    tiers: Vec<MatrixTier>,
    rows: Vec<MatrixRow>,
    selected_tier: usize,
    on_select_tier: Option<Handler<S, usize>>,
}

impl<S: 'static> FeatureMatrix<S> {
    /// Creates a feature matrix table saying `labels`.
    pub fn new(
        key: impl Into<Key>,
        labels: FeatureMatrixLabels,
        tiers: impl IntoIterator<Item = MatrixTier>,
        rows: impl IntoIterator<Item = MatrixRow>,
        selected_tier: usize,
    ) -> FeatureMatrix<S> {
        FeatureMatrix {
            key: key.into(),
            labels,
            tiers: tiers.into_iter().collect(),
            rows: rows.into_iter().collect(),
            selected_tier,
            on_select_tier: None,
        }
    }

    /// Called when the user selects a tier header column.
    pub fn on_select_tier(mut self, f: impl Fn(&mut S, &mut weft::Act, usize) + 'static) -> Self {
        self.on_select_tier = Some(Rc::new(f));
        self
    }

    /// Builds the feature comparison matrix. Each plan is one column, header to last row: the
    /// pointer over any of its cells tints the whole column, and the highlighted plan wears a
    /// mark that slides to the column chosen next. Tools read it as a grid: the plan headers
    /// (which take the focus and the press) and the feature names head the columns and rows of
    /// the value cells.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let k = self.key.as_str().to_owned();
        let l = self.labels;
        let pad = t.spacing.s2;
        // Every row has one height, so the columns line up and the rules behind them span the
        // table. The heights follow the text size: a header holds the plan's name and price, a
        // row a feature name of up to two lines (44 px at the default size).
        let head_h = (t.text.sm.line + t.text.xs.line + 2.0 + 2.0 * pad).max(56.0);
        let row_h = (2.0 * t.text.sm.line + 2.0 * t.spacing.s1).max(44.0);
        // Concentric with the card: its radius less the inset.
        let col_radius = Inset::at(t.radii.large, pad).radius;

        let mut rules = col()
            .absolute()
            .left(0.0)
            .right(0.0)
            .top(pad)
            .bottom(pad)
            .a11y_hidden(true)
            .child(el().h(head_h));
        let mut corner = row()
            .h(head_h)
            .align(Align::Center)
            .pad_xy(t.spacing.s3, 0.0);
        if !l.capability.is_empty() {
            corner = corner
                .role(Role::ColumnHeader)
                .a11y_row_index(0)
                .a11y_column_index(0)
                .child(
                    text(l.capability)
                        .font_size(t.text.xs.size)
                        .weight(t.text.weight.semibold)
                        .color(c.text_muted),
                );
        }
        let mut features = col().w(0.0).grow(1.6).min_w(0.0).child(corner);
        for (ri, row_item) in self.rows.iter().enumerate() {
            rules = rules.child(
                el().h(row_h)
                    .w_full()
                    .child(Divider::horizontal().build(cx)),
            );
            features = features.child(
                row()
                    .role(Role::RowHeader)
                    .a11y_row_index(ri + 1)
                    .a11y_column_index(0)
                    .h(row_h)
                    .align(Align::Center)
                    .pad_xy(t.spacing.s3, 0.0)
                    .child(
                        text(row_item.feature.clone())
                            .font_size(t.text.sm.size)
                            .color(c.text_strong)
                            .max_lines(2),
                    ),
            );
        }

        let mut table = row()
            .role(Role::Grid)
            .label(l.name)
            .a11y_grid(self.rows.len() + 1, self.tiers.len() + 1)
            .w_full()
            .pad(pad)
            .align(Align::Stretch)
            .child(rules)
            .child(features);

        for (ti, tier) in self.tiers.iter().enumerate() {
            let active = ti == self.selected_tier;
            // The whole column is the pointer's target, so hovering any cell tints all of it;
            // the header alone takes the focus and is what tools press.
            let mut column = col()
                .w(0.0)
                .grow(1.0)
                .min_w(0.0)
                .radius(col_radius)
                .hover_fill(hover(t))
                .cursor(Cursor::Pointer)
                .press(t, Press::Card);
            if active {
                column = column.child(selection_mark(
                    format!("{k}:mark"),
                    el().absolute()
                        .left(0.0)
                        .right(0.0)
                        .top(0.0)
                        .bottom(0.0)
                        .radius(col_radius)
                        .fill(tone_tint(t, Tone::Accent))
                        .border(1.0, c.accent.with_alpha(0.45))
                        .a11y_hidden(true),
                ));
            }
            let mut name = row().align(Align::Center).gap(4.0).child(
                text(tier.name.clone())
                    .font_size(t.text.sm.size)
                    .weight(t.text.weight.semibold)
                    .color(if active {
                        tone_ink(t, Tone::Accent)
                    } else {
                        c.text_strong
                    })
                    .max_lines(1),
            );
            if tier.recommended {
                name = name.child(icon(Builtin::Sparkle).size(12.0).color(c.accent).el());
            }
            let mut header = col()
                .key(format!("{k}-tier-{ti}"))
                .role(Role::ColumnHeader)
                .label(tier.name.clone())
                .describe(tier.price.clone())
                .selected(active)
                .a11y_row_index(0)
                .a11y_column_index(ti + 1)
                .h(head_h)
                .w_full()
                .radius(col_radius)
                .center()
                .gap(2.0)
                .child(name)
                .child(
                    text(tier.price.clone())
                        .font_size(t.text.xs.size)
                        .tabular_nums()
                        .color(c.text_muted)
                        .max_lines(1),
                );
            if let Some(cb) = self.on_select_tier.clone() {
                header = header.on_press_with(move |s, a| cb(s, a, ti));
            }
            column = column.child(pressable(t, header, false));
            for (ri, row_item) in self.rows.iter().enumerate() {
                let cell = row()
                    .role(Role::Cell)
                    .a11y_row_index(ri + 1)
                    .a11y_column_index(ti + 1)
                    .h(row_h)
                    .w_full()
                    .center();
                column = column.child(match row_item.cells.get(ti) {
                    Some(MatrixCell::Included) => cell.label(l.included.clone()).child(
                        icon(Builtin::Check)
                            .size(16.0)
                            .color(if active { c.accent } else { c.success })
                            .el(),
                    ),
                    Some(MatrixCell::Text(val)) => cell.child(
                        text(val.clone())
                            .font_size(t.text.sm.size)
                            .tabular_nums()
                            .weight(if active {
                                t.text.weight.semibold
                            } else {
                                t.text.weight.regular
                            })
                            .color(if active { c.text_strong } else { c.text_body })
                            .max_lines(1),
                    ),
                    Some(MatrixCell::Excluded) | None => cell
                        .label(l.excluded.clone())
                        .child(icon(Builtin::Minus).size(14.0).color(c.text_muted).el()),
                });
            }
            if let Some(cb) = self.on_select_tier.clone() {
                column = column.on_press_with(move |s, a| cb(s, a, ti));
            }
            table = table.child(column);
        }

        if !self.tiers.is_empty() {
            let choices: Vec<Choice> = self
                .tiers
                .iter()
                .map(|tier| Choice::new(tier.name.clone()))
                .collect();
            let from = (0..self.tiers.len())
                .find(|i| cx.is_focused(&format!("{k}-tier-{i}")))
                .unwrap_or(self.selected_tier.min(self.tiers.len() - 1));
            let on_sel = self.on_select_tier;
            let k_nav = k.clone();
            table = table.on_key_with(move |s, a: &mut Act, ev: &KeyEvent| {
                let Some(mv) = key_move(ev, Axis::Horizontal, a.rtl()) else {
                    return false;
                };
                let Some(to) = reach(&choices, Some(from), mv) else {
                    return false;
                };
                if let Some(cb) = &on_sel {
                    cb(s, a, to);
                }
                a.focus(format!("{k_nav}-tier-{to}"));
                true
            });
        }

        card_frame(t, CardStyle::Raised, col())
            .key(self.key)
            .w_full()
            .child(table)
    }
}

// ---------------------------------------------------------------------------
// 4. PaymentMethodCard (Saved Cards & Billing Wallet Selector)
// ---------------------------------------------------------------------------

/// One saved payment card in [`PaymentMethodCard`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SavedCard {
    /// Stable payment method identifier.
    pub id: String,
    /// Card network label (e.g. `"Visa"`, `"Mastercard"`, `"Amex"`).
    pub brand: String,
    /// Last four digits (e.g. `"4242"`).
    pub last4: String,
    /// Expiration string (e.g. `"08/28"`).
    pub expiry: String,
    /// Cardholder or billing department label.
    pub holder: String,
    /// The network's mark, drawn on a card chip in place of the `brand` words.
    pub mark: Option<Brand>,
}

impl SavedCard {
    /// Creates a saved card entry.
    pub fn new(
        id: impl Into<String>,
        brand: impl Into<String>,
        last4: impl Into<String>,
        expiry: impl Into<String>,
        holder: impl Into<String>,
    ) -> SavedCard {
        SavedCard {
            id: id.into(),
            brand: brand.into(),
            last4: last4.into(),
            expiry: expiry.into(),
            holder: holder.into(),
            mark: None,
        }
    }

    /// Draws `brand`'s mark for the card; `brand` (the words) still names it for assistive
    /// tools.
    pub fn mark(mut self, brand: Brand) -> Self {
        self.mark = Some(brand);
        self
    }
}

/// A payment brand's mark on a small card-shaped chip, sized so a wordmark and a square mark
/// look the same weight.
pub fn card_chip<S>(cx: &Cx, brand: Brand) -> El<S> {
    let t = cx.theme();
    let (vw, vh) = brand.icon().view_size();
    // As wide as the chip's 34 px inside allows, no taller than 16 px, and never so thin a
    // wide wordmark (Discover) cannot be read; 6 px of Discover still fits the 38 px within
    // the border.
    let height = (34.0 * vh / vw).clamp(6.0, 16.0).round();
    el().size(40.0, 26.0)
        .shrink(0.0)
        .center()
        .radius(t.radii.small)
        .fill(t.colors.raised)
        .border(1.0, t.colors.line)
        .child(BrandMark::new(brand, "").height(height).build(cx))
}

/// Formats a masked card number using the card's last 4 digits.
pub fn mask_card_last4(last4: &str) -> String {
    format!("•••• •••• •••• {last4}")
}

/// Saved payment methods selector with default-card state and inline add-card action.
pub struct PaymentMethodCard<S> {
    key: Key,
    cards: Vec<SavedCard>,
    default_id: String,
    adding: bool,
    on_select: Option<Handler<S, String>>,
    add_note: Option<(String, String)>,
    on_toggle_add: Option<Action<S>>,
}

impl<S: 'static> PaymentMethodCard<S> {
    /// Creates a payment methods card with `default_id` marked as primary.
    pub fn new(
        key: impl Into<Key>,
        cards: impl IntoIterator<Item = SavedCard>,
        default_id: impl Into<String>,
        adding: bool,
    ) -> PaymentMethodCard<S> {
        PaymentMethodCard {
            key: key.into(),
            cards: cards.into_iter().collect(),
            default_id: default_id.into(),
            adding,
            on_select: None,
            add_note: None,
            on_toggle_add: None,
        }
    }

    /// Called with the selected card `id`.
    pub fn on_select(mut self, f: impl Fn(&mut S, &mut weft::Act, String) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Called when the user toggles the inline add-card drawer.
    pub fn on_toggle_add(mut self, f: impl Fn(&mut S, &mut weft::Act) + 'static) -> Self {
        self.on_toggle_add = Some(Rc::new(f));
        self
    }

    /// The words of the panel that opens under the cards while a card is being added. Without
    /// them no panel opens.
    pub fn add_note(mut self, title: impl Into<String>, detail: impl Into<String>) -> Self {
        self.add_note = Some((title.into(), detail.into()));
        self
    }

    /// Builds the payment method selector element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let k = self.key.as_str().to_owned();

        let mut header = row()
            .w_full()
            .align(Align::Center)
            .gap(8.0)
            .child(icon(Builtin::KeyRound).size(15.0).color(c.accent).el())
            .child(
                text("Payment methods")
                    .font_size(t.text.sm.size)
                    .weight(t.text.weight.semibold)
                    .color(c.text_strong),
            )
            .child(el().grow(1.0));

        if let Some(on_add) = self.on_toggle_add {
            let lbl = if self.adding { "Close" } else { "Add card" };
            let btn = Button::new(format!("{k}-add"), lbl)
                .variant(ButtonVariant::Secondary)
                .size(ButtonSize::XSmall)
                .icon(if self.adding {
                    Builtin::Close
                } else {
                    Builtin::Plus
                })
                .on_press(move |s, a| on_add(s, a))
                .build(cx);
            header = header.child(btn);
        }

        let card_ids: Vec<String> = self.cards.iter().map(|card| card.id.clone()).collect();
        let card_choices: Vec<Choice> = self
            .cards
            .iter()
            .map(|card| Choice::new(format!("{} {}", card.brand, card.last4)))
            .collect();
        let default_idx = card_ids.iter().position(|id| id == &self.default_id);

        let mut list = col()
            .key(format!("{k}-group"))
            .role(Role::RadioGroup)
            .label("Payment methods")
            .w_full()
            .gap(8.0);
        for card in self.cards {
            let is_default = card.id == self.default_id;
            let card_id = card.id.clone();
            let on_sel = self.on_select.clone();
            let mut row_el = row()
                .w_full()
                .align(Align::Center)
                .gap(10.0)
                .pad_xy(t.spacing.s3, 10.0)
                .child(
                    icon(if is_default {
                        Builtin::CircleCheck
                    } else {
                        Builtin::Circle
                    })
                    .size(15.0)
                    .color(if is_default { c.accent } else { c.text_muted })
                    .el(),
                )
                .child(match card.mark {
                    Some(brand) => card_chip(cx, brand),
                    None => Tag::new(card.brand.clone()).build(cx),
                })
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(2.0)
                        .child(
                            text(mask_card_last4(&card.last4))
                                .family(Family::Mono)
                                .font_size(t.text.sm.size)
                                .weight(t.text.weight.medium)
                                .color(c.text_strong),
                        )
                        .child(
                            text(format!("{}  Expires {}", card.holder, card.expiry))
                                .font_size(t.text.xs.size)
                                .color(c.text_muted),
                        ),
                );
            if is_default {
                row_el = row_el.child(Tag::new("Default").tone(Tone::Accent).build(cx));
            }
            let label = format!("{} ending in {}", card.brand, card.last4);
            let mut item = Card::new()
                .key(format!("{k}-card-{}", card.id))
                .style(CardStyle::Sunken)
                .selected(is_default)
                .pad(0.0)
                .child(row_el);
            if let Some(cb) = on_sel {
                item = item.on_press(label.clone(), move |s, a| cb(s, a, card_id.clone()));
            }
            list = list.child(
                item.build(cx)
                    .w_full()
                    .role(Role::Radio)
                    .label(label)
                    .checked(is_default),
            );
        }

        if !card_ids.is_empty() {
            let card_keys: Vec<String> =
                card_ids.iter().map(|id| format!("{k}-card-{id}")).collect();
            let from = (0..card_keys.len())
                .find(|&i| cx.is_focused(&card_keys[i]))
                .or(default_idx);
            let on_sel = self.on_select;
            list = list.on_key_with(move |s, a: &mut Act, ev: &KeyEvent| {
                let Some(mv) = key_move(ev, Axis::Both, a.rtl()) else {
                    return false;
                };
                let Some(to) = reach(&card_choices, from, mv) else {
                    return false;
                };
                if let Some(cb) = &on_sel {
                    cb(s, a, card_ids[to].clone());
                }
                a.focus(card_keys[to].clone());
                true
            });
        }

        let mut root = card_frame(t, CardStyle::Raised, col())
            .key(self.key)
            .w_full()
            .pad(t.spacing.s4)
            .gap(12.0)
            .child(header)
            .child(list);

        if self.adding
            && let Some((title, detail)) = self.add_note
        {
            root = root.child(
                card_frame(t, CardStyle::Sunken, col())
                    .key(format!("{k}-add-panel"))
                    .w_full()
                    .pad_xy(12.0, 10.0)
                    .gap(4.0)
                    .enter(reveal_slip(4.0))
                    .exit(collapse_exit(t))
                    .child(
                        text(title)
                            .font_size(t.text.sm.size)
                            .weight(t.text.weight.semibold)
                            .color(c.text_strong),
                    )
                    .child(text(detail).font_size(t.text.xs.size).color(c.text_muted)),
            );
        }

        root
    }
}

// ---------------------------------------------------------------------------
// 5. TeamRoster (Interactive Role-Filterable Team Directory)
// ---------------------------------------------------------------------------

/// Department or functional role for [`TeamRoster`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TeamRole {
    /// Core engineering and systems.
    Engineering,
    /// Product design and design systems.
    Design,
    /// Operations and release reliability.
    Operations,
}

impl TeamRole {
    /// All team roles.
    pub const ALL: [TeamRole; 3] = [
        TeamRole::Engineering,
        TeamRole::Design,
        TeamRole::Operations,
    ];

    /// Display label.
    pub fn label(self) -> &'static str {
        match self {
            TeamRole::Engineering => "Engineering",
            TeamRole::Design => "Design",
            TeamRole::Operations => "Operations",
        }
    }

    /// Stable key slug.
    pub fn slug(self) -> &'static str {
        match self {
            TeamRole::Engineering => "eng",
            TeamRole::Design => "des",
            TeamRole::Operations => "ops",
        }
    }

    /// Semantic tone for the role badge.
    pub fn tone(self) -> Tone {
        match self {
            TeamRole::Engineering => Tone::Accent,
            TeamRole::Design => Tone::Success,
            TeamRole::Operations => Tone::Warning,
        }
    }
}

/// One person listed inside [`TeamRoster`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TeamMember {
    /// Stable member id.
    pub id: String,
    /// Full name.
    pub name: String,
    /// Job title or focus area.
    pub title: String,
    /// Functional group.
    pub role: TeamRole,
    /// Whether the member is currently online.
    pub online: bool,
    /// Timezone label (e.g. `"UTC-8"`).
    pub timezone: String,
}

impl TeamMember {
    /// Creates a team directory member.
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        title: impl Into<String>,
        role: TeamRole,
        online: bool,
        timezone: impl Into<String>,
    ) -> TeamMember {
        TeamMember {
            id: id.into(),
            name: name.into(),
            title: title.into(),
            role,
            online,
            timezone: timezone.into(),
        }
    }
}

/// Filters `members` by optional [`TeamRole`].
pub fn filter_team_members(members: &[TeamMember], role: Option<TeamRole>) -> Vec<&TeamMember> {
    members
        .iter()
        .filter(|m| role.is_none_or(|r| m.role == r))
        .collect()
}

/// Role-filterable team roster with initials avatars, live online dots, and selection state.
pub struct TeamRoster<S> {
    key: Key,
    members: Vec<TeamMember>,
    filter: Option<TeamRole>,
    selected_id: Option<String>,
    on_filter: Option<Handler<S, Option<TeamRole>>>,
    on_select: Option<Handler<S, String>>,
}

impl<S: 'static> TeamRoster<S> {
    /// Creates a team roster widget.
    pub fn new(
        key: impl Into<Key>,
        members: impl IntoIterator<Item = TeamMember>,
        filter: Option<TeamRole>,
    ) -> TeamRoster<S> {
        TeamRoster {
            key: key.into(),
            members: members.into_iter().collect(),
            filter,
            selected_id: None,
            on_filter: None,
            on_select: None,
        }
    }

    /// Highlights the currently selected member id.
    pub fn selected(mut self, id: Option<String>) -> Self {
        self.selected_id = id;
        self
    }

    /// Called when a role filter chip is pressed.
    pub fn on_filter(
        mut self,
        f: impl Fn(&mut S, &mut weft::Act, Option<TeamRole>) + 'static,
    ) -> Self {
        self.on_filter = Some(Rc::new(f));
        self
    }

    /// Called with the selected member `id`.
    pub fn on_select(mut self, f: impl Fn(&mut S, &mut weft::Act, String) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Builds the team roster element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let k = self.key.as_str().to_owned();

        let online_count = self.members.iter().filter(|m| m.online).count();

        let mut filter_row = wrap_row().w_full().gap(6.0);
        let all_active = self.filter.is_none();
        let mut all_chip = Tag::new(format!("All ({})", self.members.len()))
            .key(format!("{k}-role-all"))
            .size(TagSize::Medium)
            .selected(all_active);
        if let Some(cb) = self.on_filter.clone() {
            all_chip = all_chip.on_press(move |s, a| cb(s, a, None));
        }
        filter_row = filter_row.child(all_chip.build(cx).label("All roles"));

        for role in TeamRole::ALL {
            let active = self.filter == Some(role);
            let on_flt = self.on_filter.clone();
            let mut chip = Tag::new(role.label())
                .key(format!("{k}-role-{}", role.slug()))
                .size(TagSize::Medium)
                .selected(active);
            if let Some(cb) = on_flt {
                chip = chip.on_press(move |s, a| cb(s, a, Some(role)));
            }
            filter_row = filter_row.child(chip.build(cx));
        }

        let visible = filter_team_members(&self.members, self.filter);
        let mut rows = col().w_full().gap(6.0);
        for m in visible {
            let is_sel = self.selected_id.as_deref() == Some(m.id.as_str());
            let role_tone = m.role.tone();
            let id_c = m.id.clone();
            let on_sel = self.on_select.clone();

            let avatar = Avatar::new(m.name.clone(), derive_initials(&m.name))
                .size(32.0)
                .tone(role_tone)
                .status(
                    if m.online {
                        Tone::Success
                    } else {
                        Tone::Neutral
                    },
                    if m.online { "Online" } else { "Offline" },
                )
                .build(cx);

            let mut item = Card::new()
                .key(format!("{k}-member-{}", m.id))
                .style(CardStyle::Sunken)
                .selected(is_sel)
                .pad(0.0)
                .child(
                    row()
                        .w_full()
                        .align(Align::Center)
                        .gap(10.0)
                        .pad_xy(10.0, t.spacing.s2)
                        .child(avatar)
                        .child(
                            col()
                                .grow(1.0)
                                .min_w(0.0)
                                .gap(2.0)
                                .child(
                                    text(m.name.clone())
                                        .font_size(t.text.sm.size)
                                        .weight(t.text.weight.semibold)
                                        .color(c.text_strong),
                                )
                                .child(
                                    text(m.title.clone())
                                        .font_size(t.text.xs.size)
                                        .color(c.text_muted),
                                ),
                        )
                        .child(Tag::new(m.role.label()).tone(role_tone).build(cx))
                        .child(
                            text(m.timezone.clone())
                                .w(48.0)
                                .shrink(0.0)
                                .text_align(TextAlign::End)
                                .family(Family::Mono)
                                .font_size(t.text.xs.size)
                                .color(c.text_muted),
                        ),
                );
            if let Some(cb) = on_sel {
                item = item.on_press(m.name.clone(), move |s, a| cb(s, a, id_c.clone()));
            }
            rows = rows.child(item.build(cx).w_full().selected(is_sel));
        }

        card_frame(t, CardStyle::Raised, col())
            .key(self.key)
            .w_full()
            .pad(t.spacing.s4)
            .gap(10.0)
            .child(
                row()
                    .w_full()
                    .align(Align::Center)
                    .gap(8.0)
                    .child(
                        text("Workspace directory")
                            .font_size(t.text.sm.size)
                            .weight(t.text.weight.semibold)
                            .color(c.text_strong),
                    )
                    .child(el().grow(1.0))
                    .child(
                        text(format!("{online_count} online"))
                            .font_size(t.text.xs.size)
                            .color(tone_ink(t, Tone::Success)),
                    ),
            )
            .child(filter_row)
            .child(rows)
    }
}

// ---------------------------------------------------------------------------
// 6. MarqueeStrip (Interactive Showcase Card Strip at 0 Hz Idle CPU)
// ---------------------------------------------------------------------------

/// One showcase card inside [`MarqueeStrip`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MarqueeItem {
    /// Short category label.
    pub category: String,
    /// Card headline.
    pub title: String,
    /// Highlight metric or value.
    pub metric: String,
    /// Leading vector icon.
    pub icon: Builtin,
}

impl MarqueeItem {
    /// Creates a showcase strip card.
    pub fn new(
        category: impl Into<String>,
        title: impl Into<String>,
        metric: impl Into<String>,
        icon: Builtin,
    ) -> MarqueeItem {
        MarqueeItem {
            category: category.into(),
            title: title.into(),
            metric: metric.into(),
            icon,
        }
    }
}

/// Interactive horizontal showcase strip
/// with smooth spring step controls and `0 Hz` idle CPU.
pub struct MarqueeStrip<S> {
    key: Key,
    items: Vec<MarqueeItem>,
    offset: usize,
    visible_count: usize,
    on_shift: Option<Handler<S, usize>>,
    on_select: Option<Handler<S, usize>>,
}

impl<S: 'static> MarqueeStrip<S> {
    /// Creates a marquee showcase strip starting at `offset`.
    pub fn new(
        key: impl Into<Key>,
        items: impl IntoIterator<Item = MarqueeItem>,
        offset: usize,
    ) -> MarqueeStrip<S> {
        MarqueeStrip {
            key: key.into(),
            items: items.into_iter().collect(),
            offset,
            visible_count: 3,
            on_shift: None,
            on_select: None,
        }
    }

    /// Sets how many cards are shown simultaneously in the viewport (default `3`).
    pub fn visible_count(mut self, count: usize) -> Self {
        self.visible_count = count.clamp(1, 5);
        self
    }

    /// Called with the new starting `offset` when left/right step buttons are clicked.
    pub fn on_shift(mut self, f: impl Fn(&mut S, &mut weft::Act, usize) + 'static) -> Self {
        self.on_shift = Some(Rc::new(f));
        self
    }

    /// Called with the clicked card's index in `items`.
    pub fn on_select(mut self, f: impl Fn(&mut S, &mut weft::Act, usize) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Builds the marquee showcase strip.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let k = self.key.as_str().to_owned();
        let total = self.items.len();
        if total == 0 {
            return col().key(self.key);
        }
        let start = self.offset % total;
        let prev_off = (start + total - 1) % total;
        let next_off = (start + 1) % total;
        let count = self.visible_count.min(total);

        let nav_btn = |slug: &str, ic: Builtin, target: usize, lbl: &str| {
            let on_sh = self.on_shift.clone();
            let mut b = IconButton::new(format!("{k}-{slug}"), lbl, ic)
                .variant(ButtonVariant::Outline)
                .size(ButtonSize::Compact)
                .disabled(total <= 1);
            if let Some(cb) = on_sh {
                b = b.on_press(move |s, a| cb(s, a, target));
            }
            b.build(cx)
        };

        let header = row()
            .w_full()
            .align(Align::Center)
            .gap(8.0)
            .child(
                text("Live benchmarks")
                    .font_size(t.text.sm.size)
                    .weight(t.text.weight.semibold)
                    .color(c.text_strong),
            )
            .child(
                text(format!("Window {} / {}", start + 1, total))
                    .family(Family::Mono)
                    .font_size(t.text.xs.size)
                    .color(c.text_muted),
            )
            .child(el().grow(1.0))
            .child(nav_btn(
                "left",
                Builtin::ChevronLeft,
                prev_off,
                "Shift left",
            ))
            .child(nav_btn(
                "right",
                Builtin::ChevronRight,
                next_off,
                "Shift right",
            ));

        // One strip for every window: the cards that stay slide to their new slots, the one
        // that leaves fades where it was, and the one that comes in slips in from its side.
        let mut strip = row().key(format!("{k}-strip")).w_full().gap(10.0);

        for slot in 0..count {
            let idx = (start + slot) % total;
            let item = &self.items[idx];
            let is_lead = slot == 0;
            let on_sel = self.on_select.clone();
            let style = if is_lead {
                CardStyle::Tone(Tone::Accent)
            } else {
                CardStyle::Sunken
            };
            let mut card = Card::new()
                .key(format!("{k}-card-{idx}"))
                .style(style)
                .pad(t.spacing.s3)
                .child(
                    row()
                        .w_full()
                        .align(Align::Center)
                        .gap(6.0)
                        .child(icon(item.icon).size(14.0).color(c.accent).el())
                        .child(
                            text(item.category.clone())
                                .font_size(t.text.xs.size)
                                .color(c.text_muted),
                        ),
                )
                .child(
                    text(item.title.clone())
                        .font_size(t.text.sm.size)
                        .weight(t.text.weight.semibold)
                        .color(c.text_strong),
                )
                .child(
                    text(item.metric.clone())
                        .family(Family::Mono)
                        .font_size(t.text.sm.size)
                        .weight(t.text.weight.medium)
                        .color(if is_lead {
                            tone_ink(t, Tone::Accent)
                        } else {
                            c.text_body
                        }),
                );
            if let Some(cb) = on_sel {
                card = card.on_press(item.title.clone(), move |s, a| cb(s, a, idx));
            }
            let travel = match slot {
                0 if count > 1 => Travel::Back,
                s if s + 1 == count && count > 1 => Travel::Forward,
                _ => Travel::Fade,
            };
            let card = card.build(cx).grow(1.0).min_w(0.0).gap(6.0);
            strip = strip.child(
                switch_in(format!("{k}-card-{idx}"), travel, t, card).animate(slip_spring()),
            );
        }

        card_frame(t, CardStyle::Raised, col())
            .key(self.key)
            .w_full()
            .pad(t.spacing.s4)
            .gap(12.0)
            .child(header)
            .child(strip)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn questionnaire_progress_handles_bounds() {
        assert_eq!(questionnaire_progress_pct(0, 0, false), 100.0);
        assert!((questionnaire_progress_pct(0, 4, false) - 25.0).abs() < 0.01);
        assert!((questionnaire_progress_pct(2, 4, false) - 75.0).abs() < 0.01);
        assert_eq!(questionnaire_progress_pct(1, 4, true), 100.0);
    }

    #[test]
    fn mask_card_last4_preserves_suffix() {
        assert_eq!(mask_card_last4("4242"), "•••• •••• •••• 4242");
    }

    #[test]
    fn filter_team_members_respects_role() {
        let members = vec![
            TeamMember::new(
                "1",
                "Ada Lin",
                "Graphics",
                TeamRole::Engineering,
                true,
                "UTC-8",
            ),
            TeamMember::new("2", "Rina Cho", "Systems", TeamRole::Design, true, "UTC+9"),
            TeamMember::new(
                "3",
                "Omar Zaki",
                "Release",
                TeamRole::Operations,
                false,
                "UTC+1",
            ),
        ];
        assert_eq!(filter_team_members(&members, None).len(), 3);
        assert_eq!(
            filter_team_members(&members, Some(TeamRole::Design)).len(),
            1
        );
    }
}
