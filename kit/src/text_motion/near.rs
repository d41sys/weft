//! [`NearText`]: letters that answer the pointer near them.

use weft::motion::Motion;
use weft::{Cx, Direction, El, Key, Role, el, first_strong};

use super::face::{Face, face_options, words};

/// What the letters near the pointer do.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NearEffect {
    /// Grow from their baseline.
    #[default]
    Grow,
    /// Rise.
    Lift,
    /// Get heavier.
    Weight,
    /// Move away from the pointer.
    Push,
}

impl NearEffect {
    /// Every effect, for a picker.
    pub const ALL: [NearEffect; 4] = [
        NearEffect::Grow,
        NearEffect::Lift,
        NearEffect::Weight,
        NearEffect::Push,
    ];
}

/// Parts a letter is split into for where the pointer is.
const PARTS: u8 = 3;

/// Where the pointer is over a [`NearText`]. Keep one in the state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NearModel {
    at: Option<(u32, u8)>,
}

impl NearModel {
    /// No pointer.
    pub fn new() -> NearModel {
        NearModel::default()
    }

    /// The pointer is `share` (0 to 1) of the way across letter `letter`, counted from the start
    /// of the text.
    pub fn point(&mut self, letter: usize, share: f32) {
        let part = if share.is_finite() {
            (share.clamp(0.0, 1.0) * f32::from(PARTS)).min(f32::from(PARTS - 1)) as u8
        } else {
            PARTS / 2
        };
        self.at = Some((u32::try_from(letter).unwrap_or(u32::MAX), part));
    }

    /// The pointer left.
    pub fn clear(&mut self) {
        self.at = None;
    }

    /// Where the pointer is along the text, in letters from its start.
    pub fn at(&self) -> Option<f32> {
        self.at
            .map(|(i, part)| i as f32 + (f32::from(part) + 0.5) / f32::from(PARTS))
    }
}

/// How strongly something `distance` letters from the pointer answers, 1 under it down to 0 at
/// `reach` letters and beyond.
pub fn near_strength(distance: f32, reach: f32) -> f32 {
    if !distance.is_finite() || !reach.is_finite() || reach <= 0.0 {
        return 0.0;
    }
    let k = (1.0 - distance.abs() / reach).max(0.0);
    k * k * (3.0 - 2.0 * k)
}

/// Text whose letters grow, rise, get heavier or move aside as the pointer comes near them.
/// The pointer is followed to a third of a letter, and the letters spring to their new poses,
/// so the view runs only when it crosses into another third. It is decoration for the pointer:
/// nothing is done with it, and assistive tools read the text once. Under reduced motion only
/// [`NearEffect::Weight`] answers.
pub struct NearText<S> {
    key: Key,
    text: String,
    effect: NearEffect,
    reach: f32,
    face: Face,
    model: NearModel,
    get: Option<fn(&mut S) -> &mut NearModel>,
}

impl<S: 'static> NearText<S> {
    /// Sets `text` in one line.
    pub fn new(key: impl Into<Key>, text: impl Into<String>) -> NearText<S> {
        NearText {
            key: key.into(),
            text: text.into(),
            effect: NearEffect::default(),
            reach: 3.0,
            face: Face::default(),
            model: NearModel::default(),
            get: None,
        }
    }

    face_options!();

    /// What the letters do (default [`NearEffect::Grow`]).
    pub fn effect(mut self, effect: NearEffect) -> Self {
        self.effect = effect;
        self
    }

    /// How many letters away from the pointer still answer (default 3).
    pub fn reach(mut self, letters: f32) -> Self {
        if letters.is_finite() {
            self.reach = letters.clamp(0.5, 30.0);
        }
        self
    }

    /// The model the pointer is kept in.
    pub fn bind(mut self, model: &NearModel, get: fn(&mut S) -> &mut NearModel) -> Self {
        self.model = *model;
        self.get = Some(get);
        self
    }

    /// Builds the line.
    pub fn build(self, cx: &Cx) -> El<S> {
        let weigh = self.effect == NearEffect::Weight;
        let mut ink = self.face.ink(cx, cx.theme().text.xl.size);
        if weigh && self.face.weight.is_none() {
            ink.weight = cx.theme().text.weight.regular;
        }
        let rtl = first_strong(&self.text) == Some(Direction::Rtl);
        let at = self.model.at();
        let still = cx.reduced_motion();
        let sz = ink.size;
        let spring = Motion::spring_bouncy(0.22, 0.12);
        let space = ink.space();
        let mut n = 0;
        // The room between words is the row's, so a word that wraps starts its line flush.
        let mut flow = words(&self.text).key(self.key.clone()).gap(space);
        for (w, word) in self.text.split_whitespace().enumerate() {
            let mut run = super::face::letters(word);
            // A space counts as a letter of the text.
            if w > 0 {
                n += 1;
            }
            for ch in word.chars() {
                let i = n;
                n += 1;
                let strength = at.map_or(0.0, |p| near_strength(p - (i as f32 + 0.5), self.reach));
                let measure = |weight| {
                    cx.measure_text(&ch.to_string(), sz, weight, ink.family, None)
                        .width
                };
                // Under [`NearEffect::Weight`] the slot has some of the heavier letter's room,
                // so neighbours neither move as it swells nor crowd it.
                let mut width = measure(ink.weight);
                if weigh {
                    width += (measure(900) - width) * 0.25;
                }
                let mut look = ink;
                if weigh {
                    look.weight = match strength {
                        s if s > 0.66 => 900,
                        s if s > 0.3 => 700,
                        _ => ink.weight,
                    };
                }
                let mut glyph = el()
                    .key(format!("{}:g:{i}", self.key))
                    .center()
                    .w(width)
                    .transform_origin(0.5, 0.85)
                    .child(look.glyphs(ch.to_string()).wrap(false));
                if !still {
                    // Which side of the pointer the letter is on, -1 to 1.
                    let side = at.map_or(0.0, |p| (i as f32 + 0.5 - p).clamp(-1.0, 1.0));
                    let side = if rtl { -side } else { side };
                    let (dx, dy, scale) = match self.effect {
                        // The neighbours make room, over twice the reach.
                        NearEffect::Grow => {
                            let room = at.map_or(0.0, |p| {
                                near_strength(p - (i as f32 + 0.5), self.reach * 2.0)
                            });
                            (side * sz * 0.18 * room, 0.0, 1.0 + 0.3 * strength)
                        }
                        NearEffect::Lift => (0.0, -sz * 0.4 * strength, 1.0),
                        NearEffect::Weight => (0.0, 0.0, 1.0),
                        NearEffect::Push => {
                            (side * sz * 0.35 * strength, -sz * 0.3 * strength, 1.0)
                        }
                    };
                    glyph = glyph.translate(dx, dy).scale(scale).animate(spring);
                }
                let mut hit = el()
                    .key(format!("{}:l:{i}", self.key))
                    .pad_xy(0.0, (sz * 0.45).round())
                    .child(glyph);
                if let Some(get) = self.get {
                    hit = hit.on_pointer_move_with(move |s, _, p| {
                        let share = p.x / width.max(1.0);
                        get(s).point(i, if rtl { 1.0 - share } else { share });
                    });
                }
                run = run.child(hit);
            }
            flow = flow.child(run);
        }
        if let Some(get) = self.get {
            flow = flow.on_hover_with(move |s, _, on| {
                if !on {
                    get(s).clear();
                }
            });
        }
        flow.role(Role::Text).label(self.text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strength_falls_off_to_the_reach() {
        assert_eq!(near_strength(0.0, 3.0), 1.0);
        assert!(near_strength(1.0, 3.0) > near_strength(2.0, 3.0));
        assert_eq!(near_strength(3.0, 3.0), 0.0);
        assert_eq!(near_strength(f32::NAN, 3.0), 0.0);
        assert_eq!(near_strength(1.0, 0.0), 0.0);
    }

    #[test]
    fn the_pointer_is_kept_to_a_third_of_a_letter() {
        let mut m = NearModel::new();
        assert_eq!(m.at(), None);
        m.point(2, 0.0);
        let a = m;
        m.point(2, 0.2);
        assert_eq!(a, m, "the same third");
        m.point(2, 1.0);
        assert!(m.at() > a.at() && m.at() < Some(3.0));
    }
}
