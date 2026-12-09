//! [`ShineFx`]: a band of light that sweeps across a line of text.

use weft::motion::{Motion, Transition};
use weft::{BlendMode, Color, Cx, El, Key, Repeat, Role, el, row};

use super::clock::fill_parent;
use crate::choice::Tone;
use crate::look::tone_ink;

/// Where the band runs for a line `wide` px across with a band `band` px wide: the mask is
/// `layer` px wide and starts `travel` px toward the start of where it rests. A pass begins
/// with the band well before the first letter and ends with it well past the last, so it
/// crosses the line in the middle of the pass, where it is fastest, and the slow ends are the
/// rest; the mask covers the line all the way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ShineRun {
    pub layer: f32,
    pub travel: f32,
    /// Where the middle of the band is in the mask, a share of its width.
    pub centre: f32,
    /// Half the band, a share of the mask's width.
    pub half: f32,
}

pub(crate) fn shine_run(wide: f32, band: f32) -> ShineRun {
    let wide = wide.max(1.0);
    let band = band.max(1.0);
    let rest = wide * 0.9;
    let layer = 2.0 * wide + band + rest;
    ShineRun {
        layer,
        travel: wide + band + rest,
        centre: (wide + band / 2.0 + rest / 2.0) / layer,
        half: band / 2.0 / layer,
    }
}

/// A line of text with a band of light that sweeps across it now and again (Once UI's
/// `ShineFx`): the letters rest in a muted colour, and a soft slanted band lights them to the
/// full one as it passes, with a brighter core. The band runs on the renderer's clock: the view
/// does not run for it. Set `playing(false)` while the line is out of view and the window can
/// sleep.
///
/// Under reduced motion it is still, in the full colour.
pub struct ShineFx {
    key: Key,
    text: String,
    period: f32,
    band: f32,
    font_size: Option<f32>,
    weight: Option<u16>,
    tone: Option<Tone>,
    base: Option<Color>,
    playing: bool,
}

impl ShineFx {
    /// Shines across `content`.
    pub fn new(key: impl Into<Key>, content: impl Into<String>) -> ShineFx {
        ShineFx {
            key: key.into(),
            text: content.into(),
            period: 3.2,
            band: 4.0,
            font_size: None,
            weight: None,
            tone: None,
            base: None,
            playing: true,
        }
    }

    /// Seconds from one pass to the next, the rest included (default `3.2`).
    pub fn speed(mut self, seconds: f32) -> Self {
        self.period = seconds.clamp(0.4, 30.0);
        self
    }

    /// How many letters wide the band is (default `4`).
    pub fn band(mut self, letters: f32) -> Self {
        self.band = letters.clamp(0.5, 40.0);
        self
    }

    /// The size of the letters in logical px (default the theme's `lg`).
    pub fn font_size(mut self, px: f32) -> Self {
        self.font_size = Some(px.max(8.0));
        self
    }

    /// The weight of the letters (default semibold).
    pub fn weight(mut self, weight: u16) -> Self {
        self.weight = Some(weight.clamp(100, 900));
        self
    }

    /// The colour of the light, from a tone (default the strongest text colour).
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = Some(tone);
        self
    }

    /// The colour the letters rest in (default the muted text colour).
    pub fn base(mut self, color: Color) -> Self {
        self.base = Some(color);
        self
    }

    /// Whether it plays (default `true`).
    pub fn playing(mut self, on: bool) -> Self {
        self.playing = on;
        self
    }

    /// Builds the line.
    pub fn build<S: 'static>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let sz = self.font_size.unwrap_or(t.text.lg.size);
        let weight = self.weight.unwrap_or(t.text.weight.semibold);
        let light = self
            .tone
            .map_or(t.colors.text_strong, |tone| tone_ink(t, tone));
        let base = self.base.unwrap_or(t.colors.text_muted);
        let k = self.key.as_str().to_owned();
        let glyphs = |color: Color| {
            weft::text(self.text.clone())
                .font_size(sz)
                .weight(weight)
                .color(color)
        };
        let out = row()
            .key(self.key.clone())
            .role(Role::Text)
            .label(self.text.clone());
        if !self.playing || cx.reduced_motion() {
            return out.child(glyphs(light));
        }
        // The view cannot measure the line, so the mask is made for the widest it can be: a
        // full em a letter (capitals, wide and CJK glyphs) at the text scale, and one more. The
        // mask covers it at every point of a pass, and the band always leaves it before it
        // rests; on a narrower line the band only crosses more of nothing.
        let em = sz * cx.text_scale().max(1.0);
        let wide = self.text.chars().count() as f32 * em + em;
        let run = shine_run(wide, self.band * sz * 0.8);
        let rtl = cx.direction() == Some(weft::Direction::Rtl);
        let at = |f: f32| if rtl { 1.0 - f } else { f };
        let (c, h) = (run.centre, run.half);
        let mut stops = [
            (0.0, 0.0),
            (c - h, 0.0),
            (c - h * 0.5, 0.4),
            (c, 1.0),
            (c + h * 0.5, 0.4),
            (c + h, 0.0),
            (1.0, 0.0),
        ]
        .map(|(f, a)| (at(f), Color::WHITE.with_alpha(a)));
        if rtl {
            stops.reverse();
        }
        let mask = el()
            .key(format!("{k}:band"))
            .absolute()
            .top(0.0)
            .bottom(0.0)
            .w(run.layer)
            .linear_gradient(if rtl { 80.0 } else { 100.0 }, stops)
            .blend(BlendMode::DestinationIn)
            .enter(
                Transition::new(Motion::ease_in_out(self.period).repeat(Repeat::Forever, false))
                    .offset(if rtl { run.travel } else { -run.travel }, 0.0),
            );
        let mask = if rtl { mask.right(0.0) } else { mask.left(0.0) };
        // The lit line in a layer of its own (an opacity a hair under one makes it), so that
        // the band takes away from it alone and not from what is behind the line.
        let lit = fill_parent()
            .key(format!("{k}:lit"))
            .clip()
            .opacity(0.999)
            .child(glyphs(light))
            .child(mask);
        out.child(el().child(glyphs(base)).child(lit))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mask_covers_the_line_all_the_way_and_the_band_starts_and_ends_off_it() {
        let (wide, band) = (300.0, 40.0);
        let r = shine_run(wide, band);
        // At rest the mask starts at the line's start; at the start of a pass, `travel` before.
        for shift in [0.0, -r.travel] {
            assert!(shift <= 0.0 && shift + r.layer >= wide, "covers the line");
            let middle = shift + r.centre * r.layer;
            let half = r.half * r.layer;
            assert!(
                middle + half <= 0.0 + 1e-3 || middle - half >= wide - 1e-3,
                "the band is off the line"
            );
        }
        assert!(r.centre > r.half && r.centre + r.half < 1.0);
    }
}
