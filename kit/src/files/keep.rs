//! What is kept together: the files attached to something ([`AttachmentList`]), a folder
//! ([`FolderCard`]) and how full the place is ([`StorageBar`]).

use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Color, ColorExt, Cx, El, Key, Path, Picture, Point, Rect, Role, col, el,
    image, path, row, text, wrap_row,
};

use super::shelf::{ById, extension, leaf, name_tail, size_words, thumb};
use crate::button::{ButtonSize, ButtonVariant, IconButton};
use crate::card::{CardStyle, card_frame};
use crate::choice::Tone;
use crate::data_theme::{DataMode, series_color};
use crate::look::{
    Action, Handler, Inset, Press, Pressing, collapse_exit, gentle, mark_enter, pressable, quick,
    scaled, slip_spring, tone_color,
};
use crate::values::{FileUnits, MiddleTruncate};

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
            let mut face = if tiles {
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
                    .child(thumb(cx, &item.name, item.picture.as_ref(), 28.0))
                    .child(row().grow(1.0).min_w(0.0).child(name.grow(1.0)))
                    .children(detail)
            };
            if let Some(f) = self.on_open.clone() {
                let of = item.id.clone();
                face = pressable(
                    t,
                    face.key(format!("{id}:open"))
                        .role(Role::Button)
                        .label(item.name.clone())
                        .value_text(item.detail.clone())
                        .radius(inset.radius)
                        .press(t, Press::Card)
                        .on_press_with(move |s, a| f(s, a, of.clone())),
                    false,
                );
            }
            let remove = self.on_remove.clone().map(|f| {
                let of = item.id.clone();
                IconButton::new(
                    format!("{id}:remove"),
                    format!("{}: {}", self.labels.remove, item.name),
                    Builtin::Close,
                )
                .variant(if tiles {
                    ButtonVariant::Secondary
                } else {
                    ButtonVariant::Ghost
                })
                .size(ButtonSize::XSmall)
                .on_press(move |s, a| f(s, a, of.clone()))
                .build(cx)
            });
            let mut card = card_frame(t, CardStyle::Panel, if tiles { col() } else { row() })
                .key(id)
                .role(Role::ListItem)
                .label(item.name.clone())
                .enter(mark_enter())
                .exit(collapse_exit(t))
                .animate(quick(t));
            card = if tiles {
                // The line round the card is part of the gap.
                card.w(tile)
                    .pad_edges(weft::Edges::all(inset.gap - 1.0))
                    .hover_group()
                    .child(face)
                    .children(remove.map(|b| {
                        el().absolute()
                            .top(inset.gap + 2.0)
                            .end(inset.gap + 2.0)
                            .show_on_hover()
                            .animate(quick(t))
                            .child(b)
                    }))
            } else {
                card.w_full()
                    .align(Align::Center)
                    .gap(t.spacing.s1)
                    .pad_xy(t.spacing.s2, 5.0)
                    .child(face)
                    .children(remove)
            };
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
                            .max_lines(1),
                    )
                    .child(
                        text(self.detail.clone())
                            .font_size(t.text.xs.size)
                            .color(c.text_muted)
                            .max_lines(1),
                    ),
            );
        if let Some(f) = self.on_open {
            root = pressable(
                t,
                root.role(Role::Button)
                    .label(self.name)
                    .value_text(self.detail)
                    .hover_group()
                    .hover_fill(crate::look::hover_veil(t))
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

// ---- How full ----

/// One kind of thing that takes room.
#[derive(Clone, Debug, PartialEq)]
pub struct StoragePart {
    /// What it is ("Photos").
    pub label: String,
    /// The room it takes, in bytes.
    pub bytes: u64,
}

impl StoragePart {
    /// A part called `label`.
    pub fn new(label: impl Into<String>, bytes: u64) -> StoragePart {
        StoragePart {
            label: label.into(),
            bytes,
        }
    }
}

/// Writes the line over a [`StorageBar`] from the used and the whole size.
pub type UsedWords = Rc<dyn Fn(&str, &str) -> String>;

/// The words of a [`StorageBar`].
#[derive(Clone)]
pub struct StorageLabels {
    /// The bar's name ("Storage").
    pub name: String,
    /// The legend's word for what is left ("Free").
    pub free: String,
    /// The line over the bar, for the used and the whole size ("42 GB of 100 GB used").
    pub used: UsedWords,
    /// The units of sizes.
    pub units: FileUnits,
}

/// The share of the bar each part takes of `quota`; of their own total when together they are
/// more than it. All zero when there is nothing.
pub fn storage_shares(parts: &[u64], quota: u64) -> Vec<f32> {
    let used: u128 = parts.iter().map(|&b| u128::from(b)).sum();
    let whole = used.max(u128::from(quota));
    parts
        .iter()
        .map(|&b| {
            if whole == 0 {
                0.0
            } else {
                (b as f64 / whole as f64) as f32
            }
        })
        .collect()
}

/// How full a quota is, by kind: one bar in parts, and a legend that lights one part up.
pub struct StorageBar<S> {
    key: Key,
    parts: Vec<StoragePart>,
    quota: u64,
    labels: StorageLabels,
    selected: Option<usize>,
    on_select: Option<Handler<S, Option<usize>>>,
}

impl<S: 'static> StorageBar<S> {
    /// `parts` of a place that holds `quota` bytes.
    pub fn new(
        key: impl Into<Key>,
        parts: impl IntoIterator<Item = StoragePart>,
        quota: u64,
        labels: StorageLabels,
    ) -> StorageBar<S> {
        StorageBar {
            key: key.into(),
            parts: parts.into_iter().collect(),
            quota,
            labels,
            selected: None,
            on_select: None,
        }
    }

    /// The part that is lit.
    pub fn selected(mut self, part: Option<usize>) -> Self {
        self.selected = part;
        self
    }

    /// Makes the legend a row of toggles: the part pressed, or `None` when it was lit already.
    pub fn on_select(mut self, f: impl Fn(&mut S, &mut Act, Option<usize>) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Builds the bar and its legend.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let k = self.key.clone();
        let n = self.parts.len();
        let sizes: Vec<u64> = self.parts.iter().map(|p| p.bytes).collect();
        let shares = storage_shares(&sizes, self.quota);
        let used = sizes.iter().fold(0_u64, |a, &b| a.saturating_add(b));
        let color = |i: usize| series_color(t, DataMode::Categorical, i, n);
        let selected = self.selected.filter(|&i| i < n);
        let dim = |i: usize| {
            if selected.is_none_or(|s| s == i) {
                1.0
            } else {
                0.25
            }
        };
        let words = |b: u64| size_words(cx, b, &self.labels.units);
        let headline = (self.labels.used)(&words(used), &words(self.quota));
        let over = used > self.quota;

        let mut bar = row()
            .key(format!("{k}:bar"))
            .role(Role::ProgressBar)
            .label(self.labels.name.clone())
            .value_text(headline.clone())
            .w_full()
            .h(10.0)
            .radius(t.radii.pill)
            .clip()
            .fill(c.sunken);
        for (i, share) in shares.iter().enumerate() {
            if *share <= 0.0 {
                continue;
            }
            bar = bar.child(
                el().key(format!("{k}:segment:{i}"))
                    .h(10.0)
                    .w_frac(*share)
                    // A sliver is still seen.
                    .min_w(3.0)
                    .shrink(1.0)
                    .fill(color(i))
                    .opacity(dim(i))
                    .tooltip(format!("{} · {}", self.parts[i].label, words(sizes[i])))
                    .animate(gentle(t)),
            );
        }
        let mut legend = wrap_row().w_full().gap(t.spacing.s1).line_gap(t.spacing.s1);
        let entry = |dot: Color, name: &str, size: String| {
            row()
                .align(Align::Center)
                .gap(6.0)
                .pad_xy(6.0, 3.0)
                .radius(t.radii.small)
                .child(el().size(8.0, 8.0).radius(4.0).fill(dot))
                .child(
                    text(name.to_owned())
                        .font_size(t.text.xs.size)
                        .color(c.text_body),
                )
                .child(text(size).font_size(t.text.xs.size).color(c.text_muted))
        };
        for (i, part) in self.parts.iter().enumerate() {
            let size = words(part.bytes);
            let mut e = entry(color(i), &part.label, size.clone())
                .key(format!("{k}:part:{i}"))
                .opacity(dim(i))
                .animate(quick(t));
            if let Some(f) = self.on_select.clone() {
                let next = (selected != Some(i)).then_some(i);
                e = pressable(
                    t,
                    e.role(Role::Button)
                        .label(format!("{} · {size}", part.label))
                        .checked(selected == Some(i))
                        .hover_fill(crate::look::hover_veil(t))
                        .press(t, Press::Compact)
                        .on_press_with(move |s, a| f(s, a, next)),
                    false,
                )
                .opacity(dim(i));
            }
            legend = legend.child(e);
        }
        if !over {
            legend = legend.child(entry(
                c.line_strong,
                &self.labels.free,
                words(self.quota - used),
            ));
        }
        col()
            .key(self.key)
            .role(Role::Group)
            .label(self.labels.name.clone())
            .w_full()
            .gap(t.spacing.s2)
            .child(
                text(headline)
                    .key(format!("{k}:used"))
                    .font_size(t.text.sm.size)
                    .weight(t.text.weight.medium)
                    .color(if over { c.danger } else { c.text_strong }),
            )
            .child(bar)
            .child(legend)
    }
}
