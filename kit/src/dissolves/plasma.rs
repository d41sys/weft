//! [`PlasmaBar`]: a bar of flowing colour that glows.

use std::sync::LazyLock;

use weft::{Align, Builtin, Color, ColorExt, Cx, El, Key, Role, Shader, icon, row, shader, text};

use super::rgb;
use crate::look::scaled;

/// The colours a [`PlasmaBar`] flows in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PlasmaKind {
    /// Pale fire with coral through it.
    #[default]
    Ember,
    /// Green light with violet through it.
    Aurora,
    /// Clear water with deep blue through it.
    Ocean,
    /// Violet with hot pink through it.
    Ultraviolet,
    /// Ice with a cold blue through it.
    Ice,
    /// Lime with teal through it.
    Acid,
    /// Pink with orange through it.
    Sunset,
    /// Silver with slate through it.
    Mercury,
}

impl PlasmaKind {
    /// Every kind, in the order a chooser shows them.
    pub const ALL: [PlasmaKind; 8] = [
        PlasmaKind::Ember,
        PlasmaKind::Aurora,
        PlasmaKind::Ocean,
        PlasmaKind::Ultraviolet,
        PlasmaKind::Ice,
        PlasmaKind::Acid,
        PlasmaKind::Sunset,
        PlasmaKind::Mercury,
    ];

    /// What most of it is, what flows through it, and its glow.
    pub fn colors(self) -> [Color; 3] {
        let [a, b, c] = match self {
            PlasmaKind::Ember => [0xff_f2_9a, 0xff_82_74, 0xff_9a_4a],
            PlasmaKind::Aurora => [0x8c_f5_c4, 0x8a_6c_f0, 0x46_d8_a4],
            PlasmaKind::Ocean => [0x86_e3_f7, 0x2f_6f_e8, 0x3a_9c_f2],
            PlasmaKind::Ultraviolet => [0xc0_9a_ff, 0xff_5c_b8, 0x9a_5c_ff],
            PlasmaKind::Ice => [0xe6_f7_ff, 0x8c_b8_f0, 0xa4_d4_fa],
            PlasmaKind::Acid => [0xdc_f9_6c, 0x2f_c4_92, 0x9c_e4_3c],
            PlasmaKind::Sunset => [0xff_a8_c8, 0xff_84_3c, 0xff_6c_8c],
            PlasmaKind::Mercury => [0xe8_ea_f0, 0x7c_88_9c, 0xb0_b8_c8],
        };
        [Color::hex(a), Color::hex(b), Color::hex(c)]
    }
}

static PLASMA: LazyLock<Shader> = LazyLock::new(|| {
    Shader::picture(concat!(
        include_str!("noise.wgsl"),
        include_str!("plasma.wgsl")
    ))
    .expect("the kit's shader is right")
});

/// A bar of flowing colour with sparks in it and a glow round it, and a few words on a dark
/// plate in its middle: something at full power, a level, a thing that is live. It runs on the
/// renderer's clock, so the view does not run while it moves, and it stands still under
/// reduced motion. The glow is drawn round the bar and takes no room in the layout.
pub struct PlasmaBar {
    key: Key,
    label: String,
    colors: [Color; 3],
    height: f32,
    glow: f32,
    sparks: f32,
    seed: u32,
    value: Option<f32>,
    glyph: Option<Builtin>,
    words: Option<String>,
    detail: Option<String>,
    playing: bool,
}

impl PlasmaBar {
    /// A bar that tools hear as `label`.
    pub fn new(key: impl Into<Key>, label: impl Into<String>, kind: PlasmaKind) -> PlasmaBar {
        PlasmaBar {
            key: key.into(),
            label: label.into(),
            colors: kind.colors(),
            height: 22.0,
            glow: 14.0,
            sparks: 1.0,
            seed: 0,
            value: None,
            glyph: None,
            words: None,
            detail: None,
            playing: true,
        }
    }

    /// Colours of your own: what most of it is, what flows through it, and its glow.
    pub fn colors(mut self, colors: [Color; 3]) -> Self {
        self.colors = colors;
        self
    }

    /// The height, px (22). With words on it, it is as high as they need.
    pub fn height(mut self, px: f32) -> Self {
        if px.is_finite() {
            self.height = px.clamp(2.0, 400.0);
        }
        self
    }

    /// How far the glow reaches, px (14); 0 for none.
    pub fn glow(mut self, px: f32) -> Self {
        if px.is_finite() {
            self.glow = px.clamp(0.0, 80.0);
        }
        self
    }

    /// How many sparks: 1 by default, 0 for none.
    pub fn sparks(mut self, much: f32) -> Self {
        if much.is_finite() {
            self.sparks = much.clamp(0.0, 3.0);
        }
        self
    }

    /// Another flow in the same colours, for bars that stand side by side.
    pub fn seed(mut self, seed: u32) -> Self {
        self.seed = seed;
        self
    }

    /// How much of it is lit, 0 to 1, for a level or progress; all of it by default.
    pub fn value(mut self, share: f32) -> Self {
        self.value = Some(if share.is_finite() {
            share.clamp(0.0, 1.0)
        } else {
            0.0
        });
        self
    }

    /// A picture before the words on the plate.
    pub fn icon(mut self, glyph: Builtin) -> Self {
        self.glyph = Some(glyph);
        self
    }

    /// The words on the plate.
    pub fn words(mut self, words: impl Into<String>) -> Self {
        self.words = Some(words.into());
        self
    }

    /// Quieter words after them.
    pub fn detail(mut self, words: impl Into<String>) -> Self {
        self.detail = Some(words.into());
        self
    }

    /// Whether it moves. Stop it while it is out of sight.
    pub fn playing(mut self, on: bool) -> Self {
        self.playing = on;
        self
    }

    /// Builds it as wide as its parent.
    pub fn build<S: 'static>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let plated = self.glyph.is_some() || self.words.is_some() || self.detail.is_some();
        let high = if plated {
            self.height.max(t.text.xs.line + 6.0)
        } else {
            self.height
        };
        let mut values = Vec::with_capacity(14);
        for (color, more) in self.colors.into_iter().zip([
            self.glow,
            self.value.unwrap_or(1.0),
            (self.seed % 997) as f32,
        ]) {
            values.extend(rgb(color));
            values.push(more);
        }
        values.extend([self.sparks, high * 0.5]);
        let picture = shader(&PLASMA)
            .key(format!("{}:picture", self.key))
            .role(Role::Generic)
            .absolute()
            .left(-self.glow)
            .right(-self.glow)
            .top(-self.glow)
            .bottom(-self.glow)
            .shader_values(values)
            .shader_plays(self.playing)
            .ignore_pointer()
            .a11y_hidden(true);
        let mut out = row()
            .key(self.key.clone())
            .label(self.label)
            .w_full()
            .h(high)
            .center()
            .child(picture);
        out = match self.value {
            Some(share) => out
                .role(Role::ProgressBar)
                .range(f64::from(share) * 100.0, 0.0, 100.0, 1.0)
                .value_text(cx.percent(f64::from(share), 0)),
            None => out.role(Role::Group),
        };
        if !plated {
            return out;
        }
        let ink = |strong: bool| Color::WHITE.with_alpha(if strong { 1.0 } else { 0.86 });
        let mut plate = row()
            .key(format!("{}:plate", self.key))
            .h(high - 4.0)
            .align(Align::Center)
            .gap(5.0)
            .pad_xy(scaled(t, 7.0), 0.0)
            .min_w(0.0)
            .shrink(1.0)
            .radius((high - 4.0) * 0.5)
            .fill(Color::BLACK.with_alpha(0.66));
        if let Some(glyph) = self.glyph {
            plate = plate.child(
                icon(glyph)
                    .size(scaled(t, 12.0))
                    .color(self.colors[0])
                    .el()
                    .shrink(0.0),
            );
        }
        if let Some(words) = self.words {
            plate = plate.child(
                text(words)
                    .font_size(t.text.xs.size)
                    .weight(t.text.weight.semibold)
                    .color(ink(true))
                    .wrap(false),
            );
        }
        if let Some(detail) = self.detail {
            plate = plate.child(
                text(detail)
                    .font_size(t.text.xs.size)
                    .color(ink(false))
                    .max_lines(1)
                    .min_w(0.0),
            );
        }
        out.child(plate)
    }
}
