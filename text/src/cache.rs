//! Bounded layout cache keyed by (text, runs, options).

use std::collections::HashMap;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use weft_base::Direction;

use crate::{LayoutOptions, TextLayout, TextRun};

/// Layouts kept; the least recently used quarter goes when this is exceeded.
const CAPACITY: usize = 2048;
/// Width-independent shaped paragraphs kept for fast rewrapping across Taffy measure passes
/// and window resizes without inflating memory on long virtualized scrolls.
const SHAPE_CAPACITY: usize = 96;

struct Entry {
    text: Box<str>,
    runs: Vec<TextRun>,
    opts: LayoutOptions,
    layout: Arc<TextLayout>,
    used: u64,
}

#[derive(Default)]
pub(crate) struct LayoutCache {
    buckets: HashMap<u64, Vec<Entry>>,
    len: usize,
    tick: u64,
}

fn hash_key(text: &str, runs: &[TextRun], opts: &LayoutOptions) -> u64 {
    let mut h = DefaultHasher::new();
    text.hash(&mut h);
    runs.len().hash(&mut h);
    for r in runs {
        r.range.start.hash(&mut h);
        r.range.end.hash(&mut h);
        r.style.families.hash(&mut h);
        r.style.size.to_bits().hash(&mut h);
        r.style.weight.hash(&mut h);
        r.style.italic.hash(&mut h);
        r.style.letter_spacing.to_bits().hash(&mut h);
        r.style.line_height.map(f32::to_bits).hash(&mut h);
        r.style.features.hash(&mut h);
        r.style.no_break.hash(&mut h);
    }
    opts.max_width.map(f32::to_bits).hash(&mut h);
    opts.wrap.hash(&mut h);
    opts.align.hash(&mut h);
    opts.direction.hash(&mut h);
    opts.max_lines.hash(&mut h);
    opts.ellipsis.hash(&mut h);
    opts.end_reserve.to_bits().hash(&mut h);
    h.finish()
}

impl LayoutCache {
    pub(crate) fn get(
        &mut self,
        text: &str,
        runs: &[TextRun],
        opts: &LayoutOptions,
    ) -> Option<Arc<TextLayout>> {
        self.tick += 1;
        let tick = self.tick;
        let entry = self
            .buckets
            .get_mut(&hash_key(text, runs, opts))?
            .iter_mut()
            .find(|e| &*e.text == text && e.runs == runs && e.opts == *opts)?;
        entry.used = tick;
        Some(entry.layout.clone())
    }

    pub(crate) fn insert(
        &mut self,
        text: &str,
        runs: &[TextRun],
        opts: &LayoutOptions,
        layout: Arc<TextLayout>,
    ) {
        if self.len >= CAPACITY {
            self.evict();
        }
        self.tick += 1;
        self.buckets
            .entry(hash_key(text, runs, opts))
            .or_default()
            .push(Entry {
                text: text.into(),
                runs: runs.to_vec(),
                opts: opts.clone(),
                layout,
                used: self.tick,
            });
        self.len += 1;
    }

    fn evict(&mut self) {
        let mut ticks: Vec<u64> = self.buckets.values().flatten().map(|e| e.used).collect();
        ticks.sort_unstable();
        let cutoff = ticks[ticks.len() / 4];
        self.buckets.retain(|_, entries| {
            entries.retain(|e| e.used > cutoff);
            !entries.is_empty()
        });
        self.len = self.buckets.values().map(Vec::len).sum();
    }

    pub(crate) fn clear(&mut self) {
        self.buckets.clear();
        self.len = 0;
    }
}

fn hash_shape_key(text: &str, runs: &[TextRun], direction: Direction) -> u64 {
    let mut h = DefaultHasher::new();
    text.hash(&mut h);
    runs.len().hash(&mut h);
    for r in runs {
        r.range.start.hash(&mut h);
        r.range.end.hash(&mut h);
        r.style.families.hash(&mut h);
        r.style.size.to_bits().hash(&mut h);
        r.style.weight.hash(&mut h);
        r.style.italic.hash(&mut h);
        r.style.letter_spacing.to_bits().hash(&mut h);
        r.style.line_height.map(f32::to_bits).hash(&mut h);
        r.style.features.hash(&mut h);
        r.style.no_break.hash(&mut h);
    }
    direction.hash(&mut h);
    h.finish()
}

struct ShapeEntry<T> {
    text: Box<str>,
    runs: Vec<TextRun>,
    direction: Direction,
    value: T,
    used: u64,
}

/// Tier-1 bounded LRU cache of width-independent shaped paragraphs so rewrapping at a new
/// width (Taffy measure passes or window resizes) skips font resolution and shaping.
pub(crate) struct ShapeCache<T> {
    buckets: HashMap<u64, Vec<ShapeEntry<T>>>,
    len: usize,
    tick: u64,
    #[cfg(test)]
    hits: u64,
}

impl<T> Default for ShapeCache<T> {
    fn default() -> Self {
        ShapeCache {
            buckets: HashMap::new(),
            len: 0,
            tick: 0,
            #[cfg(test)]
            hits: 0,
        }
    }
}

impl<T> ShapeCache<T> {
    pub(crate) fn get_or_insert_with(
        &mut self,
        text: &str,
        runs: &[TextRun],
        direction: Direction,
        build: impl FnOnce() -> T,
    ) -> &T {
        let key = hash_shape_key(text, runs, direction);
        if let Some(bucket) = self.buckets.get(&key)
            && let Some(idx) = bucket
                .iter()
                .position(|e| &*e.text == text && e.direction == direction && e.runs == runs)
        {
            self.tick += 1;
            let tick = self.tick;
            #[cfg(test)]
            {
                self.hits += 1;
            }
            let entry = &mut self.buckets.get_mut(&key).expect("bucket exists")[idx];
            entry.used = tick;
            return &entry.value;
        }
        if self.len >= SHAPE_CAPACITY {
            self.evict();
        }
        let value = build();
        self.tick += 1;
        let tick = self.tick;
        let bucket = self.buckets.entry(key).or_default();
        bucket.push(ShapeEntry {
            text: text.into(),
            runs: runs.to_vec(),
            direction,
            value,
            used: tick,
        });
        self.len += 1;
        &bucket.last().expect("just pushed").value
    }

    fn evict(&mut self) {
        let mut ticks: Vec<u64> = self.buckets.values().flatten().map(|e| e.used).collect();
        ticks.sort_unstable();
        let cutoff = ticks[ticks.len() / 4];
        self.buckets.retain(|_, entries| {
            entries.retain(|e| e.used > cutoff);
            !entries.is_empty()
        });
        self.len = self.buckets.values().map(Vec::len).sum();
    }

    pub(crate) fn clear(&mut self) {
        self.buckets.clear();
        self.len = 0;
    }

    #[cfg(test)]
    pub(crate) fn hits(&self) -> u64 {
        self.hits
    }
}
