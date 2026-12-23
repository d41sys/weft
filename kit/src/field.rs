//! A labelled field: a name over a control, and under it a help line or, when the answer is not
//! accepted, the reason.

use weft::{Align, Cx, Edges, El, Key, Role, col, row, text};

use crate::look::{collapse_exit, eased_height, reveal_slip};

/// A name, a control, and a line under it. With an error the line is the error, in the danger
/// colour, and the control is marked invalid; otherwise it is the help. Tools are told the
/// line as the control's description, and that the control is invalid or required. All the
/// words are the app's.
///
/// The line comes and goes with motion, and what is under the field moves with it. Count the
/// refusals in [`Field::attempt`] to shake the control at each one.
pub struct Field<S> {
    key: Key,
    label: String,
    control: El<S>,
    help: Option<String>,
    error: Option<String>,
    required: bool,
    attempt: Option<u64>,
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
            attempt: None,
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

    /// How many times the answer has been refused: the control shakes once each time the
    /// number goes up while there is an [`Field::error`].
    pub fn attempt(mut self, n: u64) -> Self {
        self.attempt = Some(n);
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
        if let Some(n) = self.attempt {
            control = control.shake(n);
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
        // An error that appears is told at once.
        let line = if let Some(error) = self.error {
            Some(
                text(error)
                    .key(format!("{key}:error"))
                    .role(Role::Alert)
                    .color(c.danger),
            )
        } else {
            self.help
                .map(|help| text(help).key(format!("{key}:help")).color(c.text_muted))
        };
        let line = line.map(|line| {
            line.font_size(t.text.sm.size)
                .margin_edges(Edges {
                    top: t.spacing.s1,
                    ..Edges::default()
                })
                .enter(reveal_slip(-4.0))
                .exit(collapse_exit(t))
        });
        // The line under the control eases the room it takes, so the form below it moves and
        // does not jump.
        let under = eased_height(col().key(format!("{key}:note")).w_full().clip());
        let under = match line {
            Some(line) => under.child(line),
            None => under,
        };
        col()
            .key(key.clone())
            .role(Role::Group)
            .label(self.label)
            .gap(t.spacing.s1)
            .child(name)
            .child(col().child(control).child(under))
    }
}
