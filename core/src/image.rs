//! Pictures from PNG and JPEG files: a handle that names the bytes, an element that shows them,
//! and the runtime's cache that decodes them away from the thread that draws.
//!
//! A [`Picture`] is made once (from the bytes of a file, or from its path) and kept in the
//! app's state; [`image`] makes the element for it. The first time a view shows a picture the
//! runtime decodes it on a worker thread, and the element draws nothing but its fill until the
//! pixels are there, when the layout and the screen are updated by themselves. The decoded
//! pixels are kept for as long as a view shows the picture and dropped a frame after it stops.
//! A picture that cannot be decoded is drawn as an empty box, and `Cx::picture` says why.
//!
//! The element has the picture's proportions: with a width only, or a height only, it takes the
//! other from them; with neither it is as large as the picture has pixels (and no wider than
//! what holds it); with both, `ImageFit` says what the picture does in the box.

use std::collections::{HashMap, VecDeque};
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use weft_base::Rect;
use weft_gfx::ImageData;
use weft_platform::Waker;

use crate::el::{El, Role, el};

/// The longest side a decoded picture keeps, in px: a larger one is reduced by a whole factor
/// as it is decoded, so that a photograph costs what a screen can show of it.
const MAX_SIDE: u32 = 4096;

/// How many pictures are decoded at the same time.
const WORKERS: usize = 3;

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
    Ready { width: u32, height: u32 },
    /// It could not be read or decoded; this says why.
    Failed(String),
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) enum PictureKey {
    Bytes(u64),
    File(PathBuf),
}

#[derive(Clone)]
enum Source {
    Bytes(Arc<[u8]>),
    File(PathBuf),
}

/// A PNG or JPEG picture, named by its bytes or by the path of its file. Cheap to clone: copies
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
        }
    }
}

impl PartialEq for Picture {
    fn eq(&self, o: &Picture) -> bool {
        self.key == o.key
    }
}

impl Picture {
    /// The picture in these bytes (the contents of a PNG or JPEG file).
    pub fn from_bytes(bytes: impl Into<Arc<[u8]>>) -> Picture {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Picture {
            key: PictureKey::Bytes(NEXT.fetch_add(1, Ordering::Relaxed)),
            source: Source::Bytes(bytes.into()),
        }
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

    pub(crate) fn key(&self) -> &PictureKey {
        &self.key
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
/// use weft::{ImageFit, Picture, image};
///
/// let photo = Picture::from_file("holiday.jpg");
/// let _thumb = image::<()>(&photo)
///     .size(120.0, 120.0)
///     .fit(ImageFit::Cover)
///     .radius(8.0)
///     .label("The beach");
/// ```
pub fn image<S>(picture: &Picture) -> El<S> {
    let mut e: El<S> = el().role(Role::Image).shrink(0.0);
    e.props.image = Some(Box::new(ImageSpec {
        picture: picture.clone(),
        fit: ImageFit::default(),
    }));
    e
}

impl<S> El<S> {
    /// For an `image`: what the picture does in a box that is not its shape (`Contain` unless
    /// said).
    #[track_caller]
    pub fn fit(mut self, fit: ImageFit) -> Self {
        match self.p().image.as_deref_mut() {
            Some(spec) => spec.fit = fit,
            None => panic!("`fit` is for an `image`"),
        }
        self
    }
}

/// Where the picture of `fit` goes in `content`, and the part of that to show: the box it is
/// drawn in, which may be larger than `content` (`Cover`), and whether it needs a clip.
pub(crate) fn placed(fit: ImageFit, content: Rect, w: u32, h: u32) -> (Rect, bool) {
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
    (at, fit == ImageFit::Cover)
}

// ---- The cache ----

enum Slot {
    Loading,
    Ready(Arc<ImageData>),
    Failed(String),
}

type Done = (PictureKey, Result<Arc<ImageData>, String>);

/// What the workers and the runtime share.
struct Shared {
    todo: Mutex<Todo>,
    done: Mutex<Vec<Done>>,
    waker: Mutex<Option<Waker>>,
}

#[derive(Default)]
struct Todo {
    queue: VecDeque<(PictureKey, Source)>,
    workers: usize,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The decoded pictures of a runtime, and the ones that are being decoded.
pub(crate) struct Pictures {
    slots: HashMap<PictureKey, Slot>,
    shared: Arc<Shared>,
}

impl Default for Pictures {
    fn default() -> Pictures {
        Pictures {
            slots: HashMap::new(),
            shared: Arc::new(Shared {
                todo: Mutex::new(Todo::default()),
                done: Mutex::new(Vec::new()),
                waker: Mutex::new(None),
            }),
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

    /// What the workers finished is waiting to be taken.
    pub(crate) fn pending(&self) -> bool {
        !lock(&self.shared.done).is_empty()
    }

    /// Pictures are being decoded.
    pub(crate) fn loading(&self) -> bool {
        self.slots.values().any(|s| matches!(s, Slot::Loading))
    }

    /// Makes `shown` the pictures that are kept: the ones not in the cache are sent to be
    /// decoded, the ones in it that nothing shows any more are dropped.
    pub(crate) fn show<'a>(&mut self, shown: impl Iterator<Item = &'a Picture>) {
        let mut keep = Vec::new();
        for p in shown {
            keep.push(p.key.clone());
            if !self.slots.contains_key(&p.key) {
                self.slots.insert(p.key.clone(), Slot::Loading);
                self.submit(p.key.clone(), p.source.clone());
            }
        }
        self.slots.retain(|k, _| keep.contains(k));
    }

    fn submit(&self, key: PictureKey, source: Source) {
        let mut todo = lock(&self.shared.todo);
        todo.queue.push_back((key, source));
        if todo.workers < WORKERS {
            todo.workers += 1;
            let shared = Arc::clone(&self.shared);
            let spawned = std::thread::Builder::new()
                .name("weft-picture".into())
                .spawn(move || work(&shared));
            if spawned.is_err() {
                todo.workers -= 1;
                // No thread to decode on: the picture fails, and says so.
                if let Some((key, _)) = todo.queue.pop_back() {
                    lock(&self.shared.done).push((key, Err("no thread to decode on".into())));
                }
            }
        }
    }

    /// Takes what the workers finished into the cache. True when a picture the views show
    /// changed.
    pub(crate) fn take(&mut self) -> bool {
        let done = std::mem::take(&mut *lock(&self.shared.done));
        let mut changed = false;
        for (key, result) in done {
            // A picture nothing shows any more is not kept.
            if let Some(slot) = self.slots.get_mut(&key) {
                *slot = match result {
                    Ok(data) => Slot::Ready(data),
                    Err(e) => Slot::Failed(e),
                };
                changed = true;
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

    pub(crate) fn data(&self, key: &PictureKey) -> Option<&Arc<ImageData>> {
        match self.slots.get(key)? {
            Slot::Ready(d) => Some(d),
            _ => None,
        }
    }

    pub(crate) fn state(&self, key: &PictureKey) -> PictureState {
        match self.slots.get(key) {
            Some(Slot::Ready(d)) => PictureState::Ready {
                width: d.width,
                height: d.height,
            },
            Some(Slot::Failed(e)) => PictureState::Failed(e.clone()),
            Some(Slot::Loading) | None => PictureState::Loading,
        }
    }
}

fn work(shared: &Shared) {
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
        let (key, source) = job;
        let result = match &source {
            Source::Bytes(b) => decode(b),
            Source::File(p) => std::fs::read(p)
                .map_err(|e| format!("cannot read {}: {e}", p.display()))
                .and_then(|b| decode(&b)),
        };
        lock(&shared.done).push((key, result));
        let waker = lock(&shared.waker).clone();
        if let Some(wake) = waker {
            wake();
        }
    }
}

// ---- Decoding ----

/// The pixels of a PNG or JPEG file, premultiplied, upright, and no longer than `MAX_SIDE`.
pub(crate) fn decode(bytes: &[u8]) -> Result<Arc<ImageData>, String> {
    let (w, h, rgba) = if bytes.starts_with(b"\x89PNG") {
        decode_png(bytes)?
    } else if bytes.starts_with(&[0xFF, 0xD8]) {
        decode_jpeg(bytes)?
    } else {
        return Err("not a PNG or JPEG picture".into());
    };
    let (w, h, mut rgba) = reduce(w, h, rgba);
    premultiply(&mut rgba);
    Ok(ImageData::new(w, h, rgba))
}

fn decode_png(bytes: &[u8]) -> Result<(u32, u32, Vec<u8>), String> {
    let mut decoder = png::Decoder::new(Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().map_err(|e| e.to_string())?;
    let size = reader
        .output_buffer_size()
        .ok_or("the picture is too large")?;
    let mut data = vec![0; size];
    let info = reader.next_frame(&mut data).map_err(|e| e.to_string())?;
    data.truncate(info.buffer_size());
    let n = (info.width as usize) * (info.height as usize);
    let rgba = match info.color_type {
        png::ColorType::Rgba => data,
        png::ColorType::Rgb => {
            let mut out = Vec::with_capacity(n * 4);
            for p in data.chunks_exact(3) {
                out.extend_from_slice(&[p[0], p[1], p[2], 255]);
            }
            out
        }
        png::ColorType::Grayscale => {
            let mut out = Vec::with_capacity(n * 4);
            for &g in &data {
                out.extend_from_slice(&[g, g, g, 255]);
            }
            out
        }
        png::ColorType::GrayscaleAlpha => {
            let mut out = Vec::with_capacity(n * 4);
            for p in data.chunks_exact(2) {
                out.extend_from_slice(&[p[0], p[0], p[0], p[1]]);
            }
            out
        }
        png::ColorType::Indexed => return Err("a palette picture was not expanded".into()),
    };
    Ok((info.width, info.height, rgba))
}

fn decode_jpeg(bytes: &[u8]) -> Result<(u32, u32, Vec<u8>), String> {
    use zune_jpeg::JpegDecoder;
    use zune_jpeg::zune_core::colorspace::ColorSpace;
    use zune_jpeg::zune_core::options::DecoderOptions;

    let options = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::RGBA);
    let mut decoder = JpegDecoder::new_with_options(Cursor::new(bytes), options);
    decoder.decode_headers().map_err(|e| e.to_string())?;
    let info = decoder.info().ok_or("the picture has no size")?;
    let (w, h) = (u32::from(info.width), u32::from(info.height));
    let rgba = decoder.decode().map_err(|e| e.to_string())?;
    if rgba.len() != (w as usize) * (h as usize) * 4 {
        return Err("the picture decoded to an unexpected size".into());
    }
    let turn = decoder.exif().map_or(1, |e| exif_orientation(e));
    Ok(orient(w, h, rgba, turn))
}

/// The orientation (1 to 8) a camera wrote in the EXIF data, which starts at the TIFF header;
/// 1, as it is, when there is none.
fn exif_orientation(exif: &[u8]) -> u16 {
    // Some writers keep the "Exif\0\0" that precedes the header.
    let exif = exif.strip_prefix(b"Exif\0\0").unwrap_or(exif);
    let big = match exif.get(..2) {
        Some(b"MM") => true,
        Some(b"II") => false,
        _ => return 1,
    };
    let u16_at = |at: usize| {
        let b = exif.get(at..at + 2)?;
        Some(if big {
            u16::from_be_bytes([b[0], b[1]])
        } else {
            u16::from_le_bytes([b[0], b[1]])
        })
    };
    let u32_at = |at: usize| {
        let b = exif.get(at..at + 4)?;
        Some(if big {
            u32::from_be_bytes([b[0], b[1], b[2], b[3]])
        } else {
            u32::from_le_bytes([b[0], b[1], b[2], b[3]])
        })
    };
    let find = || {
        let dir = u32_at(4)? as usize;
        let count = u16_at(dir)? as usize;
        (0..count).find_map(|k| {
            let entry = dir + 2 + k * 12;
            (u16_at(entry)? == 0x0112).then(|| u16_at(entry + 8))?
        })
    };
    find().filter(|o| (1..=8).contains(o)).unwrap_or(1)
}

/// The pixels turned upright, from how the camera held the picture: the EXIF orientations.
fn orient(w: u32, h: u32, rgba: Vec<u8>, turn: u16) -> (u32, u32, Vec<u8>) {
    if turn == 1 {
        return (w, h, rgba);
    }
    let (w, h) = (w as usize, h as usize);
    let swap = turn >= 5;
    let (nw, nh) = if swap { (h, w) } else { (w, h) };
    let mut out = vec![0u8; rgba.len()];
    for y in 0..h {
        for x in 0..w {
            // Where the pixel of the source goes.
            let (nx, ny) = match turn {
                2 => (w - 1 - x, y),
                3 => (w - 1 - x, h - 1 - y),
                4 => (x, h - 1 - y),
                5 => (y, x),
                6 => (h - 1 - y, x),
                7 => (h - 1 - y, w - 1 - x),
                8 => (y, w - 1 - x),
                _ => (x, y),
            };
            let from = (y * w + x) * 4;
            let to = (ny * nw + nx) * 4;
            out[to..to + 4].copy_from_slice(&rgba[from..from + 4]);
        }
    }
    (nw as u32, nh as u32, out)
}

/// The picture reduced by a whole factor, by the mean of the pixels it covers, until its longest
/// side is no more than `MAX_SIDE`.
fn reduce(w: u32, h: u32, rgba: Vec<u8>) -> (u32, u32, Vec<u8>) {
    let factor = w.max(h).div_ceil(MAX_SIDE);
    if factor <= 1 {
        return (w, h, rgba);
    }
    let (nw, nh) = (w.div_ceil(factor), h.div_ceil(factor));
    let mut out = vec![0u8; (nw * nh * 4) as usize];
    for y in 0..nh {
        for x in 0..nw {
            let mut sum = [0u32; 4];
            let mut count = 0;
            for sy in (y * factor)..((y + 1) * factor).min(h) {
                for sx in (x * factor)..((x + 1) * factor).min(w) {
                    let at = ((sy * w + sx) * 4) as usize;
                    for c in 0..4 {
                        sum[c] += u32::from(rgba[at + c]);
                    }
                    count += 1;
                }
            }
            let to = ((y * nw + x) * 4) as usize;
            for c in 0..4 {
                out[to + c] = (sum[c] / count) as u8;
            }
        }
    }
    (nw, nh, out)
}

fn premultiply(rgba: &mut [u8]) {
    for p in rgba.chunks_exact_mut(4) {
        let a = u32::from(p[3]);
        if a != 255 {
            for c in &mut p[..3] {
                *c = ((u32::from(*c) * a + 127) / 255) as u8;
            }
        }
    }
}
