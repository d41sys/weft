//! Choosing from things laid out on the page: [`ChoiceCards`], [`TagChoice`],
//! [`VariantPicker`] and [`OptionPills`].

use std::collections::BTreeSet;
use std::rc::Rc;

use weft::motion::Transition;
use weft::{
    Act, Align, Builtin, Color, Cursor, Cx, El, Justify, Key, KeyEvent, Path, Point, Rect, Role,
    Theme, Track, col, el, icon, path, row, text, wrap_row,
};

use crate::choice::{Axis, Choice, Tone, key_move, reach};
use crate::look::{
    Handler, Press, Pressing, Travel, control_border_hover, eased_width, hover, mark_border,
    pop_spring, pressable, quick, scaled, selection_mark, switch_in, tone_ink, tone_tint,
};

/// One thing to choose: a chip of [`TagChoice`], a pill of [`OptionPills`] or an option of a
/// [`VariantPicker`].
#[derive(Clone, Debug, PartialEq)]
pub struct PickOption {
    /// What the app knows it by.
    pub id: String,
    /// Its words (the name of a colour, a size).
    pub label: String,
    /// How many it stands for ([`OptionPills`]).
    pub count: Option<u32>,
    /// A colour to show in place of the words ([`VariantPicker`]).
    pub swatch: Option<Color>,
    /// Out of stock ([`VariantPicker`]): struck through and not to be chosen.
    pub sold_out: bool,
    /// Not to be chosen.
    pub disabled: bool,
}

impl PickOption {
    /// An option with these words.
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> PickOption {
        PickOption {
            id: id.into(),
            label: label.into(),
            count: None,
            swatch: None,
            sold_out: false,
            disabled: false,
        }
    }

    /// How many it stands for.
    pub fn count(mut self, n: u32) -> Self {
        self.count = Some(n);
        self
    }

    /// The colour that shows it.
    pub fn swatch(mut self, colour: Color) -> Self {
        self.swatch = Some(colour);
        self
    }

    /// Out of stock.
    pub fn sold_out(mut self, sold_out: bool) -> Self {
        self.sold_out = sold_out;
        self
    }

    /// Not to be chosen.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    fn off(&self) -> bool {
        self.disabled || self.sold_out
    }
}

/// The keys and the places of the members of a set of choices.
struct Set {
    keys: Vec<String>,
    ids: Vec<String>,
    off: Vec<bool>,
    /// The member the keys stand on: of one the chosen, of many the one in focus; else the
    /// other of the two, else the first that can be taken. In a set of one it is the Tab
    /// stop.
    at: usize,
    multiple: bool,
}

impl Set {
    fn new<'a>(
        cx: &Cx,
        key: &str,
        members: impl Iterator<Item = (&'a str, bool)>,
        selected: &BTreeSet<String>,
        multiple: bool,
    ) -> Set {
        let (ids, off): (Vec<String>, Vec<bool>) =
            members.map(|(id, off)| (id.to_string(), off)).unzip();
        let keys: Vec<String> = ids.iter().map(|id| format!("{key}:{id}")).collect();
        let focused = keys.iter().position(|k| cx.is_focused(k));
        let chosen = (0..ids.len()).find(|&i| !off[i] && selected.contains(&ids[i]));
        // Of one, the chosen member comes first: a key chooses and then moves the focus,
        // which only an element that can take it when the view has run again gets.
        let at = if multiple {
            focused.or(chosen)
        } else {
            chosen.or(focused)
        };
        let at = at.or_else(|| off.iter().position(|o| !o)).unwrap_or(0);
        Set {
            keys,
            ids,
            off,
            at,
            multiple,
        }
    }

    /// The keys of the set: in a set of one the arrows choose as they move, the ends joined;
    /// in a set of many they only move the focus, and Space or Enter presses.
    fn walk<S: 'static>(
        &self,
        group: El<S>,
        on_change: Option<Handler<S, BTreeSet<String>>>,
    ) -> El<S> {
        let states: Vec<Choice> = self
            .off
            .iter()
            .map(|&o| Choice::new("").disabled(o))
            .collect();
        let (keys, ids, at, multiple) =
            (self.keys.clone(), self.ids.clone(), self.at, self.multiple);
        group
            .role(if multiple {
                Role::Group
            } else {
                Role::RadioGroup
            })
            .on_key_with(move |s, a: &mut Act, ev: &KeyEvent| {
                let Some(mv) = key_move(ev, Axis::Both, a.rtl()) else {
                    return false;
                };
                let Some(to) = reach(&states, Some(at), mv) else {
                    return false;
                };
                a.focus(keys[to].clone());
                if !multiple && let Some(f) = &on_change {
                    f(s, a, BTreeSet::from([ids[to].clone()]));
                }
                true
            })
    }

    /// The member `i`: what a person can press, and the keyboard reach when it is one of many
    /// or the stop of a set of one. Pressing it chooses it alone, or turns it on or off among
    /// many.
    fn member<S: 'static>(
        &self,
        t: &Theme,
        i: usize,
        face: El<S>,
        selected: &BTreeSet<String>,
        on_change: Option<&Handler<S, BTreeSet<String>>>,
    ) -> El<S> {
        let id = &self.ids[i];
        let on = selected.contains(id);
        let off = self.off[i];
        let mut face = face
            .key(self.keys[i].clone())
            .role(if self.multiple {
                Role::Checkbox
            } else {
                Role::Radio
            })
            .checked(on);
        if let Some(f) = on_change {
            let one = BTreeSet::from([id.clone()]);
            let next = if self.multiple { selected ^ &one } else { one };
            let f = Rc::clone(f);
            face = face.on_press_with(move |s, a| f(s, a, next.clone()));
        }
        if self.multiple || i == self.at || off {
            pressable(t, face, off)
        } else {
            // Not a Tab stop; the arrows reach it, and it is the stop once it is chosen.
            face.cursor(Cursor::Pointer)
        }
    }
}

/// One large card of [`ChoiceCards`].
pub struct ChoiceCard<S> {
    id: String,
    title: String,
    words: Option<String>,
    price: Option<String>,
    picture: Option<El<S>>,
    disabled: bool,
}

impl<S> ChoiceCard<S> {
    /// A card with this title.
    pub fn new(id: impl Into<String>, title: impl Into<String>) -> ChoiceCard<S> {
        ChoiceCard {
            id: id.into(),
            title: title.into(),
            words: None,
            price: None,
            picture: None,
            disabled: false,
        }
    }

    /// A line or two under the title.
    pub fn words(mut self, words: impl Into<String>) -> Self {
        self.words = Some(words.into());
        self
    }

    /// What it costs, as the app writes it, at the foot of the card.
    pub fn price(mut self, words: impl Into<String>) -> Self {
        self.price = Some(words.into());
        self
    }

    /// A picture across the top.
    pub fn picture(mut self, picture: El<S>) -> Self {
        self.picture = Some(picture);
        self
    }

    /// Shown dimmed, and not to be chosen.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

/// Large cards to choose one or many from. One of them is a radio group (the arrows choose);
/// many are checkboxes (Tab or the arrows move, Space chooses). The chosen card has the
/// accent line and its mark pops in.
pub struct ChoiceCards<S> {
    key: Key,
    label: String,
    cards: Vec<ChoiceCard<S>>,
    selected: BTreeSet<String>,
    multiple: bool,
    columns: usize,
    on_change: Option<Handler<S, BTreeSet<String>>>,
}

impl<S: 'static> ChoiceCards<S> {
    /// Cards named `label` as a set, with the ids in `selected` chosen.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        cards: impl IntoIterator<Item = ChoiceCard<S>>,
        selected: &BTreeSet<String>,
    ) -> ChoiceCards<S> {
        ChoiceCards {
            key: key.into(),
            label: label.into(),
            cards: cards.into_iter().collect(),
            selected: selected.clone(),
            multiple: false,
            columns: 3,
            on_change: None,
        }
    }

    /// Many may be chosen.
    pub fn multiple(mut self, multiple: bool) -> Self {
        self.multiple = multiple;
        self
    }

    /// How many stand side by side where there is room (3 by default); a narrow window has
    /// one.
    pub fn columns(mut self, columns: usize) -> Self {
        self.columns = columns.clamp(1, 12);
        self
    }

    /// Runs with the chosen ids after each change.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, BTreeSet<String>) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Builds the cards.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let set = Set::new(
            cx,
            self.key.as_str(),
            self.cards.iter().map(|x| (x.id.as_str(), x.disabled)),
            &self.selected,
            self.multiple,
        );
        let columns = if cx.size().0 < 640.0 { 1 } else { self.columns };
        let grid = el()
            .key(self.key)
            .label(self.label)
            .w_full()
            .grid(vec![Track::Fr(1.0); columns])
            .gap(t.spacing.s3);
        let mut grid = set.walk(grid, self.on_change.clone());
        for (i, card) in self.cards.into_iter().enumerate() {
            let on = self.selected.contains(&card.id);
            let mut mark = el()
                .size(18.0, 18.0)
                .shrink(0.0)
                .center()
                .radius(if self.multiple { 5.0 } else { 9.0 })
                .fill(if on { c.accent } else { c.raised })
                .border(1.0, if on { c.accent } else { mark_border(t) })
                .animate(quick(t))
                .a11y_hidden(true);
            if on {
                mark = mark.child(
                    icon(Builtin::Check)
                        .size(12.0)
                        .color(c.on_accent)
                        .el::<S>()
                        .key(format!("{}:mark", set.keys[i]))
                        .enter(Transition::fade(pop_spring()).scale(0.3)),
                );
            }
            let mut head = col().grow(1.0).min_w(0.0).gap(2.0).child(
                text(card.title.clone())
                    .font_size(t.text.md.size)
                    .weight(t.text.weight.semibold)
                    .color(c.text_strong),
            );
            if let Some(words) = &card.words {
                head = head.child(
                    text(words.clone())
                        .font_size(t.text.sm.size)
                        .color(c.text_muted)
                        .wrap(true),
                );
            }
            let name = match &card.price {
                Some(price) => format!("{}, {price}", card.title),
                None => card.title.clone(),
            };
            // The chosen line is a pixel thicker, taken from the room inside.
            let line: f32 = if on { 2.0 } else { 1.0 };
            let mut face = col()
                .label(name)
                .gap(t.spacing.s3)
                .pad(t.spacing.s4 - line)
                .radius(t.radii.large)
                .border(line, if on { c.accent } else { c.line })
                .fill(if on {
                    c.accent
                        .with_alpha(if t.scheme.is_dark() { 0.10 } else { 0.05 })
                } else {
                    c.raised
                })
                .press(t, Press::Card);
            if !on && !card.disabled {
                face = face.hover_border(control_border_hover(t));
            }
            if let Some(words) = card.words {
                face = face.describe(words);
            }
            if let Some(picture) = card.picture {
                face = face.child(picture);
            }
            face = face.child(
                row()
                    .align(Align::Start)
                    .gap(t.spacing.s3)
                    .child(head)
                    .child(mark),
            );
            if let Some(price) = card.price {
                face = face.child(el().grow(1.0)).child(
                    text(price)
                        .font_size(t.text.lg.size)
                        .weight(t.text.weight.semibold)
                        .tabular_nums()
                        .color(c.text_strong),
                );
            }
            grid = grid.child(set.member(t, i, face, &self.selected, self.on_change.as_ref()));
        }
        grid
    }
}

/// Chips to choose one or many from: a chosen chip takes the accent, its check slides in and
/// the chip eases wider to make room.
pub struct TagChoice<S> {
    key: Key,
    label: String,
    options: Vec<PickOption>,
    selected: BTreeSet<String>,
    multiple: bool,
    on_change: Option<Handler<S, BTreeSet<String>>>,
}

impl<S: 'static> TagChoice<S> {
    /// Chips named `label` as a set, with the ids in `selected` chosen.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        options: impl IntoIterator<Item = PickOption>,
        selected: &BTreeSet<String>,
    ) -> TagChoice<S> {
        TagChoice {
            key: key.into(),
            label: label.into(),
            options: options.into_iter().collect(),
            selected: selected.clone(),
            multiple: false,
            on_change: None,
        }
    }

    /// Many may be chosen.
    pub fn multiple(mut self, multiple: bool) -> Self {
        self.multiple = multiple;
        self
    }

    /// Runs with the chosen ids after each change.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, BTreeSet<String>) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Builds the chips.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let set = Set::new(
            cx,
            self.key.as_str(),
            self.options.iter().map(|o| (o.id.as_str(), o.off())),
            &self.selected,
            self.multiple,
        );
        let group = wrap_row()
            .key(self.key)
            .label(self.label)
            .w_full()
            .gap(t.spacing.s2);
        let mut group = set.walk(group, self.on_change.clone());
        for (i, o) in self.options.into_iter().enumerate() {
            let on = self.selected.contains(&o.id);
            let ink = if on {
                tone_ink(t, Tone::Accent)
            } else {
                c.text_body
            };
            let mut chip = row()
                .label(o.label.clone())
                .h(scaled(t, 32.0))
                .shrink(0.0)
                .align(Align::Center)
                .justify(Justify::Center)
                .gap(t.spacing.s1 + 2.0)
                .pad_xy(t.spacing.s3, 0.0)
                .radius(t.radii.pill)
                .border(1.0, if on { c.accent } else { c.line })
                .fill(if on {
                    tone_tint(t, Tone::Accent)
                } else {
                    c.raised
                })
                .clip()
                .press(t, Press::Standard);
            if !on && !o.off() {
                chip = chip.hover_border(control_border_hover(t));
            }
            if on {
                chip = chip.child(
                    icon(Builtin::Check)
                        .size(13.0)
                        .color(ink)
                        .el::<S>()
                        .shrink(0.0)
                        .key(format!("{}:check", set.keys[i]))
                        .enter(
                            Transition::fade(pop_spring())
                                .offset(-6.0, 0.0)
                                .along_line()
                                .scale(0.4),
                        )
                        .exit(Transition::fade(quick(t)).scale(0.4)),
                );
            }
            chip = chip.child(
                text(o.label)
                    .key(format!("{}:words", set.keys[i]))
                    .font_size(t.text.sm.size)
                    .weight(t.text.weight.medium)
                    .color(ink)
                    .wrap(false),
            );
            let chip = set.member(t, i, chip, &self.selected, self.on_change.as_ref());
            group = group.child(eased_width(chip));
        }
        group
    }
}

/// The options of a product: sizes as boxes, colours as swatches, those that are sold out
/// struck through. A radio group whose line says what is chosen.
pub struct VariantPicker<S> {
    key: Key,
    label: String,
    options: Vec<PickOption>,
    selected: Option<String>,
    sold_out_label: String,
    on_change: Option<Handler<S, String>>,
}

impl<S: 'static> VariantPicker<S> {
    /// Options named `label` ("Size"), with `selected` the id of the chosen one.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        options: impl IntoIterator<Item = PickOption>,
        selected: Option<&str>,
    ) -> VariantPicker<S> {
        VariantPicker {
            key: key.into(),
            label: label.into(),
            options: options.into_iter().collect(),
            selected: selected.map(str::to_string),
            sold_out_label: String::new(),
            on_change: None,
        }
    }

    /// What is said of an option that is sold out.
    pub fn sold_out_label(mut self, words: impl Into<String>) -> Self {
        self.sold_out_label = words.into();
        self
    }

    /// Runs with the id that was chosen.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Builds the options under their line.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str().to_string();
        let selected: BTreeSet<String> = self.selected.iter().cloned().collect();
        let set = Set::new(
            cx,
            &key,
            self.options.iter().map(|o| (o.id.as_str(), o.off())),
            &selected,
            false,
        );
        let chosen = self
            .options
            .iter()
            .find(|o| self.selected.as_ref() == Some(&o.id))
            .map(|o| o.label.clone());
        let on_change: Option<Handler<S, BTreeSet<String>>> = self.on_change.map(|f| {
            Rc::new(move |s: &mut S, a: &mut Act, next: BTreeSet<String>| {
                if let Some(id) = next.into_iter().next() {
                    f(s, a, id);
                }
            }) as Handler<S, BTreeSet<String>>
        });
        let group = wrap_row()
            .key(key.clone())
            .label(self.label.clone())
            .w_full()
            .align(Align::Center)
            .gap(t.spacing.s2);
        let mut group = set.walk(group, on_change.clone());
        for (i, o) in self.options.into_iter().enumerate() {
            let on = self.selected.as_ref() == Some(&o.id);
            let off = o.off();
            let mark_key = format!("{key}:mark");
            let mut b = el()
                .label(o.label.clone())
                .shrink(0.0)
                .center()
                .press(t, Press::Compact);
            if o.sold_out && !self.sold_out_label.is_empty() {
                b = b
                    .describe(self.sold_out_label.clone())
                    .tooltip(self.sold_out_label.clone());
            }
            let ring = el().key(format!("{}:ring", set.keys[i])).absolute();
            if let Some(colour) = o.swatch {
                // A round of the colour, and the chosen ring a step out from it.
                b = b.size(34.0, 34.0).radius(17.0).child(
                    el().size(24.0, 24.0)
                        .radius(12.0)
                        .fill(colour)
                        .border(1.0, c.text_strong.with_alpha(0.16)),
                );
                if on {
                    b = b.child(selection_mark(
                        mark_key,
                        ring.left(0.0)
                            .top(0.0)
                            .size(34.0, 34.0)
                            .radius(17.0)
                            .border(2.0, c.accent),
                    ));
                }
            } else {
                b = b
                    .h(scaled(t, 36.0))
                    .min_w(scaled(t, 48.0))
                    .pad_xy(t.spacing.s3, 0.0)
                    .radius(t.radii.medium)
                    .border(1.0, c.line)
                    .fill(if off {
                        c.sunken
                    } else if on {
                        tone_tint(t, Tone::Accent)
                    } else {
                        c.raised
                    })
                    .animate(quick(t))
                    .child(
                        text(o.label)
                            .font_size(t.text.sm.size)
                            .weight(t.text.weight.medium)
                            .tabular_nums()
                            .color(if off { c.text_muted } else { c.text_strong }),
                    );
                if !on && !off {
                    b = b.hover_border(control_border_hover(t));
                }
                if on {
                    b = b.child(selection_mark(
                        mark_key,
                        ring.left(-1.0)
                            .top(-1.0)
                            .right(-1.0)
                            .bottom(-1.0)
                            .radius(t.radii.medium)
                            .border(2.0, c.accent),
                    ));
                }
            }
            if o.sold_out {
                let mut strike = Path::new();
                strike
                    .move_to(Point::new(0.0, 100.0))
                    .line_to(Point::new(100.0, 0.0));
                // The path takes its size from the box around it: its view box would
                // otherwise give it a size of its own.
                b = b.child(
                    el().absolute()
                        .left(6.0)
                        .top(6.0)
                        .right(6.0)
                        .bottom(6.0)
                        .a11y_hidden(true)
                        .child(
                            path(strike)
                                .w_full()
                                .h_full()
                                .view_box_stretched(Rect::new(0.0, 0.0, 100.0, 100.0))
                                .path_stroke(c.text_muted, 1.25),
                        ),
                );
            }
            group = group.child(set.member(t, i, b, &selected, on_change.as_ref()));
        }
        let mut head = row().align(Align::Center).gap(t.spacing.s2).child(
            text(self.label)
                .font_size(t.text.sm.size)
                .color(c.text_muted),
        );
        if let Some(words) = chosen {
            head = head.child(switch_in(
                format!("{key}:chosen:{words}"),
                Travel::Swap,
                t,
                text(words)
                    .font_size(t.text.sm.size)
                    .weight(t.text.weight.medium)
                    .color(c.text_strong),
            ));
        }
        col().w_full().gap(t.spacing.s2).child(head).child(group)
    }
}

/// Pills that filter, each with a count. A chosen pill takes the accent; of one, the whole
/// lit pill, its line with its fill, slides to the pill that is chosen next.
pub struct OptionPills<S> {
    key: Key,
    label: String,
    options: Vec<PickOption>,
    selected: BTreeSet<String>,
    multiple: bool,
    on_change: Option<Handler<S, BTreeSet<String>>>,
}

impl<S: 'static> OptionPills<S> {
    /// Pills named `label` as a set, with the ids in `selected` chosen.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        options: impl IntoIterator<Item = PickOption>,
        selected: &BTreeSet<String>,
    ) -> OptionPills<S> {
        OptionPills {
            key: key.into(),
            label: label.into(),
            options: options.into_iter().collect(),
            selected: selected.clone(),
            multiple: false,
            on_change: None,
        }
    }

    /// Many filters may be on.
    pub fn multiple(mut self, multiple: bool) -> Self {
        self.multiple = multiple;
        self
    }

    /// Runs with the chosen ids after each change.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, BTreeSet<String>) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Builds the pills.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str().to_string();
        let set = Set::new(
            cx,
            &key,
            self.options.iter().map(|o| (o.id.as_str(), o.off())),
            &self.selected,
            self.multiple,
        );
        let group = wrap_row().key(self.key).label(self.label).gap(t.spacing.s1);
        let mut group = set.walk(group, self.on_change.clone());
        for (i, o) in self.options.into_iter().enumerate() {
            let on = self.selected.contains(&o.id);
            let off = o.off();
            let ink = if on {
                tone_ink(t, Tone::Accent)
            } else {
                c.text_body
            };
            let mut pill = row()
                .label(o.label.clone())
                .h(scaled(t, 30.0))
                .shrink(0.0)
                .align(Align::Center)
                .gap(t.spacing.s2)
                .pad_xy(t.spacing.s3, 0.0)
                .radius(t.radii.pill)
                .border(
                    1.0,
                    if on && self.multiple {
                        c.accent
                    } else {
                        c.line
                    },
                )
                .press(t, Press::Standard);
            if self.multiple {
                pill = pill.fill(if on {
                    tone_tint(t, Tone::Accent)
                } else {
                    Color::TRANSPARENT
                });
            } else if on {
                pill = pill.child(selection_mark(
                    format!("{key}:mark"),
                    el().key(format!("{}:fill", set.keys[i]))
                        .absolute()
                        .left(-1.0)
                        .top(-1.0)
                        .right(-1.0)
                        .bottom(-1.0)
                        .radius(t.radii.pill)
                        .fill(tone_tint(t, Tone::Accent))
                        .border(1.0, c.accent),
                ));
            }
            // Over the fill as it slides from one pill to another.
            if !self.multiple && !on {
                pill = pill.z_index(1);
            }
            if !on && !off {
                pill = pill.hover_fill(hover(t));
            }
            pill = pill.child(
                text(o.label)
                    .font_size(t.text.sm.size)
                    .weight(t.text.weight.medium)
                    .color(ink)
                    .wrap(false),
            );
            if let Some(n) = o.count {
                pill = pill.value_text(n.to_string()).child(switch_in(
                    format!("{}:count:{n}", set.keys[i]),
                    Travel::Swap,
                    t,
                    text(n.to_string())
                        .font_size(t.text.xs.size)
                        .tabular_nums()
                        .color(if on { ink } else { c.text_muted }),
                ));
            }
            group = group.child(set.member(t, i, pill, &self.selected, self.on_change.as_ref()));
        }
        group
    }
}
