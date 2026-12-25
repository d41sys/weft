//! Words that arrive step in.
//!
//! A reply that streams adds words to its last block. With `Markdown::reveal(true)` each word
//! that has come since the last frame is drawn faint and grows to the full colour over a few
//! steps of `Cx::phase`, so the window wakes at the step and at no other time, and not once
//! the last word has settled. Nothing here parses: a settled block is neither read nor built
//! again, and only a block that has words still stepping in is built again, from the data it
//! already has, with the faint words marked in the flags of its runs ([`FADE`]).
//!
//! Words are counted in reading order across the block's runs (one run may hold several words
//! and a word may be cut by a change of look: `**bo**ld`), so no place in the source text is
//! needed, and a mark that closes or a table that gains a column does not move what was
//! already shown.

use std::collections::HashMap;

use crate::block::{Block, FADE, FADE_SHIFT, IMAGE, Item, Run};

/// How often the words step, in seconds of the runtime's clock.
pub const STEP: f32 = 0.05;
/// How many steps a word is faint for: 1/4, 2/4 and 3/4 of its colour, then all of it.
pub const RAMP: u64 = 3;

/// What `view` needs of the words that arrived when.
#[derive(Default)]
pub struct Reveal {
    /// The first view of a message takes what it holds as already there.
    based: bool,
    /// The highest block name a view has seen: a block with a higher one is new.
    seen: u64,
    /// The blocks that are open, or have words that have not settled.
    blocks: HashMap<u64, Words>,
}

/// The words of one block and when they came.
#[derive(Default)]
struct Words {
    /// How many words the block had when it was last looked at.
    known: usize,
    /// From this word on, to the next entry, the words came at this step.
    arrivals: Vec<(usize, u64)>,
}

/// How faint each word of a block is: what `apply` takes.
pub struct Fades {
    arrivals: Vec<(usize, u64)>,
    now: u64,
}

impl Fades {
    /// The level of the word at `index`: 0 for the whole colour, else 1 to `RAMP`.
    fn level(&self, index: usize) -> u16 {
        let at = self.arrivals.partition_point(|&(from, _)| from <= index);
        let Some(&(_, step)) = at.checked_sub(1).and_then(|k| self.arrivals.get(k)) else {
            return 0;
        };
        let k = self.now.saturating_sub(step);
        if k >= RAMP { 0 } else { k as u16 + 1 }
    }

    /// A signature of what is faint, for the version of the block's elements.
    pub fn signature(&self) -> u64 {
        let mut h = 0xcbf2_9ce4_8422_2325u64;
        for &(from, step) in &self.arrivals {
            for v in [from as u64, self.now.saturating_sub(step).min(RAMP)] {
                h = (h ^ v).wrapping_mul(0x0100_0000_01b3);
            }
        }
        h | 1
    }
}

impl Reveal {
    /// Forgets every block: the text it was about was replaced, and what is shown next is
    /// taken as already there.
    pub fn clear(&mut self) {
        *self = Reveal::default();
    }

    /// Looks at the blocks of a message, in order, and says for each one that has words stepping
    /// in how faint each word is. `blocks` gives each block's name, its data and whether it is
    /// the open one; `step` is asked for the clock's step, and only when there is something to
    /// stamp or to move (it is `Cx::phase`, which is what wakes the window at the next step).
    /// With `at_once` (reduced motion) every word is whole and the clock is not asked.
    pub fn view<'a>(
        &mut self,
        blocks: impl Iterator<Item = (u64, &'a Block, bool)>,
        at_once: bool,
        step: impl FnOnce() -> u64,
    ) -> HashMap<u64, Fades> {
        let first = !self.based || at_once;
        self.based = true;
        // The words of every block that may have changed: the open one, a finished one that
        // is still stepping, and one that no view has seen.
        let mut counted: Vec<(u64, usize, bool)> = Vec::new();
        let mut top = self.seen;
        for (id, block, open) in blocks {
            top = top.max(id);
            if open || self.blocks.contains_key(&id) || id > self.seen {
                counted.push((id, words(block), open));
            }
        }
        let grew = counted
            .iter()
            .any(|&(id, n, _)| n > self.blocks.get(&id).map_or(0, |w| w.known));
        let stepping = self.blocks.values().any(|w| !w.arrivals.is_empty());
        let now = if !at_once && ((!first && grew) || stepping) {
            step()
        } else {
            0
        };
        for (id, n, _) in &counted {
            let w = self.blocks.entry(*id).or_default();
            // Truncated: a block that lost words (a table row that is not shown any more).
            w.arrivals.retain(|&(from, _)| from < *n);
            if *n > w.known && !first {
                w.arrivals.push((w.known, now));
            }
            w.known = *n;
        }
        self.seen = top;
        // Settled words need nothing: drop the arrivals that are over, and a finished block
        // that has none left.
        let open_ids: Vec<u64> = counted.iter().filter(|c| c.2).map(|c| c.0).collect();
        let mut out = HashMap::new();
        self.blocks.retain(|id, w| {
            let over = w
                .arrivals
                .iter()
                .take_while(|&&(_, s)| now.saturating_sub(s) >= RAMP)
                .count();
            w.arrivals.drain(..over);
            if at_once {
                w.arrivals.clear();
            }
            if !w.arrivals.is_empty() {
                out.insert(
                    *id,
                    Fades {
                        arrivals: w.arrivals.clone(),
                        now,
                    },
                );
            }
            open_ids.contains(id) || !w.arrivals.is_empty()
        });
        out
    }
}

/// The runs of a block, in reading order.
fn each<'a>(b: &'a Block, f: &mut impl FnMut(&'a [Run])) {
    match b {
        Block::Para(r) | Block::Heading(_, r) => f(r),
        Block::Quote(blocks) | Block::Callout(_, blocks) | Block::Footnote(_, blocks) => {
            blocks.iter().for_each(|b| each(b, f));
        }
        Block::List { items, .. } => {
            for i in items {
                i.blocks.iter().for_each(|b| each(b, f));
            }
        }
        Block::Table(t) => {
            for c in t.head.iter().chain(t.rows.iter().flatten()) {
                f(c);
            }
        }
        Block::Image(i) => f(&i.fallback),
        Block::Code(_) | Block::Rule | Block::Html(_) | Block::Math(_) | Block::Diagram(_) => {}
    }
}

fn each_mut(b: &mut Block, f: &mut impl FnMut(&mut Vec<Run>)) {
    match b {
        Block::Para(r) | Block::Heading(_, r) => f(r),
        Block::Quote(blocks) | Block::Callout(_, blocks) | Block::Footnote(_, blocks) => {
            blocks.iter_mut().for_each(|b| each_mut(b, f));
        }
        Block::List { items, .. } => {
            for Item { blocks, .. } in items {
                blocks.iter_mut().for_each(|b| each_mut(b, f));
            }
        }
        Block::Table(t) => {
            for c in t.head.iter_mut().chain(t.rows.iter_mut().flatten()) {
                f(c);
            }
        }
        Block::Image(i) => f(&mut i.fallback),
        Block::Code(_) | Block::Rule | Block::Html(_) | Block::Math(_) | Block::Diagram(_) => {}
    }
}

/// How many words a block has: runs of letters between spaces, and a picture's stand-in as one.
pub fn words(b: &Block) -> usize {
    let mut n = 0;
    each(b, &mut |runs| {
        let mut inside = false;
        for r in runs {
            if r.flags & IMAGE != 0 {
                n += 1;
                inside = false;
                continue;
            }
            for c in r.text.chars() {
                let space = c.is_whitespace();
                if !space && !inside {
                    n += 1;
                }
                inside = !space;
            }
        }
    });
    n
}

/// The block with its faint words marked: each run is cut where the level changes and the
/// level is put in the run's flags (`FADE`).
pub fn apply(b: &Block, fades: &Fades) -> Block {
    let mut b = b.clone();
    let mut index = 0;
    each_mut(&mut b, &mut |runs| {
        let mut inside = false;
        let mut out: Vec<Run> = Vec::with_capacity(runs.len() + 2);
        let mut level = fades.level(index.max(1) - 1);
        for r in runs.drain(..) {
            if r.flags & IMAGE != 0 {
                let l = fades.level(index);
                index += 1;
                inside = false;
                level = l;
                out.push(Run {
                    flags: (r.flags & !FADE) | (l << FADE_SHIFT),
                    ..r
                });
                continue;
            }
            let mut start = 0;
            for (at, c) in r.text.char_indices() {
                let space = c.is_whitespace();
                if !space && !inside {
                    let l = fades.level(index);
                    index += 1;
                    if l != level {
                        if at > start {
                            out.push(piece(&r, start..at, level));
                            start = at;
                        }
                        level = l;
                    }
                }
                inside = !space;
            }
            if start == 0 {
                out.push(Run {
                    flags: (r.flags & !FADE) | (level << FADE_SHIFT),
                    ..r
                });
            } else {
                out.push(piece(&r, start..r.text.len(), level));
            }
        }
        *runs = out;
    });
    b
}

fn piece(r: &Run, at: std::ops::Range<usize>, level: u16) -> Run {
    Run {
        text: r.text[at].to_string(),
        flags: (r.flags & !FADE) | (level << FADE_SHIFT),
        link: r.link.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::{BOLD, ITALIC};

    fn para(text: &str, flags: u16) -> Block {
        Block::Para(vec![Run {
            text: text.to_string(),
            flags,
            link: None,
        }])
    }

    #[test]
    fn first_static_view_does_not_call_step_while_streaming_does() {
        let mut r = Reveal::default();
        let initial = para("Hello world", 0);
        let mut calls = 0u64;
        let fades = r.view([(1, &initial, true)].into_iter(), false, || {
            calls += 1;
            calls
        });
        assert_eq!(
            calls, 0,
            "initial static view must not register a phase timer"
        );
        assert!(fades.is_empty());

        let grown = para("Hello world more", 0);
        let fades = r.view([(1, &grown, true)].into_iter(), false, || {
            calls += 1;
            calls
        });
        assert_eq!(calls, 1, "streaming chunk must step the clock");
        assert!(fades.contains_key(&1));

        r.clear();
        let replaced = para("Fresh content", 0);
        let fades = r.view([(1, &replaced, true)].into_iter(), false, || {
            calls += 1;
            calls
        });
        assert_eq!(calls, 1, "first view after clear must not step the clock");
        assert!(fades.is_empty());
    }

    #[test]
    fn apply_clears_previous_fade_bits_before_writing_new_level() {
        let base = Block::Para(vec![
            Run {
                text: "alpha beta".to_string(),
                flags: BOLD | ITALIC | (1 << FADE_SHIFT),
                link: None,
            },
            Run {
                text: "pic".to_string(),
                flags: IMAGE | (1 << FADE_SHIFT),
                link: None,
            },
        ]);
        // Word 0 arrived at step 0 (now=1 -> level 2); word 1 arrived at step 1 (now=1 -> level 1);
        // word 2 (image) arrived at step 0 (now=1 -> level 2).
        let fades = Fades {
            arrivals: vec![(0, 0), (1, 1), (2, 0)],
            now: 1,
        };
        let applied = apply(&base, &fades);
        let Block::Para(runs) = applied else {
            panic!("expected paragraph");
        };
        assert_eq!(runs.len(), 3, "{runs:?}");
        // First piece ("alpha ") had prior fade=1, must become fade=2 (not 1|2 == 3).
        assert_eq!(runs[0].flags & FADE, 2 << FADE_SHIFT);
        assert_eq!(runs[0].flags & !FADE, BOLD | ITALIC);
        // Second piece ("beta") via `piece()` must have fade=1, preserving BOLD|ITALIC.
        assert_eq!(runs[1].flags & FADE, 1 << FADE_SHIFT);
        assert_eq!(runs[1].flags & !FADE, BOLD | ITALIC);
        // Image run had prior fade=1, must become fade=2 (not 1|2 == 3).
        assert_eq!(runs[2].flags & FADE, 2 << FADE_SHIFT);
        assert_eq!(runs[2].flags & !FADE, IMAGE);

        // Re-applying settled fades (level 0) clears fade bits completely.
        let settled = Fades {
            arrivals: vec![(0, 0)],
            now: RAMP,
        };
        let Block::Para(cleared) = apply(&Block::Para(runs), &settled) else {
            panic!("expected paragraph");
        };
        assert!(cleared.iter().all(|r| r.flags & FADE == 0), "{cleared:?}");
    }
}
