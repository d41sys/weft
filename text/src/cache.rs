//! Bounded layout cache keyed by (text, runs, options).

use std::collections::HashMap;
use std::hash::{BuildHasher, Hash, Hasher};
use std::sync::{Arc, LazyLock};

use foldhash::fast::{FoldHasher, RandomState};
use weft_base::Direction;

use crate::{LayoutOptions, TextLayout, TextRun, TextStyle};

/// Layouts kept; the least recently used quarter goes when this is exceeded.
const CAPACITY: usize = 2048;
/// Width-independent shaped paragraphs kept for fast rewrapping across Taffy measure passes
/// and window resizes. More than a page has, or a page that is laid out in turn would find none
/// of them; the memory of long ones is held by `SHAPE_BUDGET`.
const SHAPE_CAPACITY: usize = 4096;
/// How many bytes the layouts and the shaped paragraphs may take, about: a long text that grows
/// (a block of code that streams, a file being typed in) is another entry at every step, and
/// some hundred of them are a lot of memory long before they are too many entries.
const BUDGET: usize = 32 << 20;
const SHAPE_BUDGET: usize = 28 << 20;
/// What the shaped form of a byte of text takes, about: the system's, and the line cut from it.
const SHAPED_BYTE: usize = 112;

/// Canonical bit representation for `f32` cache keys: all `NaN` payloads collapse to one value
/// and `-0.0` collapses to `+0.0`, keeping hashing and key equality strictly consistent.
fn f32_key(v: f32) -> u32 {
    if v.is_nan() {
        f32::NAN.to_bits()
    } else if v == 0.0 {
        0.0f32.to_bits()
    } else {
        v.to_bits()
    }
}

fn opt_f32_key(v: Option<f32>) -> Option<u32> {
    v.map(f32_key)
}

/// A hasher of the keys, whole paragraphs that are hashed at every width they are laid out in:
/// one made for long input, with a seed of the process, as the text may be anyone's.
fn hasher() -> FoldHasher<'static> {
    static SEED: LazyLock<RandomState> = LazyLock::new(RandomState::default);
    SEED.build_hasher()
}

fn hash_runs(runs: &[TextRun], h: &mut impl Hasher) {
    runs.len().hash(h);
    for TextRun {
        range,
        style:
            TextStyle {
                families,
                size,
                weight,
                italic,
                letter_spacing,
                line_height,
                features,
                no_break,
            },
    } in runs
    {
        range.start.hash(h);
        range.end.hash(h);
        families.hash(h);
        f32_key(*size).hash(h);
        weight.hash(h);
        italic.hash(h);
        f32_key(*letter_spacing).hash(h);
        opt_f32_key(*line_height).hash(h);
        features.hash(h);
        no_break.hash(h);
    }
}

pub(crate) fn style_eq(a: &TextStyle, b: &TextStyle) -> bool {
    let TextStyle {
        families: a_families,
        size: a_size,
        weight: a_weight,
        italic: a_italic,
        letter_spacing: a_letter_spacing,
        line_height: a_line_height,
        features: a_features,
        no_break: a_no_break,
    } = a;
    let TextStyle {
        families: b_families,
        size: b_size,
        weight: b_weight,
        italic: b_italic,
        letter_spacing: b_letter_spacing,
        line_height: b_line_height,
        features: b_features,
        no_break: b_no_break,
    } = b;
    a_families == b_families
        && f32_key(*a_size) == f32_key(*b_size)
        && a_weight == b_weight
        && a_italic == b_italic
        && f32_key(*a_letter_spacing) == f32_key(*b_letter_spacing)
        && opt_f32_key(*a_line_height) == opt_f32_key(*b_line_height)
        && a_features == b_features
        && a_no_break == b_no_break
}

fn runs_eq(a: &[TextRun], b: &[TextRun]) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b.iter())
            .all(|(ra, rb)| ra.range == rb.range && style_eq(&ra.style, &rb.style))
}

fn opts_eq(a: &LayoutOptions, b: &LayoutOptions) -> bool {
    let LayoutOptions {
        max_width: a_max_width,
        wrap: a_wrap,
        align: a_align,
        direction: a_direction,
        max_lines: a_max_lines,
        ellipsis: a_ellipsis,
        end_reserve: a_end_reserve,
    } = a;
    let LayoutOptions {
        max_width: b_max_width,
        wrap: b_wrap,
        align: b_align,
        direction: b_direction,
        max_lines: b_max_lines,
        ellipsis: b_ellipsis,
        end_reserve: b_end_reserve,
    } = b;
    opt_f32_key(*a_max_width) == opt_f32_key(*b_max_width)
        && a_wrap == b_wrap
        && a_align == b_align
        && a_direction == b_direction
        && a_max_lines == b_max_lines
        && a_ellipsis == b_ellipsis
        && f32_key(*a_end_reserve) == f32_key(*b_end_reserve)
}

/// What the key of an entry takes, about, in bytes.
fn key_bytes(text: &str, runs: &[TextRun]) -> usize {
    text.len() + size_of_val(runs)
}

/// The `used` of the last entry to go so that `new` more bytes and one more entry fit, with a
/// quarter of the room free after it so that this is not done at every insertion. `None` when
/// there is room as it is.
fn cutoff(
    entries: impl Iterator<Item = (u64, usize)>,
    (len, capacity): (usize, usize),
    (bytes, budget): (usize, usize),
    new: usize,
) -> Option<u64> {
    if len < capacity && bytes + new <= budget {
        return None;
    }
    let mut by_age: Vec<(u64, usize)> = entries.collect();
    by_age.sort_unstable();
    let (mut len, mut bytes, mut last) = (len, bytes, None);
    for (used, size) in by_age {
        if len <= capacity * 3 / 4 && bytes + new <= budget * 3 / 4 {
            break;
        }
        (len, bytes, last) = (len - 1, bytes - size, Some(used));
    }
    last
}

struct Entry {
    bytes: usize,
    text: Box<str>,
    runs: Vec<TextRun>,
    opts: LayoutOptions,
    layout: Arc<TextLayout>,
    used: u64,
}

#[derive(Default)]
pub(crate) struct LayoutCache {
    buckets: HashMap<u64, Vec<Entry>, RandomState>,
    len: usize,
    bytes: usize,
    tick: u64,
}

/// The key of a layout with `opts` of the text whose `hash_shape_key` is `shape`.
pub(crate) fn hash_key(shape: u64, opts: &LayoutOptions) -> u64 {
    let LayoutOptions {
        max_width,
        wrap,
        align,
        direction: _,
        max_lines,
        ellipsis,
        end_reserve,
    } = opts;
    let mut h = hasher();
    shape.hash(&mut h);
    opt_f32_key(*max_width).hash(&mut h);
    wrap.hash(&mut h);
    align.hash(&mut h);
    max_lines.hash(&mut h);
    ellipsis.hash(&mut h);
    f32_key(*end_reserve).hash(&mut h);
    h.finish()
}

impl LayoutCache {
    /// The layout kept for the key, whose `hash_key` is `hash`.
    pub(crate) fn get(
        &mut self,
        hash: u64,
        text: &str,
        runs: &[TextRun],
        opts: &LayoutOptions,
    ) -> Option<Arc<TextLayout>> {
        self.tick += 1;
        let tick = self.tick;
        let entry = self
            .buckets
            .get_mut(&hash)?
            .iter_mut()
            .find(|e| &*e.text == text && runs_eq(&e.runs, runs) && opts_eq(&e.opts, opts))?;
        entry.used = tick;
        Some(entry.layout.clone())
    }

    pub(crate) fn insert(
        &mut self,
        hash: u64,
        text: &str,
        runs: &[TextRun],
        opts: &LayoutOptions,
        layout: Arc<TextLayout>,
    ) {
        if let Some(bucket) = self.buckets.get_mut(&hash)
            && let Some(entry) = bucket
                .iter_mut()
                .find(|e| &*e.text == text && runs_eq(&e.runs, runs) && opts_eq(&e.opts, opts))
        {
            self.tick += 1;
            entry.layout = layout;
            entry.used = self.tick;
            return;
        }
        let bytes = key_bytes(text, runs)
            + size_of_val(&*layout.glyphs)
            + size_of_val(&*layout.lines)
            + size_of::<TextLayout>();
        self.make_room(bytes);
        self.tick += 1;
        self.bytes += bytes;
        self.buckets.entry(hash).or_default().push(Entry {
            bytes,
            text: text.into(),
            runs: runs.to_vec(),
            opts: opts.clone(),
            layout,
            used: self.tick,
        });
        self.len += 1;
    }

    fn make_room(&mut self, new: usize) {
        let all = self.buckets.values().flatten().map(|e| (e.used, e.bytes));
        let Some(cutoff) = cutoff(all, (self.len, CAPACITY), (self.bytes, BUDGET), new) else {
            return;
        };
        (self.len, self.bytes) = (0, 0);
        self.buckets.retain(|_, entries| {
            entries.retain(|e| e.used > cutoff);
            self.len += entries.len();
            self.bytes += entries.iter().map(|e| e.bytes).sum::<usize>();
            !entries.is_empty()
        });
    }

    pub(crate) fn clear(&mut self) {
        self.buckets.clear();
        (self.len, self.bytes) = (0, 0);
    }
}

pub(crate) fn hash_shape_key(text: &str, runs: &[TextRun], direction: Direction) -> u64 {
    let mut h = hasher();
    text.hash(&mut h);
    hash_runs(runs, &mut h);
    direction.hash(&mut h);
    h.finish()
}

struct ShapeEntry<T> {
    bytes: usize,
    text: Box<str>,
    runs: Vec<TextRun>,
    direction: Direction,
    value: T,
    used: u64,
}

/// Tier-1 bounded LRU cache of width-independent shaped paragraphs so rewrapping at a new
/// width (Taffy measure passes or window resizes) skips font resolution and shaping.
pub(crate) struct ShapeCache<T> {
    buckets: HashMap<u64, Vec<ShapeEntry<T>>, RandomState>,
    len: usize,
    bytes: usize,
    tick: u64,
    #[cfg(test)]
    hits: u64,
}

impl<T> Default for ShapeCache<T> {
    fn default() -> Self {
        ShapeCache {
            buckets: HashMap::default(),
            len: 0,
            bytes: 0,
            tick: 0,
            #[cfg(test)]
            hits: 0,
        }
    }
}

impl<T> ShapeCache<T> {
    /// The value kept for the key, whose `hash_shape_key` is `key`.
    pub(crate) fn get(
        &mut self,
        key: u64,
        text: &str,
        runs: &[TextRun],
        direction: Direction,
    ) -> Option<&T> {
        let bucket = self.buckets.get_mut(&key)?;
        let entry = bucket
            .iter_mut()
            .find(|e| &*e.text == text && e.direction == direction && runs_eq(&e.runs, runs))?;
        self.tick += 1;
        entry.used = self.tick;
        #[cfg(test)]
        {
            self.hits += 1;
        }
        Some(&entry.value)
    }

    /// Keeps `value` for a key that has none, and gives it back.
    pub(crate) fn insert(
        &mut self,
        key: u64,
        text: &str,
        runs: &[TextRun],
        direction: Direction,
        value: T,
    ) -> &T {
        let bytes = key_bytes(text, runs) + text.len() * SHAPED_BYTE;
        self.make_room(bytes);
        self.bytes += bytes;
        self.tick += 1;
        self.len += 1;
        let bucket = self.buckets.entry(key).or_default();
        bucket.push(ShapeEntry {
            bytes,
            text: text.into(),
            runs: runs.to_vec(),
            direction,
            value,
            used: self.tick,
        });
        &bucket.last().expect("just pushed").value
    }

    fn make_room(&mut self, new: usize) {
        let all = self.buckets.values().flatten().map(|e| (e.used, e.bytes));
        let Some(cutoff) = cutoff(
            all,
            (self.len, SHAPE_CAPACITY),
            (self.bytes, SHAPE_BUDGET),
            new,
        ) else {
            return;
        };
        (self.len, self.bytes) = (0, 0);
        self.buckets.retain(|_, entries| {
            entries.retain(|e| e.used > cutoff);
            self.len += entries.len();
            self.bytes += entries.iter().map(|e| e.bytes).sum::<usize>();
            !entries.is_empty()
        });
    }

    pub(crate) fn clear(&mut self) {
        self.buckets.clear();
        (self.len, self.bytes) = (0, 0);
    }

    #[cfg(test)]
    pub(crate) fn hits(&self) -> u64 {
        self.hits
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use weft_base::Size;

    fn hash_key(text: &str, runs: &[TextRun], opts: &LayoutOptions) -> u64 {
        super::hash_key(hash_shape_key(text, runs, opts.direction), opts)
    }

    impl<T: Copy> ShapeCache<T> {
        fn get_or_insert_with(
            &mut self,
            text: &str,
            runs: &[TextRun],
            direction: Direction,
            build: impl FnOnce() -> T,
        ) -> T {
            let key = hash_shape_key(text, runs, direction);
            if let Some(value) = self.get(key, text, runs, direction) {
                return *value;
            }
            *self.insert(key, text, runs, direction, build())
        }
    }

    fn dummy_layout(w: f32) -> Arc<TextLayout> {
        Arc::new(TextLayout {
            size: Size::new(w, 16.0),
            lines: Vec::new(),
            glyphs: Vec::new(),
            text_len: 4,
            truncated: false,
            em: 0.0,
            fits: 0.0,
        })
    }

    #[test]
    fn layout_cache_deduplicates_nan_keys_and_preserves_healthy_entries() {
        let mut cache = LayoutCache::default();
        let healthy_runs = [TextRun {
            range: 0..4,
            style: TextStyle::default(),
        }];
        let healthy_opts = LayoutOptions {
            max_width: Some(120.0),
            ..LayoutOptions::default()
        };
        let healthy = dummy_layout(120.0);
        cache.insert(
            hash_key("good", &healthy_runs, &healthy_opts),
            "good",
            &healthy_runs,
            &healthy_opts,
            healthy.clone(),
        );

        let nan_runs = [TextRun {
            range: 0..4,
            style: TextStyle {
                size: f32::NAN,
                letter_spacing: f32::NAN,
                line_height: Some(f32::NAN),
                ..TextStyle::default()
            },
        }];
        let nan_opts = LayoutOptions {
            max_width: Some(f32::NAN),
            end_reserve: f32::NAN,
            ..LayoutOptions::default()
        };
        let nan_layout = dummy_layout(0.0);

        for _ in 0..CAPACITY {
            if cache
                .get(
                    hash_key("nan!", &nan_runs, &nan_opts),
                    "nan!",
                    &nan_runs,
                    &nan_opts,
                )
                .is_none()
            {
                cache.insert(
                    hash_key("nan!", &nan_runs, &nan_opts),
                    "nan!",
                    &nan_runs,
                    &nan_opts,
                    nan_layout.clone(),
                );
            }
        }

        // Only 1 entry for the NaN key + 1 healthy entry: zero duplication or eviction.
        assert_eq!(cache.len, 2);
        let nan_bucket = &cache.buckets[&hash_key("nan!", &nan_runs, &nan_opts)];
        assert_eq!(nan_bucket.len(), 1);
        assert!(
            cache
                .get(
                    hash_key("good", &healthy_runs, &healthy_opts),
                    "good",
                    &healthy_runs,
                    &healthy_opts
                )
                .is_some()
        );

        // Alternate NaN bit pattern (-NaN) also hits the same cached entry.
        let neg_nan_runs = [TextRun {
            range: 0..4,
            style: TextStyle {
                size: -f32::NAN,
                letter_spacing: -f32::NAN,
                line_height: Some(-f32::NAN),
                ..TextStyle::default()
            },
        }];
        let neg_nan_opts = LayoutOptions {
            max_width: Some(-f32::NAN),
            end_reserve: -f32::NAN,
            ..LayoutOptions::default()
        };
        assert!(
            cache
                .get(
                    hash_key("nan!", &neg_nan_runs, &neg_nan_opts),
                    "nan!",
                    &neg_nan_runs,
                    &neg_nan_opts
                )
                .is_some()
        );

        // Signed zeros (-0.0 vs +0.0) hash and compare identically.
        let neg_zero_opts = LayoutOptions {
            max_width: Some(-0.0),
            end_reserve: -0.0,
            ..LayoutOptions::default()
        };
        let pos_zero_opts = LayoutOptions {
            max_width: Some(0.0),
            end_reserve: 0.0,
            ..LayoutOptions::default()
        };
        cache.insert(
            hash_key("zero", &healthy_runs, &neg_zero_opts),
            "zero",
            &healthy_runs,
            &neg_zero_opts,
            dummy_layout(1.0),
        );
        assert!(
            cache
                .get(
                    hash_key("zero", &healthy_runs, &pos_zero_opts),
                    "zero",
                    &healthy_runs,
                    &pos_zero_opts
                )
                .is_some()
        );
    }

    #[test]
    fn a_long_text_that_grows_does_not_fill_the_caches_with_its_past() {
        let (mut layouts, mut shapes) = (LayoutCache::default(), ShapeCache::<usize>::default());
        let opts = LayoutOptions::default();
        layouts.insert(
            hash_key("ab", &[], &opts),
            "ab",
            &[],
            &opts,
            dummy_layout(1.0),
        );
        let step = "x".repeat(64 * 1024);
        let mut text = String::new();
        for i in 0..200 {
            text.push_str(&step);
            // What is still drawn is asked for again, and stays.
            assert!(
                layouts
                    .get(hash_key("ab", &[], &opts), "ab", &[], &opts)
                    .is_some(),
                "step {i}"
            );
            layouts.insert(
                hash_key(&text, &[], &opts),
                &text,
                &[],
                &opts,
                dummy_layout(1.0),
            );
            assert_eq!(
                shapes.get_or_insert_with(&text, &[], Direction::Ltr, || i),
                i
            );
        }
        assert!(layouts.bytes <= BUDGET, "{}", layouts.bytes);
        let kept = |e: &Entry| e.bytes;
        let sum: usize = layouts.buckets.values().flatten().map(kept).sum();
        assert_eq!(layouts.bytes, sum);
        // One that is over the budget alone is kept, by itself: it is what is drawn.
        assert!(
            layouts
                .get(hash_key(&text, &[], &opts), &text, &[], &opts)
                .is_some()
        );
        assert_eq!(shapes.len, 1);
    }

    #[test]
    fn a_page_of_paragraphs_reflowed_each_frame_is_shaped_once() {
        let runs = [TextRun {
            range: 0..40,
            style: TextStyle::default(),
        }];
        let paragraphs: Vec<String> = (0..360).map(|i| format!("{i:040}")).collect();
        let mut cache = ShapeCache::<usize>::default();
        let mut builds = 0usize;
        for _frame in 0..3 {
            for p in &paragraphs {
                cache.get_or_insert_with(p, &runs, Direction::Ltr, || {
                    builds += 1;
                    builds
                });
            }
        }
        assert_eq!(builds, paragraphs.len());
    }

    #[test]
    fn shape_cache_deduplicates_nan_keys_and_preserves_healthy_entries() {
        let mut cache = ShapeCache::<u32>::default();
        let healthy_runs = [TextRun {
            range: 0..4,
            style: TextStyle::default(),
        }];
        assert_eq!(
            cache.get_or_insert_with("good", &healthy_runs, Direction::Ltr, || 42),
            42
        );

        let nan_runs = [TextRun {
            range: 0..4,
            style: TextStyle {
                size: f32::NAN,
                letter_spacing: f32::NAN,
                line_height: Some(f32::NAN),
                ..TextStyle::default()
            },
        }];
        let mut builds = 0u32;
        for _ in 0..CAPACITY {
            let v = cache.get_or_insert_with("nan!", &nan_runs, Direction::Auto, || {
                builds += 1;
                99
            });
            assert_eq!(v, 99);
        }

        assert_eq!(builds, 1);
        assert_eq!(cache.len, 2);
        assert_eq!(cache.hits(), (CAPACITY - 1) as u64);

        // Healthy entry was never evicted.
        let mut rebuilt_healthy = false;
        assert_eq!(
            cache.get_or_insert_with("good", &healthy_runs, Direction::Ltr, || {
                rebuilt_healthy = true;
                0
            }),
            42
        );
        assert!(!rebuilt_healthy);

        // Alternate NaN bit pattern and signed zeros hit the same entries.
        let neg_nan_runs = [TextRun {
            range: 0..4,
            style: TextStyle {
                size: -f32::NAN,
                letter_spacing: -f32::NAN,
                line_height: Some(-f32::NAN),
                ..TextStyle::default()
            },
        }];
        assert_eq!(
            cache.get_or_insert_with("nan!", &neg_nan_runs, Direction::Auto, || 0),
            99
        );

        let neg_zero_runs = [TextRun {
            range: 0..4,
            style: TextStyle {
                letter_spacing: -0.0,
                line_height: Some(-0.0),
                ..TextStyle::default()
            },
        }];
        let pos_zero_runs = [TextRun {
            range: 0..4,
            style: TextStyle {
                letter_spacing: 0.0,
                line_height: Some(0.0),
                ..TextStyle::default()
            },
        }];
        assert_eq!(
            cache.get_or_insert_with("zero", &neg_zero_runs, Direction::Ltr, || 7),
            7
        );
        assert_eq!(
            cache.get_or_insert_with("zero", &pos_zero_runs, Direction::Ltr, || 0),
            7
        );
    }
}
