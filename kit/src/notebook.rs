//! [`Notebook`]: interactive multi-cell computational notebook composing syntax-highlighted
//! [`CodeEditor`] code cells, live-rendered Markdown + LaTeX ([`Mdx`] / `weft_md::Markdown`)
//! cells, execution counters, cell reordering, and rich multi-MIME outputs (text, Markdown/LaTeX,
//! structured tables, JSON, and error tracebacks).

use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Color, Cx, El, Family, Key, Role, col, el, icon, row, text, wrap_row,
};
use weft_md::Markdown;

use crate::button::{Button, ButtonSize, ButtonVariant, IconButton};
use crate::card::{CardStyle, card_frame};
use crate::choice::Tone;
use crate::code_editor::{CodeEditor, IndentStyle};
use crate::divider::Divider;
use crate::look::{Action, Handler, quick};
use crate::mdx::Mdx;
use crate::tag::{Tag, TagSize};

/// Kind of cell in a [`Notebook`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CellKind {
    /// Executable source-code cell.
    #[default]
    Code,
    /// Prose + LaTeX math + MDX cell (renders live or edits as Markdown).
    Markdown,
    /// Unformatted plain-text cell.
    Raw,
}

/// Rich output block produced by running a [`NotebookCell`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CellOutput {
    /// Plain stdout / value text block.
    Text(String),
    /// Markdown + LaTeX math rich output rendered via `weft_md::Markdown`.
    Markdown(String),
    /// Tabular output with column headers and rows.
    Table {
        /// Column headings.
        headers: Vec<String>,
        /// Row cells matching `headers`.
        rows: Vec<Vec<String>>,
    },
    /// Formatted JSON output block.
    Json(String),
    /// Runtime error with name, message, and optional traceback lines.
    Error {
        /// Error class or type name.
        name: String,
        /// Summary error message.
        message: String,
        /// Stack trace lines.
        traceback: Vec<String>,
    },
}

/// One cell in a [`NotebookModel`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotebookCell {
    /// Stable cell identifier.
    pub id: String,
    /// Cell kind (`Code`, `Markdown`, or `Raw`).
    pub kind: CellKind,
    /// Syntax language name for `Code` cells (e.g. `"rust"`, `"python"`).
    pub language: String,
    /// Cell source text.
    pub source: String,
    /// Execution counter displayed in the gutter (`[1]`), if executed.
    pub execution_count: Option<u32>,
    /// True while this cell is actively executing (`[*]`).
    pub running: bool,
    /// Output blocks attached below the cell.
    pub outputs: Vec<CellOutput>,
    /// Whether the cell's body & outputs are collapsed.
    pub collapsed: bool,
    /// For `Markdown` cells: `true` edits raw source, `false` renders live Markdown+LaTeX.
    pub editing: bool,
}

impl NotebookCell {
    /// Creates a `Code` cell with language tag and source.
    pub fn code(
        id: impl Into<String>,
        language: impl Into<String>,
        source: impl Into<String>,
    ) -> NotebookCell {
        NotebookCell {
            id: id.into(),
            kind: CellKind::Code,
            language: language.into(),
            source: source.into(),
            execution_count: None,
            running: false,
            outputs: Vec::new(),
            collapsed: false,
            editing: true,
        }
    }

    /// Creates a `Markdown` + LaTeX cell (rendered preview by default).
    pub fn markdown(id: impl Into<String>, source: impl Into<String>) -> NotebookCell {
        NotebookCell {
            id: id.into(),
            kind: CellKind::Markdown,
            language: "markdown".into(),
            source: source.into(),
            execution_count: None,
            running: false,
            outputs: Vec::new(),
            collapsed: false,
            editing: false,
        }
    }

    /// Creates a `Raw` plain-text cell.
    pub fn raw(id: impl Into<String>, source: impl Into<String>) -> NotebookCell {
        NotebookCell {
            id: id.into(),
            kind: CellKind::Raw,
            language: "text".into(),
            source: source.into(),
            execution_count: None,
            running: false,
            outputs: Vec::new(),
            collapsed: false,
            editing: true,
        }
    }

    /// Sets the execution count.
    pub fn execution_count(mut self, n: u32) -> Self {
        self.execution_count = Some(n);
        self
    }

    /// Appends one output block.
    pub fn output(mut self, out: CellOutput) -> Self {
        self.outputs.push(out);
        self
    }

    /// Replaces the cell's outputs.
    pub fn outputs(mut self, outs: impl IntoIterator<Item = CellOutput>) -> Self {
        self.outputs = outs.into_iter().collect();
        self
    }

    /// Sets editing mode for Markdown cells.
    pub fn editing(mut self, on: bool) -> Self {
        self.editing = on;
        self
    }

    /// Sets collapsed state.
    pub fn collapsed(mut self, on: bool) -> Self {
        self.collapsed = on;
        self
    }
}

/// Stateful model holding a [`Notebook`]'s cells, selection, and execution counter.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NotebookModel {
    /// Ordered notebook cells.
    pub cells: Vec<NotebookCell>,
    /// Currently active cell index.
    pub active: Option<usize>,
    /// Next execution count assigned when a code cell finishes running.
    pub next_exec: u32,
    /// True while the kernel is executing.
    pub kernel_busy: bool,
    next_id: u32,
}

impl NotebookModel {
    /// Creates a model populated with `cells`.
    pub fn new(cells: impl IntoIterator<Item = NotebookCell>) -> NotebookModel {
        let cells: Vec<NotebookCell> = cells.into_iter().collect();
        let max_exec = cells
            .iter()
            .filter_map(|c| c.execution_count)
            .max()
            .unwrap_or(0);
        let active = (!cells.is_empty()).then_some(0);
        let next_id = (cells.len() as u32).saturating_add(1);
        NotebookModel {
            cells,
            active,
            next_exec: max_exec + 1,
            kernel_busy: false,
            next_id,
        }
    }

    /// Selects cell `idx` if in range.
    pub fn select(&mut self, idx: usize) {
        if idx < self.cells.len() {
            self.active = Some(idx);
        }
    }

    /// Updates the source text of cell `idx`.
    pub fn set_source(&mut self, idx: usize, source: String) {
        if let Some(cell) = self.cells.get_mut(idx) {
            cell.source = source;
        }
    }

    /// Inserts a new empty cell of `kind` after `after` (or at the end) and selects it.
    pub fn add_cell(&mut self, kind: CellKind, after: Option<usize>, language: &str) -> usize {
        let id = format!("cell-{}", self.next_id);
        self.next_id = self.next_id.saturating_add(1);
        let cell = match kind {
            CellKind::Code => NotebookCell::code(id, language, ""),
            CellKind::Markdown => NotebookCell::markdown(id, "").editing(true),
            CellKind::Raw => NotebookCell::raw(id, ""),
        };
        let insert_at = after
            .map(|i| (i + 1).min(self.cells.len()))
            .unwrap_or(self.cells.len());
        self.cells.insert(insert_at, cell);
        self.active = Some(insert_at);
        insert_at
    }

    /// Deletes cell `idx` and keeps `active` valid.
    pub fn delete_cell(&mut self, idx: usize) {
        if idx >= self.cells.len() {
            return;
        }
        self.cells.remove(idx);
        self.active = if self.cells.is_empty() {
            None
        } else {
            Some(idx.min(self.cells.len() - 1))
        };
    }

    /// Moves a cell from `from` to `to` and tracks `active`.
    pub fn move_cell(&mut self, from: usize, to: usize) {
        if from >= self.cells.len() || to >= self.cells.len() || from == to {
            return;
        }
        let cell = self.cells.remove(from);
        self.cells.insert(to, cell);
        self.active = Some(to);
    }

    /// Toggles collapsed state on cell `idx`.
    pub fn toggle_collapse(&mut self, idx: usize) {
        if let Some(cell) = self.cells.get_mut(idx) {
            cell.collapsed = !cell.collapsed;
        }
    }

    /// Toggles edit vs rendered preview on a Markdown cell.
    pub fn toggle_edit(&mut self, idx: usize) {
        if let Some(cell) = self.cells.get_mut(idx) {
            cell.editing = !cell.editing;
        }
    }

    /// Records the outputs of executing cell `idx`, advancing `next_exec`.
    pub fn record_run(&mut self, idx: usize, outputs: Vec<CellOutput>) {
        if let Some(cell) = self.cells.get_mut(idx) {
            cell.running = false;
            if cell.kind == CellKind::Code {
                cell.execution_count = Some(self.next_exec);
                self.next_exec = self.next_exec.saturating_add(1);
                cell.outputs = outputs;
            } else if cell.kind == CellKind::Markdown {
                cell.editing = false;
            }
        }
    }

    /// Clears all cell outputs and resets execution counts.
    pub fn clear_outputs(&mut self) {
        for cell in &mut self.cells {
            cell.outputs.clear();
            cell.execution_count = None;
            cell.running = false;
        }
        self.next_exec = 1;
    }

    /// Resets kernel execution counts while preserving cell sources.
    pub fn restart(&mut self) {
        self.clear_outputs();
        self.kernel_busy = false;
    }
}

/// Caller-supplied localized labels for [`Notebook`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NotebookLabels {
    /// Accessible region label.
    pub region: String,
    /// Kernel display name (e.g. `"Rust kernel"`).
    pub kernel_name: String,
    /// Kernel status text (e.g. `"Idle"` or `"Busy"`).
    pub kernel_status: String,
    /// Run single cell button label.
    pub run: String,
    /// Run all cells button label.
    pub run_all: String,
    /// Restart kernel button label.
    pub restart: String,
    /// Clear all outputs button label.
    pub clear_outputs: String,
    /// Add code cell button label.
    pub add_code: String,
    /// Add markdown cell button label.
    pub add_markdown: String,
    /// Move cell up accessible label.
    pub move_up: String,
    /// Move cell down accessible label.
    pub move_down: String,
    /// Collapse cell accessible label.
    pub collapse: String,
    /// Expand cell accessible label.
    pub expand: String,
    /// Edit markdown cell button label.
    pub edit: String,
    /// Preview markdown cell button label.
    pub preview: String,
    /// Delete cell accessible label.
    pub delete: String,
    /// Badge text for code cells.
    pub code_badge: String,
    /// Badge text for markdown cells.
    pub markdown_badge: String,
    /// Badge text for raw cells.
    pub raw_badge: String,
    /// Placeholder text shown for an empty markdown preview.
    pub empty_cell: String,
}

/// Interactive computational notebook with code cells, live Markdown + LaTeX cells,
/// execution gutters, toolbar controls, and rich multi-MIME outputs.
pub struct Notebook<'a, S> {
    key: Key,
    model: &'a NotebookModel,
    labels: NotebookLabels,
    on_select: Option<Handler<S, usize>>,
    on_change: Option<Handler<S, (usize, String)>>,
    on_run: Option<Handler<S, usize>>,
    on_run_all: Option<Action<S>>,
    on_restart: Option<Action<S>>,
    on_clear_outputs: Option<Action<S>>,
    on_add_cell: Option<Handler<S, CellKind>>,
    on_delete_cell: Option<Handler<S, usize>>,
    on_move_cell: Option<Handler<S, (usize, usize)>>,
    on_toggle_collapse: Option<Handler<S, usize>>,
    on_toggle_edit: Option<Handler<S, usize>>,
}

impl<'a, S: 'static> Notebook<'a, S> {
    /// Creates a notebook view bound to `model`.
    pub fn new(
        key: impl Into<Key>,
        model: &'a NotebookModel,
        labels: NotebookLabels,
    ) -> Notebook<'a, S> {
        Notebook {
            key: key.into(),
            model,
            labels,
            on_select: None,
            on_change: None,
            on_run: None,
            on_run_all: None,
            on_restart: None,
            on_clear_outputs: None,
            on_add_cell: None,
            on_delete_cell: None,
            on_move_cell: None,
            on_toggle_collapse: None,
            on_toggle_edit: None,
        }
    }

    /// Called when the user focuses or clicks a cell.
    pub fn on_select(mut self, f: impl Fn(&mut S, &mut Act, usize) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Called with `(cell_index, new_source)` as the user edits a cell.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, (usize, String)) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Called with the cell index when a cell's Run button is pressed.
    pub fn on_run(mut self, f: impl Fn(&mut S, &mut Act, usize) + 'static) -> Self {
        self.on_run = Some(Rc::new(f));
        self
    }

    /// Called when the toolbar Run All button is pressed.
    pub fn on_run_all(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_run_all = Some(Rc::new(f));
        self
    }

    /// Called when the toolbar Restart button is pressed.
    pub fn on_restart(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_restart = Some(Rc::new(f));
        self
    }

    /// Called when the toolbar Clear Outputs button is pressed.
    pub fn on_clear_outputs(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_clear_outputs = Some(Rc::new(f));
        self
    }

    /// Called when a toolbar `+ Code` or `+ Markdown` button is pressed.
    pub fn on_add_cell(mut self, f: impl Fn(&mut S, &mut Act, CellKind) + 'static) -> Self {
        self.on_add_cell = Some(Rc::new(f));
        self
    }

    /// Called when a cell's Delete button is pressed.
    pub fn on_delete_cell(mut self, f: impl Fn(&mut S, &mut Act, usize) + 'static) -> Self {
        self.on_delete_cell = Some(Rc::new(f));
        self
    }

    /// Called with `(from, to)` when a cell's Move Up / Move Down button is pressed.
    pub fn on_move_cell(mut self, f: impl Fn(&mut S, &mut Act, (usize, usize)) + 'static) -> Self {
        self.on_move_cell = Some(Rc::new(f));
        self
    }

    /// Called when a cell's Collapse / Expand toggle is pressed.
    pub fn on_toggle_collapse(mut self, f: impl Fn(&mut S, &mut Act, usize) + 'static) -> Self {
        self.on_toggle_collapse = Some(Rc::new(f));
        self
    }

    /// Called when a Markdown cell's Edit / Preview button is pressed.
    pub fn on_toggle_edit(mut self, f: impl Fn(&mut S, &mut Act, usize) + 'static) -> Self {
        self.on_toggle_edit = Some(Rc::new(f));
        self
    }

    /// Builds the notebook element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let k = self.key.as_str().to_string();
        let total = self.model.cells.len();

        // Top kernel toolbar.
        let status_color = if self.model.kernel_busy {
            c.warning
        } else {
            c.success
        };
        let mut toolbar = wrap_row()
            .w_full()
            .pad_xy(t.spacing.s3, t.spacing.s2)
            .pad_end(t.spacing.s2)
            .gap(t.spacing.s2)
            .align(Align::Center)
            .fill(c.sunken)
            .child(
                row()
                    .align(Align::Center)
                    .gap(6.0)
                    .child(el().w(8.0).h(8.0).radius(4.0).fill(status_color))
                    .child(
                        text(self.labels.kernel_name.clone())
                            .font_size(t.text.xs.size)
                            .weight(t.text.weight.semibold)
                            .color(c.text_strong),
                    )
                    .child(
                        Tag::new(self.labels.kernel_status.clone())
                            .tone(if self.model.kernel_busy {
                                Tone::Warning
                            } else {
                                Tone::Success
                            })
                            .size(TagSize::XSmall)
                            .build(cx),
                    ),
            )
            .child(el().grow(1.0).w(0.0));

        if let Some(cb) = self.on_run_all {
            toolbar = toolbar.child(
                Button::new(format!("{k}:run-all"), self.labels.run_all.clone())
                    .variant(ButtonVariant::Primary)
                    .size(ButtonSize::XSmall)
                    .icon(Builtin::Play)
                    .on_press(move |s, a| cb(s, a))
                    .build(cx),
            );
        }
        if let Some(cb) = self.on_add_cell.as_ref().map(Rc::clone) {
            let cb_code = Rc::clone(&cb);
            let cb_md = cb;
            toolbar = toolbar
                .child(
                    Button::new(format!("{k}:add-code"), self.labels.add_code.clone())
                        .variant(ButtonVariant::Secondary)
                        .size(ButtonSize::XSmall)
                        .icon(Builtin::Plus)
                        .on_press(move |s, a| cb_code(s, a, CellKind::Code))
                        .build(cx),
                )
                .child(
                    Button::new(format!("{k}:add-md"), self.labels.add_markdown.clone())
                        .variant(ButtonVariant::Secondary)
                        .size(ButtonSize::XSmall)
                        .icon(Builtin::Plus)
                        .on_press(move |s, a| cb_md(s, a, CellKind::Markdown))
                        .build(cx),
                );
        }
        if let Some(cb) = self.on_clear_outputs {
            toolbar = toolbar.child(
                Button::new(format!("{k}:clear"), self.labels.clear_outputs.clone())
                    .variant(ButtonVariant::Ghost)
                    .size(ButtonSize::XSmall)
                    .on_press(move |s, a| cb(s, a))
                    .build(cx),
            );
        }
        if let Some(cb) = self.on_restart {
            toolbar = toolbar.child(
                Button::new(format!("{k}:restart"), self.labels.restart.clone())
                    .variant(ButtonVariant::Ghost)
                    .size(ButtonSize::XSmall)
                    .icon(Builtin::Refresh)
                    .on_press(move |s, a| cb(s, a))
                    .build(cx),
            );
        }

        // Render each cell.
        let mut cells_col = col().w_full().pad(t.spacing.s3).gap(t.spacing.s3);
        for (idx, cell) in self.model.cells.iter().enumerate() {
            let is_active = self.model.active == Some(idx);
            let gutter_text = match cell.kind {
                CellKind::Code => {
                    if cell.running {
                        "[*]".to_string()
                    } else if let Some(n) = cell.execution_count {
                        format!("[{n}]")
                    } else {
                        "[ ]".to_string()
                    }
                }
                CellKind::Markdown => "MD".to_string(),
                CellKind::Raw => "RAW".to_string(),
            };
            let kind_badge = match cell.kind {
                CellKind::Code => {
                    if cell.language.is_empty() {
                        self.labels.code_badge.clone()
                    } else {
                        cell.language.clone()
                    }
                }
                CellKind::Markdown => self.labels.markdown_badge.clone(),
                CellKind::Raw => self.labels.raw_badge.clone(),
            };

            let mut head = row()
                .w_full()
                .pad_xy(t.spacing.s2, t.spacing.s1)
                .pad_end(t.spacing.s1)
                .align(Align::Center)
                .gap(t.spacing.s2)
                .fill(if is_active {
                    c.accent.with_alpha(0.06)
                } else {
                    c.sunken
                })
                .child(
                    text(gutter_text)
                        .w(34.0)
                        .family(Family::Mono)
                        .font_size(t.text.xs.size)
                        .weight(t.text.weight.semibold)
                        .color(if cell.running {
                            c.warning
                        } else if is_active {
                            c.accent
                        } else {
                            c.text_muted
                        })
                        .wrap(false),
                )
                .child(
                    Tag::new(kind_badge)
                        .tone(match cell.kind {
                            CellKind::Code => Tone::Accent,
                            CellKind::Markdown => Tone::Success,
                            CellKind::Raw => Tone::Neutral,
                        })
                        .size(TagSize::XSmall)
                        .build(cx),
                )
                .child(el().grow(1.0).w(0.0));

            if cell.kind == CellKind::Code
                && let Some(cb) = self.on_run.as_ref().map(Rc::clone)
            {
                head = head.child(
                    Button::new(format!("{k}:run:{idx}"), self.labels.run.clone())
                        .variant(if is_active {
                            ButtonVariant::Primary
                        } else {
                            ButtonVariant::Secondary
                        })
                        .size(ButtonSize::XSmall)
                        .icon(Builtin::Play)
                        .on_press(move |s, a| cb(s, a, idx))
                        .build(cx),
                );
            }
            if cell.kind == CellKind::Markdown
                && let Some(cb) = self.on_toggle_edit.as_ref().map(Rc::clone)
            {
                let lbl = if cell.editing {
                    self.labels.preview.clone()
                } else {
                    self.labels.edit.clone()
                };
                head = head.child(
                    Button::new(format!("{k}:edit:{idx}"), lbl)
                        .variant(ButtonVariant::Ghost)
                        .size(ButtonSize::XSmall)
                        .icon(if cell.editing {
                            Builtin::Eye
                        } else {
                            Builtin::Pencil
                        })
                        .on_press(move |s, a| cb(s, a, idx))
                        .build(cx),
                );
            }
            if let Some(cb) = self.on_move_cell.as_ref().map(Rc::clone) {
                if idx > 0 {
                    let cb_up = Rc::clone(&cb);
                    head = head.child(
                        IconButton::new(
                            format!("{k}:up:{idx}"),
                            self.labels.move_up.clone(),
                            Builtin::ArrowUp,
                        )
                        .size(ButtonSize::XSmall)
                        .on_press(move |s, a| cb_up(s, a, (idx, idx - 1)))
                        .build(cx),
                    );
                }
                if idx + 1 < total {
                    head = head.child(
                        IconButton::new(
                            format!("{k}:down:{idx}"),
                            self.labels.move_down.clone(),
                            Builtin::ArrowDown,
                        )
                        .size(ButtonSize::XSmall)
                        .on_press(move |s, a| cb(s, a, (idx, idx + 1)))
                        .build(cx),
                    );
                }
            }
            if let Some(cb) = self.on_toggle_collapse.as_ref().map(Rc::clone) {
                head = head.child(
                    IconButton::new(
                        format!("{k}:fold:{idx}"),
                        if cell.collapsed {
                            self.labels.expand.clone()
                        } else {
                            self.labels.collapse.clone()
                        },
                        if cell.collapsed {
                            Builtin::ChevronRight
                        } else {
                            Builtin::ChevronDown
                        },
                    )
                    .size(ButtonSize::XSmall)
                    .on_press(move |s, a| cb(s, a, idx))
                    .build(cx),
                );
            }
            if let Some(cb) = self.on_delete_cell.as_ref().map(Rc::clone) {
                head = head.child(
                    IconButton::new(
                        format!("{k}:del:{idx}"),
                        self.labels.delete.clone(),
                        Builtin::Trash,
                    )
                    .size(ButtonSize::XSmall)
                    .on_press(move |s, a| cb(s, a, idx))
                    .build(cx),
                );
            }

            let mut cell_inner = col().w_full().child(head);
            if !cell.collapsed {
                cell_inner = cell_inner.child(Divider::horizontal().build(cx));
                match cell.kind {
                    CellKind::Code | CellKind::Raw => {
                        let line_count = cell.source.lines().count().max(2);
                        let min_h = ((line_count as f32) * 20.0 + 24.0).clamp(64.0, 260.0);
                        let mut ed =
                            CodeEditor::new(format!("{k}:ed:{idx}"), cell.id.clone(), &cell.source)
                                .language(if cell.language.is_empty() {
                                    "text"
                                } else {
                                    cell.language.as_str()
                                })
                                .indent(IndentStyle::Spaces(4))
                                .min_height(min_h);
                        if let Some(cb) = self.on_change.as_ref().map(Rc::clone) {
                            ed = ed.on_change(move |s, a, v| cb(s, a, (idx, v)));
                        }
                        cell_inner =
                            cell_inner.child(col().w_full().pad(t.spacing.s2).child(ed.build(cx)));
                    }
                    CellKind::Markdown => {
                        if cell.editing {
                            let line_count = cell.source.lines().count().max(2);
                            let min_h = ((line_count as f32) * 20.0 + 24.0).clamp(64.0, 240.0);
                            let mut ed = CodeEditor::new(
                                format!("{k}:md-ed:{idx}"),
                                cell.id.clone(),
                                &cell.source,
                            )
                            .language("markdown")
                            .min_height(min_h);
                            if let Some(cb) = self.on_change.as_ref().map(Rc::clone) {
                                ed = ed.on_change(move |s, a, v| cb(s, a, (idx, v)));
                            }
                            cell_inner = cell_inner
                                .child(col().w_full().pad(t.spacing.s2).child(ed.build(cx)));
                        } else if cell.source.trim().is_empty() {
                            cell_inner = cell_inner.child(
                                text(self.labels.empty_cell.clone())
                                    .pad(t.spacing.s3)
                                    .font_size(t.text.sm.size)
                                    .color(c.text_muted),
                            );
                        } else {
                            let mut md = Mdx::<S>::kit()
                                .apply(Markdown::new().key(format!("{k}:md-view:{idx}")));
                            md.set(&cell.source);
                            md.finish();
                            cell_inner = cell_inner.child(
                                col()
                                    .w_full()
                                    .pad_xy(t.spacing.s4, t.spacing.s3)
                                    .child(md.view(cx)),
                            );
                        }
                    }
                }

                // Rich multi-MIME cell outputs.
                if !cell.outputs.is_empty() {
                    let mut out_col = col()
                        .w_full()
                        .pad_xy(t.spacing.s3, t.spacing.s2)
                        .gap(t.spacing.s2)
                        .fill(c.sunken.with_alpha(0.65));
                    for (oi, out) in cell.outputs.iter().enumerate() {
                        out_col =
                            out_col.child(render_output(&format!("{k}:out:{idx}:{oi}"), out, cx));
                    }
                    cell_inner = cell_inner
                        .child(Divider::horizontal().build(cx))
                        .child(out_col);
                }
            }

            let accent_rail = el()
                .w(3.0)
                .shrink(0.0)
                .fill(if is_active {
                    c.accent
                } else {
                    Color::TRANSPARENT
                })
                .animate(quick(t));
            let mut cell_frame = card_frame(
                t,
                CardStyle::Panel,
                row()
                    .w_full()
                    .align(Align::Stretch)
                    .child(accent_rail)
                    .child(cell_inner.grow(1.0).min_w(0.0)),
            )
            .key(format!("{k}:cell:{}", cell.id))
            .w_full()
            .clip();
            if is_active {
                cell_frame = cell_frame.border(1.0, c.accent.with_alpha(0.55));
            }
            if let Some(cb) = self.on_select.as_ref().map(Rc::clone) {
                cell_frame = cell_frame.on_press_with(move |s, a| cb(s, a, idx));
            }
            cells_col = cells_col.child(cell_frame);
        }

        card_frame(t, CardStyle::Panel, col())
            .key(self.key)
            .role(Role::Region)
            .label(self.labels.region)
            .w_full()
            .clip()
            .child(toolbar)
            .child(Divider::horizontal().build(cx))
            .child(cells_col)
    }
}

fn render_output<S: 'static>(key: &str, out: &CellOutput, cx: &Cx) -> El<S> {
    let t = cx.theme();
    let c = &t.colors;
    match out {
        CellOutput::Text(s) => text(s.clone())
            .key(key.to_string())
            .family(Family::Mono)
            .font_size(t.text.xs.size)
            .line_height(t.text.sm.line)
            .color(c.text_body)
            .wrap(true),
        CellOutput::Markdown(src) => {
            let mut md = Mdx::<S>::kit().apply(Markdown::new().key(format!("{key}:md")));
            md.set(src);
            md.finish();
            col().key(key.to_string()).w_full().child(md.view(cx))
        }
        CellOutput::Json(raw) => col()
            .key(key.to_string())
            .w_full()
            .pad(t.spacing.s2)
            .radius(t.radii.small)
            .fill(c.raised)
            .border(1.0, c.line)
            .child(
                text(raw.clone())
                    .family(Family::Mono)
                    .font_size(t.text.xs.size)
                    .line_height(t.text.sm.line)
                    .color(c.text_strong)
                    .wrap(true),
            ),
        CellOutput::Table { headers, rows } => {
            let mut tbl = col()
                .key(key.to_string())
                .w_full()
                .radius(t.radii.small)
                .border(1.0, c.line)
                .fill(c.raised)
                .clip();
            if !headers.is_empty() {
                let mut hr = row()
                    .w_full()
                    .pad_xy(t.spacing.s2, t.spacing.s1)
                    .gap(t.spacing.s2)
                    .fill(c.sunken);
                for h in headers {
                    hr = hr.child(
                        text(h.clone())
                            .w(0.0)
                            .grow(1.0)
                            .min_w(0.0)
                            .font_size(t.text.xs.size)
                            .weight(t.text.weight.semibold)
                            .color(c.text_strong),
                    );
                }
                tbl = tbl.child(hr);
            }
            for (ri, r) in rows.iter().enumerate() {
                tbl = tbl.child(el().w_full().h(1.0).fill(c.line.with_alpha(0.55)));
                let mut rr = row()
                    .w_full()
                    .pad_xy(t.spacing.s2, t.spacing.s1)
                    .gap(t.spacing.s2)
                    .fill(if ri % 2 == 1 {
                        c.sunken.with_alpha(0.35)
                    } else {
                        Color::TRANSPARENT
                    });
                for cell in r {
                    rr = rr.child(
                        text(cell.clone())
                            .w(0.0)
                            .grow(1.0)
                            .min_w(0.0)
                            .family(Family::Mono)
                            .font_size(t.text.xs.size)
                            .color(c.text_body),
                    );
                }
                tbl = tbl.child(rr);
            }
            tbl
        }
        CellOutput::Error {
            name,
            message,
            traceback,
        } => {
            let mut err = col()
                .key(key.to_string())
                .w_full()
                .pad(t.spacing.s2)
                .gap(t.spacing.s1)
                .radius(t.radii.small)
                .fill(c.danger.with_alpha(0.08))
                .border(1.0, c.danger.with_alpha(0.35))
                .child(
                    row()
                        .align(Align::Center)
                        .gap(6.0)
                        .child(icon(Builtin::CircleAlert).size(14.0).color(c.danger).el())
                        .child(
                            text(format!("{name}: {message}"))
                                .font_size(t.text.xs.size)
                                .weight(t.text.weight.semibold)
                                .color(c.danger)
                                .wrap(true),
                        ),
                );
            if !traceback.is_empty() {
                err = err.child(
                    text(traceback.join("\n"))
                        .family(Family::Mono)
                        .font_size(t.text.xs.size)
                        .color(c.text_muted)
                        .wrap(true),
                );
            }
            err
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notebook_model_manages_cells_execution_and_reorder() {
        let mut nb = NotebookModel::new([
            NotebookCell::markdown("c1", "# Intro\n$$e^{i\\pi}+1=0$$"),
            NotebookCell::code("c2", "rust", "let x = 42;"),
        ]);
        assert_eq!(nb.active, Some(0));
        assert_eq!(nb.next_exec, 1);

        nb.record_run(1, vec![CellOutput::Text("42".into())]);
        assert_eq!(nb.cells[1].execution_count, Some(1));
        assert_eq!(nb.next_exec, 2);

        let idx = nb.add_cell(CellKind::Code, Some(1), "rust");
        assert_eq!(idx, 2);
        assert_eq!(nb.cells.len(), 3);
        assert_eq!(nb.active, Some(2));

        nb.move_cell(2, 0);
        assert_eq!(nb.active, Some(0));
        assert_eq!(nb.cells[0].id, "cell-3");

        nb.toggle_collapse(0);
        assert!(nb.cells[0].collapsed);

        nb.clear_outputs();
        assert_eq!(nb.next_exec, 1);
        assert!(nb.cells.iter().all(|c| c.outputs.is_empty()));

        nb.delete_cell(0);
        assert_eq!(nb.cells.len(), 2);
    }
}
