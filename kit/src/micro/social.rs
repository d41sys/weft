//! What a person does to a post or a person: [`ClapButton`], [`LikeButton`], [`FollowButton`]
//! and [`VoteButtons`].

use std::f32::consts::TAU;
use std::rc::Rc;

use weft::motion::{Motion, Transition};
use weft::{Act, Builtin, Color, ColorExt, Cx, El, Key, KeyEvent, Live, Role, el, icon, row, text};

use super::swap::filled_heart;
use super::{Cross, PulseModel, RestModel, face_button, faces, pulse, reach_cover};
use crate::RollingText;
use crate::button::{ButtonSize, ButtonVariant, skin};
use crate::choice::Tone;
use crate::look::{
    Action, Handler, Inset, more_words, pop_spring, quick, scaled, tone_ink, tone_tint,
};

/// A count in few characters: the value, how many decimals it is written with, and the step it
/// is in (0 as it is, 1 thousands, 2 millions).
pub fn short_count(n: u64) -> (f64, usize, usize) {
    if n < 1000 {
        return (n as f64, 0, 0);
    }
    // Past here a thousand thousands would round up to "1000" of them.
    let (unit, step) = if n < 999_950 {
        (1_000.0, 1)
    } else {
        (1_000_000.0, 2)
    };
    let tenths = (n as f64 / unit * 10.0).round() / 10.0;
    let decimals = usize::from(tenths.fract() != 0.0 && tenths < 100.0);
    (tenths, decimals, step)
}

/// The count `n` in the app's number format, shortened when the two suffixes are given.
fn count_text(cx: &Cx, n: u64, suffixes: Option<&(String, String)>) -> String {
    let Some((thousand, million)) = suffixes else {
        return cx.number(n as f64, 0);
    };
    let (value, decimals, step) = short_count(n);
    let suffix = match step {
        1 => thousand.as_str(),
        2 => million.as_str(),
        _ => "",
    };
    format!("{}{suffix}", cx.number(value, decimals))
}

fn rolling<S>(cx: &Cx, key: String, words: String, font: f32, ink: Color) -> El<S> {
    RollingText::new(key, words)
        .font_size(font)
        .color(ink)
        .build(cx)
}

/// The words of a [`ClapButton`].
#[derive(Clone, Debug)]
pub struct ClapLabels {
    /// The press ("Clap").
    pub clap: String,
    /// After a count of thousands ("K").
    pub thousand: String,
    /// After a count of millions ("M").
    pub million: String,
}

/// A round button pressed many times over: each press pops the picture, a "+n" floats up with
/// the presses of the burst, and the count beside it rolls.
pub struct ClapButton<S> {
    key: Key,
    labels: ClapLabels,
    total: u64,
    model: PulseModel,
    get: fn(&mut S) -> &mut PulseModel,
    mine: u32,
    max: u32,
    clap: Option<Action<S>>,
}

impl<S: 'static> ClapButton<S> {
    /// A button for `total` claps in all, bound to the model `get` finds.
    pub fn new(
        key: impl Into<Key>,
        labels: ClapLabels,
        total: u64,
        model: &PulseModel,
        get: fn(&mut S) -> &mut PulseModel,
    ) -> ClapButton<S> {
        ClapButton {
            key: key.into(),
            labels,
            total,
            model: *model,
            get,
            mine: 0,
            max: 50,
            clap: None,
        }
    }

    /// How many of them are this person's, and how many one person may give.
    pub fn mine(mut self, mine: u32, max: u32) -> Self {
        self.mine = mine;
        self.max = max;
        self
    }

    /// Runs on each press that counts; add one to the total and to `mine`.
    pub fn on_clap(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.clap = Some(Rc::new(f));
        self
    }

    /// Builds the button and its count.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let k = self.key.as_str().to_string();
        let size = ButtonSize::Large;
        let side = size.resolved_height(t);
        let burst = self.model.burst();
        let given = self.mine > 0;
        let full = self.mine >= self.max;
        let ink = if given {
            tone_ink(t, Tone::Accent)
        } else {
            c.text_strong
        };
        // A new picture for each press, so each one pops.
        let hand = icon(Builtin::Sparkle)
            .size(size.glyph())
            .color(ink)
            .el()
            .key(format!("{k}:hand:{}", self.model.run))
            .enter(Transition::new(pop_spring()).scale(0.6));
        let (get, clap) = (self.get, self.clap);
        let name = format!("{k}:burst");
        let press: Action<S> = Rc::new(move |s, a| {
            pulse(s, a, name.clone(), 0.9, get);
            if !full && let Some(f) = &clap {
                f(s, a);
            }
        });
        let mut button = face_button(
            cx,
            format!("{k}:press"),
            self.labels.clap.clone(),
            ButtonVariant::Outline,
            size,
            false,
            el().size(size.glyph(), size.glyph()).child(hand),
            Some(press),
        )
        .pad_xy(0.0, 0.0)
        .w(side)
        .radius(side / 2.0)
        .value_text(cx.number(self.total as f64, 0));
        if given {
            button = button.fill(tone_tint(t, Tone::Accent));
        }

        let mut stage = el().shrink(0.0).child(button);
        if burst > 0 {
            let more = if full { self.max } else { burst };
            let high = scaled(t, 20.0);
            stage = stage.child(
                row()
                    .absolute()
                    .left(-8.0)
                    .right(-8.0)
                    .top(-high - 6.0)
                    .justify(weft::Justify::Center)
                    .ignore_pointer()
                    .a11y_hidden(true)
                    .key(format!("{k}:float"))
                    .enter(Transition::fade(pop_spring()).offset(0.0, 10.0).scale(0.6))
                    .exit(Transition::fade(Motion::ease(0.25)).offset(0.0, -10.0))
                    .child(
                        row()
                            .key(format!("{k}:plus"))
                            .h(high)
                            .pad_xy(t.spacing.s2, 0.0)
                            .center()
                            .radius(t.radii.pill)
                            .fill(c.accent)
                            .child(
                                text(more_words(cx, more as usize))
                                    .font_size(t.text.xs.size)
                                    .weight(t.text.weight.semibold)
                                    .color(c.on_accent)
                                    .tabular_nums(),
                            ),
                    ),
            );
        }
        let suffixes = (self.labels.thousand, self.labels.million);
        row()
            .key(self.key)
            .shrink(0.0)
            .align(weft::Align::Center)
            .gap(t.spacing.s3)
            .child(stage)
            .child(rolling(
                cx,
                format!("{k}:count"),
                count_text(cx, self.total, Some(&suffixes)),
                t.text.sm.size,
                c.text_muted,
            ))
    }
}

/// A heart that fills with a burst, and a count that rolls.
pub struct LikeButton<S> {
    key: Key,
    label: String,
    liked: bool,
    model: PulseModel,
    get: fn(&mut S) -> &mut PulseModel,
    count: Option<u64>,
    suffixes: Option<(String, String)>,
    change: Option<Handler<S, bool>>,
}

impl<S: 'static> LikeButton<S> {
    /// A heart named `label`, `liked` or not, bound to the model `get` finds.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        liked: bool,
        model: &PulseModel,
        get: fn(&mut S) -> &mut PulseModel,
    ) -> LikeButton<S> {
        LikeButton {
            key: key.into(),
            label: label.into(),
            liked,
            model: *model,
            get,
            count: None,
            suffixes: None,
            change: None,
        }
    }

    /// How many like it, shown beside the heart.
    pub fn count(mut self, count: u64) -> Self {
        self.count = Some(count);
        self
    }

    /// Writes large counts short, with these after thousands and millions.
    pub fn short(mut self, thousand: impl Into<String>, million: impl Into<String>) -> Self {
        self.suffixes = Some((thousand.into(), million.into()));
        self
    }

    /// Runs with whether a press asks to like it.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, bool) + 'static) -> Self {
        self.change = Some(Rc::new(f));
        self
    }

    /// Builds the button.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let k = self.key.as_str().to_string();
        let size = ButtonSize::Medium;
        let glyph = size.glyph() + 2.0;
        let liked = self.liked;
        let rose = c.danger;
        let hearts = faces(
            &k,
            cx,
            glyph,
            usize::from(liked),
            Cross::Glyph,
            0.0,
            vec![
                icon(Builtin::Heart).size(glyph).color(c.text_muted).el(),
                icon(filled_heart()).size(glyph).color(rose).el(),
            ],
        );
        let mut mark = el().size(glyph, glyph).shrink(0.0).child(hearts);
        if liked && self.model.burst() > 0 && !cx.reduced_motion() {
            mark = burst(mark, &k, self.model.run, glyph, rose, c.warning);
        }
        let line = size.line(t).max(glyph);
        let mut face = row().h(line).center().gap(size.gap(t)).child(mark);
        if let Some(n) = self.count {
            face = face.child(rolling(
                cx,
                format!("{k}:count"),
                count_text(cx, n, self.suffixes.as_ref()),
                size.text(t),
                if liked {
                    tone_ink(t, Tone::Danger)
                } else {
                    c.text_muted
                },
            ));
        }
        let (get, change) = (self.get, self.change);
        let name = format!("{k}:burst");
        let press: Action<S> = Rc::new(move |s, a| {
            if liked {
                get(s).settle();
            } else {
                pulse(s, a, name.clone(), 0.7, get);
            }
            if let Some(f) = &change {
                f(s, a, !liked);
            }
        });
        let mut b = face_button(
            cx,
            self.key,
            self.label,
            ButtonVariant::Ghost,
            size,
            false,
            face,
            Some(press),
        )
        .checked(liked);
        if let Some(n) = self.count {
            b = b.value_text(cx.number(n as f64, 0));
        }
        b
    }
}

/// Dots flung out from the middle of `mark`, once for each `run`.
fn burst<S>(mut mark: El<S>, key: &str, run: u64, side: f32, a: Color, b: Color) -> El<S> {
    const DOTS: usize = 8;
    let reach = side * 1.05;
    for i in 0..DOTS {
        let angle = i as f32 / DOTS as f32 * TAU;
        let (dx, dy) = (angle.sin() * reach, -angle.cos() * reach);
        let dot = if i % 2 == 0 { 4.0 } else { 3.0 };
        let at = (side - dot) / 2.0;
        mark = mark.child(
            el().key(format!("{key}:spark:{run}:{i}"))
                .absolute()
                .left(at + dx)
                .top(at + dy)
                .size(dot, dot)
                .radius(dot / 2.0)
                .fill(if i % 2 == 0 { a } else { b })
                .a11y_hidden(true)
                .enter(
                    Transition::fade(Motion::ease(0.45))
                        .offset(-dx * 0.75, -dy * 0.75)
                        .scale(0.4),
                )
                .exit(
                    Transition::fade(Motion::ease(0.3))
                        .offset(dx * 0.2, dy * 0.2)
                        .scale(0.4),
                ),
        );
    }
    mark
}

/// The words of a [`FollowButton`].
#[derive(Clone, Debug)]
pub struct FollowLabels {
    /// The press that follows ("Follow").
    pub follow: String,
    /// While followed ("Following").
    pub following: String,
    /// Shown when the pointer is on a followed one ("Unfollow").
    pub unfollow: String,
}

/// Follow, then following; on a followed one the pointer or the keyboard shows that a press
/// unfollows. The width holds through all three.
pub struct FollowButton<S> {
    key: Key,
    labels: FollowLabels,
    following: bool,
    model: RestModel,
    get: fn(&mut S) -> &mut RestModel,
    size: ButtonSize,
    change: Option<Handler<S, bool>>,
}

impl<S: 'static> FollowButton<S> {
    /// A button that is `following` or not, bound to the model `get` finds.
    pub fn new(
        key: impl Into<Key>,
        labels: FollowLabels,
        following: bool,
        model: &RestModel,
        get: fn(&mut S) -> &mut RestModel,
    ) -> FollowButton<S> {
        FollowButton {
            key: key.into(),
            labels,
            following,
            model: *model,
            get,
            size: ButtonSize::Small,
            change: None,
        }
    }

    /// The button's size.
    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }

    /// Runs with whether a press asks to follow.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, bool) + 'static) -> Self {
        self.change = Some(Rc::new(f));
        self
    }

    /// Builds the button.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let size = self.size;
        let k = self.key.as_str().to_string();
        let following = self.following;
        let on_accent = skin(t, ButtonVariant::Primary, false).ink;
        let strong = c.text_strong;
        let danger = tone_ink(t, Tone::Danger);
        let face = |g: Builtin, words: &str, ink: Color| {
            row()
                .center()
                .gap(size.gap(t))
                .child(icon(g).size(size.glyph()).color(ink).el())
                .child(
                    text(words.to_string())
                        .font_size(size.text(t))
                        .weight(t.text.weight.medium)
                        .color(ink)
                        .wrap(false),
                )
        };
        let unfollow = || face(Builtin::Close, &self.labels.unfollow, danger);
        // The offer to unfollow is never the shown face; it is there for its width.
        let slot = faces(
            &k,
            cx,
            size.line(t).max(size.glyph()),
            usize::from(following),
            Cross::Words,
            0.0,
            vec![
                face(Builtin::Plus, &self.labels.follow, on_accent),
                face(Builtin::Check, &self.labels.following, strong),
                unfollow(),
            ],
        );
        let (name, variant) = if following {
            (self.labels.following.clone(), ButtonVariant::Outline)
        } else {
            (self.labels.follow.clone(), ButtonVariant::Primary)
        };
        let (get, change) = (self.get, self.change);
        let press: Action<S> = Rc::new(move |s, a| {
            get(s).fresh = !following;
            if let Some(f) = &change {
                f(s, a, !following);
            }
        });
        let mut b = face_button(cx, self.key, name, variant, size, false, slot, Some(press))
            .role(Role::Button)
            .checked(following)
            .live(Live::Polite);
        // Any change of hover ends the rest: the pointer left, or it was never there (a press
        // by key) and has now come.
        b = b.on_hover(move |s, _| get(s).fresh = false);
        if following && !self.model.fresh {
            let fill = c.raised.mix(c.danger, 0.1);
            b = b.child(
                reach_cover(cx, size, fill, c.danger.with_alpha(0.45), unfollow())
                    .key(format!("{k}:leave"))
                    .animate(quick(t)),
            );
        }
        b
    }
}

/// How a person has voted.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Vote {
    /// Not at all.
    #[default]
    None,
    /// For it.
    Up,
    /// Against it.
    Down,
}

impl Vote {
    /// What the vote adds to a score: 1, 0 or -1.
    pub fn delta(self) -> i64 {
        match self {
            Vote::None => 0,
            Vote::Up => 1,
            Vote::Down => -1,
        }
    }
}

/// The words of [`VoteButtons`].
#[derive(Clone, Debug)]
pub struct VoteLabels {
    /// What the score is ("Score").
    pub score: String,
    /// The vote for ("Upvote").
    pub up: String,
    /// The vote against ("Downvote").
    pub down: String,
}

/// Votes for and against with the score between them, which rolls. A press on the vote cast
/// takes it back; the up and down arrow keys cast from either button.
pub struct VoteButtons<S> {
    key: Key,
    labels: VoteLabels,
    score: i64,
    vote: Vote,
    change: Option<Handler<S, Vote>>,
}

impl<S: 'static> VoteButtons<S> {
    /// The buttons at `score`, with this person's `vote`.
    pub fn new(key: impl Into<Key>, labels: VoteLabels, score: i64, vote: Vote) -> VoteButtons<S> {
        VoteButtons {
            key: key.into(),
            labels,
            score,
            vote,
            change: None,
        }
    }

    /// Runs with the vote a press or a key asks for.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, Vote) + 'static) -> Self {
        self.change = Some(Rc::new(f));
        self
    }

    /// Builds the buttons.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let k = self.key.as_str().to_string();
        let inset = Inset::control(t, true);
        let size = ButtonSize::Compact;
        let side = size.resolved_height(t);
        let vote = self.vote;
        let change = self.change;
        let button = |part: &str, name: String, glyph: Builtin, mine: Vote, tone: Tone| {
            let on = vote == mine;
            let ink = if on { tone_ink(t, tone) } else { c.text_muted };
            // The cast vote's arrow hops toward where it points.
            let hop = if on {
                if mine == Vote::Up { -1.0 } else { 1.0 }
            } else {
                0.0
            };
            let arrow = icon(glyph)
                .size(size.glyph() + 2.0)
                .color(ink)
                .el()
                .key(format!("{k}:{part}:arrow"))
                .translate(0.0, hop)
                .scale(if on { 1.1 } else { 1.0 })
                .animate(pop_spring());
            let ask = change.clone();
            let next = if on { Vote::None } else { mine };
            let press: Action<S> = Rc::new(move |s, a| {
                if let Some(f) = &ask {
                    f(s, a, next);
                }
            });
            let mut b = face_button(
                cx,
                format!("{k}:{part}"),
                name,
                ButtonVariant::Ghost,
                size,
                false,
                arrow,
                Some(press),
            )
            .pad_xy(0.0, 0.0)
            .w(side)
            .checked(on);
            if on {
                b = b.fill(tone_tint(t, tone));
            }
            b
        };
        let ink = match vote {
            Vote::None => c.text_strong,
            Vote::Up => tone_ink(t, Tone::Accent),
            Vote::Down => tone_ink(t, Tone::Danger),
        };
        let words = self.score.to_string();
        // Room for one more figure than there is, so a vote does not widen it.
        let width = scaled(t, 16.0 + words.len().max(3) as f32 * 8.5);
        let score = row()
            .key(format!("{k}:value"))
            .w(width)
            .center()
            .child(rolling(
                cx,
                format!("{k}:score"),
                words.clone(),
                t.text.sm.size,
                ink,
            ));
        let up = button(
            "up",
            self.labels.up,
            Builtin::ArrowUp,
            Vote::Up,
            Tone::Accent,
        );
        let down = button(
            "down",
            self.labels.down,
            Builtin::ArrowDown,
            Vote::Down,
            Tone::Danger,
        );
        let mut root = row()
            .key(self.key)
            .role(Role::Group)
            .label(self.labels.score)
            .value_text(words)
            .shrink(0.0)
            .h(inset.frame(side))
            .pad(inset.pad(1.0))
            .align(weft::Align::Center)
            .fill(c.sunken)
            .border(1.0, c.line)
            .radius(inset.outer())
            .child(up)
            .child(score)
            .child(down);
        if let Some(f) = change {
            root = root.on_key_with(move |s, a, ev: &KeyEvent| {
                let next = match ev.key.as_str() {
                    "ArrowUp" => Vote::Up,
                    "ArrowDown" => Vote::Down,
                    _ => return false,
                };
                if next != vote {
                    f(s, a, next);
                }
                true
            });
        }
        root
    }
}
