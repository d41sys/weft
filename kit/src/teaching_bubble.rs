//! Contextual step-by-step onboarding [`TeachingBubble`]: highlights a feature with step
//! indicator, headline,
//! concise guidance, Back / Next / Done controls, and dismiss button.

use std::rc::Rc;

use weft::motion::{Motion, Transition};
use weft::{Act, Align, Builtin, Cx, El, Key, KeyEvent, Role, col, el, icon, row, text};

use crate::button::{Button, ButtonSize, ButtonVariant, IconButton};
use crate::choice::Tone;
use crate::look::{
    Action, Travel, overlay_border, overlay_radius, slip_spring, switch_in, tone_color, tone_tint,
};

/// A step-by-step guided onboarding coachmark card.
pub struct TeachingBubble<S> {
    key: Key,
    title: String,
    body: String,
    step: usize,
    total_steps: usize,
    icon: Option<Builtin>,
    tone: Tone,
    next_label: Option<String>,
    back_label: String,
    close_label: String,
    floating: bool,
    on_next: Option<Action<S>>,
    on_back: Option<Action<S>>,
    on_dismiss: Option<Action<S>>,
}

impl<S: 'static> TeachingBubble<S> {
    /// Creates a teaching bubble with `title` and explanatory `body`.
    pub fn new(
        key: impl Into<Key>,
        title: impl Into<String>,
        body: impl Into<String>,
    ) -> TeachingBubble<S> {
        TeachingBubble {
            key: key.into(),
            title: title.into(),
            body: body.into(),
            step: 0,
            total_steps: 1,
            icon: Some(Builtin::Zap),
            tone: Tone::Accent,
            next_label: None,
            back_label: "Back".to_string(),
            close_label: "Dismiss tip".to_string(),
            floating: false,
            on_next: None,
            on_back: None,
            on_dismiss: None,
        }
    }

    /// Sets the current zero-based `step` and `total` count (e.g. `step(1, 3)` shows `2 / 3`).
    pub fn step(mut self, step: usize, total: usize) -> Self {
        let total = total.max(1);
        self.step = step.min(total - 1);
        self.total_steps = total;
        self
    }

    /// Overrides the leading feature icon.
    pub fn icon(mut self, glyph: Builtin) -> Self {
        self.icon = Some(glyph);
        self
    }

    /// Sets the semantic accent tone (default `Tone::Accent`).
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// Overrides the primary button copy (defaults to `"Next"` or `"Done"` on the final step).
    pub fn next_label(mut self, label: impl Into<String>) -> Self {
        self.next_label = Some(label.into());
        self
    }

    /// Overrides the words of the Back button (default `"Back"`).
    pub fn back_label(mut self, label: impl Into<String>) -> Self {
        self.back_label = label.into();
        self
    }

    /// Overrides what tools call the corner close button (default `"Dismiss tip"`).
    pub fn close_label(mut self, label: impl Into<String>) -> Self {
        self.close_label = label.into();
        self
    }

    /// No icon before the title.
    pub(crate) fn plain(mut self) -> Self {
        self.icon = None;
        self
    }

    /// Drawn as what floats over a dimmed window: the line and the corner of a popover instead
    /// of the tone's. A press on its words leaves the focus in it, so it still hears Escape.
    pub(crate) fn floating(mut self) -> Self {
        self.floating = true;
        self
    }

    /// Runs when the primary Next / Done button is pressed.
    pub fn on_next(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_next = Some(Rc::new(f));
        self
    }

    /// Runs when the Back button is pressed (shown whenever `step > 0`).
    pub fn on_back(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_back = Some(Rc::new(f));
        self
    }

    /// Runs when the corner close (`×`) button is pressed or plain `Escape` is pressed inside the
    /// bubble.
    pub fn on_dismiss(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_dismiss = Some(Rc::new(f));
        self
    }

    /// Builds the teaching bubble element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key_str = self.key.as_str().to_string();
        let is_last = self.step + 1 >= self.total_steps;
        let primary_label = self
            .next_label
            .unwrap_or_else(|| if is_last { "Done" } else { "Next" }.to_string());
        let tone_col = tone_color(t, self.tone);

        let mut header = row().w_full().align(Align::Center).gap(10.0);
        if let Some(g) = self.icon {
            header = header.child(
                el().size(28.0, 28.0)
                    .shrink(0.0)
                    .radius(t.radii.small)
                    .fill(tone_tint(t, self.tone))
                    .center()
                    .child(icon(g).size(15.0).color(tone_col).el()),
            );
        }
        // The words of a step take the place of the last one's; the frame and the buttons stay.
        // In a card that moves as they change, the last ones would be left behind: they just go.
        let floating = self.floating;
        let swap = |part: &str, words: El<S>| {
            let key = format!("{key_str}:{part}:{}", self.step);
            let words = switch_in(key, Travel::Swap, t, words);
            if floating {
                words.exit(Transition::fade(Motion::ease(0.0)))
            } else {
                words
            }
        };
        header = header.child(swap(
            "title",
            text(self.title.clone())
                .font_size(t.text.md.size)
                .weight(t.text.weight.semibold)
                .color(c.text_strong)
                .grow(1.0),
        ));
        if let Some(dismiss_cb) = &self.on_dismiss {
            let dismiss_cb = Rc::clone(dismiss_cb);
            header = header.child(
                IconButton::new(format!("{key_str}:close"), self.close_label, Builtin::Close)
                    .size(ButtonSize::XSmall)
                    .tone(Tone::Neutral)
                    .on_press(move |s, a| dismiss_cb(s, a))
                    .build(cx),
            );
        }

        // Step progress dots
        let mut dots = row().align(Align::Center).gap(5.0);
        for i in 0..self.total_steps {
            let active = i == self.step;
            dots = dots.child(
                el().key(format!("{key_str}:dot:{i}"))
                    .size(if active { 16.0 } else { 6.0 }, 6.0)
                    .radius(t.radii.pill)
                    .fill(if active { c.accent } else { c.line_strong })
                    .animate(slip_spring()),
            );
        }

        let mut footer = row()
            .w_full()
            .align(Align::Center)
            .gap(t.spacing.s2)
            .child(dots)
            .child(
                text(format!("{} / {}", self.step + 1, self.total_steps))
                    .font_size(t.text.xs.size)
                    .color(c.text_muted)
                    .grow(1.0),
            );

        if self.step > 0 {
            let mut back_btn = Button::new(format!("{key_str}:back"), self.back_label)
                .variant(ButtonVariant::Ghost)
                .size(ButtonSize::Small);
            if let Some(cb) = self.on_back {
                back_btn = back_btn.on_press(move |s, a| cb(s, a));
            }
            footer = footer.child(back_btn.build(cx));
        }

        let mut next_btn = Button::new(format!("{key_str}:next"), primary_label)
            .variant(ButtonVariant::Primary)
            .size(ButtonSize::Small);
        if let Some(cb) = self.on_next {
            next_btn = next_btn.on_press(move |s, a| cb(s, a));
        }
        footer = footer.child(next_btn.build(cx));

        let (line, corner) = if self.floating {
            (overlay_border(t), overlay_radius(t))
        } else {
            (tone_col.with_alpha(0.55), t.radii.medium)
        };
        let mut root = col()
            .key(self.key)
            .role(Role::Region)
            .label(self.title)
            .describe(self.body.clone())
            .w_full()
            .pad(t.spacing.s4)
            .gap(t.spacing.s3)
            .fill(c.raised)
            .border(1.0, line)
            .radius(corner)
            .child(header)
            .child(swap(
                "body",
                text(self.body).font_size(t.text.sm.size).color(c.text_body),
            ))
            .child(footer);
        if floating {
            root = root.focusable();
        }
        if let Some(dismiss_cb) = self.on_dismiss {
            root = root.on_key_with(move |s, a, ev: &KeyEvent| {
                if ev.key == "Escape"
                    && !(ev.mods.ctrl || ev.mods.alt || ev.mods.cmd || ev.mods.shift)
                {
                    dismiss_cb(s, a);
                    return true;
                }
                false
            });
        }
        root
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn teaching_bubble_clamps_step_within_total() {
        let tb = TeachingBubble::<()>::new("tb", "Tip", "Body").step(9, 3);
        assert_eq!(tb.step, 2);
        assert_eq!(tb.total_steps, 3);
    }
}
