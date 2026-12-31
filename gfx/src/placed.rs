//! Texts as they were drawn: a text that is drawn again at the same place across, as every line
//! of a page that scrolls is, has the same glyphs of the atlas in the same places next to each
//! other. They are looked up and placed once, and only moved down or up after that.

use std::collections::HashMap;
use std::hash::BuildHasher;
use std::sync::Arc;

use foldhash::fast::RandomState;
use weft_text::TextLayout;

use crate::gpu::GlyphInst;
use crate::plan::IRect;

/// The most glyphs kept.
const ROOM: usize = 1 << 16;
/// A longer text is seldom all in view.
const LONGEST: usize = ROOM / 8;
/// The glyphs of a shorter text are looked up as soon as the text is.
const SHORTEST: usize = 16;
/// Places in `PlacedTexts::once`, a power of two.
const ONCE: usize = 1024;
/// A text not drawn for this many frames is let go of.
const IDLE_FRAMES: u64 = 120;

/// What the places of the glyphs across, and their pixels, follow from.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct Key {
    layout: usize,
    x: u32,
    from: u32,
    scale: u32,
}

impl Key {
    /// Of `layout` at `x` in a target that starts at `from`.
    pub fn new(layout: &Arc<TextLayout>, x: f32, from: f32, scale: f32) -> Key {
        Key {
            layout: Arc::as_ptr(layout) as usize,
            x: x.to_bits(),
            from: from.to_bits(),
            scale: scale.to_bits(),
        }
    }
}

/// Glyphs next to each other in the text that have a baseline, a style and a page in common.
#[derive(Clone, Copy)]
pub(crate) struct Stretch {
    /// The baseline, from the top of the text.
    pub y: f32,
    pub run: u16,
    pub color: bool,
    pub page: usize,
    /// Where its glyphs end in `Placed::glyphs`.
    pub end: usize,
    /// What they cover, with the baseline at 0.
    pub bounds: IRect,
}

#[derive(Default)]
pub(crate) struct Placed {
    /// With the baseline at 0, and no colour nor clip.
    pub glyphs: Vec<GlyphInst>,
    pub stretches: Vec<Stretch>,
}

impl Placed {
    /// Adds a glyph that covers `area`, both with the baseline at 0.
    pub fn push(&mut self, like: Stretch, glyph: GlyphInst) {
        self.glyphs.push(glyph);
        let end = self.glyphs.len();
        match self.stretches.last_mut() {
            Some(s)
                if (s.y, s.run, s.color, s.page) == (like.y, like.run, like.color, like.page) =>
            {
                s.end = end;
                s.bounds = s.bounds.union(&like.bounds);
            }
            _ => self.stretches.push(Stretch { end, ..like }),
        }
    }
}

struct Entry {
    placed: Arc<Placed>,
    /// Held so that no other layout comes to be where it is.
    _layout: Arc<TextLayout>,
    used: u64,
}

#[derive(Default)]
pub(crate) struct PlacedTexts {
    map: HashMap<Key, Entry, RandomState>,
    glyphs: usize,
    /// The hashes of keys that were drawn and are not kept: a text that changes from frame to
    /// frame is not worth keeping.
    once: Vec<u64>,
}

impl PlacedTexts {
    pub fn get(&mut self, key: &Key, frame: u64) -> Option<Arc<Placed>> {
        let e = self.map.get_mut(key)?;
        e.used = frame;
        Some(Arc::clone(&e.placed))
    }

    /// Whether a text of so many glyphs may be worth keeping.
    pub fn suits(glyphs: usize) -> bool {
        (SHORTEST..=LONGEST).contains(&glyphs)
    }

    /// Whether to keep the text of `key`, which is drawn now: it is not the first time, and there
    /// is room.
    pub fn takes(&mut self, key: &Key, glyphs: usize) -> bool {
        let hash = self.map.hasher().hash_one(key);
        self.once.resize(ONCE, 0);
        let last = &mut self.once[hash as usize & (ONCE - 1)];
        std::mem::replace(last, hash) == hash && self.glyphs + glyphs <= ROOM
    }

    pub fn insert(&mut self, key: Key, layout: &Arc<TextLayout>, placed: Placed, frame: u64) {
        self.glyphs += placed.glyphs.len();
        let entry = Entry {
            placed: Arc::new(placed),
            _layout: Arc::clone(layout),
            used: frame,
        };
        if let Some(old) = self.map.insert(key, entry) {
            self.glyphs -= old.placed.glyphs.len();
        }
    }

    /// Lets go of what is no longer drawn: at times, and sooner when there is much of it.
    pub fn trim(&mut self, frame: u64) {
        let idle = if self.glyphs > ROOM / 2 {
            1
        } else {
            IDLE_FRAMES
        };
        if idle == 1 || frame.is_multiple_of(IDLE_FRAMES) {
            self.map.retain(|_, e| frame.saturating_sub(e.used) <= idle);
            self.glyphs = self.map.values().map(|e| e.placed.glyphs.len()).sum();
        }
    }

    pub fn clear(&mut self) {
        *self = PlacedTexts::default();
    }
}
