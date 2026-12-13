//! A breadcrumb: where the person is, as a path they can walk back up.

use std::rc::Rc;

use weft::{Act, Align, Builtin, Current, Cx, Edges, El, Key, Role, icon, row, text};

use crate::link::{Link, LinkUnderline, LinkVariant};
use crate::look::{Handler, hover};
use crate::typography::TypeSize;

/// The room round a crumb's words, at rest and under the pointer alike.
const CRUMB_PAD: (f32, f32) = (8.0, 4.0);
/// The room a [`Link`] keeps under its words for its underline: a 1 px gap and a 1 px rule.
const LINK_FOOT: f32 = 2.0;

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
        // The crumbs carry their own room, so the path needs no gap of its own.
        let mut path = row()
            .key(self.key)
            .role(Role::Navigation)
            .label(self.label)
            .align(Align::Center);
        // The first crumb's padding spills into the gutter, so its words line up with the
        // text above the path.
        let lead = |i: usize| if i == 0 { -CRUMB_PAD.0 } else { 0.0 };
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
            if i == last {
                let words = text(crumb.label.clone())
                    .font_size(t.text.sm.size)
                    .weight(t.text.weight.medium)
                    .color(c.text_strong);
                path = path.child(
                    row()
                        .key(format!("{key}:{i}"))
                        .role(Role::Text)
                        .label(crumb.label)
                        .current_kind(Current::Location)
                        .align(Align::Center)
                        .pad_xy(CRUMB_PAD.0, CRUMB_PAD.1)
                        .margin_start(lead(i))
                        .child(words),
                );
                continue;
            }
            let mut link = Link::new(format!("{key}:{i}"), crumb.label)
                .variant(LinkVariant::Muted)
                .underline(LinkUnderline::None)
                .size(TypeSize::Sm);
            if let Some(h) = &self.on_select {
                let h = Rc::clone(h);
                link = link.on_press(move |s, a| h(s, a, i));
            }
            // No underline: the crumb under the pointer takes the hover wash instead, with
            // room round its words that it has at rest too, so nothing moves. A link keeps the
            // room of its (clear) underline under its words, which the padding under it gives
            // back, so the words sit in the middle of the wash and level with the last crumb.
            path = path.child(
                link.build(cx)
                    .pad_edges(Edges {
                        top: CRUMB_PAD.1,
                        right: CRUMB_PAD.0,
                        bottom: CRUMB_PAD.1 - LINK_FOOT,
                        left: CRUMB_PAD.0,
                    })
                    .margin_start(lead(i))
                    .hover_fill(hover(cx.theme())),
            );
        }
        path
    }
}
