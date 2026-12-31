//! Things kept: a file's leaf ([`FileIcon`]), a file and how far it has got ([`FileCard`],
//! [`UploadQueue`]), what is attached ([`AttachmentList`]) and a folder
//! ([`FolderCard`]).

use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Color, Cx, El, Join, Key, Path, Picture, Point, Rect, Role, col, el,
    image, path, row, text,
};

use crate::button::{Button, ButtonSize, ButtonVariant, IconButton};
use crate::card::{CardStyle, card_frame};
use crate::choice::Tone;
use crate::data_theme::{DataMode, series_color};
use crate::file_kind::FileKind;
use crate::look::{
    Action, Handler, Inset, collapse_exit, drawn_check, eased_height, held, hover_surface,
    ink_on_fill, pressable, quick, reveal_slip,
};
use crate::progress::ProgressBar;
use crate::values::{FileUnits, MiddleTruncate};

// ---- A file's leaf ----

/// The colour a kind of file is labelled with.
fn kind_color(cx: &Cx, kind: FileKind) -> Color {
    let t = cx.theme();
    let at = match kind {
        FileKind::Document => 0,
        FileKind::Audio | FileKind::Folder => 1,
        FileKind::Image => 2,
        FileKind::Video => 3,
        FileKind::Archive => 4,
        FileKind::Code => 5,
        FileKind::Data => 6,
        FileKind::Config | FileKind::Other => return t.colors.text_muted,
    };
    series_color(t, DataMode::Categorical, at, 7)
}

/// What a file's label says: its extension in capitals, four letters at most.
pub(super) fn extension(name: &str) -> String {
    let ext = match name.rsplit_once('.') {
        Some((_, ext)) => ext,
        None => "",
    };
    ext.chars().take(4).flat_map(char::to_uppercase).collect()
}

/// How much of the end of `name` to keep beside its cut middle: `want` characters or a few
/// less, so that the cut is not beside a space, which would be lost there.
pub(super) fn name_tail(name: &str, want: usize) -> usize {
    let chars: Vec<char> = name.chars().collect();
    let n = chars.len();
    let want = want.min(n / 2);
    (1..=want)
        .rev()
        .find(|&k| !chars[n - k].is_whitespace() && !chars[n - k - 1].is_whitespace())
        .unwrap_or(want)
}

/// The leaf of `name`, `size` px high.
pub(super) fn leaf<S>(cx: &Cx, name: &str, size: f32) -> El<S> {
    let t = cx.theme();
    let c = &t.colors;
    let kind = FileKind::of(name);
    let tint = kind_color(cx, kind);
    let w = (size * 0.8).round();
    // Drawn 32 x 40; the fold is at the far corner.
    let view = Rect::new(0.0, 0.0, 32.0, 40.0);
    let mut body = Path::new();
    body.move_to(Point::new(5.0, 1.0))
        .line_to(Point::new(21.0, 1.0))
        .line_to(Point::new(31.0, 11.0))
        .line_to(Point::new(31.0, 35.0))
        .quad_to(Point::new(31.0, 39.0), Point::new(27.0, 39.0))
        .line_to(Point::new(5.0, 39.0))
        .quad_to(Point::new(1.0, 39.0), Point::new(1.0, 35.0))
        .line_to(Point::new(1.0, 5.0))
        .quad_to(Point::new(1.0, 1.0), Point::new(5.0, 1.0))
        .close();
    let mut fold = Path::new();
    fold.move_to(Point::new(21.0, 1.0))
        .line_to(Point::new(21.0, 8.0))
        .quad_to(Point::new(21.0, 11.0), Point::new(24.0, 11.0))
        .line_to(Point::new(31.0, 11.0))
        .close();
    let shape = |p: Path| path(p).view_box(view).size(w, size).a11y_hidden(true);
    let line = (1.2 * 32.0 / w).max(1.0);
    let mut out = el()
        .size(w, size)
        .shrink(0.0)
        .dir(weft::Direction::Ltr)
        .child(
            shape(body)
                .path_fill(c.raised)
                .path_stroke(c.line_strong, line)
                .stroke_join(Join::Round),
        )
        .child(
            shape(fold)
                .absolute()
                .left(0.0)
                .top(0.0)
                .path_fill(c.sunken)
                .path_stroke(c.line_strong, line)
                .stroke_join(Join::Round),
        );
    let ext = extension(name);
    let band_h = (size * 0.3).round();
    let band = el()
        .absolute()
        .left(0.0)
        .bottom((size * 0.13).round())
        .size((w * 0.88).round(), band_h)
        .radius((size / 16.0).min(4.0))
        .fill(tint)
        .center();
    // Letters under 7 px are a smear: a small leaf keeps the band alone.
    let font = (band_h * 0.72).min(w * 0.24);
    out = out.child(if font >= 7.0 && !ext.is_empty() {
        band.child(
            text(ext)
                .font_size(font)
                .weight(t.text.weight.bold)
                .color(ink_on_fill(tint))
                .wrap(false)
                .a11y_hidden(true),
        )
    } else {
        band
    });
    out
}

/// A leaf of paper with its corner folded and a coloured label saying what kind of file it is,
/// by the name alone.
pub struct FileIcon {
    name: String,
    size: f32,
}

impl FileIcon {
    /// The leaf of the file `name`, which tools hear.
    pub fn new(name: impl Into<String>) -> FileIcon {
        FileIcon {
            name: name.into(),
            size: 40.0,
        }
    }

    /// Its height in px, `16..=256`.
    pub fn size(mut self, px: f32) -> Self {
        if px.is_finite() {
            self.size = px.clamp(16.0, 256.0);
        }
        self
    }

    /// Builds the leaf.
    pub fn build<S>(self, cx: &Cx) -> El<S> {
        leaf(cx, &self.name, self.size)
            .role(Role::Image)
            .label(self.name)
    }
}

/// A square picture of a file: its own when it has one, else its leaf.
pub(super) fn thumb<S>(cx: &Cx, name: &str, picture: Option<&Picture>, side: f32) -> El<S> {
    let t = cx.theme();
    match picture {
        Some(p) => image(p)
            .fit(weft::ImageFit::Cover)
            .size(side, side)
            .radius(t.radii.small)
            .clip()
            .a11y_hidden(true),
        None => el()
            .size(side, side)
            .shrink(0.0)
            .center()
            .child(leaf(cx, name, side)),
    }
}

// ---- A file and how far it has got ----

/// Where a file stands.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum FileState {
    /// It is there.
    #[default]
    Ready,
    /// It waits its turn.
    Queued,
    /// It is being sent, this far (`0..=1`).
    Uploading(f32),
    /// It was sent just now.
    Done,
    /// It was not sent, for this reason.
    Failed(String),
}

/// The words of a [`FileCard`].
#[derive(Clone, Debug)]
pub struct FileCardLabels {
    /// Said of a file that waits ("Waiting").
    pub queued: String,
    /// Said of one being sent ("Uploading").
    pub uploading: String,
    /// Said of one just sent ("Uploaded").
    pub done: String,
    /// The retry button's name ("Try again").
    pub retry: String,
    /// The remove button's name ("Remove").
    pub remove: String,
}

/// A file as a row: its leaf or picture, its name kept at both ends, its size and how it
/// stands, a bar while it is sent, and buttons to retry or remove it.
pub struct FileCard<S> {
    key: Key,
    name: String,
    labels: FileCardLabels,
    detail: String,
    state: FileState,
    picture: Option<Picture>,
    on_open: Option<Action<S>>,
    on_retry: Option<Action<S>>,
    on_remove: Option<Action<S>>,
}

impl<S: 'static> FileCard<S> {
    /// The file `name`.
    pub fn new(
        key: impl Into<Key>,
        name: impl Into<String>,
        labels: FileCardLabels,
    ) -> FileCard<S> {
        FileCard {
            key: key.into(),
            name: name.into(),
            labels,
            detail: String::new(),
            state: FileState::Ready,
            picture: None,
            on_open: None,
            on_retry: None,
            on_remove: None,
        }
    }

    /// The line under the name: its size, in the app's words.
    pub fn detail(mut self, words: impl Into<String>) -> Self {
        self.detail = words.into();
        self
    }

    /// Where it stands.
    pub fn state(mut self, state: FileState) -> Self {
        self.state = state;
        self
    }

    /// Its own picture in the place of the leaf.
    pub fn picture(mut self, picture: Option<&Picture>) -> Self {
        self.picture = picture.cloned();
        self
    }

    /// Called when the file is pressed.
    pub fn on_open(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_open = Some(Rc::new(f));
        self
    }

    /// Called to send a failed file again.
    pub fn on_retry(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_retry = Some(Rc::new(f));
        self
    }

    /// Called to take the file away.
    pub fn on_remove(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_remove = Some(Rc::new(f));
        self
    }

    /// Builds the card.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let k = self.key.clone();
        let (words, ink) = match &self.state {
            FileState::Ready => (None, c.text_muted),
            FileState::Queued => (Some(self.labels.queued.clone()), c.text_muted),
            FileState::Uploading(p) => {
                let p = if p.is_finite() {
                    p.clamp(0.0, 1.0)
                } else {
                    0.0
                };
                (
                    Some(format!(
                        "{} {}",
                        self.labels.uploading,
                        cx.percent(f64::from(p), 0)
                    )),
                    c.text_muted,
                )
            }
            FileState::Done => (Some(self.labels.done.clone()), c.text_muted),
            FileState::Failed(why) => (Some(why.clone()), c.danger),
        };
        let line = [Some(self.detail.clone()), words]
            .into_iter()
            .flatten()
            .filter(|w| !w.is_empty())
            .collect::<Vec<_>>()
            .join(" · ");
        let mut meta = row().align(Align::Center).gap(4.0);
        if self.state == FileState::Done {
            meta = meta.child(drawn_check(t, format!("{k}:check"), 13.0, c.success));
        }
        meta = meta.child(
            text(line.clone())
                .key(format!("{k}:meta"))
                .min_w(0.0)
                .font_size(t.text.xs.size)
                .color(ink)
                .max_lines(2),
        );
        // Enough of the end for the extension and what tells versions apart.
        let tail = name_tail(&self.name, extension(&self.name).len() + 5);
        let mut about = col().grow(1.0).min_w(0.0).gap(2.0).child(
            MiddleTruncate::new(format!("{k}:name"), self.name.clone())
                .keep_end(tail)
                .build(cx),
        );
        if !line.is_empty() {
            about = about.child(meta);
        }
        if let FileState::Uploading(p) = self.state {
            about = about.child(
                row()
                    .pad_edges(weft::Edges {
                        top: 3.0,
                        ..Default::default()
                    })
                    .child(
                        ProgressBar::new(format!("{k}:bar"), self.name.clone())
                            .value(Some(f64::from(p)))
                            .value_text(cx.percent(f64::from(p), 0))
                            .build(cx)
                            .grow(1.0),
                    ),
            );
        }
        // The buttons lie over the end of the face, which fills the card: a press darkens all of
        // it, and the card is lit whole under the pointer, on a button too.
        const BUTTON: ButtonSize = ButtonSize::Compact;
        let failed = matches!(self.state, FileState::Failed(_));
        let retry = self.on_retry.as_ref().filter(|_| failed);
        let buttons = usize::from(retry.is_some()) + usize::from(self.on_remove.is_some());
        let room = match buttons {
            0 => 0.0,
            n => n as f32 * (BUTTON.resolved_height(t) + t.spacing.s1) + t.spacing.s2,
        };
        let lit = self.on_open.is_some().then(|| hover_surface(t, c.raised));
        let mut face = row()
            .key(format!("{k}:face"))
            .grow(1.0)
            .min_w(0.0)
            .align(Align::Center)
            .gap(t.spacing.s3)
            .pad_xy(t.spacing.s3, t.spacing.s2)
            .pad_end(t.spacing.s3 + room)
            .radius(Inset::at(t.radii.medium, 1.0).radius)
            .child(thumb(cx, &self.name, self.picture.as_ref(), 36.0))
            .child(about);
        if let Some(f) = self.on_open {
            face = pressable(
                t,
                face.role(Role::Button)
                    .label(self.name.clone())
                    .value_text(line)
                    .pressed_fill(held(t))
                    .animate(quick(t))
                    .on_press_with(move |s, a| f(s, a)),
                false,
            );
        }
        let mut root = card_frame(t, CardStyle::Panel, row())
            .key(self.key)
            .role(Role::Group)
            .label(self.name.clone())
            .w_full()
            .align(Align::Center)
            .animate(quick(t))
            .enter(reveal_slip(-4.0))
            .exit(collapse_exit(t))
            .child(face);
        if let Some(lit) = lit {
            root = root.hover_fill(lit);
        }
        let button = |id: &str, words: &str, glyph: Builtin, run: &Option<Action<S>>| {
            run.clone().map(|f| {
                IconButton::new(
                    format!("{k}:{id}"),
                    format!("{words}: {}", self.name),
                    glyph,
                )
                .size(BUTTON)
                .on_press(move |s, a| f(s, a))
                .build(cx)
            })
        };
        if buttons > 0 {
            let mut over = row()
                .absolute()
                .top(0.0)
                .bottom(0.0)
                .end(t.spacing.s3)
                .align(Align::Center)
                .gap(t.spacing.s1)
                .hover_group();
            if failed {
                over = over.children(button(
                    "retry",
                    &self.labels.retry,
                    Builtin::Refresh,
                    &self.on_retry,
                ));
            }
            root = root.child(over.children(button(
                "remove",
                &self.labels.remove,
                Builtin::Close,
                &self.on_remove,
            )));
        }
        // The card eases to its new height when its bar comes or goes.
        eased_height(root)
    }
}

// ---- Many files being sent ----

/// Where a file of an [`UploadQueue`] stands.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum UploadState {
    /// It waits its turn.
    #[default]
    Queued,
    /// It is being sent.
    Uploading,
    /// It is there.
    Done,
    /// It was not sent, for this reason.
    Failed(String),
}

/// One file of an [`UploadQueue`].
#[derive(Clone, Debug, PartialEq)]
pub struct QueuedFile {
    /// The app's id for it, unique in the queue.
    pub id: String,
    /// Its name.
    pub name: String,
    /// Its size in bytes.
    pub bytes: u64,
    /// The bytes sent so far.
    pub sent: u64,
    /// Where it stands.
    pub state: UploadState,
}

impl QueuedFile {
    /// A file that waits.
    pub fn new(id: impl Into<String>, name: impl Into<String>, bytes: u64) -> QueuedFile {
        QueuedFile {
            id: id.into(),
            name: name.into(),
            bytes,
            sent: 0,
            state: UploadState::Queued,
        }
    }

    /// The bytes of it that are there.
    fn there(&self) -> u64 {
        match self.state {
            UploadState::Done => self.bytes,
            _ => self.sent.min(self.bytes),
        }
    }

    fn share(&self) -> f32 {
        match self.state {
            UploadState::Done => 1.0,
            _ if self.bytes == 0 => 0.0,
            _ => (self.there() as f64 / self.bytes as f64) as f32,
        }
    }
}

/// The share of a whole queue that is there, by bytes (by files when none has a size). `1` for
/// an empty queue.
pub fn queue_progress(files: &[QueuedFile]) -> f32 {
    if files.is_empty() {
        return 1.0;
    }
    let total: u128 = files.iter().map(|f| u128::from(f.bytes)).sum();
    if total == 0 {
        let done = files
            .iter()
            .filter(|f| f.state == UploadState::Done)
            .count();
        return done as f32 / files.len() as f32;
    }
    let there: u128 = files.iter().map(|f| u128::from(f.there())).sum();
    (there as f64 / total as f64) as f32
}

/// The words of an [`UploadQueue`].
#[derive(Clone)]
pub struct UploadQueueLabels {
    /// The queue's name for tools, and of its bar ("Uploads").
    pub name: String,
    /// The line over the bar, for how many are done of how many ("2 of 5 uploaded").
    pub summary: Rc<dyn Fn(usize, usize) -> String>,
    /// The button that drops the finished ones ("Clear finished").
    pub clear: String,
    /// The words of each file.
    pub file: FileCardLabels,
    /// The units of sizes.
    pub units: FileUnits,
}

pub(super) type ById<S> = Handler<S, String>;

/// Files being sent: a bar for all of them, then each with its own state, to retry or remove.
/// The app sends them and keeps the list.
pub struct UploadQueue<S> {
    key: Key,
    files: Vec<QueuedFile>,
    labels: UploadQueueLabels,
    on_retry: Option<ById<S>>,
    on_remove: Option<ById<S>>,
    on_clear: Option<Action<S>>,
}

impl<S: 'static> UploadQueue<S> {
    /// The queue of `files`.
    pub fn new(
        key: impl Into<Key>,
        files: impl IntoIterator<Item = QueuedFile>,
        labels: UploadQueueLabels,
    ) -> UploadQueue<S> {
        UploadQueue {
            key: key.into(),
            files: files.into_iter().collect(),
            labels,
            on_retry: None,
            on_remove: None,
            on_clear: None,
        }
    }

    /// Called with the id of a failed file to send again.
    pub fn on_retry(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_retry = Some(Rc::new(f));
        self
    }

    /// Called with the id of a file to take out.
    pub fn on_remove(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_remove = Some(Rc::new(f));
        self
    }

    /// Called to take out every finished file.
    pub fn on_clear(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_clear = Some(Rc::new(f));
        self
    }

    /// Builds the queue; nothing when it is empty.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let k = self.key.clone();
        let mut root = col()
            .key(self.key)
            .role(Role::Group)
            .label(self.labels.name.clone())
            .w_full()
            .gap(t.spacing.s2);
        if self.files.is_empty() {
            return root;
        }
        let done = self
            .files
            .iter()
            .filter(|f| f.state == UploadState::Done)
            .count();
        let all = queue_progress(&self.files);
        let failed = self
            .files
            .iter()
            .any(|f| matches!(f.state, UploadState::Failed(_)));
        let mut head = row()
            .w_full()
            .min_h(ButtonSize::Compact.height())
            .align(Align::Center)
            .gap(t.spacing.s2)
            .child(
                text((self.labels.summary)(done, self.files.len()))
                    .key(format!("{k}:summary"))
                    .grow(1.0)
                    .font_size(t.text.sm.size)
                    .weight(t.text.weight.medium)
                    .color(c.text_strong),
            );
        if done > 0
            && let Some(f) = self.on_clear
        {
            head = head.child(
                Button::new(format!("{k}:clear"), self.labels.clear.clone())
                    .variant(ButtonVariant::Ghost)
                    .size(ButtonSize::Compact)
                    .on_press(move |s, a| f(s, a))
                    .build(cx),
            );
        }
        let tone = if done == self.files.len() {
            Tone::Success
        } else if failed {
            Tone::Warning
        } else {
            Tone::Accent
        };
        root = root.child(head).child(
            ProgressBar::new(format!("{k}:total"), self.labels.name.clone())
                .value(Some(f64::from(all)))
                .value_text(cx.percent(f64::from(all), 0))
                .tone(tone)
                .build(cx)
                .w_full(),
        );
        for file in self.files {
            let size = self.labels.units.words(cx, file.bytes);
            let state = match &file.state {
                UploadState::Queued => FileState::Queued,
                UploadState::Uploading => FileState::Uploading(file.share()),
                UploadState::Done => FileState::Done,
                UploadState::Failed(why) => FileState::Failed(why.clone()),
            };
            let mut card = FileCard::new(
                format!("{k}:file:{}", file.id),
                file.name,
                self.labels.file.clone(),
            )
            .detail(size)
            .state(state);
            if let Some(f) = self.on_retry.clone() {
                let id = file.id.clone();
                card = card.on_retry(move |s, a| f(s, a, id.clone()));
            }
            if let Some(f) = self.on_remove.clone() {
                let id = file.id;
                card = card.on_remove(move |s, a| f(s, a, id.clone()));
            }
            root = root.child(card.build(cx));
        }
        root
    }
}
