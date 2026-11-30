//! Elements: the tree a view function returns. Every builder consumes the
//! element and returns it, so a screen reads as one expression.

use std::fmt;
use std::rc::Rc;
use std::sync::Arc;

use weft_base::{Color, Point};
pub use weft_platform::{Cursor, KeyEvent, Mods};

use crate::motion::{Motion, Transition};

/// What a handler is: it runs with the app's state and may change it.
pub(crate) type Handler<S> = Rc<dyn Fn(&mut S)>;

/// Which part of a drag an event is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DragPhase {
    /// The button went down on the element.
    Start,
    /// The pointer moved with the button down, wherever it is.
    Move,
    /// The button went up.
    End,
}

/// A drag the element took hold of when the button went down on it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DragEvent {
    pub phase: DragPhase,
    /// Logical px moved since the button went down.
    pub dx: f32,
    pub dy: f32,
}

/// The wheel or trackpad scrolling over an element, in logical px as the system reports it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WheelEvent {
    pub dx: f32,
    pub dy: f32,
}

/// A name for an element that stays the same from one frame to the next.
/// Scripts, tests and `Runtime::press_key` find elements by it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Key(Arc<str>);

impl Key {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl From<&str> for Key {
    fn from(s: &str) -> Key {
        Key(s.into())
    }
}

impl From<String> for Key {
    fn from(s: String) -> Key {
        Key(s.into())
    }
}

impl From<&String> for Key {
    fn from(s: &String) -> Key {
        Key(s.as_str().into())
    }
}

macro_rules! key_from_int {
    ($($t:ty),*) => {$(
        impl From<$t> for Key {
            fn from(n: $t) -> Key {
                Key(n.to_string().into())
            }
        }
    )*};
}
key_from_int!(u32, u64, usize, i32, i64);

/// What an element is, for assistive tools, tests and scripts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Role {
    #[default]
    Generic,
    Group,
    Text,
    Heading,
    Button,
    Switch,
    Checkbox,
    Link,
    Image,
    List,
    ListItem,
}

impl Role {
    pub fn as_str(self) -> &'static str {
        match self {
            Role::Generic => "generic",
            Role::Group => "group",
            Role::Text => "text",
            Role::Heading => "heading",
            Role::Button => "button",
            Role::Switch => "switch",
            Role::Checkbox => "checkbox",
            Role::Link => "link",
            Role::Image => "image",
            Role::List => "list",
            Role::ListItem => "listitem",
        }
    }
}

/// Where children sit on the cross axis.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Start,
    Center,
    End,
    /// Fill the cross axis (the default).
    Stretch,
}

/// Where children sit on the main axis.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Justify {
    Start,
    Center,
    End,
    SpaceBetween,
    SpaceAround,
    SpaceEvenly,
}

/// A drop shadow under an element's box.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shadow {
    pub offset: Point,
    pub blur: f32,
    pub spread: f32,
    pub color: Color,
}

impl Shadow {
    pub fn new(dx: f32, dy: f32, blur: f32, spread: f32, color: Color) -> Shadow {
        Shadow {
            offset: Point::new(dx, dy),
            blur,
            spread,
            color,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Len {
    Auto,
    Px(f32),
    /// The whole of the parent's content box.
    Full,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Dir {
    Row,
    Col,
}

/// Everything about an element except its children.
pub(crate) struct Props<S> {
    /// `Some` for a text element, which is a leaf.
    pub text: Option<String>,
    pub key: Option<Key>,
    pub role: Option<Role>,
    pub label: Option<String>,
    pub checked: Option<bool>,
    pub dir: Dir,
    pub width: Len,
    pub height: Len,
    pub grow: f32,
    pub shrink: f32,
    pub gap: f32,
    pub pad_x: f32,
    pub pad_y: f32,
    pub align: Option<Align>,
    pub justify: Option<Justify>,
    pub absolute: bool,
    pub left: Option<f32>,
    pub top: Option<f32>,
    pub right: Option<f32>,
    pub bottom: Option<f32>,
    pub fill: Option<Color>,
    pub border: Option<(f32, Color)>,
    pub radius: f32,
    pub shadow: Option<Shadow>,
    pub opacity: f32,
    pub clip: bool,
    pub font_size: f32,
    pub weight: u16,
    pub color: Option<Color>,
    pub on_press: Option<Handler<S>>,
    pub on_hover: Option<Rc<dyn Fn(&mut S, bool)>>,
    pub on_drag: Option<Rc<dyn Fn(&mut S, DragEvent)>>,
    pub on_wheel: Option<Rc<dyn Fn(&mut S, WheelEvent)>>,
    pub on_key: Option<Rc<dyn Fn(&mut S, &KeyEvent) -> bool>>,
    pub hover_fill: Option<Color>,
    pub pressed_fill: Option<Color>,
    pub cursor: Option<Cursor>,
    pub focusable: bool,
    pub disabled: bool,
    pub focus_ring: Option<Color>,
    pub translate: Point,
    pub scale: f32,
    pub animate: Option<Motion>,
    pub enter: Option<Transition>,
    pub exit: Option<Transition>,
}

/// A subtree that is built only when its version is not the one the kept tree has.
pub(crate) struct Memo<S> {
    pub version: u64,
    pub build: Box<dyn FnOnce() -> El<S>>,
}

/// One node of a screen. `S` is the app's state; handlers receive `&mut S`.
pub struct El<S = ()> {
    pub(crate) props: Props<S>,
    pub(crate) children: Vec<El<S>>,
    pub(crate) memo: Option<Memo<S>>,
}

fn make<S>(dir: Dir, text: Option<String>) -> El<S> {
    El {
        props: Props {
            text,
            key: None,
            role: None,
            label: None,
            checked: None,
            dir,
            width: Len::Auto,
            height: Len::Auto,
            grow: 0.0,
            shrink: 1.0,
            gap: 0.0,
            pad_x: 0.0,
            pad_y: 0.0,
            align: None,
            justify: None,
            absolute: false,
            left: None,
            top: None,
            right: None,
            bottom: None,
            fill: None,
            border: None,
            radius: 0.0,
            shadow: None,
            opacity: 1.0,
            clip: false,
            font_size: 14.0,
            weight: 400,
            color: None,
            on_press: None,
            on_hover: None,
            on_drag: None,
            on_wheel: None,
            on_key: None,
            hover_fill: None,
            pressed_fill: None,
            cursor: None,
            focusable: false,
            disabled: false,
            focus_ring: None,
            translate: Point::ZERO,
            scale: 1.0,
            animate: None,
            enter: None,
            exit: None,
        },
        children: Vec::new(),
        memo: None,
    }
}

/// A box whose children stack top to bottom.
pub fn el<S>() -> El<S> {
    make(Dir::Col, None)
}

/// A box whose children sit left to right.
pub fn row<S>() -> El<S> {
    make(Dir::Row, None)
}

/// A box whose children stack top to bottom.
pub fn col<S>() -> El<S> {
    make(Dir::Col, None)
}

/// A run of text that wraps to the width it is given. Children of a text
/// element are ignored.
pub fn text<S>(s: impl Into<String>) -> El<S> {
    let mut e = make(Dir::Row, Some(s.into()));
    e.props.role = Some(Role::Text);
    e
}

/// A keyed subtree that is built only when `version` differs from the one the kept tree
/// holds for the key: when it is the same, `build` does not run and the old elements, their
/// layout, shaped text and state stay as they were. Bump the version whenever what `build`
/// would make is not the same as last time.
///
/// `build` has no borrow of the state (the view's `&S` is gone when it runs), so it owns what
/// it needs: copies, or `Rc` and `Arc` of shared data. The element it returns takes the
/// place of this one, and takes `key`; styling chained onto the return value of `memo` is
/// not kept, so put it inside `build`.
pub fn memo<S>(
    key: impl Into<Key>,
    version: u64,
    build: impl FnOnce() -> El<S> + 'static,
) -> El<S> {
    let mut e = make(Dir::Col, None);
    e.props.key = Some(key.into());
    e.memo = Some(Memo {
        version,
        build: Box::new(build),
    });
    e
}

impl<S> El<S> {
    pub fn key(mut self, key: impl Into<Key>) -> Self {
        self.props.key = Some(key.into());
        self
    }

    pub fn w(mut self, w: f32) -> Self {
        self.props.width = Len::Px(w);
        self
    }

    pub fn h(mut self, h: f32) -> Self {
        self.props.height = Len::Px(h);
        self
    }

    pub fn size(self, w: f32, h: f32) -> Self {
        self.w(w).h(h)
    }

    pub fn w_full(mut self) -> Self {
        self.props.width = Len::Full;
        self
    }

    pub fn h_full(mut self) -> Self {
        self.props.height = Len::Full;
        self
    }

    /// Share of the free space on the main axis this element takes, relative to its siblings.
    pub fn grow(mut self, factor: f32) -> Self {
        self.props.grow = factor;
        self
    }

    /// Share of the overflow on the main axis this element gives up (1 by default).
    pub fn shrink(mut self, factor: f32) -> Self {
        self.props.shrink = factor;
        self
    }

    /// Space between children.
    pub fn gap(mut self, gap: f32) -> Self {
        self.props.gap = gap;
        self
    }

    pub fn pad(self, pad: f32) -> Self {
        self.pad_xy(pad, pad)
    }

    pub fn pad_xy(mut self, x: f32, y: f32) -> Self {
        self.props.pad_x = x;
        self.props.pad_y = y;
        self
    }

    pub fn align(mut self, align: Align) -> Self {
        self.props.align = Some(align);
        self
    }

    pub fn justify(mut self, justify: Justify) -> Self {
        self.props.justify = Some(justify);
        self
    }

    /// Children centred on both axes.
    pub fn center(self) -> Self {
        self.align(Align::Center).justify(Justify::Center)
    }

    /// Takes the element out of the flow; place it with `left`, `top`, `right`, `bottom`
    /// from its parent's edges.
    pub fn absolute(mut self) -> Self {
        self.props.absolute = true;
        self
    }

    pub fn left(mut self, v: f32) -> Self {
        self.props.left = Some(v);
        self
    }

    pub fn top(mut self, v: f32) -> Self {
        self.props.top = Some(v);
        self
    }

    pub fn right(mut self, v: f32) -> Self {
        self.props.right = Some(v);
        self
    }

    pub fn bottom(mut self, v: f32) -> Self {
        self.props.bottom = Some(v);
        self
    }

    pub fn fill(mut self, color: Color) -> Self {
        self.props.fill = Some(color);
        self
    }

    /// An outline that also takes `width` from the inside of the box.
    pub fn border(mut self, width: f32, color: Color) -> Self {
        self.props.border = Some((width, color));
        self
    }

    pub fn radius(mut self, radius: f32) -> Self {
        self.props.radius = radius;
        self
    }

    pub fn shadow(mut self, shadow: Shadow) -> Self {
        self.props.shadow = Some(shadow);
        self
    }

    /// 0 (gone) to 1 (as drawn); applies to the element and everything in it.
    pub fn opacity(mut self, opacity: f32) -> Self {
        self.props.opacity = opacity;
        self
    }

    /// Cuts what is drawn inside this element to its rounded box.
    pub fn clip(mut self) -> Self {
        self.props.clip = true;
        self
    }

    pub fn font_size(mut self, size: f32) -> Self {
        self.props.font_size = size;
        self
    }

    /// 100 to 900.
    pub fn weight(mut self, weight: u16) -> Self {
        self.props.weight = weight;
        self
    }

    /// The colour of the element's text.
    pub fn color(mut self, color: Color) -> Self {
        self.props.color = Some(color);
        self
    }

    pub fn role(mut self, role: Role) -> Self {
        self.props.role = Some(role);
        self
    }

    /// The name assistive tools and scripts know the element by.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.props.label = Some(label.into());
        self
    }

    /// The on/off state of a switch or checkbox, as the tree reports it.
    pub fn checked(mut self, on: bool) -> Self {
        self.props.checked = Some(on);
        self
    }

    pub fn child(mut self, child: El<S>) -> Self {
        self.children.push(child);
        self
    }

    pub fn children(mut self, children: impl IntoIterator<Item = El<S>>) -> Self {
        self.children.extend(children);
        self
    }

    /// Runs when a press lands on this element, or on something inside it that
    /// has no handler of its own.
    pub fn on_press(mut self, handler: impl Fn(&mut S) + 'static) -> Self {
        self.props.on_press = Some(Rc::new(handler));
        self
    }

    /// Runs when the pointer enters (`true`) or leaves (`false`) the element or anything in it.
    pub fn on_hover(mut self, handler: impl Fn(&mut S, bool) + 'static) -> Self {
        self.props.on_hover = Some(Rc::new(handler));
        self
    }

    /// Takes hold of a drag that starts on this element (or on something inside it that
    /// has no drag handler) until the button goes up.
    pub fn on_drag(mut self, handler: impl Fn(&mut S, DragEvent) + 'static) -> Self {
        self.props.on_drag = Some(Rc::new(handler));
        self
    }

    /// Runs for the wheel over this element, or over something inside it that has no handler.
    pub fn on_wheel(mut self, handler: impl Fn(&mut S, WheelEvent) + 'static) -> Self {
        self.props.on_wheel = Some(Rc::new(handler));
        self
    }

    /// Runs for a key pressed while this element or something inside it has the focus, after
    /// the handlers deeper in the tree. Return true when the key is dealt with; it then goes
    /// no further out.
    pub fn on_key(mut self, handler: impl Fn(&mut S, &KeyEvent) -> bool + 'static) -> Self {
        self.props.on_key = Some(Rc::new(handler));
        self
    }

    /// The fill while the pointer is over the element (or something in it).
    pub fn hover_fill(mut self, color: Color) -> Self {
        self.props.hover_fill = Some(color);
        self
    }

    /// The fill while a press that started on this element (it needs `on_press`) is held and
    /// the pointer is still over it.
    pub fn pressed_fill(mut self, color: Color) -> Self {
        self.props.pressed_fill = Some(color);
        self
    }

    /// The pointer shape over the element, and over what is in it that names none.
    pub fn cursor(mut self, cursor: Cursor) -> Self {
        self.props.cursor = Some(cursor);
        self
    }

    /// The element can take the focus: by Tab, and by a press on it.
    pub fn focusable(mut self) -> Self {
        self.props.focusable = true;
        self
    }

    /// A disabled element, and everything in it, takes no focus, no press and no drag, and has
    /// no hover or pressed fill.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.props.disabled = disabled;
        self
    }

    /// The colour of the 2 px ring drawn 2 px outside the element while it has the focus
    /// from the keyboard.
    pub fn focus_ring(mut self, color: Color) -> Self {
        self.props.focus_ring = Some(color);
        self
    }

    /// Moves the element and what is in it by `(x, y)` px when it is drawn. Layout does not
    /// see it, and a press lands where the element is drawn.
    pub fn translate(mut self, x: f32, y: f32) -> Self {
        self.props.translate = Point::new(x, y);
        self
    }

    /// Scales the element and what is in it about its centre when it is drawn. Layout does
    /// not see it, and a press lands where the element is drawn.
    pub fn scale(mut self, scale: f32) -> Self {
        self.props.scale = scale;
        self
    }

    /// When the fill, text or border colour, opacity, radius, translate, scale, size or place
    /// (from layout) of this kept element differs from the last frame's, it moves to the new
    /// value with `motion`, a spring from the theme's tokens or one of `Motion`'s, instead of
    /// jumping. A change while it is moving carries on from where it is and, for a spring,
    /// at the speed it has. Needs a `key`, or the same place in the tree, to be the same
    /// element from frame to frame. What is in the element moves with it; its size changes
    /// but what is in it is placed at once.
    pub fn animate(mut self, motion: impl Into<Motion>) -> Self {
        self.props.animate = Some(motion.into());
        self
    }

    /// How the element comes in when it is new to the view (not in the first frame): it
    /// moves from the look `transition` names to its own.
    pub fn enter(mut self, transition: Transition) -> Self {
        self.props.enter = Some(transition);
        self
    }

    /// How a keyed element goes when the view stops having it: it stays, drawn but out of
    /// reach of the pointer, focus and keys (the tree dump marks it `leaving`), while it moves
    /// to the look `transition` names, and is dropped then. It is out of the layout at once.
    /// If the view has it again meanwhile it comes back.
    pub fn exit(mut self, transition: Transition) -> Self {
        self.props.exit = Some(transition);
        self
    }
}
