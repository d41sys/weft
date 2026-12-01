//! Bounded layout cache keyed by (text, runs, options).

use std::collections::HashMap;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use crate::{LayoutOptions, TextLayout, TextRun};

/// Layouts kept; the least recently used quarter goes when this is exceeded.
const CAPACITY: usize = 2048;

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
        r.style.tabular_nums.hash(&mut h);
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
