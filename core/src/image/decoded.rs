//! What a decoded picture is: one frame or many, each a chain of mip levels.
//!
//! A picture is decoded at no more pixels than it is drawn with (`decode`'s `want`), so the
//! first level may be smaller than the picture: `width` and `height` are the picture's own size,
//! the one layout and the app know it by, and `levels[0]` is as many pixels of it as were kept.
//!
//! A level is half the size of the one before it, by the mean of the four pixels it covers, so
//! that a photograph drawn small is taken from a level near the size it is drawn at (sharp, and
//! cheap to upload) instead of from the whole of it by a sample that skips pixels.

use std::sync::Arc;

use weft_gfx::ImageData;

/// A frame that asks to last less than this many ms lasts `FAST_FRAME_MS` instead: files that
/// ask for none at all were made for machines that could not show them any faster.
const MIN_DELAY_MS: u32 = 20;
const FAST_FRAME_MS: u32 = 100;

/// How far, in px, the size a picture is drawn at may be over the pixels kept and still be covered
/// by them: what the rounding of the layout's floats can add, and no eye can see.
pub(crate) const SLACK: f32 = 0.01;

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

    /// A single-level procedural/software-rendered RGBA frame with no mipmap downsampling cost.
    pub fn still_raw(width: u32, height: u32, premultiplied: Vec<u8>) -> Decoded {
        let bytes = premultiplied.len();
        let data = ImageData::new(width, height, premultiplied);
        Decoded {
            width,
            height,
            kept: (width, height),
            frames: vec![Frame { levels: vec![data] }],
            ends: Vec::new(),
            loops: Loops::Times(1),
            bytes,
        }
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
        self.kept.0 as f32 + SLACK >= w && self.kept.1 as f32 + SLACK >= h
    }

    /// The same picture without the levels larger than the one that `level_for` draws a box of
    /// `w` x `h` device px from, which are never used at that size. `None` when there are none.
    pub fn trimmed(&self, w: f32, h: f32) -> Option<Decoded> {
        let first = &self.frames[0].levels;
        let at = first
            .iter()
            .rev()
            .position(|l| l.width as f32 >= w && l.height as f32 >= h)
            .map_or(0, |from_end| first.len() - 1 - from_end);
        if at == 0 {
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
        let top = &frames[0].levels[0];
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
        if !self.animated() || lap <= 0.0 {
            return (0, 0.0, true);
        }
        let last = self.frames.len() - 1;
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
            self.ends[frame - 1]
        };
        (frame, (into - start).max(0.0), false)
    }

    /// The seconds from `t` to the next frame.
    pub fn until_next(&self, t: f64) -> f64 {
        let lap = self.lap();
        let (frame, _, done) = self.at(t);
        if done {
            return f64::INFINITY;
        }
        (self.ends[frame] - t % lap).max(0.001)
    }

    /// The pixels to draw `frame` in a box `w` x `h` device px: the smallest level that is
    /// still at least that large both ways, or the largest there is.
    pub fn level_for(&self, frame: usize, w: f32, h: f32) -> &Arc<ImageData> {
        let levels = &self.frames[frame.min(self.frames.len() - 1)].levels;
        levels
            .iter()
            .rev()
            .find(|l| l.width as f32 >= w && l.height as f32 >= h)
            .unwrap_or(&levels[0])
    }
}

/// `rgba` (premultiplied) and the levels below it, each half the one before, down to one pixel.
fn mips(width: u32, height: u32, rgba: Vec<u8>) -> Vec<Arc<ImageData>> {
    let mut levels = vec![ImageData::new(width, height, rgba)];
    loop {
        let last = &levels[levels.len() - 1];
        if last.width <= 1 && last.height <= 1 {
            break;
        }
        let next = halve(last);
        levels.push(next);
    }
    levels
}

fn halve(from: &ImageData) -> Arc<ImageData> {
    let (w, h) = (from.width as usize, from.height as usize);
    let (nw, nh) = (w.div_ceil(2).max(1), h.div_ceil(2).max(1));
    let mut out = vec![0u8; nw * nh * 4];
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
    ImageData::new(nw as u32, nh as u32, out)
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
}
