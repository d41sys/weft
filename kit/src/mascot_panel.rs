//! [`MascotPanel`]: a card where a mascot says something and offers what to do next.

use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Color, Cx, El, Key, Live, Path, Point, Rect, Role, TextAlign, col, el,
    path, row, text,
};

use crate::button::{ButtonSize, IconButton};
use crate::card::{CardStyle, card_frame};
use crate::choice::Tone;
use crate::look::{Action, tone_color};
use crate::tag::{Tag, TagSize};

/// Layout and visual personality for [`MascotPanel`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MascotPanelStyle {
    /// Framed card with mascot beside or above the text (default).
    #[default]
    Card,
    /// Mascot speaking into a directional speech bubble with a crisp pointer tail.
    SpeechBubble,
    /// Full-width horizontal accent-tinted strip with mascot, inline copy, and trailing actions.
    Banner,
    /// Centered hero stage with soft radial accent glow spotlighting the mascot.
    HeroSpotlight,
    /// Compact frosted capsule dock for corner copilot status and quick actions.
    FloatingDock,
    /// Two-tone card with a tinted upper mascot stage above a raised content body.
    SplitHeader,
}

/// A card that hosts a mascot (any element: an `AiMascot`, a picture, an avatar) beside or above
/// what it says, a title, the message and a row of actions the app builds (buttons, mostly).
/// This is the card a product puts its mascot in. The message is a polite live region, so a new
/// one is told to a person who cannot see it; the panel is a group named by its title (or
/// its message).
pub struct MascotPanel<S> {
    key: Key,
    mascot: El<S>,
    title: Option<String>,
    badge: Option<String>,
    message: String,
    actions: Vec<El<S>>,
    stacked: bool,
    style: CardStyle,
    panel_style: MascotPanelStyle,
    tone: Tone,
    dismiss: Option<(String, Action<S>)>,
}

impl<S: 'static> MascotPanel<S> {
    /// A panel where `mascot` says `message`.
    pub fn new(key: impl Into<Key>, mascot: El<S>, message: impl Into<String>) -> Self {
        MascotPanel {
            key: key.into(),
            mascot,
            title: None,
            badge: None,
            message: message.into(),
            actions: Vec::new(),
            stacked: false,
            style: CardStyle::Raised,
            panel_style: MascotPanelStyle::Card,
            tone: Tone::Accent,
            dismiss: None,
        }
    }

    /// Sets the panel's layout & creative personality ([`MascotPanelStyle::Card`] by default).
    pub fn panel_style(mut self, style: MascotPanelStyle) -> Self {
        self.panel_style = style;
        self
    }

    /// Sets an optional compact status badge next to the title (e.g. `"Live"`, `"Ready"`).
    pub fn badge(mut self, label: impl Into<String>) -> Self {
        self.badge = Some(label.into());
        self
    }

    /// Sets the accent tone used by tinted panel styles (`Banner`, `HeroSpotlight`, `SplitHeader`).
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// A title over the message.
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Adds an action at the end of the row under the message.
    pub fn action(mut self, action: El<S>) -> Self {
        self.actions.push(action);
        self
    }

    /// Adds actions at the end of the row under the message.
    pub fn actions(mut self, actions: impl IntoIterator<Item = El<S>>) -> Self {
        self.actions.extend(actions);
        self
    }

    /// The mascot above the words, centred, instead of before them.
    pub fn stacked(mut self, on: bool) -> Self {
        self.stacked = on;
        self
    }

    /// The card's style ([`CardStyle::Raised`] unless told otherwise).
    pub fn style(mut self, style: CardStyle) -> Self {
        self.style = style;
        self
    }

    /// A close button in the corner, named `label`, that runs `f`.
    pub fn dismiss(
        mut self,
        label: impl Into<String>,
        f: impl Fn(&mut S, &mut Act) + 'static,
    ) -> Self {
        self.dismiss = Some((label.into(), Rc::new(f)));
        self
    }

    /// Builds the panel.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let dark = t.scheme.is_dark();
        let accent = tone_color(t, self.tone);
        let key = self.key.as_str().to_string();
        let name = self.title.clone().unwrap_or_else(|| self.message.clone());
        let centered = self.stacked || self.panel_style == MascotPanelStyle::HeroSpotlight;
        let mut words = col()
            .grow(if centered { 0.0 } else { 1.0 })
            .min_w(0.0)
            .gap(t.spacing.s1)
            .align(if centered {
                Align::Center
            } else {
                Align::Start
            });
        if self.title.is_some() || self.badge.is_some() {
            let mut head = row().align(Align::Center).gap(t.spacing.s2);
            if let Some(title) = self.title {
                head = head.child(
                    text(title)
                        .font_size(if self.panel_style == MascotPanelStyle::HeroSpotlight {
                            t.text.lg.size
                        } else {
                            t.text.md.size
                        })
                        .weight(t.text.weight.semibold)
                        .color(c.text_strong),
                );
            }
            if let Some(badge) = self.badge {
                head = head.child(
                    Tag::new(badge)
                        .tone(self.tone)
                        .size(TagSize::XSmall)
                        .build(cx),
                );
            }
            words = words.child(head);
        }
        words = words.child(
            text(self.message)
                .key(format!("{key}:message"))
                .live(Live::Polite)
                .font_size(t.text.sm.size)
                .text_align(if centered {
                    TextAlign::Center
                } else {
                    TextAlign::Start
                })
                .color(c.text_body),
        );
        let inline_actions = matches!(
            self.panel_style,
            MascotPanelStyle::Banner | MascotPanelStyle::FloatingDock
        );
        let actions_row = (!self.actions.is_empty()).then(|| {
            let mut r = row()
                .key(format!("{key}:actions"))
                .align(Align::Center)
                .gap(t.spacing.s2)
                .shrink(0.0)
                .children(self.actions);
            if !inline_actions {
                r = r.pad_edges(weft::Edges {
                    top: t.spacing.s2,
                    ..weft::Edges::default()
                });
            }
            r
        });
        let (words, trailing_actions) = if inline_actions {
            (words, actions_row)
        } else if let Some(act) = actions_row {
            (words.child(act), None)
        } else {
            (words, None)
        };
        let mascot = row()
            .key(format!("{key}:mascot"))
            .shrink(0.0)
            .center()
            .child(self.mascot);
        let dismiss_btn = self.dismiss.map(|(label, f)| {
            IconButton::new(format!("{key}:dismiss"), label, Builtin::Close)
                .size(ButtonSize::XSmall)
                .tone(Tone::Neutral)
                .on_press(move |s, a| f(s, a))
                .build(cx)
        });
        match self.panel_style {
            MascotPanelStyle::Card => {
                let body = if self.stacked {
                    col()
                        .w_full()
                        .align(Align::Center)
                        .gap(t.spacing.s3)
                        .child(mascot)
                        .child(words)
                } else {
                    row()
                        .w_full()
                        .align(Align::Start)
                        .gap(t.spacing.s4)
                        .child(mascot)
                        .child(words)
                };
                let mut panel = col()
                    .key(key)
                    .role(Role::Group)
                    .label(name)
                    .w_full()
                    .pad(t.spacing.s4)
                    .child(body);
                if let Some(btn) = dismiss_btn {
                    panel = panel.child(btn.absolute().top(t.spacing.s2).right(t.spacing.s2));
                }
                card_frame(t, self.style, panel)
            }
            MascotPanelStyle::SpeechBubble => {
                let mut tail_path = Path::new();
                tail_path
                    .move_to(Point::new(10.0, 0.0))
                    .line_to(Point::new(0.0, 7.0))
                    .line_to(Point::new(10.0, 14.0))
                    .close();
                let bubble_fill = if dark { c.overlay } else { c.raised };
                let tail = path(tail_path)
                    .view_box(Rect::new(0.0, 0.0, 10.0, 14.0))
                    .size(10.0, 14.0)
                    .shrink(0.0)
                    .margin_edges(weft::Edges {
                        top: t.spacing.s4,
                        ..weft::Edges::default()
                    })
                    .path_fill(bubble_fill)
                    .path_stroke(c.line, 1.0)
                    .a11y_hidden(true);
                let mut bubble = col()
                    .grow(1.0)
                    .min_w(0.0)
                    .pad(t.spacing.s4)
                    .radius(t.radii.large)
                    .fill(bubble_fill)
                    .border(1.0, c.line)
                    .child(words);
                if let Some(btn) = dismiss_btn {
                    bubble = bubble.child(btn.absolute().top(t.spacing.s2).right(t.spacing.s2));
                }
                row()
                    .key(key)
                    .role(Role::Group)
                    .label(name)
                    .w_full()
                    .align(Align::Start)
                    .gap(t.spacing.s2)
                    .child(mascot.margin_edges(weft::Edges {
                        top: t.spacing.s1,
                        ..weft::Edges::default()
                    }))
                    .child(
                        row()
                            .grow(1.0)
                            .min_w(0.0)
                            .align(Align::Start)
                            .gap(0.0)
                            .child(tail)
                            .child(bubble),
                    )
            }
            MascotPanelStyle::Banner => {
                let wash = accent.with_alpha(if dark { 0.14 } else { 0.08 });
                let rim = accent.with_alpha(if dark { 0.32 } else { 0.22 });
                let mut bar = row()
                    .key(key)
                    .role(Role::Group)
                    .label(name)
                    .w_full()
                    .align(Align::Center)
                    .gap(t.spacing.s3)
                    .pad_xy(t.spacing.s4, t.spacing.s3)
                    .radius(t.radii.large)
                    .fill(wash)
                    .border(1.0, rim)
                    .child(mascot)
                    .child(words);
                if let Some(act) = trailing_actions {
                    bar = bar.child(act);
                }
                if let Some(btn) = dismiss_btn {
                    bar = bar.child(btn);
                }
                bar
            }
            MascotPanelStyle::HeroSpotlight => {
                let glow_alpha = if dark { 0.24 } else { 0.16 };
                let glow = el()
                    .absolute()
                    .left(0.0)
                    .right(0.0)
                    .top(0.0)
                    .h(140.0)
                    .radial_gradient_at(
                        0.5,
                        0.25,
                        [
                            (0.0, accent.with_alpha(glow_alpha)),
                            (0.8, Color::TRANSPARENT),
                        ],
                    )
                    .ignore_pointer()
                    .a11y_hidden(true);
                let mut stage = col()
                    .key(key)
                    .role(Role::Group)
                    .label(name)
                    .w_full()
                    .clip()
                    .align(Align::Center)
                    .pad_xy(t.spacing.s5, t.spacing.s5)
                    .gap(t.spacing.s3)
                    .child(glow)
                    .child(mascot)
                    .child(words);
                if let Some(btn) = dismiss_btn {
                    stage = stage.child(btn.absolute().top(t.spacing.s2).right(t.spacing.s2));
                }
                card_frame(t, CardStyle::Elevated, stage)
            }
            MascotPanelStyle::FloatingDock => {
                let bg = if cx.reduce_transparency() {
                    c.raised
                } else {
                    c.raised.with_alpha(if dark { 0.78 } else { 0.84 })
                };
                let mut dock = row()
                    .key(key)
                    .role(Role::Group)
                    .label(name)
                    .align(Align::Center)
                    .gap(t.spacing.s3)
                    .pad_xy(t.spacing.s4, t.spacing.s2)
                    .radius(t.radii.pill)
                    .fill(bg)
                    .border(1.0, c.line_strong)
                    .child(mascot)
                    .child(words);
                if !cx.reduce_transparency() {
                    dock = dock.backdrop_blur(14.0);
                }
                if let Some(act) = trailing_actions {
                    dock = dock.child(act);
                }
                if let Some(btn) = dismiss_btn {
                    dock = dock.child(btn);
                }
                dock
            }
            MascotPanelStyle::SplitHeader => {
                let stage_bg = accent.with_alpha(if dark { 0.16 } else { 0.09 });
                let mut header = row()
                    .w_full()
                    .center()
                    .pad_xy(t.spacing.s4, t.spacing.s4)
                    .fill(stage_bg)
                    .child(mascot);
                if let Some(btn) = dismiss_btn {
                    header = header.child(btn.absolute().top(t.spacing.s2).right(t.spacing.s2));
                }
                let body = col().w_full().pad(t.spacing.s4).child(words);
                card_frame(
                    t,
                    self.style,
                    col()
                        .key(key)
                        .role(Role::Group)
                        .label(name)
                        .w_full()
                        .clip()
                        .child(header)
                        .child(el().w_full().h(1.0).fill(c.line))
                        .child(body),
                )
            }
        }
    }
}
