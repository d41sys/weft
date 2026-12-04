//! The film of a script: a picture of the window after each step, made with no window.
//!
//! `Options::film` names where it goes. A name that ends in `.png` or `.apng` is one animated
//! picture (APNG, which browsers, Quick Look and most viewers play): every step is a frame that
//! stays 700 ms, and the picture keeps the size of the first frame, so a step that resizes the
//! window is cut or padded with transparency to it. Any other name is a folder of PNG files,
//! `0001-press-add.png`, `0002-settle.png`, one for each step, each at the size the window had.

use std::fs::File;
use std::io::BufWriter;
use std::path::{Path, PathBuf};

use weft_gfx::{RgbaImage, encode_png};

use crate::RuntimeCore;

/// How long a frame of an animated film stays, in milliseconds.
const STEP_MS: u16 = 700;

type PngAnimWriter = (png::Writer<BufWriter<File>>, (u32, u32));

enum Out {
    /// Each frame is a file in the folder.
    Folder(PathBuf),
    /// Each frame goes into one animated picture, whose first frame is not made yet.
    Animated {
        path: PathBuf,
        writer: Option<PngAnimWriter>,
    },
}

pub(crate) struct Film {
    out: Out,
    /// Frames the film will have.
    frames: usize,
}

impl Film {
    /// A film of `frames` steps at `target`. Fails when there are no pictures to be had
    /// (`pictures` is off: no GPU), before any step has run.
    pub(crate) fn open(target: &Path, frames: usize, pictures: bool) -> Result<Film, String> {
        if !pictures {
            return Err(
                "a film is made of pictures, and there are none: WEFT_NO_GPU is set or the machine has no GPU"
                    .to_string(),
            );
        }
        let animated = target
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("png") || e.eq_ignore_ascii_case("apng"));
        let out = if animated {
            if let Some(dir) = target.parent().filter(|d| !d.as_os_str().is_empty()) {
                std::fs::create_dir_all(dir)
                    .map_err(|e| format!("cannot make {}: {e}", dir.display()))?;
            }
            Out::Animated {
                path: target.to_path_buf(),
                writer: None,
            }
        } else {
            std::fs::create_dir_all(target)
                .map_err(|e| format!("cannot make {}: {e}", target.display()))?;
            Out::Folder(target.to_path_buf())
        };
        Ok(Film { out, frames })
    }

    /// The picture after step number `n` (from 0), which was written as `text`.
    pub(crate) fn shoot(
        &mut self,
        rt: &mut RuntimeCore,
        n: usize,
        text: &str,
    ) -> Result<(), String> {
        let image = rt.snapshot()?;
        match &mut self.out {
            Out::Folder(dir) => {
                let path = dir.join(format!("{:04}-{}.png", n + 1, slug(text)));
                std::fs::write(&path, encode_png(&image))
                    .map_err(|e| format!("cannot write {}: {e}", path.display()))
            }
            Out::Animated { path, writer } => {
                if writer.is_none() {
                    let size = (image.width, image.height);
                    *writer = Some((start(path, size, self.frames)?, size));
                }
                let (w, size) = writer.as_mut().expect("made above");
                let data = fit(&image, *size);
                w.write_image_data(&data)
                    .map_err(|e| format!("cannot write {}: {e}", path.display()))
            }
        }
    }

    /// Ends the picture.
    pub(crate) fn finish(self) -> Result<(), String> {
        if let Out::Animated {
            path,
            writer: Some((w, _)),
        } = self.out
        {
            w.finish()
                .map_err(|e| format!("cannot write {}: {e}", path.display()))?;
        }
        Ok(())
    }
}

fn start(
    path: &Path,
    size: (u32, u32),
    frames: usize,
) -> Result<png::Writer<BufWriter<File>>, String> {
    let bad = |e: &dyn std::fmt::Display| format!("cannot write {}: {e}", path.display());
    let file = File::create(path).map_err(|e| bad(&e))?;
    let mut enc = png::Encoder::new(BufWriter::new(file), size.0, size.1);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.set_animated(frames as u32, 0).map_err(|e| bad(&e))?;
    enc.set_frame_delay(STEP_MS, 1000).map_err(|e| bad(&e))?;
    enc.write_header().map_err(|e| bad(&e))
}

/// The pixels of `image` on a transparent canvas of `size`, at its top left.
fn fit(image: &RgbaImage, size: (u32, u32)) -> Vec<u8> {
    if (image.width, image.height) == size {
        return image.data.clone();
    }
    let mut out = vec![0u8; size.0 as usize * size.1 as usize * 4];
    let w = image.width.min(size.0) as usize * 4;
    for y in 0..image.height.min(size.1) as usize {
        let from = y * image.width as usize * 4;
        let to = y * size.0 as usize * 4;
        out[to..to + w].copy_from_slice(&image.data[from..from + w]);
    }
    out
}

/// A step's text as a part of a file name: letters and digits, the rest a single `-`.
fn slug(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
        if out.len() >= 40 {
            break;
        }
    }
    let out = out.trim_end_matches('-').to_string();
    if out.is_empty() {
        "step".to_string()
    } else {
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_step_names_its_file() {
        assert_eq!(slug("press add"), "press-add");
        assert_eq!(slug("  expect  total text = \"3\""), "expect-total-text-3");
        assert_eq!(slug("#"), "step");
        assert!(slug(&"x".repeat(100)).len() <= 40);
    }

    #[test]
    fn a_frame_of_another_size_is_cut_or_padded_at_the_top_left() {
        let image = RgbaImage {
            width: 2,
            height: 2,
            data: vec![
                1, 1, 1, 255, 2, 2, 2, 255, //
                3, 3, 3, 255, 4, 4, 4, 255,
            ],
            space: Default::default(),
        };
        let bigger = fit(&image, (3, 2));
        assert_eq!(&bigger[..8], &[1, 1, 1, 255, 2, 2, 2, 255]);
        assert_eq!(&bigger[8..12], &[0, 0, 0, 0]);
        assert_eq!(&bigger[12..16], &[3, 3, 3, 255]);
        let smaller = fit(&image, (1, 1));
        assert_eq!(smaller, vec![1, 1, 1, 255]);
    }
}
