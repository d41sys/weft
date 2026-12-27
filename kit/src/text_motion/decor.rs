//! [`DecorText`]: display type with depth: shadows, echoes, relief, outline and glow.

use weft::{Color, Cx, El, Key, Role, el};

use super::face::{Face, Ink, face_options};

/// The treatment of a [`DecorText`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DecorLook {
    /// A long flat shadow running down and to the right.
    #[default]
    LongShadow,
    /// Sides under the letters, as a block that stands up.
    Extruded,
    /// The words again above, fainter each time.
    Echo,
    /// Pressed into the surface.
    Letterpress,
    /// A line round each letter, the inside the colour behind it.
    Outline,
    /// A lit tube with its glow, best on a dark surface.
    Neon,
}

impl DecorLook {
    /// Every look, for a picker.
    pub const ALL: [DecorLook; 6] = [
        DecorLook::LongShadow,
        DecorLook::Extruded,
        DecorLook::Echo,
        DecorLook::Letterpress,
        DecorLook::Outline,
        DecorLook::Neon,
    ];
}

/// Display type on one line with a treatment that gives it depth or light ([`DecorLook`]). Its
/// colours come from the theme; [`DecorText::color`] sets the letters and
/// [`DecorText::accent`] what is around them. The text is drawn several times over, so keep it
/// for headings. Assistive tools read it once.
pub struct DecorText {
    key: Key,
    text: String,
    look: DecorLook,
    accent: Option<Color>,
    on: Option<Color>,
    face: Face,
}

impl DecorText {
    /// Sets `text`.
    pub fn new(key: impl Into<Key>, text: impl Into<String>) -> DecorText {
        DecorText {
            key: key.into(),
            text: text.into(),
            look: DecorLook::default(),
            accent: None,
            on: None,
            face: Face::default(),
        }
    }

    face_options!();

    /// The treatment (default [`DecorLook::LongShadow`]).
    pub fn look(mut self, look: DecorLook) -> Self {
        self.look = look;
        self
    }

    /// The colour of the shadow, the sides, the echoes, the outline or the glow.
    pub fn accent(mut self, color: Color) -> Self {
        self.accent = Some(color);
        self
    }

    /// The colour behind the text, which an outline is filled with and a letterpress is
    /// pressed into (default the page).
    pub fn on(mut self, color: Color) -> Self {
        self.on = Some(color);
        self
    }

    /// Builds the text.
    pub fn build<S: 'static>(self, cx: &Cx) -> El<S> {
        let c = &cx.theme().colors;
        let ink = self.face.ink(cx, cx.theme().text.xl.size * 2.0);
        let sz = ink.size;
        let on = self.on.unwrap_or(c.page);
        let glyphs = |color: Color| {
            let mut look: Ink = ink;
            look.color = color;
            look.glyphs::<S>(self.text.clone()).wrap(false)
        };
        let copy =
            |dx: f32, dy: f32, color: Color| el().absolute().left(dx).top(dy).child(glyphs(color));
        // The copies behind, the room they need, and the colour of the letters on top.
        let mut behind: Vec<El<S>> = Vec::new();
        let (mut up, mut right, mut down) = (0.0, 0.0, 0.0);
        let mut face = ink.color;
        match self.look {
            DecorLook::LongShadow => {
                let color = self.accent.unwrap_or(c.line_strong);
                let n = (sz * 0.22).round().clamp(3.0, 28.0);
                (right, down) = (n, n);
                for i in (1..=n as u32).rev() {
                    let d = i as f32;
                    behind.push(copy(d, d, color));
                }
            }
            DecorLook::Extruded => {
                let color = self.accent.unwrap_or(c.accent);
                let n = (sz * 0.1).round().clamp(2.0, 10.0);
                (right, down) = (n * 0.5, n);
                for i in (1..=n as u32).rev() {
                    let d = i as f32;
                    // Lighter than the face, darker toward the foot.
                    let side = color.lerp(on, 0.5);
                    behind.push(copy(d * 0.5, d, side.lerp(Color::BLACK, 0.25 * d / n)));
                }
            }
            DecorLook::Echo => {
                let color = self.accent.unwrap_or(c.accent);
                // A line a little closer than its capitals are tall apart, so none runs
                // into the next.
                let step = (sz * 0.82).round();
                up = step * 2.0;
                for (i, alpha) in [(2.0, 0.13), (1.0, 0.34)] {
                    behind.push(copy(0.0, up - step * i, color.with_alpha(alpha)));
                }
            }
            DecorLook::Letterpress => {
                let dark = on.r + on.g + on.b < 1.5;
                let edge = (sz / 36.0).max(1.0);
                face = self.face.color.unwrap_or(on.lerp(c.text_strong, 0.62));
                down = edge;
                right = 0.0;
                behind.push(if dark {
                    copy(0.0, -edge, Color::BLACK.with_alpha(0.75))
                } else {
                    copy(0.0, edge, Color::WHITE.with_alpha(0.9))
                });
            }
            DecorLook::Outline => {
                let line = (sz / 30.0).max(1.0);
                let color = self.accent.unwrap_or(ink.color);
                face = on;
                (up, right, down) = (line, line * 2.0, line);
                for (dx, dy) in [
                    (-1.0, -1.0),
                    (0.0, -1.0),
                    (1.0, -1.0),
                    (-1.0, 0.0),
                    (1.0, 0.0),
                    (-1.0, 1.0),
                    (0.0, 1.0),
                    (1.0, 1.0),
                ] {
                    behind.push(copy(line + dx * line, line + dy * line, color));
                }
            }
            DecorLook::Neon => {
                let glow = self.accent.unwrap_or(c.accent);
                face = self.face.color.unwrap_or(glow.lerp(Color::WHITE, 0.72));
                let room = (sz * 0.3).round();
                (up, right, down) = (room, room * 2.0, room);
                for blur in [sz * 0.22, sz * 0.09, sz * 0.04] {
                    behind.push(copy(room, room, glow).blur(blur));
                }
            }
        }
        // Where the letters on top sit in the box.
        let left = match self.look {
            DecorLook::Outline => right / 2.0,
            DecorLook::Neon => right / 2.0,
            _ => 0.0,
        };
        let front = el().margin_edges(weft::Edges {
            left,
            right: right - left,
            top: up,
            bottom: down,
        });
        el().key(self.key.clone())
            // Shadows fall the same way in any window.
            .dir(weft::Direction::Ltr)
            .role(Role::Text)
            .label(self.text.clone())
            .shrink(0.0)
            .children(behind)
            .child(front.child(glyphs(face)))
    }
}
