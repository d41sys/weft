//! What a decoded picture is: one frame or many, each a chain of mip levels.
//!
//! A picture is decoded at no more pixels than it is drawn with (`decode`'s `want`), so the
//! first level may be smaller than the picture: `width` and `height` are the picture's own size,
//! the one layout and the app know it by, and `levels[0]` is as many pixels of it as were kept.
//!
//! A level is half the size of the one before it, by the mean of the four pixels it covers, so
//! that a photograph drawn small is taken from a level near the size it is drawn at (sharp, and
//! cheap to upload) instead of from the whole of it by a sample that skips pixels.

use std::sync::{Arc, OnceLock};

use weft_gfx::ImageData;

/// A frame that asks to last less than this many ms lasts `FAST_FRAME_MS` instead: files that
/// ask for none at all were made for machines that could not show them any faster.
const MIN_DELAY_MS: u32 = 20;
const FAST_FRAME_MS: u32 = 100;

/// One picture of an animation, or the only one of a still.
pub(crate) struct Frame {
    /// The pixels at full size first, then each half as large, down to one pixel.
    pub levels: Vec<Arc<ImageData>>,
}

/// How often an animation plays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Loops {
    Forever,
    /// This many times through, then the last frame is held.
    Times(u32),
}

/// The pixels of a picture and, for an animation, when each frame is due.
pub(crate) struct Decoded {
    /// The picture's own size, upright, in px.
    pub width: u32,
    pub height: u32,
    /// The size of the first level of each frame: the picture itself, or less when it was decoded
    /// to be drawn smaller than it is.
    pub kept: (u32, u32),
    pub frames: Vec<Frame>,
    /// Seconds into a loop at which each frame ends; empty for a still.
    ends: Vec<f64>,
    pub loops: Loops,
    /// The bytes of every level of every frame.
    pub bytes: usize,
}

impl Decoded {
    /// A picture that does not move: `premultiplied` pixels of `kept` size, of a picture that is
    /// `size` px.
    pub fn still(size: (u32, u32), kept: (u32, u32), premultiplied: Vec<u8>) -> Decoded {
        Decoded::build(size, kept, vec![(premultiplied, 0)], Loops::Times(1))
    }

    /// A picture of `frames` (each `(premultiplied pixels, milliseconds)`, all `kept` size) that
    /// plays `loops` times and is `size` px.
    pub fn build(
        size: (u32, u32),
        kept: (u32, u32),
        frames: Vec<(Vec<u8>, u32)>,
        loops: Loops,
    ) -> Decoded {
        let (width, height) = size;
        let mut ends = Vec::new();
        let mut at = 0.0f64;
        let mut built = Vec::with_capacity(frames.len());
        let animated = frames.len() > 1;
        for (rgba, ms) in frames {
            if animated {
                let ms = if ms < MIN_DELAY_MS { FAST_FRAME_MS } else { ms };
                at += f64::from(ms) / 1000.0;
                ends.push(at);
            }
            built.push(Frame {
                levels: mips(kept.0, kept.1, rgba),
            });
        }
        let bytes = built
            .iter()
            .flat_map(|f| &f.levels)
            .map(|l| l.rgba.len())
            .sum();
        let kept = if built.is_empty() { (0, 0) } else { kept };
        Decoded {
            width,
            height,
            kept,
            frames: built,
            ends,
            loops,
            bytes,
        }
    }

    /// The longest side of what was kept, in px.
    pub fn kept_side(&self) -> u32 {
        self.kept.0.max(self.kept.1)
    }

    /// Every pixel the picture can have is kept (up to what `MAX_SIDE` allows): decoding it
    /// again would give the same.
    pub fn is_whole(&self) -> bool {
        let side = self.width.max(self.height);
        // A picture over `MAX_SIDE` is kept at a whole fraction of its size.
        let most = side.div_ceil(side.div_ceil(super::decode::MAX_SIDE).max(1));
        self.kept_side() >= most
    }

    /// Whether what is kept has at least `w` x `h` px, so that a picture drawn that large is
    /// not stretched.
    pub fn covers(&self, w: f32, h: f32) -> bool {
        self.kept.0 as f32 >= w && self.kept.1 as f32 >= h
    }

    /// The same picture without the levels larger than the one that `level_for` draws a box of
    /// `w` x `h` device px from, which are never used at that size. `None` when there are none.
    pub fn trimmed(&self, w: f32, h: f32) -> Option<Decoded> {
        let first = &self.frames.first()?.levels;
        if first.is_empty() {
            return None;
        }
        let at = first
            .iter()
            .rev()
            .position(|l| l.width as f32 >= w && l.height as f32 >= h)
            .map_or(0, |from_end| first.len() - 1 - from_end);
        if at == 0 || self.frames.iter().any(|f| f.levels.len() <= at) {
            return None;
        }
        let frames: Vec<Frame> = self
            .frames
            .iter()
            .map(|f| Frame {
                levels: f.levels[at..].to_vec(),
            })
            .collect();
        let bytes = frames
            .iter()
            .flat_map(|f| &f.levels)
            .map(|l| l.rgba.len())
            .sum();
        let top = frames.first()?.levels.first()?;
        Some(Decoded {
            width: self.width,
            height: self.height,
            kept: (top.width, top.height),
            frames,
            ends: self.ends.clone(),
            loops: self.loops,
            bytes,
        })
    }

    pub fn animated(&self) -> bool {
        self.frames.len() > 1
    }

    /// The seconds one loop takes.
    fn lap(&self) -> f64 {
        self.ends.last().copied().unwrap_or(0.0)
    }

    /// Where an animation is `t` seconds after it began: the frame, the seconds into it, and
    /// whether it has played as often as it should (and so holds its last frame).
    pub fn at(&self, t: f64) -> (usize, f64, bool) {
        let lap = self.lap();
        if self.frames.is_empty() || !self.animated() || !lap.is_finite() || lap <= 0.0 {
            return (0, 0.0, true);
        }
        let last = self.frames.len() - 1;
        if !t.is_finite() {
            return (if t.is_sign_positive() { last } else { 0 }, 0.0, true);
        }
        let t = t.max(0.0);
        if let Loops::Times(n) = self.loops
            && (t / lap).floor() >= f64::from(n)
        {
            return (last, 0.0, true);
        }
        let into = t % lap;
        // A boundary reached to within a rounding is reached.
        let frame = self.ends.partition_point(|&e| e <= into + 1e-6).min(last);
        let start = if frame == 0 {
            0.0
        } else {
            self.ends.get(frame - 1).copied().unwrap_or(0.0)
        };
        (frame, (into - start).max(0.0), false)
    }

    /// The seconds from `t` to the next frame.
    pub fn until_next(&self, t: f64) -> f64 {
        let lap = self.lap();
        if !lap.is_finite() || lap <= 0.0 || !t.is_finite() {
            return f64::INFINITY;
        }
        let (frame, _, done) = self.at(t);
        if done {
            return f64::INFINITY;
        }
        let into = t.max(0.0) % lap;
        let Some(&end) = self.ends.get(frame) else {
            return f64::INFINITY;
        };
        (end - into).max(0.001)
    }

    /// The pixels to draw `frame` in a box `w` x `h` device px: the smallest level that is
    /// still at least that large both ways, or the largest there is.
    pub fn level_for(&self, frame: usize, w: f32, h: f32) -> &Arc<ImageData> {
        let Some(last) = self.frames.len().checked_sub(1) else {
            return empty_level();
        };
        let levels = &self.frames[frame.min(last)].levels;
        let Some(largest) = levels.first() else {
            return empty_level();
        };
        levels
            .iter()
            .rev()
            .find(|l| l.width as f32 >= w && l.height as f32 >= h)
            .unwrap_or(largest)
    }
}

fn empty_level() -> &'static Arc<ImageData> {
    static EMPTY: OnceLock<Arc<ImageData>> = OnceLock::new();
    EMPTY.get_or_init(|| ImageData::new(1, 1, vec![0, 0, 0, 0]))
}

/// `rgba` (premultiplied) and the levels below it, each half the one before, down to one pixel.
fn mips(width: u32, height: u32, rgba: Vec<u8>) -> Vec<Arc<ImageData>> {
    let needed = (width as usize)
        .checked_mul(height as usize)
        .and_then(|n| n.checked_mul(4));
    if width == 0 || height == 0 || needed.is_none_or(|n| rgba.len() < n) {
        return vec![ImageData::new(width, height, rgba)];
    }
    let mut levels = vec![ImageData::new(width, height, rgba)];
    loop {
        let last = &levels[levels.len() - 1];
        if last.width <= 1 && last.height <= 1 {
            break;
        }
        let Some(next) = halve(last) else {
            break;
        };
        levels.push(next);
    }
    levels
}

fn halve(from: &ImageData) -> Option<Arc<ImageData>> {
    let (w, h) = (from.width as usize, from.height as usize);
    if w == 0 || h == 0 {
        return None;
    }
    let needed = w.checked_mul(h).and_then(|n| n.checked_mul(4))?;
    if from.rgba.len() < needed {
        return None;
    }
    let (nw, nh) = (w.div_ceil(2).max(1), h.div_ceil(2).max(1));
    let out_len = nw.checked_mul(nh).and_then(|n| n.checked_mul(4))?;
    let mut out = vec![0u8; out_len];
    for y in 0..nh {
        let y0 = y * 2;
        let y1 = (y0 + 1).min(h - 1);
        for x in 0..nw {
            let x0 = x * 2;
            let x1 = (x0 + 1).min(w - 1);
            let at = |sx: usize, sy: usize| (sy * w + sx) * 4;
            let (a, b, c, d) = (at(x0, y0), at(x1, y0), at(x0, y1), at(x1, y1));
            let to = (y * nw + x) * 4;
            for k in 0..4 {
                let sum = u32::from(from.rgba[a + k])
                    + u32::from(from.rgba[b + k])
                    + u32::from(from.rgba[c + k])
                    + u32::from(from.rgba[d + k]);
                out[to + k] = ((sum + 2) / 4) as u8;
            }
        }
    }
    Some(ImageData::new(nw as u32, nh as u32, out))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn anim(loops: Loops) -> Decoded {
        let px = vec![255u8; 4 * 4 * 4];
        Decoded::build(
            (4, 4),
            (4, 4),
            vec![(px.clone(), 100), (px.clone(), 100), (px, 100)],
            loops,
        )
    }

    #[test]
    fn until_next_returns_infinity_for_finished_or_zero_loops() {
        let once = anim(Loops::Times(1));
        assert_eq!(once.at(0.0), (0, 0.0, false));
        assert!((once.until_next(0.0) - 0.1).abs() < 1e-6);
        let done_t = once.lap();
        assert_eq!(once.at(done_t), (2, 0.0, true));
        assert_eq!(once.until_next(done_t), f64::INFINITY);
        assert_eq!(once.until_next(10.0), f64::INFINITY);

        let zero = anim(Loops::Times(0));
        assert_eq!(zero.at(0.0), (2, 0.0, true));
        assert_eq!(zero.until_next(0.0), f64::INFINITY);
    }

    #[test]
    fn at_and_until_next_clamp_negative_and_guard_non_finite() {
        let forever = anim(Loops::Forever);

        // Negative timestamp clamps to 0.0 instead of wrapping to the last frame.
        assert_eq!(forever.at(-0.05), (0, 0.0, false));
        assert!((forever.until_next(-0.05) - 0.1).abs() < 1e-6);

        // Non-finite timestamps mark done and return infinity (0 Hz idle).
        assert_eq!(forever.at(f64::INFINITY), (2, 0.0, true));
        assert_eq!(forever.until_next(f64::INFINITY), f64::INFINITY);

        assert_eq!(forever.at(f64::NEG_INFINITY), (0, 0.0, true));
        assert_eq!(forever.until_next(f64::NEG_INFINITY), f64::INFINITY);

        let (frame, into, done) = forever.at(f64::NAN);
        assert!(frame <= 2 && into == 0.0 && done);
        assert_eq!(forever.until_next(f64::NAN), f64::INFINITY);

        // Huge finite timestamp does not produce NaN.
        let (frame, into, done) = forever.at(f64::MAX);
        assert!(frame <= 2 && into.is_finite() && !done);
        assert!(forever.until_next(f64::MAX).is_finite());
    }

    #[test]
    fn at_and_until_next_handle_f64_max_with_lap_over_one_second() {
        let px = vec![255u8; 4 * 4 * 4];
        // lap = 3.0 s (> 1.0): `laps * lap` overflows to +inf at `t = f64::MAX`.
        let three_sec = Decoded::build(
            (4, 4),
            (4, 4),
            vec![(px.clone(), 1000), (px.clone(), 1000), (px.clone(), 1000)],
            Loops::Forever,
        );
        let (frame, into, done) = three_sec.at(f64::MAX);
        assert!(frame <= 2 && !done);
        assert!(into.is_finite() && (0.0..=1.0).contains(&into));
        let wait = three_sec.until_next(f64::MAX);
        assert!(wait.is_finite() && (0.001..=1.0).contains(&wait));

        // lap = 1.7 s (> 1.0): `t - laps * lap` suffers catastrophic cancellation at `t = f64::MAX`.
        let one_point_seven = Decoded::build(
            (4, 4),
            (4, 4),
            vec![(px.clone(), 700), (px.clone(), 1000)],
            Loops::Forever,
        );
        let (frame, into, done) = one_point_seven.at(f64::MAX);
        assert!(frame <= 1 && !done);
        assert!(into.is_finite() && (0.0..=1.0).contains(&into));
        let wait = one_point_seven.until_next(f64::MAX);
        assert!(wait.is_finite() && (0.001..=1.0).contains(&wait));

        // Finite loop count still completes cleanly at `f64::MAX` when `lap > 1.0`.
        let finite_loops = Decoded::build(
            (4, 4),
            (4, 4),
            vec![(px.clone(), 1000), (px.clone(), 1000), (px, 1000)],
            Loops::Times(5),
        );
        assert_eq!(finite_loops.at(f64::MAX), (2, 0.0, true));
        assert_eq!(finite_loops.until_next(f64::MAX), f64::INFINITY);
    }

    #[test]
    fn mips_and_halve_guard_zero_dimensions_and_short_buffers() {
        assert!(halve(&ImageData::new(0, 4, vec![])).is_none());
        assert!(halve(&ImageData::new(4, 0, vec![])).is_none());
        assert!(halve(&ImageData::new(4, 4, vec![0; 10])).is_none());

        assert_eq!(mips(0, 8, vec![]).len(), 1);
        assert_eq!(mips(8, 0, vec![]).len(), 1);
        assert_eq!(mips(4, 4, vec![0; 10]).len(), 1);

        let valid = mips(4, 4, vec![255; 4 * 4 * 4]);
        assert_eq!(valid.len(), 3);
        assert_eq!((valid[0].width, valid[0].height), (4, 4));
        assert_eq!((valid[1].width, valid[1].height), (2, 2));
        assert_eq!((valid[2].width, valid[2].height), (1, 1));
    }

    #[test]
    fn trimmed_and_level_for_guard_empty_frames_and_levels() {
        let empty = Decoded::build((16, 16), (16, 16), vec![], Loops::Forever);
        assert_eq!(empty.kept, (0, 0));
        assert_eq!(empty.at(0.0), (0, 0.0, true));
        assert_eq!(empty.until_next(0.0), f64::INFINITY);
        assert!(empty.trimmed(4.0, 4.0).is_none());
        let fallback = empty.level_for(0, 4.0, 4.0);
        assert_eq!((fallback.width, fallback.height), (1, 1));
        assert_eq!(fallback.rgba, [0, 0, 0, 0]);

        // Frame with empty levels vector.
        let no_levels = Decoded {
            width: 4,
            height: 4,
            kept: (4, 4),
            frames: vec![Frame { levels: vec![] }],
            ends: vec![],
            loops: Loops::Times(1),
            bytes: 0,
        };
        assert!(no_levels.trimmed(1.0, 1.0).is_none());
        let fallback = no_levels.level_for(0, 1.0, 1.0);
        assert_eq!((fallback.width, fallback.height), (1, 1));

        // Mismatched mip depths across frames do not panic on slice in trimmed().
        let mismatched = Decoded {
            width: 4,
            height: 4,
            kept: (4, 4),
            frames: vec![
                Frame {
                    levels: mips(4, 4, vec![255; 64]),
                },
                Frame {
                    levels: vec![ImageData::new(4, 4, vec![255; 64])],
                },
            ],
            ends: vec![0.1, 0.2],
            loops: Loops::Forever,
            bytes: 0,
        };
        assert!(mismatched.trimmed(1.0, 1.0).is_none());
    }
}
