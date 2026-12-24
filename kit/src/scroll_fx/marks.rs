//! Marks a box carries: [`BorderBeam`], [`Watermark`] and [`CornerRibbon`].

use std::sync::LazyLock;

use weft::{ColorExt, Cx, Direction, El, Key, Role, Shader, col, el, row, shader, text};

use crate::choice::Tone;
use crate::look::{ink_on_fill, scaled, solid_danger_fill, text_scale, tone_color};
use crate::scroll_fx::{finite, length};

/// How a [`BorderBeam`] lights its border.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BeamStyle {
    /// A light with a tail that goes round the border.
    #[default]
    Beam,
    /// The whole border glows, two colours turning slowly round it.
    Glow,
}

static BEAM_SHADER: LazyLock<Shader> = LazyLock::new(|| {
    Shader::picture(include_str!("beam.wgsl")).expect("the kit's shader is right")
});

/// A box whose border is lit: a light that runs round it, or a glow. It runs on the renderer's
/// clock, so the view does not run while it moves, and it stands still under reduced motion.
/// It says nothing: use it to draw the eye to what the words inside already say.
pub struct BorderBeam<S> {
    key: Key,
    content: El<S>,
    style: BeamStyle,
    tone: Tone,
    width: f32,
    radius: Option<f32>,
    period: f32,
    playing: bool,
}

impl<S: 'static> BorderBeam<S> {
    /// `content` in a lit border.
    pub fn new(key: impl Into<Key>, content: El<S>) -> Self {
        BorderBeam {
            key: key.into(),
            content,
            style: BeamStyle::default(),
            tone: Tone::Accent,
            width: 1.5,
            radius: None,
            period: 4.0,
            playing: true,
        }
    }

    /// How the border is lit.
    pub fn style(mut self, style: BeamStyle) -> Self {
        self.style = style;
        self
    }

    /// The colour of the light.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// The width of the lit line, px (1.5).
    pub fn width(mut self, px: f32) -> Self {
        self.width = length(px).clamp(1.0, 12.0);
        self
    }

    /// The radius of the corners, px (the theme's large radius).
    pub fn radius(mut self, px: f32) -> Self {
        self.radius = Some(length(px));
        self
    }

    /// Seconds to go once round (4).
    pub fn period(mut self, seconds: f32) -> Self {
        self.period = finite(seconds).clamp(0.5, 60.0);
        self
    }

    /// Whether it moves. Stop it while out of sight or once the eye has been drawn.
    pub fn playing(mut self, on: bool) -> Self {
        self.playing = on;
        self
    }

    /// Builds it.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let radius = self.radius.unwrap_or(t.radii.large);
        let light = self.light(cx, radius);
        col()
            .key(self.key)
            .radius(radius)
            .fill(t.colors.raised)
            .border(1.0, t.colors.line)
            .child(self.content)
            .child(light)
    }

    /// The light alone, over a box with a line of one pixel and corners of `radius`.
    fn light(&self, cx: &Cx, radius: f32) -> El<S> {
        let t = cx.theme();
        let ink = tone_color(t, self.tone);
        let other = ink.mix(t.colors.success, 0.7);
        let glow = if self.style == BeamStyle::Glow {
            1.0
        } else {
            0.0
        };
        // A still beam would be a dash on one side; standing, the whole border is lit.
        let still = if cx.reduced_motion() || !self.playing {
            1.0
        } else {
            0.0
        };
        shader(&BEAM_SHADER)
            .shader_values([
                ink.r,
                ink.g,
                ink.b,
                radius,
                other.r,
                other.g,
                other.b,
                self.width,
                self.period,
                glow,
                still,
            ])
            .shader_plays(self.playing)
            .absolute()
            .left(-1.0)
            .top(-1.0)
            .right(-1.0)
            .bottom(-1.0)
            .ignore_pointer()
            .a11y_hidden(true)
    }
}

/// The light of a [`BorderBeam`] of `tone` that runs round a box the caller draws, with a line
/// of one pixel and corners of `radius`.
pub(crate) fn beam_light<S: 'static>(cx: &Cx, tone: Tone, radius: f32, playing: bool) -> El<S> {
    BorderBeam::new("", el())
        .tone(tone)
        .playing(playing)
        .light(cx, radius)
}

/// Words laid faintly across the whole of a box, again and again: "Draft", a reader's address.
pub struct Watermark<S> {
    key: Key,
    words: String,
    content: El<S>,
    strength: f32,
    angle: f32,
}

impl<S: 'static> Watermark<S> {
    /// `content` marked with `words`. Presses go through the mark.
    pub fn new(key: impl Into<Key>, words: impl Into<String>, content: El<S>) -> Self {
        Watermark {
            key: key.into(),
            words: words.into(),
            content,
            strength: 0.09,
            angle: -24.0,
        }
    }

    /// How dark the words are, 0 to 1 (0.09).
    pub fn strength(mut self, share: f32) -> Self {
        self.strength = finite(share).clamp(0.0, 1.0);
        self
    }

    /// The angle of the lines, degrees clockwise (-24).
    pub fn angle(mut self, degrees: f32) -> Self {
        self.angle = finite(degrees).clamp(-90.0, 90.0);
        self
    }

    /// Builds it.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let gap = scaled(t, 48.0);
        let mut field = col()
            .absolute()
            .left(-600.0)
            .top(-600.0)
            .right(-600.0)
            .bottom(-600.0)
            .center()
            .gap(gap)
            .rotate(self.angle)
            .opacity(self.strength);
        if !self.words.is_empty() {
            for line in 0..24 {
                let mut words = row()
                    .shrink(0.0)
                    .gap(gap)
                    .translate(if line % 2 == 0 { 0.0 } else { gap }, 0.0);
                for _ in 0..10 {
                    words = words.child(
                        text(self.words.clone())
                            .max_lines(1)
                            .font_size(t.text.md.size)
                            .weight(t.text.weight.bold)
                            .color(t.colors.text_strong),
                    );
                }
                field = field.child(words);
            }
        }
        el().key(self.key)
            .clip()
            .describe(self.words)
            .child(self.content)
            .child(
                el().absolute()
                    .left(0.0)
                    .top(0.0)
                    .right(0.0)
                    .bottom(0.0)
                    .clip()
                    .ignore_pointer()
                    .a11y_hidden(true)
                    .child(field),
            )
    }
}

/// Which top corner a [`CornerRibbon`] crosses.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RibbonCorner {
    /// The corner where a line starts: the left one, or the right one right to left.
    Start,
    /// The corner where a line ends.
    #[default]
    End,
}

/// A band across a top corner of a box with a short word in it: "New", "Sold".
pub struct CornerRibbon<S> {
    key: Key,
    words: String,
    content: El<S>,
    tone: Tone,
    corner: RibbonCorner,
    radius: Option<f32>,
}

impl<S: 'static> CornerRibbon<S> {
    /// `content` with `words` across a corner of it.
    pub fn new(key: impl Into<Key>, words: impl Into<String>, content: El<S>) -> Self {
        CornerRibbon {
            key: key.into(),
            words: words.into(),
            content,
            tone: Tone::Accent,
            corner: RibbonCorner::default(),
            radius: None,
        }
    }

    /// The colour of the band.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// The corner it crosses.
    pub fn corner(mut self, corner: RibbonCorner) -> Self {
        self.corner = corner;
        self
    }

    /// The radius of the box's corners, px (the theme's large radius).
    pub fn radius(mut self, px: f32) -> Self {
        self.radius = Some(length(px));
        self
    }

    /// Builds it.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let fill = match self.tone {
            Tone::Danger => solid_danger_fill(t),
            tone => tone_color(t, tone),
        };
        // The square of the corner, and the band across it: its middle is 30 px from each
        // edge.
        // The band grows with the text only so far: at twice the size it would hide the card.
        let grow = text_scale(t).min(1.5);
        let (side, length, height) = (96.0 * grow, 136.0 * grow, 22.0 * grow);
        let middle = 30.0 * grow;
        let rtl = cx.direction() == Some(Direction::Rtl);
        let left = (self.corner == RibbonCorner::Start) != rtl;
        let band = row()
            .absolute()
            .top(middle - height * 0.5)
            .w(length)
            .h(height)
            .center()
            .fill(fill)
            .rotate(if left { -45.0 } else { 45.0 })
            .child(
                text(self.words)
                    .max_lines(1)
                    .font_size(t.text.xs.size * grow / text_scale(t))
                    .weight(t.text.weight.bold)
                    .color(ink_on_fill(fill))
                    .role(Role::Text),
            );
        let band = if left {
            band.left(middle - length * 0.5)
        } else {
            band.right(middle - length * 0.5)
        };
        let square = el().absolute().top(0.0).size(side, side).ignore_pointer();
        let square = if left {
            square.left(0.0)
        } else {
            square.right(0.0)
        };
        col()
            .key(self.key)
            .radius(self.radius.unwrap_or(t.radii.large))
            .clip()
            .child(self.content)
            .child(square.child(band))
    }
}
