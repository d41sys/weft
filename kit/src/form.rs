//! [`Form`]: fields laid out in a grid, checked when the form is sent. Each [`FormField`] is
//! registered with the id of its control and, if it has one, a check. Sending runs the checks in
//! order; when any fail, their messages go under the fields and into an error summary at the top,
//! and the focus moves to the first wrong field. When all pass, the form turns pending and the
//! app's send runs; the app settles the [`FormModel`] when the work is done.

use std::rc::Rc;

use weft::{Act, Cx, Edges, El, Key, Role, col, el, row};

use crate::chat_ui::{FormErrorItem, FormErrorSummary};
use crate::field::Field;
use crate::fieldset::Fieldset;
use crate::look::Action;
use crate::submit_button::SubmitButton;

/// What a form knows between frames: the errors of the last send and whether a send is under
/// way. Keep one in the state and bind the form to it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FormModel {
    errors: Vec<FormErrorItem>,
    pending: bool,
    sends: u32,
    /// For each field a send refused, which send it last was: its control shakes when that
    /// number changes, and only then.
    refused: Vec<(String, u32)>,
}

impl FormModel {
    /// A form with no errors, not sending.
    pub fn new() -> FormModel {
        FormModel::default()
    }

    /// The errors of the last send, in the order of the fields.
    pub fn errors(&self) -> &[FormErrorItem] {
        &self.errors
    }

    /// The error of the field whose control is `id`, if it has one.
    pub fn error(&self, id: &str) -> Option<&str> {
        self.errors
            .iter()
            .find(|e| e.field_id == id)
            .map(|e| e.message.as_str())
    }

    /// Whether a send is under way.
    pub fn is_pending(&self) -> bool {
        self.pending
    }

    /// How many times the form has been sent, passing its checks or not.
    pub fn sends(&self) -> u32 {
        self.sends
    }

    /// A send has started: pending until [`FormModel::settle`] or [`FormModel::fail`], with the
    /// errors of the last send cleared. A [`Form`] calls it once its checks pass; a
    /// [`SubmitButton`] bound outside a form needs the app to call it.
    pub fn begin(&mut self) {
        self.sends += 1;
        self.errors.clear();
        self.pending = true;
    }

    /// The send is done and it worked: no longer pending.
    pub fn settle(&mut self) {
        self.pending = false;
    }

    /// The send is done and it failed with these errors (from the server, say): no longer
    /// pending, and the errors show as a failed check's would.
    pub fn fail(&mut self, errors: impl IntoIterator<Item = FormErrorItem>) {
        self.pending = false;
        self.refuse(errors.into_iter().collect());
    }

    /// Takes the errors of the send just made.
    fn refuse(&mut self, errors: Vec<FormErrorItem>) {
        for e in &errors {
            match self.refused.iter_mut().find(|(id, _)| *id == e.field_id) {
                Some((_, send)) => *send = self.sends,
                None => self.refused.push((e.field_id.clone(), self.sends)),
            }
        }
        self.errors = errors;
    }

    /// Clears the error of the field whose control is `id`, once the person has changed it.
    pub fn clear_error(&mut self, id: &str) {
        self.errors.retain(|e| e.field_id != id);
    }
}

/// How far apart a form's fields sit.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FormDensity {
    /// Close together, each with its own frame (default).
    #[default]
    Tight,
    /// Further apart, for a form with room.
    Spacious,
}

impl FormDensity {
    pub(crate) fn gap(self, t: &weft::Theme) -> f32 {
        match self {
            FormDensity::Tight => t.spacing.s3,
            FormDensity::Spacious => t.spacing.s5,
        }
    }
}

type Check<S> = Rc<dyn Fn(&S) -> Option<String>>;

/// One field of a [`Form`] or a [`Fieldset`]: a name over a control, help under it, and a check
/// run when the form is sent. `id` is the key of the control, which takes the focus when the
/// field is wrong; the field around it is keyed `{id}:field`.
pub struct FormField<S> {
    pub(crate) id: String,
    label: String,
    control: El<S>,
    help: Option<String>,
    required: bool,
    pub(crate) span: usize,
    pub(crate) check: Option<Check<S>>,
}

impl<S: 'static> FormField<S> {
    /// A field named `label` around `control`, whose key is `id`.
    pub fn new(id: impl Into<String>, label: impl Into<String>, control: El<S>) -> FormField<S> {
        FormField {
            id: id.into(),
            label: label.into(),
            control,
            help: None,
            required: false,
            span: 1,
            check: None,
        }
    }

    /// A help line under the control, shown while it has no error.
    pub fn help(mut self, words: impl Into<String>) -> Self {
        self.help = Some(words.into());
        self
    }

    /// An answer is needed: tools are told, and a dot after the name shows it. The check is
    /// still the app's, through [`FormField::validate`].
    pub fn required(mut self, on: bool) -> Self {
        self.required = on;
        self
    }

    /// How many of the grid's columns it takes (1 by default).
    pub fn span(mut self, columns: usize) -> Self {
        self.span = columns.max(1);
        self
    }

    /// The check run on the state when the form is sent: the message when the answer is not
    /// accepted, `None` when it is.
    pub fn validate(mut self, f: impl Fn(&S) -> Option<String> + 'static) -> Self {
        self.check = Some(Rc::new(f));
        self
    }

    pub(crate) fn render(self, cx: &Cx, error: Option<&str>, attempt: u64) -> El<S> {
        let mut f = Field::new(format!("{}:field", self.id), self.label, self.control)
            .required(self.required)
            .error(error);
        if attempt > 0 {
            f = f.attempt(attempt);
        }
        if let Some(h) = self.help {
            f = f.help(h);
        }
        f.build(cx)
    }

    /// The check, under the name the summary gives it.
    pub(crate) fn check_entry(&self) -> Option<(String, String, Check<S>)> {
        self.check
            .as_ref()
            .map(|c| (self.id.clone(), self.label.clone(), Rc::clone(c)))
    }
}

/// Lays items of these column `spans` in rows of `columns`: an item goes on the current row when
/// it fits and starts the next one when it does not; a span wider than the grid takes it all.
pub fn form_rows(spans: &[usize], columns: usize) -> Vec<Vec<usize>> {
    let columns = columns.max(1);
    let mut rows: Vec<Vec<usize>> = Vec::new();
    let mut used = columns;
    for (i, &span) in spans.iter().enumerate() {
        let span = span.clamp(1, columns);
        if used + span > columns {
            rows.push(Vec::new());
            used = 0;
        }
        rows.last_mut().expect("a row was started").push(i);
        used += span;
    }
    rows
}

/// The grid of a form or a fieldset: `cells` (each with its span) in rows of `columns`, a part of
/// a row each as wide as its span, with room left at the end of a short row.
pub(crate) fn lay_out<S: 'static>(cells: Vec<(El<S>, usize)>, columns: usize, gap: f32) -> El<S> {
    let columns = columns.max(1);
    let spans: Vec<usize> = cells.iter().map(|(_, s)| (*s).clamp(1, columns)).collect();
    let rows = form_rows(&spans, columns);
    let mut cells: Vec<Option<El<S>>> = cells.into_iter().map(|(e, _)| Some(e)).collect();
    let mut grid = col().w_full().gap(gap);
    for r in rows {
        if columns == 1 {
            for i in r {
                grid = grid.child(cells[i].take().expect("each cell is laid once"));
            }
            continue;
        }
        let mut line = row().w_full().gap(gap);
        let mut used = 0;
        for i in r {
            used += spans[i];
            let cell = cells[i].take().expect("each cell is laid once");
            line = line.child(col().w(0.0).grow(spans[i] as f32).child(cell));
        }
        if used < columns {
            line = line.child(el().w(0.0).grow((columns - used) as f32));
        }
        grid = grid.child(line);
    }
    grid
}

enum Item<S> {
    Field(Box<FormField<S>>),
    Fieldset(Fieldset<S>),
}

/// A form: [`FormField`]s and [`Fieldset`]s in a grid of [`Form::columns`], an error summary at
/// the top after a failed send, and a [`SubmitButton`] at the end. Bound to a [`FormModel`],
/// sending runs every field's check in order (fields of a disabled fieldset are skipped); with
/// errors it shows them under their fields and in the summary, whose links jump to the fields,
/// and moves the focus to the first; without, it turns the model pending and runs
/// [`Form::on_submit`]. While pending, it is busy for tools and its submit button ignores
/// presses. Keys: `key` on the form, `{key}:errors` on the summary.
pub struct Form<S> {
    key: Key,
    label: String,
    density: FormDensity,
    columns: usize,
    items: Vec<Item<S>>,
    errors: Vec<FormErrorItem>,
    refused: Vec<(String, u32)>,
    pending: bool,
    error_title: Option<String>,
    get: Option<fn(&mut S) -> &mut FormModel>,
    on_submit: Option<Action<S>>,
    submit: Option<SubmitButton<S>>,
}

impl<S: 'static> Form<S> {
    /// A form named `label`.
    pub fn new(key: impl Into<Key>, label: impl Into<String>) -> Form<S> {
        Form {
            key: key.into(),
            label: label.into(),
            density: FormDensity::Tight,
            columns: 1,
            items: Vec::new(),
            errors: Vec::new(),
            refused: Vec::new(),
            pending: false,
            error_title: None,
            get: None,
            on_submit: None,
            submit: None,
        }
    }

    /// Shows and changes the model `get` finds in the state.
    pub fn bind(mut self, model: &FormModel, get: fn(&mut S) -> &mut FormModel) -> Self {
        self.errors = model.errors.clone();
        self.refused.clone_from(&model.refused);
        self.pending |= model.pending;
        self.get = Some(get);
        self
    }

    /// Sets how far apart the fields sit.
    pub fn density(mut self, density: FormDensity) -> Self {
        self.density = density;
        self
    }

    /// Lays the fields in this many columns (1 by default).
    pub fn columns(mut self, n: usize) -> Self {
        self.columns = n.max(1);
        self
    }

    /// Adds a field.
    pub fn field(mut self, field: FormField<S>) -> Self {
        self.items.push(Item::Field(Box::new(field)));
        self
    }

    /// Adds a section of fields.
    pub fn fieldset(mut self, set: Fieldset<S>) -> Self {
        self.items.push(Item::Fieldset(set));
        self
    }

    /// The heading of the error summary (the summary's own by default).
    pub fn error_title(mut self, words: impl Into<String>) -> Self {
        self.error_title = Some(words.into());
        self
    }

    /// Shows the form as sending whatever the model says, for a send it does not track.
    pub fn pending(mut self, on: bool) -> Self {
        self.pending |= on;
        self
    }

    /// Runs when the form is sent and every check passes, after the model turns pending.
    pub fn on_submit(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_submit = Some(Rc::new(f));
        self
    }

    /// The button that sends the form, put after the fields.
    pub fn submit(mut self, button: SubmitButton<S>) -> Self {
        self.submit = Some(button);
        self
    }

    /// Builds the form.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let gap = self.density.gap(t);
        let key = self.key.as_str().to_string();
        let checks: Rc<Vec<(String, String, Check<S>)>> = Rc::new(
            self.items
                .iter()
                .flat_map(|item| match item {
                    Item::Field(f) => f.check_entry().into_iter().collect::<Vec<_>>(),
                    Item::Fieldset(set) => set.check_entries(),
                })
                .collect(),
        );
        let send: Action<S> = {
            let get = self.get;
            let then = self.on_submit.clone();
            Rc::new(move |s: &mut S, a: &mut Act| submit(s, a, get, &checks, then.as_ref()))
        };

        let mut form = col()
            .key(self.key)
            .role(Role::Form)
            .label(self.label)
            .w_full()
            .gap(gap);
        if self.pending {
            form = form.busy(true);
        }
        // Always there (empty, it has no height), so the fields keep their place in the tree
        // and the focus stays on them when the errors come and go.
        let mut summary = FormErrorSummary::new(format!("{key}:errors"), self.errors.clone());
        if let Some(title) = self.error_title {
            summary = summary.title(title);
        }
        let mut summary = summary.build(cx);
        if self.errors.is_empty() {
            // Nothing to see, so it takes back the gap after it.
            summary = summary.margin_edges(Edges {
                bottom: -gap,
                ..Edges::default()
            });
        }
        form = form.child(summary);
        let errors = self.errors;
        let refused = self.refused;
        let cells: Vec<(El<S>, usize)> = self
            .items
            .into_iter()
            .map(|item| match item {
                Item::Field(f) => {
                    let f = *f;
                    let span = f.span;
                    let error = errors
                        .iter()
                        .find(|e| e.field_id == f.id)
                        .map(|e| e.message.clone());
                    let attempt = attempt_of(&refused, &f.id);
                    (f.render(cx, error.as_deref(), attempt), span)
                }
                Item::Fieldset(set) => {
                    let span = set.span;
                    (set.render(cx, &errors, &refused), span)
                }
            })
            .collect();
        form = form.child(lay_out(cells, self.columns, gap).key(format!("{key}:fields")));
        if let Some(mut button) = self.submit {
            let send = Rc::clone(&send);
            button.on_press = Some(send);
            let mut button = button.pending(self.pending);
            if let Some(get) = self.get {
                button = button.bind_get(get);
            }
            form = form.child(row().w_full().child(button.build(cx)));
        }
        form
    }
}

/// The number the control of field `id` shakes on: the last send that refused it.
pub(crate) fn attempt_of(refused: &[(String, u32)], id: &str) -> u64 {
    refused
        .iter()
        .find(|(field, _)| field == id)
        .map_or(0, |(_, send)| u64::from(*send))
}

/// Sends the form: runs the checks into the model, then focuses the first wrong field or turns
/// pending and runs `then`. A send while one is under way does nothing.
fn submit<S>(
    s: &mut S,
    a: &mut Act,
    get: Option<fn(&mut S) -> &mut FormModel>,
    checks: &[(String, String, Check<S>)],
    then: Option<&Action<S>>,
) {
    let Some(get) = get else {
        if let Some(f) = then {
            f(s, a);
        }
        return;
    };
    if get(s).pending {
        return;
    }
    let errors: Vec<FormErrorItem> = checks
        .iter()
        .filter_map(|(id, label, check)| {
            check(s).map(|m| FormErrorItem::new(id.clone(), m).field_label(label.clone()))
        })
        .collect();
    let model = get(s);
    if let Some(first) = errors.first() {
        a.focus(first.field_id.clone());
        model.sends += 1;
        model.refuse(errors);
        return;
    }
    model.begin();
    if let Some(f) = then {
        f(s, a);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_fill_up_to_the_column_count_and_wrap_what_does_not_fit() {
        assert_eq!(form_rows(&[1, 1, 1], 2), vec![vec![0, 1], vec![2]]);
        assert_eq!(form_rows(&[1, 2, 1], 2), vec![vec![0], vec![1], vec![2]]);
        assert_eq!(form_rows(&[5, 1], 3), vec![vec![0], vec![1]]);
        assert_eq!(form_rows(&[1, 1], 1), vec![vec![0], vec![1]]);
        assert!(form_rows(&[], 2).is_empty());
    }

    #[test]
    fn model_fail_settle_and_clear() {
        let mut m = FormModel::new();
        m.begin();
        assert!(m.is_pending());
        assert_eq!(m.sends(), 1);
        m.fail([FormErrorItem::new("email", "Taken")]);
        assert!(!m.is_pending());
        assert_eq!(m.error("email"), Some("Taken"));
        m.clear_error("email");
        assert!(m.errors().is_empty());
    }
}
