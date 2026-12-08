//! The standard doc page: [`DocPage`] (the title, the summary and a link to the Once UI page of
//! the component) over [`Example`]s, each a titled card with a live demo, the builder code to
//! show on demand, and notes. Every page of the gallery is one; [`pending`] is the one shown
//! for an entry whose page is not built yet.

use std::collections::BTreeSet;

use weft::{Align, Builtin, Cx, El, col, row, wrap_row};
use weft_kit::{
    Card, CodeBlock, Collapsible, EmptyState, Heading, Link, Tag, Text, TextInk, TypeSize,
};

use crate::App;
use crate::catalog::Entry;

/// What the doc pages keep for themselves: the examples whose code is shown, and the one whose
/// code was just copied.
#[derive(Debug, Default)]
pub struct DocState {
    open_code: BTreeSet<String>,
    copied: Option<String>,
}

/// A component's page: its entry's title and summary, an optional link to its Once UI page,
/// then its examples.
pub struct DocPage {
    entry: &'static Entry,
    once_ui: Option<String>,
    examples: Vec<Example>,
}

impl DocPage {
    /// The page of `entry`.
    pub fn new(entry: &'static Entry) -> DocPage {
        DocPage {
            entry,
            once_ui: None,
            examples: Vec::new(),
        }
    }

    /// The page of the entry `id`. Panics on an id the catalog does not have: a page is only
    /// built for one of its entries.
    pub fn of(id: &str) -> DocPage {
        DocPage::new(crate::catalog::find(id).unwrap_or_else(|| panic!("no catalog entry `{id}`")))
    }

    /// A link to the component's Once UI page, `path` under `https://docs.once-ui.com`
    /// (`components/button`, `form-controls/select`, `basics/color`).
    pub fn once_ui(mut self, path: &str) -> Self {
        self.once_ui = Some(format!(
            "https://docs.once-ui.com/{}",
            path.trim_start_matches('/')
        ));
        self
    }

    /// Adds an example under the ones before it.
    pub fn example(mut self, example: Example) -> Self {
        self.examples.push(example);
        self
    }

    /// Builds the page, keyed `page-<id>`.
    pub fn build(self, s: &App, cx: &Cx) -> El<App> {
        let t = cx.theme();
        let e = self.entry;
        let mut meta = wrap_row()
            .w_full()
            .align(Align::Center)
            .gap(t.spacing.s2)
            .child(Tag::new(e.group.title()).build(cx));
        for ty in e.types {
            meta = meta.child(
                Text::new(format!("weft_kit::{ty}"))
                    .size(TypeSize::Xs)
                    .ink(TextInk::Muted)
                    .mono(true)
                    .build(cx),
            );
        }
        if let Some(url) = self.once_ui {
            meta = meta.child(
                Link::new(format!("page-{}:once-ui", e.id), "Once UI docs")
                    .external(true)
                    .on_press(move |_: &mut App, a| a.open_url(url.clone()))
                    .build(cx),
            );
        }
        let header = col()
            .w_full()
            .gap(t.spacing.s2)
            .child(Heading::new(e.title).size(TypeSize::Xl).build(cx))
            .child(
                Text::new(e.summary)
                    .size(TypeSize::Md)
                    .ink(TextInk::Muted)
                    .build(cx),
            )
            .child(meta);
        col()
            .key(format!("page-{}", e.id))
            .w_full()
            .gap(t.spacing.s5)
            .child(header)
            .children(self.examples.into_iter().map(|x| x.build(s, cx)))
    }
}

/// One example of a page: a card titled `title` holding the live `demo`, with an optional
/// description, the builder code behind a "Code" disclosure, and notes under it.
///
/// Keys: the card is `<key>`, the disclosure `<key>:code` and the code block
/// `<key>:code:block`. `key` is unique on its page.
pub struct Example {
    key: String,
    title: String,
    description: Option<String>,
    demo: El<App>,
    code: Option<String>,
    notes: Vec<String>,
}

impl Example {
    /// An example keyed `key` showing `demo`.
    pub fn new(key: impl Into<String>, title: impl Into<String>, demo: El<App>) -> Example {
        Example {
            key: key.into(),
            title: title.into(),
            description: None,
            demo,
            code: None,
            notes: Vec::new(),
        }
    }

    /// One line under the title on what the example shows.
    pub fn description(mut self, words: impl Into<String>) -> Self {
        self.description = Some(words.into());
        self
    }

    /// The Rust that builds the demo, shown when the "Code" disclosure is opened.
    pub fn code(mut self, source: impl Into<String>) -> Self {
        self.code = Some(source.into());
        self
    }

    /// A usage note under the demo; each call adds one.
    pub fn note(mut self, words: impl Into<String>) -> Self {
        self.notes.push(words.into());
        self
    }

    fn build(self, s: &App, cx: &Cx) -> El<App> {
        let t = cx.theme();
        let mut head = col()
            .w_full()
            .gap(2.0)
            .child(Heading::new(self.title).size(TypeSize::Md).build(cx));
        if let Some(words) = self.description {
            head = head.child(Text::new(words).ink(TextInk::Muted).build(cx));
        }
        let mut card = Card::new()
            .key(self.key.clone())
            .child(head)
            .child(col().w_full().child(self.demo));
        if !self.notes.is_empty() {
            card = card.child(col().w_full().gap(t.spacing.s1).children(
                self.notes.into_iter().map(|n| {
                    row()
                        .w_full()
                        .gap(t.spacing.s2)
                        .child(Text::new("•").ink(TextInk::Faint).build(cx))
                        .child(
                            Text::new(n)
                                .ink(TextInk::Muted)
                                .wrap(true)
                                .build(cx)
                                .grow(1.0),
                        )
                }),
            ));
        }
        if let Some(source) = self.code {
            let key = self.key;
            let open = s.docs.open_code.contains(&key);
            let copied = s.docs.copied.as_deref() == Some(key.as_str());
            let mut code = Collapsible::new(format!("{key}:code"), "Code", open).borderless();
            if open {
                let k = key.clone();
                code = code.body(
                    CodeBlock::new(format!("{key}:code:block"), "rust", source)
                        .copy("Copy code", copied)
                        .on_copy(move |s: &mut App, _| s.docs.copied = Some(k.clone()))
                        .build(cx),
                );
            }
            card = card.child(
                code.on_toggle(move |s: &mut App, _, open| {
                    if open {
                        s.docs.open_code.insert(key.clone());
                    } else {
                        s.docs.open_code.remove(&key);
                    }
                })
                .build(cx),
            );
        }
        card.build(cx)
    }
}

/// The page of an entry that is not built yet: its header, and a note naming the kit types it
/// will document.
pub fn pending(entry: &'static Entry, s: &App, cx: &Cx) -> El<App> {
    let types = if entry.types.is_empty() {
        "its topic".to_string()
    } else {
        entry.types.join(", ")
    };
    DocPage::new(entry)
        .example(Example::new(
            "pending",
            "Not built yet",
            EmptyState::new(
                format!("page-{}:pending", entry.id),
                "This page is not built yet",
            )
            .icon(Builtin::Clock)
            .message(format!("Its examples of {types} come in the next phase."))
            .build(cx),
        ))
        .build(s, cx)
}
