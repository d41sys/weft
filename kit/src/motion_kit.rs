//! Motion-first interactive primitives inspired by Animate UI, Magic UI, Motion Primitives,
//! Cult UI, Aceternity UI, and React Bits:
//! [`CodeTabs`], [`ExpandableToolbar`], [`PopoverForm`], [`CardStack`], [`OrbitDiagram`],
//! and [`MultiViewSheet`].

use std::f32::consts::TAU;
use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Color, ColorExt, Cx, El, Family, Key, KeyEvent, Path, Point, Rect, Role,
    col, el, icon, path, rich, row, span, text, wrap_row,
};
use weft_md::highlight::{self, Lang};

use crate::choice::{Axis, Choice, Tone, key_move, reach};
use crate::look::{
    Action, Handler, collapse_exit, control_border, gentle, held, held_surface, hover,
    hover_surface, pressable, quick, reveal_slip, slide_exit, slide_slip, slip_spring, tone_color,
    tone_ink, tone_tint,
};

// ---------------------------------------------------------------------------
// 1. CodeTabs (Multi-Language / Tool Syntax-Highlighted Code Switcher)
// ---------------------------------------------------------------------------

/// One language or package-manager snippet tab inside [`CodeTabs`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CodeTabItem {
    /// Tab title (e.g. `"Cargo"`, `"Rust"`, `"Shell"`).
    pub label: String,
    /// Language hint passed to `weft_md::highlight::Lang::from_info` (e.g. `"rust"`, `"bash"`).
    pub language: String,
    /// Source snippet rendered inside the code body.
    pub code: String,
}

impl CodeTabItem {
    /// Creates a code tab item.
    pub fn new(
        label: impl Into<String>,
        language: impl Into<String>,
        code: impl Into<String>,
    ) -> CodeTabItem {
        CodeTabItem {
            label: label.into(),
            language: language.into(),
            code: code.into(),
        }
    }
}

/// Multi-language syntax-highlighted code switcher with gliding spring tabs and copy state.
pub struct CodeTabs<S> {
    key: Key,
    tabs: Vec<CodeTabItem>,
    active: usize,
    copied: bool,
    line_numbers: bool,
    on_select: Option<Handler<S, usize>>,
    on_copy: Option<Handler<S, String>>,
}

impl<S: 'static> CodeTabs<S> {
    /// Creates a code switcher with `active` tab selected.
    pub fn new(
        key: impl Into<Key>,
        tabs: impl IntoIterator<Item = CodeTabItem>,
        active: usize,
    ) -> CodeTabs<S> {
        CodeTabs {
            key: key.into(),
            tabs: tabs.into_iter().collect(),
            active,
            copied: false,
            line_numbers: true,
            on_select: None,
            on_copy: None,
        }
    }

    /// Shows the copied confirmation state on the copy button.
    pub fn copied(mut self, copied: bool) -> Self {
        self.copied = copied;
        self
    }

    /// Toggles the line-number gutter (enabled by default).
    pub fn line_numbers(mut self, show: bool) -> Self {
        self.line_numbers = show;
        self
    }

    /// Called with the chosen tab index.
    pub fn on_select(mut self, f: impl Fn(&mut S, &mut weft::Act, usize) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Called with the active snippet string when the copy button is pressed.
    pub fn on_copy(mut self, f: impl Fn(&mut S, &mut weft::Act, String) + 'static) -> Self {
        self.on_copy = Some(Rc::new(f));
        self
    }

    /// Builds the code tabs element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let k = self.key.as_str().to_owned();
        let idx = if self.tabs.is_empty() {
            0
        } else {
            self.active.min(self.tabs.len() - 1)
        };

        let mut tab_strip = row()
            .key(format!("{k}-tablist"))
            .role(Role::TabList)
            .label("Code language")
            .align(Align::Center)
            .gap(4.0);
        for (i, tab) in self.tabs.iter().enumerate() {
            let is_active = i == idx;
            let on_sel = self.on_select.clone();
            let mut btn = row()
                .key(format!("{k}-tab-{i}"))
                .role(Role::Tab)
                .label(tab.label.clone())
                .selected(is_active)
                .controls(format!("{k}-panel-{i}"))
                .align(Align::Center)
                .pad_xy(10.0, 5.0)
                .radius(t.radii.small)
                .fill(if is_active {
                    c.raised
                } else {
                    Color::TRANSPARENT
                })
                .hover_fill(if is_active {
                    hover_surface(t, c.raised)
                } else {
                    hover(t)
                })
                .border(
                    1.0,
                    if is_active {
                        control_border(t)
                    } else {
                        Color::TRANSPARENT
                    },
                )
                .animate(slip_spring())
                .child(
                    text(tab.label.clone())
                        .font_size(12.0)
                        .weight(if is_active {
                            t.text.weight.semibold
                        } else {
                            t.text.weight.medium
                        })
                        .color(if is_active {
                            c.text_strong
                        } else {
                            c.text_muted
                        }),
                );
            if let Some(cb) = on_sel {
                btn = btn.on_press_with(move |s, a| cb(s, a, i));
            }
            tab_strip = tab_strip.child(pressable(t, btn, false));
        }

        if !self.tabs.is_empty() {
            let choices: Vec<Choice> = self
                .tabs
                .iter()
                .map(|tab| Choice::new(tab.label.clone()))
                .collect();
            let from = (0..self.tabs.len())
                .find(|i| cx.is_focused(&format!("{k}-tab-{i}")))
                .unwrap_or(idx);
            let on_sel = self.on_select.clone();
            let k_nav = k.clone();
            tab_strip = tab_strip.on_key_with(move |s, a: &mut Act, ev: &KeyEvent| {
                let Some(mv) = key_move(ev, Axis::Horizontal, a.rtl()) else {
                    return false;
                };
                let Some(to) = reach(&choices, Some(from), mv) else {
                    return false;
                };
                if let Some(ref cb) = on_sel {
                    cb(s, a, to);
                }
                a.focus(format!("{k_nav}-tab-{to}"));
                true
            });
        }

        let active_tab = self.tabs.get(idx);
        let active_label = active_tab.map_or("", |tab| tab.label.as_str());
        let active_code = active_tab.map_or("", |tab| tab.code.as_str());
        let active_lang = active_tab.map_or("", |tab| tab.language.as_str());

        let mut header = row()
            .w_full()
            .align(Align::Center)
            .pad_xy(10.0, 8.0)
            .gap(8.0)
            .fill(c.sunken)
            .child(
                icon(Builtin::SquareTerminal)
                    .size(14.0)
                    .color(c.text_muted)
                    .el(),
            )
            .child(tab_strip)
            .child(el().grow(1.0));

        if let Some(on_copy) = self.on_copy {
            let code_c = active_code.to_string();
            let copy_btn = pressable(
                t,
                row()
                    .key(format!("{k}-copy"))
                    .role(Role::Button)
                    .label(if self.copied {
                        "Copied"
                    } else {
                        "Copy snippet"
                    })
                    .align(Align::Center)
                    .gap(5.0)
                    .pad_xy(9.0, 5.0)
                    .radius(t.radii.small)
                    .fill(if self.copied {
                        tone_tint(t, Tone::Success)
                    } else {
                        c.raised
                    })
                    .hover_fill(if self.copied {
                        tone_tint(t, Tone::Success)
                    } else {
                        hover_surface(t, c.raised)
                    })
                    .border(
                        1.0,
                        if self.copied {
                            tone_color(t, Tone::Success).with_alpha(0.45)
                        } else {
                            control_border(t)
                        },
                    )
                    .animate(quick(t))
                    .child(
                        icon(if self.copied {
                            Builtin::Check
                        } else {
                            Builtin::Copy
                        })
                        .size(12.0)
                        .color(if self.copied {
                            tone_ink(t, Tone::Success)
                        } else {
                            c.text_body
                        })
                        .el(),
                    )
                    .child(
                        text(if self.copied { "Copied" } else { "Copy" })
                            .font_size(11.5)
                            .weight(t.text.weight.medium)
                            .color(if self.copied {
                                tone_ink(t, Tone::Success)
                            } else {
                                c.text_strong
                            }),
                    )
                    .on_press_with(move |s, a| on_copy(s, a, code_c.clone())),
                false,
            );
            header = header.child(copy_btn);
        }

        let line_count = active_code.lines().count().max(1);
        let lang_opt = Lang::from_name(active_lang);
        let mut spans = Vec::new();
        if let Some(lang) = lang_opt {
            let runs = highlight::highlight(lang, active_code);
            let mut pos = 0usize;
            for (kind, r) in runs {
                if r.start > pos {
                    spans.push(span(&active_code[pos..r.start]).color(c.text_strong));
                }
                spans.push(span(&active_code[r.clone()]).color(kind.color(t)));
                pos = r.end;
            }
            if pos < active_code.len() {
                spans.push(span(&active_code[pos..]).color(c.text_strong));
            }
        } else {
            spans.push(span(active_code.to_string()).color(c.text_strong));
        }

        let mut body = row()
            .key(format!("{k}-panel-{idx}"))
            .role(Role::TabPanel)
            .label(active_label)
            .w_full()
            .fill(c.raised)
            .enter(reveal_slip(3.0));

        if self.line_numbers {
            let mut gutter = col()
                .pad_xy(10.0, 10.0)
                .align(Align::End)
                .fill(c.sunken.with_alpha(0.55))
                .shrink(0.0);
            for n in 1..=line_count {
                gutter = gutter.child(
                    text(n.to_string())
                        .family(Family::Mono)
                        .font_size(12.0)
                        .line_height(19.0)
                        .color(c.text_muted),
                );
            }
            body = body.child(gutter);
        }

        body = body.child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .scroll_x()
                .hide_bar_x()
                .pad_xy(12.0, 10.0)
                .child(
                    rich(spans)
                        .family(Family::Mono)
                        .font_size(12.0)
                        .line_height(19.0)
                        .wrap(false),
                ),
        );

        col()
            .key(self.key)
            .w_full()
            .radius(t.radii.large)
            .border(1.0, c.line)
            .clip()
            .child(header)
            .child(el().w_full().h(1.0).fill(c.line))
            .child(body)
    }
}

// ---------------------------------------------------------------------------
// 2. ExpandableToolbar (Dynamic Pill Toolbar Expanding Contextual Sub-Panels)
// ---------------------------------------------------------------------------

/// One expandable panel inside [`ExpandableToolbar`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolbarSection {
    /// Short pill button label.
    pub label: String,
    /// Solar Linear icon for the tool button.
    pub icon: Builtin,
    /// Concise panel description.
    pub summary: String,
    /// Quick-action chips offered inside the expanded panel.
    pub actions: Vec<String>,
}

impl ToolbarSection {
    /// Creates an expandable toolbar section.
    pub fn new(
        label: impl Into<String>,
        icon: Builtin,
        summary: impl Into<String>,
        actions: impl IntoIterator<Item = impl Into<String>>,
    ) -> ToolbarSection {
        ToolbarSection {
            label: label.into(),
            icon,
            summary: summary.into(),
            actions: actions.into_iter().map(Into::into).collect(),
        }
    }
}

/// Compact pill toolbar that spring-expands into contextual action panels (`Motion Primitives` /
/// `Cult UI`).
pub struct ExpandableToolbar<S> {
    key: Key,
    sections: Vec<ToolbarSection>,
    open_index: Option<usize>,
    on_toggle: Option<Handler<S, Option<usize>>>,
    on_action: Option<Handler<S, String>>,
}

impl<S: 'static> ExpandableToolbar<S> {
    /// Creates an expandable toolbar with `open_index` expanded (or `None` when collapsed).
    pub fn new(
        key: impl Into<Key>,
        sections: impl IntoIterator<Item = ToolbarSection>,
        open_index: Option<usize>,
    ) -> ExpandableToolbar<S> {
        ExpandableToolbar {
            key: key.into(),
            sections: sections.into_iter().collect(),
            open_index,
            on_toggle: None,
            on_action: None,
        }
    }

    /// Called when a toolbar button toggles its panel open or closed.
    pub fn on_toggle(
        mut self,
        f: impl Fn(&mut S, &mut weft::Act, Option<usize>) + 'static,
    ) -> Self {
        self.on_toggle = Some(Rc::new(f));
        self
    }

    /// Called with the action label when a quick-action chip inside the open panel is clicked.
    pub fn on_action(mut self, f: impl Fn(&mut S, &mut weft::Act, String) + 'static) -> Self {
        self.on_action = Some(Rc::new(f));
        self
    }

    /// Builds the expandable toolbar element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let k = self.key.as_str().to_owned();

        let mut root = col()
            .key(self.key)
            .w_full()
            .pad(t.spacing.s3)
            .gap(10.0)
            .fill(c.raised)
            .border(1.0, c.line)
            .radius(t.radii.large);

        if let Some(open_idx) = self.open_index.filter(|&i| i < self.sections.len()) {
            let sec = &self.sections[open_idx];
            let mut chips = wrap_row().w_full().gap(6.0);
            for (ai, act_lbl) in sec.actions.iter().enumerate() {
                let on_act = self.on_action.clone();
                let lbl_c = act_lbl.clone();
                let mut chip = row()
                    .key(format!("{k}-act-{ai}"))
                    .role(Role::Button)
                    .label(act_lbl.clone())
                    .pad_xy(10.0, 5.0)
                    .radius(t.radii.medium)
                    .fill(c.raised)
                    .hover_fill(hover_surface(t, c.raised))
                    .pressed_fill(held_surface(t, c.raised))
                    .border(1.0, control_border(t))
                    .animate(quick(t))
                    .child(
                        text(act_lbl.clone())
                            .font_size(12.0)
                            .weight(t.text.weight.medium)
                            .color(c.text_strong),
                    );
                if let Some(cb) = on_act {
                    chip = chip.on_press_with(move |s, a| cb(s, a, lbl_c.clone()));
                }
                chips = chips.child(pressable(t, chip, false));
            }

            let mut panel_head = row()
                .w_full()
                .align(Align::Center)
                .gap(8.0)
                .child(icon(sec.icon).size(14.0).color(c.accent).el())
                .child(
                    text(sec.label.clone())
                        .font_size(12.5)
                        .weight(t.text.weight.semibold)
                        .color(c.text_strong),
                )
                .child(el().grow(1.0));

            if let Some(on_tog) = self.on_toggle.clone() {
                let close_btn = pressable(
                    t,
                    row()
                        .key(format!("{k}-close"))
                        .role(Role::Button)
                        .label("Collapse toolbar panel")
                        .size(24.0, 24.0)
                        .center()
                        .radius(t.radii.small)
                        .fill(Color::TRANSPARENT)
                        .hover_fill(hover(t))
                        .animate(quick(t))
                        .child(icon(Builtin::Close).size(12.0).color(c.text_muted).el())
                        .on_press_with(move |s, a| on_tog(s, a, None)),
                    false,
                );
                panel_head = panel_head.child(close_btn);
            }

            let panel = col()
                .key(format!("{k}-panel-{open_idx}"))
                .w_full()
                .pad_xy(12.0, 10.0)
                .gap(8.0)
                .radius(t.radii.medium)
                .fill(c.sunken)
                .border(1.0, c.line)
                .enter(reveal_slip(6.0))
                .exit(collapse_exit(t))
                .child(panel_head)
                .child(text(sec.summary.clone()).font_size(12.0).color(c.text_body))
                .child(chips);

            root = root.child(panel);
        }

        let mut bar = wrap_row()
            .key(format!("{k}-toolbar"))
            .role(Role::Toolbar)
            .label("Quick actions")
            .align(Align::Center)
            .pad(4.0)
            .gap(4.0)
            .radius(t.radii.pill)
            .fill(c.sunken)
            .border(1.0, c.line);

        for (i, sec) in self.sections.iter().enumerate() {
            let active = self.open_index == Some(i);
            let on_tog = self.on_toggle.clone();
            let mut pill = row()
                .key(format!("{k}-tool-{i}"))
                .role(Role::Button)
                .label(sec.label.clone())
                .expanded(active)
                .align(Align::Center)
                .gap(6.0)
                .pad_xy(12.0, 6.0)
                .radius(t.radii.pill)
                .fill(if active { c.accent } else { Color::TRANSPARENT })
                .hover_fill(if active {
                    c.accent.mix(Color::WHITE, 0.08)
                } else {
                    hover(t)
                })
                .animate(slip_spring())
                .child(
                    icon(sec.icon)
                        .size(13.0)
                        .color(if active { c.on_accent } else { c.text_muted })
                        .el(),
                )
                .child(
                    text(sec.label.clone())
                        .font_size(12.0)
                        .weight(if active {
                            t.text.weight.semibold
                        } else {
                            t.text.weight.medium
                        })
                        .color(if active { c.on_accent } else { c.text_strong }),
                );
            if active {
                pill = pill.controls(format!("{k}-panel-{i}"));
            }
            if let Some(cb) = on_tog {
                let next = if active { None } else { Some(i) };
                pill = pill.on_press_with(move |s, a| cb(s, a, next));
            }
            bar = bar.child(pressable(t, pill, false));
        }

        if !self.sections.is_empty() {
            let choices: Vec<Choice> = self
                .sections
                .iter()
                .map(|sec| Choice::new(sec.label.clone()))
                .collect();
            let from = (0..self.sections.len())
                .find(|i| cx.is_focused(&format!("{k}-tool-{i}")))
                .or(self.open_index);
            let k_nav = k.clone();
            bar = bar.on_key_with(move |_, a: &mut Act, ev: &KeyEvent| {
                let Some(mv) = key_move(ev, Axis::Horizontal, a.rtl()) else {
                    return false;
                };
                let Some(to) = reach(&choices, from, mv) else {
                    return false;
                };
                a.focus(format!("{k_nav}-tool-{to}"));
                true
            });
        }

        if let Some(open_idx) = self.open_index.filter(|&i| i < self.sections.len())
            && let Some(on_tog) = self.on_toggle
        {
            let tool_key = format!("{k}-tool-{open_idx}");
            root = root.on_key_with(move |s, a: &mut Act, ev: &KeyEvent| {
                if ev.key == "Escape" && !ev.mods.ctrl && !ev.mods.alt && !ev.mods.cmd {
                    on_tog(s, a, None);
                    a.focus(tool_key.clone());
                    return true;
                }
                false
            });
        }

        root.child(bar)
    }
}

// ---------------------------------------------------------------------------
// 3. PopoverForm (Spring-Expanding Inline Feedback & Action Form)
// ---------------------------------------------------------------------------

/// Visual phase of [`PopoverForm`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PopoverFormState {
    /// Compact trigger pill.
    #[default]
    Closed,
    /// Expanded interactive form with mood tags and submit action.
    Open,
    /// Confirmation state after submission.
    Submitted,
}

/// Sentiment choice inside [`PopoverForm`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FeedbackMood {
    /// Positive note.
    #[default]
    Helpful,
    /// Bug or layout defect.
    Issue,
    /// Feature suggestion.
    Idea,
}

impl FeedbackMood {
    /// All three feedback moods.
    pub const ALL: [FeedbackMood; 3] = [
        FeedbackMood::Helpful,
        FeedbackMood::Issue,
        FeedbackMood::Idea,
    ];

    /// Display label for the chip.
    pub fn label(self) -> &'static str {
        match self {
            FeedbackMood::Helpful => "Helpful",
            FeedbackMood::Issue => "Report issue",
            FeedbackMood::Idea => "Feature idea",
        }
    }
}

/// Spring-expanding inline feedback form transitioning between trigger, form, and confirmation.
pub struct PopoverForm<S> {
    key: Key,
    trigger_label: String,
    state: PopoverFormState,
    mood: FeedbackMood,
    note_preview: String,
    on_state: Option<Handler<S, PopoverFormState>>,
    on_mood: Option<Handler<S, FeedbackMood>>,
}

impl<S: 'static> PopoverForm<S> {
    /// Creates an inline popover form.
    pub fn new(
        key: impl Into<Key>,
        trigger_label: impl Into<String>,
        state: PopoverFormState,
        mood: FeedbackMood,
        note_preview: impl Into<String>,
    ) -> PopoverForm<S> {
        PopoverForm {
            key: key.into(),
            trigger_label: trigger_label.into(),
            state,
            mood,
            note_preview: note_preview.into(),
            on_state: None,
            on_mood: None,
        }
    }

    /// Called when the form opens, cancels, submits, or resets.
    pub fn on_state(
        mut self,
        f: impl Fn(&mut S, &mut weft::Act, PopoverFormState) + 'static,
    ) -> Self {
        self.on_state = Some(Rc::new(f));
        self
    }

    /// Called when a feedback mood chip is chosen.
    pub fn on_mood(mut self, f: impl Fn(&mut S, &mut weft::Act, FeedbackMood) + 'static) -> Self {
        self.on_mood = Some(Rc::new(f));
        self
    }

    /// Builds the popover form element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let k = self.key.as_str().to_owned();

        let body = match self.state {
            PopoverFormState::Closed => {
                let on_st = self.on_state.clone();
                let mut trig = row()
                    .key(format!("{k}-trigger"))
                    .role(Role::Button)
                    .label(self.trigger_label.clone())
                    .expanded(self.state == PopoverFormState::Open)
                    .align(Align::Center)
                    .gap(7.0)
                    .pad_xy(14.0, 8.0)
                    .radius(t.radii.medium)
                    .fill(c.sunken)
                    .hover_fill(hover_surface(t, c.sunken))
                    .pressed_fill(held_surface(t, c.sunken))
                    .border(1.0, control_border(t))
                    .animate(slip_spring())
                    .child(icon(Builtin::PenLine).size(13.0).color(c.accent).el())
                    .child(
                        text(self.trigger_label)
                            .font_size(12.5)
                            .weight(t.text.weight.medium)
                            .color(c.text_strong),
                    );
                if let Some(cb) = on_st {
                    trig = trig.on_press_with(move |s, a| cb(s, a, PopoverFormState::Open));
                }
                row().child(pressable(t, trig, false))
            }
            PopoverFormState::Open => {
                let mut mood_row = wrap_row().w_full().gap(6.0);
                for (i, m) in FeedbackMood::ALL.into_iter().enumerate() {
                    let active = m == self.mood;
                    let on_m = self.on_mood.clone();
                    let mut chip = row()
                        .key(format!("{k}-mood-{i}"))
                        .role(Role::Button)
                        .label(m.label())
                        .pad_xy(10.0, 5.0)
                        .radius(t.radii.pill)
                        .fill(if active { c.accent } else { c.sunken })
                        .hover_fill(if active {
                            c.accent.mix(Color::WHITE, 0.08)
                        } else {
                            hover_surface(t, c.sunken)
                        })
                        .border(1.0, if active { c.accent } else { c.line })
                        .animate(slip_spring())
                        .child(
                            text(m.label())
                                .font_size(11.5)
                                .weight(t.text.weight.medium)
                                .color(if active { c.on_accent } else { c.text_strong }),
                        );
                    if let Some(cb) = on_m {
                        chip = chip.on_press_with(move |s, a| cb(s, a, m));
                    }
                    mood_row = mood_row.child(pressable(t, chip, false));
                }

                let on_cancel = self.on_state.clone();
                let mut cancel_btn = row()
                    .key(format!("{k}-cancel"))
                    .role(Role::Button)
                    .label("Cancel")
                    .pad_xy(11.0, 6.0)
                    .radius(t.radii.medium)
                    .fill(Color::TRANSPARENT)
                    .hover_fill(hover(t))
                    .border(1.0, c.line)
                    .animate(quick(t))
                    .child(text("Cancel").font_size(12.0).color(c.text_body));
                if let Some(cb) = on_cancel {
                    cancel_btn =
                        cancel_btn.on_press_with(move |s, a| cb(s, a, PopoverFormState::Closed));
                }

                let on_sub = self.on_state.clone();
                let mut submit_btn = row()
                    .key(format!("{k}-submit"))
                    .role(Role::Button)
                    .label("Send feedback")
                    .align(Align::Center)
                    .gap(6.0)
                    .pad_xy(12.0, 6.0)
                    .radius(t.radii.medium)
                    .fill(c.accent)
                    .hover_fill(c.accent.mix(Color::WHITE, 0.08))
                    .animate(quick(t))
                    .child(icon(Builtin::Send).size(12.0).color(c.on_accent).el())
                    .child(
                        text("Send")
                            .font_size(12.0)
                            .weight(t.text.weight.semibold)
                            .color(c.on_accent),
                    );
                if let Some(cb) = on_sub {
                    submit_btn =
                        submit_btn.on_press_with(move |s, a| cb(s, a, PopoverFormState::Submitted));
                }

                col()
                    .key(format!("{k}-open"))
                    .w_full()
                    .gap(10.0)
                    .enter(reveal_slip(6.0))
                    .child(
                        text("Share quick feedback")
                            .font_size(13.0)
                            .weight(t.text.weight.semibold)
                            .color(c.text_strong),
                    )
                    .child(mood_row)
                    .child(
                        col()
                            .w_full()
                            .pad_xy(10.0, 8.0)
                            .radius(t.radii.medium)
                            .fill(c.sunken)
                            .border(1.0, c.line)
                            .child(text(self.note_preview).font_size(12.0).color(c.text_body)),
                    )
                    .child(
                        row()
                            .w_full()
                            .align(Align::Center)
                            .gap(8.0)
                            .child(el().grow(1.0))
                            .child(pressable(t, cancel_btn, false))
                            .child(pressable(t, submit_btn, false)),
                    )
            }
            PopoverFormState::Submitted => {
                let on_reset = self.on_state.clone();
                let mut reset_btn = row()
                    .key(format!("{k}-reset"))
                    .role(Role::Button)
                    .label("Send another")
                    .pad_xy(10.0, 5.0)
                    .radius(t.radii.medium)
                    .fill(c.raised)
                    .hover_fill(hover_surface(t, c.raised))
                    .border(1.0, control_border(t))
                    .animate(quick(t))
                    .child(
                        text("Send another")
                            .font_size(11.5)
                            .weight(t.text.weight.medium)
                            .color(c.text_strong),
                    );
                if let Some(cb) = on_reset {
                    reset_btn =
                        reset_btn.on_press_with(move |s, a| cb(s, a, PopoverFormState::Closed));
                }

                row()
                    .key(format!("{k}-done"))
                    .w_full()
                    .align(Align::Center)
                    .gap(10.0)
                    .pad_xy(12.0, 10.0)
                    .radius(t.radii.medium)
                    .fill(tone_tint(t, Tone::Success))
                    .border(1.0, tone_color(t, Tone::Success).with_alpha(0.35))
                    .enter(reveal_slip(4.0))
                    .child(
                        icon(Builtin::CircleCheck)
                            .size(16.0)
                            .color(tone_ink(t, Tone::Success))
                            .el(),
                    )
                    .child(
                        col()
                            .grow(1.0)
                            .min_w(0.0)
                            .gap(2.0)
                            .child(
                                text(format!("Feedback received ({})", self.mood.label()))
                                    .font_size(12.5)
                                    .weight(t.text.weight.semibold)
                                    .color(tone_ink(t, Tone::Success)),
                            )
                            .child(
                                text("Saved to the release triage queue.")
                                    .font_size(11.5)
                                    .color(c.text_body),
                            ),
                    )
                    .child(pressable(t, reset_btn, false))
            }
        };

        let mut root = col()
            .key(self.key)
            .w_full()
            .pad(t.spacing.s4)
            .fill(c.raised)
            .border(1.0, c.line)
            .radius(t.radii.large)
            .child(body);

        if self.state == PopoverFormState::Open
            && let Some(on_st) = self.on_state
        {
            let trig_key = format!("{k}-trigger");
            root = root.on_key_with(move |s, a: &mut Act, ev: &KeyEvent| {
                if ev.key == "Escape" && !ev.mods.ctrl && !ev.mods.alt && !ev.mods.cmd {
                    on_st(s, a, PopoverFormState::Closed);
                    a.focus(trig_key.clone());
                    return true;
                }
                false
            });
        }

        root
    }
}

// ---------------------------------------------------------------------------
// 4. CardStack (Layered Depth-Offset Interactive Card Deck)
// ---------------------------------------------------------------------------

/// One card inside [`CardStack`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StackCardItem {
    /// Short badge or category label.
    pub tag: String,
    /// Card headline.
    pub title: String,
    /// Supporting copy.
    pub body: String,
    /// Footer author or metric line.
    pub footer: String,
}

impl StackCardItem {
    /// Creates a card item for [`CardStack`].
    pub fn new(
        tag: impl Into<String>,
        title: impl Into<String>,
        body: impl Into<String>,
        footer: impl Into<String>,
    ) -> StackCardItem {
        StackCardItem {
            tag: tag.into(),
            title: title.into(),
            body: body.into(),
            footer: footer.into(),
        }
    }
}

/// Computes `(top_px, inset_x_px, opacity)` for a depth layer (`0` = front, `1` = behind, `2` = back).
pub fn card_stack_offset(depth: usize) -> (f32, f32, f32) {
    match depth {
        0 => (20.0, 0.0, 1.0),
        1 => (10.0, 12.0, 0.84),
        _ => (0.0, 24.0, 0.66),
    }
}

/// Layered depth-offset interactive card deck (`Aceternity` / `React Bits` Stack).
pub struct CardStack<S> {
    key: Key,
    cards: Vec<StackCardItem>,
    active: usize,
    on_change: Option<Handler<S, usize>>,
}

impl<S: 'static> CardStack<S> {
    /// Creates a card deck with `active` card in front.
    pub fn new(
        key: impl Into<Key>,
        cards: impl IntoIterator<Item = StackCardItem>,
        active: usize,
    ) -> CardStack<S> {
        CardStack {
            key: key.into(),
            cards: cards.into_iter().collect(),
            active,
            on_change: None,
        }
    }

    /// Called with the new front card index when the deck is cycled.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut weft::Act, usize) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Builds the card stack element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let k = self.key.as_str().to_owned();
        let total = self.cards.len();
        if total == 0 {
            return col().key(self.key);
        }
        let active = self.active % total;
        let prev_idx = (active + total - 1) % total;
        let next_idx = (active + 1) % total;

        // Render up to 3 stacked layers: back (depth 2), middle (depth 1), front (depth 0).
        let layers = total.min(3);
        let mut deck = el().w_full().h(158.0);
        for rev in (0..layers).rev() {
            let card_idx = (active + rev) % total;
            let card = &self.cards[card_idx];
            let (top_y, inset_x, alpha) = card_stack_offset(rev);
            let is_front = rev == 0;

            let mut layer = col()
                .key(format!("{k}-card-{card_idx}-d{rev}"))
                .absolute()
                .left(inset_x)
                .right(inset_x)
                .top(top_y)
                .h(136.0)
                .pad(14.0)
                .gap(8.0)
                .radius(t.radii.large)
                .fill(if is_front { c.raised } else { c.sunken })
                .border(1.0, if is_front { control_border(t) } else { c.line })
                .opacity(alpha)
                .animate(gentle(t));

            if is_front {
                layer = layer
                    .enter(slide_slip())
                    .exit(slide_exit(t))
                    .hover_fill(hover_surface(t, c.raised))
                    .animate(quick(t))
                    .child(
                        row()
                            .w_full()
                            .align(Align::Center)
                            .gap(8.0)
                            .child(
                                row()
                                    .pad_xy(8.0, 2.0)
                                    .radius(t.radii.pill)
                                    .fill(tone_tint(t, Tone::Accent))
                                    .child(
                                        text(card.tag.clone())
                                            .font_size(11.0)
                                            .weight(t.text.weight.medium)
                                            .color(tone_ink(t, Tone::Accent)),
                                    ),
                            )
                            .child(el().grow(1.0))
                            .child(
                                text(format!("{} / {}", active + 1, total))
                                    .family(Family::Mono)
                                    .font_size(11.0)
                                    .color(c.text_muted),
                            ),
                    )
                    .child(
                        text(card.title.clone())
                            .font_size(14.0)
                            .weight(t.text.weight.semibold)
                            .color(c.text_strong),
                    )
                    .child(
                        text(card.body.clone())
                            .font_size(12.0)
                            .color(c.text_body)
                            .grow(1.0),
                    )
                    .child(
                        text(card.footer.clone())
                            .font_size(11.5)
                            .color(c.text_muted),
                    );

                if let Some(on_ch) = self.on_change.clone() {
                    layer = pressable(
                        t,
                        layer
                            .key(format!("{k}-front"))
                            .role(Role::Button)
                            .label(format!("Cycle card {}", card.title))
                            .on_press_with(move |s, a| on_ch(s, a, next_idx)),
                        false,
                    );
                }
            }

            deck = deck.child(layer);
        }

        let nav_btn = |slug: &str, ic: Builtin, target: usize, lbl: &str| {
            let on_ch = self.on_change.clone();
            let mut b = row()
                .key(format!("{k}-{slug}"))
                .role(Role::Button)
                .label(lbl)
                .size(28.0, 28.0)
                .center()
                .radius(t.radii.medium)
                .fill(c.sunken)
                .hover_fill(hover_surface(t, c.sunken))
                .pressed_fill(held(t))
                .border(1.0, control_border(t))
                .animate(quick(t))
                .child(icon(ic).size(13.0).color(c.text_strong).el());
            if let Some(cb) = on_ch {
                b = b.on_press_with(move |s, a| cb(s, a, target));
            }
            pressable(t, b, total <= 1)
        };

        let mut dots = row().align(Align::Center).gap(6.0);
        for i in 0..total {
            let is_active = i == active;
            let on_ch = self.on_change.clone();
            let mut dot = el()
                .key(format!("{k}-dot-{i}"))
                .role(Role::Button)
                .label(format!("Card {}", i + 1))
                .w(if is_active { 18.0 } else { 7.0 })
                .h(7.0)
                .radius(t.radii.pill)
                .fill(if is_active { c.accent } else { c.line_strong })
                .animate(slip_spring());
            if let Some(cb) = on_ch {
                dot = dot.on_press_with(move |s, a| cb(s, a, i));
            }
            dots = dots.child(pressable(t, dot, false));
        }

        let controls = row()
            .w_full()
            .align(Align::Center)
            .gap(8.0)
            .child(dots)
            .child(el().grow(1.0))
            .child(nav_btn(
                "prev",
                Builtin::ChevronLeft,
                prev_idx,
                "Previous card",
            ))
            .child(nav_btn(
                "next",
                Builtin::ChevronRight,
                next_idx,
                "Next card",
            ));

        col()
            .key(self.key)
            .w_full()
            .pad(t.spacing.s4)
            .gap(10.0)
            .fill(c.raised)
            .border(1.0, c.line)
            .radius(t.radii.large)
            .child(deck)
            .child(controls)
    }
}

// ---------------------------------------------------------------------------
// 5. OrbitDiagram (Concentric Orbital Integration Map with GPU Vector Rings)
// ---------------------------------------------------------------------------

/// One satellite node placed on an orbital ring inside [`OrbitDiagram`].
#[derive(Clone, Debug, PartialEq)]
pub struct OrbitNode {
    /// Short service or module name.
    pub name: String,
    /// Integration detail shown in the live inspector below the rings.
    pub detail: String,
    /// Solar Linear icon for the satellite badge.
    pub icon: Builtin,
    /// Ring index (`0` = inner ring, `1` = outer ring).
    pub ring: u8,
    /// Angle in degrees (`0` = right, `90` = bottom, `270` = top).
    pub angle_deg: f32,
}

impl OrbitNode {
    /// Creates an orbital satellite node.
    pub fn new(
        name: impl Into<String>,
        detail: impl Into<String>,
        icon: Builtin,
        ring: u8,
        angle_deg: f32,
    ) -> OrbitNode {
        OrbitNode {
            name: name.into(),
            detail: detail.into(),
            icon,
            ring: ring.min(1),
            angle_deg,
        }
    }
}

/// Computes the `(x, y)` center of an orbital satellite node around `(cx, cy)` at `radius`.
pub fn orbit_node_position(cx: f32, cy: f32, radius: f32, angle_deg: f32) -> Point {
    let rad = angle_deg.to_radians();
    Point::new(cx + radius * rad.cos(), cy + radius * rad.sin())
}

fn circle_ring_path(cx: f32, cy: f32, radius: f32, steps: usize) -> Path {
    let mut p = Path::new();
    let n = steps.max(16);
    for i in 0..=n {
        let a = (i as f32 / n as f32) * TAU;
        let pt = Point::new(cx + radius * a.cos(), cy + radius * a.sin());
        if i == 0 {
            p.move_to(pt);
        } else {
            p.line_to(pt);
        }
    }
    p.close();
    p
}

/// Concentric GPU vector orbital integration map (`Magic UI Orbiting Circles`) at `0 Hz` idle CPU.
pub struct OrbitDiagram<S> {
    key: Key,
    hub_label: String,
    nodes: Vec<OrbitNode>,
    selected: usize,
    on_select: Option<Handler<S, usize>>,
}

impl<S: 'static> OrbitDiagram<S> {
    /// Creates an orbital diagram centered on `hub_label` with `selected` node highlighted.
    pub fn new(
        key: impl Into<Key>,
        hub_label: impl Into<String>,
        nodes: impl IntoIterator<Item = OrbitNode>,
        selected: usize,
    ) -> OrbitDiagram<S> {
        OrbitDiagram {
            key: key.into(),
            hub_label: hub_label.into(),
            nodes: nodes.into_iter().collect(),
            selected,
            on_select: None,
        }
    }

    /// Called with the node index when a satellite node is pressed.
    pub fn on_select(mut self, f: impl Fn(&mut S, &mut weft::Act, usize) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Builds the orbital diagram element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let k = self.key.as_str().to_owned();

        let stage_w = 300.0f32;
        let stage_h = 224.0f32;
        let center_x = stage_w * 0.5;
        let center_y = stage_h * 0.5;
        let inner_r = 56.0f32;
        let outer_r = 92.0f32;
        let view = Rect::new(0.0, 0.0, stage_w, stage_h);

        let sel_idx = if self.nodes.is_empty() {
            0
        } else {
            self.selected.min(self.nodes.len() - 1)
        };

        let inner_ring = circle_ring_path(center_x, center_y, inner_r, 48);
        let outer_ring = circle_ring_path(center_x, center_y, outer_r, 64);

        let mut spoke = Path::new();
        if let Some(sel_node) = self.nodes.get(sel_idx) {
            let r = if sel_node.ring == 0 { inner_r } else { outer_r };
            let pt = orbit_node_position(center_x, center_y, r, sel_node.angle_deg);
            spoke.move_to(Point::new(center_x, center_y)).line_to(pt);
        }

        let mut stage = el()
            .size(stage_w, stage_h)
            .shrink(0.0)
            .child(
                path(inner_ring)
                    .view_box(view)
                    .path_stroke(c.line_strong.with_alpha(0.75), 1.25)
                    .size(stage_w, stage_h)
                    .absolute()
                    .left(0.0)
                    .top(0.0),
            )
            .child(
                path(outer_ring)
                    .view_box(view)
                    .path_stroke(c.line_strong.with_alpha(0.55), 1.25)
                    .size(stage_w, stage_h)
                    .absolute()
                    .left(0.0)
                    .top(0.0),
            )
            .child(
                path(spoke)
                    .view_box(view)
                    .path_stroke(c.accent, 2.0)
                    .size(stage_w, stage_h)
                    .absolute()
                    .left(0.0)
                    .top(0.0),
            )
            .child(
                col()
                    .absolute()
                    .left(center_x - 28.0)
                    .top(center_y - 28.0)
                    .size(56.0, 56.0)
                    .center()
                    .gap(2.0)
                    .radius(28.0)
                    .fill(tone_tint(t, Tone::Accent))
                    .border(1.5, c.accent)
                    .child(icon(Builtin::Blocks).size(15.0).color(c.accent).el())
                    .child(
                        text(self.hub_label)
                            .font_size(11.0)
                            .weight(t.text.weight.semibold)
                            .color(tone_ink(t, Tone::Accent)),
                    ),
            );

        for (i, node) in self.nodes.iter().enumerate() {
            let r = if node.ring == 0 { inner_r } else { outer_r };
            let pt = orbit_node_position(center_x, center_y, r, node.angle_deg);
            let is_sel = i == sel_idx;
            let on_sel = self.on_select.clone();
            let mut tile = row()
                .key(format!("{k}-node-{i}"))
                .role(Role::Button)
                .label(node.name.clone())
                .absolute()
                .left(pt.x - 17.0)
                .top(pt.y - 17.0)
                .size(34.0, 34.0)
                .center()
                .radius(17.0)
                .fill(if is_sel { c.accent } else { c.raised })
                .hover_fill(if is_sel {
                    c.accent.mix(Color::WHITE, 0.08)
                } else {
                    hover_surface(t, c.raised)
                })
                .border(1.5, if is_sel { c.accent } else { control_border(t) })
                .animate(slip_spring())
                .child(
                    icon(node.icon)
                        .size(15.0)
                        .color(if is_sel { c.on_accent } else { c.text_strong })
                        .el(),
                );
            if let Some(cb) = on_sel {
                tile = tile.on_press_with(move |s, a| cb(s, a, i));
            }
            stage = stage.child(pressable(t, tile, false));
        }

        let mut root = col()
            .key(self.key)
            .w_full()
            .pad(t.spacing.s4)
            .gap(10.0)
            .align(Align::Center)
            .fill(c.raised)
            .border(1.0, c.line)
            .radius(t.radii.large)
            .child(stage);

        if let Some(node) = self.nodes.get(sel_idx) {
            root = root.child(
                row()
                    .key(format!("{k}-insp-{sel_idx}"))
                    .w_full()
                    .align(Align::Center)
                    .gap(10.0)
                    .pad_xy(12.0, 8.0)
                    .radius(t.radii.medium)
                    .fill(c.sunken)
                    .border(1.0, c.line)
                    .enter(reveal_slip(3.0))
                    .child(icon(node.icon).size(15.0).color(c.accent).el())
                    .child(
                        col()
                            .grow(1.0)
                            .min_w(0.0)
                            .gap(2.0)
                            .child(
                                text(node.name.clone())
                                    .font_size(12.5)
                                    .weight(t.text.weight.semibold)
                                    .color(c.text_strong),
                            )
                            .child(
                                text(node.detail.clone())
                                    .font_size(11.5)
                                    .color(c.text_muted),
                            ),
                    )
                    .child(
                        text(if node.ring == 0 {
                            "Inner ring"
                        } else {
                            "Outer ring"
                        })
                        .font_size(11.0)
                        .color(c.text_muted),
                    ),
            );
        }

        root
    }
}

// ---------------------------------------------------------------------------
// 6. MultiViewSheet (Nested Family-Drawer Multi-View Panel Switcher)
// ---------------------------------------------------------------------------

/// One selectable drill-down row inside a [`SheetView`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SheetAction {
    /// Target view id or action key passed to `on_select`.
    pub id: String,
    /// Row label.
    pub label: String,
    /// Short secondary caption.
    pub detail: String,
    /// Leading Solar Linear icon.
    pub icon: Builtin,
    /// Whether selecting this row navigates deeper (displays trailing chevron).
    pub navigates: bool,
}

impl SheetAction {
    /// Creates a row inside a [`SheetView`].
    pub fn new(
        id: impl Into<String>,
        label: impl Into<String>,
        detail: impl Into<String>,
        icon: Builtin,
        navigates: bool,
    ) -> SheetAction {
        SheetAction {
            id: id.into(),
            label: label.into(),
            detail: detail.into(),
            icon,
            navigates,
        }
    }
}

/// One named view displayed inside [`MultiViewSheet`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SheetView {
    /// Stable view identifier.
    pub id: String,
    /// View heading.
    pub title: String,
    /// Supporting subtitle.
    pub subtitle: String,
    /// Rows rendered inside this view.
    pub actions: Vec<SheetAction>,
}

impl SheetView {
    /// Creates a sheet view.
    pub fn new(
        id: impl Into<String>,
        title: impl Into<String>,
        subtitle: impl Into<String>,
        actions: impl IntoIterator<Item = SheetAction>,
    ) -> SheetView {
        SheetView {
            id: id.into(),
            title: title.into(),
            subtitle: subtitle.into(),
            actions: actions.into_iter().collect(),
        }
    }
}

/// Nested multi-view panel switcher with animated back navigation (`Cult UI family-drawer`).
pub struct MultiViewSheet<S> {
    key: Key,
    view: SheetView,
    depth: usize,
    on_back: Option<Action<S>>,
    on_select: Option<Handler<S, String>>,
}

impl<S: 'static> MultiViewSheet<S> {
    /// Creates a multi-view sheet showing `view` at stack `depth` (`0` = root view).
    pub fn new(key: impl Into<Key>, view: SheetView, depth: usize) -> MultiViewSheet<S> {
        MultiViewSheet {
            key: key.into(),
            view,
            depth,
            on_back: None,
            on_select: None,
        }
    }

    /// Called when the Back button is pressed (visible when `depth > 0`).
    pub fn on_back(mut self, f: impl Fn(&mut S, &mut weft::Act) + 'static) -> Self {
        self.on_back = Some(Rc::new(f));
        self
    }

    /// Called with the clicked [`SheetAction::id`].
    pub fn on_select(mut self, f: impl Fn(&mut S, &mut weft::Act, String) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Builds the multi-view sheet element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let k = self.key.as_str().to_owned();

        let mut header = row().w_full().align(Align::Center).gap(8.0);
        if self.depth > 0 {
            let mut back_btn = row()
                .key(format!("{k}-back"))
                .role(Role::Button)
                .label("Back")
                .align(Align::Center)
                .gap(4.0)
                .pad_xy(8.0, 5.0)
                .radius(t.radii.small)
                .fill(c.sunken)
                .hover_fill(hover_surface(t, c.sunken))
                .border(1.0, control_border(t))
                .animate(quick(t))
                .child(
                    icon(Builtin::ChevronLeft)
                        .size(12.0)
                        .color(c.text_strong)
                        .el(),
                )
                .child(
                    text("Back")
                        .font_size(11.5)
                        .weight(t.text.weight.medium)
                        .color(c.text_strong),
                );
            if let Some(cb) = self.on_back.clone() {
                back_btn = back_btn.on_press_with(move |s, a| cb(s, a));
            }
            header = header.child(pressable(t, back_btn, false));
        }

        header = header
            .child(
                col()
                    .grow(1.0)
                    .min_w(0.0)
                    .gap(2.0)
                    .child(
                        text(self.view.title)
                            .font_size(13.5)
                            .weight(t.text.weight.semibold)
                            .color(c.text_strong),
                    )
                    .child(text(self.view.subtitle).font_size(11.5).color(c.text_muted)),
            )
            .child(
                text(format!("Level {}", self.depth + 1))
                    .shrink(0.0)
                    .wrap(false)
                    .family(Family::Mono)
                    .font_size(11.0)
                    .color(c.text_muted),
            );

        let mut list = col()
            .key(format!("{k}-view-{}", self.view.id))
            .w_full()
            .gap(6.0)
            .enter(reveal_slip(5.0));

        for act in self.view.actions {
            let act_id = act.id.clone();
            let on_sel = self.on_select.clone();
            let mut row_el = row()
                .key(format!("{k}-item-{}", act.id))
                .role(Role::Button)
                .label(act.label.clone())
                .w_full()
                .align(Align::Center)
                .gap(10.0)
                .pad_xy(12.0, 9.0)
                .radius(t.radii.medium)
                .fill(c.sunken)
                .hover_fill(hover_surface(t, c.sunken))
                .pressed_fill(held_surface(t, c.sunken))
                .border(1.0, c.line)
                .animate(quick(t))
                .child(icon(act.icon).size(15.0).color(c.accent).el())
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(2.0)
                        .child(
                            text(act.label)
                                .font_size(12.5)
                                .weight(t.text.weight.medium)
                                .color(c.text_strong),
                        )
                        .child(text(act.detail).font_size(11.5).color(c.text_muted)),
                );
            if act.navigates {
                row_el = row_el.child(
                    icon(Builtin::ChevronRight)
                        .size(13.0)
                        .color(c.text_muted)
                        .el(),
                );
            }
            if let Some(cb) = on_sel {
                row_el = row_el.on_press_with(move |s, a| cb(s, a, act_id.clone()));
            }
            list = list.child(pressable(t, row_el, false));
        }

        let mut root = col()
            .key(self.key)
            .w_full()
            .pad(t.spacing.s4)
            .gap(12.0)
            .fill(c.raised)
            .border(1.0, c.line)
            .radius(t.radii.large)
            .child(header)
            .child(el().w_full().h(1.0).fill(c.line))
            .child(list);

        if self.depth > 0
            && let Some(on_back) = self.on_back
        {
            root = root.on_key_with(move |s, a: &mut Act, ev: &KeyEvent| {
                if ev.key == "Escape" && !ev.mods.ctrl && !ev.mods.alt && !ev.mods.cmd {
                    on_back(s, a);
                    return true;
                }
                false
            });
        }

        root
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn card_stack_offsets_decrease_opacity_with_depth() {
        let (y0, x0, a0) = card_stack_offset(0);
        let (y1, x1, a1) = card_stack_offset(1);
        let (y2, x2, a2) = card_stack_offset(2);
        assert!(y0 > y1 && y1 > y2);
        assert!(x0 < x1 && x1 < x2);
        assert!(a0 > a1 && a1 > a2);
    }

    #[test]
    fn orbit_node_position_matches_cardinal_angles() {
        let right = orbit_node_position(100.0, 100.0, 50.0, 0.0);
        let bottom = orbit_node_position(100.0, 100.0, 50.0, 90.0);
        assert!((right.x - 150.0).abs() < 0.01);
        assert!((right.y - 100.0).abs() < 0.01);
        assert!((bottom.x - 100.0).abs() < 0.01);
        assert!((bottom.y - 150.0).abs() < 0.01);
    }

    #[test]
    fn feedback_mood_labels_are_non_empty() {
        for m in FeedbackMood::ALL {
            assert!(!m.label().is_empty());
        }
    }
}
