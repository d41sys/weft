//! The main colours of a picture: taken from its pixels, and shown in their shares.

use std::rc::Rc;

use weft::{
    Act, Align, Color, Cx, El, ImageFit, Key, Picture, Role, col, el, image, row, text, wrap_row,
};

use super::swatches::hex_of;
use crate::look::{Handler, Press, Pressing, hover, pressable, scaled};

/// A main colour and the share of the picture it stands for, 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MainColor {
    /// The colour, opaque.
    pub color: Color,
    /// The share of the looked-at pixels near it.
    pub share: f32,
}

/// The most pixels looked at: a larger picture is sampled evenly.
const SAMPLES: usize = 16_384;
/// The most colours taken.
const MOST: usize = 16;

/// How far the pixels of a group differ on their widest channel, and which channel that is.
fn spread(group: &[[u8; 3]]) -> (u8, usize) {
    (0..3)
        .map(|ch| {
            let low = group.iter().map(|p| p[ch]).min().unwrap_or(0);
            let high = group.iter().map(|p| p[ch]).max().unwrap_or(0);
            (high - low, ch)
        })
        .max()
        .unwrap_or((0, 0))
}

/// Up to `count` (at most 16) main colours of the straight-alpha RGBA8 pixels in `rgba`, the
/// commonest first, by median cut. Pixels under half opaque are left out, and no more than
/// 16 384 of them are looked at, however large the picture. A trailing part of a pixel is
/// ignored.
pub fn main_colors(rgba: &[u8], count: usize) -> Vec<MainColor> {
    let step = (rgba.len() / 4).div_ceil(SAMPLES).max(1);
    let mut pixels: Vec<[u8; 3]> = rgba
        .chunks_exact(4)
        .step_by(step)
        .filter(|p| p[3] >= 128)
        .map(|p| [p[0], p[1], p[2]])
        .collect();
    let count = count.min(MOST);
    if pixels.is_empty() || count == 0 {
        return Vec::new();
    }
    let total = pixels.len();
    let mut groups = vec![(0, total)];
    while groups.len() < count {
        // Cut the group that spreads furthest over the most pixels.
        let widest = groups
            .iter()
            .enumerate()
            .map(|(i, &(from, to))| {
                let (range, ch) = spread(&pixels[from..to]);
                (usize::from(range) * (to - from), i, ch)
            })
            .max();
        let Some((weight, i, ch)) = widest else { break };
        if weight == 0 {
            break;
        }
        let (from, to) = groups[i];
        let group = &mut pixels[from..to];
        group.sort_unstable_by_key(|p| p[ch]);
        // The cut goes where the value changes, at the change nearest the median.
        let mid = group.len() / 2;
        let value = group[mid][ch];
        let before = group.partition_point(|p| p[ch] < value);
        let after = group.partition_point(|p| p[ch] <= value);
        let cut = if before == 0 || (after < group.len() && after - mid < mid - before) {
            after
        } else {
            before
        };
        groups[i] = (from, from + cut);
        groups.push((from + cut, to));
    }
    let mut out: Vec<MainColor> = groups
        .into_iter()
        .map(|(from, to)| {
            let group = &pixels[from..to];
            let mean = |ch: usize| {
                let sum: u64 = group.iter().map(|p| u64::from(p[ch])).sum();
                ((sum as f64 / group.len() as f64).round()) as u8
            };
            MainColor {
                color: Color::rgba8(mean(0), mean(1), mean(2), 255),
                share: group.len() as f32 / total as f32,
            }
        })
        .collect();
    out.sort_by(|a, b| b.share.total_cmp(&a.share));
    out
}

/// A picture's main colours as a bar of their shares and a row of chips; a press on a chip
/// copies its hex. Take the colours once, with [`main_colors`], and keep them.
pub struct ImagePalette<S> {
    key: Key,
    label: String,
    colors: Vec<MainColor>,
    picture: Option<(Picture, String)>,
    on_copy: Option<Handler<S, String>>,
}

impl<S: 'static> ImagePalette<S> {
    /// A palette named `label` of `colors`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        colors: impl IntoIterator<Item = MainColor>,
    ) -> ImagePalette<S> {
        ImagePalette {
            key: key.into(),
            label: label.into(),
            colors: colors.into_iter().take(MOST).collect(),
            picture: None,
            on_copy: None,
        }
    }

    /// The picture the colours are from, shown above them, and what it is of.
    pub fn picture(mut self, picture: &Picture, about: impl Into<String>) -> Self {
        self.picture = Some((picture.clone(), about.into()));
        self
    }

    /// Told the hex after it was copied.
    pub fn on_copy(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_copy = Some(Rc::new(f));
        self
    }

    /// The element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let share = |v: f32| {
            if v.is_finite() {
                v.clamp(0.0, 1.0)
            } else {
                0.0
            }
        };
        let bar = row()
            .h(scaled(t, 12.0))
            .radius(t.radii.pill)
            .clip()
            .a11y_hidden(true)
            .children(self.colors.iter().map(|m| {
                el().grow(share(m.share).max(0.01))
                    .w(0.0)
                    .h_full()
                    .fill(m.color)
            }));
        let chips = self.colors.iter().enumerate().map(|(i, m)| {
            let hex = hex_of(m.color);
            let percent = format!("{:.0}%", share(m.share) * 100.0);
            let chip = row()
                .key(format!("{}:{i}", self.key))
                .role(Role::Button)
                .press(t, Press::Standard)
                .label(format!("{hex}, {percent}"))
                .align(Align::Center)
                .gap(t.spacing.s2)
                .pad(t.spacing.s1)
                .pad_end(t.spacing.s2)
                .radius(t.radii.small + t.spacing.s1)
                .hover_fill(hover(t))
                .child(
                    el().size(24.0, 24.0)
                        .radius(t.radii.small)
                        .fill(m.color)
                        .border(1.0, c.line),
                )
                .child(
                    col()
                        .a11y_hidden(true)
                        .child(
                            text(hex.clone())
                                .tabular_nums()
                                .font_size(t.text.sm.size)
                                .color(c.text_strong),
                        )
                        .child(
                            text(percent)
                                .tabular_nums()
                                .font_size(t.text.xs.size)
                                .color(c.text_muted),
                        ),
                );
            let copied = self.on_copy.clone();
            pressable(t, chip, false).on_press_with(move |s, a| {
                a.copy(hex.clone());
                if let Some(f) = &copied {
                    f(s, a, hex.clone());
                }
            })
        });
        let mut out = col()
            .key(self.key.clone())
            .role(Role::Group)
            .label(self.label)
            .min_w(200.0)
            .gap(t.spacing.s3);
        if let Some((picture, about)) = &self.picture {
            out = out.child(
                image(picture)
                    .label(about.clone())
                    .fit(ImageFit::Cover)
                    .w_full()
                    .h(scaled(t, 160.0))
                    .radius(t.radii.medium),
            );
        }
        out.child(bar).child(
            wrap_row()
                .gap(t.spacing.s2)
                .line_gap(t.spacing.s2)
                .children(chips),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::main_colors;

    fn pixels(runs: &[([u8; 4], usize)]) -> Vec<u8> {
        runs.iter()
            .flat_map(|&(p, n)| std::iter::repeat_n(p, n).flatten())
            .collect()
    }

    #[test]
    fn the_commonest_colour_comes_first_and_clear_pixels_do_not_count() {
        let p = pixels(&[
            ([200, 0, 0, 255], 300),
            ([0, 0, 200, 255], 100),
            ([0, 255, 0, 0], 900),
        ]);
        let got = main_colors(&p, 5);
        assert_eq!(got.len(), 2);
        assert_eq!(got[0].share, 0.75);
        assert_eq!(got[0].color.r, 200.0 / 255.0);
    }

    #[test]
    fn no_pixels_give_no_colours_and_a_huge_picture_is_sampled() {
        assert!(main_colors(&[], 5).is_empty());
        assert!(main_colors(&[1, 2, 3], 5).is_empty());
        let p = pixels(&[([9, 9, 9, 255], 200_000)]);
        assert_eq!(main_colors(&p, usize::MAX).len(), 1);
    }
}
