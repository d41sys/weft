//! A breadcrumb: where the person is, as a path they can walk back up.

use std::rc::Rc;

use weft::{Act, Align, Builtin, Cx, El, Key, Role, icon, row, text};

use crate::look::{Handler, held, hover, pressable, quick};

/// One step of the path: its words, the app's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Crumb {
    /// Display text for this breadcrumb step.
    pub label: String,
}

impl Crumb {
    /// Creates a breadcrumb step with the given label.
    pub fn new(label: impl Into<String>) -> Crumb {
        Crumb {
            label: label.into(),
        }
    }
}

impl From<&str> for Crumb {
    fn from(label: &str) -> Crumb {
        Crumb::new(label)
    }
}

impl From<String> for Crumb {
    fn from(label: String) -> Crumb {
        Crumb::new(label)
    }
}

/// A path of links with a chevron between them; the last is where the person is, not a link,
/// and tools are told it is the current place. It is a navigation named `label`.
pub struct Breadcrumb<S> {
    key: Key,
    label: String,
    crumbs: Vec<Crumb>,
    on_select: Option<Handler<S, usize>>,
}

impl<S: 'static> Breadcrumb<S> {
    /// Creates a breadcrumb navigation trail from `crumbs`.
    pub fn new<C: Into<Crumb>>(
        key: impl Into<Key>,
        label: impl Into<String>,
        crumbs: impl IntoIterator<Item = C>,
    ) -> Breadcrumb<S> {
        Breadcrumb {
            key: key.into(),
            label: label.into(),
            crumbs: crumbs.into_iter().map(Into::into).collect(),
            on_select: None,
        }
    }

    /// Runs with the position of the step that was pressed.
    pub fn on_select(mut self, f: impl Fn(&mut S, &mut Act, usize) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Builds the breadcrumb element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str().to_string();
        let last = self.crumbs.len().saturating_sub(1);
        let mut path = row()
            .key(self.key)
            .role(Role::Navigation)
            .label(self.label)
            .align(Align::Center)
            .gap(6.0);
        for (i, crumb) in self.crumbs.into_iter().enumerate() {
            if i > 0 {
                path = path.child(
                    icon(Builtin::ChevronRight)
                        .size(12.0)
                        .color(c.text_faint)
                        .el()
                        .a11y_hidden(true),
                );
            }
            let words = text(crumb.label.clone()).font_size(t.text.sm.size);
            if i == last {
                path = path.child(
                    row()
                        .key(format!("{key}:{i}"))
                        .role(Role::Text)
                        .label(crumb.label)
                        .current()
                        .h(22.0)
                        .align(Align::Center)
                        .pad_xy(t.spacing.s2, 0.0)
                        .child(words.weight(t.text.weight.medium).color(c.text_strong)),
                );
                continue;
            }
            let mut link = row()
                .key(format!("{key}:{i}"))
                .role(Role::Link)
                .label(crumb.label)
                .h(22.0)
                .align(Align::Center)
                .pad_xy(t.spacing.s2, 0.0)
                .radius(t.radii.small)
                .hover_fill(hover(t))
                .pressed_fill(held(t))
                .animate(quick(t))
                .child(words.color(c.text_muted));
            if let Some(h) = &self.on_select {
                let h = Rc::clone(h);
                link = link.on_press_with(move |s, a| h(s, a, i));
            }
            path = path.child(pressable(t, link, false));
        }
        path
    }
}
