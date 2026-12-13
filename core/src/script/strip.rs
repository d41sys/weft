//! Multi-frame filmstrip capture and composition for headless visual regression runs.
//!
//! [`capture_strip`] steps a [`Runtime`] forward deterministically in fixed increments, captures
//! each frame offscreen, and arranges the captured frames into a single grid image via
//! [`compose_strip`].

#![forbid(unsafe_code)]

use weft_gfx::{OutputSpace, RgbaImage};

use crate::{Runtime, RuntimeCore};

/// Maximum number of frames allowed in a single strip capture.
pub const MAX_STRIP_FRAMES: u32 = 64;

/// Maximum number of columns allowed in a composed strip grid.
pub const MAX_STRIP_COLS: u32 = 16;

/// Maximum total pixel count (`width * height`) allowed in a composed strip image.
pub const MAX_STRIP_PIXELS: u64 = 64_000_000;

/// Default number of frames when `--frames` is omitted.
pub const DEFAULT_STRIP_FRAMES: u32 = 4;

/// Default interval between frames (in seconds) when `--every` is omitted.
pub const DEFAULT_STRIP_EVERY_SECS: f64 = 0.1;

/// Default column count when `--cols` is omitted.
pub const DEFAULT_STRIP_COLS: u32 = 4;

/// Shortest allowed interval between strip frames, in seconds (`1 ms`).
pub const MIN_STRIP_EVERY_SECS: f64 = 0.001;

/// Longest allowed interval between strip frames, in seconds (`60 s`).
pub const MAX_STRIP_EVERY_SECS: f64 = 60.0;

/// Maximum simulated offset accepted by `--at`, in seconds (`1 hour`).
pub const MAX_AT_SECS: f64 = 3600.0;

/// Fixed simulation step used when advancing the runtime clock deterministically (16 ms).
const CLOCK_STEP_SECS: f64 = 0.016;

/// Configuration describing how many frames to capture, how far apart in simulated time to
/// sample them, and how many columns to tile them into.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StripSpec {
    /// Number of frames to capture (`1..=MAX_STRIP_FRAMES`).
    pub frames: u32,
    /// Simulated seconds between consecutive captured frames (`0.001..=60.0`).
    pub every_secs: f64,
    /// Maximum number of columns in the output grid (`1..=MAX_STRIP_COLS`).
    pub cols: u32,
}

impl Default for StripSpec {
    fn default() -> Self {
        Self {
            frames: DEFAULT_STRIP_FRAMES,
            every_secs: DEFAULT_STRIP_EVERY_SECS,
            cols: DEFAULT_STRIP_COLS,
        }
    }
}

impl StripSpec {
    /// Validates frame count, step interval, and column count against the strip bounds.
    pub fn validate(&self) -> Result<(), String> {
        if self.frames == 0 || self.frames > MAX_STRIP_FRAMES {
            return Err(format!(
                "strip frames must be between 1 and {MAX_STRIP_FRAMES}, got {}",
                self.frames
            ));
        }
        if !self.every_secs.is_finite()
            || !(MIN_STRIP_EVERY_SECS..=MAX_STRIP_EVERY_SECS).contains(&self.every_secs)
        {
            return Err(format!(
                "strip interval must be finite and between {MIN_STRIP_EVERY_SECS} and {MAX_STRIP_EVERY_SECS} seconds, got {}",
                self.every_secs
            ));
        }
        if self.cols == 0 || self.cols > MAX_STRIP_COLS {
            return Err(format!(
                "strip columns must be between 1 and {MAX_STRIP_COLS}, got {}",
                self.cols
            ));
        }
        Ok(())
    }
}

/// Steps the runtime clock forward deterministically by `secs` seconds in 16 ms increments plus any
/// final remainder, drawing frames cleanly so animations and timers advance.
pub(crate) fn advance_seconds(rt: &mut RuntimeCore, secs: f64) {
    // Ensure the initial frame is laid out and timers/animations are armed at t=0.
    rt.frame();
    if !secs.is_finite() || secs <= 0.0 {
        return;
    }
    let mut left = secs;
    while left > 1e-9 {
        let step = left.min(CLOCK_STEP_SECS);
        rt.advance(step as f32);
        left -= step;
    }
    rt.frame();
}

/// Computes the validated grid dimensions `(actual_cols, rows, total_w, total_h, byte_len)` for
/// `frame_count` cells of size `(cell_w, cell_h)` laid out across up to `cols` columns.
fn checked_grid(
    frame_count: u32,
    cell_w: u32,
    cell_h: u32,
    cols: u32,
) -> Result<(u32, u32, u32, u32, usize), String> {
    if cell_w == 0 || cell_h == 0 {
        return Err("strip frames must have non-zero width and height".to_string());
    }
    let actual_cols = cols.min(frame_count).max(1);
    let rows = frame_count.div_ceil(actual_cols);
    let total_w = cell_w
        .checked_mul(actual_cols)
        .ok_or_else(|| "strip width overflows u32".to_string())?;
    let total_h = cell_h
        .checked_mul(rows)
        .ok_or_else(|| "strip height overflows u32".to_string())?;
    let pixels = u64::from(total_w)
        .checked_mul(u64::from(total_h))
        .ok_or_else(|| "strip pixel count overflows u64".to_string())?;
    if pixels > MAX_STRIP_PIXELS {
        return Err(format!(
            "strip image {total_w}x{total_h} ({pixels} px) exceeds maximum {MAX_STRIP_PIXELS} px"
        ));
    }
    let byte_len_u64 = pixels
        .checked_mul(4)
        .ok_or_else(|| "strip RGBA buffer size overflows u64".to_string())?;
    let byte_len = usize::try_from(byte_len_u64)
        .map_err(|_| "strip RGBA buffer size exceeds addressable memory".to_string())?;
    Ok((actual_cols, rows, total_w, total_h, byte_len))
}

/// Captures `spec.frames` offscreen frames from `rt`, advancing simulated time by
/// `spec.every_secs` between consecutive frames, and tiles them into a single RGBA strip image.
pub fn capture_strip<S: 'static>(
    rt: &mut Runtime<S>,
    spec: StripSpec,
) -> Result<RgbaImage, String> {
    capture_strip_core(&mut rt.core, spec)
}

/// Non-generic entry point used by [`capture_strip`] and the script runner.
pub(crate) fn capture_strip_core(
    rt: &mut RuntimeCore,
    spec: StripSpec,
) -> Result<RgbaImage, String> {
    spec.validate()?;
    let mut frames = Vec::with_capacity(spec.frames as usize);
    let first = rt.snapshot()?;
    // Fail fast before rendering remaining frames if the first frame alone exceeds the budget.
    checked_grid(spec.frames, first.width, first.height, spec.cols)?;
    frames.push(first);
    for _ in 1..spec.frames {
        advance_seconds(rt, spec.every_secs);
        frames.push(rt.snapshot()?);
    }
    compose_strip(&frames, spec.cols)
}

/// Arranges `frames` left-to-right, top-to-bottom into an RGBA grid with at most `cols` columns.
///
/// Effective columns are clamped to `cols.min(frames.len()).max(1)`. If frames have non-uniform
/// dimensions, every cell uses the maximum width and height across `frames` and smaller frames are
/// placed at the top-left of their cell over transparent pixels. Output dimensions and RGBA buffer
/// size are checked against [`MAX_STRIP_PIXELS`] before allocation.
pub fn compose_strip(frames: &[RgbaImage], cols: u32) -> Result<RgbaImage, String> {
    if frames.is_empty() {
        return Err("strip requires at least 1 frame".to_string());
    }
    if frames.len() > MAX_STRIP_FRAMES as usize {
        return Err(format!(
            "strip has {} frames, exceeding maximum {MAX_STRIP_FRAMES}",
            frames.len()
        ));
    }
    if cols == 0 || cols > MAX_STRIP_COLS {
        return Err(format!(
            "strip columns must be between 1 and {MAX_STRIP_COLS}, got {cols}"
        ));
    }

    let mut cell_w = 0u32;
    let mut cell_h = 0u32;
    for (idx, frame) in frames.iter().enumerate() {
        if frame.width == 0 || frame.height == 0 {
            return Err(format!(
                "strip frame {idx} has zero dimension ({}x{})",
                frame.width, frame.height
            ));
        }
        let expected_bytes = u64::from(frame.width)
            .checked_mul(u64::from(frame.height))
            .and_then(|p| p.checked_mul(4))
            .ok_or_else(|| format!("strip frame {idx} size overflows u64"))?;
        if u64::try_from(frame.data.len()).ok() != Some(expected_bytes) {
            return Err(format!(
                "strip frame {idx} RGBA buffer length {} does not match {}x{} ({expected_bytes} bytes)",
                frame.data.len(),
                frame.width,
                frame.height
            ));
        }
        cell_w = cell_w.max(frame.width);
        cell_h = cell_h.max(frame.height);
    }

    let frame_count = frames.len() as u32;
    let (actual_cols, _rows, total_w, total_h, byte_len) =
        checked_grid(frame_count, cell_w, cell_h, cols)?;

    let mut data = vec![0u8; byte_len];
    let stride_bytes = (total_w as usize) * 4;
    for (idx, frame) in frames.iter().enumerate() {
        let idx_u32 = idx as u32;
        let col = idx_u32 % actual_cols;
        let row = idx_u32 / actual_cols;
        let dst_x_bytes = ((col * cell_w) as usize) * 4;
        let dst_y = (row * cell_h) as usize;
        let src_row_bytes = (frame.width as usize) * 4;
        for y in 0..frame.height as usize {
            let src_start = y * src_row_bytes;
            let dst_start = (dst_y + y) * stride_bytes + dst_x_bytes;
            data[dst_start..dst_start + src_row_bytes]
                .copy_from_slice(&frame.data[src_start..src_start + src_row_bytes]);
        }
    }

    let space = frames.first().map_or(OutputSpace::Srgb, |f| f.space);
    Ok(RgbaImage {
        width: total_w,
        height: total_h,
        data,
        space,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid(width: u32, height: u32, rgba: [u8; 4]) -> RgbaImage {
        RgbaImage {
            width,
            height,
            data: rgba.repeat((width as usize) * (height as usize)),
            space: OutputSpace::Srgb,
        }
    }

    #[test]
    fn validates_strip_spec_bounds() {
        assert!(StripSpec::default().validate().is_ok());
        assert!(
            StripSpec {
                frames: 0,
                ..StripSpec::default()
            }
            .validate()
            .is_err()
        );
        assert!(
            StripSpec {
                frames: MAX_STRIP_FRAMES + 1,
                ..StripSpec::default()
            }
            .validate()
            .is_err()
        );
        assert!(
            StripSpec {
                every_secs: 0.0,
                ..StripSpec::default()
            }
            .validate()
            .is_err()
        );
        assert!(
            StripSpec {
                every_secs: f64::NAN,
                ..StripSpec::default()
            }
            .validate()
            .is_err()
        );
        assert!(
            StripSpec {
                every_secs: MAX_STRIP_EVERY_SECS + 1.0,
                ..StripSpec::default()
            }
            .validate()
            .is_err()
        );
        assert!(
            StripSpec {
                cols: 0,
                ..StripSpec::default()
            }
            .validate()
            .is_err()
        );
        assert!(
            StripSpec {
                cols: MAX_STRIP_COLS + 1,
                ..StripSpec::default()
            }
            .validate()
            .is_err()
        );
    }

    #[test]
    fn clamps_columns_to_frame_count() {
        let frames = vec![
            solid(3, 2, [10, 20, 30, 255]),
            solid(3, 2, [40, 50, 60, 255]),
        ];
        let out = compose_strip(&frames, 4).unwrap();
        assert_eq!((out.width, out.height), (6, 2));
        assert_eq!(&out.data[0..4], &[10, 20, 30, 255]);
        assert_eq!(&out.data[12..16], &[40, 50, 60, 255]);
    }

    #[test]
    fn rejects_pixel_budget_overflow_before_allocation() {
        // checked_grid rejects huge grids immediately without allocating.
        assert!(checked_grid(4, 5_000, 5_000, 2).is_err());
        assert!(checked_grid(4, u32::MAX, 2, 2).is_err());
    }
}
