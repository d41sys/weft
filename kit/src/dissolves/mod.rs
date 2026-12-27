//! Ways for an element to come apart and together, and backgrounds that live, drawn by shaders.
//!
//! [`Dissolve`] takes an element away with a shader and brings it back, [`PictureFx`] looks at an
//! element through one, and [`LiveBackdrop`] and [`LetterBackdrop`] fill a box behind an app's own
//! content. All of them run on the renderer's clock: the view does not run while they move, they
//! are held while out of sight, and under reduced motion a dissolve is a fade and a backdrop
//! stands still.

mod plasma;

pub use plasma::{PlasmaBar, PlasmaKind};

use std::sync::OnceLock;

use weft::motion::Motion;
use weft::{Color, ColorExt, Cx, El, Key, Role, Shader, Theme, Transition, col, el, shader};

/// The kit's own shader `source` after the randomness they share, made once.
fn made(slot: &'static OnceLock<Shader>, make: impl FnOnce() -> Shader) -> &'static Shader {
    slot.get_or_init(make)
}

fn rgb(c: Color) -> [f32; 3] {
    [c.r, c.g, c.b]
}

// ---------------------------------------------------------------------------
// Dissolve
// ---------------------------------------------------------------------------

/// How a [`Dissolve`] comes apart.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DissolveWay {
    /// Grains that the wind takes from one side to the other.
    #[default]
    Dust,
    /// Blocks that shrink away, near ones first.
    Pixels,
    /// A soft edge that passes over.
    Wipe,
    /// A circle that closes on a point.
    Iris,
    /// Grains thrown out from a point.
    Burst,
    /// A ring of water that takes it along.
    Ripple,
    /// It runs down in columns.
    Melt,
    /// Slats that turn away one after another.
    Blinds,
    /// Pieces of broken glass that turn as they shrink.
    Shards,
    /// It burns away along a ragged, glowing edge.
    Ember,
    /// Bands that jump aside as the colours part.
    Glitch,
    /// It is wound up into a point.
    Swirl,
    /// An old screen: a line, a dot, nothing.
    ScreenOff,
    /// Dots that shrink from one side.
    Halftone,
    /// It dries up from a point outward.
    Ink,
    /// Every other row leaves to the other side.
    Weave,
}

impl DissolveWay {
    /// Every one, in the order of the list.
    pub const ALL: [DissolveWay; 16] = [
        DissolveWay::Dust,
        DissolveWay::Pixels,
        DissolveWay::Wipe,
        DissolveWay::Iris,
        DissolveWay::Burst,
        DissolveWay::Ripple,
        DissolveWay::Melt,
        DissolveWay::Blinds,
        DissolveWay::Shards,
        DissolveWay::Ember,
        DissolveWay::Glitch,
        DissolveWay::Swirl,
        DissolveWay::ScreenOff,
        DissolveWay::Halftone,
        DissolveWay::Ink,
        DissolveWay::Weave,
    ];
}

pub(crate) fn dissolver() -> &'static Shader {
    static SLOT: OnceLock<Shader> = OnceLock::new();
    made(&SLOT, || {
        Shader::effect(concat!(
            include_str!("noise.wgsl"),
            include_str!("dissolve.wgsl")
        ))
        .expect("the kit's own shader")
    })
}

/// Something that comes apart when it goes and together when it comes: a card that is deleted, a
/// message that turns to dust, a step that burns away. It is there while `shown` is true; when
/// that turns false its place in the layout closes at once and its picture comes apart where it
/// was. What it holds is an ordinary element until then and costs nothing more.
pub struct Dissolve<S> {
    key: Key,
    shown: bool,
    child: El<S>,
    way: DissolveWay,
    from: (f32, f32),
    grain: f32,
    seed: f32,
    seconds: f32,
    glow: Option<Color>,
    comes: bool,
}

impl<S: 'static> Dissolve<S> {
    /// `child`, there while `shown`.
    pub fn new(key: impl Into<Key>, shown: bool, child: El<S>) -> Dissolve<S> {
        Dissolve {
            key: key.into(),
            shown,
            child,
            way: DissolveWay::default(),
            from: (0.5, 0.5),
            grain: 2.0,
            seed: 0.0,
            seconds: 0.7,
            glow: None,
            comes: false,
        }
    }

    /// How it comes apart, dust by default.
    pub fn way(mut self, way: DissolveWay) -> Self {
        self.way = way;
        self
    }

    /// Where it starts, 0 to 1 across and down, the middle by default: the place that was
    /// pressed. A way that passes from side to side starts from the nearer one.
    pub fn from(mut self, x: f32, y: f32) -> Self {
        let unit = |v: f32| {
            if v.is_finite() {
                v.clamp(0.0, 1.0)
            } else {
                0.5
            }
        };
        self.from = (unit(x), unit(y));
        self
    }

    /// The size of a grain in px, 2 by default; blocks and pieces are some times as large.
    pub fn grain(mut self, px: f32) -> Self {
        self.grain = if px.is_finite() {
            px.clamp(1.0, 32.0)
        } else {
            2.0
        };
        self
    }

    /// Another number breaks it into other pieces.
    pub fn seed(mut self, seed: u32) -> Self {
        self.seed = (seed % 997) as f32;
        self
    }

    /// How long it takes, 0.7 s by default. The app is not held up: the layout closes at once.
    pub fn seconds(mut self, seconds: f32) -> Self {
        self.seconds = if seconds.is_finite() {
            seconds.clamp(0.1, 4.0)
        } else {
            0.7
        };
        self
    }

    /// The colour of what glows as it goes, the warning colour of the theme by default.
    pub fn glow(mut self, color: Color) -> Self {
        self.glow = Some(color);
        self
    }

    /// It comes together the same way, backwards, when it is shown again. Without this it is
    /// simply there.
    pub fn comes(mut self) -> Self {
        self.comes = true;
        self
    }

    /// Builds the element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let glow = rgb(self.glow.unwrap_or(cx.theme().colors.warning));
        let there = self.shown.then(|| {
            let gone = Transition::new(Motion::linear(self.seconds)).effect(1.0);
            let part = col()
                .key(format!("{}:part", self.key))
                .child(self.child)
                .effect(dissolver())
                .effect_only_away()
                .effect_reach(64.0)
                .shader_values([
                    self.way as u8 as f32,
                    self.from.0,
                    self.from.1,
                    self.grain,
                    self.seed,
                    glow[0],
                    glow[1],
                    glow[2],
                ])
                .exit(gone);
            if self.comes { part.enter(gone) } else { part }
        });
        col().key(self.key).children(there)
    }
}

// ---------------------------------------------------------------------------
// PictureFx
// ---------------------------------------------------------------------------

/// What a [`PictureFx`] makes of what it holds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PictureLook {
    /// Squares of one colour.
    #[default]
    Pixels,
    /// Dots of ink on paper.
    Halftone,
    /// Two colours in a fixed pattern of squares.
    Dither,
    /// The colours part towards the edges.
    Split,
    /// The lines and the bulge of an old screen.
    Tube,
    /// From one colour to another by how light it is.
    Duotone,
    /// A few flat colours.
    Poster,
    /// Only the edges, drawn in ink.
    Lines,
    /// Seen through ribbed glass.
    Ribbed,
    /// It sways as if under water.
    Water,
}

impl PictureLook {
    /// Every one, in the order of the list.
    pub const ALL: [PictureLook; 10] = [
        PictureLook::Pixels,
        PictureLook::Halftone,
        PictureLook::Dither,
        PictureLook::Split,
        PictureLook::Tube,
        PictureLook::Duotone,
        PictureLook::Poster,
        PictureLook::Lines,
        PictureLook::Ribbed,
        PictureLook::Water,
    ];
}

fn looker() -> &'static Shader {
    static SLOT: OnceLock<Shader> = OnceLock::new();
    made(&SLOT, || {
        Shader::effect(concat!(
            include_str!("noise.wgsl"),
            include_str!("picture.wgsl")
        ))
        .expect("the kit's own shader")
    })
}

/// What it holds, seen another way: a photo as ink dots, a video through ribbed glass, a card
/// under water. What is in it stays what it is: it is laid out, pressed and read aloud as before.
pub struct PictureFx<S> {
    key: Key,
    look: PictureLook,
    child: El<S>,
    size: Option<f32>,
    strength: f32,
    ink: Option<Color>,
    paper: Option<Color>,
    playing: bool,
}

impl<S: 'static> PictureFx<S> {
    /// `child` as `look` makes it.
    pub fn new(key: impl Into<Key>, look: PictureLook, child: El<S>) -> PictureFx<S> {
        PictureFx {
            key: key.into(),
            look,
            child,
            size: None,
            strength: 1.0,
            ink: None,
            paper: None,
            playing: true,
        }
    }

    /// The size of its squares, dots, ribs or steps in px; each look has one of its own.
    pub fn size(mut self, px: f32) -> Self {
        self.size = px.is_finite().then(|| px.clamp(1.0, 120.0));
        self
    }

    /// How much of it there is, 0 (what it holds, as it is) to 1; a change is moved to.
    pub fn strength(mut self, strength: f32) -> Self {
        self.strength = if strength.is_finite() {
            strength.clamp(0.0, 1.0)
        } else {
            1.0
        };
        self
    }

    /// The dark and the light colour of the looks that have two, the strong text and the raised
    /// surface of the theme by default.
    pub fn colors(mut self, ink: Color, paper: Color) -> Self {
        self.ink = Some(ink);
        self.paper = Some(paper);
        self
    }

    /// Whether the looks that move do, on by default.
    pub fn playing(mut self, playing: bool) -> Self {
        self.playing = playing;
        self
    }

    /// Builds the element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let c = &cx.theme().colors;
        let (dark, light) = if cx.theme().scheme.is_dark() {
            (c.page, c.text_strong)
        } else {
            (c.text_strong, c.raised)
        };
        let ink = rgb(self.ink.unwrap_or(dark));
        let paper = rgb(self.paper.unwrap_or(light));
        let size = self.size.unwrap_or(match self.look {
            PictureLook::Pixels => 8.0,
            PictureLook::Halftone => 6.0,
            PictureLook::Dither => 2.0,
            PictureLook::Split => 12.0,
            PictureLook::Tube => 3.0,
            PictureLook::Duotone | PictureLook::Lines => 1.0,
            PictureLook::Poster => 5.0,
            PictureLook::Ribbed => 18.0,
            PictureLook::Water => 7.0,
        });
        let moves = matches!(self.look, PictureLook::Tube | PictureLook::Water);
        let held = col().key(self.key).child(self.child);
        if self.strength == 0.0 {
            return held;
        }
        held.effect(looker())
            .shader_values([
                self.look as u8 as f32,
                size,
                self.strength,
                0.0,
                ink[0],
                ink[1],
                ink[2],
                paper[0],
                paper[1],
                paper[2],
            ])
            .shader_plays(self.playing && moves)
    }
}

// ---------------------------------------------------------------------------
// LiveBackdrop and LetterBackdrop
// ---------------------------------------------------------------------------

/// What a [`LiveBackdrop`] shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LiveKind {
    /// Curtains of light with rays in them.
    #[default]
    Aurora,
    /// A slow sea of clouds.
    Clouds,
    /// Light falling in from a corner.
    Rays,
    /// Folds of cloth with a sheen.
    Silk,
    /// The lines of a map of heights.
    Contours,
    /// Rings on still water.
    Pond,
    /// A turning spiral of stars.
    Galaxy,
    /// Flying through stars.
    Stars,
    /// Flying over ridges drawn as lines.
    Terrain,
    /// Flames from the lower edge.
    Fire,
    /// Bolts out of a dark cloud.
    Lightning,
    /// Grids of lines that beat against each other.
    Weave,
    /// Colours behind ribbed glass.
    Flutes,
    /// Dots that swell and shrink in waves.
    Halftone,
    /// Sheets of paper cut and laid in steps.
    Relief,
    /// Needles that turn to four moving poles.
    Field,
    /// Thin lines of light that swing.
    Wave,
    /// Sparks from a point below.
    Sparks,
}

impl LiveKind {
    /// Every one, in the order of the list.
    pub const ALL: [LiveKind; 18] = [
        LiveKind::Aurora,
        LiveKind::Clouds,
        LiveKind::Rays,
        LiveKind::Silk,
        LiveKind::Contours,
        LiveKind::Pond,
        LiveKind::Galaxy,
        LiveKind::Stars,
        LiveKind::Terrain,
        LiveKind::Fire,
        LiveKind::Lightning,
        LiveKind::Weave,
        LiveKind::Flutes,
        LiveKind::Halftone,
        LiveKind::Relief,
        LiveKind::Field,
        LiveKind::Wave,
        LiveKind::Sparks,
    ];
}

fn live(kind: LiveKind) -> &'static Shader {
    static SLOTS: [OnceLock<Shader>; LiveKind::ALL.len()] =
        [const { OnceLock::new() }; LiveKind::ALL.len()];
    macro_rules! of {
        ($file:literal) => {
            concat!(
                include_str!("noise.wgsl"),
                include_str!("live.wgsl"),
                include_str!($file)
            )
        };
    }
    made(&SLOTS[kind as usize], || {
        Shader::picture(match kind {
            LiveKind::Aurora => of!("live/aurora.wgsl"),
            LiveKind::Clouds => of!("live/clouds.wgsl"),
            LiveKind::Rays => of!("live/rays.wgsl"),
            LiveKind::Silk => of!("live/silk.wgsl"),
            LiveKind::Contours => of!("live/contours.wgsl"),
            LiveKind::Pond => of!("live/pond.wgsl"),
            LiveKind::Galaxy => of!("live/galaxy.wgsl"),
            LiveKind::Stars => of!("live/stars.wgsl"),
            LiveKind::Terrain => of!("live/terrain.wgsl"),
            LiveKind::Fire => of!("live/fire.wgsl"),
            LiveKind::Lightning => of!("live/lightning.wgsl"),
            LiveKind::Weave => of!("live/weave.wgsl"),
            LiveKind::Flutes => of!("live/flutes.wgsl"),
            LiveKind::Halftone => of!("live/halftone.wgsl"),
            LiveKind::Relief => of!("live/relief.wgsl"),
            LiveKind::Field => of!("live/field.wgsl"),
            LiveKind::Wave => of!("live/wave.wgsl"),
            LiveKind::Sparks => of!("live/sparks.wgsl"),
        })
        .expect("the kit's own shader")
    })
}

/// What the letters of a [`LetterBackdrop`] show.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LetterKind {
    /// Columns that fall.
    #[default]
    Rain,
    /// A shore that breathes.
    Tide,
    /// Arms that wind into the middle.
    Vortex,
    /// Rings from the middle.
    Ripple,
    /// A line that passes over and leaves a trail.
    Scan,
    /// Clouds lit from within now and then.
    Storm,
    /// A light under the lower edge.
    Dawn,
    /// A ring that something dark passes over.
    Eclipse,
    /// Heat rising from below.
    Ember,
    /// A light that wanders and leaves a trail.
    Wake,
}

impl LetterKind {
    /// Every one, in the order of the list.
    pub const ALL: [LetterKind; 10] = [
        LetterKind::Rain,
        LetterKind::Tide,
        LetterKind::Vortex,
        LetterKind::Ripple,
        LetterKind::Scan,
        LetterKind::Storm,
        LetterKind::Dawn,
        LetterKind::Eclipse,
        LetterKind::Ember,
        LetterKind::Wake,
    ];
}

fn lettered() -> &'static Shader {
    static SLOT: OnceLock<Shader> = OnceLock::new();
    made(&SLOT, || {
        Shader::picture(concat!(
            include_str!("noise.wgsl"),
            include_str!("live.wgsl"),
            include_str!("letters.wgsl")
        ))
        .expect("the kit's own shader")
    })
}

/// What both backdrops are made from.
struct Backdrop<S> {
    key: Key,
    colors: Option<[Color; 3]>,
    ground: Option<Color>,
    strength: f32,
    scale: f32,
    seed: u32,
    playing: bool,
    child: Option<El<S>>,
}

impl<S: 'static> Backdrop<S> {
    fn new(key: Key) -> Backdrop<S> {
        Backdrop {
            key,
            colors: None,
            ground: None,
            strength: 1.0,
            scale: 1.0,
            seed: 0,
            playing: true,
            child: None,
        }
    }

    fn values(&self, t: &Theme) -> Vec<f32> {
        let c = &t.colors;
        let dark = t.scheme.is_dark();
        let ground = self.ground.unwrap_or(c.page);
        let [a, b, d] = self.colors.unwrap_or([
            c.accent,
            c.accent.mix(c.success, 0.55),
            c.accent.mix(c.danger, 0.55),
        ]);
        // On a light ground the same share of a colour weighs more.
        let share = self.strength * if dark { 1.0 } else { 0.7 };
        let mut v = Vec::with_capacity(17);
        for (color, more) in [
            (ground, share),
            (a, self.scale),
            (b, (self.seed % 997) as f32),
            (d, f32::from(u8::from(dark))),
        ] {
            v.extend(rgb(color));
            v.push(more);
        }
        v
    }

    fn build(self, shows: &Shader, values: Vec<f32>) -> El<S> {
        let picture = format!("{}:picture", self.key);
        el().key(self.key)
            .w_full()
            .clip()
            .child(
                shader(shows)
                    .key(picture)
                    .role(Role::Generic)
                    .absolute()
                    .left(0.0)
                    .top(0.0)
                    .w_full()
                    .h_full()
                    .shader_values(values)
                    .shader_plays(self.playing),
            )
            .children(self.child)
    }
}

macro_rules! backdrop_options {
    () => {
        /// The three colours it is painted in; by default the theme's accent and two tints of it.
        pub fn colors(mut self, colors: [Color; 3]) -> Self {
            self.base.colors = Some(colors);
            self
        }

        /// The colour behind it, the page's by default.
        pub fn ground(mut self, color: Color) -> Self {
            self.base.ground = Some(color);
            self
        }

        /// How strong it is over its ground, 1 by default. Text on top asks for about a half.
        pub fn strength(mut self, strength: f32) -> Self {
            self.base.strength = if strength.is_finite() {
                strength.clamp(0.0, 2.0)
            } else {
                1.0
            };
            self
        }

        /// How large its shapes are, 1 by default.
        pub fn scale(mut self, scale: f32) -> Self {
            self.base.scale = if scale.is_finite() {
                scale.clamp(0.2, 8.0)
            } else {
                1.0
            };
            self
        }

        /// Another number starts it somewhere else.
        pub fn seed(mut self, seed: u32) -> Self {
            self.base.seed = seed;
            self
        }

        /// Whether it moves, on by default. It stands still under reduced motion too, and while
        /// it is out of sight.
        pub fn playing(mut self, playing: bool) -> Self {
            self.base.playing = playing;
            self
        }

        /// What is in front of it; the box is as high as that unless it is given a height.
        pub fn child(mut self, child: El<S>) -> Self {
            self.base.child = Some(child);
            self
        }
    };
}

/// A background that lives, drawn by the GPU, behind an app's own content: light, water, fire,
/// maps. It is decoration, so assistive tools pass over it. Size and round the element it builds
/// like any other.
pub struct LiveBackdrop<S> {
    base: Backdrop<S>,
    kind: LiveKind,
}

impl<S: 'static> LiveBackdrop<S> {
    /// A backdrop of `kind`.
    pub fn new(key: impl Into<Key>, kind: LiveKind) -> LiveBackdrop<S> {
        LiveBackdrop {
            base: Backdrop::new(key.into()),
            kind,
        }
    }

    backdrop_options!();

    /// Builds the element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let values = self.base.values(cx.theme());
        self.base.build(live(self.kind), values)
    }
}

/// A background of small letters, light ones for what is faint and heavy ones for what is
/// bright: rain, a tide, an eclipse. Decoration, like [`LiveBackdrop`].
pub struct LetterBackdrop<S> {
    base: Backdrop<S>,
    kind: LetterKind,
}

impl<S: 'static> LetterBackdrop<S> {
    /// A backdrop of `kind`.
    pub fn new(key: impl Into<Key>, kind: LetterKind) -> LetterBackdrop<S> {
        LetterBackdrop {
            base: Backdrop::new(key.into()),
            kind,
        }
    }

    backdrop_options!();

    /// Builds the element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let mut values = self.base.values(cx.theme());
        values.push(f32::from(self.kind as u8));
        self.base.build(lettered(), values)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_shader_of_the_kit_is_right() {
        assert!(dissolver().is_effect() && looker().is_effect());
        for kind in LiveKind::ALL {
            live(kind);
        }
        lettered();
    }
}
