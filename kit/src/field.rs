//! A labelled field: a name over a control, and under it a help line or, when the answer is not
//! accepted, the reason.

use weft::{Align, Cx, El, Key, Role, col, row, text};

/// A name, a control, and a line under it. With an error the line is the error, in the danger
/// colour, and the control is marked invalid; otherwise it is the help. Tools are told the
/// line as the control's description, and that the control is invalid or required. All the
/// words are the app's.
pub struct Field<S> {
    key: Key,
    label: String,
    control: El<S>,
    help: Option<String>,
    error: Option<String>,
    required: bool,
}

impl<S: 'static> Field<S> {
    /// Creates a labelled field wrapping `control`.
    pub fn new(key: impl Into<Key>, label: impl Into<String>, control: El<S>) -> Field<S> {
        Field {
            key: key.into(),
            label: label.into(),
            control,
            help: None,
            error: None,
            required: false,
        }
    }

    /// Sets helper text displayed beneath the control when there is no error.
    pub fn help(mut self, help: impl Into<String>) -> Self {
        self.help = Some(help.into());
        self
    }

    /// Why the answer is not accepted; `None` when it is.
    pub fn error(mut self, error: Option<impl Into<String>>) -> Self {
        self.error = error.map(Into::into);
        self
    }

    /// An answer is needed: tools are told, and a dot after the name shows it.
    pub fn required(mut self, required: bool) -> Self {
        self.required = required;
        self
    }

    /// Builds the labelled field element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str().to_string();
        let label_key = format!("{key}:label");
        let said = self.error.clone().or(self.help.clone());
        let mut control = self
            .control
            .label(self.label.clone())
            .labelled_by(label_key.clone())
            .invalid(self.error.is_some())
            .required(self.required);
        if let Some(words) = &said {
            control = control.describe(words.clone());
        }
        if self.error.is_some() {
            control = control.described_by(format!("{key}:error"));
        } else if self.help.is_some() {
            control = control.described_by(format!("{key}:help"));
        }
        let mut name = row().gap(t.spacing.s1).align(Align::Center).child(
            text(self.label.clone())
                .key(label_key)
                .font_size(t.text.sm.size)
                .weight(t.text.weight.medium)
                .color(c.text_strong),
        );
        if self.required {
            name = name.child(
                weft::el()
                    .size(5.0, 5.0)
                    .radius(t.radii.pill)
                    .fill(c.danger)
                    .a11y_hidden(true),
            );
        }
        let mut out = col()
            .key(key.clone())
            .role(Role::Group)
            .label(self.label)
            .gap(t.spacing.s1)
            .child(name)
            .child(control);
        if let Some(error) = self.error {
            // An error that appears is told at once.
            out = out.child(
                text(error)
                    .key(format!("{key}:error"))
                    .role(Role::Alert)
                    .font_size(t.text.sm.size)
                    .color(c.danger),
            );
        } else if let Some(help) = self.help {
            out = out.child(
                text(help)
                    .key(format!("{key}:help"))
                    .font_size(t.text.sm.size)
                    .color(c.text_muted),
            );
        }
        out
    }
}
