//! Pictures from PNG, JPEG, GIF, WebP and HEIC files: a handle that names the bytes, an element
//! that shows them, and the runtime's cache that decodes them away from the thread that draws.
//!
//! A [`Picture`] is made once (from the bytes of a file, or from its path) and kept in the
//! app's state; [`image`] makes the element for it. The first time a view shows a picture the
//! runtime decodes it on a worker thread, and the element draws nothing but its fill until the
//! pixels are there, when the layout and the screen are updated by themselves. A picture of
//! more than 100 million pixels is refused from its header, before it is decoded. The colours of
//! a picture that carries a profile (Display P3, Adobe RGB) are converted to sRGB, and each
//! picture is kept with half-size copies of itself so that one drawn small is drawn from a copy
//! near that size. A GIF or WebP that moves plays while a view shows it, except while the window
//! is hidden, and holds its first frame under reduced motion.
//!
//! A picture is decoded at the size it is drawn at, not whole: the pixels are reduced by a whole
//! factor as they come, to no fewer than the picture is drawn with (device px), and what a window
//! has of a photograph drawn as a thumbnail is a thumbnail's worth. A view that draws it larger
//! later (a bigger box, a window on a sharper screen, a zoom) has it decoded again at that size,
//! and the old pixels are drawn until the new ones are there. The levels no drawing uses are
//! dropped. A picture's own size (`PictureState::Ready`, the size an `image` has with no
//! size given) is the size of the picture, not of the pixels kept.
//!
//! The decoded pixels are kept while a view shows the picture. When none does they stay, the
//! longest unshown first to go, until all the pixels kept are over what the runtime allows
//! (`Runtime::set_picture_cache_limit`); a picture a view shows is never dropped. A picture that
//! cannot be decoded is drawn as an empty box, and `Cx::picture` says why.
//!
//! The element has the picture's proportions: with a width only, or a height only, it takes the
//! other from them; with neither it is as large as the picture has pixels (and no wider than
//! what holds it); with both, `ImageFit` says what the picture does in the box.

mod compress;
mod decode;
mod decoded;
pub(crate) mod encode;
mod heic;
mod icc;
mod jpeg;

use std::collections::{HashMap, VecDeque};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use weft_base::Rect;
use weft_gfx::ImageData;
use weft_platform::Waker;

use crate::el::{El, Role, el};

pub use compress::{CompressFormat, compress};
pub(crate) use decoded::Decoded;

/// The size a picture is wanted at, in device px: the box that is the most it is drawn in.
pub(crate) type Want = (f32, f32);

/// What the decoded pixels of the pictures a runtime keeps may come to, in bytes, until it is
/// told otherwise.
pub(crate) const DEFAULT_CACHE_LIMIT: usize = 256 << 20;

/// How many pictures are decoded at the same time.
const WORKERS: usize = 3;

/// Maximum capacity retained by a worker's reusable file/staging buffer between decodes (8 MiB).
const MAX_STAGING_KEEP: usize = 8 << 20;

/// How long an idle picture decode worker waits for another job before exiting.
const WORKER_IDLE_TIMEOUT: Duration = Duration::from_secs(2);

/// What a picture does in a box of another shape than its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ImageFit {
    /// All of it is shown, as large as the box allows, in the middle of it.
    #[default]
    Contain,
    /// The box is filled, and what does not fit in it is cut off at the edges.
    Cover,
    /// The picture is stretched to the box, whatever its proportions are.
    Fill,
}

/// What the runtime knows of a picture.
#[derive(Clone, Debug, PartialEq)]
pub enum PictureState {
    /// Not decoded yet, or not asked for yet (a view that has not shown it).
    Loading,
    /// Decoded, in px.
    Ready {
        /// Decoded image width in px.
        width: u32,
        /// Decoded image height in px.
        height: u32,
    },
    /// It could not be read or decoded; this says why.
    Failed(String),
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) enum PictureKey {
    Bytes(u64),
    File(PathBuf),
    Icon(PathBuf),
}

#[derive(Clone)]
enum Source {
    Bytes(Arc<[u8]>),
    File(PathBuf),
    /// The icon the system shows for the file at this path.
    Icon(PathBuf),
    /// Premultiplied RGBA8 framebuffer ready synchronously on frame 0 (no decode worker).
    Rgba(Arc<Decoded>),
}

/// A picture in one of the formats the decoder reads, named by its bytes or by the path of its file. Cheap to clone: copies
/// share what is decoded. Make it once and keep it in the state; a new one made at every run of
/// the view is a new picture to decode. Two pictures of the same path are the same picture.
#[derive(Clone)]
pub struct Picture {
    key: PictureKey,
    source: Source,
}

impl std::fmt::Debug for Picture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.key {
            PictureKey::Bytes(id) => write!(f, "Picture(bytes #{id})"),
            PictureKey::File(p) => write!(f, "Picture({})", p.display()),
            PictureKey::Icon(p) => write!(f, "Picture(icon of {})", p.display()),
        }
    }
}

impl PartialEq for Picture {
    fn eq(&self, o: &Picture) -> bool {
        self.key == o.key
    }
}

impl Picture {
    /// The picture in these bytes (the contents of a PNG, JPEG, GIF, WebP or HEIC file).
    pub fn from_bytes(bytes: impl Into<Arc<[u8]>>) -> Picture {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Picture {
            key: PictureKey::Bytes(NEXT.fetch_add(1, Ordering::Relaxed)),
            source: Source::Bytes(bytes.into()),
        }
    }

    /// Creates a synchronously-ready picture from premultiplied RGBA8 pixels (`width * height * 4`
    /// bytes). Ideal for pictures an app computes (a procedural plot) with zero
    /// background decode latency. Invalid dimensions or mismatched lengths produce an empty 1x1
    /// transparent pixel.
    pub fn from_rgba(width: u32, height: u32, premultiplied_rgba: Vec<u8>) -> Picture {
        static NEXT: AtomicU64 = AtomicU64::new(1 << 48);
        let expected = (width as usize)
            .checked_mul(height as usize)
            .and_then(|p| p.checked_mul(4));
        let decoded = if width > 0 && height > 0 && expected == Some(premultiplied_rgba.len()) {
            Decoded::still_raw(width, height, premultiplied_rgba)
        } else {
            Decoded::still_raw(1, 1, vec![0, 0, 0, 0])
        };
        Picture {
            key: PictureKey::Bytes(NEXT.fetch_add(1, Ordering::Relaxed)),
            source: Source::Rgba(Arc::new(decoded)),
        }
    }

    /// Synchronously decodes and bounds-checks raw image bytes (PNG, JPEG, GIF, WebP, or HEIC)
    /// against Weft's dimension, pixel-count, frame-count, and compressed-size limits, returning
    /// the upright `(width, height)` on success.
    pub fn validate_bytes(bytes: &[u8]) -> Result<(u32, u32), String> {
        decode::decode(bytes, 128).map(|d| (d.width, d.height))
    }

    /// The picture in the file at `path`, read when a view first shows it (on the worker that
    /// decodes it, not on the thread of the window). The file is read once: a picture of
    /// the same path, made again, is read again only after the view stopped showing this one.
    pub fn from_file(path: impl AsRef<Path>) -> Picture {
        let path = path.as_ref().to_path_buf();
        Picture {
            key: PictureKey::File(path.clone()),
            source: Source::File(path),
        }
    }

    /// The icon the system shows for the file or folder at `path` (what its file manager draws
    /// beside its name), drawn at the size it is shown at. It is decoded on a worker like any
    /// picture; where the system gives no icon (a Linux desktop, a page) the picture fails, and
    /// `Cx::picture` says so, for the app to show a symbol of its own instead.
    pub fn file_icon(path: impl AsRef<Path>) -> Picture {
        let path = path.as_ref().to_path_buf();
        Picture {
            key: PictureKey::Icon(path.clone()),
            source: Source::Icon(path),
        }
    }

    /// The name a file of this picture is given when it is dragged out: its own, or `picture.png`.
    pub(crate) fn file_name(&self) -> String {
        let stem = match &self.source {
            Source::File(p) => p
                .file_stem()
                .map_or_else(|| "picture".into(), |s| s.to_string_lossy().into_owned()),
            Source::Icon(p) => p
                .file_name()
                .map_or_else(|| "icon".into(), |s| s.to_string_lossy().into_owned()),
            Source::Bytes(_) | Source::Rgba(_) => "picture".into(),
        };
        format!("{stem}.png")
    }

    pub(crate) fn key(&self) -> &PictureKey {
        &self.key
    }

    pub(crate) fn has_bytes(&self, bytes: &[u8]) -> bool {
        matches!(&self.source, Source::Bytes(b) if b.as_ref() == bytes)
    }

    /// The picture as the bytes of a PNG: its own file when that is one, else the picture
    /// decoded at its full size and written. Reads and decodes on the calling thread, which
    /// is for what a person asked for (a copy).
    pub(crate) fn png(&self) -> Result<Vec<u8>, String> {
        let bytes: Arc<[u8]> = match &self.source {
            Source::Bytes(b) => Arc::clone(b),
            Source::Rgba(d) => {
                let first = &d.frames[0].levels[0];
                return encode::png(first.width, first.height, &first.rgba);
            }
            Source::File(p) => weft_platform::read_file(p)
                .map_err(|e| format!("cannot read {}: {e}", p.display()))?
                .into(),
            Source::Icon(p) => weft_platform::file_icon(p, 512)
                .ok_or_else(|| format!("the system has no icon for {}", p.display()))?
                .into(),
        };
        if bytes.starts_with(b"\x89PNG") {
            return Ok(bytes.to_vec());
        }
        let decoded = decode::decode_full(&bytes, u32::MAX)?;
        let first = &decoded.frames[0].levels[0];
        encode::png(first.width, first.height, &first.rgba)
    }
}

/// What an element that shows a picture is made from.
#[derive(Clone, PartialEq)]
pub(crate) struct ImageSpec {
    pub picture: Picture,
    pub fit: ImageFit,
}

/// An element that shows `picture`. Give it a width, a height, or both (and `fit` for what
/// happens when they are not the picture's proportions); with neither it is the picture's
/// size. `label` is what a screen reader says of it.
///
/// ```
/// use weft_core::{ImageFit, Picture, image};
///
/// let photo = Picture::from_file("holiday.jpg");
/// let _thumb = image::<()>(&photo)
///     .size(120.0, 120.0)
///     .fit(ImageFit::Cover)
///     .radius(8.0)
///     .label("The beach");
/// ```
#[track_caller]
pub fn image<S>(picture: &Picture) -> El<S> {
    let mut e: El<S> = el().role(Role::Image).shrink(0.0);
    e.raw.props.image = Some(Box::new(ImageSpec {
        picture: picture.clone(),
        fit: ImageFit::default(),
    }));
    e
}

impl<S> El<S> {
    /// For an `image` or a `video`: what the picture does in a box that is not its shape
    /// (`Contain` unless said).
    #[track_caller]
    pub fn fit(mut self, fit: ImageFit) -> Self {
        let p = self.p();
        if p.image.is_none() && p.video.is_none() {
            panic!("`fit` is for an `image` or a `video`");
        }
        if let Some(spec) = p.image.as_deref_mut() {
            spec.fit = fit;
        }
        if let Some(spec) = p.video.as_deref_mut() {
            spec.fit = fit;
        }
        self
    }
}

/// Where the picture of `fit` goes in `content`, and the part of that to show: the box it is
/// drawn in, which may be larger than `content` (`Cover`), and whether it needs a clip.
pub(crate) fn placed(fit: ImageFit, content: Rect, w: u32, h: u32) -> (Rect, bool) {
    if !content.x.is_finite()
        || !content.y.is_finite()
        || !content.w.is_finite()
        || !content.h.is_finite()
    {
        return (Rect::ZERO, false);
    }
    if w == 0 || h == 0 || content.w <= 0.0 || content.h <= 0.0 {
        return (content, false);
    }
    let (w, h) = (w as f32, h as f32);
    let scale = match fit {
        ImageFit::Fill => return (content, false),
        ImageFit::Contain => (content.w / w).min(content.h / h),
        ImageFit::Cover => (content.w / w).max(content.h / h),
    };
    let (dw, dh) = (w * scale, h * scale);
    let at = Rect::new(
        content.x + (content.w - dw) / 2.0,
        content.y + (content.h - dh) / 2.0,
        dw,
        dh,
    );
    if !at.x.is_finite() || !at.y.is_finite() || !at.w.is_finite() || !at.h.is_finite() {
        return (Rect::ZERO, false);
    }
    (at, fit == ImageFit::Cover)
}

// ---- The cache ----

/// What a node that shows a picture holds: the pixels, and the frame of them to draw.
#[derive(Clone)]
pub(crate) struct Shown {
    pub decoded: Arc<Decoded>,
    pub frame: usize,
}

impl Shown {
    /// The pixels to draw in a box `w` x `h` logical px at `scale`.
    pub fn level_for(&self, w: f32, h: f32, scale: f32) -> &Arc<ImageData> {
        self.decoded.level_for(self.frame, w * scale, h * scale)
    }
}

/// A decoded picture and how far it has played.
struct Playing {
    decoded: Arc<Decoded>,
    /// Seconds since it began.
    t: f64,
    frame: usize,
    /// It has played as often as it should, and holds its last frame.
    done: bool,
}

enum Slot {
    Loading,
    Ready(Playing),
    Failed(String),
}

struct Entry {
    slot: Slot,
    /// The `show` that last had a view show this picture.
    used: u64,
    source: Source,
    /// The longest side, in px, a decode that is under way was asked to keep at least; `None`
    /// when none is.
    inflight: Option<u32>,
    /// The longest side the decode that gave the pixels kept was asked for; 0 once some of them
    /// were let go. Another decode at no more than this would give the same.
    asked: u32,
    /// A decode at a larger size failed: the pixels there are stay.
    stuck: bool,
}

type Done = (PictureKey, u32, Result<Decoded, String>);

/// What the workers and the runtime share.
struct Shared {
    todo: Mutex<Todo>,
    wake_worker: Condvar,
    done: Mutex<Vec<Done>>,
    waker: Mutex<Option<Waker>>,
}

#[derive(Default)]
struct Todo {
    queue: VecDeque<(PictureKey, Source, u32)>,
    workers: usize,
    idle: usize,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The decoded pictures of a runtime, and the ones that are being decoded.
pub(crate) struct Pictures {
    slots: HashMap<PictureKey, Entry>,
    shared: Arc<Shared>,
    /// How many times `show` has run.
    tick: u64,
    limit: usize,
}

impl Default for Pictures {
    fn default() -> Pictures {
        Pictures {
            slots: HashMap::new(),
            shared: Arc::new(Shared {
                todo: Mutex::new(Todo::default()),
                wake_worker: Condvar::new(),
                done: Mutex::new(Vec::new()),
                waker: Mutex::new(None),
            }),
            tick: 0,
            limit: DEFAULT_CACHE_LIMIT,
        }
    }
}

impl Pictures {
    pub(crate) fn set_waker(&self, waker: Waker) {
        *lock(&self.shared.waker) = Some(Waker::clone(&waker));
        if self.pending() {
            waker();
        }
    }

    /// What is decoded may come to this many bytes while no view shows it.
    pub(crate) fn set_limit(&mut self, bytes: usize) {
        self.limit = bytes;
        self.evict();
    }

    /// How many pictures are decoded and kept.
    pub(crate) fn decoded(&self) -> usize {
        self.slots
            .values()
            .filter(|e| matches!(e.slot, Slot::Ready(_)))
            .count()
    }

    /// The bytes of the pixels that are kept.
    pub(crate) fn bytes(&self) -> usize {
        self.slots
            .values()
            .map(|e| match &e.slot {
                Slot::Ready(p) => p.decoded.bytes,
                _ => 0,
            })
            .sum()
    }

    /// What the workers finished is waiting to be taken.
    pub(crate) fn pending(&self) -> bool {
        !lock(&self.shared.done).is_empty()
    }

    /// Pictures are being decoded, or decoded again larger.
    pub(crate) fn loading(&self) -> bool {
        self.slots
            .values()
            .any(|e| matches!(e.slot, Slot::Loading) || e.inflight.is_some())
    }

    /// Makes `shown` the pictures that are in use, each with the longest side in device px it is
    /// first wanted at: the ones not in the cache are sent to be decoded. A picture that was shown
    /// and is not now stays until the cache is over its limit; one that was loading, or could not
    /// be decoded, is dropped.
    pub(crate) fn show<'a>(&mut self, shown: impl Iterator<Item = (&'a Picture, u32)>) {
        self.tick += 1;
        for (p, want) in shown {
            match self.slots.get_mut(&p.key) {
                Some(e) => e.used = self.tick,
                None => match &p.source {
                    Source::Rgba(decoded) => {
                        self.slots.insert(
                            p.key.clone(),
                            Entry {
                                slot: Slot::Ready(Playing {
                                    decoded: Arc::clone(decoded),
                                    t: 0.0,
                                    frame: 0,
                                    done: true,
                                }),
                                used: self.tick,
                                source: p.source.clone(),
                                inflight: None,
                                asked: 0,
                                stuck: false,
                            },
                        );
                    }
                    _ => {
                        self.slots.insert(
                            p.key.clone(),
                            Entry {
                                slot: Slot::Loading,
                                used: self.tick,
                                source: p.source.clone(),
                                inflight: Some(want),
                                asked: 0,
                                stuck: false,
                            },
                        );
                        self.submit(p.key.clone(), p.source.clone(), want);
                    }
                },
            }
        }
        let tick = self.tick;
        self.slots
            .retain(|_, e| e.used == tick || matches!(e.slot, Slot::Ready(_)));
        self.evict();
    }

    /// Tells the cache how large each picture is drawn now (`wants`: the box in device px that is
    /// the most of any view of it). A picture drawn larger than the pixels it has is decoded again
    /// at the size it is drawn at, and the pixels of levels larger than any drawing uses are let
    /// go. True when pixels were let go, which the nodes that show the picture are to be told.
    pub(crate) fn fit(&mut self, wants: &HashMap<PictureKey, Want>) -> bool {
        let mut changed = false;
        for (key, &(w, h)) in wants {
            let Some(e) = self.slots.get_mut(key) else {
                continue;
            };
            let Slot::Ready(p) = &mut e.slot else {
                continue;
            };
            if w.is_nan() || h.is_nan() || w <= 0.0 || h <= 0.0 {
                continue;
            }
            if !p.decoded.covers(w, h) && !p.decoded.is_whole() {
                // A decode keeps the picture's proportions, so a box of another shape (`Fill`) is
                // covered when the side it stretches most is.
                let (pw, ph) = (f64::from(p.decoded.width), f64::from(p.decoded.height));
                let longest = (f64::from(w) / pw).max(f64::from(h) / ph) * pw.max(ph)
                    - f64::from(decoded::SLACK);
                // Sizes in steps of two, so that a pinch asks for a decode at each of a few sizes
                // and not each of a hundred.
                let side = (longest.min(f64::from(decode::MAX_SIDE)).ceil() as u32)
                    .clamp(1, decode::MAX_SIDE)
                    .next_power_of_two()
                    .min(decode::MAX_SIDE);
                // The system's decoder rounds a side as it likes, and a file may have changed: a
                // decode that did not bring what was wanted is not asked for again.
                if !e.stuck && e.asked < side && e.inflight.is_none_or(|asked| asked < side) {
                    e.inflight = Some(side);
                    let (key, source) = (key.clone(), e.source.clone());
                    self.submit(key, source, side);
                }
            } else if let Some(smaller) = p.decoded.trimmed(w, h) {
                p.decoded = Arc::new(smaller);
                e.asked = 0;
                changed = true;
            }
        }
        changed
    }

    /// Drops the pictures that were shown longest ago, none a view shows, until what is kept is
    /// within the limit.
    fn evict(&mut self) {
        let mut total = self.bytes();
        while total > self.limit {
            let oldest = self
                .slots
                .iter()
                .filter(|(_, e)| e.used != self.tick && matches!(e.slot, Slot::Ready(_)))
                .min_by_key(|(_, e)| e.used)
                .map(|(k, _)| k.clone());
            let Some(key) = oldest else { return };
            if let Some(Entry {
                slot: Slot::Ready(p),
                ..
            }) = self.slots.remove(&key)
            {
                total -= p.decoded.bytes;
            }
        }
    }

    fn submit(&self, key: PictureKey, source: Source, want: u32) {
        let mut todo = lock(&self.shared.todo);
        todo.queue.push_back((key, source, want));
        if todo.idle > 0 {
            self.shared.wake_worker.notify_one();
            return;
        }
        if todo.workers < WORKERS {
            todo.workers += 1;
            let shared = Arc::clone(&self.shared);
            let spawned = std::thread::Builder::new()
                .name("weft-picture".into())
                .spawn(move || work(&shared));
            if spawned.is_err() {
                // No thread to decode on (a page has none): the picture is decoded here, which
                // ends with the queue empty and the worker counted out.
                drop(todo);
                work_inline(&self.shared);
            }
        }
    }

    /// Takes what the workers finished into the cache. True when a picture the views show
    /// changed.
    pub(crate) fn take(&mut self) -> bool {
        let done = std::mem::take(&mut *lock(&self.shared.done));
        let mut changed = false;
        for (key, want, result) in done {
            // A picture nothing shows any more is not kept.
            let Some(e) = self.slots.get_mut(&key) else {
                continue;
            };
            if e.inflight.is_some_and(|asked| asked <= want) {
                e.inflight = None;
            }
            if result.is_ok() {
                e.asked = want;
            }
            e.slot = match (result, std::mem::replace(&mut e.slot, Slot::Loading)) {
                // Larger pixels of a picture that is shown: it goes on where it was.
                (Ok(d), Slot::Ready(was)) => Slot::Ready(Playing {
                    decoded: Arc::new(d),
                    ..was
                }),
                (Ok(d), _) => Slot::Ready(Playing {
                    decoded: Arc::new(d),
                    t: 0.0,
                    frame: 0,
                    done: false,
                }),
                // The pixels it has stay, and are not asked for again.
                (Err(_), Slot::Ready(was)) => {
                    e.stuck = true;
                    Slot::Ready(was)
                }
                (Err(m), _) => Slot::Failed(m),
            };
            changed = true;
        }
        changed
    }

    fn shown_moving(&mut self) -> impl Iterator<Item = &mut Playing> {
        let tick = self.tick;
        self.slots.values_mut().filter_map(move |e| {
            let shown = e.used == tick;
            match &mut e.slot {
                Slot::Ready(p) if shown && p.decoded.animated() && !p.done => Some(p),
                _ => None,
            }
        })
    }

    /// Whether a picture a view shows is moving: some frame is yet to give way to another.
    pub(crate) fn playing(&self) -> bool {
        self.slots.values().any(|e| {
            matches!(&e.slot, Slot::Ready(p) if e.used == self.tick && p.decoded.animated() && !p.done)
        })
    }

    /// The seconds until the next frame of the moving pictures.
    pub(crate) fn next_frame_in(&self) -> Option<f32> {
        self.slots
            .values()
            .filter_map(|e| match &e.slot {
                Slot::Ready(p) if e.used == self.tick && p.decoded.animated() && !p.done => {
                    Some(p.decoded.until_next(p.t) as f32)
                }
                _ => None,
            })
            .min_by(f32::total_cmp)
    }

    /// Moves the pictures that are shown `seconds` on. True when one has a new frame.
    pub(crate) fn advance(&mut self, seconds: f64) -> bool {
        let mut changed = false;
        for p in self.shown_moving() {
            p.t += seconds;
            let (frame, _, done) = p.decoded.at(p.t);
            p.done = done;
            changed |= frame != p.frame;
            p.frame = frame;
        }
        changed
    }

    /// Takes every animation back to its first frame, as it is held under reduced motion. True
    /// when one was elsewhere.
    pub(crate) fn rewind(&mut self) -> bool {
        let mut changed = false;
        for e in self.slots.values_mut() {
            if let Slot::Ready(p) = &mut e.slot {
                changed |= p.frame != 0;
                p.t = 0.0;
                p.frame = 0;
                p.done = false;
            }
        }
        changed
    }

    /// What is known of each picture held.
    pub(crate) fn states(&self) -> Vec<(PictureKey, PictureState)> {
        self.slots
            .keys()
            .map(|k| (k.clone(), self.state(k)))
            .collect()
    }

    pub(crate) fn data(&self, key: &PictureKey) -> Option<Shown> {
        match &self.slots.get(key)?.slot {
            Slot::Ready(p) => Some(Shown {
                decoded: Arc::clone(&p.decoded),
                frame: p.frame,
            }),
            _ => None,
        }
    }

    /// Whether the cache has this picture, decoded, failed or on its way.
    pub(crate) fn holds(&self, key: &PictureKey) -> bool {
        self.slots.contains_key(key)
    }

    pub(crate) fn state(&self, key: &PictureKey) -> PictureState {
        match self.slots.get(key).map(|e| &e.slot) {
            Some(Slot::Ready(p)) => PictureState::Ready {
                width: p.decoded.width,
                height: p.decoded.height,
            },
            Some(Slot::Failed(e)) => PictureState::Failed(e.clone()),
            Some(Slot::Loading) | None => PictureState::Loading,
        }
    }
}

#[cfg(not(target_family = "wasm"))]
fn read_file_into(path: &Path, buf: &mut Vec<u8>) -> Result<(), String> {
    use std::io::Read;
    buf.clear();
    let mut file =
        std::fs::File::open(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    if let Ok(meta) = file.metadata() {
        let len = meta.len();
        if len > decode::MAX_COMPRESSED_BYTES as u64 {
            return Err(format!(
                "the picture file is too large: {len} bytes (limit is {})",
                decode::MAX_COMPRESSED_BYTES
            ));
        }
        buf.reserve(len as usize);
    }
    let mut limited = (&mut file).take(decode::MAX_COMPRESSED_BYTES as u64 + 1);
    limited
        .read_to_end(buf)
        .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    if buf.len() > decode::MAX_COMPRESSED_BYTES {
        buf.clear();
        return Err(format!(
            "the picture file is too large: limit is {} bytes",
            decode::MAX_COMPRESSED_BYTES
        ));
    }
    Ok(())
}

#[cfg(target_family = "wasm")]
fn read_file_into(path: &Path, buf: &mut Vec<u8>) -> Result<(), String> {
    let data = weft_platform::read_file(path)
        .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    buf.clear();
    buf.extend_from_slice(&data);
    Ok(())
}

fn run_job(source: &Source, want: u32, staging: &mut Vec<u8>) -> Result<Decoded, String> {
    // A decoder that panics on a file must not take its worker along, which would stay counted
    // and leave fewer for every other picture.
    let result = catch_unwind(AssertUnwindSafe(|| match source {
        Source::Bytes(b) => decode::decode(b, want),
        Source::File(p) => read_file_into(p, staging).and_then(|()| decode::decode(staging, want)),
        Source::Rgba(d) => Ok(Decoded::still_raw(
            d.width,
            d.height,
            d.frames[0].levels[0].rgba.to_vec(),
        )),
        Source::Icon(p) => weft_platform::file_icon(p, want.clamp(16, 1024))
            .ok_or_else(|| format!("the system has no icon for {}", p.display()))
            .and_then(|b| decode::decode(&b, want)),
    }))
    .unwrap_or_else(|_| Err("the picture could not be decoded".into()));
    staging.clear();
    if staging.capacity() > MAX_STAGING_KEEP {
        staging.shrink_to(MAX_STAGING_KEEP);
    }
    result
}

fn work_inline(shared: &Shared) {
    let mut staging = Vec::new();
    loop {
        let job = {
            let mut todo = lock(&shared.todo);
            match todo.queue.pop_front() {
                Some(job) => job,
                None => {
                    todo.workers -= 1;
                    return;
                }
            }
        };
        let (key, source, want) = job;
        let result = run_job(&source, want, &mut staging);
        lock(&shared.done).push((key, want, result));
        let waker = lock(&shared.waker).clone();
        if let Some(wake) = waker {
            wake();
        }
    }
}

fn work(shared: &Shared) {
    let mut staging = Vec::new();
    loop {
        let job = {
            let mut todo = lock(&shared.todo);
            loop {
                if let Some(job) = todo.queue.pop_front() {
                    break job;
                }
                todo.idle += 1;
                let (guard, timeout) = shared
                    .wake_worker
                    .wait_timeout(todo, WORKER_IDLE_TIMEOUT)
                    .unwrap_or_else(PoisonError::into_inner);
                todo = guard;
                todo.idle -= 1;
                if let Some(job) = todo.queue.pop_front() {
                    break job;
                }
                if timeout.timed_out() {
                    todo.workers -= 1;
                    return;
                }
            }
        };
        let (key, source, want) = job;
        let result = run_job(&source, want, &mut staging);
        lock(&shared.done).push((key, want, result));
        let waker = lock(&shared.waker).clone();
        if let Some(wake) = waker {
            wake();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ready_pictures(id: u64, full: (u32, u32), kept: (u32, u32)) -> (Pictures, PictureKey) {
        let mut pics = Pictures::default();
        let key = PictureKey::Bytes(id);
        let decoded = Decoded::still(
            full,
            kept,
            vec![255u8; (kept.0 as usize) * (kept.1 as usize) * 4],
        );
        pics.slots.insert(
            key.clone(),
            Entry {
                slot: Slot::Ready(Playing {
                    decoded: Arc::new(decoded),
                    t: 0.0,
                    frame: 0,
                    done: false,
                }),
                used: 0,
                source: Source::Bytes(Arc::from([])),
                inflight: None,
                asked: 0,
                stuck: false,
            },
        );
        (pics, key)
    }

    #[test]
    fn a_picture_whose_decode_gave_all_it_can_is_not_decoded_again() {
        // A hair over what is kept, by the rounding of the layout.
        let (mut pics, key) = ready_pictures(10, (3584, 3577), (512, 511));
        pics.fit(&HashMap::from([(key.clone(), (512.0, 511.000_03))]));
        assert!(!pics.loading());

        // A decoder that rounded the short side down: a decode at that size was had already.
        let (mut pics, key) = ready_pictures(11, (1001, 751), (256, 192));
        let d = Decoded::still((1001, 751), (512, 383), vec![255; 512 * 383 * 4]);
        lock(&pics.shared.done).push((key.clone(), 512, Ok(d)));
        assert!(pics.take());
        let wants = HashMap::from([(key.clone(), (512.0, 384.13))]);
        pics.fit(&wants);
        assert!(!pics.loading());
        // Once the pixels were let go, the same size is decoded again.
        assert!(pics.fit(&HashMap::from([(key.clone(), (100.0, 75.0))])));
        pics.fit(&wants);
        assert_eq!(pics.slots[&key].inflight, Some(512));
    }

    #[test]
    fn a_decoder_that_panics_gives_a_picture_that_cannot_be_read() {
        // Pixels with no frame in them, which nothing makes, stand for a fault in a decoder.
        let none = Decoded::build((1, 1), (1, 1), Vec::new(), decoded::Loops::Forever);
        let result = run_job(&Source::Rgba(Arc::new(none)), 1, &mut Vec::new());
        assert!(result.is_err());
    }

    #[test]
    fn a_picture_longer_than_a_screen_shows_is_copied_at_its_full_size() {
        let source = encode::png(5000, 10, &[200; 5000 * 10 * 4]).unwrap();
        let jpeg = compress(&source, 5000, CompressFormat::Jpeg { quality: 80 }).unwrap();
        let png = Picture::from_bytes(jpeg).png().unwrap();
        assert_eq!(Picture::validate_bytes(&png), Ok((5000, 10)));
    }

    #[test]
    fn pictures_fit_clamps_overflowing_and_infinite_wants_and_ignores_invalid() {
        // NaN and non-positive wants are ignored without panicking or requesting a decode.
        let (mut pics, key) = ready_pictures(1, (4096, 4096), (64, 64));
        for want in [
            (f32::NAN, 100.0),
            (100.0, f32::NAN),
            (f32::NAN, f32::NAN),
            (0.0, 0.0),
            (-10.0, 100.0),
            (f32::NEG_INFINITY, 100.0),
        ] {
            let mut wants = HashMap::new();
            wants.insert(key.clone(), want);
            assert!(!pics.fit(&wants));
            assert_eq!(pics.slots[&key].inflight, None);
        }

        // Values above 2^31 clamp to MAX_SIDE before next_power_of_two (no overflow/wrap).
        let (mut pics, key) = ready_pictures(2, (4096, 4096), (64, 64));
        let mut wants = HashMap::new();
        wants.insert(key.clone(), (2_147_483_649.0, 100.0));
        assert!(!pics.fit(&wants));
        assert_eq!(pics.slots[&key].inflight, Some(decode::MAX_SIDE));

        // +Infinity clamps cleanly to MAX_SIDE.
        let (mut pics, key) = ready_pictures(3, (4096, 4096), (64, 64));
        let mut wants = HashMap::new();
        wants.insert(key.clone(), (f32::INFINITY, 100.0));
        assert!(!pics.fit(&wants));
        assert_eq!(pics.slots[&key].inflight, Some(decode::MAX_SIDE));
    }

    #[test]
    fn placed_guards_non_finite_content_dimensions() {
        for fit in [ImageFit::Contain, ImageFit::Cover, ImageFit::Fill] {
            for rect in [
                Rect::new(0.0, 0.0, f32::NAN, 100.0),
                Rect::new(0.0, 0.0, 100.0, f32::NAN),
                Rect::new(f32::NAN, 0.0, 100.0, 100.0),
                Rect::new(0.0, f32::NEG_INFINITY, 100.0, 100.0),
                Rect::new(0.0, 0.0, f32::INFINITY, 100.0),
            ] {
                let (at, clip) = placed(fit, rect, 16, 8);
                assert_eq!(at, Rect::ZERO);
                assert!(!clip);
            }
        }
        let (at, clip) = placed(
            ImageFit::Contain,
            Rect::new(10.0, 20.0, 100.0, 100.0),
            16,
            8,
        );
        assert_eq!(at, Rect::new(10.0, 45.0, 100.0, 50.0));
        assert!(!clip);
    }

    #[test]
    fn from_rgba_is_immediately_ready_without_worker_decode() {
        let pixels = vec![120, 60, 240, 255, 10, 20, 30, 255];
        let pic = Picture::from_rgba(2, 1, pixels.clone());
        let mut store = Pictures::default();
        store.show([(&pic, 2)].into_iter());
        assert!(!store.loading(), "raw RGBA pictures decode synchronously");
        assert_eq!(store.decoded(), 1);
        let shown = store.data(pic.key()).expect("ready on frame 0");
        assert_eq!((shown.decoded.width, shown.decoded.height), (2, 1));
        assert_eq!(
            shown.decoded.frames[0].levels[0].rgba.as_slice(),
            pixels.as_slice()
        );
    }
}
