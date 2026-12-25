//! [`Avatar`]: a person or a thing, as a picture or initials in a circle.

use weft::{ColorExt, Cx, El, Key, Picture, Role, col, el, image, text};

use crate::choice::Tone;
use crate::look::{scaled, tone_color, tone_ink, tone_tint};
use crate::progress::saturation;

/// A person or a thing: a picture, or initials on a tint that the name picks (the same name has
/// the same colour in light and dark), in a circle. A status dot may sit at its corner. The
/// name (`label`) and the initials are the app's.
pub struct Avatar {
    label: String,
    initials: String,
    size: f32,
    tone: Option<Tone>,
    picture: Option<Picture>,
    status: Option<(Tone, String)>,
    status_bar: bool,
    key: Option<Key>,
}

impl Avatar {
    /// Creates an avatar with accessible `label` and fallback `initials`.
    pub fn new(label: impl Into<String>, initials: impl Into<String>) -> Avatar {
        Avatar {
            label: label.into(),
            initials: initials.into(),
            size: 32.0,
            tone: None,
            picture: None,
            status: None,
            status_bar: false,
            key: None,
        }
    }

    /// Sets the diameter in pixels (clamped to at least 12; non-finite values are ignored).
    pub fn size(mut self, px: f32) -> Self {
        if px.is_finite() {
            self.size = px.max(12.0);
        }
        self
    }

    /// Overrides the automatic label-derived tint with an explicit semantic [`Tone`].
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = Some(tone);
        self
    }

    /// Sets the image shown instead of initials.
    pub fn picture(mut self, picture: Picture) -> Self {
        self.picture = Some(picture);
        self
    }

    /// A dot at the corner; its name ("Online") is said after the person's.
    pub fn status(mut self, tone: Tone, label: impl Into<String>) -> Self {
        self.status = Some((tone, label.into()));
        self
    }

    /// Draws a horizontal white bar inside the status dot (for do-not-disturb badges).
    pub fn status_bar(mut self, on: bool) -> Self {
        self.status_bar = on;
        self
    }

    /// Sets an element key for the avatar.
    pub fn key(mut self, key: impl Into<Key>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// Builds the avatar element.
    pub fn build<S>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let tones = [
            Tone::Accent,
            Tone::Success,
            Tone::Warning,
            Tone::Danger,
            Tone::Neutral,
        ];
        let tone = self.tone.unwrap_or_else(|| {
            let pick = self.label.bytes().map(usize::from).sum::<usize>() % tones.len();
            tones[pick]
        });
        let s = self.size;
        // A grey disc stands a step off the grey a chosen row or a filled card has, or its
        // letters would float on it.
        let disc = if saturation(tone_color(t, tone)) < 0.2 {
            c.raised
                .mix(c.text_strong, if t.scheme.is_dark() { 0.22 } else { 0.16 })
        } else {
            c.raised.mix_tone(tone_tint(t, tone))
        };
        let mut face = match &self.picture {
            Some(p) => image(p).size(s, s).radius(s / 2.0).clip(),
            None => el().size(s, s).radius(s / 2.0).fill(disc).center().child(
                text(self.initials)
                    .font_size((s * 0.38).max(scaled(t, 11.0)).min(s * 0.55))
                    .wrap(false)
                    .weight(t.text.weight.semibold)
                    .color(tone_ink(t, tone)),
            ),
        };
        face = face.shrink(0.0);
        // One picture for tools: the name, and the status after it when there is one.
        let name = match &self.status {
            Some((_, status)) => cx.format(
                weft::strings::key::LABEL_STATUS,
                &[("label", &self.label), ("status", status)],
            ),
            None => self.label.clone(),
        };
        let mut out = col()
            .role(Role::Image)
            .label(name)
            .size(s, s)
            .shrink(0.0)
            .child(face);
        if let Some((tone, _)) = self.status {
            let d = (s / 4.0).max(7.0);
            let ring = d + 4.0;
            let mut dot = el()
                .size(d, d)
                .radius(d / 2.0)
                .fill(tone_color(t, tone))
                .center();
            if self.status_bar {
                dot = dot.child(el().size(d * 0.5, 1.5).fill(weft::Color::WHITE));
            }
            out = out.child(
                el().absolute()
                    .end(-2.0)
                    .bottom(-2.0)
                    .size(ring, ring)
                    .radius(ring / 2.0)
                    .fill(c.raised)
                    .center()
                    .child(dot),
            );
        }
        if let Some(k) = self.key {
            out = out.key(k);
        }
        out
    }
}

/// A colour laid over another: what a tint looks like on a surface.
trait Over {
    fn mix_tone(self, tint: weft::Color) -> weft::Color;
}

impl Over for weft::Color {
    fn mix_tone(self, tint: weft::Color) -> weft::Color {
        let a = tint.a;
        weft::Color::new(
            self.r + (tint.r - self.r) * a,
            self.g + (tint.g - self.g) * a,
            self.b + (tint.b - self.b) * a,
            self.a,
        )
    }
}
