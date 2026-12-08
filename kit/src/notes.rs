//! Structured communication [`Note`] layered over `weft_md::Markdown`: renders `facts`
//! key-value grids, `steps` status lists, and `size` diffstat bars alongside standard Markdown.

use weft::{Align, Builtin, Cx, El, Family, Key, Role, col, el, icon, row, text};
use weft_md::Markdown;

use crate::choice::Tone;
use crate::divider::Divider;
use crate::look::tone_ink;
use crate::tag::Tag;

/// Status of one step in a `steps` block inside [`Note`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoteStepStatus {
    /// Completed step.
    Done,
    /// Currently active step.
    Active,
    /// Queued / pending step.
    Pending,
    /// Blocked or failed step.
    Error,
}

/// Structured section inside a [`Note`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NoteBlock {
    /// Standard Markdown rendered via `weft_md::Markdown`.
    Markdown(String),
    /// Key-value fact table (`(label, value)`).
    Facts(Vec<(String, String)>),
    /// Ordered checklist of `(status, title, optional note)`.
    Steps(Vec<(NoteStepStatus, String, Option<String>)>),
    /// Diffstat summary (`(label, insertions, deletions)`).
    Size {
        /// Label shown beside the diffstat bar.
        label: String,
        /// Added lines count.
        added: u32,
        /// Removed lines count.
        removed: u32,
    },
}

/// Clean structured communication document combining rich Markdown with compact status blocks.
pub struct Note {
    key: Key,
    blocks: Vec<NoteBlock>,
}

impl Note {
    /// Creates an empty note with `key`.
    pub fn new(key: impl Into<Key>) -> Note {
        Note {
            key: key.into(),
            blocks: Vec::new(),
        }
    }

    /// Appends a standard Markdown block.
    pub fn markdown(mut self, src: impl Into<String>) -> Self {
        self.blocks.push(NoteBlock::Markdown(src.into()));
        self
    }

    /// Appends a compact key-value facts grid.
    pub fn facts(
        mut self,
        pairs: impl IntoIterator<Item = (impl Into<String>, impl Into<String>)>,
    ) -> Self {
        self.blocks.push(NoteBlock::Facts(
            pairs
                .into_iter()
                .map(|(k, v)| (k.into(), v.into()))
                .collect(),
        ));
        self
    }

    /// Appends a structured step progress list.
    pub fn steps(
        mut self,
        rows: impl IntoIterator<Item = (NoteStepStatus, impl Into<String>, Option<String>)>,
    ) -> Self {
        self.blocks.push(NoteBlock::Steps(
            rows.into_iter()
                .map(|(st, t, n)| (st, t.into(), n))
                .collect(),
        ));
        self
    }

    /// Appends a compact additions/deletions diffstat bar.
    pub fn size(mut self, label: impl Into<String>, added: u32, removed: u32) -> Self {
        self.blocks.push(NoteBlock::Size {
            label: label.into(),
            added,
            removed,
        });
        self
    }

    /// Builds the structured note element.
    pub fn build<S: 'static>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let mut root = col()
            .key(self.key.clone())
            .role(Role::Group)
            .w_full()
            .gap(t.spacing.s3);

        for (i, block) in self.blocks.into_iter().enumerate() {
            match block {
                NoteBlock::Markdown(src) => {
                    let mut md: Markdown<S> = Markdown::new()
                        .key(format!("{}:md{i}", self.key))
                        .ease(false);
                    md.push_str(&src);
                    root = root.child(md.view(cx));
                }
                NoteBlock::Facts(pairs) => {
                    let mut grid = col()
                        .w_full()
                        .fill(c.raised)
                        .border(1.0, c.line)
                        .radius(t.radii.medium)
                        .clip();
                    for (ri, (k, v)) in pairs.into_iter().enumerate() {
                        if ri > 0 {
                            grid = grid.child(Divider::horizontal().build(cx));
                        }
                        grid = grid.child(
                            row()
                                .w_full()
                                .pad_xy(t.spacing.s3, t.spacing.s2)
                                .align(Align::Center)
                                .gap(t.spacing.s3)
                                .child(
                                    text(k)
                                        .w(120.0)
                                        .font_size(t.text.xs.size)
                                        .weight(t.text.weight.medium)
                                        .color(c.text_muted),
                                )
                                .child(
                                    text(v)
                                        .grow(1.0)
                                        .font_size(t.text.sm.size)
                                        .color(c.text_strong),
                                ),
                        );
                    }
                    root = root.child(grid);
                }
                NoteBlock::Steps(rows) => {
                    let mut list = col()
                        .w_full()
                        .pad(t.spacing.s3)
                        .gap(t.spacing.s2)
                        .fill(c.raised)
                        .border(1.0, c.line)
                        .radius(t.radii.medium);
                    for (st, title, note) in rows {
                        let (glyph, color, badge) = match st {
                            NoteStepStatus::Done => (Builtin::CircleCheck, c.success, None),
                            NoteStepStatus::Active => (
                                Builtin::CircleDot,
                                c.accent,
                                Some(("Running", Tone::Accent)),
                            ),
                            NoteStepStatus::Pending => (Builtin::Circle, c.text_muted, None),
                            NoteStepStatus::Error => (
                                Builtin::CircleAlert,
                                c.danger,
                                Some(("Error", Tone::Danger)),
                            ),
                        };
                        let mut line = row()
                            .w_full()
                            .align(Align::Center)
                            .gap(t.spacing.s2)
                            .child(icon(glyph).size(15.0).color(color).el())
                            .child(
                                text(title)
                                    .font_size(t.text.sm.size)
                                    .weight(t.text.weight.medium)
                                    .color(c.text_strong),
                            );
                        if let Some(note) = note {
                            line = line.child(
                                text(note)
                                    .font_size(t.text.xs.size)
                                    .color(c.text_muted)
                                    .grow(1.0),
                            );
                        } else {
                            line = line.child(el().grow(1.0));
                        }
                        if let Some((w, tone)) = badge {
                            line = line.child(Tag::new(w).tone(tone).build(cx));
                        }
                        list = list.child(line);
                    }
                    root = root.child(list);
                }
                NoteBlock::Size {
                    label,
                    added,
                    removed,
                } => {
                    let total = added.saturating_add(removed).max(1) as f32;
                    let add_frac = added as f32 / total;
                    let rem_frac = removed as f32 / total;
                    root = root.child(
                        row()
                            .w_full()
                            .pad_xy(t.spacing.s3, t.spacing.s2)
                            .gap(t.spacing.s3)
                            .align(Align::Center)
                            .fill(c.raised)
                            .border(1.0, c.line)
                            .radius(t.radii.medium)
                            .child(
                                text(label)
                                    .font_size(t.text.sm.size)
                                    .weight(t.text.weight.medium)
                                    .color(c.text_strong)
                                    .grow(1.0),
                            )
                            .child(
                                text(format!("+{added}"))
                                    .family(Family::Mono)
                                    .font_size(t.text.xs.size)
                                    .color(tone_ink(t, Tone::Success)),
                            )
                            .child(
                                text(format!("-{removed}"))
                                    .family(Family::Mono)
                                    .font_size(t.text.xs.size)
                                    .color(c.danger),
                            )
                            .child(
                                row()
                                    .w(64.0)
                                    .h(6.0)
                                    .radius(3.0)
                                    .clip()
                                    .fill(c.line)
                                    .child(el().grow(add_frac).fill(c.success))
                                    .child(el().grow(rem_frac).fill(c.danger)),
                            ),
                    );
                }
            }
        }
        root
    }
}
