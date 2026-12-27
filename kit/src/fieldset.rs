//! [`Fieldset`]: a named section of a form, its fields under a legend and a description, laid
//! out in its own grid. Disabling it disables every control in it.

use weft::{Cx, El, Key, Role, col};

use crate::chat_ui::FormErrorItem;
use crate::form::attempt_of;
use crate::form::{FormDensity, FormField, lay_out};
use crate::typography::{Heading, Text, TextInk, TypeSize, TypeWeight};

/// A named section of a form: a legend, a quiet description under it, and its [`FormField`]s in
/// a grid of [`Fieldset::columns`]. When [`Fieldset::disabled`], every control in it is
/// disabled, and a [`Form`](crate::Form) skips its fields' checks. Inside a form it takes
/// [`Fieldset::span`] of the form's columns and shows the form's errors under its fields. Keys:
/// `key` on the group (named by the legend, described by the description),
/// `{key}:legend` and `{key}:description`.
pub struct Fieldset<S> {
    key: Key,
    legend: String,
    description: Option<String>,
    disabled: bool,
    columns: usize,
    density: FormDensity,
    pub(crate) span: usize,
    fields: Vec<FormField<S>>,
}

impl<S: 'static> Fieldset<S> {
    /// A section whose legend is `legend`.
    pub fn new(key: impl Into<Key>, legend: impl Into<String>) -> Fieldset<S> {
        Fieldset {
            key: key.into(),
            legend: legend.into(),
            description: None,
            disabled: false,
            columns: 1,
            density: FormDensity::Tight,
            span: 1,
            fields: Vec::new(),
        }
    }

    /// A line under the legend, which tools read as the section's description.
    pub fn description(mut self, words: impl Into<String>) -> Self {
        self.description = Some(words.into());
        self
    }

    /// Disables every control in the section.
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }

    /// Lays its fields in this many columns (1 by default).
    pub fn columns(mut self, n: usize) -> Self {
        self.columns = n.max(1);
        self
    }

    /// Sets how far apart its fields sit.
    pub fn density(mut self, density: FormDensity) -> Self {
        self.density = density;
        self
    }

    /// How many of the outer form's columns it takes (1 by default).
    pub fn span(mut self, columns: usize) -> Self {
        self.span = columns.max(1);
        self
    }

    /// Adds a field.
    pub fn field(mut self, field: FormField<S>) -> Self {
        self.fields.push(field);
        self
    }

    /// Builds the section on its own, outside a [`Form`](crate::Form).
    pub fn build(self, cx: &Cx) -> El<S> {
        self.render(cx, &[], &[])
    }

    /// The checks of its fields, none while it is disabled.
    #[allow(clippy::type_complexity)]
    pub(crate) fn check_entries(
        &self,
    ) -> Vec<(String, String, std::rc::Rc<dyn Fn(&S) -> Option<String>>)> {
        if self.disabled {
            return Vec::new();
        }
        self.fields
            .iter()
            .filter_map(FormField::check_entry)
            .collect()
    }

    pub(crate) fn render(
        self,
        cx: &Cx,
        errors: &[FormErrorItem],
        refused: &[(String, u32)],
    ) -> El<S> {
        let t = cx.theme();
        let key = self.key.as_str().to_string();
        let gap = self.density.gap(t);
        let cells: Vec<(El<S>, usize)> = self
            .fields
            .into_iter()
            .map(|f| {
                let span = f.span;
                let error = errors
                    .iter()
                    .find(|e| e.field_id == f.id)
                    .map(|e| e.message.clone());
                let attempt = attempt_of(refused, &f.id);
                (f.render(cx, error.as_deref(), attempt), span)
            })
            .collect();
        let mut head = col().w_full().gap(2.0).child(
            Heading::new(self.legend.clone())
                .size(TypeSize::Sm)
                .weight(TypeWeight::Semibold)
                .build(cx)
                .key(format!("{key}:legend")),
        );
        let mut set = col()
            .key(self.key)
            .role(Role::Group)
            .label(self.legend)
            .w_full()
            .gap(t.spacing.s2)
            .disabled(self.disabled)
            .opacity(if self.disabled { 0.6 } else { 1.0 });
        if let Some(d) = self.description {
            head = head.child(
                Text::new(d)
                    .size(TypeSize::Xs)
                    .ink(TextInk::Muted)
                    .build(cx)
                    .key(format!("{key}:description")),
            );
            set = set.described_by(format!("{key}:description"));
        }
        set.child(head).child(lay_out(cells, self.columns, gap))
    }
}
