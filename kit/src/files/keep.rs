//! What is kept together: the files attached to something ([`AttachmentList`]) and a folder
//! ([`FolderCard`]).

use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Color, ColorExt, Cx, El, Key, Path, Picture, Point, Rect, Role, col, el,
    image, path, row, text, wrap_row,
};

use super::shelf::{ById, extension, leaf, name_tail, thumb};
use crate::button::{ButtonSize, ButtonVariant, IconButton};
use crate::card::{CardStyle, card_frame};
use crate::choice::Tone;
use crate::look::{
    Action, Inset, Press, Pressing, collapse_exit, held, hover, hover_surface, mark_enter,
    pressable, quick, scaled, slip_spring, tone_color,
};
use crate::values::MiddleTruncate;

use weft::motion::Transition;

// ---- What is attached ----

/// One attached file.
#[derive(Clone, Debug, PartialEq)]
pub struct AttachmentItem {
    /// The app's id for it, unique in the list.
    pub id: String,
    /// Its name.
    pub name: String,
    /// A line about it: its size, in the app's words.
    pub detail: String,
    /// Its picture, when it has one to show.
    pub picture: Option<Picture>,
}

impl AttachmentItem {
    /// A file called `name`.
    pub fn new(id: impl Into<String>, name: impl Into<String>) -> AttachmentItem {
        AttachmentItem {
            id: id.into(),
            name: name.into(),
            detail: String::new(),
            picture: None,
        }
    }

    /// The line about it.
    pub fn detail(mut self, words: impl Into<String>) -> Self {
        self.detail = words.into();
        self
    }

    /// Its picture.
    pub fn picture(mut self, picture: Picture) -> Self {
        self.picture = Some(picture);
        self
    }
}

/// The words of an [`AttachmentList`].
#[derive(Clone, Debug)]
pub struct AttachmentLabels {
    /// The list's name for tools ("Attachments").
    pub name: String,
    /// The remove buttons' name, said before the file's ("Remove").
    pub remove: String,
}

/// Attached files, as short rows or as tiles with their pictures.
pub struct AttachmentList<S> {
    key: Key,
    items: Vec<AttachmentItem>,
    labels: AttachmentLabels,
    tiles: bool,
    on_open: Option<ById<S>>,
    on_remove: Option<ById<S>>,
}

impl<S: 'static> AttachmentList<S> {
    /// The list of `items`, as rows.
    pub fn new(
        key: impl Into<Key>,
        items: impl IntoIterator<Item = AttachmentItem>,
        labels: AttachmentLabels,
    ) -> AttachmentList<S> {
        AttachmentList {
            key: key.into(),
            items: items.into_iter().collect(),
            labels,
            tiles: false,
            on_open: None,
            on_remove: None,
        }
    }

    /// Square tiles with a large picture instead of rows.
    pub fn tiles(mut self, on: bool) -> Self {
        self.tiles = on;
        self
    }

    /// Called with the id of a pressed file.
    pub fn on_open(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_open = Some(Rc::new(f));
        self
    }

    /// Called with the id of a file to take off.
    pub fn on_remove(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_remove = Some(Rc::new(f));
        self
    }

    /// Builds the list.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let k = self.key.clone();
        let tiles = self.tiles;
        let tile = scaled(t, 116.0);
        let preview = 84.0;
        let inset = Inset::of(t);
        const REMOVE: ButtonSize = ButtonSize::XSmall;
        // The button lies over the end of a row, as far from that edge as from the row's top.
        let remove_gap = t.spacing.s2 - 1.0;
        let row_end = if self.on_remove.is_some() {
            remove_gap + REMOVE.resolved_height(t) + t.spacing.s2
        } else {
            t.spacing.s2
        };
        let mut list = if tiles { wrap_row() } else { col().w_full() };
        list = list
            .key(self.key)
            .role(Role::List)
            .label(self.labels.name.clone())
            .gap(if tiles { t.spacing.s2 } else { 4.0 });
        for item in self.items {
            let id = format!("{k}:item:{}", item.id);
            let tail = name_tail(&item.name, extension(&item.name).len() + 3);
            let name = MiddleTruncate::new(format!("{id}:name"), item.name.clone())
                .keep_end(tail)
                .build(cx);
            let detail = (!item.detail.is_empty()).then(|| {
                text(item.detail.clone())
                    .font_size(t.text.xs.size)
                    .color(c.text_muted)
                    .shrink(0.0)
                    .max_lines(1)
            });
            let face = if tiles {
                let art = match &item.picture {
                    Some(p) => image(p)
                        .fit(weft::ImageFit::Cover)
                        .size(tile - 2.0 * inset.gap, preview)
                        .radius(inset.radius)
                        .clip()
                        .a11y_hidden(true),
                    None => el()
                        .size(tile - 2.0 * inset.gap, preview)
                        .radius(inset.radius)
                        .fill(c.sunken)
                        .center()
                        .child(leaf(cx, &item.name, 46.0)),
                };
                col()
                    .w_full()
                    .gap(4.0)
                    .child(art)
                    .child(col().w_full().pad_xy(4.0, 0.0).child(name).children(detail))
            } else {
                row()
                    .grow(1.0)
                    .min_w(0.0)
                    .align(Align::Center)
                    .gap(t.spacing.s2)
                    .pad_xy(t.spacing.s2, 5.0)
                    .pad_end(row_end)
                    .child(thumb(cx, &item.name, item.picture.as_ref(), 28.0))
                    .child(row().grow(1.0).min_w(0.0).child(name.grow(1.0)))
                    .children(detail)
            };
            // What lights up is the whole card, never a box in it, and it stays lit while the
            // pointer is on the button over it.
            let frame = |e: El<S>| card_frame(t, CardStyle::Panel, e);
            let (mut card, mut face) = if tiles {
                // The line is the face's, which sinks as one under a press.
                let face = frame(col().w(tile)).pad(inset.pad(1.0)).child(face);
                let card = el().w(tile).fill(c.raised).radius(t.radii.medium);
                (card, face.fill(Color::TRANSPARENT))
            } else {
                let inner = Inset::at(t.radii.medium, 1.0).radius;
                (frame(row().w_full()), face.w_full().radius(inner))
            };
            if let Some(f) = self.on_open.clone() {
                let of = item.id.clone();
                card = card.hover_fill(hover_surface(t, c.raised));
                face = face
                    .key(format!("{id}:open"))
                    .role(Role::Button)
                    .label(item.name.clone())
                    .value_text(item.detail.clone())
                    .pressed_fill(held(t))
                    .animate(quick(t))
                    .on_press_with(move |s, a| f(s, a, of.clone()));
                if tiles {
                    face = face.press(t, Press::Card);
                }
                face = pressable(t, face, false);
            }
            card = card
                .key(id.clone())
                .role(Role::ListItem)
                .label(item.name.clone())
                .enter(mark_enter())
                .exit(collapse_exit(t))
                .animate(quick(t))
                .child(face);
            if let Some(f) = self.on_remove.clone() {
                let of = item.id.clone();
                let button = IconButton::new(
                    format!("{id}:remove"),
                    format!("{}: {}", self.labels.remove, item.name),
                    Builtin::Close,
                )
                .variant(if tiles {
                    ButtonVariant::Secondary
                } else {
                    ButtonVariant::Ghost
                })
                .size(REMOVE)
                .on_press(move |s, a| f(s, a, of.clone()))
                .build(cx);
                // A group of its own, so its light is not the card's.
                let over = row().absolute().hover_group().child(button);
                card = card.child(if tiles {
                    over.top(inset.gap + 2.0)
                        .end(inset.gap + 2.0)
                        .show_on_hover()
                        .animate(quick(t))
                } else {
                    over.top(0.0)
                        .bottom(0.0)
                        .end(remove_gap)
                        .align(Align::Center)
                });
            }
            list = list.child(card);
        }
        list
    }
}

// ---- A folder ----

/// A folder as a tile: it opens a little under the pointer or the keyboard, and pressing it
/// opens it in the app.
pub struct FolderCard<S> {
    key: Key,
    name: String,
    detail: String,
    tone: Tone,
    on_open: Option<Action<S>>,
}

impl<S: 'static> FolderCard<S> {
    /// The folder `name`, with a line about it ("24 files").
    pub fn new(
        key: impl Into<Key>,
        name: impl Into<String>,
        detail: impl Into<String>,
    ) -> FolderCard<S> {
        FolderCard {
            key: key.into(),
            name: name.into(),
            detail: detail.into(),
            tone: Tone::Accent,
            on_open: None,
        }
    }

    /// The colour of the folder.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// Called when it is pressed.
    pub fn on_open(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_open = Some(Rc::new(f));
        self
    }

    /// Builds the tile.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let k = self.key.clone();
        let ink = tone_color(t, self.tone);
        let (w, h) = (96.0, 72.0);
        let view = Rect::new(0.0, 0.0, w, h);
        let layer = |p: Path| {
            path(p)
                .view_box(view)
                .absolute()
                .left(0.0)
                .top(0.0)
                .size(w, h)
                .a11y_hidden(true)
        };
        // The back, with its tab.
        let mut back = Path::new();
        back.move_to(Point::new(0.0, 8.0))
            .quad_to(Point::new(0.0, 2.0), Point::new(6.0, 2.0))
            .line_to(Point::new(32.0, 2.0))
            .quad_to(Point::new(36.0, 2.0), Point::new(39.0, 6.0))
            .line_to(Point::new(42.0, 10.0))
            .line_to(Point::new(90.0, 10.0))
            .quad_to(Point::new(96.0, 10.0), Point::new(96.0, 16.0))
            .line_to(Point::new(96.0, 66.0))
            .quad_to(Point::new(96.0, 72.0), Point::new(90.0, 72.0))
            .line_to(Point::new(6.0, 72.0))
            .quad_to(Point::new(0.0, 72.0), Point::new(0.0, 66.0))
            .close();
        let front = Path::rect(Rect::new(0.0, 22.0, w, h - 22.0));
        let open = || Transition::new(slip_spring());
        // At rest the flap stands up and the papers are inside; reached, it gives way.
        let paper = |x: f32, turn: f32, lift: f32, id: &str| {
            col()
                .key(format!("{k}:{id}"))
                .absolute()
                .left(x)
                .top(16.0 - lift)
                .size(58.0, 42.0)
                .radius(4.0)
                .fill(Color::WHITE)
                .border(1.0, Color::BLACK.with_alpha(0.14))
                .pad(7.0)
                .gap(4.0)
                .rotate(turn)
                .until_reached(open().offset(0.0, lift))
                .child(
                    el().size(30.0, 3.0)
                        .radius(2.0)
                        .fill(Color::BLACK.with_alpha(0.2)),
                )
                .child(
                    el().size(40.0, 3.0)
                        .radius(2.0)
                        .fill(Color::BLACK.with_alpha(0.12)),
                )
        };
        let art = el()
            .size(w, h)
            .shrink(0.0)
            .dir(weft::Direction::Ltr)
            .child(layer(back).path_fill(ink.mix(Color::BLACK, 0.22)))
            .child(paper(14.0, -5.0, 9.0, "paper-a"))
            .child(paper(26.0, 4.0, 13.0, "paper-b"))
            .child(
                el().absolute()
                    .left(0.0)
                    .top(0.0)
                    .size(w, h)
                    .translate(0.0, 5.0)
                    .until_reached(open().offset(0.0, -5.0))
                    .child(
                        // The bottom stays put: the flap is cut where the folder ends.
                        el().size(w, h - 5.0)
                            .clip()
                            .child(layer(front).path_fill(ink).path_round_corners(7.0)),
                    ),
            );
        let mut root = col()
            .key(self.key)
            .shrink(0.0)
            .w(scaled(t, 124.0))
            .align(Align::Center)
            .gap(t.spacing.s2)
            .pad_xy(t.spacing.s2, t.spacing.s3)
            .radius(t.radii.medium)
            .child(art)
            .child(
                col()
                    .w_full()
                    .align(Align::Center)
                    .gap(1.0)
                    .child(
                        text(self.name.clone())
                            .font_size(t.text.sm.size)
                            .weight(t.text.weight.medium)
                            .color(c.text_strong)
                            .max_lines(1)
                            .tooltip_when_cut(),
                    )
                    .child(
                        text(self.detail.clone())
                            .font_size(t.text.xs.size)
                            .color(c.text_muted)
                            .max_lines(1)
                            .tooltip_when_cut(),
                    ),
            );
        if let Some(f) = self.on_open {
            root = pressable(
                t,
                root.role(Role::Button)
                    .label(self.name)
                    .value_text(self.detail)
                    .hover_group()
                    .hover_fill(hover(t))
                    .pressed_fill(held(t))
                    .press(t, Press::Card)
                    .on_press_with(move |s, a| f(s, a)),
                false,
            );
        } else {
            root = root.role(Role::Group).label(self.name).hover_group();
        }
        root
    }
}
