//! [`Animation`]: content that plays in from a preset look (fade, scale, slide, blur) on a
//! spring or over a duration, after a delay, when it mounts, while it is hovered, or each time
//! a key changes.

use weft::motion::Motion;
use weft::{Cx, El, Key, el};

/// The look an [`Animation`] plays in from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AnimationPreset {
    /// From clear.
    #[default]
    Fade,
    /// From clear and a little smaller.
    Scale,
    /// From clear, moved off toward this side.
    Slide(SlideFrom),
    /// From clear and a little larger, as if out of focus. weft draws no blur of an element's
    /// own content, so the softness is the scale and the fade.
    Blur,
}

/// The side a [`AnimationPreset::Slide`] comes in from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SlideFrom {
    /// From above.
    Top,
    /// From below.
    #[default]
    Bottom,
    /// From the leading side (the left in a left-to-right layout).
    Start,
    /// From the trailing side.
    End,
}

/// How an [`Animation`] moves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AnimationTiming {
    /// A spring that settles in about `duration` seconds, with `bounce` (0: none).
    Spring {
        /// Seconds it takes to settle.
        duration: f32,
        /// How much it overshoots, `0.0..1.0`.
        bounce: f32,
    },
    /// Eases in over this many seconds.
    Duration(f32),
}

impl Default for AnimationTiming {
    fn default() -> Self {
        AnimationTiming::Spring {
            duration: 0.5,
            bounce: 0.1,
        }
    }
}

impl AnimationTiming {
    fn motion(self) -> Motion {
        match self {
            AnimationTiming::Spring { duration, bounce } => {
                Motion::spring_bouncy(duration.max(0.05), bounce.clamp(0.0, 0.9))
            }
            AnimationTiming::Duration(seconds) => Motion::ease(seconds.max(0.0)),
        }
    }
}

/// What plays an [`Animation`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AnimationTrigger {
    /// Once, when it is first shown.
    #[default]
    Mount,
    /// While the pointer is over it: it plays in when the pointer comes and back out when it
    /// goes. The content rests at the start look until then.
    Hover,
    /// Again each time this number changes (a React `key`).
    Key(u64),
}

/// Where an [`Animation`] is. Keep one in the state and bind the animation to it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AnimationModel {
    /// The key it last played for.
    played: u64,
    shown: bool,
    hovered: bool,
}

impl AnimationModel {
    /// An animation that has not played.
    pub fn new() -> AnimationModel {
        AnimationModel::default()
    }

    /// Whether it shows its content at rest for `trigger` (it has played in).
    pub fn is_shown(&self, trigger: AnimationTrigger) -> bool {
        match trigger {
            AnimationTrigger::Mount => self.shown && self.played == 0,
            AnimationTrigger::Key(k) => self.shown && self.played == k,
            AnimationTrigger::Hover => self.shown && self.hovered,
        }
    }

    /// The model once the wait for `trigger` is over: it is shown.
    fn play(&mut self, trigger: AnimationTrigger) {
        match trigger {
            AnimationTrigger::Mount => self.played = 0,
            AnimationTrigger::Key(k) => self.played = k,
            AnimationTrigger::Hover => {}
        }
        self.shown = true;
    }
}

/// The look of `preset` at its start: opacity, offset `(x, y)` and scale, for a slide of
/// `distance` px; `rtl` turns the sides round.
///
/// ```
/// use weft_kit::{AnimationPreset, SlideFrom, animation_start};
///
/// assert_eq!(animation_start(AnimationPreset::Fade, 16.0, false), (0.0, (0.0, 0.0), 1.0));
/// let (_, offset, _) = animation_start(AnimationPreset::Slide(SlideFrom::Start), 16.0, true);
/// assert_eq!(offset, (16.0, 0.0));
/// ```
pub fn animation_start(
    preset: AnimationPreset,
    distance: f32,
    rtl: bool,
) -> (f32, (f32, f32), f32) {
    let side = if rtl { -distance } else { distance };
    match preset {
        AnimationPreset::Fade => (0.0, (0.0, 0.0), 1.0),
        AnimationPreset::Scale => (0.0, (0.0, 0.0), 0.9),
        AnimationPreset::Blur => (0.0, (0.0, 0.0), 1.06),
        AnimationPreset::Slide(from) => {
            let offset = match from {
                SlideFrom::Top => (0.0, -distance),
                SlideFrom::Bottom => (0.0, distance),
                SlideFrom::Start => (-side, 0.0),
                SlideFrom::End => (side, 0.0),
            };
            (0.0, offset, 1.0)
        }
    }
}

/// Content that plays in from a preset look (Once UI's `Animation`): it fades, grows, slides or
/// comes into focus, on a spring or over a duration, after a delay, when it is first shown, while
/// it is hovered, or each time a key changes. Under reduced motion it rests where it ends.
///
/// The content is keyed `{key}:{n}`, where `n` is the trigger's key (0 when it mounts or is
/// hovered), so a new key is a new element that starts from the preset's look.
pub struct Animation<S> {
    key: Key,
    content: El<S>,
    model: AnimationModel,
    get: fn(&mut S) -> &mut AnimationModel,
    preset: AnimationPreset,
    timing: AnimationTiming,
    delay: f32,
    trigger: AnimationTrigger,
    distance: f32,
}

impl<S: 'static> Animation<S> {
    /// Plays `content` in, kept in `model`, which `get` finds in the state.
    pub fn new(
        key: impl Into<Key>,
        content: El<S>,
        model: &AnimationModel,
        get: fn(&mut S) -> &mut AnimationModel,
    ) -> Animation<S> {
        Animation {
            key: key.into(),
            content,
            model: *model,
            get,
            preset: AnimationPreset::Fade,
            timing: AnimationTiming::default(),
            delay: 0.0,
            trigger: AnimationTrigger::Mount,
            distance: 16.0,
        }
    }

    /// The look it plays in from (a fade by default).
    pub fn preset(mut self, preset: AnimationPreset) -> Self {
        self.preset = preset;
        self
    }

    /// Plays on a spring that settles in about `duration` seconds, with `bounce`.
    pub fn spring(mut self, duration: f32, bounce: f32) -> Self {
        self.timing = AnimationTiming::Spring { duration, bounce };
        self
    }

    /// Eases in over `seconds`.
    pub fn duration(mut self, seconds: f32) -> Self {
        self.timing = AnimationTiming::Duration(seconds);
        self
    }

    /// Seconds it waits before it plays in (none by default).
    pub fn delay(mut self, seconds: f32) -> Self {
        self.delay = seconds.max(0.0);
        self
    }

    /// What plays it (its first showing by default).
    pub fn trigger(mut self, trigger: AnimationTrigger) -> Self {
        self.trigger = trigger;
        self
    }

    /// How far a slide comes from, px (16 by default).
    pub fn distance(mut self, px: f32) -> Self {
        self.distance = px.max(0.0);
        self
    }

    /// Builds the animation.
    pub fn build(self, cx: &Cx) -> El<S> {
        let get = self.get;
        let trigger = self.trigger;
        let n = match trigger {
            AnimationTrigger::Key(k) => k,
            AnimationTrigger::Mount | AnimationTrigger::Hover => 0,
        };
        let reduced = cx.reduced_motion();
        let shown = reduced || self.model.is_shown(trigger);
        let rtl = cx.direction() == Some(weft::Direction::Rtl);
        let (opacity, (x, y), scale) = if shown {
            (1.0, (0.0, 0.0), 1.0)
        } else {
            animation_start(self.preset, self.distance, rtl)
        };
        let k = self.key.as_str().to_string();
        let body = el()
            .key(format!("{k}:{n}"))
            .opacity(opacity)
            .translate(x, y)
            .scale(scale)
            .animate(self.timing.motion())
            .child(self.content);
        let mut root = el().key(self.key).child(body);
        let waiting = !shown
            && match trigger {
                AnimationTrigger::Hover => self.model.hovered,
                AnimationTrigger::Mount | AnimationTrigger::Key(_) => true,
            };
        if waiting {
            // One frame at least at the start look, so the change to the rest look plays.
            root = root.on_interval(self.delay.max(crate::effects::FRAME), move |s| {
                get(s).play(trigger)
            });
        }
        if trigger == AnimationTrigger::Hover && !reduced {
            root = root.on_hover(move |s, over| {
                let m = get(s);
                m.hovered = over;
                if !over {
                    m.shown = false;
                }
            });
        }
        root
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_preset_starts_clear_and_a_slide_follows_the_direction() {
        for preset in [
            AnimationPreset::Fade,
            AnimationPreset::Scale,
            AnimationPreset::Blur,
            AnimationPreset::Slide(SlideFrom::Top),
        ] {
            assert_eq!(animation_start(preset, 10.0, false).0, 0.0);
        }
        assert!(animation_start(AnimationPreset::Scale, 10.0, false).2 < 1.0);
        assert!(animation_start(AnimationPreset::Blur, 10.0, false).2 > 1.0);
        assert_eq!(
            animation_start(AnimationPreset::Slide(SlideFrom::Top), 10.0, false).1,
            (0.0, -10.0)
        );
        assert_eq!(
            animation_start(AnimationPreset::Slide(SlideFrom::Start), 10.0, false).1,
            (-10.0, 0.0)
        );
        assert_eq!(
            animation_start(AnimationPreset::Slide(SlideFrom::End), 10.0, true).1,
            (-10.0, 0.0)
        );
    }

    #[test]
    fn a_new_key_hides_it_until_it_plays_for_that_key() {
        let mut m = AnimationModel::new();
        assert!(!m.is_shown(AnimationTrigger::Mount));
        m.play(AnimationTrigger::Mount);
        assert!(m.is_shown(AnimationTrigger::Mount));
        assert!(!m.is_shown(AnimationTrigger::Key(1)));
        m.play(AnimationTrigger::Key(1));
        assert!(m.is_shown(AnimationTrigger::Key(1)));
    }
}
