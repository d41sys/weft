//! [`MediaUpload`]: a place to drop or browse for images, and a grid of what was added, each
//! with its own progress or error, to remove or put in another order.
//!
//! The kit does no I/O. Files dropped on the zone reach the app by [`MediaUpload::on_files`]
//! as paths; the app makes a [`Picture`] of each (`Picture::from_file`), adds it to the
//! [`MediaUploadModel`] and uploads it, reporting progress back through the model. To shrink an
//! image before it is sent, the app calls [`weft::compress`] off the main thread (it scales to
//! a longest side and writes PNG or JPEG at a quality).

use std::path::PathBuf;
use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Cx, DragEvent, DragPhase, El, ImageFit, Key, KeyEvent, Picture, Role, col,
    el, icon, image, row,
};

use crate::button::{ButtonSize, IconButton};
use crate::card::{CardStyle, card_frame};
use crate::choice::Tone;
use crate::dropzone::{FileDropzone, FileDropzoneLabels};
use crate::look::Handler;
use crate::progress::{ProgressBar, Spinner};
use crate::typography::{Text, TypeSize};

/// One image added to a [`MediaUpload`].
#[derive(Clone, Debug, PartialEq)]
pub struct MediaItem {
    /// Stable id, unique in the model.
    pub id: String,
    /// The file's name, which also names the thumbnail for tools.
    pub name: String,
    /// The image.
    pub picture: Picture,
    /// How far its upload is, `0.0..=1.0`; `None` when none is running.
    pub progress: Option<f32>,
    /// Why it failed, in the app's words.
    pub error: Option<String>,
}

impl MediaItem {
    /// An item named `name` showing `picture`.
    pub fn new(id: impl Into<String>, name: impl Into<String>, picture: Picture) -> MediaItem {
        MediaItem {
            id: id.into(),
            name: name.into(),
            picture,
            progress: None,
            error: None,
        }
    }
}

/// What a [`MediaUpload`] keeps: the items in order and whether files hover over the zone.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MediaUploadModel {
    /// The images, in the order they show.
    pub items: Vec<MediaItem>,
    /// Whether files are being dragged over the zone.
    pub hovering: bool,
}

impl MediaUploadModel {
    /// A model of `items`.
    pub fn new(items: Vec<MediaItem>) -> MediaUploadModel {
        MediaUploadModel {
            items,
            hovering: false,
        }
    }

    fn find(&mut self, id: &str) -> Option<&mut MediaItem> {
        self.items.iter_mut().find(|i| i.id == id)
    }

    /// Adds `item` at the end.
    pub fn add(&mut self, item: MediaItem) {
        self.items.push(item);
    }

    /// Takes out the item `id`, and returns it.
    pub fn remove(&mut self, id: &str) -> Option<MediaItem> {
        let i = self.items.iter().position(|i| i.id == id)?;
        Some(self.items.remove(i))
    }

    /// Moves the item at `from` to `to` (held to the ends); false when nothing moved.
    pub fn move_item(&mut self, from: usize, to: usize) -> bool {
        if from >= self.items.len() {
            return false;
        }
        let to = to.min(self.items.len() - 1);
        if from == to {
            return false;
        }
        let it = self.items.remove(from);
        self.items.insert(to, it);
        true
    }

    /// Sets how far the upload of `id` is (`1.0` or more: done), clearing an error.
    pub fn set_progress(&mut self, id: &str, progress: f32) {
        if let Some(it) = self.find(id) {
            it.progress = Some(if progress.is_finite() {
                progress.clamp(0.0, 1.0)
            } else {
                0.0
            });
            it.error = None;
        }
    }

    /// Marks the upload of `id` as failed for `reason`.
    pub fn fail(&mut self, id: &str, reason: impl Into<String>) {
        if let Some(it) = self.find(id) {
            it.progress = None;
            it.error = Some(reason.into());
        }
    }
}

/// Where a thumbnail dragged `(dx, dy)` px from place `from` lands in a grid of `columns`
/// cells `pitch_x` by `pitch_y` px apart holding `count` items.
pub fn grid_drop_index(
    from: usize,
    dx: f32,
    dy: f32,
    pitch_x: f32,
    pitch_y: f32,
    columns: usize,
    count: usize,
) -> usize {
    if count == 0 {
        return 0;
    }
    let cols = columns.max(1) as i64;
    let step = |d: f32, pitch: f32| {
        if pitch > 0.0 && d.is_finite() {
            (d / pitch).round() as i64
        } else {
            0
        }
    };
    let (col, row) = (from as i64 % cols, from as i64 / cols);
    let col = (col + step(dx, pitch_x)).clamp(0, cols - 1);
    let row = (row + step(dy, pitch_y)).max(0);
    ((row * cols + col) as usize).min(count - 1)
}

type NameLabel = Rc<dyn Fn(&str) -> String>;

/// A drop and browse zone with a grid of the images added under it.
///
/// Files dragged over the zone light it; let go, their paths go to [`MediaUpload::on_files`].
/// Each thumbnail (`{key}:item:{id}`) shows the image cut to its cell, a bar while its upload
/// runs and the app's words when it failed. With [`MediaUpload::on_remove`] each has a remove
/// button (`{key}:remove:{id}`), and Delete removes the focused one; with
/// [`MediaUpload::on_move`] a thumbnail can be dragged to another cell or moved with Alt and
/// the arrows. The zone is a [`FileDropzone`].
pub struct MediaUpload<S> {
    key: Key,
    title: String,
    model: MediaUploadModel,
    get: fn(&mut S) -> &mut MediaUploadModel,
    hint: Option<String>,
    browse_label: Option<String>,
    columns: usize,
    aspect: f32,
    cell: f32,
    loading: Option<String>,
    progress_label: Option<NameLabel>,
    on_files: Option<Handler<S, Vec<PathBuf>>>,
    on_browse: Option<crate::look::Action<S>>,
    on_remove: Option<(NameLabel, Handler<S, MediaItem>)>,
    on_move: Option<crate::look::Action<S>>,
}

impl<S: 'static> MediaUpload<S> {
    /// A zone headed `title`, showing `model`, which `get` finds in the state.
    pub fn new(
        key: impl Into<Key>,
        title: impl Into<String>,
        model: &MediaUploadModel,
        get: fn(&mut S) -> &mut MediaUploadModel,
    ) -> MediaUpload<S> {
        MediaUpload {
            key: key.into(),
            title: title.into(),
            model: model.clone(),
            get,
            hint: None,
            browse_label: None,
            columns: 4,
            aspect: 1.0,
            cell: 120.0,
            loading: None,
            progress_label: None,
            on_files: None,
            on_browse: None,
            on_remove: None,
            on_move: None,
        }
    }

    /// The line under the title (what files, how large).
    pub fn hint(mut self, words: impl Into<String>) -> Self {
        self.hint = Some(words.into());
        self
    }

    /// The words on the browse button.
    pub fn browse_label(mut self, words: impl Into<String>) -> Self {
        self.browse_label = Some(words.into());
        self
    }

    /// How many thumbnails a row holds (4 unless set).
    pub fn columns(mut self, n: usize) -> Self {
        self.columns = n.max(1);
        self
    }

    /// A thumbnail's width over its height (1 unless set; `16.0 / 9.0` for wide).
    pub fn aspect_ratio(mut self, ratio: f32) -> Self {
        if ratio.is_finite() && ratio > 0.0 {
            self.aspect = ratio;
        }
        self
    }

    /// A thumbnail's width in px (120 unless set).
    pub fn cell_width(mut self, px: f32) -> Self {
        if px.is_finite() {
            self.cell = px.max(48.0);
        }
        self
    }

    /// Shows a spinner named `label` in the zone, while the app reads what was dropped.
    pub fn loading(mut self, label: impl Into<String>) -> Self {
        self.loading = Some(label.into());
        self
    }

    /// Names each item's progress bar for tools, from its file name (the name alone unless set).
    pub fn progress_label(mut self, name: impl Fn(&str) -> String + 'static) -> Self {
        self.progress_label = Some(Rc::new(name));
        self
    }

    /// Runs with the paths of files dropped on the zone.
    pub fn on_files(mut self, f: impl Fn(&mut S, &mut Act, Vec<PathBuf>) + 'static) -> Self {
        self.on_files = Some(Rc::new(f));
        self
    }

    /// Runs when the zone or its button is pressed: the app opens its file panel.
    pub fn on_browse(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_browse = Some(Rc::new(f));
        self
    }

    /// Gives each thumbnail a remove button named by `name` from the file name; the item is
    /// taken out of the model and given to `f`.
    pub fn on_remove(
        mut self,
        name: impl Fn(&str) -> String + 'static,
        f: impl Fn(&mut S, &mut Act, MediaItem) + 'static,
    ) -> Self {
        self.on_remove = Some((Rc::new(name), Rc::new(f)));
        self
    }

    /// Lets the thumbnails be put in another order; runs after the model's order changed.
    pub fn on_move(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_move = Some(Rc::new(f));
        self
    }

    /// Builds the zone and the grid.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let k = self.key.as_str().to_string();
        let get = self.get;

        let labels = FileDropzoneLabels {
            title: self.title.clone(),
            hint: self.hint.clone().unwrap_or_default(),
            browse: self.browse_label.clone().unwrap_or_default(),
            ..FileDropzoneLabels::default()
        };
        let mut zone = FileDropzone::new(format!("{k}:drop"), labels)
            .active(self.model.hovering)
            .on_drag(move |s, over| get(s).hovering = over);
        if let Some(f) = self.on_browse.clone() {
            zone = zone.on_browse(move |s, a| f(s, a));
        }
        if let Some(f) = self.on_files.clone() {
            zone = zone.on_drop(move |s, a, paths| f(s, a, paths));
        }
        let mut zone = zone.build(cx);
        if let Some(label) = &self.loading {
            zone = zone.child(
                row()
                    .w_full()
                    .justify(weft::Justify::Center)
                    .child(Spinner::new(format!("{k}:loading"), label.clone()).build(cx)),
            );
        }

        let mut root = col().key(k.clone()).w_full().gap(t.spacing.s3).child(zone);
        if self.model.items.is_empty() {
            return root;
        }

        let cols = self.columns;
        let (w, h) = (self.cell, (self.cell / self.aspect).round());
        let gap = t.spacing.s2;
        let count = self.model.items.len();
        let mut grid = col().w_full().gap(gap);
        let mut line = row().gap(gap);
        for (i, it) in self.model.items.iter().enumerate() {
            let failed = it.error.is_some();
            let mut thumb = el()
                .size(w, h)
                .radius(t.radii.medium)
                .clip()
                .fill(c.sunken)
                .child(
                    image(&it.picture)
                        .fit(ImageFit::Cover)
                        .size(w, h)
                        .a11y_hidden(true),
                );
            if failed {
                thumb = thumb.border(1.5, c.danger);
            }
            if let Some(p) = it.progress
                && p < 0.999
            {
                let name = match &self.progress_label {
                    Some(f) => f(&it.name),
                    None => it.name.clone(),
                };
                thumb = thumb.child(
                    el().absolute().start(6.0).end(6.0).bottom(6.0).child(
                        ProgressBar::new(format!("{k}:progress:{}", it.id), name)
                            .value(Some(f64::from(p)))
                            .build(cx)
                            .w_full(),
                    ),
                );
            } else if it.progress.is_some() {
                thumb = thumb.child(
                    el().absolute()
                        .top(6.0)
                        .start(6.0)
                        .size(20.0, 20.0)
                        .radius(t.radii.pill)
                        .center()
                        .fill(c.raised)
                        .child(icon(Builtin::CircleCheck).size(14.0).color(c.success).el()),
                );
            }
            if let Some((name, f)) = &self.on_remove {
                let (f, id) = (Rc::clone(f), it.id.clone());
                thumb = thumb.child(
                    // On a disc of its own: a picture can be any colour under it.
                    el().absolute()
                        .top(4.0)
                        .end(4.0)
                        .radius(t.radii.small)
                        .fill(c.raised)
                        .child(
                            IconButton::new(
                                format!("{k}:remove:{}", it.id),
                                name(&it.name),
                                Builtin::Close,
                            )
                            .size(ButtonSize::XSmall)
                            .tone(Tone::Neutral)
                            .on_press(move |s, a| {
                                if let Some(gone) = get(s).remove(&id) {
                                    f(s, a, gone);
                                }
                            })
                            .build(cx),
                        ),
                );
            }

            let mut cell = col()
                .key(format!("{k}:item:{}", it.id))
                .role(Role::Image)
                .label(it.name.clone())
                .w(w)
                .gap(4.0)
                .focusable()
                .focus_ring(c.focus_ring)
                .radius(t.radii.medium)
                .child(thumb);
            if let Some(why) = &it.error {
                cell = cell.value_text(why.clone()).child(
                    row()
                        .gap(4.0)
                        .align(Align::Center)
                        .child(
                            icon(Builtin::CircleAlert)
                                .size(12.0)
                                .color(c.danger)
                                .el()
                                .shrink(0.0),
                        )
                        .child(
                            Text::new(why.clone())
                                .size(TypeSize::Xs)
                                .tone(Tone::Danger)
                                .wrap(true)
                                .max_lines(2)
                                .build(cx),
                        ),
                );
            }

            let removable = self.on_remove.clone();
            let movable = self.on_move.clone();
            let id = it.id.clone();
            cell = cell.on_key_with(move |s, a, ev: &KeyEvent| {
                let m = get(s);
                let Some(i) = m.items.iter().position(|x| x.id == id) else {
                    return false;
                };
                if ev.mods.alt
                    && let Some(f) = &movable
                {
                    let to = match ev.key.as_str() {
                        "ArrowLeft" | "ArrowUp" if i > 0 => {
                            i - if ev.key == "ArrowUp" { cols.min(i) } else { 1 }
                        }
                        "ArrowRight" => i + 1,
                        "ArrowDown" => i + cols,
                        _ => return false,
                    };
                    if m.move_item(i, to) {
                        f(s, a);
                    }
                    return true;
                }
                if (ev.key == "Delete" || ev.key == "Backspace")
                    && !ev.mods.cmd
                    && !ev.mods.ctrl
                    && let Some((_, f)) = &removable
                {
                    if let Some(gone) = m.remove(&id) {
                        f(s, a, gone);
                    }
                    return true;
                }
                false
            });
            if let Some(f) = self.on_move.clone() {
                let id = it.id.clone();
                let (px, py) = (w + gap, h + gap);
                cell = cell.on_drag_with(move |s, a, ev: DragEvent| {
                    if ev.phase != DragPhase::End {
                        return;
                    }
                    let m = get(s);
                    if let Some(i) = m.items.iter().position(|x| x.id == id) {
                        let to = grid_drop_index(i, ev.dx, ev.dy, px, py, cols, count);
                        if m.move_item(i, to) {
                            f(s, a);
                        }
                    }
                });
            }

            line = line.child(cell);
            if (i + 1) % cols == 0 || i + 1 == count {
                grid = grid.child(std::mem::replace(&mut line, row().gap(gap)));
            }
        }
        root = root.child(card_frame(t, CardStyle::Panel, grid).pad(t.spacing.s3));
        root
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dragged_thumbnail_lands_in_the_cell_under_it() {
        // Four to a row, cells 100 px apart, ten items.
        let at = |from, dx, dy| grid_drop_index(from, dx, dy, 100.0, 100.0, 4, 10);
        assert_eq!(at(0, 30.0, 10.0), 0, "not far enough");
        assert_eq!(at(0, 160.0, 0.0), 2);
        assert_eq!(at(1, 0.0, 100.0), 5);
        assert_eq!(at(3, 400.0, 0.0), 3, "held to its row's end");
        assert_eq!(at(2, 0.0, 900.0), 9, "held to the last item");
        assert_eq!(at(5, -900.0, -900.0), 0);
        assert_eq!(grid_drop_index(0, 0.0, 0.0, 1.0, 1.0, 4, 0), 0);
    }

    #[test]
    fn the_model_moves_removes_and_reports() {
        let pic = Picture::from_bytes(Vec::<u8>::new());
        let mut m = MediaUploadModel::new(
            ["a", "b", "c"]
                .map(|id| MediaItem::new(id, id, pic.clone()))
                .to_vec(),
        );
        assert!(m.move_item(0, 9));
        assert_eq!(
            m.items.iter().map(|i| i.id.as_str()).collect::<Vec<_>>(),
            ["b", "c", "a"]
        );
        assert!(!m.move_item(1, 1) && !m.move_item(7, 0));
        m.set_progress("c", 1.7);
        assert_eq!(m.items[1].progress, Some(1.0));
        m.fail("c", "Too large");
        assert_eq!(
            (m.items[1].progress, m.items[1].error.as_deref()),
            (None, Some("Too large"))
        );
        assert_eq!(m.remove("b").map(|i| i.id), Some("b".into()));
        assert!(m.remove("b").is_none());
    }
}
