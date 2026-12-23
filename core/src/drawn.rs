//! Elements the GPU draws: `shader`, an app's own program over a box, and `mesh`, a mesh seen
//! through a camera.

use std::cell::RefCell;
use std::sync::Arc;

use weft_base::Rect;
use weft_gfx::{
    Cmd, DrawSpec, DrawTarget, Drawing, GpuMesh, ImageData, MeshView, SHADER_VALUES, Shader,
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
        !shader.is_surface(),
        "a surface shader is for a `mesh`: `mesh(..).surface(..)`"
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
    #[track_caller]
    fn drawn_spec(&mut self, method: &str) -> &mut DrawnSpec {
        match self.p().drawn.as_deref_mut() {
            Some(d) => d,
            None => panic!("`{method}` is for a `shader` or a `mesh`"),
        }
    }

    /// For a `shader` or a `mesh`: the numbers its shader reads with `value(0)`, `value(1)` and
    /// so on, 64 at most. New numbers draw it again; they do not compile it again.
    ///
    /// # Panics
    ///
    /// When there are more than 64, or the element is neither.
    #[track_caller]
    pub fn shader_values(mut self, values: impl IntoIterator<Item = f32>) -> Self {
        let values: Vec<f32> = values.into_iter().collect();
        assert!(
            values.len() <= SHADER_VALUES,
            "a shader takes {SHADER_VALUES} values, not {}",
            values.len()
        );
        self.drawn_spec("shader_values").draw.values = values;
        self
    }

    /// For a `shader` or a `mesh`: whether `frame.time` runs, in seconds since the element was
    /// first shown. It is drawn at every frame then, without running the view. It is held while
    /// it cannot be seen or the window is hidden, and stays at 0 under reduced motion.
    ///
    /// # Panics
    ///
    /// When the element is neither.
    #[track_caller]
    pub fn shader_plays(mut self, plays: bool) -> Self {
        self.drawn_spec("shader_plays").plays = plays;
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
