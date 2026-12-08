//! Navigation, onboarding, billing, and showcase components:
//! [`NavigationMenu`], [`Questionnaire`], [`FeatureMatrix`], [`PaymentMethodCard`],
//! [`TeamRoster`], and [`MarqueeStrip`].

use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Color, Cx, El, Family, Key, KeyEvent, Role, TextAlign, col, el, icon, row,
    text, wrap_row,
};

use crate::avatar::Avatar;
use crate::button::{Button, ButtonSize, ButtonVariant, IconButton};
use crate::card::{CardStyle, card_frame};
use crate::choice::{Axis, Choice, Tone, key_move, reach};
use crate::divider::Divider;
use crate::look::{
    Action, Handler, collapse_exit, control_border, held_surface, hover, hover_surface, pressable,
    quick, reveal_slip, selected_fill, slip_spring, tone_color, tone_ink, tone_tint,
};
use crate::persona::derive_initials;
use crate::progress::ProgressBar;
use crate::tag::{Tag, TagSize};

// ---------------------------------------------------------------------------
// 1. NavigationMenu (Horizontal Top-Level Nav Bar with Rich Dropdown Panels)
// ---------------------------------------------------------------------------

/// One destination link inside a [`NavigationMenu`] panel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NavMenuLink {
    /// Stable identifier passed to `on_select`.
    pub id: String,
    /// Link title.
    pub title: String,
    /// Concise single-line description.
    pub description: String,
    /// Leading vector icon.
    pub icon: Builtin,
}

impl NavMenuLink {
    /// Creates a navigation menu link.
    pub fn new(
        id: impl Into<String>,
        title: impl Into<String>,
        description: impl Into<String>,
        icon: Builtin,
    ) -> NavMenuLink {
        NavMenuLink {
            id: id.into(),
            title: title.into(),
            description: description.into(),
            icon,
        }
    }
}

/// One top-level section with an optional featured highlight and categorized links.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NavMenuSection {
    /// Top-level trigger label (e.g. `"Products"`).
    pub label: String,
    /// Featured callout title on the left side of the dropdown.
    pub featured_title: String,
    /// Featured callout summary.
    pub featured_body: String,
    /// Links displayed in the right column of the panel.
    pub links: Vec<NavMenuLink>,
}

impl NavMenuSection {
    /// Creates a top-level navigation menu section.
    pub fn new(
        label: impl Into<String>,
        featured_title: impl Into<String>,
        featured_body: impl Into<String>,
        links: impl IntoIterator<Item = NavMenuLink>,
    ) -> NavMenuSection {
        NavMenuSection {
            label: label.into(),
            featured_title: featured_title.into(),
            featured_body: featured_body.into(),
            links: links.into_iter().collect(),
        }
    }
}

/// Horizontal top-level navigation bar with spring-animated rich dropdown panels.
pub struct NavigationMenu<S> {
    key: Key,
    sections: Vec<NavMenuSection>,
    open_section: Option<usize>,
    on_open: Option<Handler<S, Option<usize>>>,
    on_select: Option<Handler<S, String>>,
}

impl<S: 'static> NavigationMenu<S> {
    /// Creates a navigation menu with `open_section` currently expanded.
    pub fn new(
        key: impl Into<Key>,
        sections: impl IntoIterator<Item = NavMenuSection>,
        open_section: Option<usize>,
    ) -> NavigationMenu<S> {
        NavigationMenu {
            key: key.into(),
            sections: sections.into_iter().collect(),
            open_section,
            on_open: None,
            on_select: None,
        }
    }

    /// Called when a top-level section trigger toggles open or closed.
    pub fn on_open(mut self, f: impl Fn(&mut S, &mut weft::Act, Option<usize>) + 'static) -> Self {
        self.on_open = Some(Rc::new(f));
        self
    }

    /// Called with the chosen link `id` (or `"featured:<label>"` for the featured card).
    pub fn on_select(mut self, f: impl Fn(&mut S, &mut weft::Act, String) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Builds the navigation menu element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let k = self.key.as_str().to_owned();

        let mut bar = card_frame(t, CardStyle::Sunken, row())
            .key(format!("{k}-bar"))
            .role(Role::Navigation)
            .label("Primary navigation")
            .w_full()
            .align(Align::Center)
            .gap(6.0)
            .pad_xy(10.0, 8.0);

        for (i, sec) in self.sections.iter().enumerate() {
            let active = self.open_section == Some(i);
            let on_open = self.on_open.clone();
            let mut trig = Button::new(format!("{k}-trig-{i}"), sec.label.clone())
                .variant(ButtonVariant::Ghost)
                .size(ButtonSize::Compact)
                .selected(active);
            if let Some(cb) = on_open {
                let next = if active { None } else { Some(i) };
                trig = trig.on_press(move |s, a| cb(s, a, next));
            }
            let mut trig = trig
                .build(cx)
                .expanded(active)
                .child(crate::look::disclosure_chevron(active, 12.0, c.text_muted));
            if active {
                trig = trig.controls(format!("{k}-panel-{i}"));
            }
            bar = bar.child(trig);
        }

        if !self.sections.is_empty() {
            let choices: Vec<Choice> = self
                .sections
                .iter()
                .map(|sec| Choice::new(sec.label.clone()))
                .collect();
            let from = (0..self.sections.len())
                .find(|i| cx.is_focused(&format!("{k}-trig-{i}")))
                .or(self.open_section);
            let k_nav = k.clone();
            bar = bar.on_key_with(move |_, a: &mut Act, ev: &KeyEvent| {
                let Some(mv) = key_move(ev, Axis::Horizontal, a.rtl()) else {
                    return false;
                };
                let Some(to) = reach(&choices, from, mv) else {
                    return false;
                };
                a.focus(format!("{k_nav}-trig-{to}"));
                true
            });
        }

        let mut root = card_frame(t, CardStyle::Raised, col())
            .key(self.key)
            .w_full()
            .pad(t.spacing.s4)
            .gap(10.0)
            .child(bar);

        if let Some(idx) = self.open_section.filter(|&i| i < self.sections.len()) {
            let sec = &self.sections[idx];
            let on_feat = self.on_select.clone();
            let feat_id = format!("featured:{}", sec.label);
            let mut featured = card_frame(t, CardStyle::Tone(Tone::Accent), col())
                .key(format!("{k}-feat"))
                .role(Role::Button)
                .pressed_scale(crate::look::PRESS_SCALE)
                .label(sec.featured_title.clone())
                .w(210.0)
                .shrink(0.0)
                .pad(14.0)
                .gap(6.0)
                .hover_fill(
                    tone_color(t, Tone::Accent).with_alpha(if t.scheme.is_dark() {
                        0.24
                    } else {
                        0.15
                    }),
                )
                .animate(quick(t))
                .child(icon(Builtin::Compass).size(16.0).color(c.accent).el())
                .child(
                    text(sec.featured_title.clone())
                        .font_size(t.text.sm.size)
                        .weight(t.text.weight.semibold)
                        .color(c.text_strong),
                )
                .child(
                    text(sec.featured_body.clone())
                        .font_size(t.text.xs.size)
                        .color(c.text_body),
                );
            if let Some(cb) = on_feat {
                featured = featured.on_press_with(move |s, a| cb(s, a, feat_id.clone()));
            }

            let mut link_col = col().grow(1.0).min_w(0.0).gap(6.0);
            for lnk in &sec.links {
                let id_c = lnk.id.clone();
                let on_sel = self.on_select.clone();
                let mut item = card_frame(t, CardStyle::Panel, row())
                    .key(format!("{k}-link-{}", lnk.id))
                    .role(Role::Button)
                    .pressed_scale(crate::look::PRESS_SCALE)
                    .label(lnk.title.clone())
                    .w_full()
                    .align(Align::Center)
                    .gap(10.0)
                    .pad_xy(10.0, 8.0)
                    .hover_fill(hover_surface(t, c.raised))
                    .pressed_fill(held_surface(t, c.raised))
                    .animate(quick(t))
                    .child(icon(lnk.icon).size(14.0).color(c.accent).el())
                    .child(
                        col()
                            .grow(1.0)
                            .min_w(0.0)
                            .gap(2.0)
                            .child(
                                text(lnk.title.clone())
                                    .font_size(t.text.sm.size)
                                    .weight(t.text.weight.medium)
                                    .color(c.text_strong),
                            )
                            .child(
                                text(lnk.description.clone())
                                    .font_size(t.text.xs.size)
                                    .color(c.text_muted),
                            ),
                    );
                if let Some(cb) = on_sel {
                    item = item.on_press_with(move |s, a| cb(s, a, id_c.clone()));
                }
                link_col = link_col.child(pressable(t, item, false));
            }

            let panel = card_frame(t, CardStyle::Sunken, row())
                .key(format!("{k}-panel-{idx}"))
                .w_full()
                .gap(12.0)
                .pad(12.0)
                .enter(reveal_slip(-4.0))
                .exit(collapse_exit(t))
                .child(pressable(t, featured, false))
                .child(link_col);

            root = root.child(
                col()
                    .key(format!("{k}-panel-wrap"))
                    .w_full()
                    .clip()
                    .ease_height(crate::look::expand_spring())
                    .child(panel),
            );

            if let Some(on_open) = self.on_open {
                let trig_key = format!("{k}-trig-{idx}");
                root = root.on_key_with(move |s, a: &mut Act, ev: &KeyEvent| {
                    if ev.key == "Escape" && !ev.mods.ctrl && !ev.mods.alt && !ev.mods.cmd {
                        on_open(s, a, None);
                        a.focus(trig_key.clone());
                        return true;
                    }
                    false
                });
            }
        } else {
            root = root.child(
                col()
                    .key(format!("{k}-panel-wrap"))
                    .w_full()
                    .clip()
                    .ease_height(crate::look::expand_spring()),
            );
        }

        root
    }
}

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
                let style = if is_sel {
                    CardStyle::Tone(Tone::Accent)
                } else {
                    CardStyle::Sunken
                };
                let mut item = card_frame(t, style, row())
                    .key(format!("{k}-opt-{oi}"))
                    .role(Role::Button)
                    .pressed_scale(crate::look::PRESS_SCALE)
                    .label(opt.clone())
                    .w_full()
                    .align(Align::Center)
                    .gap(10.0)
                    .pad_xy(12.0, 9.0)
                    .hover_fill(if is_sel {
                        tone_tint(t, Tone::Accent)
                    } else {
                        hover_surface(t, c.sunken)
                    })
                    .animate(slip_spring())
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
                    );
                if let Some(cb) = on_tog {
                    item = item.on_press_with(move |s, a| cb(s, a, (step_idx, oi)));
                }
                opts = opts.child(pressable(t, item, false));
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
                .icon(if is_last {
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

/// Multi-tier plan capability comparison table with highlighted recommended column.
pub struct FeatureMatrix<S> {
    key: Key,
    tiers: Vec<MatrixTier>,
    rows: Vec<MatrixRow>,
    selected_tier: usize,
    on_select_tier: Option<Handler<S, usize>>,
}

impl<S: 'static> FeatureMatrix<S> {
    /// Creates a feature matrix table.
    pub fn new(
        key: impl Into<Key>,
        tiers: impl IntoIterator<Item = MatrixTier>,
        rows: impl IntoIterator<Item = MatrixRow>,
        selected_tier: usize,
    ) -> FeatureMatrix<S> {
        FeatureMatrix {
            key: key.into(),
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

    /// Builds the feature comparison matrix.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let k = self.key.as_str().to_owned();

        let mut head = row()
            .w_full()
            .align(Align::Center)
            .pad_xy(12.0, 10.0)
            .gap(8.0)
            .fill(c.sunken)
            .child(
                text("Capability")
                    .font_size(t.text.sm.size)
                    .weight(t.text.weight.semibold)
                    .color(c.text_muted)
                    .w(0.0)
                    .grow(1.6)
                    .min_w(0.0),
            );

        for (ti, tier) in self.tiers.iter().enumerate() {
            let active = ti == self.selected_tier;
            let on_sel = self.on_select_tier.clone();
            let mut col_head = col()
                .key(format!("{k}-tier-{ti}"))
                .role(Role::Button)
                .pressed_scale(crate::look::PRESS_SCALE)
                .label(format!("Select {} plan", tier.name))
                .selected(active)
                .w(0.0)
                .grow(1.0)
                .min_w(0.0)
                .align(Align::Center)
                .pad_xy(8.0, 6.0)
                .gap(2.0)
                .radius(t.radii.medium)
                .fill(if active {
                    tone_tint(t, Tone::Accent)
                } else {
                    Color::TRANSPARENT
                })
                .hover_fill(if active {
                    tone_tint(t, Tone::Accent)
                } else {
                    hover(t)
                })
                .border(
                    1.0,
                    if active {
                        c.accent
                    } else if tier.recommended {
                        control_border(t)
                    } else {
                        Color::TRANSPARENT
                    },
                )
                .animate(slip_spring())
                .child(
                    text(tier.name.clone())
                        .font_size(t.text.sm.size)
                        .weight(t.text.weight.semibold)
                        .color(if active {
                            tone_ink(t, Tone::Accent)
                        } else {
                            c.text_strong
                        }),
                )
                .child(
                    text(tier.price.clone())
                        .family(Family::Mono)
                        .font_size(t.text.xs.size)
                        .color(c.text_muted),
                );
            if let Some(cb) = on_sel {
                col_head = col_head.on_press_with(move |s, a| cb(s, a, ti));
            }
            head = head.child(pressable(t, col_head, false));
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
            head = head.on_key_with(move |s, a: &mut Act, ev: &KeyEvent| {
                let Some(mv) = key_move(ev, Axis::Horizontal, a.rtl()) else {
                    return false;
                };
                let Some(to) = reach(&choices, Some(from), mv) else {
                    return false;
                };
                if let Some(ref cb) = on_sel {
                    cb(s, a, to);
                }
                a.focus(format!("{k_nav}-tier-{to}"));
                true
            });
        }

        let mut table = card_frame(t, CardStyle::Raised, col())
            .key(self.key)
            .w_full()
            .clip()
            .child(head);

        for row_item in self.rows {
            let mut line = row()
                .w_full()
                .align(Align::Center)
                .pad_xy(12.0, 9.0)
                .gap(8.0)
                .child(
                    text(row_item.feature)
                        .font_size(t.text.sm.size)
                        .color(c.text_strong)
                        .w(0.0)
                        .grow(1.6)
                        .min_w(0.0),
                );

            for (ti, cell) in row_item.cells.into_iter().enumerate() {
                let active = ti == self.selected_tier;
                let cell_el: El<S> = match cell {
                    MatrixCell::Included => icon(Builtin::CircleCheck)
                        .size(14.0)
                        .color(if active { c.accent } else { c.success })
                        .el(),
                    MatrixCell::Excluded => text("-").font_size(t.text.sm.size).color(c.text_muted),
                    MatrixCell::Text(val) => text(val)
                        .family(Family::Mono)
                        .font_size(t.text.xs.size)
                        .weight(if active {
                            t.text.weight.semibold
                        } else {
                            t.text.weight.regular
                        })
                        .color(if active { c.text_strong } else { c.text_body }),
                };
                line = line.child(
                    row()
                        .w(0.0)
                        .grow(1.0)
                        .min_w(0.0)
                        .center()
                        .pad_xy(6.0, 4.0)
                        .radius(t.radii.small)
                        .fill(if active {
                            selected_fill(t)
                        } else {
                            Color::TRANSPARENT
                        })
                        .animate(quick(t))
                        .child(cell_el),
                );
            }

            table = table.child(Divider::horizontal().build(cx)).child(line);
        }

        table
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
        }
    }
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
            let style = if is_default {
                CardStyle::Tone(Tone::Accent)
            } else {
                CardStyle::Sunken
            };
            let mut item = card_frame(t, style, row())
                .key(format!("{k}-card-{}", card.id))
                .role(Role::Radio)
                .pressed_scale(crate::look::PRESS_SCALE)
                .label(format!("{} ending in {}", card.brand, card.last4))
                .checked(is_default)
                .w_full()
                .align(Align::Center)
                .gap(10.0)
                .pad_xy(12.0, 10.0)
                .hover_fill(if is_default {
                    tone_tint(t, Tone::Accent)
                } else {
                    hover_surface(t, c.sunken)
                })
                .animate(slip_spring())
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
                .child(Tag::new(card.brand).build(cx))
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
                item = item.child(Tag::new("Default").tone(Tone::Accent).build(cx));
            }
            if let Some(cb) = on_sel {
                item = item.on_press_with(move |s, a| cb(s, a, card_id.clone()));
            }
            list = list.child(pressable(t, item, false));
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
                if let Some(ref cb) = on_sel {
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

        if self.adding {
            root = root.child(
                card_frame(t, CardStyle::Sunken, col())
                    .key(format!("{k}-add-panel"))
                    .w_full()
                    .pad_xy(12.0, 10.0)
                    .gap(4.0)
                    .enter(reveal_slip(4.0))
                    .exit(collapse_exit(t))
                    .child(
                        text("Tokenized billing vault ready")
                            .font_size(t.text.sm.size)
                            .weight(t.text.weight.semibold)
                            .color(c.text_strong),
                    )
                    .child(
                        text("New corporate cards are verified via 3DS and stored without raw PAN retention.")
                            .font_size(t.text.xs.size)
                            .color(c.text_muted),
                    ),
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

            let style = if is_sel {
                CardStyle::Tone(Tone::Accent)
            } else {
                CardStyle::Sunken
            };
            let mut item = card_frame(t, style, row())
                .key(format!("{k}-member-{}", m.id))
                .role(Role::Button)
                .pressed_scale(crate::look::PRESS_SCALE)
                .label(m.name.clone())
                .w_full()
                .align(Align::Center)
                .gap(10.0)
                .pad_xy(10.0, 8.0)
                .hover_fill(if is_sel {
                    tone_tint(t, Tone::Accent)
                } else {
                    hover_surface(t, c.sunken)
                })
                .animate(quick(t))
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
                );
            if let Some(cb) = on_sel {
                item = item.on_press_with(move |s, a| cb(s, a, id_c.clone()));
            }
            rows = rows.child(pressable(t, item, false));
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

        let mut strip = row()
            .key(format!("{k}-window-{start}"))
            .w_full()
            .gap(10.0)
            .enter(reveal_slip(3.0));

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
            let mut card = card_frame(t, style, col())
                .key(format!("{k}-card-{idx}"))
                .role(Role::Button)
                .pressed_scale(crate::look::PRESS_SCALE)
                .label(item.title.clone())
                .grow(1.0)
                .min_w(0.0)
                .pad(12.0)
                .gap(6.0)
                .hover_fill(if is_lead {
                    tone_tint(t, Tone::Accent)
                } else {
                    hover_surface(t, c.sunken)
                })
                .animate(slip_spring())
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
                card = card.on_press_with(move |s, a| cb(s, a, idx));
            }
            strip = strip.child(pressable(t, card, false));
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
