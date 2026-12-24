//! Elements the GPU draws: `shader`, an app's own program over a box, and `mesh`, a mesh seen
//! through a camera.

use std::cell::RefCell;
use std::sync::Arc;

use weft_base::Rect;
use weft_gfx::{
    Cmd, DrawSpec, DrawTarget, Drawing, GpuMesh, ImageData, LayerEffect, MeshView, SHADER_VALUES,
    Shader,
};

use crate::Role;
use crate::el::{El, el};

/// The longest side of what is drawn, in physical px; a larger box shows it enlarged.
const LONGEST: f32 = 4096.0;

/// What an element the GPU draws is made from.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct DrawnSpec {
    pub draw: DrawSpec,
    /// `frame.time` runs.
    pub plays: bool,
}

/// The shader that draws an element again from its own picture.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct EffectSpec {
    shader: Shader,
    values: Vec<f32>,
    /// `frame.time` runs.
    pub plays: bool,
    /// How far the view says it has gone, 0 to 1.
    pub progress: f32,
    /// How far outside the element it draws, in px.
    pub reach: f32,
    /// It draws only while the progress is not 0.
    away: bool,
}

impl EffectSpec {
    /// Whether it draws at `progress`.
    pub fn draws(&self, progress: f32) -> bool {
        !self.away || progress > 0.0
    }

    /// What the renderer draws an element of `rect` with.
    pub fn layer(&self, rect: Rect, progress: f32, time: f64) -> Box<LayerEffect> {
        Box::new(LayerEffect {
            shader: self.shader.clone(),
            values: self.values.clone(),
            time: time as f32,
            progress,
            rect,
        })
    }
}

/// The picture an element last drew, and what of.
#[derive(Default)]
pub(crate) struct Drawn {
    target: Option<Arc<DrawTarget>>,
    shown: Option<Shown>,
}

struct Shown {
    draw: DrawSpec,
    time: f32,
    logical: (f32, f32),
    size: (u32, u32),
    image: Arc<ImageData>,
}

/// Where an element keeps what it drew; painting has the element only to read.
pub(crate) type DrawnCell = RefCell<Drawn>;

/// A box filled by `shader`, a program of the app's own that gives the colour of each px
/// ([`Shader::picture`]). It has no size of its own: give it one, or let it stretch or `grow`.
/// Rounded corners, opacity, clips and transforms work on it as on any picture. A box that does
/// not change costs the GPU nothing after its first frame.
///
/// ```
/// use weft_core::{Shader, shader};
///
/// // Make it once and keep it in the state.
/// let glow = Shader::picture(
///     "fn paint(at: vec2f) -> vec4f {
///          let d = distance(at, frame.size * 0.5) / frame.size.y;
///          return vec4f(1.0, 0.6, 0.2, smoothstep(value(0), 0.0, d));
///      }",
/// )
/// .expect("the shader is right");
/// let _view = shader::<()>(&glow)
///     .shader_values([0.5])
///     .size(200.0, 120.0)
///     .radius(8.0);
/// ```
///
/// # Panics
///
/// When `shader` is a [`Shader::surface`], which needs a [`mesh`].
#[track_caller]
pub fn shader<S>(shader: &Shader) -> El<S> {
    assert!(
        !shader.is_surface() && !shader.is_effect(),
        "a surface shader is for a `mesh`, an effect for `El::effect`"
    );
    drawn(DrawSpec {
        shader: shader.clone(),
        mesh: None,
        values: Vec::new(),
    })
}

/// `mesh` seen through `view`, drawn by the GPU with a depth buffer and smooth edges, under one
/// light unless it is given a [`El::surface`] of its own. What is outside the mesh is clear. It
/// has no size of its own. The kit's `Scene3D` is this with a camera the user moves.
#[track_caller]
pub fn mesh<S>(mesh: &Arc<GpuMesh>, view: MeshView) -> El<S> {
    drawn(DrawSpec {
        shader: Shader::lit(),
        mesh: Some((Arc::clone(mesh), view)),
        values: Vec::new(),
    })
}

#[track_caller]
fn drawn<S>(draw: DrawSpec) -> El<S> {
    let mut e: El<S> = el().role(Role::Image);
    e.raw.props.drawn = Some(Box::new(DrawnSpec { draw, plays: false }));
    e
}

impl<S> El<S> {
    /// Draws the element, with what is in it, again from its own picture by `shader`
    /// ([`Shader::effect`]): a ripple, a dissolve, a lens. The shader reads the picture with
    /// `content(at)`, and `progress()` moves as `effect_progress` and
    /// [`Transition::effect`](crate::Transition::effect) say. The numbers of `shader_values`
    /// are its `value(i)`, and with `shader_plays` its `frame.time` runs. The element is laid
    /// out, pressed and read aloud as if it had none.
    ///
    /// ```
    /// use weft_core::motion::{Motion, Transition};
    /// use weft_core::{Shader, text};
    ///
    /// let wipe = Shader::effect(
    ///     "fn paint(at: vec2f) -> vec4f {
    ///          let c = content(at);
    ///          return vec4f(c.rgb, c.a * step(progress(), at.x / frame.size.x));
    ///      }",
    /// )
    /// .expect("the shader is right");
    /// let _note = text::<()>("Gone from the left")
    ///     .effect(&wipe)
    ///     .effect_only_away()
    ///     .exit(Transition::new(Motion::ease(0.4)).effect(1.0));
    /// ```
    ///
    /// # Panics
    ///
    /// When `shader` is not an effect.
    #[track_caller]
    pub fn effect(mut self, shader: &Shader) -> Self {
        assert!(shader.is_effect(), "`effect` takes a `Shader::effect`");
        self.p().effect = Some(Box::new(EffectSpec {
            shader: shader.clone(),
            values: Vec::new(),
            plays: false,
            progress: 0.0,
            reach: 0.0,
            away: false,
        }));
        self
    }

    #[track_caller]
    fn effect_spec(&mut self, method: &str) -> &mut EffectSpec {
        match self.p().effect.as_deref_mut() {
            Some(e) => e,
            None => panic!("`{method}` is for an element with an `effect`"),
        }
    }

    /// For an element with an `effect`: what `progress()` gives, 0 by default. With `animate`
    /// it moves to a new value without running the view.
    #[track_caller]
    pub fn effect_progress(mut self, progress: f32) -> Self {
        self.effect_spec("effect_progress").progress = if progress.is_finite() {
            progress.clamp(0.0, 1.0)
        } else {
            0.0
        };
        self
    }

    /// For an element with an `effect`: how far outside of the element, in px, it can draw.
    #[track_caller]
    pub fn effect_reach(mut self, px: f32) -> Self {
        self.effect_spec("effect_reach").reach = px.max(0.0);
        self
    }

    /// For an element with an `effect`: it draws only while `progress()` is not 0, so the
    /// element costs nothing more while it rests on the screen.
    #[track_caller]
    pub fn effect_only_away(mut self) -> Self {
        self.effect_spec("effect_only_away").away = true;
        self
    }

    #[track_caller]
    fn drawn_spec(&mut self, method: &str) -> &mut DrawnSpec {
        match self.p().drawn.as_deref_mut() {
            Some(d) => d,
            None => panic!("`{method}` is for a `mesh`"),
        }
    }

    /// For a `shader`, a `mesh` or an element with an `effect`: the numbers its shader reads with `value(0)`, `value(1)` and
    /// so on, 64 at most. New numbers draw it again; they do not compile it again.
    ///
    /// # Panics
    ///
    /// When there are more than 64, or no shader draws the element.
    #[track_caller]
    pub fn shader_values(mut self, values: impl IntoIterator<Item = f32>) -> Self {
        let values: Vec<f32> = values.into_iter().collect();
        assert!(
            values.len() <= SHADER_VALUES,
            "a shader takes {SHADER_VALUES} values, not {}",
            values.len()
        );
        let p = self.p();
        match (&mut p.drawn, &mut p.effect) {
            (Some(d), _) => d.draw.values = values,
            (None, Some(e)) => e.values = values,
            (None, None) => panic!("`shader_values` is for what a shader draws"),
        }
        self
    }

    /// For a `shader`, a `mesh` or an element with an `effect`: whether `frame.time` runs, in seconds since the element was
    /// first shown. It is drawn at every frame then, without running the view. It is held while
    /// it cannot be seen or the window is hidden, and stays at 0 under reduced motion.
    ///
    /// # Panics
    ///
    /// When no shader draws the element.
    #[track_caller]
    pub fn shader_plays(mut self, plays: bool) -> Self {
        let p = self.p();
        match (&mut p.drawn, &mut p.effect) {
            (Some(d), _) => d.plays = plays,
            (None, Some(e)) => e.plays = plays,
            (None, None) => panic!("`shader_plays` is for what a shader draws"),
        }
        self
    }

    /// For a `mesh`: the shader of its surface ([`Shader::surface`]).
    ///
    /// # Panics
    ///
    /// When the element is no `mesh`, or `shader` is a [`Shader::picture`].
    #[track_caller]
    pub fn surface(mut self, shader: &Shader) -> Self {
        assert!(
            shader.is_surface(),
            "a picture shader is for `shader`, not for the surface of a mesh"
        );
        let spec = self.drawn_spec("surface");
        assert!(spec.draw.mesh.is_some(), "`surface` is for a `mesh`");
        spec.draw.shader = shader.clone();
        self
    }
}

/// The picture of `spec` in `inner`: the one in `kept` when nothing it is drawn from changed.
pub(crate) fn command(
    spec: &DrawnSpec,
    time: f64,
    inner: Rect,
    scale: f32,
    kept: &DrawnCell,
) -> Option<Cmd> {
    let (w, h) = (inner.w * scale, inner.h * scale);
    if !(w >= 0.5 && h >= 0.5 && w.is_finite() && h.is_finite()) {
        return None;
    }
    let fit = (LONGEST / w.max(h)).min(1.0);
    let px = |v: f32| (v * fit).round().max(1.0) as u32;
    let size = (px(w), px(h));
    let logical = (inner.w, inner.h);
    let time = time as f32;
    let mut kept = kept.borrow_mut();
    let kept = &mut *kept;
    let image = match &kept.shown {
        Some(s)
            if s.time == time && s.size == size && s.logical == logical && s.draw == spec.draw =>
        {
            Arc::clone(&s.image)
        }
        _ => {
            let target = kept
                .target
                .get_or_insert_with(|| Arc::new(DrawTarget::new()));
            let image = Drawing::image(spec.draw.clone(), time, logical, size, target);
            kept.shown = Some(Shown {
                draw: spec.draw.clone(),
                time,
                logical,
                size,
                image: Arc::clone(&image),
            });
            image
        }
    };
    Some(Cmd::Image {
        rect: inner,
        radii: weft_base::Radii::ZERO,
        image,
        opacity: 1.0,
        tint: None,
        exact: fit == 1.0,
    })
}
