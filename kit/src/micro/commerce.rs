//! The buttons of a shop: [`PromoCode`], [`CartButton`] and [`QuantityStepper`].

use std::rc::Rc;

use weft::motion::Transition;
use weft::{
    Act, Builtin, Color, Cx, Edges, El, Key, KeyEvent, Live, Role, col, el, icon, row, text,
    text_field,
};

use super::{Cross, PulseModel, face_button, faces, pulse};
use crate::RollingText;
use crate::button::{Button, ButtonSize, ButtonVariant, IconButton};
use crate::choice::Tone;
use crate::input_shell::{InputShell, InputSize};
use crate::look::{
    Action, Handler, Inset, Travel, eased_height, eased_width, scaled, switch_in, tone_ink,
    tone_tint,
};

/// Seconds the check stays where the count will be after something is added.
const ADDED_FOR: f32 = 0.9;

/// `value` moved by `delta`, within `[min, max]`.
pub fn step_quantity(value: u32, delta: i64, min: u32, max: u32) -> u32 {
    let max = max.max(min);
    i64::from(value)
        .saturating_add(delta)
        .clamp(i64::from(min), i64::from(max)) as u32
}

/// The words of a [`QuantityStepper`].
#[derive(Clone, Debug)]
pub struct StepperLabels {
    /// What is counted ("Quantity").
    pub name: String,
    /// The press that adds one.
    pub increase: String,
    /// The press that takes one away.
    pub decrease: String,
}

/// A count with a button to each side, its digits rolling as they change. The arrows step it,
/// Page Up and Page Down by ten, Home and End take the least and the most.
pub struct QuantityStepper<S> {
    key: Key,
    labels: StepperLabels,
    value: u32,
    min: u32,
    max: u32,
    remove: Option<String>,
    mark: bool,
    change: Option<Handler<S, u32>>,
}

impl<S: 'static> QuantityStepper<S> {
    /// A stepper at `value`, from 1 to 99 unless told otherwise.
    pub fn new(key: impl Into<Key>, labels: StepperLabels, value: u32) -> QuantityStepper<S> {
        QuantityStepper {
            key: key.into(),
            labels,
            value,
            min: 1,
            max: 99,
            remove: None,
            mark: false,
            change: None,
        }
    }

    /// The least it can be.
    pub fn min(mut self, min: u32) -> Self {
        self.min = min;
        self
    }

    /// The most it can be.
    pub fn max(mut self, max: u32) -> Self {
        self.max = max;
        self
    }

    /// At one above the least, the take-away button is a bin named `words`: the next press
    /// takes the thing out altogether.
    pub fn removes(mut self, words: impl Into<String>) -> Self {
        self.remove = Some(words.into());
        self
    }

    /// Shows a check where the count is, as after adding.
    fn marked(mut self, on: bool) -> Self {
        self.mark = on;
        self
    }

    /// Runs with the count a press or a key asks for.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, u32) + 'static) -> Self {
        self.change = Some(Rc::new(f));
        self
    }

    /// Builds the stepper.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let k = self.key.as_str().to_string();
        let (min, max) = (self.min, self.max.max(self.min));
        let value = self.value.clamp(min, max);
        let inset = Inset::control(t, true);
        let side = ButtonSize::Compact.height();
        let font = t.text.sm.size;
        let line = t.text.sm.line.max(font * 1.3).round();
        // Room for the widest count, so nothing moves as it grows.
        let digits = max.to_string().len() as f32;
        let width = scaled(t, 18.0 + digits * 9.0);

        let change = self.change;
        let ask = change.clone().map(|f| {
            Rc::new(move |s: &mut S, a: &mut Act, delta: i64| {
                let next = step_quantity(value, delta, min, max);
                if next != value {
                    f(s, a, next);
                }
            }) as Rc<dyn Fn(&mut S, &mut Act, i64)>
        });

        let binned = self.remove.is_some() && value == min.saturating_add(1);
        let button = |part: &str, name: String, glyph: Builtin, delta: i64, off: bool| {
            let mut b = IconButton::new(format!("{k}:{part}"), name, glyph)
                .size(ButtonSize::Compact)
                .disabled(off);
            if let Some(f) = ask.clone() {
                b = b.on_press(move |s, a| f(s, a, delta));
            }
            b.build(cx)
        };
        let down = button(
            "down",
            match (&self.remove, binned) {
                (Some(words), true) => words.clone(),
                _ => self.labels.decrease,
            },
            if binned {
                Builtin::Trash
            } else {
                Builtin::Minus
            },
            -1,
            value <= min,
        );
        let up = button("up", self.labels.increase, Builtin::Plus, 1, value >= max);

        let count = RollingText::new(format!("{k}:count"), value.to_string())
            .font_size(font)
            .bold()
            .build(cx);
        let check = icon(Builtin::Check)
            .size(ButtonSize::Compact.glyph())
            .color(tone_ink(t, Tone::Success))
            .el();
        let shown = faces(
            &format!("{k}:shown"),
            cx,
            line,
            usize::from(self.mark),
            Cross::Glyph,
            0.0,
            vec![count, check],
        );
        let middle = row()
            .key(format!("{k}:value"))
            .role(Role::SpinButton)
            .label(self.labels.name.clone())
            .value_text(value.to_string())
            .range(f64::from(value), f64::from(min), f64::from(max), 1.0)
            .focusable()
            .focus_ring(c.focus_ring)
            .radius(inset.radius)
            .w(width)
            .h(side)
            .center()
            .child(shown);

        let mut root = row()
            .key(self.key)
            .role(Role::Group)
            .label(self.labels.name)
            .shrink(0.0)
            .h(inset.frame(side))
            .pad(inset.pad(1.0))
            .gap(inset.pad(1.0))
            .align(weft::Align::Center)
            .fill(c.sunken)
            .border(1.0, c.line)
            .radius(inset.outer())
            .child(down)
            .child(middle)
            .child(up);
        if let Some(f) = ask {
            root = root.on_key_with(move |s, a, ev: &KeyEvent| {
                let back = a.rtl();
                let delta: i64 = match ev.key.as_str() {
                    "ArrowUp" => 1,
                    "ArrowDown" => -1,
                    "ArrowRight" => {
                        if back {
                            -1
                        } else {
                            1
                        }
                    }
                    "ArrowLeft" => {
                        if back {
                            1
                        } else {
                            -1
                        }
                    }
                    "PageUp" => 10,
                    "PageDown" => -10,
                    "Home" => -i64::from(u32::MAX),
                    "End" => i64::from(u32::MAX),
                    _ => return false,
                };
                f(s, a, delta);
                true
            });
        }
        root
    }
}

/// The words of a [`CartButton`].
#[derive(Clone, Debug)]
pub struct CartLabels {
    /// The press that puts it in the cart ("Add to cart").
    pub add: String,
    /// What is counted ("Quantity").
    pub quantity: String,
    /// The press that adds one more.
    pub increase: String,
    /// The press that takes one away.
    pub decrease: String,
    /// The press that takes the last one out.
    pub remove: String,
}

/// "Add to cart" that turns into a stepper: a check shows where the count will be, then the
/// count rolls with each press, and taking the last one out brings the button back. The width
/// eases between the two.
pub struct CartButton<S> {
    key: Key,
    labels: CartLabels,
    quantity: u32,
    model: PulseModel,
    get: fn(&mut S) -> &mut PulseModel,
    max: u32,
    change: Option<Handler<S, u32>>,
}

impl<S: 'static> CartButton<S> {
    /// A button for the `quantity` in the cart, bound to the model `get` finds.
    pub fn new(
        key: impl Into<Key>,
        labels: CartLabels,
        quantity: u32,
        model: &PulseModel,
        get: fn(&mut S) -> &mut PulseModel,
    ) -> CartButton<S> {
        CartButton {
            key: key.into(),
            labels,
            quantity,
            model: *model,
            get,
            max: 99,
            change: None,
        }
    }

    /// The most that can be in the cart.
    pub fn max(mut self, max: u32) -> Self {
        self.max = max.max(1);
        self
    }

    /// Runs with the quantity a press or a key asks for.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, u32) + 'static) -> Self {
        self.change = Some(Rc::new(f));
        self
    }

    /// Builds the button.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let k = self.key.as_str().to_string();
        let get = self.get;
        let change = self.change;
        let height = Inset::control(t, true).frame(ButtonSize::Compact.height());
        let body = if self.quantity == 0 {
            let change = change.clone();
            let name = format!("{k}:added");
            let plus = format!("{k}:step:up");
            let mut add = Button::new(format!("{k}:add"), self.labels.add)
                .icon(Builtin::ShoppingCart)
                .size(ButtonSize::Medium);
            add = add.on_press(move |s: &mut S, a| {
                pulse(s, a, name.clone(), ADDED_FOR, get);
                a.focus(plus.clone());
                if let Some(f) = &change {
                    f(s, a, 1);
                }
            });
            switch_in(
                format!("{k}:face:add"),
                Travel::Swap,
                t,
                row().child(add.build(cx)),
            )
        } else {
            let labels = StepperLabels {
                name: self.labels.quantity,
                increase: self.labels.increase,
                decrease: self.labels.decrease,
            };
            let back = format!("{k}:add");
            let mut step = QuantityStepper::new(format!("{k}:step"), labels, self.quantity)
                .min(0)
                .max(self.max)
                .removes(self.labels.remove)
                .marked(self.model.burst() > 0);
            if let Some(f) = change {
                step = step.on_change(move |s, a, next| {
                    if next == 0 {
                        get(s).settle();
                        a.focus(back.clone());
                    }
                    f(s, a, next);
                });
            }
            switch_in(
                format!("{k}:face:step"),
                Travel::Swap,
                t,
                row().child(step.build(cx)),
            )
        };
        eased_width(
            row()
                .key(self.key)
                .shrink(0.0)
                .h(height)
                .align(weft::Align::Center)
                .live(Live::Polite)
                .child(body),
        )
    }
}

/// Where a promo code is.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum PromoStatus {
    /// Being typed.
    #[default]
    Editing,
    /// Sent to be checked.
    Checking,
    /// Accepted, with the words that say what it gives.
    Applied(String),
    /// Not accepted, with the words that say why.
    Refused(String),
}

/// What a [`PromoCode`] remembers. Keep one in the state, and answer a check with
/// [`PromoModel::accept`] or [`PromoModel::refuse`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PromoModel {
    open: bool,
    draft: String,
    status: PromoStatus,
    refusals: u64,
}

impl PromoModel {
    /// Whether the field is open.
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// What is typed.
    pub fn draft(&self) -> &str {
        &self.draft
    }

    /// Where the code is.
    pub fn status(&self) -> &PromoStatus {
        &self.status
    }

    /// The code is good: `words` say what it gives.
    pub fn accept(&mut self, words: impl Into<String>) {
        self.status = PromoStatus::Applied(words.into());
    }

    /// The code is not good: `words` say why. The field shakes.
    pub fn refuse(&mut self, words: impl Into<String>) {
        self.open = true;
        self.status = PromoStatus::Refused(words.into());
        self.refusals = self.refusals.wrapping_add(1);
    }

    /// Back to the closed chip with nothing typed.
    pub fn reset(&mut self) {
        self.open = false;
        self.draft.clear();
        self.status = PromoStatus::Editing;
    }
}

/// The words of a [`PromoCode`].
#[derive(Clone, Debug)]
pub struct PromoLabels {
    /// The chip that opens the field ("Add promo code").
    pub add: String,
    /// The field's name and placeholder ("Promo code").
    pub field: String,
    /// The press that checks the code ("Apply").
    pub apply: String,
    /// The press that takes an applied code off ("Remove").
    pub remove: String,
}

/// A chip that opens into a field for a promo code: Enter or Apply sends it to be checked,
/// Escape closes it, a refused code shakes and says why until it is typed over, and an accepted
/// one stays as a chip that can be removed.
pub struct PromoCode<S> {
    key: Key,
    labels: PromoLabels,
    model: PromoModel,
    get: fn(&mut S) -> &mut PromoModel,
    apply: Option<Handler<S, String>>,
    remove: Option<Action<S>>,
}

impl<S: 'static> PromoCode<S> {
    /// A code field bound to the model `get` finds.
    pub fn new(
        key: impl Into<Key>,
        labels: PromoLabels,
        model: &PromoModel,
        get: fn(&mut S) -> &mut PromoModel,
    ) -> PromoCode<S> {
        PromoCode {
            key: key.into(),
            labels,
            model: model.clone(),
            get,
            apply: None,
            remove: None,
        }
    }

    /// Runs with the code to check, after the model is set to checking.
    pub fn on_apply(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.apply = Some(Rc::new(f));
        self
    }

    /// Runs when an applied code is taken off.
    pub fn on_remove(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.remove = Some(Rc::new(f));
        self
    }

    /// Builds the chip, the field or the applied code.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let k = self.key.as_str().to_string();
        let get = self.get;
        let status = self.model.status.clone();
        let height = ButtonSize::Small.resolved_height(t);
        let input = format!("{k}:field:input");

        let (face, body) = match &status {
            PromoStatus::Applied(words) => {
                let ink = tone_ink(t, Tone::Success);
                let back = format!("{k}:add");
                let remove = self.remove;
                let chip = row()
                    .key(format!("{k}:applied"))
                    .h(height)
                    .shrink(0.0)
                    .align(weft::Align::Center)
                    .gap(t.spacing.s2)
                    .pad_edges(Edges {
                        top: 0.0,
                        right: 4.0,
                        bottom: 0.0,
                        left: t.spacing.s3,
                    })
                    .fill(tone_tint(t, Tone::Success))
                    .radius(ButtonSize::Small.radius(t))
                    .child(icon(Builtin::Check).size(14.0).color(ink).el())
                    .child(
                        text(words.clone())
                            .role(Role::Status)
                            .label(words.clone())
                            .font_size(t.text.sm.size)
                            .weight(t.text.weight.medium)
                            .color(ink)
                            .wrap(false),
                    )
                    .child(
                        IconButton::new(format!("{k}:remove"), self.labels.remove, Builtin::Close)
                            .size(ButtonSize::XSmall)
                            .tone(Tone::Neutral)
                            .on_press(move |s, a| {
                                get(s).reset();
                                a.focus(back.clone());
                                if let Some(f) = &remove {
                                    f(s, a);
                                }
                            })
                            .build(cx),
                    );
                ("applied", chip)
            }
            _ if !self.model.open => {
                let focus = input.clone();
                let chip = Button::new(format!("{k}:add"), self.labels.add)
                    .icon(Builtin::Plus)
                    .variant(ButtonVariant::Outline)
                    .size(ButtonSize::Small)
                    .on_press(move |s: &mut S, a| {
                        get(s).open = true;
                        a.focus(focus.clone());
                    })
                    .build(cx);
                ("closed", chip)
            }
            _ => {
                let checking = status == PromoStatus::Checking;
                let refused = matches!(status, PromoStatus::Refused(_));
                let apply = self.apply;
                let send: Action<S> = Rc::new(move |s, a| {
                    let m = get(s);
                    let code = m.draft.trim().to_string();
                    if code.is_empty() || m.status == PromoStatus::Checking {
                        return;
                    }
                    m.status = PromoStatus::Checking;
                    if let Some(f) = &apply {
                        f(s, a, code);
                    }
                });
                let back = format!("{k}:add");
                let submit = Rc::clone(&send);
                let field = text_field(input.clone())
                    .label(self.labels.field.clone())
                    .value(&self.model.draft)
                    .placeholder(&self.labels.field)
                    .grow(1.0)
                    .min_w(0.0)
                    .h_full()
                    .align(weft::Align::Center)
                    .font_size(InputSize::Small.text_size(t))
                    .color(c.text_strong)
                    .focus_ring(Color::TRANSPARENT)
                    .invalid(refused)
                    .disabled(checking)
                    .on_change(move |s: &mut S, _, typed| {
                        let m = get(s);
                        m.draft = typed.to_string();
                        m.status = PromoStatus::Editing;
                    })
                    .on_submit(move |s: &mut S, a| submit(s, a))
                    .on_key_with(move |s: &mut S, a, ev: &KeyEvent| {
                        if ev.key != "Escape" {
                            return false;
                        }
                        get(s).reset();
                        a.focus(back.clone());
                        true
                    });
                let shell = InputShell::new()
                    .key(format!("{k}:field"))
                    .size(InputSize::Small)
                    .focused(cx.focus_within(&format!("{k}:field")))
                    .invalid(refused)
                    .child(field)
                    .build(cx)
                    // Not scaled: a code is short, and this stays in a narrow window at any
                    // text size.
                    .w(176.0)
                    .h(height);
                let spin = face_button(
                    cx,
                    format!("{k}:apply"),
                    self.labels.apply.clone(),
                    ButtonVariant::Secondary,
                    ButtonSize::Small,
                    false,
                    apply_face(cx, &k, &self.labels.apply, checking),
                    (!checking).then(|| Rc::clone(&send)),
                )
                .busy(checking);
                let line = row()
                    .key(format!("{k}:line"))
                    .shrink(0.0)
                    .align(weft::Align::Center)
                    .gap(t.spacing.s2)
                    .shake(self.model.refusals)
                    .child(shell)
                    .child(spin);
                ("field", line)
            }
        };

        let mut out = col()
            .key(self.key)
            .shrink(0.0)
            .align(weft::Align::Start)
            .child(eased_width(row().key(format!("{k}:slot")).child(
                switch_in(
                    format!("{k}:face:{face}"),
                    Travel::Swap,
                    t,
                    row().child(body),
                ),
            )));
        if let PromoStatus::Refused(why) = status {
            out = out.child(
                el().key(format!("{k}:why"))
                    .pad_edges(Edges::top(t.spacing.s1))
                    .enter(Transition::fade(crate::look::quick(t)))
                    .child(
                        text(why.clone())
                            .role(Role::Alert)
                            .label(why.clone())
                            .font_size(t.text.xs.size)
                            .color(tone_ink(t, Tone::Danger)),
                    ),
            );
        }
        eased_height(out)
    }
}

/// The apply button's words, which give way to a spinner while the code is checked.
fn apply_face<S>(cx: &Cx, key: &str, words: &str, checking: bool) -> El<S> {
    let t = cx.theme();
    let ink = t.colors.text_strong;
    let size = ButtonSize::Small;
    let side = size.glyph();
    let mut spin = el().size(side, side).shrink(0.0);
    if checking {
        spin = spin.child(
            crate::progress::Spinner::new(format!("{key}:busy"), "")
                .size(side)
                .ink(ink)
                .build(cx)
                .a11y_hidden(true),
        );
    }
    faces(
        &format!("{key}:apply"),
        cx,
        size.line(t).max(side),
        usize::from(checking),
        Cross::Words,
        if checking { 0.15 } else { 0.0 },
        vec![
            text(words.to_string())
                .font_size(size.text(t))
                .weight(t.text.weight.medium)
                .color(ink)
                .wrap(false),
            spin,
        ],
    )
}
