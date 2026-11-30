//! Elements: the tree a view function returns. Every builder consumes the
//! element and returns it, so a screen reads as one expression.

use std::fmt;
use std::rc::Rc;
use std::sync::Arc;

use weft_base::{Color, Point};

/// What a handler is: it runs with the app's state and may change it.
pub(crate) type Handler<S> = Rc<dyn Fn(&mut S)>;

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
}

/// One node of a screen. `S` is the app's state; handlers receive `&mut S`.
pub struct El<S = ()> {
    pub(crate) props: Props<S>,
    pub(crate) children: Vec<El<S>>,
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
        },
        children: Vec::new(),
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
}
