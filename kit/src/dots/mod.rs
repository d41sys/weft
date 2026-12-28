//! What is drawn with dots: the field behind a [`MetricCard`](crate::MetricCard) and the plots in
//! it, the ball of [`DotGlobe`](crate::DotGlobe) and the grains of a stippled mascot. The GPU
//! draws them, so a thousand dots cost what one does.

mod globe;
mod land;
mod plots;

use std::sync::OnceLock;

use weft::{Color, El, Shader, shader};

pub use globe::{DotGlobe, GlobeModel};
pub use plots::{DotColumns, TrendPlot};

/// The px between two dots of a field. The field of a card and the dots of the plot in it are on
/// the same grid.
const FIELD_STEP: f32 = 10.0;

macro_rules! program {
    ($name:ident, $make:ident, $file:literal) => {
        pub(crate) fn $name() -> &'static Shader {
            static SHADER: OnceLock<Shader> = OnceLock::new();
            SHADER.get_or_init(|| Shader::$make(include_str!($file)).expect("the kit's own shader"))
        }
    };
}

program!(field_shader, picture, "field.wgsl");
program!(columns_shader, picture, "columns.wgsl");
program!(stipple_shader, picture, "stipple.wgsl");
program!(globe_shader, effect, "globe.wgsl");

/// A field of dots over the box that holds it, fading towards the top.
pub(crate) fn dot_field<S>(color: Color, rtl: bool) -> El<S> {
    shader(field_shader())
        .shader_values([
            0.0,
            FIELD_STEP,
            -1.0,
            f32::from(u8::from(rtl)),
            color.r,
            color.g,
            color.b,
            color.a,
        ])
        .absolute()
        .left(0.0)
        .right(0.0)
        .top(0.0)
        .bottom(0.0)
        .a11y_hidden(true)
}
