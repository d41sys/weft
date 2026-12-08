//! A page: a title with a toolbar beside it, over content that scrolls.

use weft::{Align, Cx, El, Key, Nav, Role, col, row, text};

use crate::divider::Divider;

/// A page of an app: a header with the page's title (and a line under it that says more), the
/// toolbar to the end of the header, a line, and the content, which scrolls when it is taller
/// than what is left. It is a region named by its title for tools. Give it a height (it grows to
/// the room it has, when its parent lets it).
pub struct Page<S> {
    key: Key,
    title: String,
    description: Option<String>,
    toolbar: Vec<El<S>>,
    content: Vec<El<S>>,
    scrolls: bool,
}

impl<S: 'static> Page<S> {
    /// Creates a page with the given key and header title.
    pub fn new(key: impl Into<Key>, title: impl Into<String>) -> Page<S> {
        Page {
            key: key.into(),
            title: title.into(),
            description: None,
            toolbar: Vec::new(),
            content: Vec::new(),
            scrolls: true,
        }
    }

    /// A line of words under the title.
    pub fn description(mut self, words: impl Into<String>) -> Self {
        self.description = Some(words.into());
        self
    }

    /// A part for the toolbar, which is to the end of the header: a button, a menu button.
    pub fn tool(mut self, tool: El<S>) -> Self {
        self.toolbar.push(tool);
        self
    }

    /// Appends multiple toolbar elements to the header.
    pub fn tools(mut self, tools: impl IntoIterator<Item = El<S>>) -> Self {
        self.toolbar.extend(tools);
        self
    }

    /// Appends a child element to the page body.
    pub fn child(mut self, child: El<S>) -> Self {
        self.content.push(child);
        self
    }

    /// Appends multiple child elements to the page body.
    pub fn children(mut self, children: impl IntoIterator<Item = El<S>>) -> Self {
        self.content.extend(children);
        self
    }

    /// Whether the content scrolls (it does by default). A page whose content scrolls by itself
    /// (a long list) turns it off.
    pub fn scrolls(mut self, scrolls: bool) -> Self {
        self.scrolls = scrolls;
        self
    }

    /// Builds the page element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str().to_string();
        let mut words = col().grow(1.0).min_w(0.0).gap(t.spacing.s1).child(
            text(self.title.clone())
                .key(format!("{key}:title"))
                .heading_level(1)
                .font_size(t.text.xl.size)
                .weight(t.text.weight.semibold)
                .color(c.text_strong),
        );
        let described = self.description.clone();
        if let Some(d) = self.description {
            words = words.child(
                text(d)
                    .key(format!("{key}:description"))
                    .font_size(t.text.md.size)
                    .color(c.text_muted),
            );
        }
        let mut head = row()
            .align(Align::Center)
            .gap(t.spacing.s4)
            .pad_xy(t.spacing.s5, t.spacing.s4)
            .child(words);
        if !self.toolbar.is_empty() {
            head = head.child(
                row()
                    .key(format!("{key}:tools"))
                    .role(Role::Toolbar)
                    .label(self.title.clone())
                    .arrow_nav(Nav::Horizontal)
                    .shrink(0.0)
                    .align(Align::Center)
                    .gap(t.spacing.s2)
                    .children(self.toolbar),
            );
        }
        let mut body = col()
            .key(format!("{key}:content"))
            .grow(1.0)
            .min_h(0.0)
            .pad(t.spacing.s5)
            .gap(t.spacing.s4)
            .children(self.content);
        if self.scrolls {
            body = body.scroll_y();
        }
        let mut page = col()
            .key(self.key)
            .min_h(0.0)
            .role(Role::Region)
            .label(self.title)
            .child(head)
            .child(Divider::horizontal().build(cx))
            .child(body);
        if let Some(d) = described {
            page = page.describe(d);
        }
        page
    }
}
