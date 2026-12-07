//! Multi-column [`KanbanBoard`]: displays status columns
//! with item count pills, priority/tag metadata, and quick one-click card advancement between
//! columns.

use std::rc::Rc;

use weft::{Act, Align, Builtin, Cx, El, Key, Role, col, el, icon, row, text};

use crate::choice::Tone;
use crate::look::{Handler, held, hover, pressable, quick, scaled, tone_color, tone_tint};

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
            let dot_col = tone_color(t, col_spec.tone);
            let header = row()
                .w_full()
                .align(Align::Center)
                .gap(6.0)
                .child(el().size(7.0, 7.0).radius(3.5).fill(dot_col).shrink(0.0))
                .child(
                    text(col_spec.title)
                        .font_size(t.text.xs.size)
                        .weight(t.text.weight.semibold)
                        .color(c.text_strong)
                        .grow(1.0),
                )
                .child(
                    row()
                        .min_h(18.0)
                        .pad_xy(6.0, 0.0)
                        .radius(t.radii.pill)
                        .fill(c.raised)
                        .border(1.0, c.line)
                        .center()
                        .child(
                            text(col_spec.cards.len().to_string())
                                .font_size(scaled(t, 11.0))
                                .color(c.text_muted),
                        ),
                );

            let mut lane = col()
                .w(0.0)
                .grow(1.0)
                .min_w(160.0)
                .pad(t.spacing.s2 + 2.0)
                .gap(8.0)
                .fill(c.sunken)
                .border(1.0, c.line)
                .radius(t.radii.medium)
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
                                .color(c.text_faint),
                        ),
                );
            }

            for card in col_spec.cards {
                let mut foot = row().w_full().align(Align::Center).gap(6.0);
                if let Some(tag) = &card.tag {
                    let t_col = if card.tone == Tone::Neutral {
                        c.text_muted
                    } else {
                        tone_color(t, card.tone)
                    };
                    foot = foot.child(
                        row()
                            .min_h(18.0)
                            .pad_xy(6.0, 0.0)
                            .radius(4.0)
                            .fill(tone_tint(t, card.tone))
                            .center()
                            .child(
                                text(tag.clone())
                                    .font_size(scaled(t, 11.0))
                                    .weight(t.text.weight.medium)
                                    .color(t_col),
                            ),
                    );
                }
                foot = foot.child(el().grow(1.0));
                if let Some(who) = &card.assignee {
                    let badge = scaled(t, 20.0);
                    foot = foot.child(
                        el().size(badge, badge)
                            .radius(badge * 0.5)
                            .fill(c.sunken)
                            .border(1.0, c.line)
                            .center()
                            .child(
                                text(who.clone())
                                    .font_size(scaled(t, 11.0))
                                    .weight(t.text.weight.semibold)
                                    .color(c.text_body),
                            ),
                    );
                }
                if let Some(cb) = &self.on_move {
                    if ci > 0 {
                        let cb_l = Rc::clone(cb);
                        let id_l = card.id.clone();
                        let prev = row()
                            .key(format!("{key_str}:mv-l:{}", card.id))
                            .role(Role::Button)
                            .pressed_scale(crate::look::PRESS_SCALE)
                            .label(format!("Move {} left", card.title))
                            .size(20.0, 20.0)
                            .radius(4.0)
                            .hover_fill(hover(t))
                            .pressed_fill(held(t))
                            .animate(quick(t))
                            .center()
                            .child(
                                icon(Builtin::ChevronLeft)
                                    .size(11.0)
                                    .color(c.text_muted)
                                    .el(),
                            )
                            .on_press_with(move |s, a| {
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
                        foot = foot.child(pressable(t, prev, false));
                    }
                    if ci + 1 < col_count {
                        let cb_r = Rc::clone(cb);
                        let id_r = card.id.clone();
                        let next = row()
                            .key(format!("{key_str}:mv-r:{}", card.id))
                            .role(Role::Button)
                            .pressed_scale(crate::look::PRESS_SCALE)
                            .label(format!("Move {} right", card.title))
                            .size(20.0, 20.0)
                            .radius(4.0)
                            .hover_fill(hover(t))
                            .pressed_fill(held(t))
                            .animate(quick(t))
                            .center()
                            .child(
                                icon(Builtin::ChevronRight)
                                    .size(11.0)
                                    .color(c.text_muted)
                                    .el(),
                            )
                            .on_press_with(move |s, a| {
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
                        foot = foot.child(pressable(t, next, false));
                    }
                }

                let card_box = col()
                    .key(format!("{key_str}:card:{}", card.id))
                    .w_full()
                    .pad(t.spacing.s2 + 2.0)
                    .gap(6.0)
                    .fill(c.raised)
                    .border(1.0, c.line)
                    .hover_border(c.line_strong)
                    .radius(t.radii.small)
                    .animate(quick(t))
                    .child(text(card.id).font_size(scaled(t, 11.0)).color(c.text_muted))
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
