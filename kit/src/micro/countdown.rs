//! Parts that wait out a number of seconds, with a ring that drains on the renderer's clock:
//! [`UndoButton`], [`ResendButton`] and [`RevealKey`].

use std::rc::Rc;
use std::sync::LazyLock;

use weft::motion::Motion;
use weft::{
    Act, Builtin, Color, Cx, El, Family, Icon, Key, Role, Shader, el, icon, row, shader, text,
};

use super::media::clock_words;
use super::{Cross, face_button, faces, hugging_faces};
use crate::button::{ButtonSize, ButtonVariant, CopyButton, skin};
use crate::choice::Tone;
use crate::effects::CountdownModel;
use crate::look::{Action, Inset, tone_ink};

/// A wait of some seconds: a chance to undo, the time before a code can be sent again, how
/// long a secret stays shown. Keep one in the state and bind the part to it; it counts while
/// the part is on screen.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CooldownModel {
    clock: CountdownModel,
    total: f64,
    run: u64,
}

impl CooldownModel {
    /// Starts a wait of `seconds` (none for a number that is not above zero).
    pub fn start(&mut self, seconds: f64) {
        self.clock.set(seconds);
        self.total = self.clock.remaining();
        self.run = self.run.wrapping_add(1);
    }

    /// Ends the wait now, without it having run out.
    pub fn stop(&mut self) {
        self.clock.set(0.0);
    }

    /// Whether a wait is going on.
    pub fn is_running(&self) -> bool {
        !self.clock.is_done()
    }

    /// Whole seconds left: a second that has begun counts until it is over.
    pub fn seconds_left(&self) -> u64 {
        self.clock.seconds()
    }

    /// Lets `seconds` go by; true when this ended the wait.
    fn tick(&mut self, seconds: f32) -> bool {
        self.clock.tick(f64::from(seconds))
    }
}

/// `root` counting down the model `get` finds while it runs; `done` runs once when it is up.
fn counting<S: 'static>(
    root: El<S>,
    model: &CooldownModel,
    tick: impl Fn(&mut S, f32) -> bool + 'static,
    done: Option<Action<S>>,
) -> El<S> {
    if !model.is_running() {
        return root;
    }
    root.on_interval_with(1.0, move |s, a| {
        if tick(s, a.elapsed())
            && let Some(f) = &done
        {
            f(s, a);
        }
    })
}

static RING: LazyLock<Shader> =
    LazyLock::new(|| Shader::picture(include_str!("ring.wgsl")).expect("the ring shader compiles"));

/// A ring `size` px across that shows what is left of the wait, draining without running the
/// view. Under reduced motion it steps with each second.
fn drain_ring<S>(key: &str, size: f32, model: &CooldownModel, ink: Color) -> El<S> {
    let rgba = |c: Color| [c.r, c.g, c.b, c.a];
    let gone = (model.total - model.clock.remaining()).max(0.0);
    let values = [gone as f32, model.total as f32, 2.0]
        .into_iter()
        .chain(rgba(ink))
        .chain(rgba(ink.with_alpha(0.2)));
    shader(&RING)
        .key(format!("{key}:ring:{}", model.run))
        .shader_values(values)
        .shader_plays(true)
        .size(size, size)
        .shrink(0.0)
        .a11y_hidden(true)
}

/// The words and picture of one face of a button.
fn label_face<S>(cx: &Cx, size: ButtonSize, lead: El<S>, words: &str, ink: Color) -> El<S> {
    let t = cx.theme();
    row().center().gap(size.gap(t)).child(lead).child(
        text(words.to_string())
            .font_size(size.text(t))
            .weight(t.text.weight.medium)
            .color(ink)
            .wrap(false),
    )
}

/// The words of an [`UndoButton`].
#[derive(Clone, Debug)]
pub struct UndoLabels {
    /// What the press does ("Archive", "Delete").
    pub action: String,
    /// The chance to take it back ("Undo").
    pub undo: String,
}

/// A button for an action that can be taken back for a few seconds. Pressed, it runs
/// [`UndoButton::on_act`] and turns into "undo" with a ring that drains and the seconds left;
/// pressed again in that time it runs [`UndoButton::on_undo`], and when the time is up it runs
/// [`UndoButton::on_expire`], where the app makes the action final. The time counts while the
/// button is on screen.
pub struct UndoButton<S> {
    key: Key,
    labels: UndoLabels,
    model: CooldownModel,
    get: fn(&mut S) -> &mut CooldownModel,
    window: f64,
    glyph: Icon,
    danger: bool,
    act: Option<Action<S>>,
    undo: Option<Action<S>>,
    expire: Option<Action<S>>,
}

impl<S: 'static> UndoButton<S> {
    /// A button bound to the wait `get` finds, five seconds long unless told otherwise.
    pub fn new(
        key: impl Into<Key>,
        labels: UndoLabels,
        model: &CooldownModel,
        get: fn(&mut S) -> &mut CooldownModel,
    ) -> UndoButton<S> {
        UndoButton {
            key: key.into(),
            labels,
            model: *model,
            get,
            window: 5.0,
            glyph: Builtin::Trash.into(),
            danger: false,
            act: None,
            undo: None,
            expire: None,
        }
    }

    /// Seconds there are to take it back.
    pub fn window(mut self, seconds: f64) -> Self {
        if seconds.is_finite() {
            self.window = seconds.clamp(1.0, 600.0);
        }
        self
    }

    /// The picture before the action's word (a bin unless told otherwise).
    pub fn icon(mut self, glyph: impl Into<Icon>) -> Self {
        self.glyph = glyph.into();
        self
    }

    /// Draws the action in the danger tone.
    pub fn danger(mut self, on: bool) -> Self {
        self.danger = on;
        self
    }

    /// Runs when the action is taken.
    pub fn on_act(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.act = Some(Rc::new(f));
        self
    }

    /// Runs when it is taken back in time.
    pub fn on_undo(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.undo = Some(Rc::new(f));
        self
    }

    /// Runs once when the time to take it back is up.
    pub fn on_expire(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.expire = Some(Rc::new(f));
        self
    }

    /// Builds the button.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let size = ButtonSize::Medium;
        let k = self.key.as_str().to_string();
        let pending = self.model.is_running();
        let ink = skin(t, ButtonVariant::Secondary, self.danger).ink;
        let ring_side = 20.0;
        let line = size.line(t).max(ring_side);

        let act_face = label_face(
            cx,
            size,
            icon(self.glyph).size(size.glyph()).color(ink).el(),
            &self.labels.action,
            ink,
        );
        let strong = t.colors.text_strong;
        let dial = el()
            .size(ring_side, ring_side)
            .shrink(0.0)
            .center()
            .child(
                drain_ring(&k, ring_side, &self.model, strong)
                    .absolute()
                    .left(0.0)
                    .top(0.0),
            )
            .child(
                text(self.model.seconds_left().to_string())
                    .font_size(t.text.xs.size - 1.0)
                    .weight(t.text.weight.semibold)
                    .color(strong)
                    .tabular_nums()
                    .a11y_hidden(true),
            );
        let undo_face = label_face(cx, size, dial, &self.labels.undo, strong);

        let (get, window) = (self.get, self.window);
        let (act, undo) = (self.act, self.undo);
        let press: Action<S> = Rc::new(move |s, a| {
            if get(s).is_running() {
                get(s).stop();
                if let Some(f) = &undo {
                    f(s, a);
                }
            } else {
                get(s).start(window);
                if let Some(f) = &act {
                    f(s, a);
                }
            }
        });
        let name = if pending {
            self.labels.undo.clone()
        } else {
            self.labels.action.clone()
        };
        let slot = hugging_faces(
            &k,
            cx,
            line,
            usize::from(pending),
            Cross::Words,
            vec![act_face, undo_face],
        );
        let mut b = face_button(
            cx,
            self.key,
            name,
            ButtonVariant::Secondary,
            size,
            false,
            slot,
            Some(press),
        );
        if pending {
            b = b.value_text(self.model.seconds_left().to_string());
        }
        counting(
            b,
            &self.model,
            move |s, secs| get(s).tick(secs),
            self.expire,
        )
    }
}

/// The words of a [`ResendButton`].
#[derive(Clone, Debug)]
pub struct ResendLabels {
    /// The press that sends again ("Resend code").
    pub resend: String,
    /// Before the time left ("Resend in").
    pub waiting: String,
}

/// A button to send a code again: it rests while a wait counts down, with a draining ring and
/// the time left, and is ready when the wait is over. A press runs [`ResendButton::on_resend`]
/// and starts the next wait. Start the model yourself when the first code is sent.
pub struct ResendButton<S> {
    key: Key,
    labels: ResendLabels,
    model: CooldownModel,
    get: fn(&mut S) -> &mut CooldownModel,
    cooldown: f64,
    resend: Option<Action<S>>,
}

impl<S: 'static> ResendButton<S> {
    /// A button bound to the wait `get` finds, thirty seconds between sends unless told
    /// otherwise.
    pub fn new(
        key: impl Into<Key>,
        labels: ResendLabels,
        model: &CooldownModel,
        get: fn(&mut S) -> &mut CooldownModel,
    ) -> ResendButton<S> {
        ResendButton {
            key: key.into(),
            labels,
            model: *model,
            get,
            cooldown: 30.0,
            resend: None,
        }
    }

    /// Seconds between sends.
    pub fn cooldown(mut self, seconds: f64) -> Self {
        if seconds.is_finite() {
            self.cooldown = seconds.max(0.0);
        }
        self
    }

    /// Runs when the code is asked for again.
    pub fn on_resend(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.resend = Some(Rc::new(f));
        self
    }

    /// Builds the button.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let size = ButtonSize::Medium;
        let k = self.key.as_str().to_string();
        let waiting = self.model.is_running();
        let ink = t.colors.text_strong;
        let muted = t.colors.text_muted;
        let left = clock_words(self.model.seconds_left());
        let line = size.line(t).max(20.0);

        let ready = label_face(
            cx,
            size,
            icon(Builtin::Mail).size(size.glyph()).color(ink).el(),
            &self.labels.resend,
            ink,
        );
        let wait = label_face(
            cx,
            size,
            drain_ring(&k, size.glyph(), &self.model, muted),
            &self.labels.waiting,
            muted,
        )
        .child(
            text(left.clone())
                .font_size(size.text(t))
                .weight(t.text.weight.medium)
                .color(ink)
                .tabular_nums()
                .wrap(false),
        );
        let slot = faces(
            &k,
            cx,
            line,
            usize::from(waiting),
            Cross::Words,
            0.0,
            vec![ready, wait],
        );
        let (get, cooldown, resend) = (self.get, self.cooldown, self.resend);
        let press: Option<Action<S>> = (!waiting).then(|| {
            Rc::new(move |s: &mut S, a: &mut Act| {
                get(s).start(cooldown);
                if let Some(f) = &resend {
                    f(s, a);
                }
            }) as Action<S>
        });
        let name = if waiting {
            format!("{} {left}", self.labels.waiting)
        } else {
            self.labels.resend.clone()
        };
        let b = face_button(
            cx,
            self.key,
            name,
            ButtonVariant::Secondary,
            size,
            false,
            slot,
            press,
        );
        counting(b, &self.model, move |s, secs| get(s).tick(secs), None)
    }
}

/// What a [`RevealKey`] remembers: how long it stays shown, and whether it was just copied.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RevealKeyModel {
    window: CooldownModel,
    copied: bool,
}

impl RevealKeyModel {
    /// Whether the secret is shown now.
    pub fn is_revealed(&self) -> bool {
        self.window.is_running()
    }

    /// Whether it was copied a moment ago.
    pub fn is_copied(&self) -> bool {
        self.copied
    }

    /// Hides the secret.
    pub fn hide(&mut self) {
        self.window.stop();
    }
}

/// The words of a [`RevealKey`].
#[derive(Clone, Debug)]
pub struct RevealKeyLabels {
    /// What the secret is ("Secret key").
    pub name: String,
    /// The press that shows it.
    pub reveal: String,
    /// The press that hides it.
    pub hide: String,
    /// The press that copies it.
    pub copy: String,
    /// Said of the copy button once it has copied.
    pub copied: String,
}

/// A secret in a frame: hidden but for its last characters, shown for a few seconds when
/// asked (the ring round the eye drains), and copied without being shown. The secret is not
/// in the tree a tool reads while it is hidden.
pub struct RevealKey<S> {
    key: Key,
    labels: RevealKeyLabels,
    secret: String,
    model: RevealKeyModel,
    get: fn(&mut S) -> &mut RevealKeyModel,
    seconds: f64,
    keep: usize,
}

impl<S: 'static> RevealKey<S> {
    /// The `secret`, bound to the model `get` finds; shown for eight seconds at a time with
    /// its last four characters left in sight, unless told otherwise.
    pub fn new(
        key: impl Into<Key>,
        labels: RevealKeyLabels,
        secret: impl Into<String>,
        model: &RevealKeyModel,
        get: fn(&mut S) -> &mut RevealKeyModel,
    ) -> RevealKey<S> {
        RevealKey {
            key: key.into(),
            labels,
            secret: secret.into(),
            model: *model,
            get,
            seconds: 8.0,
            keep: 4,
        }
    }

    /// Seconds it stays shown.
    pub fn reveal_for(mut self, seconds: f64) -> Self {
        if seconds.is_finite() {
            self.seconds = seconds.clamp(1.0, 600.0);
        }
        self
    }

    /// How many characters at its end stay in sight while it is hidden.
    pub fn show_last(mut self, chars: usize) -> Self {
        self.keep = chars;
        self
    }

    /// Builds the frame with the secret, the eye and the copy button.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let k = self.key.as_str().to_string();
        let shown = self.model.is_revealed();
        let inset = Inset::control(t, true);
        let count = self.secret.chars().count();
        // At most half of it stays in sight, however short it is.
        let keep = self.keep.min(count / 2);
        let masked: String = std::iter::repeat_n('•', count - keep)
            .chain(self.secret.chars().skip(count - keep))
            .collect();
        let value = |words: String| {
            text(words)
                .family(Family::Mono)
                .font_size(t.text.sm.size)
                .color(c.text_strong)
                .max_lines(1)
        };
        // Both faces have a character for each of the secret's, so the frame keeps its width.
        let plain = value(if shown {
            self.secret.clone()
        } else {
            masked.clone()
        });
        let words = faces(
            &format!("{k}:value"),
            cx,
            t.text.sm.line.max(t.text.sm.size * 1.4),
            usize::from(shown),
            Cross::Words,
            0.0,
            vec![value(masked), plain],
        );

        let glyph = |g: Builtin| {
            icon(g)
                .size(ButtonSize::Compact.glyph())
                .color(c.text_muted)
                .el()
        };
        let eye = faces(
            &format!("{k}:eye"),
            cx,
            ButtonSize::Compact.glyph(),
            usize::from(shown),
            Cross::Glyph,
            0.0,
            vec![glyph(Builtin::Eye), glyph(Builtin::EyeOff)],
        );
        let side = ButtonSize::Compact.height();
        let mut dial = el().size(side - 4.0, side - 4.0).center().child(eye);
        if shown {
            dial = dial.child(
                drain_ring(
                    &k,
                    side - 4.0,
                    &self.model.window,
                    tone_ink(t, Tone::Accent),
                )
                .absolute()
                .left(0.0)
                .top(0.0),
            );
        }
        let (get, seconds) = (self.get, self.seconds);
        let toggle: Action<S> = Rc::new(move |s, _| {
            let m = get(s);
            if m.is_revealed() {
                m.hide();
            } else {
                m.window.start(seconds);
            }
        });
        let eye_button = face_button(
            cx,
            format!("{k}:eye"),
            if shown {
                self.labels.hide.clone()
            } else {
                self.labels.reveal.clone()
            },
            ButtonVariant::Ghost,
            ButtonSize::Compact,
            false,
            dial,
            Some(toggle),
        )
        .pad_xy(0.0, 0.0)
        .w(side);

        let copy_key = format!("{k}:copy");
        let settle = copy_key.clone();
        let copy = CopyButton::new(
            copy_key,
            if self.model.copied {
                self.labels.copied.clone()
            } else {
                self.labels.copy.clone()
            },
            self.secret,
            self.model.copied,
        )
        .on_copy(move |s: &mut S, a| {
            get(s).copied = true;
            a.after(settle.clone(), 1.6, move |s: &mut S, _| {
                get(s).copied = false
            });
        })
        .build(cx);

        let root = row()
            .key(self.key)
            .role(Role::Group)
            .label(self.labels.name)
            .h(inset.frame(side))
            .min_w(0.0)
            .align(weft::Align::Center)
            .gap(inset.pad(1.0))
            .pad_edges(weft::Edges {
                top: inset.pad(1.0),
                right: inset.pad(1.0),
                bottom: inset.pad(1.0),
                left: t.spacing.s3,
            })
            .fill(c.sunken)
            .border(1.0, c.line)
            .radius(inset.outer())
            .animate(Motion::ease(t.motion.fast))
            .child(
                // Too narrow for the whole secret, it keeps its end in sight.
                row()
                    .min_w(0.0)
                    .justify(weft::Justify::End)
                    .clip()
                    .margin_edges(weft::Edges {
                        top: 0.0,
                        right: t.spacing.s2,
                        bottom: 0.0,
                        left: 0.0,
                    })
                    .child(words),
            )
            .child(eye_button)
            .child(copy);
        counting(
            root,
            &self.model.window,
            move |s, secs| get(s).window.tick(secs),
            None,
        )
    }
}
