//! [`FitText`]: the largest size at which a text fits its box.

use weft::{Cx, El, Key, TextAlign, text};

use super::face::{Face, face_options};

/// The largest size from `min` to `max`, to half a px, that `fits` says yes to, for a `fits`
/// that says yes to every size below one it says yes to; `min` when none does.
pub fn fit_size(min: f32, max: f32, fits: impl Fn(f32) -> bool) -> f32 {
    let min = if min.is_finite() {
        min.clamp(1.0, 2000.0)
    } else {
        1.0
    };
    let max = if max.is_finite() {
        max.clamp(min, 2000.0)
    } else {
        min
    };
    if fits(max) {
        return max;
    }
    let (mut lo, mut hi) = (min, max);
    while hi - lo > 0.5 {
        let mid = (lo + hi) / 2.0;
        if fits(mid) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    lo.floor().max(min)
}

/// A heading as large as its box allows: the largest size at which the text fits `width` px in
/// [`FitText::lines`] lines (and [`FitText::height`]), with no word broken. At the smallest
/// size a text that still does not fit ends in "…"; assistive tools read all of it.
pub struct FitText {
    key: Key,
    text: String,
    width: f32,
    height: Option<f32>,
    lines: u32,
    range: (f32, f32),
    align: TextAlign,
    face: Face,
}

impl FitText {
    /// Fits `text` to `width` px.
    pub fn new(key: impl Into<Key>, text: impl Into<String>, width: f32) -> FitText {
        FitText {
            key: key.into(),
            text: text.into(),
            width: if width.is_finite() {
                width.clamp(0.0, 8000.0)
            } else {
                0.0
            },
            height: None,
            lines: 1,
            range: (10.0, 160.0),
            align: TextAlign::Start,
            face: Face::default(),
        }
    }

    face_options!(no_size);

    /// The most lines it may break into (default 1).
    pub fn lines(mut self, lines: u32) -> Self {
        self.lines = lines.clamp(1, 100);
        self
    }

    /// The most height it may take, px.
    pub fn height(mut self, px: f32) -> Self {
        if px.is_finite() {
            self.height = Some(px.max(0.0));
        }
        self
    }

    /// The smallest and largest size (default 10 to 160 px).
    pub fn range(mut self, min: f32, max: f32) -> Self {
        self.range = (min, max);
        self
    }

    /// Where the lines sit in the width.
    pub fn align(mut self, align: TextAlign) -> Self {
        self.align = align;
        self
    }

    /// The size it is set in.
    pub fn size(&self, cx: &Cx) -> f32 {
        let ink = self.face.ink(cx, 0.0);
        fit_size(self.range.0, self.range.1, |size| {
            let measure = |s: &str, width| cx.measure_text(s, size, ink.weight, ink.family, width);
            let all = measure(&self.text, Some(self.width));
            all.lines <= self.lines as usize
                && all.width <= self.width + 0.5
                && self.height.is_none_or(|h| all.height <= h)
                && self
                    .text
                    .split_whitespace()
                    .all(|word| measure(word, None).width <= self.width)
        })
    }

    /// Builds the text.
    pub fn build<S: 'static>(self, cx: &Cx) -> El<S> {
        let ink = self.face.ink(cx, self.size(cx));
        text(self.text.clone())
            .key(self.key)
            .font_size(ink.size)
            .weight(ink.weight)
            .color(ink.color)
            .family(ink.family)
            .w(self.width)
            .max_lines(self.lines)
            .text_align(self.align)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_largest_size_that_fits_is_found() {
        assert_eq!(fit_size(10.0, 100.0, |s| s <= 200.0), 100.0);
        let found = fit_size(10.0, 100.0, |s| s <= 41.3);
        assert!((40.0..=41.3).contains(&found), "{found}");
        assert_eq!(fit_size(10.0, 100.0, |_| false), 10.0);
        assert_eq!(fit_size(f32::NAN, f32::NAN, |_| true), 1.0);
    }
}
