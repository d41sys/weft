//! Faces: a picture made from a name ([`GeneratedAvatar`]), a ring round a face
//! ([`PresenceRing`]), marks on its corners ([`AvatarWithBadge`]) and the place a person gives
//! their own picture ([`AvatarUpload`]).

use std::f32::consts::{PI, TAU};
use std::path::PathBuf;
use std::rc::Rc;

use weft::motion::Motion;
use weft::{
    Act, Align, Builtin, Cap, Color, Cx, DropPhase, El, Key, Path, Picture, Point, Rect, Repeat,
    Role, Transition, col, el, icon, image, path, row, text,
};

use crate::button::{Button, ButtonSize, ButtonVariant};
use crate::look::{
    Action, Handler, Press, Pressing, Travel, gentle, held, hover, mark_enter, mark_exit,
    pressable, quick, scaled, switch_in,
};

// ---- A ring round a face ----

/// What a [`PresenceRing`] says of a person.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RingState {
    /// There is something new to look at.
    #[default]
    New,
    /// It was looked at.
    Seen,
    /// They are on air now.
    Live,
}

/// The words of a [`PresenceRing`].
#[derive(Clone, Debug)]
pub struct RingLabels {
    /// Said of a ring with something new ("New story").
    pub new: String,
    /// Said of one looked at ("Seen").
    pub seen: String,
    /// Said of someone on air, and written under their face ("Live").
    pub live: String,
}

/// A face in a ring that says there is something new, that it was seen, or that the person is
/// live. Pressing it is how the app opens what there is.
pub struct PresenceRing<S> {
    key: Key,
    name: String,
    face: El<S>,
    size: f32,
    state: RingState,
    labels: RingLabels,
    on_press: Option<Action<S>>,
}

impl<S: 'static> PresenceRing<S> {
    /// A ring round `face`, a picture `size` px across of the person `name`.
    pub fn new(
        key: impl Into<Key>,
        name: impl Into<String>,
        face: El<S>,
        size: f32,
        labels: RingLabels,
    ) -> PresenceRing<S> {
        PresenceRing {
            key: key.into(),
            name: name.into(),
            face,
            size: if size.is_finite() {
                size.clamp(16.0, 1024.0)
            } else {
                40.0
            },
            state: RingState::New,
            labels,
            on_press: None,
        }
    }

    /// Which ring it wears.
    pub fn state(mut self, state: RingState) -> Self {
        self.state = state;
        self
    }

    /// Called when it is pressed.
    pub fn on_press(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_press = Some(Rc::new(f));
        self
    }

    /// Builds the ring and the face in it.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let k = self.key.clone();
        let s = self.size;
        // The face, a gap of 2, the ring of 2.5.
        let outer = s + 9.0;
        let mid = outer / 2.0;
        let ring = |width: f32| {
            let mut p = Path::new();
            p.arc(
                Point::new(mid, mid),
                mid - width / 2.0 - 0.25,
                mid - width / 2.0 - 0.25,
                -PI / 2.0,
                TAU,
            );
            path(p)
                .view_box(Rect::new(0.0, 0.0, outer, outer))
                .absolute()
                .left(0.0)
                .top(0.0)
                .size(outer, outer)
                .a11y_hidden(true)
        };
        let shown = |on: bool| if on { 1.0 } else { 0.0 };
        let state = self.state;
        let mut root = el()
            .key(self.key.clone())
            .size(outer, outer)
            .shrink(0.0)
            .radius(mid)
            .child(
                ring(2.5)
                    .key(format!("{k}:new"))
                    .path_stroke(c.accent, 2.5)
                    .opacity(shown(state == RingState::New))
                    .animate(gentle(t)),
            )
            .child(
                ring(1.5)
                    .key(format!("{k}:seen"))
                    .path_stroke(c.line_strong, 1.5)
                    .opacity(shown(state == RingState::Seen))
                    .animate(gentle(t)),
            )
            .child(
                ring(2.5)
                    .key(format!("{k}:live"))
                    .path_stroke(c.danger, 2.5)
                    .opacity(shown(state == RingState::Live))
                    .animate(gentle(t)),
            );
        if state == RingState::Live && !cx.reduced_motion() {
            // A second ring round it that breathes.
            root = root.child(
                ring(2.0)
                    .key(format!("{k}:pulse"))
                    .path_stroke(c.danger.with_alpha(0.45), 2.0)
                    .scale(1.14)
                    .enter(
                        Transition::new(Motion::ease(0.9).repeat(Repeat::Forever, true))
                            .opacity(0.15),
                    ),
            );
        }
        root = root.child(
            el().absolute()
                .left(4.5)
                .top(4.5)
                .size(s, s)
                .child(self.face.a11y_hidden(true)),
        );
        let words = match state {
            RingState::New => &self.labels.new,
            RingState::Seen => &self.labels.seen,
            RingState::Live => &self.labels.live,
        };
        if state == RingState::Live {
            let h = scaled(t, 16.0);
            root = root.child(
                row()
                    .key(format!("{k}:word"))
                    .absolute()
                    .left(-4.0)
                    .right(-4.0)
                    .bottom(-h / 2.0 + 2.0)
                    .justify(weft::Justify::Center)
                    .enter(mark_enter())
                    .exit(mark_exit(t))
                    .child(
                        row()
                            .h(h)
                            .pad_xy(5.0, 0.0)
                            .center()
                            .radius(t.radii.small.min(4.0))
                            .fill(crate::look::solid_danger_fill(t))
                            .border(1.5, c.raised)
                            .child(
                                text(self.labels.live.clone())
                                    .font_size(t.text.xs.size.min(11.0 * h / 16.0))
                                    .weight(t.text.weight.semibold)
                                    .color(Color::WHITE)
                                    .wrap(false),
                            ),
                    ),
            );
        }
        let name = cx.format(
            weft::strings::key::LABEL_STATUS,
            &[("label", &self.name), ("status", words)],
        );
        match self.on_press {
            Some(f) => {
                // Seen in the gap between the ring and the face.
                let root = root
                    .role(Role::Button)
                    .label(name)
                    .hover_fill(hover(t))
                    .pressed_fill(held(t))
                    .press(t, Press::Compact)
                    .on_press_with(move |s, a| f(s, a));
                pressable(t, root, false)
            }
            None => root.role(Role::Image).label(name),
        }
    }
}

// ---- Marks on the corners ----

/// A corner of a face, by the sides of the line.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AvatarSpot {
    /// Top, where the line starts.
    TopStart,
    /// Top, where the line ends.
    TopEnd,
    /// Bottom, where the line starts.
    BottomStart,
    /// Bottom, where the line ends.
    BottomEnd,
}

/// A face with small marks on its corners (a count, a flag, a role), each cut out from the
/// picture by a ring of the surface.
pub struct AvatarWithBadge<S> {
    key: Key,
    face: El<S>,
    size: f32,
    marks: Vec<(AvatarSpot, El<S>)>,
}

impl<S> AvatarWithBadge<S> {
    /// `face`, a picture `size` px across.
    pub fn new(key: impl Into<Key>, face: El<S>, size: f32) -> AvatarWithBadge<S> {
        AvatarWithBadge {
            key: key.into(),
            face,
            size: if size.is_finite() {
                size.clamp(16.0, 1024.0)
            } else {
                40.0
            },
            marks: Vec::new(),
        }
    }

    /// Puts `mark` on a corner; a later mark on the same corner takes its place. Give the mark
    /// the words a tool should hear.
    pub fn spot(mut self, spot: AvatarSpot, mark: El<S>) -> Self {
        self.marks.retain(|(at, _)| *at != spot);
        self.marks.push((spot, mark));
        self
    }

    /// Builds the face and its marks.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let s = self.size;
        let mut out = el()
            .key(self.key.clone())
            .size(s, s)
            .shrink(0.0)
            .child(self.face);
        for (spot, mark) in self.marks {
            let mark = row()
                .shrink(0.0)
                .key(format!(
                    "{}:spot-{}",
                    self.key,
                    match spot {
                        AvatarSpot::TopStart => "ts",
                        AvatarSpot::TopEnd => "te",
                        AvatarSpot::BottomStart => "bs",
                        AvatarSpot::BottomEnd => "be",
                    }
                ))
                .pad(2.0)
                .center()
                .radius(t.radii.pill)
                .fill(t.colors.raised)
                .enter(mark_enter())
                .exit(mark_exit(t))
                .child(mark);
            // The circle's edge at 45°, `(1 - cos 45°) / 2` of the side in from each side of
            // the box: a box from the corner to twice that far centres the mark on it.
            let side = s * (1.0 - std::f32::consts::FRAC_1_SQRT_2);
            let at = el().absolute().size(side, side).center().child(mark);
            out = out.child(match spot {
                AvatarSpot::TopStart => at.top(0.0).start(0.0),
                AvatarSpot::TopEnd => at.top(0.0).end(0.0),
                AvatarSpot::BottomStart => at.bottom(0.0).start(0.0),
                AvatarSpot::BottomEnd => at.bottom(0.0).end(0.0),
            });
        }
        out
    }
}

// ---- A person's own picture ----

/// The words of an [`AvatarUpload`].
#[derive(Clone, Debug)]
pub struct AvatarUploadLabels {
    /// What the round place holds, its name for tools ("Profile picture").
    pub name: String,
    /// The button while there is no picture ("Choose a picture").
    pub choose: String,
    /// The button while there is one ("Replace").
    pub replace: String,
    /// The button that takes it away ("Remove").
    pub remove: String,
    /// The button after a failure ("Try again").
    pub retry: String,
    /// The name of the ring while the picture is sent ("Uploading").
    pub uploading: String,
}

type Dropped<S> = Handler<S, Vec<PathBuf>>;

/// A round place for one picture: choose, replace or remove it, watch it being sent, and read
/// why it failed. The kit does no I/O: files dropped on it reach the app as paths.
pub struct AvatarUpload<S> {
    key: Key,
    labels: AvatarUploadLabels,
    picture: Option<Picture>,
    progress: Option<f32>,
    error: Option<(u64, String)>,
    size: f32,
    on_choose: Option<Action<S>>,
    on_remove: Option<Action<S>>,
    on_retry: Option<Action<S>>,
    on_drop: Option<Dropped<S>>,
}

impl<S: 'static> AvatarUpload<S> {
    /// An empty place.
    pub fn new(key: impl Into<Key>, labels: AvatarUploadLabels) -> AvatarUpload<S> {
        AvatarUpload {
            key: key.into(),
            labels,
            picture: None,
            progress: None,
            error: None,
            size: 88.0,
            on_choose: None,
            on_remove: None,
            on_retry: None,
            on_drop: None,
        }
    }

    /// The picture in it.
    pub fn picture(mut self, picture: Option<&Picture>) -> Self {
        self.picture = picture.cloned();
        self
    }

    /// How far the upload is, `0..=1`; `None` when none runs.
    pub fn progress(mut self, progress: Option<f32>) -> Self {
        self.progress = progress.map(|p| {
            if p.is_finite() {
                p.clamp(0.0, 1.0)
            } else {
                0.0
            }
        });
        self
    }

    /// The upload or the file was refused: why, and how many times so far (it shakes when the
    /// number changes).
    pub fn failed(mut self, error: Option<(u64, String)>) -> Self {
        self.error = error;
        self
    }

    /// The diameter in px, `48..=512`.
    pub fn size(mut self, px: f32) -> Self {
        if px.is_finite() {
            self.size = px.clamp(48.0, 512.0);
        }
        self
    }

    /// Called to open the app's file chooser.
    pub fn on_choose(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_choose = Some(Rc::new(f));
        self
    }

    /// Called to take the picture away.
    pub fn on_remove(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_remove = Some(Rc::new(f));
        self
    }

    /// Called to send it again after a failure.
    pub fn on_retry(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_retry = Some(Rc::new(f));
        self
    }

    /// Hears files dropped on the round place. Nothing is opened or read.
    pub fn on_drop(mut self, f: impl Fn(&mut S, &mut Act, Vec<PathBuf>) + 'static) -> Self {
        self.on_drop = Some(Rc::new(f));
        self
    }

    /// Builds the place and its buttons.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let k = self.key.clone();
        let s = self.size;
        let outer = s + 10.0;
        let mid = outer / 2.0;
        let failed = self.error.is_some();
        let busy = self.progress.is_some() && !failed;

        let face = match &self.picture {
            Some(p) => switch_in(
                format!("{k}:picture:{p:?}"),
                Travel::Zoom,
                t,
                image(p)
                    .fit(weft::ImageFit::Cover)
                    .size(s, s)
                    .radius(s / 2.0)
                    .clip()
                    .a11y_hidden(true),
            ),
            None => switch_in(
                format!("{k}:empty"),
                Travel::Zoom,
                t,
                el().size(s, s)
                    .radius(s / 2.0)
                    .center()
                    .fill(c.sunken)
                    .border(1.0, c.line_strong)
                    .child(
                        icon(Builtin::Camera)
                            .size((s * 0.26).min(40.0))
                            .color(c.text_muted)
                            .el(),
                    ),
            ),
        };
        let mut place = el()
            .key(format!("{k}:place"))
            .role(Role::Button)
            .label(self.labels.name.clone())
            .size(outer, outer)
            .shrink(0.0)
            .radius(mid)
            .press(t, Press::Card)
            .hover_group()
            .child(el().absolute().left(5.0).top(5.0).size(s, s).child(face));
        if !busy {
            // Over the picture, so that the pointer is answered on a photograph too.
            place = place.child(
                el().absolute()
                    .left(5.0)
                    .top(5.0)
                    .size(s, s)
                    .radius(s / 2.0)
                    .fill(if self.picture.is_some() {
                        Color::BLACK.with_alpha(0.25)
                    } else {
                        hover(t)
                    })
                    .show_on_hover()
                    .animate(quick(t)),
            );
        }
        // Sent: the picture is dimmed under the number while the ring fills.
        if busy {
            let p = self.progress.unwrap_or(0.0);
            place = place.value_text(cx.percent(f64::from(p), 0)).child(
                el().key(format!("{k}:veil"))
                    .absolute()
                    .left(5.0)
                    .top(5.0)
                    .size(s, s)
                    .radius(s / 2.0)
                    .center()
                    .fill(Color::BLACK.with_alpha(0.45))
                    .enter(Transition::fade(quick(t)))
                    .exit(Transition::fade(quick(t)))
                    .child(
                        text(cx.percent(f64::from(p), 0))
                            .font_size((s * 0.18).clamp(scaled(t, 12.0), scaled(t, 20.0)))
                            .weight(t.text.weight.semibold)
                            .color(Color::WHITE),
                    ),
            );
        }
        if busy || failed {
            let mut circle = Path::new();
            circle.arc(Point::new(mid, mid), mid - 1.5, mid - 1.5, -PI / 2.0, TAU);
            let ring = |circle: Path| {
                path(circle)
                    .view_box(Rect::new(0.0, 0.0, outer, outer))
                    .absolute()
                    .left(0.0)
                    .top(0.0)
                    .size(outer, outer)
                    .a11y_hidden(true)
            };
            place = place
                .child(ring(circle.clone()).path_stroke(c.line, 3.0))
                .child(
                    ring(circle)
                        .key(format!("{k}:ring"))
                        .path_stroke(if failed { c.danger } else { c.accent }, 3.0)
                        .stroke_cap(Cap::Round)
                        .trim(
                            0.0,
                            if failed {
                                1.0
                            } else {
                                self.progress.unwrap_or(0.0)
                            },
                        )
                        .animate(gentle(t))
                        .enter(Transition::fade(quick(t)).draw(0.0))
                        .exit(Transition::fade(quick(t))),
                );
        }
        if let Some(f) = self.on_choose.clone() {
            place = place.on_press_with(move |s, a| f(s, a));
        }
        if let Some(drop) = self.on_drop {
            place = place.on_drop_with(move |s, a, ev| {
                if ev.phase == DropPhase::Drop && !ev.paths.is_empty() {
                    drop(s, a, ev.paths.clone());
                }
            });
        }
        let place = pressable(t, place, false);

        let button = |id: &str, words: &str, variant, run: &Option<Action<S>>| {
            let mut b = Button::new(format!("{k}:{id}"), words.to_owned())
                .variant(variant)
                .size(ButtonSize::Compact);
            if let Some(f) = run.clone() {
                b = b.on_press(move |s, a| f(s, a));
            }
            b.build(cx)
        };
        let words = if self.picture.is_some() {
            &self.labels.replace
        } else {
            &self.labels.choose
        };
        let mut actions = row().gap(t.spacing.s2).align(Align::Center).child(button(
            "choose",
            words,
            ButtonVariant::Secondary,
            &self.on_choose,
        ));
        if failed && self.on_retry.is_some() {
            actions = actions.child(button(
                "retry",
                &self.labels.retry,
                ButtonVariant::Ghost,
                &self.on_retry,
            ));
        }
        if self.picture.is_some() && self.on_remove.is_some() {
            actions = actions.child(button(
                "remove",
                &self.labels.remove,
                ButtonVariant::Ghost,
                &self.on_remove,
            ));
        }
        let mut side = col().gap(t.spacing.s2).child(actions);
        let mut attempt = 0;
        if let Some((n, why)) = &self.error {
            attempt = *n;
            side = side.child(
                text(why.clone())
                    .key(format!("{k}:why"))
                    .role(Role::Alert)
                    .font_size(t.text.sm.size)
                    .color(c.danger)
                    .enter(crate::look::reveal_slip(-3.0))
                    .exit(mark_exit(t)),
            );
        }
        row()
            .key(self.key)
            .gap(t.spacing.s4)
            .align(Align::Center)
            .shake(attempt)
            .child(place)
            .child(side)
    }
}
