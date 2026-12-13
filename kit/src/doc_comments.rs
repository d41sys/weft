//! Document review workspace ([`DocCommentsView`]) composing [`weft_md::Markdown`], an
//! automatically extracted [`AnchorToc`] outline for section jump, anchored [`CommentThread`]
//! discussions, and a live preview/edit toggle.

use std::rc::Rc;

use weft::{Act, Align, Builtin, Cx, El, Key, Role, col, el, row};
use weft_md::Markdown;

use crate::app_patterns::{
    AnchorToc, CommentEntry, CommentThread, CommentThreadLabels, ReactionItem, TocHeading,
};
use crate::button::{Button, ButtonSize, ButtonVariant};
use crate::card::{CardStyle, card_frame};
use crate::choice::Tone;
use crate::divider::Divider;
use crate::look::{Action, Handler};
use crate::tag::{Tag, TagSize};
use crate::text_input::Textarea;
use crate::typography::{Text, TextInk, TypeSize, TypeWeight};

/// One anchored discussion thread attached to a heading in [`DocCommentsView`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DocThread {
    /// Unique thread identifier.
    pub id: String,
    /// Heading key/slug this thread is anchored to (matches [`TocHeading::id`]).
    pub anchor_heading: String,
    /// Optional quoted excerpt from the document.
    pub quote: Option<String>,
    /// Ordered comment entries in the thread.
    pub entries: Vec<CommentEntry>,
    /// Optional reaction chips on the thread.
    pub reactions: Vec<ReactionItem>,
    /// Whether the thread is resolved.
    pub resolved: bool,
    /// Current inline reply draft text.
    pub draft: String,
}

impl DocThread {
    /// Creates an open document thread anchored to `anchor_heading`.
    pub fn new(
        id: impl Into<String>,
        anchor_heading: impl Into<String>,
        entries: impl IntoIterator<Item = CommentEntry>,
    ) -> DocThread {
        DocThread {
            id: id.into(),
            anchor_heading: anchor_heading.into(),
            quote: None,
            entries: entries.into_iter().collect(),
            reactions: Vec::new(),
            resolved: false,
            draft: String::new(),
        }
    }

    /// Sets an optional quoted passage displayed above the thread.
    pub fn quote(mut self, excerpt: impl Into<String>) -> Self {
        self.quote = Some(excerpt.into());
        self
    }

    /// Attaches reaction chips to the thread.
    pub fn reactions(mut self, items: impl IntoIterator<Item = ReactionItem>) -> Self {
        self.reactions = items.into_iter().collect();
        self
    }

    /// Marks the thread resolved when `true`.
    pub fn resolved(mut self, on: bool) -> Self {
        self.resolved = on;
        self
    }

    /// Sets the current reply draft text.
    pub fn draft(mut self, words: impl Into<String>) -> Self {
        self.draft = words.into();
        self
    }
}

/// Caller-supplied words for [`DocCommentsView`] (zero hardcoded English in the kit).
#[derive(Clone, Default)]
pub struct DocCommentsLabels {
    /// Accessible workspace region name.
    pub name: String,
    /// Heading above the outline table of contents.
    pub outline_title: String,
    /// Heading above the comment threads column.
    pub comments_title: String,
    /// Button label switching into Markdown editing mode.
    pub edit: String,
    /// Button label switching back to rendered Markdown preview mode.
    pub preview: String,
    /// Accessible label for the Markdown editor [`Textarea`].
    pub editor_label: String,
    /// Empty-state message when no comment threads exist.
    pub empty_comments: String,
    /// Labels forwarded to each [`CommentThread`].
    pub thread: CommentThreadLabels,
}

type ThreadPairHandler<S> = Rc<dyn Fn(&mut S, &mut Act, String, String)>;

/// Document review workspace combining [`weft_md::Markdown`], [`AnchorToc`] outline navigation,
/// [`CommentThread`] review discussions, and an inline preview/edit mode toggle.
pub struct DocCommentsView<S> {
    key: Key,
    labels: DocCommentsLabels,
    title: Option<String>,
    markdown: String,
    editing: bool,
    active_heading: String,
    threads: Vec<DocThread>,
    on_toggle_edit: Option<Action<S>>,
    on_edit_markdown: Option<Handler<S, String>>,
    on_jump_heading: Option<Handler<S, String>>,
    on_toggle_resolved: Option<Handler<S, String>>,
    on_toggle_reaction: Option<ThreadPairHandler<S>>,
    on_draft: Option<ThreadPairHandler<S>>,
    on_submit: Option<Handler<S, String>>,
}

impl<S: 'static> DocCommentsView<S> {
    /// Creates a document comments workspace for `markdown` source and `labels`.
    pub fn new(
        key: impl Into<Key>,
        labels: DocCommentsLabels,
        markdown: impl Into<String>,
    ) -> DocCommentsView<S> {
        DocCommentsView {
            key: key.into(),
            labels,
            title: None,
            markdown: markdown.into(),
            editing: false,
            active_heading: String::new(),
            threads: Vec::new(),
            on_toggle_edit: None,
            on_edit_markdown: None,
            on_jump_heading: None,
            on_toggle_resolved: None,
            on_toggle_reaction: None,
            on_draft: None,
            on_submit: None,
        }
    }

    /// Sets an optional document title displayed in the top bar.
    pub fn title(mut self, words: impl Into<String>) -> Self {
        self.title = Some(words.into());
        self
    }

    /// Toggles between rendered Markdown preview (`false`) and raw Markdown editing (`true`).
    pub fn editing(mut self, on: bool) -> Self {
        self.editing = on;
        self
    }

    /// Sets the currently active heading key highlighted in the [`AnchorToc`].
    pub fn active_heading(mut self, id: impl Into<String>) -> Self {
        self.active_heading = id.into();
        self
    }

    /// Sets the anchored comment threads displayed alongside the document.
    pub fn threads(mut self, threads: impl IntoIterator<Item = DocThread>) -> Self {
        self.threads = threads.into_iter().collect();
        self
    }

    /// Called when toggling between preview and edit mode.
    pub fn on_toggle_edit(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_toggle_edit = Some(Rc::new(f));
        self
    }

    /// Called with updated Markdown source while in edit mode.
    pub fn on_edit_markdown(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_edit_markdown = Some(Rc::new(f));
        self
    }

    /// Called when clicking a heading in the [`AnchorToc`] outline.
    pub fn on_jump_heading(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_jump_heading = Some(Rc::new(f));
        self
    }

    /// Called with `thread_id` when toggling a thread's resolved state.
    pub fn on_toggle_resolved(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_toggle_resolved = Some(Rc::new(f));
        self
    }

    /// Called with `(thread_id, reaction_id)` when toggling a reaction chip.
    pub fn on_toggle_reaction(
        mut self,
        f: impl Fn(&mut S, &mut Act, String, String) + 'static,
    ) -> Self {
        self.on_toggle_reaction = Some(Rc::new(f));
        self
    }

    /// Called with `(thread_id, draft_text)` when editing a thread's reply draft.
    pub fn on_draft(mut self, f: impl Fn(&mut S, &mut Act, String, String) + 'static) -> Self {
        self.on_draft = Some(Rc::new(f));
        self
    }

    /// Called with `thread_id` when submitting a thread reply.
    pub fn on_submit(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_submit = Some(Rc::new(f));
        self
    }

    /// Builds the document comments workspace element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key_str = self.key.as_str().to_string();
        let narrow = cx.size().0 < 820.0;

        // Parse Markdown once so we can extract its headings for AnchorToc and render it.
        // Key by theme visual signature so fresh Markdown instances never hit stale `memo`
        // blocks across light/dark, accent, or text-scale switches.
        let theme_sig: u64 = u64::from(t.scheme.is_dark())
            ^ (u64::from(t.colors.text_body.r.to_bits()) << 1)
            ^ (u64::from(t.colors.text_strong.g.to_bits()) << 17)
            ^ (u64::from(t.colors.accent.b.to_bits()) << 33)
            ^ (u64::from(t.text.md.size.to_bits()) << 49);
        let mut md: Markdown<S> = Markdown::new()
            .key(format!("{key_str}:md:{theme_sig:x}"))
            .ease(false);
        md.push_str(&self.markdown);
        let raw_headings = md.headings();
        let min_level = raw_headings.iter().map(|h| h.level).min().unwrap_or(1);
        let toc_headings: Vec<TocHeading> = raw_headings
            .iter()
            .map(|h| TocHeading::from_doc(h, min_level))
            .collect();
        let active_heading = if !self.active_heading.is_empty() {
            self.active_heading.clone()
        } else {
            toc_headings
                .first()
                .map(|h| h.id.clone())
                .unwrap_or_default()
        };

        let open_threads = self.threads.iter().filter(|th| !th.resolved).count();

        // Top toolbar
        let mut toolbar = row()
            .w_full()
            .pad_xy(t.spacing.s3, t.spacing.s2)
            .gap(t.spacing.s2)
            .align(Align::Center)
            .fill(c.sunken)
            .child(
                Text::new(self.title.unwrap_or_else(|| self.labels.name.clone()))
                    .size(TypeSize::Sm)
                    .weight(TypeWeight::Semibold)
                    .ink(TextInk::Strong)
                    .build(cx)
                    .grow(1.0),
            )
            .child(
                Tag::new(open_threads.to_string())
                    .size(TagSize::Small)
                    .icon(Builtin::Message)
                    .tone(if open_threads > 0 {
                        Tone::Accent
                    } else {
                        Tone::Neutral
                    })
                    .build(cx),
            );

        if let Some(cb_edit) = self.on_toggle_edit {
            let toggle_label = if self.editing {
                self.labels.preview.clone()
            } else {
                self.labels.edit.clone()
            };
            let toggle_icon = if self.editing {
                Builtin::Eye
            } else {
                Builtin::Pencil
            };
            toolbar = toolbar.child(
                Button::new(format!("{key_str}:mode"), toggle_label)
                    .variant(ButtonVariant::Secondary)
                    .size(ButtonSize::XSmall)
                    .icon(toggle_icon)
                    .on_press(move |s, a| cb_edit(s, a))
                    .build(cx),
            );
        }

        // Outline rail
        let outline_pane = (!toc_headings.is_empty()).then(|| {
            let cb_jump = self.on_jump_heading.clone();
            let toc = AnchorToc::new(
                format!("{key_str}:toc"),
                toc_headings,
                active_heading.clone(),
            )
            .label(self.labels.outline_title.clone())
            .on_select(move |s, a, id| {
                a.glide_into_view(id.clone());
                if let Some(cb) = &cb_jump {
                    cb(s, a, id);
                }
            })
            .build(cx);

            let mut pane = col()
                .pad(t.spacing.s3)
                .gap(t.spacing.s2)
                .child(
                    Text::new(self.labels.outline_title.clone())
                        .size(TypeSize::Xs)
                        .weight(TypeWeight::Semibold)
                        .ink(TextInk::Muted)
                        .build(cx),
                )
                .child(toc);
            if !narrow {
                pane = pane.w(t.spacing.s8 * 2.75).shrink(0.0);
            } else {
                pane = pane.w_full();
            }
            pane
        });

        // Document body (preview or raw Markdown editor)
        let doc_inner: El<S> = if self.editing {
            let mut ta = Textarea::new(
                format!("{key_str}:editor"),
                self.labels.editor_label.clone(),
                self.markdown.clone(),
            )
            .min_height(220.0);
            if let Some(cb) = self.on_edit_markdown {
                ta = ta.on_change(move |s, a, next| cb(s, a, next));
            }
            ta.build(cx)
        } else {
            md.view(cx)
        };
        let doc_pane = col()
            .grow(1.0)
            .min_w(0.0)
            .pad(t.spacing.s4)
            .child(doc_inner);

        // Comments column
        let mut comments_col = col().pad(t.spacing.s3).gap(t.spacing.s3).child(
            Text::new(self.labels.comments_title.clone())
                .size(TypeSize::Xs)
                .weight(TypeWeight::Semibold)
                .ink(TextInk::Muted)
                .build(cx),
        );
        if !narrow {
            comments_col = comments_col
                .w(t.spacing.s8 * 4.5 + t.spacing.s1)
                .shrink(0.0);
        } else {
            comments_col = comments_col.w_full();
        }

        if self.threads.is_empty() {
            comments_col = comments_col.child(
                Text::new(self.labels.empty_comments.clone())
                    .size(TypeSize::Xs)
                    .ink(TextInk::Muted)
                    .build(cx),
            );
        } else {
            for thread in self.threads {
                let tid = thread.id.clone();
                let mut block = col().w_full().gap((t.spacing.s1 + t.spacing.s2) * 0.5);
                if let Some(quote) = &thread.quote {
                    let is_anchor_active =
                        !active_heading.is_empty() && thread.anchor_heading == active_heading;
                    let mut quote_el = row()
                        .w_full()
                        .pad_xy(t.spacing.s2, t.spacing.s1)
                        .gap((t.spacing.s1 + t.spacing.s2) * 0.5)
                        .align(Align::Center)
                        .radius(t.radii.small)
                        .fill(c.sunken)
                        .child(
                            el().w(2.0)
                                .h(t.text.xs.size + t.spacing.s1 * 0.5)
                                .radius(t.radii.pill)
                                .fill(if is_anchor_active {
                                    c.accent
                                } else {
                                    c.line_strong
                                }),
                        )
                        .child(
                            Text::new(quote.clone())
                                .size(TypeSize::Xs)
                                .ink(TextInk::Muted)
                                .wrap(false)
                                .build(cx)
                                .grow(1.0),
                        );
                    if let Some(cb_jump) = &self.on_jump_heading {
                        let f = Rc::clone(cb_jump);
                        let anchor = thread.anchor_heading.clone();
                        quote_el = quote_el
                            .key(format!("{key_str}:jump:{}", thread.id))
                            .on_press_with(move |s, a| {
                                a.glide_into_view(anchor.clone());
                                f(s, a, anchor.clone());
                            });
                    }
                    block = block.child(quote_el);
                }

                let mut ct = CommentThread::new(
                    format!("{key_str}:thread:{tid}"),
                    self.labels.thread.clone(),
                    thread.entries,
                )
                .reactions(thread.reactions)
                .resolved(thread.resolved)
                .draft(thread.draft);

                if let Some(cb) = &self.on_toggle_resolved {
                    let f = Rc::clone(cb);
                    let id = tid.clone();
                    ct = ct.on_toggle_resolved(move |s, a| f(s, a, id.clone()));
                }
                if let Some(cb) = &self.on_toggle_reaction {
                    let f = Rc::clone(cb);
                    let id = tid.clone();
                    ct = ct.on_toggle_reaction(move |s, a, rx| f(s, a, id.clone(), rx));
                }
                if let Some(cb) = &self.on_draft {
                    let f = Rc::clone(cb);
                    let id = tid.clone();
                    ct = ct.on_draft(move |s, a, val| f(s, a, id.clone(), val));
                }
                if let Some(cb) = &self.on_submit {
                    let f = Rc::clone(cb);
                    let id = tid;
                    ct = ct.on_submit(move |s, a| f(s, a, id.clone()));
                }

                block = block.child(ct.build(cx));
                comments_col = comments_col.child(block);
            }
        }

        let content: El<S> = if narrow {
            let mut stacked = col().w_full();
            if let Some(outline) = outline_pane {
                stacked = stacked
                    .child(outline)
                    .child(Divider::horizontal().build(cx));
            }
            stacked
                .child(doc_pane)
                .child(Divider::horizontal().build(cx))
                .child(comments_col)
        } else {
            let mut split = row().w_full().align(Align::Start);
            if let Some(outline) = outline_pane {
                split = split.child(outline).child(Divider::vertical().build(cx));
            }
            split
                .child(doc_pane)
                .child(Divider::vertical().build(cx))
                .child(comments_col)
        };

        card_frame(
            t,
            CardStyle::Panel,
            col()
                .w_full()
                .clip()
                .child(toolbar)
                .child(Divider::horizontal().build(cx))
                .child(content),
        )
        .key(self.key)
        .role(Role::Region)
        .label(self.labels.name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn doc_thread_builder_sets_fields() {
        let th = DocThread::new(
            "t1",
            "h-overview",
            [CommentEntry::new("Ada", "2m", "Looks good", Tone::Accent)],
        )
        .quote("Core invariant")
        .resolved(true)
        .draft("Draft");
        assert_eq!(th.id, "t1");
        assert_eq!(th.anchor_heading, "h-overview");
        assert_eq!(th.quote.as_deref(), Some("Core invariant"));
        assert!(th.resolved);
        assert_eq!(th.draft, "Draft");
    }
}
