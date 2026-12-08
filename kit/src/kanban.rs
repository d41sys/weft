//! Multi-column [`KanbanBoard`]: displays status columns
//! with item count pills, priority/tag metadata, and quick one-click card advancement between
//! columns.

use std::rc::Rc;

use weft::{Act, Align, Builtin, Cx, El, Key, Role, col, el, row, text};

use crate::avatar::Avatar;
use crate::button::{ButtonSize, IconButton};
use crate::card::{CardStyle, card_frame};
use crate::choice::Tone;
use crate::look::{Handler, quick, scaled};
use crate::status_indicator::StatusIndicator;
use crate::tag::Tag;

/// One task card inside a [`KanbanColumn`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KanbanCard {
    /// Stable card identifier (e.g. `"WFT-104"`).
    pub id: String,
    /// Card headline.
    pub title: String,
    /// Optional tag pill (e.g. `"Metal"`, `"a11y"`).
    pub tag: Option<String>,
    /// Semantic priority / category tone.
    pub tone: Tone,
    /// Optional assignee initials (e.g. `"AL"`).
    pub assignee: Option<String>,
}

impl KanbanCard {
    /// Creates a kanban card with `id` and `title`.
    pub fn new(id: impl Into<String>, title: impl Into<String>) -> KanbanCard {
        KanbanCard {
            id: id.into(),
            title: title.into(),
            tag: None,
            tone: Tone::Neutral,
            assignee: None,
        }
    }

    /// Sets a category tag and tone.
    pub fn tag(mut self, label: impl Into<String>, tone: Tone) -> Self {
        self.tag = Some(label.into());
        self.tone = tone;
        self
    }

    /// Sets assignee initials shown in the card footer.
    pub fn assignee(mut self, initials: impl Into<String>) -> Self {
        self.assignee = Some(initials.into());
        self
    }
}

/// One vertical status column inside a [`KanbanBoard`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KanbanColumn {
    /// Column identifier.
    pub id: String,
    /// Column heading (e.g. `"Todo"`, `"In Progress"`, `"Done"`).
    pub title: String,
    /// Accent dot tone for the column header.
    pub tone: Tone,
    /// Cards currently in this column.
    pub cards: Vec<KanbanCard>,
}

impl KanbanColumn {
    /// Creates a kanban column.
    pub fn new(
        id: impl Into<String>,
        title: impl Into<String>,
        tone: Tone,
        cards: impl IntoIterator<Item = KanbanCard>,
    ) -> KanbanColumn {
        KanbanColumn {
            id: id.into(),
            title: title.into(),
            tone,
            cards: cards.into_iter().collect(),
        }
    }
}

/// Event emitted when a user moves a card from one column to another.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KanbanMove {
    /// Identifier of the card being moved.
    pub card_id: String,
    /// Source column index.
    pub from_col: usize,
    /// Destination column index.
    pub to_col: usize,
}

/// Helper that applies a [`KanbanMove`] to a mutable slice of columns.
pub fn apply_kanban_move(columns: &mut [KanbanColumn], mv: &KanbanMove) -> bool {
    if mv.from_col >= columns.len() || mv.to_col >= columns.len() || mv.from_col == mv.to_col {
        return false;
    }
    let Some(pos) = columns[mv.from_col]
        .cards
        .iter()
        .position(|c| c.id == mv.card_id)
    else {
        return false;
    };
    let card = columns[mv.from_col].cards.remove(pos);
    columns[mv.to_col].cards.push(card);
    true
}

/// Multi-column workflow kanban board.
pub struct KanbanBoard<S> {
    key: Key,
    columns: Vec<KanbanColumn>,
    on_move: Option<Handler<S, KanbanMove>>,
}

impl<S: 'static> KanbanBoard<S> {
    /// Creates a kanban board from `columns`.
    pub fn new(
        key: impl Into<Key>,
        columns: impl IntoIterator<Item = KanbanColumn>,
    ) -> KanbanBoard<S> {
        KanbanBoard {
            key: key.into(),
            columns: columns.into_iter().collect(),
            on_move: None,
        }
    }

    /// Called when a card is moved to an adjacent column.
    pub fn on_move(mut self, f: impl Fn(&mut S, &mut Act, KanbanMove) + 'static) -> Self {
        self.on_move = Some(Rc::new(f));
        self
    }

    /// Builds the kanban board element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key_str = self.key.as_str().to_string();
        let col_count = self.columns.len();

        let mut board = row()
            .key(self.key)
            .role(Role::Region)
            .label("Kanban board")
            .w_full()
            .align(Align::Stretch)
            .gap(t.spacing.s3);

        for (ci, col_spec) in self.columns.into_iter().enumerate() {
            let header = row()
                .w_full()
                .align(Align::Center)
                .gap(6.0)
                .child(
                    StatusIndicator::tone(col_spec.tone)
                        .label(col_spec.title.clone())
                        .dot_only()
                        .build(cx),
                )
                .child(
                    text(col_spec.title)
                        .font_size(t.text.xs.size)
                        .weight(t.text.weight.semibold)
                        .color(c.text_strong)
                        .grow(1.0),
                )
                .child(Tag::new(col_spec.cards.len().to_string()).build(cx));

            let mut lane = card_frame(t, CardStyle::Sunken, col())
                .w(0.0)
                .grow(1.0)
                .min_w(160.0)
                .pad(t.spacing.s2 + 2.0)
                .gap(t.spacing.s2)
                .child(header);

            if col_spec.cards.is_empty() {
                lane = lane.child(
                    row()
                        .w_full()
                        .min_h(56.0)
                        .radius(t.radii.small)
                        .border(1.0, c.line.with_alpha(0.55))
                        .center()
                        .child(
                            text("No items")
                                .font_size(t.text.xs.size)
                                .color(c.text_muted),
                        ),
                );
            }

            for card in col_spec.cards {
                let mut foot = row().w_full().align(Align::Center).gap(6.0);
                if let Some(tag) = &card.tag {
                    foot = foot.child(Tag::new(tag.clone()).tone(card.tone).build(cx));
                }
                foot = foot.child(el().grow(1.0));
                if let Some(who) = &card.assignee {
                    foot = foot.child(
                        Avatar::new(who.clone(), who.clone())
                            .size(scaled(t, 20.0))
                            .build(cx),
                    );
                }
                if let Some(cb) = &self.on_move {
                    if ci > 0 {
                        let cb_l = Rc::clone(cb);
                        let id_l = card.id.clone();
                        let prev = IconButton::new(
                            format!("{key_str}:mv-l:{}", card.id),
                            format!("Move {} left", card.title),
                            Builtin::ChevronLeft,
                        )
                        .size(ButtonSize::XSmall)
                        .tone(Tone::Neutral)
                        .on_press(move |s, a| {
                            cb_l(
                                s,
                                a,
                                KanbanMove {
                                    card_id: id_l.clone(),
                                    from_col: ci,
                                    to_col: ci - 1,
                                },
                            );
                        });
                        foot = foot.child(prev.build(cx));
                    }
                    if ci + 1 < col_count {
                        let cb_r = Rc::clone(cb);
                        let id_r = card.id.clone();
                        let next = IconButton::new(
                            format!("{key_str}:mv-r:{}", card.id),
                            format!("Move {} right", card.title),
                            Builtin::ChevronRight,
                        )
                        .size(ButtonSize::XSmall)
                        .tone(Tone::Neutral)
                        .on_press(move |s, a| {
                            cb_r(
                                s,
                                a,
                                KanbanMove {
                                    card_id: id_r.clone(),
                                    from_col: ci,
                                    to_col: ci + 1,
                                },
                            );
                        });
                        foot = foot.child(next.build(cx));
                    }
                }

                let card_box = card_frame(t, CardStyle::Panel, col())
                    .key(format!("{key_str}:card:{}", card.id))
                    .w_full()
                    .pad(t.spacing.s2 + 2.0)
                    .gap(6.0)
                    .hover_border(c.line_strong)
                    .animate(quick(t))
                    .child(text(card.id).font_size(t.text.xs.size).color(c.text_muted))
                    .child(
                        text(card.title)
                            .font_size(t.text.sm.size)
                            .weight(t.text.weight.medium)
                            .color(c.text_strong),
                    )
                    .child(foot);
                lane = lane.child(card_box);
            }

            board = board.child(lane);
        }

        board
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apply_kanban_move_transfers_card_between_columns() {
        let mut cols = vec![
            KanbanColumn::new(
                "todo",
                "Todo",
                Tone::Neutral,
                [KanbanCard::new("T-1", "Task")],
            ),
            KanbanColumn::new("done", "Done", Tone::Success, []),
        ];
        assert!(apply_kanban_move(
            &mut cols,
            &KanbanMove {
                card_id: "T-1".into(),
                from_col: 0,
                to_col: 1,
            }
        ));
        assert!(cols[0].cards.is_empty());
        assert_eq!(cols[1].cards.len(), 1);
    }
}
