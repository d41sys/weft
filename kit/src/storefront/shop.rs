//! Buying: a product's card and pictures, the lines of a cart, the sum of an order, a plan,
//! what is left of a thing and how long a sale still runs.

use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Color, Cursor, Cx, El, ImageFit, Justify, Key, KeyEvent, Picture, Point,
    Role, col, el, icon, image, row, wrap_row,
};

use super::{caption, rule, share, strong, title, words};
use crate::button::{Button, ButtonSize, ButtonVariant, IconButton};
use crate::card::{CardStyle, card_frame};
use crate::choice::Tone;
use crate::look::{
    Action, Handler, Press, Pressing, collapse_exit, expand_spring, gentle, pressable, quick,
    scaled, tone_color, tone_ink,
};
use crate::micro::{QuantityStepper, StepperLabels};
use crate::tag::{Tag, TagSize};
use crate::typography::TypeSize;
use crate::values::{Price, RollingNumber, split_minor};

/// How amounts are written: amounts are whole numbers of the currency's smallest unit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Money {
    /// The sign or code ("$", "CHF").
    pub currency: String,
    /// The decimals of the currency: 2 for one with cents, 0 for one without.
    pub exponent: u32,
    /// Whether the currency is written after the number.
    pub after: bool,
}

impl Money {
    /// The currency before the number, with two decimals.
    pub fn new(currency: impl Into<String>) -> Money {
        Money {
            currency: currency.into(),
            exponent: 2,
            after: false,
        }
    }

    /// `amount` of the smallest unit, as the person's number format writes it.
    pub fn write(&self, cx: &Cx, amount: i64) -> String {
        let (negative, whole, minor) = split_minor(amount, self.exponent);
        let sign = if negative { "−" } else { "" };
        let mut number = cx.number(whole as f64, 0);
        if !minor.is_empty() {
            let point = cx
                .number(1.5, 1)
                .chars()
                .find(|c| !c.is_numeric())
                .unwrap_or('.');
            number = format!("{number}{point}{minor}");
        }
        if self.after {
            format!("{sign}{number} {}", self.currency)
        } else {
            format!("{sign}{}{number}", self.currency)
        }
    }

    /// `amount` with digits that roll as it changes.
    pub(crate) fn rolling<S: 'static>(
        &self,
        cx: &Cx,
        key: String,
        amount: i64,
        size: TypeSize,
    ) -> El<S> {
        let exponent = self.exponent.min(6);
        let value = amount as f64 / 10f64.powi(exponent as i32);
        let number = RollingNumber::new(key, value)
            .decimals(exponent as usize)
            .size(size);
        if self.after {
            number.suffix(format!(" {}", self.currency))
        } else {
            number.prefix(self.currency.clone())
        }
        .build(cx)
    }
}

/// A colour a product comes in.
#[derive(Clone, Debug, PartialEq)]
pub struct ProductColor {
    /// Its name.
    pub name: String,
    /// The colour of the swatch.
    pub color: Color,
}

impl ProductColor {
    /// `color`, called `name`.
    pub fn new(name: impl Into<String>, color: Color) -> ProductColor {
        ProductColor {
            name: name.into(),
            color,
        }
    }
}

/// The words of a [`ProductCard`].
#[derive(Clone, Debug)]
pub struct ProductCardLabels {
    /// The press that keeps it for later ("Save").
    pub save: String,
    /// The group of swatches ("Colour").
    pub colors: String,
    /// What tools hear before the price it had ("was").
    pub was: String,
}

/// A heart, filled once the thing is saved; it pops as it changes.
fn heart<S>(t: &weft::Theme, key: &str, on: bool) -> El<S> {
    let p = |x: f32, y: f32| Point::new(x, y);
    let mut shape = weft::Path::new();
    shape
        .move_to(p(12.0, 20.0))
        .cubic_to(p(12.0, 20.0), p(3.0, 15.2), p(3.0, 9.2))
        .cubic_to(p(3.0, 6.3), p(5.2, 4.0), p(8.0, 4.0))
        .cubic_to(p(9.7, 4.0), p(11.2, 4.9), p(12.0, 6.3))
        .cubic_to(p(12.8, 4.9), p(14.3, 4.0), p(16.0, 4.0))
        .cubic_to(p(18.8, 4.0), p(21.0, 6.3), p(21.0, 9.2))
        .cubic_to(p(21.0, 15.2), p(12.0, 20.0), p(12.0, 20.0))
        .close();
    let ink = if on {
        t.colors.danger
    } else {
        t.colors.text_body
    };
    let mut mark = weft::path(shape)
        .view_box(weft::Rect::new(0.0, 0.0, 24.0, 24.0))
        .size(17.0, 17.0)
        .path_stroke(ink, 1.6)
        .stroke_join(weft::Join::Round);
    if on {
        mark = mark.path_fill(ink);
    }
    el().key(format!("{key}:heart:{on}"))
        .enter(weft::motion::Transition::new(crate::look::pop_spring()).scale(0.6))
        .child(mark)
}

/// A product in a grid: its picture (a second one while the card is pointed at), name, price,
/// colours and a heart that saves it.
pub struct ProductCard<S> {
    key: Key,
    labels: ProductCardLabels,
    name: String,
    detail: String,
    picture: Picture,
    second: Option<Picture>,
    money: Money,
    amount: i64,
    was: Option<i64>,
    badge: Option<(String, Tone)>,
    colors: Vec<ProductColor>,
    color: usize,
    saved: bool,
    on_color: Option<Handler<S, usize>>,
    on_save: Option<Handler<S, bool>>,
    on_open: Option<Action<S>>,
}

impl<S: 'static> ProductCard<S> {
    /// The product `name` at `amount` of `money`, with its `picture`.
    pub fn new(
        key: impl Into<Key>,
        labels: ProductCardLabels,
        name: impl Into<String>,
        picture: Picture,
        money: Money,
        amount: i64,
    ) -> ProductCard<S> {
        ProductCard {
            key: key.into(),
            labels,
            name: name.into(),
            detail: String::new(),
            picture,
            second: None,
            money,
            amount,
            was: None,
            badge: None,
            colors: Vec::new(),
            color: 0,
            saved: false,
            on_color: None,
            on_save: None,
            on_open: None,
        }
    }

    /// A line under the name.
    pub fn detail(mut self, words: impl Into<String>) -> Self {
        self.detail = words.into();
        self
    }

    /// The picture shown while the card is pointed at.
    pub fn second(mut self, picture: Picture) -> Self {
        self.second = Some(picture);
        self
    }

    /// The price it had before.
    pub fn was(mut self, amount: i64) -> Self {
        self.was = Some(amount);
        self
    }

    /// A word on the picture's corner ("New").
    pub fn badge(mut self, words: impl Into<String>, tone: Tone) -> Self {
        self.badge = Some((words.into(), tone));
        self
    }

    /// The colours it comes in, and the one shown.
    pub fn colors(mut self, colors: impl IntoIterator<Item = ProductColor>, shown: usize) -> Self {
        self.colors = colors.into_iter().collect();
        self.color = shown;
        self
    }

    /// Whether it is saved.
    pub fn saved(mut self, on: bool) -> Self {
        self.saved = on;
        self
    }

    /// Told the colour picked.
    pub fn on_color(mut self, f: impl Fn(&mut S, &mut Act, usize) + 'static) -> Self {
        self.on_color = Some(Rc::new(f));
        self
    }

    /// Told whether it is to be saved.
    pub fn on_save(mut self, f: impl Fn(&mut S, &mut Act, bool) + 'static) -> Self {
        self.on_save = Some(Rc::new(f));
        self
    }

    /// Runs when the picture or the name is pressed.
    pub fn on_open(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_open = Some(Rc::new(f));
        self
    }

    /// Builds the card.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str().to_string();
        let inner = crate::look::Inset::at(t.radii.large, 4.0).radius;
        let shot = |p: &Picture| {
            image(p)
                .fit(ImageFit::Cover)
                .w_full()
                .h_full()
                .radius(inner)
                .a11y_hidden(true)
        };
        let mut pictures = el()
            .key(format!("{key}:open"))
            .w_full()
            .aspect(1.0)
            .radius(inner)
            .clip()
            .fill(c.sunken)
            .child(shot(&self.picture));
        if let Some(second) = &self.second {
            pictures = pictures.child(
                el().absolute()
                    .left(0.0)
                    .top(0.0)
                    .right(0.0)
                    .bottom(0.0)
                    .show_on_hover()
                    .animate(gentle(t))
                    .child(shot(second)),
            );
        }
        if let Some(f) = self.on_open.clone() {
            pictures = pictures
                .role(Role::Button)
                .label(self.name.clone())
                .on_press_with(move |s, a| f(s, a));
            pictures = pressable(t, pictures, false);
        }
        let mut frame = el().w_full().child(pictures);
        if let Some((words, tone)) = self.badge {
            frame = frame.child(
                row()
                    .absolute()
                    .left(t.spacing.s2)
                    .top(t.spacing.s2)
                    .radius(t.radii.pill)
                    .fill(c.raised)
                    .ignore_pointer()
                    .child(Tag::new(words).size(TagSize::Small).tone(tone).build(cx)),
            );
        }
        if let Some(f) = self.on_save.clone() {
            let saved = self.saved;
            let mut heart = el()
                .key(format!("{key}:save"))
                .role(Role::Button)
                .label(self.labels.save)
                .checked(saved)
                .size(scaled(t, 30.0), scaled(t, 30.0))
                .center()
                .radius(t.radii.pill)
                .fill(c.raised.with_alpha(0.92))
                .child(heart(t, &key, saved))
                .on_press_with(move |s, a| f(s, a, !saved))
                .press(t, Press::Compact);
            heart = pressable(t, heart, false);
            frame = frame.child(
                el().absolute()
                    .right(t.spacing.s2)
                    .top(t.spacing.s2)
                    .child(heart),
            );
        }
        let mut about = col()
            .gap(t.spacing.s2)
            .pad_xy(t.spacing.s2, t.spacing.s2)
            .child(
                col()
                    .child(strong(t, self.name.clone()).max_lines(1))
                    .child(caption(t, self.detail).max_lines(1)),
            );
        let mut price = Price::new(
            format!("{key}:price"),
            self.amount,
            self.money.currency.clone(),
        )
        .exponent(self.money.exponent)
        .currency_after(self.money.after)
        .size(TypeSize::Md);
        if let Some(was) = self.was {
            price = price.was(was, self.labels.was);
        }
        let mut foot = wrap_row()
            .justify(Justify::SpaceBetween)
            .align(Align::Center)
            .gap(t.spacing.s2)
            .child(price.build(cx));
        if !self.colors.is_empty() {
            let count = self.colors.len();
            let at = self.color.min(count - 1);
            let mut swatches = row()
                .role(Role::RadioGroup)
                .label(self.labels.colors)
                .shrink(0.0);
            for (i, colour) in self.colors.iter().enumerate() {
                let on = i == at;
                let mut dot = el()
                    .key(format!("{key}:color:{i}"))
                    .role(Role::Radio)
                    .label(colour.name.clone())
                    .checked(on)
                    .size(24.0, 24.0)
                    .center()
                    .radius(12.0)
                    .border(
                        1.5,
                        if on {
                            c.text_strong
                        } else {
                            c.text_strong.with_alpha(0.0)
                        },
                    )
                    .child(
                        el().size(14.0, 14.0)
                            .radius(7.0)
                            .fill(colour.color)
                            .border(1.0, c.line_strong),
                    )
                    .animate(quick(t));
                if let Some(f) = self.on_color.clone() {
                    dot = dot.on_press_with(move |s, a| f(s, a, i));
                }
                swatches = swatches.child(pressable(t, dot, false));
            }
            if let Some(f) = self.on_color.clone() {
                let key = key.clone();
                swatches = swatches.on_key_with(move |s, a, ev: &KeyEvent| {
                    let step = match (ev.key.as_str(), a.rtl()) {
                        ("ArrowRight", false) | ("ArrowLeft", true) | ("ArrowDown", _) => 1,
                        ("ArrowLeft", false) | ("ArrowRight", true) | ("ArrowUp", _) => count - 1,
                        _ => return false,
                    };
                    let to = (at + step) % count;
                    f(s, a, to);
                    a.focus(format!("{key}:color:{to}"));
                    true
                });
            }
            foot = foot.child(swatches);
        }
        about = about.child(foot);
        card_frame(
            t,
            CardStyle::Raised,
            col()
                .key(self.key)
                .role(Role::Group)
                .label(self.name)
                .w_full()
                .min_w(0.0)
                .pad(3.0)
                .gap(t.spacing.s1)
                .child(frame)
                .child(about),
        )
    }
}

/// The words of a [`ProductGallery`].
#[derive(Clone, Debug)]
pub struct ProductGalleryLabels {
    /// The gallery's name ("Pictures of the lamp").
    pub name: String,
    /// The press on the large picture, which zooms in and out ("Zoom").
    pub zoom: String,
}

/// Whether a [`ProductGallery`] is zoomed in, and where the pointer is on its picture.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ProductGalleryModel {
    zoomed: bool,
    at: (f32, f32),
}

impl ProductGalleryModel {
    /// Whether the large picture is zoomed in.
    pub fn is_zoomed(&self) -> bool {
        self.zoomed
    }
}

/// A product's pictures: the chosen one large, the others small under it. A press zooms in, and
/// the zoomed picture follows the pointer. The arrows change the picture, Escape zooms out.
pub struct ProductGallery<S> {
    key: Key,
    labels: ProductGalleryLabels,
    pictures: Vec<(Picture, String)>,
    shown: usize,
    model: ProductGalleryModel,
    get: fn(&mut S) -> &mut ProductGalleryModel,
    on_change: Option<Handler<S, usize>>,
}

impl<S: 'static> ProductGallery<S> {
    /// The `pictures`, each with what it shows, the one at `shown` large.
    pub fn new(
        key: impl Into<Key>,
        labels: ProductGalleryLabels,
        pictures: impl IntoIterator<Item = (Picture, String)>,
        shown: usize,
        model: &ProductGalleryModel,
        get: fn(&mut S) -> &mut ProductGalleryModel,
    ) -> ProductGallery<S> {
        ProductGallery {
            key: key.into(),
            labels,
            pictures: pictures.into_iter().collect(),
            shown,
            model: *model,
            get,
            on_change: None,
        }
    }

    /// Told the picture asked for.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, usize) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Builds the gallery.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str().to_string();
        let count = self.pictures.len();
        let root = col()
            .key(self.key)
            .role(Role::Group)
            .label(self.labels.name)
            .w_full()
            .gap(t.spacing.s3);
        if count == 0 {
            return root;
        }
        let at = self.shown.min(count - 1);
        let zoomed = self.model.zoomed;
        let (x, y) = self.model.at;
        let (picture, alt) = &self.pictures[at];
        let get = self.get;
        let large = image(picture)
            .key(format!("{key}:picture:{at}"))
            .fit(ImageFit::Cover)
            .w_full()
            .h_full()
            .label(alt.clone())
            .transform_origin(x, y)
            .scale(if zoomed { 2.2 } else { 1.0 })
            .animate(expand_spring())
            .enter(weft::motion::Transition::fade(quick(t)))
            .exit(weft::motion::Transition::fade(quick(t)));
        let mut stage = el()
            .key(format!("{key}:stage"))
            .role(Role::Button)
            .label(self.labels.zoom)
            .checked(zoomed)
            .w_full()
            .aspect(1.2)
            .radius(t.radii.large)
            .clip()
            .fill(c.sunken)
            .border(1.0, c.line)
            .cursor(Cursor::Pointer)
            .press_in_place(Press::Card)
            .focusable()
            .focus_ring(c.focus_ring)
            .child(large)
            .on_press_with(move |s, _| {
                let m = get(s);
                m.zoomed = !m.zoomed;
                if !m.zoomed {
                    m.at = (0.5, 0.5);
                }
            });
        if zoomed {
            stage = stage.on_pointer_move_with(move |s, a, p: Point| {
                if let Some(size) = a.box_size()
                    && size.w > 0.0
                    && size.h > 0.0
                {
                    get(s).at = (
                        (p.x / size.w).clamp(0.0, 1.0),
                        (p.y / size.h).clamp(0.0, 1.0),
                    );
                }
            });
        }
        let side = scaled(t, 56.0);
        let mut thumbs = wrap_row().role(Role::RadioGroup).gap(t.spacing.s2);
        for (i, (picture, alt)) in self.pictures.iter().enumerate() {
            let on = i == at;
            let mut thumb = el()
                .key(format!("{key}:thumb:{i}"))
                .role(Role::Radio)
                .label(alt.clone())
                .checked(on)
                .size(side, side)
                .pad(3.0)
                .radius(t.radii.medium)
                .border(2.0, if on { c.accent } else { c.line })
                .child(
                    image(picture)
                        .fit(ImageFit::Cover)
                        .w_full()
                        .h_full()
                        .radius(crate::look::Inset::at(t.radii.medium, 3.0).radius)
                        .a11y_hidden(true),
                )
                .press(t, Press::Compact);
            if let Some(f) = self.on_change.clone() {
                thumb = thumb.on_press_with(move |s, a| f(s, a, i));
            }
            thumbs = thumbs.child(pressable(t, thumb, false));
        }
        let change = self.on_change;
        root.on_key_with(move |s, a, ev: &KeyEvent| {
            let to = match (ev.key.as_str(), a.rtl()) {
                ("Escape", _) if zoomed => {
                    get(s).zoomed = false;
                    get(s).at = (0.5, 0.5);
                    return true;
                }
                ("ArrowRight", false) | ("ArrowLeft", true) => (at + 1) % count,
                ("ArrowLeft", false) | ("ArrowRight", true) => (at + count - 1) % count,
                ("Home", _) => 0,
                ("End", _) => count - 1,
                _ => return false,
            };
            if let Some(f) = &change {
                f(s, a, to);
                a.focus(format!("{key}:thumb:{to}"));
            }
            true
        })
        .child(stage)
        .child(thumbs)
    }
}

/// One thing in a cart.
#[derive(Clone, Debug)]
pub struct CartLine {
    /// Its id in the cart.
    pub id: String,
    /// Its name.
    pub name: String,
    /// Which one: size, colour.
    pub detail: String,
    /// Its picture.
    pub picture: Option<Picture>,
    /// The price of one, in the smallest unit.
    pub amount: i64,
    /// How many.
    pub quantity: u32,
}

impl CartLine {
    /// `quantity` of the thing `id` called `name` at `amount` each.
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        amount: i64,
        quantity: u32,
    ) -> CartLine {
        CartLine {
            id: id.into(),
            name: name.into(),
            detail: String::new(),
            picture: None,
            amount,
            quantity,
        }
    }

    /// Which one it is.
    pub fn detail(mut self, words: impl Into<String>) -> Self {
        self.detail = words.into();
        self
    }

    /// Its picture.
    pub fn picture(mut self, picture: Picture) -> Self {
        self.picture = Some(picture);
        self
    }
}

/// The words of a [`CartList`].
#[derive(Clone, Debug)]
pub struct CartListLabels {
    /// The list's name ("Your cart").
    pub name: String,
    /// The press that takes a line out ("Remove").
    pub remove: String,
    /// What counts a line ("Quantity").
    pub quantity: String,
    /// The press for one more.
    pub increase: String,
    /// The press for one less.
    pub decrease: String,
    /// The sum's name ("Subtotal").
    pub subtotal: String,
    /// Said with nothing in it ("Your cart is empty").
    pub empty: String,
}

/// The lines of a cart with their counts, and the sum under them: what a drawer or a side panel
/// holds. A line taken out fades and the rest close the room.
pub struct CartList<S> {
    key: Key,
    labels: CartListLabels,
    money: Money,
    lines: Vec<CartLine>,
    action: Option<El<S>>,
    on_quantity: Option<Handler<S, (String, u32)>>,
    on_remove: Option<Handler<S, String>>,
}

impl<S: 'static> CartList<S> {
    /// The `lines` of a cart priced in `money`.
    pub fn new(
        key: impl Into<Key>,
        labels: CartListLabels,
        money: Money,
        lines: impl IntoIterator<Item = CartLine>,
    ) -> CartList<S> {
        CartList {
            key: key.into(),
            labels,
            money,
            lines: lines.into_iter().collect(),
            action: None,
            on_quantity: None,
            on_remove: None,
        }
    }

    /// What goes under the sum: the press that checks out.
    pub fn action(mut self, action: El<S>) -> Self {
        self.action = Some(action);
        self
    }

    /// Told a line's id and the count asked for.
    pub fn on_quantity(mut self, f: impl Fn(&mut S, &mut Act, (String, u32)) + 'static) -> Self {
        self.on_quantity = Some(Rc::new(f));
        self
    }

    /// Told the id of a line to take out.
    pub fn on_remove(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_remove = Some(Rc::new(f));
        self
    }

    /// Builds the list.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str().to_string();
        let labels = self.labels;
        let mut root = col()
            .key(self.key)
            .role(Role::Group)
            .label(labels.name)
            .w_full()
            .animate(expand_spring());
        if self.lines.is_empty() {
            return root.child(
                col()
                    .key(format!("{key}:empty"))
                    .w_full()
                    .align(Align::Center)
                    .gap(t.spacing.s3)
                    .pad(t.spacing.s6)
                    .enter(weft::motion::Transition::fade(
                        quick(t).delay(t.motion.fast),
                    ))
                    .child(
                        icon(Builtin::ShoppingCart)
                            .size(28.0)
                            .color(c.text_faint)
                            .el(),
                    )
                    .child(words(t, labels.empty, c.text_muted)),
            );
        }
        let mut sum: i64 = 0;
        let thumb = scaled(t, 56.0);
        for line in self.lines {
            let total = line.amount.saturating_mul(i64::from(line.quantity));
            sum = sum.saturating_add(total);
            let id = line.id;
            let k = format!("{key}:line:{id}");
            let art = match &line.picture {
                Some(p) => image(p).fit(ImageFit::Cover).a11y_hidden(true),
                None => el(),
            };
            let mut about = col().grow(1.0).min_w(0.0).gap(t.spacing.s2).child(
                row()
                    .gap(t.spacing.s2)
                    .align(Align::Start)
                    .child(
                        col()
                            .grow(1.0)
                            .min_w(0.0)
                            .child(strong(t, line.name.clone()))
                            .child(caption(t, line.detail)),
                    )
                    .child(
                        self.money
                            .rolling(cx, format!("{k}:total"), total, TypeSize::Sm),
                    ),
            );
            let mut controls = row().align(Align::Center).gap(t.spacing.s2);
            if let Some(f) = self.on_quantity.clone() {
                let id = id.clone();
                controls = controls.child(
                    QuantityStepper::new(
                        format!("{k}:qty"),
                        StepperLabels {
                            name: format!("{}: {}", labels.quantity, line.name),
                            increase: labels.increase.clone(),
                            decrease: labels.decrease.clone(),
                        },
                        line.quantity,
                    )
                    .on_change(move |s, a, n| f(s, a, (id.clone(), n)))
                    .build(cx),
                );
            }
            controls = controls.child(el().grow(1.0));
            if let Some(f) = self.on_remove.clone() {
                let id = id.clone();
                controls = controls.child(
                    IconButton::new(
                        format!("{k}:remove"),
                        format!("{}: {}", labels.remove, line.name),
                        Builtin::Trash,
                    )
                    .size(ButtonSize::Compact)
                    .on_press(move |s, a| f(s, a, id.clone()))
                    .build(cx),
                );
            }
            about = about.child(controls);
            root = root.child(
                col()
                    .key(k)
                    .w_full()
                    .animate(expand_spring())
                    .exit(collapse_exit(t))
                    .child(
                        row()
                            .w_full()
                            .gap(t.spacing.s3)
                            .pad_xy(0.0, t.spacing.s3)
                            .child(
                                art.size(thumb, thumb)
                                    .shrink(0.0)
                                    .radius(t.radii.medium)
                                    .fill(c.sunken),
                            )
                            .child(about),
                    )
                    .child(rule(t)),
            );
        }
        let mut foot = col()
            .key(format!("{key}:foot"))
            .w_full()
            .gap(t.spacing.s3)
            .pad_edges(weft::Edges {
                top: t.spacing.s3,
                ..Default::default()
            })
            .animate(expand_spring())
            .child(
                row()
                    .justify(Justify::SpaceBetween)
                    .align(Align::Center)
                    .child(strong(t, labels.subtotal))
                    .child(
                        self.money
                            .rolling(cx, format!("{key}:subtotal"), sum, TypeSize::Lg),
                    ),
            );
        if let Some(action) = self.action {
            foot = foot.child(action);
        }
        root.child(foot)
    }
}

/// One line of an order's sum.
#[derive(Clone, Debug)]
pub struct OrderRow {
    /// What it is ("Shipping").
    pub label: String,
    /// The amount; negative takes off.
    pub amount: i64,
    /// Words in the amount's place ("Free").
    pub words: Option<String>,
}

impl OrderRow {
    /// `amount` for `label`.
    pub fn new(label: impl Into<String>, amount: i64) -> OrderRow {
        OrderRow {
            label: label.into(),
            amount,
            words: None,
        }
    }

    /// Shows `words` in the amount's place; the amount still counts to the total.
    pub fn words(mut self, words: impl Into<String>) -> Self {
        self.words = Some(words.into());
        self
    }
}

/// The sum of an order: its rows and the total, which rolls when a row changes. A row that
/// takes off is set in the success tone.
pub struct OrderSummary<S> {
    key: Key,
    heading: String,
    total_label: String,
    money: Money,
    rows: Vec<OrderRow>,
    note: String,
    footer: Option<El<S>>,
}

impl<S: 'static> OrderSummary<S> {
    /// The order headed `heading`, its sum named `total_label`.
    pub fn new(
        key: impl Into<Key>,
        heading: impl Into<String>,
        total_label: impl Into<String>,
        money: Money,
        rows: impl IntoIterator<Item = OrderRow>,
    ) -> OrderSummary<S> {
        OrderSummary {
            key: key.into(),
            heading: heading.into(),
            total_label: total_label.into(),
            money,
            rows: rows.into_iter().collect(),
            note: String::new(),
            footer: None,
        }
    }

    /// A small line under the total ("Taxes included").
    pub fn note(mut self, words: impl Into<String>) -> Self {
        self.note = words.into();
        self
    }

    /// What goes at the end: a code field, the press that pays.
    pub fn footer(mut self, el: El<S>) -> Self {
        self.footer = Some(el);
        self
    }

    /// Builds the summary.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str().to_string();
        let mut card = col()
            .key(self.key)
            .role(Role::Group)
            .label(self.heading.clone())
            .w_full()
            .pad(t.spacing.s4)
            .gap(t.spacing.s3)
            .animate(expand_spring())
            .child(title(t, self.heading));
        let mut total: i64 = 0;
        for (i, r) in self.rows.into_iter().enumerate() {
            total = total.saturating_add(r.amount);
            let ink = if r.amount < 0 {
                tone_ink(t, Tone::Success)
            } else {
                c.text_strong
            };
            let value = r.words.unwrap_or_else(|| self.money.write(cx, r.amount));
            card = card.child(
                row()
                    .key(format!("{key}:row:{i}:{}", r.label))
                    .role(Role::Text)
                    .label(format!("{}, {value}", r.label))
                    .justify(Justify::SpaceBetween)
                    .gap(t.spacing.s3)
                    .animate(expand_spring())
                    .enter(crate::look::reveal_slip(4.0))
                    .exit(collapse_exit(t))
                    .child(words(t, r.label, c.text_muted).min_w(0.0).a11y_hidden(true))
                    .child(words(t, value, ink).tabular_nums().a11y_hidden(true)),
            );
        }
        card = card.child(rule(t)).child(
            row()
                .justify(Justify::SpaceBetween)
                .align(Align::Center)
                .gap(t.spacing.s3)
                .child(strong(t, self.total_label))
                .child(
                    self.money
                        .rolling(cx, format!("{key}:total"), total.max(0), TypeSize::Xl),
                ),
        );
        if !self.note.is_empty() {
            card = card.child(caption(t, self.note));
        }
        if let Some(footer) = self.footer {
            card = card.child(footer);
        }
        card_frame(t, CardStyle::Raised, card)
    }
}

/// The words of a [`PlanCard`].
#[derive(Clone, Debug)]
pub struct PlanLabels {
    /// After a price paid by the month ("/ month").
    pub per_month: String,
    /// After a price paid by the year ("/ year").
    pub per_year: String,
    /// The press that takes the plan ("Choose Pro").
    pub choose: String,
    /// Said of the plan in use ("Current plan").
    pub current: String,
}

/// One plan: its price, which rolls when the period changes, what it gives, and a press to take
/// it. The switch between month and year is the app's (a segmented control over the cards).
pub struct PlanCard<S> {
    key: Key,
    labels: PlanLabels,
    name: String,
    blurb: String,
    money: Money,
    monthly: i64,
    yearly: i64,
    by_year: bool,
    saving: String,
    features: Vec<String>,
    featured: Option<String>,
    current: bool,
    on_choose: Option<Action<S>>,
}

impl<S: 'static> PlanCard<S> {
    /// The plan `name` at `monthly` a month or `yearly` a year.
    pub fn new(
        key: impl Into<Key>,
        labels: PlanLabels,
        name: impl Into<String>,
        money: Money,
        monthly: i64,
        yearly: i64,
    ) -> PlanCard<S> {
        PlanCard {
            key: key.into(),
            labels,
            name: name.into(),
            blurb: String::new(),
            money,
            monthly,
            yearly,
            by_year: false,
            saving: String::new(),
            features: Vec::new(),
            featured: None,
            current: false,
            on_choose: None,
        }
    }

    /// Whom it is for.
    pub fn blurb(mut self, words: impl Into<String>) -> Self {
        self.blurb = words.into();
        self
    }

    /// Whether the price is by the year.
    pub fn by_year(mut self, on: bool) -> Self {
        self.by_year = on;
        self
    }

    /// What a year saves ("2 months free"), shown while the price is by the year.
    pub fn saving(mut self, words: impl Into<String>) -> Self {
        self.saving = words.into();
        self
    }

    /// What it gives.
    pub fn features(mut self, features: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.features = features.into_iter().map(Into::into).collect();
        self
    }

    /// Marks it out with `words` ("Most popular").
    pub fn featured(mut self, words: impl Into<String>) -> Self {
        self.featured = Some(words.into());
        self
    }

    /// Whether it is the plan in use.
    pub fn current(mut self, on: bool) -> Self {
        self.current = on;
        self
    }

    /// Runs when the plan is chosen.
    pub fn on_choose(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_choose = Some(Rc::new(f));
        self
    }

    /// Builds the card.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str().to_string();
        let (amount, per) = if self.by_year {
            (self.yearly, self.labels.per_year)
        } else {
            (self.monthly, self.labels.per_month)
        };
        let mut head = row()
            .align(Align::Center)
            .justify(Justify::SpaceBetween)
            .gap(t.spacing.s2)
            .min_h(24.0)
            .child(title(t, self.name.clone()));
        let featured = self.featured.is_some();
        if let Some(words) = self.featured {
            head = head.child(
                Tag::new(words)
                    .size(TagSize::Small)
                    .tone(Tone::Accent)
                    .build(cx),
            );
        }
        let mut price = row()
            .align(Align::End)
            .gap(t.spacing.s2)
            .child(
                self.money
                    .rolling(cx, format!("{key}:price"), amount, TypeSize::Xl),
            )
            .child(caption(t, per));
        if self.by_year && !self.saving.is_empty() {
            price = price.child(
                el().key(format!("{key}:saving"))
                    .enter(weft::motion::Transition::fade(crate::look::pop_spring()).scale(0.7))
                    .exit(crate::look::mark_exit(t))
                    .child(
                        Tag::new(self.saving)
                            .size(TagSize::Small)
                            .tone(Tone::Success)
                            .build(cx),
                    ),
            );
        }
        let mut list = col().gap(t.spacing.s2).grow(1.0);
        for feature in self.features {
            list = list.child(
                row()
                    .gap(t.spacing.s2)
                    .align(Align::Start)
                    .child(
                        row()
                            .h(t.text.sm.line)
                            .shrink(0.0)
                            .center()
                            .child(icon(Builtin::Check).size(14.0).color(c.accent).el()),
                    )
                    .child(words(t, feature, c.text_body).grow(1.0).min_w(0.0)),
            );
        }
        let (label, variant) = if self.current {
            (self.labels.current, ButtonVariant::Secondary)
        } else if featured {
            (self.labels.choose, ButtonVariant::Primary)
        } else {
            (self.labels.choose, ButtonVariant::Secondary)
        };
        let mut press = Button::new(format!("{key}:choose"), label)
            .variant(variant)
            .disabled(self.current);
        if let Some(f) = self.on_choose {
            press = press.on_press(move |s, a| f(s, a));
        }
        let card = col()
            .key(self.key)
            .role(Role::Group)
            .label(self.name)
            .w_full()
            .h_full()
            .pad(t.spacing.s5)
            .gap(t.spacing.s4)
            .child(
                col()
                    .gap(t.spacing.s1)
                    .child(head)
                    .child(words(t, self.blurb, c.text_muted)),
            )
            .child(price)
            .child(rule(t))
            .child(list)
            .child(press.build(cx).w_full());
        let card = card_frame(t, CardStyle::Raised, card);
        if featured {
            card.border(2.0, c.accent)
        } else {
            card
        }
    }
}

/// The words of a [`StockLevel`].
#[derive(Clone, Debug)]
pub struct StockLabels {
    /// What is measured ("Stock").
    pub name: String,
    /// With plenty ("In stock").
    pub plenty: String,
    /// With few left, the count in the place of `{n}` ("Only {n} left").
    pub low: String,
    /// With none ("Sold out").
    pub out: String,
}

/// What is left of a thing: a dot and words that say it, and a bar that empties. Few is in the
/// warning tone, none in the danger tone.
pub struct StockLevel {
    key: Key,
    labels: StockLabels,
    left: u32,
    of: u32,
    low: u32,
}

impl StockLevel {
    /// `left` of `of`.
    pub fn new(key: impl Into<Key>, labels: StockLabels, left: u32, of: u32) -> StockLevel {
        StockLevel {
            key: key.into(),
            labels,
            left,
            of,
            low: 5,
        }
    }

    /// The count at or under which it is few (5 by default).
    pub fn low_at(mut self, n: u32) -> Self {
        self.low = n;
        self
    }

    /// Builds the meter.
    pub fn build<S: 'static>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str().to_string();
        let (tone, said) = if self.left == 0 {
            (Tone::Danger, self.labels.out)
        } else if self.left <= self.low {
            (
                Tone::Warning,
                self.labels
                    .low
                    .replace("{n}", &cx.number(f64::from(self.left), 0)),
            )
        } else {
            (Tone::Success, self.labels.plenty)
        };
        let part = share(f64::from(self.left), f64::from(self.of));
        col()
            .key(self.key)
            .role(Role::ProgressBar)
            .label(self.labels.name)
            .value_text(said.clone())
            .w_full()
            .gap(t.spacing.s2)
            .child(
                row()
                    .align(Align::Center)
                    .gap(t.spacing.s2)
                    .a11y_hidden(true)
                    .child(el().size(8.0, 8.0).radius(4.0).fill(tone_color(t, tone)))
                    .child(words(t, said, c.text_body)),
            )
            .child(
                el().w_full()
                    .h(6.0)
                    .radius(t.radii.pill)
                    .fill(c.line)
                    .child(
                        el().key(format!("{key}:fill"))
                            .w_frac(part)
                            .h(6.0)
                            .radius(t.radii.pill)
                            .fill(tone_color(t, tone))
                            .animate(gentle(t)),
                    ),
            )
    }
}

/// The days, hours, minutes and seconds of a span of `seconds`.
pub fn countdown_parts(seconds: u64) -> [u64; 4] {
    [
        seconds / 86_400,
        seconds / 3_600 % 24,
        seconds / 60 % 60,
        seconds % 60,
    ]
}

/// The words of a [`SaleCountdown`].
#[derive(Clone, Debug)]
pub struct SaleLabels {
    /// What ends ("Spring sale ends in").
    pub name: String,
    /// Under the days.
    pub days: String,
    /// Under the hours.
    pub hours: String,
    /// Under the minutes.
    pub minutes: String,
    /// Under the seconds.
    pub seconds: String,
    /// Said once it has ended.
    pub ended: String,
}

/// How long a sale still runs, in days, hours, minutes and seconds that roll. The app holds the
/// seconds left; [`SaleCountdown::on_second`] runs each second while some are.
pub struct SaleCountdown<S> {
    key: Key,
    labels: SaleLabels,
    left: u64,
    on_second: Option<Action<S>>,
}

impl<S: 'static> SaleCountdown<S> {
    /// `left` seconds to go.
    pub fn new(key: impl Into<Key>, labels: SaleLabels, left: u64) -> SaleCountdown<S> {
        SaleCountdown {
            key: key.into(),
            labels,
            left,
            on_second: None,
        }
    }

    /// Runs each second while time is left: take one off.
    pub fn on_second(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_second = Some(Rc::new(f));
        self
    }

    /// Builds the countdown.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str().to_string();
        let l = self.labels;
        let parts = countdown_parts(self.left);
        let spoken = if self.left == 0 {
            l.ended.clone()
        } else {
            format!(
                "{} {}, {} {}, {} {}",
                parts[0], l.days, parts[1], l.hours, parts[2], l.minutes
            )
        };
        let mut root = wrap_row()
            .key(self.key)
            .role(Role::Group)
            .label(l.name.clone())
            .value_text(spoken)
            .w_full()
            .align(Align::Center)
            .justify(Justify::SpaceBetween)
            .gap(t.spacing.s4)
            .pad(t.spacing.s4)
            .child(strong(t, l.name).a11y_hidden(true));
        if self.left == 0 {
            return card_frame(
                t,
                CardStyle::Raised,
                root.child(words(t, l.ended, c.text_muted).a11y_hidden(true)),
            );
        }
        let mut boxes = row().gap(t.spacing.s2).a11y_hidden(true);
        for (i, (n, unit)) in parts
            .into_iter()
            .zip([l.days, l.hours, l.minutes, l.seconds])
            .enumerate()
        {
            boxes = boxes.child(
                col()
                    .align(Align::Center)
                    .min_w(scaled(t, 54.0))
                    .pad_xy(t.spacing.s2, t.spacing.s2)
                    .radius(t.radii.medium)
                    .fill(c.sunken)
                    .child(
                        row()
                            .dir(weft::Direction::Ltr)
                            .child(
                                RollingNumber::new(format!("{key}:{i}:tens"), (n / 10) as f64)
                                    .size(TypeSize::Lg)
                                    .build(cx),
                            )
                            .child(
                                RollingNumber::new(format!("{key}:{i}:ones"), (n % 10) as f64)
                                    .size(TypeSize::Lg)
                                    .build(cx),
                            ),
                    )
                    .child(caption(t, unit)),
            );
        }
        root = root.child(boxes);
        if let Some(f) = self.on_second {
            root = root.on_visible_interval_with(1.0, move |s, a| f(s, a));
        }
        card_frame(t, CardStyle::Raised, root)
    }
}
