//! Pictures and things in space: walls, rings and corridors of pictures, a cube, a card with two
//! sides, a coin, dice and a few toys that swing and bounce.
//!
//! [`Ring3d`], [`CoverFlow`], [`Helix3d`] and [`Corridor`] share one model, [`Orbit`]: a
//! position that a drag, a flick and the keys move and that comes to rest on an item. What moves
//! by itself does so on the renderer's clock, or once every few seconds: the view never runs for
//! each frame, and under reduced motion everything stands still and says the same.

mod cord;
mod cube;
mod flip;
mod loaders;
mod orbit;
mod picture;
mod rotator;
mod stage;
mod toss;
mod wall;

pub use cord::{CordModel, PullCord};
pub use cube::{Cube3d, CubeModel};
pub use flip::FlipCard;
pub use loaders::{BounceLoader, Cradle, Orbits};
pub use orbit::Orbit;
pub use picture::{Hotspots, PanModel, PanoramaView};
pub use rotator::{LogoRotator, RotatorModel};
pub use stage::{Corridor, CoverFlow, Helix3d, Ring3d};
pub use toss::{Coin3d, Dice3d, TossModel};
pub use wall::{Wall3d, WallShape};

/// The motion of a part that eases to its place when `glides`, and is at once where it is put
/// when not (under the pointer, or out of sight). It is always a motion, never none: an element
/// that had none has nothing to set out from when it next glides.
fn follow(t: &weft::Theme, glides: bool) -> weft::motion::Motion {
    if glides {
        crate::look::gentle(t)
    } else {
        weft::motion::Motion::ease(0.0)
    }
}
