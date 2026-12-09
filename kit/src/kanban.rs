//! Multi-column [`KanbanBoard`]: status columns with a count (and a work-in-progress limit),
//! cards a person drags between and within columns (a gap opens where the card would land),
//! moves with Alt and the arrow keys, and an add-card button per column.

use std::rc::Rc;

use weft::motion::Transition;
use weft::{Act, Align, Builtin, Cx, El, Key, KeyEvent, Role, col, el, row, text};

use crate::avatar::Avatar;
use crate::button::{Button, ButtonSize, ButtonVariant};
use crate::card::{CardStyle, card_frame};
use crate::choice::Tone;
use crate::look::{Handler, expand_spring, scaled};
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
    /// The most cards the column should hold (its work-in-progress limit), if it has one.
    pub limit: Option<usize>,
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
            limit: None,
        }
    }

    /// The column's work-in-progress limit: the count reads `cards / limit`, in the warning
    /// tone when the column is full and the danger tone past it.
    pub fn limit(mut self, most: usize) -> Self {
        self.limit = Some(most);
        self
    }
}

/// A card moved by a drag or the keyboard.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KanbanMove {
    /// Identifier of the card being moved.
    pub card_id: String,
    /// Source column index.
    pub from_col: usize,
    /// Destination column index (the same as `from_col` for a move within a column).
    pub to_col: usize,
    /// Where the card is to be in the destination column once it is there, from its top.
    pub to_index: usize,
}

/// Applies a [`KanbanMove`] to the columns: the card leaves its column and goes in at
/// `to_index` of the destination (the end when that is past it). False, and nothing changed,
/// when a column or the card is not there or the card would stay where it is.
pub fn apply_kanban_move(columns: &mut [KanbanColumn], mv: &KanbanMove) -> bool {
    if mv.from_col >= columns.len() || mv.to_col >= columns.len() {
        return false;
    }
    let Some(pos) = columns[mv.from_col]
        .cards
        .iter()
        .position(|c| c.id == mv.card_id)
    else {
        return false;
    };
    if mv.from_col == mv.to_col {
        return weft::move_item(&mut columns[mv.from_col].cards, pos, mv.to_index);
    }
    let card = columns[mv.from_col].cards.remove(pos);
    let to = &mut columns[mv.to_col].cards;
    to.insert(mv.to_index.min(to.len()), card);
    true
}

/// Where a card dropped at `slot` (a place between the cards of column `to_col`, `0` above the
/// first) ends up, for a card that was at `from` of column `from_col`: the index it takes once
/// it has left its place, or `None` when that is where it is.
fn landing(from: (usize, usize), to_col: usize, slot: usize) -> Option<usize> {
    let (from_col, index) = from;
    if from_col != to_col {
        return Some(slot);
    }
    (slot != index && slot != index + 1).then(|| if index < slot { slot - 1 } else { slot })
}

/// What a held card carries: `kanban:<board>:<column>:<index>`.
fn payload(board: &str, col: usize, index: usize) -> String {
    format!("kanban:{board}:{col}:{index}")
}

fn parse_payload(payload: &str, board: &str) -> Option<(usize, usize)> {
    let rest = payload.strip_prefix("kanban:")?.strip_prefix(board)?;
    let (c, i) = rest.strip_prefix(':')?.split_once(':')?;
    Some((c.parse().ok()?, i.parse().ok()?))
}

/// Moves the card at `(column, index)` to the slot `(column, slot)`, telling the app.
type Mover<S> = Rc<dyn Fn(&mut S, &mut Act, (usize, usize), (usize, usize))>;

/// Multi-column workflow board.
///
/// Each card is keyed `{key}:card:{id}` and can be picked up: while it is held it lifts (a
/// little larger and lighter) and a gap as tall as it opens where it would land, the cards
/// below sliding down to make room. Alt with Up and Down moves the focused card within its
/// column, Alt with the arrow towards the start or the end of the row moves it to the column
/// beside, level with where it was or at the end; the focus stays on it. Tools hear each column
/// as a list named by its title. Every word comes from the app: the column titles,
/// [`KanbanBoard::label`], [`KanbanBoard::empty_label`], [`KanbanBoard::card_hint`] and
/// [`KanbanBoard::add_card`].
pub struct KanbanBoard<S> {
    key: Key,
    columns: Vec<KanbanColumn>,
    label: Option<String>,
    empty: Option<String>,
    hint: Option<String>,
    on_move: Option<Handler<S, KanbanMove>>,
    add: Option<(String, Handler<S, usize>)>,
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
            label: None,
            empty: None,
            hint: None,
            on_move: None,
            add: None,
        }
    }

    /// The name tools give the board.
    pub fn label(mut self, words: impl Into<String>) -> Self {
        self.label = Some(words.into());
        self
    }

    /// What an empty column says in its drop zone.
    pub fn empty_label(mut self, words: impl Into<String>) -> Self {
        self.empty = Some(words.into());
        self
    }

    /// What tools say of each card besides its title, in the app's words: how to move it with
    /// the keys ("Alt and the arrow keys move the card"), which is not otherwise told.
    pub fn card_hint(mut self, words: impl Into<String>) -> Self {
        self.hint = Some(words.into());
        self
    }

    /// Runs when a card is dropped somewhere else or moved with the keyboard. The board only
    /// asks; [`apply_kanban_move`] moves the card in the app's columns.
    pub fn on_move(mut self, f: impl Fn(&mut S, &mut Act, KanbanMove) + 'static) -> Self {
        self.on_move = Some(Rc::new(f));
        self
    }

    /// Shows a button named `words` at the foot of each column, which runs `f` with the
    /// column's index.
    pub fn add_card(
        mut self,
        words: impl Into<String>,
        f: impl Fn(&mut S, &mut Act, usize) + 'static,
    ) -> Self {
        self.add = Some((words.into(), Rc::new(f)));
        self
    }

    /// Builds the kanban board element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let k = self.key.as_str().to_string();
        let cols = Rc::new(
            self.columns
                .iter()
                .map(|c| c.cards.iter().map(|card| card.id.clone()).collect())
                .collect::<Vec<Vec<String>>>(),
        );
        let ncols = cols.len();

        // The card held, and the slot it would land in.
        let drag = cx.drag();
        let held = drag.as_ref().and_then(|d| parse_payload(&d.payload, &k));
        let target = held.zip(drag.as_ref()).and_then(|(from, drag)| {
            let over = drag.over.as_ref()?;
            let rest = over.key.as_ref()?.as_str().strip_prefix(&k)?;
            let slot = if let Some(gap) = rest.strip_prefix(":gap:") {
                let (ci, slot) = gap.split_once(':')?;
                (ci.parse().ok()?, slot.parse().ok()?)
            } else if let Some(lane) = rest.strip_prefix(":lane:") {
                let ci: usize = lane.parse().ok()?;
                (ci, cols.get(ci)?.len())
            } else {
                let id = rest.strip_prefix(":card:")?;
                let after = over.after_y;
                cols.iter().enumerate().find_map(|(ci, ids)| {
                    let i = ids.iter().position(|x| x == id)?;
                    Some((ci, i + usize::from(after)))
                })?
            };
            landing(from, slot.0, slot.1).map(|_| (slot, drag.size.h))
        });

        // Moves card `from` to slot `(col, slot)`, telling the app.
        let mover: Option<Mover<S>> = self.on_move.clone().map(|f| {
            let cols = Rc::clone(&cols);
            Rc::new(
                move |s: &mut S, a: &mut Act, from: (usize, usize), to: (usize, usize)| {
                    let Some(id) = cols.get(from.0).and_then(|ids| ids.get(from.1)) else {
                        return;
                    };
                    if let Some(to_index) = cols
                        .get(to.0)
                        .and_then(|dest| landing(from, to.0, to.1.min(dest.len())))
                    {
                        f(
                            s,
                            a,
                            KanbanMove {
                                card_id: id.clone(),
                                from_col: from.0,
                                to_col: to.0,
                                to_index,
                            },
                        );
                    }
                },
            ) as Mover<S>
        });
        let drop_at = |slot: (usize, usize)| {
            let mover = mover.clone();
            let k = k.clone();
            move |s: &mut S, a: &mut Act, drop: &weft::ItemDrop| {
                if let (Some(m), Some(from)) = (&mover, parse_payload(&drop.payload, &k)) {
                    m(s, a, from, slot);
                }
            }
        };

        let mut board = row()
            .key(self.key)
            .role(Role::Region)
            .w_full()
            .align(Align::Stretch)
            .gap(t.spacing.s3);
        if let Some(words) = self.label {
            board = board.label(words);
        }

        // As tall as the card held, so nothing moves when it lands.
        let gap = |ci: usize, slot: usize, height: f32| {
            el().key(format!("{k}:gap:{ci}:{slot}"))
                .w_full()
                .h(height)
                .shrink(0.0)
                .radius(t.radii.medium)
                .fill(c.accent.with_alpha(0.06))
                .border(1.0, c.accent.with_alpha(0.45))
                .a11y_hidden(true)
                .enter(Transition::fade(expand_spring()).scale(0.96))
                .on_item_drop_with(drop_at((ci, slot)))
        };

        for (ci, column) in self.columns.into_iter().enumerate() {
            let count = column.cards.len();
            let (count_words, count_tone) = match column.limit {
                Some(most) if count > most => (format!("{count}/{most}"), Tone::Danger),
                Some(most) if count == most => (format!("{count}/{most}"), Tone::Warning),
                Some(most) => (format!("{count}/{most}"), Tone::Neutral),
                None => (count.to_string(), Tone::Neutral),
            };
            let header = row()
                .w_full()
                .align(Align::Center)
                .gap(6.0)
                .pad_xy(2.0, 0.0)
                .child(
                    StatusIndicator::tone(column.tone)
                        .label(column.title.clone())
                        .dot_only()
                        .build(cx),
                )
                .child(
                    text(column.title)
                        .key(format!("{k}:title:{ci}"))
                        .font_size(t.text.xs.size)
                        .weight(t.text.weight.semibold)
                        .color(c.text_strong)
                        .grow(1.0),
                )
                .child(Tag::new(count_words).tone(count_tone).build(cx));

            // A list of its cards, named by its title.
            let mut lane = card_frame(t, CardStyle::Sunken, col())
                .key(format!("{k}:lane:{ci}"))
                .role(Role::List)
                .labelled_by(format!("{k}:title:{ci}"))
                .w(0.0)
                .grow(1.0)
                .min_w(160.0)
                .pad(t.spacing.s2 + 2.0)
                .gap(t.spacing.s2)
                .on_item_drop_with(drop_at((ci, count)))
                .child(header);

            let gap_at = target
                .filter(|&((tc, _), _)| tc == ci)
                .map(|((_, slot), h)| (slot, h));
            if count == 0 && gap_at.is_none() {
                let mut zone = row()
                    .w_full()
                    .min_h(scaled(t, 56.0))
                    .radius(t.radii.medium)
                    .border(1.0, c.line.with_alpha(0.55))
                    .center();
                if let Some(words) = &self.empty {
                    zone = zone.child(
                        text(words.clone())
                            .font_size(t.text.xs.size)
                            .color(c.text_muted),
                    );
                }
                lane = lane.child(zone);
            }

            for (i, card) in column.cards.into_iter().enumerate() {
                if let Some((_, height)) = gap_at.filter(|&(slot, _)| slot == i) {
                    lane = lane.child(gap(ci, i, height));
                }
                lane = lane.child(Self::card(
                    cx,
                    &k,
                    card,
                    (ci, i),
                    (count, ncols),
                    self.hint.as_deref(),
                    &mover,
                ));
            }
            if let Some((_, height)) = gap_at.filter(|&(slot, _)| slot == count) {
                lane = lane.child(gap(ci, count, height));
            }

            if let Some((words, f)) = &self.add {
                let f = Rc::clone(f);
                lane = lane.child(el().grow(1.0)).child(
                    Button::new(format!("{k}:add:{ci}"), words.clone())
                        .icon(Builtin::Plus)
                        .variant(ButtonVariant::Ghost)
                        .size(ButtonSize::Small)
                        .on_press(move |s, a| f(s, a, ci))
                        .build(cx)
                        .w_full(),
                );
            }

            board = board.child(lane);
        }

        board
    }

    fn card(
        cx: &Cx,
        k: &str,
        card: KanbanCard,
        (ci, i): (usize, usize),
        (count, ncols): (usize, usize),
        hint: Option<&str>,
        mover: &Option<Mover<S>>,
    ) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = format!("{k}:card:{}", card.id);
        let lifted = cx
            .drag()
            .is_some_and(|d| d.source.as_ref().is_some_and(|s| s.as_str() == key));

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

        let mut item = card_frame(t, CardStyle::Panel, col())
            .key(key.clone())
            .role(Role::ListItem)
            .label(card.title.clone())
            .w_full()
            .pad(t.spacing.s2 + 2.0)
            .gap(6.0)
            .hover_border(c.line_strong)
            .child(text(card.id).font_size(t.text.xs.size).color(c.text_muted))
            .child(
                text(card.title)
                    .font_size(t.text.sm.size)
                    .weight(t.text.weight.medium)
                    .color(c.text_strong),
            )
            .child(foot)
            .scale(if lifted { 1.03 } else { 1.0 })
            .opacity(if lifted { 0.88 } else { 1.0 })
            .animate(expand_spring());
        if lifted {
            item = item.border(1.0, c.accent);
        }
        if let Some(words) = hint.filter(|_| mover.is_some()) {
            item = item.describe(words.to_string());
        }
        let Some(m) = mover else {
            return item;
        };
        let (m_drop, m_key) = (Rc::clone(m), Rc::clone(m));
        let k_drop = k.to_string();
        item.focusable()
            .focus_ring(c.focus_ring)
            .cursor(weft::Cursor::Grab)
            .draggable(payload(k, ci, i))
            .on_item_drop_with(move |s, a, drop| {
                if let Some(from) = parse_payload(&drop.payload, &k_drop) {
                    m_drop(s, a, from, (ci, i + usize::from(drop.after_y())));
                }
            })
            .on_key_with(move |s, a: &mut Act, ev: &KeyEvent| {
                let mods = ev.mods;
                if !mods.alt || mods.ctrl || mods.cmd || mods.shift {
                    return false;
                }
                let (back, forward) = if a.rtl() {
                    ("ArrowRight", "ArrowLeft")
                } else {
                    ("ArrowLeft", "ArrowRight")
                };
                // Slots: `i` is above this card, `i + 2` below the next one; in the column beside,
                // level with it, or its end when that column is shorter.
                let to = match ev.key.as_str() {
                    "ArrowUp" if i > 0 => (ci, i - 1),
                    "ArrowDown" if i + 1 < count => (ci, i + 2),
                    k if k == back && ci > 0 => (ci - 1, i),
                    k if k == forward && ci + 1 < ncols => (ci + 1, i),
                    _ => return false,
                };
                m_key(s, a, (ci, i), to);
                // The card is made again in its new column, which the focus does not follow
                // by itself.
                a.focus(key.clone());
                true
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn columns() -> Vec<KanbanColumn> {
        vec![
            KanbanColumn::new(
                "todo",
                "Todo",
                Tone::Neutral,
                [
                    KanbanCard::new("T-1", "Task"),
                    KanbanCard::new("T-2", "Next"),
                ],
            ),
            KanbanColumn::new(
                "done",
                "Done",
                Tone::Success,
                [KanbanCard::new("D-1", "Old")],
            ),
        ]
    }

    fn ids(col: &KanbanColumn) -> Vec<&str> {
        col.cards.iter().map(|c| c.id.as_str()).collect()
    }

    #[test]
    fn a_keyboard_move_to_a_shorter_lane_reports_a_valid_slot_and_keeps_focus() {
        let mut cols = columns();
        cols[1].cards.clear();
        let mut rt = weft::Runtime::new(
            cols,
            |cols, cx| {
                KanbanBoard::new("board", cols.iter().cloned())
                    .on_move(|cols: &mut Vec<KanbanColumn>, _, mv| {
                        assert_eq!(mv.to_index, 0);
                        let card = cols[mv.from_col].cards.remove(1);
                        cols[mv.to_col].cards.insert(mv.to_index, card);
                    })
                    .build(cx)
            },
            (600.0, 360.0),
            1.0,
            false,
        );
        assert!(rt.focus("board:card:T-2"));
        assert!(rt.key_down(&KeyEvent::new("ArrowRight").alt()));
        assert_eq!(ids(&rt.state()[1]), ["T-2"]);
        assert_eq!(
            rt.focused().as_ref().map(Key::as_str),
            Some("board:card:T-2")
        );
    }

    #[test]
    fn a_card_moves_to_its_slot_in_another_column() {
        let mut cols = columns();
        assert!(apply_kanban_move(
            &mut cols,
            &KanbanMove {
                card_id: "T-1".into(),
                from_col: 0,
                to_col: 1,
                to_index: 0,
            }
        ));
        assert_eq!(ids(&cols[0]), ["T-2"]);
        assert_eq!(ids(&cols[1]), ["T-1", "D-1"]);
    }

    #[test]
    fn a_card_moves_within_its_column() {
        let mut cols = columns();
        // Dropped below the next card: slot 2, which is index 1 once it has left index 0.
        let to_index = landing((0, 0), 0, 2).expect("a move");
        assert_eq!(to_index, 1);
        assert!(apply_kanban_move(
            &mut cols,
            &KanbanMove {
                card_id: "T-1".into(),
                from_col: 0,
                to_col: 0,
                to_index,
            }
        ));
        assert_eq!(ids(&cols[0]), ["T-2", "T-1"]);
        // Dropped just above or just below itself, it stays.
        assert_eq!(landing((0, 1), 0, 1), None);
        assert_eq!(landing((0, 1), 0, 2), None);
    }

    #[test]
    fn a_payload_reads_back_only_for_its_board() {
        let p = payload("board", 2, 5);
        assert_eq!(parse_payload(&p, "board"), Some((2, 5)));
        assert_eq!(parse_payload(&p, "boar"), None);
        assert_eq!(parse_payload("reorder:board:1", "board"), None);
    }
}
