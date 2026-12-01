//! What a decoded picture is: one frame or many, each a chain of mip levels.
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
    pub width: u32,
    pub height: u32,
    pub frames: Vec<Frame>,
    /// Seconds into a loop at which each frame ends; empty for a still.
    ends: Vec<f64>,
    pub loops: Loops,
    /// The bytes of every level of every frame.
    pub bytes: usize,
}

impl Decoded {
    /// A picture that does not move.
    pub fn still(width: u32, height: u32, premultiplied: Vec<u8>) -> Decoded {
        Decoded::build(width, height, vec![(premultiplied, 0)], Loops::Times(1))
    }

    /// A picture of `frames` (each `(premultiplied pixels, milliseconds)`, all `width` x
    /// `height`) that plays `loops` times.
    pub fn build(width: u32, height: u32, frames: Vec<(Vec<u8>, u32)>, loops: Loops) -> Decoded {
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
                levels: mips(width, height, rgba),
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
            frames: built,
            ends,
            loops,
            bytes,
        }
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
        let laps = (t / lap).floor();
        if let Loops::Times(n) = self.loops
            && laps >= f64::from(n)
        {
            return (last, 0.0, true);
        }
        let into = t - laps * lap;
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
        if lap <= 0.0 {
            return f64::INFINITY;
        }
        let into = t - (t / lap).floor() * lap;
        let (frame, ..) = self.at(t);
        (self.ends[frame] - into).max(0.001)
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
