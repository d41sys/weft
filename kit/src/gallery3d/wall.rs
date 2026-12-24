//! [`Wall3d`]: columns of pictures on a curved or slanted wall that drift up and down.

use weft::motion::Motion;
use weft::{Cx, El, Key, Repeat, Role, Size, Transition, el};

use super::orbit::panel;

/// How the columns of a [`Wall3d`] stand.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WallShape {
    /// Round the viewer, the sides coming forward.
    #[default]
    Curved,
    /// One flat plane seen at a slant.
    Slanted,
    /// Facing the viewer.
    Flat,
}

/// A wall of pictures that drifts, to stand behind a heading or to show a collection at a
/// glance. It is one picture to assistive tools; it stands still under reduced motion.
pub struct Wall3d<S> {
    key: Key,
    label: String,
    count: usize,
    picture: Box<dyn Fn(usize) -> El<S>>,
    columns: usize,
    shape: WallShape,
    size: Size,
    item: Size,
    seconds: f32,
    still: bool,
}

/// How many times a column of `height` px must be repeated to cover a stage `tall` px high while
/// it moves by one repeat.
fn copies(tall: f32, height: f32) -> usize {
    if !(height >= 1.0 && tall.is_finite()) {
        return 0;
    }
    ((tall / height).ceil() as usize + 1).min(24)
}

impl<S: 'static> Wall3d<S> {
    /// A wall named `label` of `count` pictures, `picture(i)` drawing each (it is asked more than
    /// once for the same one, to fill the wall).
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        count: usize,
        picture: impl Fn(usize) -> El<S> + 'static,
    ) -> Wall3d<S> {
        Wall3d {
            key: key.into(),
            label: label.into(),
            count,
            picture: Box::new(picture),
            columns: 5,
            shape: WallShape::default(),
            size: Size::new(520.0, 300.0),
            item: Size::new(112.0, 84.0),
            seconds: 24.0,
            still: false,
        }
    }

    /// How many columns, 1 to 12 (5 unless set).
    pub fn columns(mut self, columns: usize) -> Self {
        self.columns = columns.clamp(1, 12);
        self
    }

    /// How the columns stand.
    pub fn shape(mut self, shape: WallShape) -> Self {
        self.shape = shape;
        self
    }

    /// The size of the wall's window in px.
    pub fn size(mut self, width: f32, height: f32) -> Self {
        if width.is_finite() && height.is_finite() {
            self.size = Size::new(width.clamp(48.0, 4000.0), height.clamp(48.0, 4000.0));
        }
        self
    }

    /// The size of each picture.
    pub fn item_size(mut self, width: f32, height: f32) -> Self {
        if width.is_finite() && height.is_finite() {
            self.item = Size::new(width.clamp(24.0, 1000.0), height.clamp(24.0, 1000.0));
        }
        self
    }

    /// Seconds a column takes to pass its own pictures once (24 unless set).
    pub fn drift(mut self, seconds: f32) -> Self {
        if seconds.is_finite() {
            self.seconds = seconds.max(1.0);
        }
        self
    }

    /// Holds it still.
    pub fn still(mut self, on: bool) -> Self {
        self.still = on;
        self
    }

    /// Builds the wall.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let k = self.key.as_str().to_owned();
        let (size, item, cols) = (self.size, self.item, self.columns);
        let gap = t.spacing.s3;
        let moving = !self.still && !cx.reduced_motion();
        // Taller than the window, so that what leans or turns away still covers its corners.
        let tall = size.h * 1.7;
        let wide = cols as f32 * (item.w + gap) - gap;
        let cam = size.w * 1.2;
        let radius = size.w * 0.72;
        let bend = |c: usize| (c as f32 - (cols as f32 - 1.0) * 0.5) * (item.w + gap) / radius;
        let deepest = radius * (1.0 - bend(0).cos());

        let columns = (0..cols).map(|c| {
            let own: Vec<usize> = (c..self.count).step_by(cols).collect();
            // A wall of fewer pictures than columns still fills every column.
            let own = if own.is_empty() && self.count > 0 {
                vec![c % self.count]
            } else {
                own
            };
            let period = own.len() as f32 * (item.h + gap);
            let up = c % 2 == 0;
            let mut track = el()
                .key(format!("{k}:track:{c}:{}", u8::from(moving)))
                .absolute()
                .left(0.0)
                // Each column starts at another height. One that goes up sets out a period
                // below where it rests, so it rests a period higher.
                .top(
                    -((c * 37 % 100) as f32 / 100.0) * period.min(item.h)
                        - if up { period } else { 0.0 },
                )
                .dir(weft::Direction::Ltr);
            let mut y = 0.0;
            for _ in 0..copies(tall + period, period) {
                for &i in &own {
                    track = track.child(
                        (self.picture)(i)
                            .absolute()
                            .left(0.0)
                            .top(y)
                            .size(item.w, item.h),
                    );
                    y += item.h + gap;
                }
            }
            track = track.size(item.w, y);
            if moving {
                let from = if up { period } else { -period };
                // Each column a little faster or slower, so that they never march together.
                let seconds = self.seconds * (1.0 + (c * 29 % 50) as f32 / 100.0);
                track = track.enter(
                    Transition::new(Motion::linear(seconds).repeat(Repeat::Forever, false))
                        .offset(0.0, from),
                );
            }
            // Cut at the wall's height: what ran on below a slanted wall would come so near
            // the eye that the whole of it could not be drawn.
            el().key(format!("{k}:column:{c}"))
                .absolute()
                .size(item.w, tall)
                .clip()
                .child(track)
        });

        let inner: El<S> =
            match self.shape {
                WallShape::Curved => el()
                    .absolute()
                    .left(0.0)
                    .top(0.0)
                    .size(size.w, size.h)
                    .children(columns.enumerate().map(|(c, column)| {
                        let a = bend(c);
                        let at = [radius * a.sin(), 0.0, deepest - radius * (1.0 - a.cos())];
                        panel(at, -a, item.w, tall, cam)
                            .on(column, cam)
                            .left((size.w - item.w) * 0.5)
                            .top((size.h - tall) * 0.5)
                    })),
                shape => {
                    let plane =
                        el().absolute()
                            .left((size.w - wide) * 0.5)
                            .top((size.h - tall) * 0.5)
                            .size(wide, tall)
                            .children(columns.enumerate().map(|(c, column)| {
                                column.left(c as f32 * (item.w + gap)).top(0.0)
                            }));
                    if shape == WallShape::Slanted {
                        plane
                            .rotate_x(22.0)
                            .rotate(-9.0)
                            .perspective(cam)
                            .scale(1.12)
                    } else {
                        plane
                    }
                }
            };

        el().key(self.key)
            .role(Role::Image)
            .label(self.label)
            .size(size.w, size.h)
            .shrink(0.0)
            .radius(t.radii.large)
            .fill(t.colors.sunken)
            .clip()
            .child(inner.a11y_hidden(true))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_column_is_repeated_until_it_covers_the_window_as_it_moves() {
        assert_eq!(copies(600.0, 192.0), 5);
        assert!(copies(600.0, 192.0) as f32 * 192.0 >= 600.0 + 192.0);
        assert_eq!(copies(600.0, 0.0), 0);
        assert_eq!(copies(f32::INFINITY, 10.0), 0);
        assert_eq!(copies(1e9, 1.0), 24);
    }
}
