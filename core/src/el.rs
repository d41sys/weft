//! Elements: the tree a view function returns. Every builder consumes the
//! element and returns it, so a screen reads as one expression.

use std::any::Any;
use std::cell::RefCell;
use std::fmt;
use std::marker::PhantomData;
use std::rc::Rc;
use std::sync::Arc;

use weft_base::{BlendMode, Color, Direction, Point, Size};
use weft_gfx::GradientStop;
pub use weft_platform::{Cursor, KeyEvent, Mods};

use crate::a11y::Adjust;
use crate::act::Act;
use crate::dnd::ItemDrop;
use crate::drops::DropEvent;
use crate::field::{FieldProps, Part};
use crate::grid::Track;
use crate::icon::IconPaint;
use crate::image::ImageSpec;
use crate::list::ListSpec;
use crate::motion::{Motion, Transition};
use crate::nav::Nav;
use crate::overlay::OverlaySpec;
use crate::rich::{Link, LinkHandler, LinkHoverHandler, Para};
use crate::scroll::{ScrollProps, ScrollState};
use crate::select::{CopySep, SelectionAction, SourceRef};
use crate::theme::Theme;

/// Type-erased app state passed to internal handlers inside [`RuntimeCore`].
pub(crate) type AnyState = dyn Any;

#[inline]
pub(crate) fn downcast_ref<S: 'static>(any: &AnyState) -> &S {
    any.downcast_ref::<S>()
        .expect("weft internal state type mismatch")
}

#[inline]
pub(crate) fn downcast_mut<S: 'static>(any: &mut AnyState) -> &mut S {
    any.downcast_mut::<S>()
        .expect("weft internal state type mismatch")
}

/// What a handler is: it runs with the app's state, which it may change, and the window,
/// which it may ask things of.
pub(crate) type Handler = Rc<dyn Fn(&mut AnyState, &mut Act)>;
pub(crate) type HoverHandler = Rc<dyn Fn(&mut AnyState, &mut Act, bool)>;
pub(crate) type DragHandler = Rc<dyn Fn(&mut AnyState, &mut Act, DragEvent)>;
pub(crate) type PointerMoveHandler = Rc<dyn Fn(&mut AnyState, &mut Act, Point)>;
pub(crate) type WheelHandler = Rc<dyn Fn(&mut AnyState, &mut Act, WheelEvent)>;
pub(crate) type KeyHandler = Rc<dyn Fn(&mut AnyState, &mut Act, &KeyEvent) -> bool>;
pub(crate) type DropHandler = Rc<dyn Fn(&mut AnyState, &mut Act, &DropEvent)>;
pub(crate) type ScrollHandler = Rc<dyn Fn(&mut AnyState, &mut Act, ScrollState)>;
pub(crate) type ItemDropHandler = Rc<dyn Fn(&mut AnyState, &mut Act, &ItemDrop)>;
pub(crate) type ContextHandler = Rc<dyn Fn(&mut AnyState, &mut Act, ContextEvent)>;
pub(crate) type AdjustHandler = Rc<dyn Fn(&mut AnyState, &mut Act, Adjust)>;
pub(crate) type ExpandHandler = Rc<dyn Fn(&mut AnyState, &mut Act, bool)>;
pub(crate) type TextPasteHandler = Rc<dyn Fn(&mut AnyState, &mut Act, &str)>;
pub(crate) type SelectionHandler = Rc<dyn Fn(&mut AnyState, &mut Act, &str)>;

/// The timer of `on_interval`.
#[derive(Clone)]
pub(crate) struct Interval {
    pub seconds: f32,
    pub handler: Handler,
    /// Only while the element can be seen (`on_visible_interval_with`).
    pub seen_only: bool,
}

impl Interval {
    /// A timer every `seconds`, from a thousandth of a second to some thirty years; none for a
    /// time that is no number.
    fn new<S: 'static>(
        seconds: f32,
        seen_only: bool,
        handler: impl Fn(&mut S, &mut Act) + 'static,
    ) -> Option<Interval> {
        seconds.is_finite().then(|| Interval {
            seconds: seconds.clamp(0.001, crate::cx::MAX_PERIOD),
            handler: Rc::new(move |s, a| handler(downcast_mut::<S>(s), a)),
            seen_only,
        })
    }
}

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
    /// Whether the drag started, moved, or ended.
    pub phase: DragPhase,
    /// Horizontal logical px moved since the button went down.
    pub dx: f32,
    /// Vertical logical px moved since the button went down.
    pub dy: f32,
    /// Where the pointer is, from the top left of the element that took hold of the drag, in
    /// logical px (it can be outside the box while the button is held).
    pub at: Point,
    /// The size of that element's box; zero when the element is not there any more, which only
    /// `on_drag_from_press` hears of.
    pub size: Size,
    /// The size of the box that element is laid out in: what a divider divides.
    pub within: Size,
    /// The element is laid out right to left.
    pub rtl: bool,
}

/// Which way round a translate goes ([`El::translate_round`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RoundWay {
    /// The shorter one, and up when both are as long.
    #[default]
    Nearest,
    /// Up, whatever the distance.
    Up,
    /// Down, whatever the distance.
    Down,
}

/// The wheel or trackpad scrolling over an element, in logical px as the system reports it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WheelEvent {
    /// How far the content goes to the right, in logical px: add it to where the content is.
    pub dx: f32,
    /// How far the content goes down, in logical px: a wheel that scrolls a page down is
    /// negative.
    pub dy: f32,
    /// The modifier keys held.
    pub mods: Mods,
    /// Where the pointer is, from the top left of the element whose handler runs, in logical
    /// px: the point to anchor a wheel zoom on.
    pub at: Point,
    /// The size of that element's box.
    pub size: Size,
}

impl WheelEvent {
    /// What this wheel multiplies a zoom by, for an element that zooms on it: more than 1 (closer)
    /// for a wheel turned away from the person, which scrolls a page up.
    pub fn zoom_factor(&self) -> f32 {
        (1.0 + self.dy * 0.002).clamp(0.8, 1.25)
    }
}

/// A request for the context menu of an element: a secondary click (the right button, or Ctrl
/// and the primary button on macOS), the Menu key, or Shift+F10.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ContextEvent {
    /// Where the menu is to open, in window space: the point of the click, or, for the
    /// keyboard, the lower left corner of the element that has the focus.
    pub at: Point,
    /// The request came from the keyboard, so the focus is to move into the menu.
    pub keyboard: bool,
}

/// A name for an element that stays the same from one frame to the next.
/// Scripts, tests and `Runtime::press_key` find elements by it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Key(Arc<str>);

impl Key {
    /// Returns the key as a string slice.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The key of a number. Small ones, which a view asks for again in every frame for the rows
    /// and cells it makes, are made once.
    fn of_number<N: Copy + fmt::Display + TryInto<usize>>(n: N) -> Key {
        const MOST: usize = 4096;
        thread_local! {
            static MADE: RefCell<Vec<Option<Key>>> = const { RefCell::new(Vec::new()) };
        }
        let new = || Key(n.to_string().into());
        match n.try_into() {
            Ok(i) if i < MOST => MADE.with_borrow_mut(|made| {
                if made.len() <= i {
                    made.resize(i + 1, None);
                }
                made[i].get_or_insert_with(new).clone()
            }),
            _ => new(),
        }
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
                Key::of_number(n)
            }
        }
    )*};
}
key_from_int!(u32, u64, usize, i32, i64);

/// What an element is, for assistive tools, tests and scripts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Role {
    /// A generic container with no specialized semantic role.
    #[default]
    Generic,
    /// A logical group of related elements.
    Group,
    /// Static text content.
    Text,
    /// A section heading.
    Heading,
    /// An interactive button.
    Button,
    /// A two-state toggle switch.
    Switch,
    /// A checkable box.
    Checkbox,
    /// A navigable hyperlink.
    Link,
    /// A graphic or image.
    Image,
    /// A video: the frames of a `video` element.
    Video,
    /// A list of items.
    List,
    /// An item within a list.
    ListItem,
    /// An editable text input field.
    Textbox,
    /// A text field that holds a secret (`El::masked`).
    Password,
    /// A box that asks for an answer before the person goes on, an overlay usually.
    Dialog,
    /// A list of commands that opens from something and closes after one is chosen.
    Menu,
    /// One command of a menu; with `checked` it is one that is on or off.
    MenuItem,
    /// A short note that names what the pointer rests on.
    Tooltip,
    /// A list of choices, one of which is taken.
    ListBox,
    /// One choice of a list box.
    Option,
    /// The part of a select that shows the choice and opens the list.
    ComboBox,
    /// Words that are told as they appear, at once: an error, a warning. A change of what is in
    /// it is announced by assistive tools (as `live(Live::Assertive)` does), and so is the whole
    /// of one that appears after the tools have the tree.
    Alert,
    /// Words about how things are going that are told when the person is free: "3 results",
    /// "Saved". A change of what is in it is announced politely (as `live(Live::Polite)` does),
    /// and so is the whole of one that appears after the tools have the tree.
    Status,
    /// A part of the page the person opens and closes (`disclosure`).
    Disclosure,
    /// What a disclosure shows while it is closed, and what opens it: a button with an
    /// expanded state.
    Summary,
    /// A control that takes a value from a range: a slider.
    Slider,
    /// A value stepped up and down by keys and typed in: a segment of a date or a time, a
    /// number field. Its range and value are told like a slider's.
    SpinButton,
    /// One choice of a radio group (or a segmented control); `checked` says which is taken.
    Radio,
    /// A set of choices of which one is taken.
    RadioGroup,
    /// One of the tabs of a tab list; `selected` says which is shown.
    Tab,
    /// The row of tabs that choose what a panel shows.
    TabList,
    /// What a tab shows.
    TabPanel,
    /// How far something has got (`range`), or that it is busy with no end in sight.
    ProgressBar,
    /// A row of commands.
    Toolbar,
    /// A line between parts of a page.
    Separator,
    /// A part of the page that leads to other parts: a sidebar, a trail of breadcrumbs.
    Navigation,
    /// The handle between two panes, which moves with the keys; it has a `range`.
    Splitter,
    /// A stream of items that goes on as the person reads, a conversation or a log: it is a
    /// `list` whose rows are told with their place and the size of the whole (`a11y_items`),
    /// and more of them may come at either end.
    Feed,
    /// One whole item of a feed, read as one: a message of a conversation, a post. Label it.
    Article,
    /// The part of a page that is about the page, the head: a title and what leads on from it.
    Banner,
    /// What the page is for. A window has one.
    Main,
    /// What is said about the page, at its foot: authorship, rights.
    ContentInfo,
    /// A part that is about the main part and makes sense on its own: a side panel of details.
    Complementary,
    /// A part a person may want to go to, which has a name (`label`).
    Region,
    /// The part of a page where something is looked for.
    Search,
    /// A set of fields that are sent together; give it a name.
    Form,
    /// Rows and columns of cells that the keys walk: a table of data. It says how many rows and
    /// columns there are in all (`a11y_grid`), also when only some rows are built; each row
    /// knows its place (`a11y_cell`, and a `list` of rows tells it by itself).
    Grid,
    /// A grid whose rows open to show rows under them.
    TreeGrid,
    /// A list of items that open to show the items under them; an item says its level
    /// (`tree_level`), its place among its siblings (`a11y_position`) and whether it is open
    /// (`expanded`).
    Tree,
    /// One item of a tree.
    TreeItem,
    /// A row of cells in a grid.
    Row,
    /// A cell of a grid.
    Cell,
    /// The cell that names a column.
    ColumnHeader,
    /// The cell that names a row.
    RowHeader,
}

impl Role {
    /// Returns the lowercase role name string.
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
            Role::Video => "video",
            Role::List => "list",
            Role::ListItem => "listitem",
            Role::Textbox => "textbox",
            Role::Password => "password",
            Role::Dialog => "dialog",
            Role::Menu => "menu",
            Role::MenuItem => "menuitem",
            Role::Tooltip => "tooltip",
            Role::ListBox => "listbox",
            Role::Option => "option",
            Role::ComboBox => "combobox",
            Role::Alert => "alert",
            Role::Status => "status",
            Role::Disclosure => "disclosure",
            Role::Summary => "summary",
            Role::Slider => "slider",
            Role::SpinButton => "spinbutton",
            Role::Radio => "radio",
            Role::RadioGroup => "radiogroup",
            Role::Tab => "tab",
            Role::TabList => "tablist",
            Role::TabPanel => "tabpanel",
            Role::ProgressBar => "progressbar",
            Role::Toolbar => "toolbar",
            Role::Separator => "separator",
            Role::Navigation => "navigation",
            Role::Splitter => "splitter",
            Role::Feed => "feed",
            Role::Article => "article",
            Role::Banner => "banner",
            Role::Main => "main",
            Role::ContentInfo => "contentinfo",
            Role::Complementary => "complementary",
            Role::Region => "region",
            Role::Search => "search",
            Role::Form => "form",
            Role::Grid => "grid",
            Role::TreeGrid => "treegrid",
            Role::Tree => "tree",
            Role::TreeItem => "treeitem",
            Role::Row => "row",
            Role::Cell => "cell",
            Role::ColumnHeader => "columnheader",
            Role::RowHeader => "rowheader",
        }
    }
}

/// Where children sit on the cross axis.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    /// Align children at the start of the cross axis.
    Start,
    /// Center children along the cross axis.
    Center,
    /// Align children at the end of the cross axis.
    End,
    /// Fill the cross axis (the default).
    Stretch,
}

/// Where children sit on the main axis.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Justify {
    /// Pack children toward the start of the main axis.
    Start,
    /// Center children along the main axis.
    Center,
    /// Pack children toward the end of the main axis.
    End,
    /// Distribute free space evenly between children.
    SpaceBetween,
    /// Distribute free space evenly around each child.
    SpaceAround,
    /// Distribute free space evenly between children and edges.
    SpaceEvenly,
}

/// A shadow of an element's box: cast outside it (a drop shadow, the default), or, with
/// `inset`, cast inside it, as if the box were a hole in a lit surface (a field that is sunk
/// into its card).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shadow {
    /// Shadow offset from the box, in logical px.
    pub offset: Point,
    /// Blur radius in logical px.
    pub blur: f32,
    /// Spread expansion radius in logical px.
    pub spread: f32,
    /// Shadow color.
    pub color: Color,
    /// Drawn inside the box, over its fill and under its border, text and children.
    pub inset: bool,
}

impl Shadow {
    /// A drop shadow: `(dx, dy)` away from the box, blurred over `blur` px and grown by
    /// `spread` on every side.
    pub fn new(dx: f32, dy: f32, blur: f32, spread: f32, color: Color) -> Shadow {
        Shadow {
            offset: Point::new(dx, dy),
            blur,
            spread,
            color,
            inset: false,
        }
    }

    /// A shadow inside the box. The light comes through a hole the size of the box moved by
    /// `(dx, dy)` and shrunk by `spread` on every side; what is outside the hole is in
    /// shadow, blurred over `blur` px. `inset(0.0, 1.0, 3.0, 0.0, color)` darkens the top
    /// edge of a box more than the bottom. It is cut to the box's rounded shape.
    pub fn inset(dx: f32, dy: f32, blur: f32, spread: f32, color: Color) -> Shadow {
        Shadow {
            inset: true,
            ..Shadow::new(dx, dy, blur, spread, color)
        }
    }
}

/// A colour that changes across the box, drawn over its `fill` and under its border, text and
/// children, cut to its rounded corners. Stops run from 0 to 1 in order; a stop before the
/// one that comes before it is held at that one's place.
#[derive(Clone, Debug, PartialEq)]
pub enum Gradient {
    /// Along a line through the middle of the box at `angle` degrees clockwise from up (0 goes
    /// to the top, 90 to the right, 180 to the bottom), long enough that the corners have the
    /// first and the last colour.
    Linear {
        /// Direction angle in degrees clockwise from up.
        angle: f32,
        /// Ordered color stops from 0 to 1.
        stops: Arc<[GradientStop]>,
    },
    /// An ellipse around `center`, given as fractions of the box's width and height (0.5, 0.5
    /// is the middle), that reaches the farthest corner.
    Radial {
        /// Gradient center as normalized fractions of the box size.
        center: Point,
        /// Ordered color stops from 0 to 1.
        stops: Arc<[GradientStop]>,
    },
    /// A true circle around `center` (fractions of the box's width and height). When `radius` is
    /// `None`, the circle reaches the farthest corner (matching CSS `radial-gradient(circle, …)`);
    /// when `Some(px)`, the circle has that radius in logical px.
    RadialCircle {
        /// Gradient center as normalized fractions of the box size.
        center: Point,
        /// Optional explicit radius in logical px (`None` = farthest corner).
        radius: Option<f32>,
        /// Ordered color stops from 0 to 1.
        stops: Arc<[GradientStop]>,
    },
    /// Turning round `center` (fractions of the box, as for `Radial`), clockwise, starting at
    /// `angle` degrees clockwise from up: the stops run once round.
    Conic {
        /// Gradient center as normalized fractions of the box size.
        center: Point,
        /// Starting angle in degrees clockwise from up.
        angle: f32,
        /// Ordered color stops from 0 to 1.
        stops: Arc<[GradientStop]>,
    },
}

/// Stops from `(offset, colour)` pairs: offsets held to 0 to 1 and never going back.
fn stops_of(stops: impl IntoIterator<Item = (f32, Color)>) -> Arc<[GradientStop]> {
    let mut last = 0.0_f32;
    stops
        .into_iter()
        .map(|(offset, color)| {
            last = offset.clamp(0.0, 1.0).max(last);
            GradientStop {
                offset: last,
                color,
            }
        })
        .collect()
}

/// A text's sheen (`El::text_sheen`): the opacity of the words across a band of light, as
/// stops from 0 to 1 over the band, which is `band` px wide.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Sheen {
    pub band: f32,
    pub stops: Arc<[GradientStop]>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Len {
    Auto,
    Px(f32),
    /// The whole of the parent's content box.
    Full,
    /// A share of the parent's content box.
    Frac(f32),
}

/// Room on each side of a box, in logical px.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Edges {
    /// Top inset in logical px.
    pub top: f32,
    /// Right inset in logical px.
    pub right: f32,
    /// Bottom inset in logical px.
    pub bottom: f32,
    /// Left inset in logical px.
    pub left: f32,
}

impl Edges {
    /// The same room on all four sides.
    pub const fn all(v: f32) -> Edges {
        Edges::xy(v, v)
    }

    /// `x` at the left and the right, `y` at the top and the bottom.
    pub const fn xy(x: f32, y: f32) -> Edges {
        Edges {
            top: y,
            right: x,
            bottom: y,
            left: x,
        }
    }

    /// `px` at the top and none on the other sides.
    pub const fn top(px: f32) -> Edges {
        Edges::vertical(px, 0.0)
    }

    /// `top` at the top and `bottom` at the bottom, and none at the sides.
    pub const fn vertical(top: f32, bottom: f32) -> Edges {
        Edges {
            top,
            right: 0.0,
            bottom,
            left: 0.0,
        }
    }

    /// Left plus right.
    pub fn x(&self) -> f32 {
        self.left + self.right
    }

    /// Top plus bottom.
    pub fn y(&self) -> f32 {
        self.top + self.bottom
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Dir {
    Row,
    Col,
}

/// Where in the source an element was made and where it was put in its parent, for the
/// inspector. Debug builds have it; in any other it takes no room and says nothing.
#[derive(Clone, Copy)]
pub(crate) struct Site {
    #[cfg(debug_assertions)]
    made: &'static std::panic::Location<'static>,
    #[cfg(debug_assertions)]
    put: Option<&'static std::panic::Location<'static>>,
}

impl Site {
    #[track_caller]
    fn here() -> Site {
        Site {
            #[cfg(debug_assertions)]
            made: std::panic::Location::caller(),
            #[cfg(debug_assertions)]
            put: None,
        }
    }

    /// The line that puts the element in a parent, the first time it is put in one.
    #[track_caller]
    #[inline]
    fn put(&mut self) {
        #[cfg(debug_assertions)]
        self.put.get_or_insert(std::panic::Location::caller());
    }

    /// The file and line of each, the maker first; empty when the build does not have them.
    pub fn lines(&self) -> impl Iterator<Item = (&'static str, u32)> {
        #[cfg(debug_assertions)]
        let all = [Some(self.made), self.put];
        #[cfg(not(debug_assertions))]
        let all = [None::<&'static std::panic::Location<'static>>; 2];
        all.into_iter().flatten().map(|l| (l.file(), l.line()))
    }
}

/// Everything about an element except its children.
pub(crate) struct Props {
    pub site: Site,
    /// `Some` for a text element, which is a leaf.
    pub text: Option<String>,
    pub key: Option<Key>,
    pub role: Option<Role>,
    pub label: Option<String>,
    /// The element draws this icon in its content box, tinted with `color`.
    pub icon: Option<IconPaint>,
    pub checked: Option<bool>,
    pub dir: Dir,
    pub width: Len,
    pub height: Len,
    pub grow: f32,
    pub shrink: f32,
    pub gap: f32,
    /// The space between the lines of a row that wraps; `gap` when `None`.
    pub line_gap: Option<f32>,
    /// A row whose children flow on to the next line when they do not fit.
    pub wrap: bool,
    pub pad: Edges,
    /// Room outside the box, which the layout leaves between it and its neighbours and the
    /// edges of its parent's content box.
    pub margin: Edges,
    /// Room at the start and the end of the box (the left and the right, or the right and
    /// the left in a right-to-left one), which takes the place of `pad` and `margin` there.
    pub pad_start: Option<f32>,
    pub pad_end: Option<f32>,
    pub margin_start: Option<f32>,
    pub margin_end: Option<f32>,
    /// Where an absolute element is from the start and the end edge of its parent.
    pub inset_start: Option<f32>,
    pub inset_end: Option<f32>,
    /// Where an absolute element's start edge is, as a share of its parent's width from the
    /// parent's start edge (`start_frac`).
    pub inset_start_frac: Option<f32>,
    /// The direction this element and what is in it is laid out and set in; `None` follows the
    /// element around it, and the window.
    pub bidi: Option<Direction>,
    pub align: Option<Align>,
    /// Where this element sits on the cross axis of its parent, instead of what the parent says.
    pub align_self: Option<Align>,
    pub justify: Option<Justify>,
    pub absolute: bool,
    pub left: Option<f32>,
    pub top: Option<f32>,
    pub right: Option<f32>,
    pub bottom: Option<f32>,
    /// The least and most width and height the element is laid out to, in px.
    pub min_w: Option<f32>,
    pub max_w: Option<f32>,
    pub min_h: Option<f32>,
    pub max_h: Option<f32>,
    /// Width over height, for a box that has only one of them.
    pub aspect: Option<f32>,
    pub fill: Option<Color>,
    pub gradient: Option<Gradient>,
    /// A band of light along the text's line (`El::text_sheen`).
    pub sheen: Option<Sheen>,
    pub border: Option<(f32, Color)>,
    /// The radius of each corner: top left, top right, bottom right, bottom left.
    pub radii: [f32; 4],
    /// Drawn in this order, the first on top.
    pub shadows: Vec<Shadow>,
    pub opacity: f32,
    /// The element and what is in it are blurred, a standard deviation in px.
    pub blur: f32,
    /// The shader that draws the element again from its own picture.
    pub effect: Option<Box<crate::drawn::EffectSpec>>,
    /// The box and what is in it are blended with what is behind them by this mode.
    pub blend: BlendMode,
    /// What is behind the box is blurred by this much (a standard deviation, in px) before the
    /// box is drawn over it.
    pub backdrop_blur: f32,
    /// The box is where the system draws a translucent material behind the window.
    pub material: Option<weft_platform::Material>,
    /// A press on the element (where nothing in it takes the press) drags the window, and a
    /// double click zooms it.
    pub titlebar: bool,
    /// How the element looks until the element around it is reached, and while a press on it
    /// is held.
    pub reveal: Option<crate::motion::Reveal>,
    /// The element and what is in it are drawn turned about, left for right, where it is laid
    /// out right to left (`mirror_rtl`).
    pub mirror: bool,
    /// While the focus is in the element, Tab and Shift+Tab go round what is in it only.
    pub focus_scope: bool,
    pub clip: bool,
    /// `Some` for an element made by `path`: the shape it draws.
    pub path: Option<Box<crate::vector::PathSpec>>,
    /// The element and what is in it are cut to this path.
    pub clip_path: Option<Box<crate::vector::ClipPathSpec>>,
    pub font_size: f32,
    pub weight: u16,
    pub color: Option<Color>,
    pub on_press: Option<Handler>,
    pub on_hover: Option<HoverHandler>,
    pub on_drag: Option<DragHandler>,
    /// The `on_drag` of the press runs until the button goes up, whatever the view builds since.
    pub drag_from_press: bool,
    /// Runs as the pointer moves over the element, with the point in its own box.
    pub on_pointer_move: Option<PointerMoveHandler>,
    /// What `on_pointer_move` reads at a point (`pointer_reads`).
    pub pointer_reads: u64,
    pub on_wheel: Option<WheelHandler>,
    /// For which modifiers the element's `on_wheel` takes the wheel from what is inside it.
    pub wheel_claim: Option<Rc<dyn Fn(Mods) -> bool>>,
    pub on_key: Option<KeyHandler>,
    pub shortcuts: Option<Box<crate::shortcuts::RawShortcuts>>,
    pub on_context_menu: Option<ContextHandler>,
    pub hover_fill: Option<Color>,
    pub pressed_fill: Option<Color>,
    pub hover_border: Option<Color>,
    /// The element holds one light among the items in it (`hover_group`).
    pub hover_group: bool,
    /// The fill the element takes while another item of its hover group has the light.
    pub yield_fill: Option<Color>,
    pub pressed_scale: Option<f32>,
    pub cursor: Option<Cursor>,
    pub focusable: bool,
    /// A press in the element that reaches nothing that takes the focus is for the text field
    /// in it (`press_to_field`).
    pub press_to_field: bool,
    pub disabled: bool,
    /// When `true`, pointer hit-testing skips this element and its subtree (`pointer-events: none`).
    pub ignore_pointer: bool,
    pub focus_ring: Option<Color>,
    /// The theme of the element and what is in it, when it is not the one around it (`Cx::themed`).
    pub theme: Option<Rc<Theme>>,
    pub translate: Point,
    /// Its `translate` down goes round in this many px (`translate_round`).
    pub round: Option<(f32, RoundWay)>,
    /// How far it is drawn towards the pointer at most, across and down (`toward_pointer`).
    pub toward: Option<Point>,
    pub scale: Point,
    /// Turns the element about its centre, in radians clockwise.
    pub rotate: f32,
    /// Tilts the element about its horizontal X axis in radians (CSS `rotateX`).
    pub rotate_x: f32,
    /// Tilts the element about its vertical Y axis in radians (CSS `rotateY`).
    pub rotate_y: f32,
    /// Perspective viewing distance in logical px for 3D rotations (`<= 0.0` = orthographic).
    pub perspective: f32,
    /// Normalized transform pivot in `[0.0, 1.0]` of the element's box (default `(0.5, 0.5)`).
    pub transform_origin: Point,
    /// Among its siblings, the higher is drawn later (over) and found first by the pointer.
    pub z_index: i32,
    pub animate: Option<Motion>,
    /// The element is the one with this key that was drawn before (`El::shared`).
    pub shared: Option<Key>,
    /// The height of the element in the layout eases to the height its content asks for.
    pub ease_height: Option<Motion>,
    /// The width of the element in the layout eases to the width it asks for.
    pub ease_width: Option<Motion>,
    /// Another number than the last one shakes the element once.
    pub shake: u64,
    pub enter: Option<Transition>,
    pub exit: Option<Transition>,
    /// The columns of a grid (see `El::grid`); `None` for a flex box.
    pub grid: Option<Vec<Track>>,
    /// The options of a text, and the runs of a rich one (see `rich`).
    pub para: Para,
    /// Set on the element a link of a rich paragraph is.
    pub link: Option<Link>,
    pub on_link: Option<LinkHandler>,
    /// A text whose last child is the element at the end of its last line (see `El::trailing`).
    pub trailing: bool,
    /// That element follows the last letter, instead of standing at the end of the box.
    pub trailing_close: bool,
    pub on_link_hover: Option<LinkHoverHandler>,
    pub scroll: ScrollProps,
    pub on_scroll: Option<ScrollHandler>,
    /// `Some` for an element made by `list`: its rows are built by the runtime.
    pub list: Option<ListSpec>,
    /// `Some` for a `text_field` or a `text_area`: what the app sets on it.
    pub field: Option<Box<FieldProps>>,
    /// Which part of a field this element is, when it is one the runtime made for it.
    pub part: Part,
    /// Whether the text in this element is selectable: `None` follows the element around it.
    pub selectable: Option<bool>,
    /// What a copy puts after the last text in this element, and before the first.
    pub copy_after: Option<CopySep>,
    pub copy_prefix: Option<String>,
    /// The Markdown this element was made from, for copying as Markdown.
    pub source: Option<Box<SourceRef>>,
    /// The item the element adds to the menu of text selected in it (`selection_action`).
    pub selection_action: Option<Box<SelectionAction>>,
    /// What the element says to assistive tools beyond its role and label.
    pub a11y: crate::a11y::A11yProps,
    /// `Some` for an element made by `overlay`: placed against another element, above all.
    pub overlay: Option<Box<OverlaySpec>>,
    /// Arrow keys, Home, End and typing move the focus between the focusable elements in it.
    pub nav: Option<Nav>,
    /// What the runtime shows over the element after the pointer has rested on it.
    pub tooltip: Option<String>,
    /// The most the tooltip is wide, in px; the text wraps at it.
    pub tooltip_w: Option<f32>,
    /// The text shows itself whole in a tooltip while it is cut (`tooltip_when_cut`).
    pub tooltip_cut: bool,
    pub on_drop: Option<DropHandler>,
    /// What the element takes of a drag (`accepts_drop`).
    pub drop_accepts: Option<crate::drops::AcceptFn>,
    /// What the element carries out of the window (`draggable_file`, `draggable_image`).
    pub drag_out: Option<Box<crate::drops::OutSpec>>,
    /// Runs for the steps of a pinch, a rotation or a smart zoom over the element.
    pub on_gesture: Option<crate::zoom::GestureHandler>,
    /// `Some` for an element made by `picture_view`.
    pub zoom: Option<Box<crate::zoom::ZoomSpec>>,
    /// Runs when the second press of a double click is let go on the element.
    pub on_double_click: Option<Handler>,
    /// What the element carries when the person picks it up (`draggable`).
    pub draggable: Option<String>,
    /// Runs when something draggable is dropped on the element.
    pub on_item_drop: Option<ItemDropHandler>,
    /// Stays at the top of the scroll view it is in while its place is scrolled past it.
    pub sticky: bool,
    /// For a grid: how many of its first rows (of cells) stick to the top as `sticky` does.
    pub sticky_rows: usize,
    /// `Some` for an element made by `image`.
    pub image: Option<Box<ImageSpec>>,
    /// `Some` for an element made by `video`.
    pub video: Option<Box<crate::media::VideoSpec>>,
    /// `Some` for an element made by `shader` or `mesh`.
    pub drawn: Option<Box<crate::drawn::DrawnSpec>>,
    /// Runs every this many seconds of the runtime's clock while the element is in the view.
    pub interval: Option<Interval>,
    /// The ask of `Cx::phased` the element is drawn from (`El::phased`), by its id.
    pub phased: Option<u64>,
    /// Runs when the focus comes into the element or something in it, and when it leaves.
    pub on_focus: Option<HoverHandler>,
    /// What an assistive tool's increment, decrement and set-value do.
    pub on_adjust: Option<AdjustHandler>,
    /// What text pasted while the focus is in the element, and in no text field, does.
    pub on_text_paste: Option<TextPasteHandler>,
    /// What an assistive tool's expand and collapse do, when a press does something else.
    pub on_expand: Option<ExpandHandler>,
    /// What each of the custom actions (`a11y_action`) does, in the order they were added.
    pub on_custom: Vec<Handler>,
}

/// What an element that is not made yet stands for.
pub(crate) enum Stand {
    /// A subtree that is built only when its version is not the one the kept tree has.
    Memo {
        version: u64,
        build: Box<dyn FnOnce() -> RawEl>,
    },
    /// The kept node with its key, as it is.
    Kept,
}

/// The little an element has that stands for another.
pub(crate) struct StandIn {
    pub of: Stand,
    pub key: Option<Key>,
    pub theme: Option<Rc<Theme>>,
}

/// The props of an element. One that stands for another has none of its own and reads as a plain
/// box: a view makes hundreds of memos in each frame, and props are thousands of bytes.
pub(crate) struct OwnProps(Option<Box<Props>>);

impl OwnProps {
    pub fn into_box(self) -> Box<Props> {
        self.0.unwrap_or_else(|| Box::new(plain(Dir::Col, None)))
    }
}

impl std::ops::Deref for OwnProps {
    type Target = Props;

    fn deref(&self) -> &Props {
        thread_local! {
            static PLAIN: &'static Props = Box::leak(Box::new(plain(Dir::Col, None)));
        }
        match &self.0 {
            Some(p) => p,
            None => PLAIN.with(|p| *p),
        }
    }
}

impl std::ops::DerefMut for OwnProps {
    fn deref_mut(&mut self) -> &mut Props {
        self.0
            .get_or_insert_with(|| Box::new(plain(Dir::Col, None)))
    }
}

/// Type-erased element tree consumed by [`RuntimeCore`].
pub(crate) struct RawEl {
    /// In a box: an element is moved at every step of its making (and into its parent, and into
    /// the kept tree), and its props are thousands of bytes.
    pub(crate) props: OwnProps,
    pub(crate) children: Vec<RawEl>,
    pub(crate) stand: Option<Box<StandIn>>,
}

impl RawEl {
    /// An element that stands for another.
    pub(crate) fn standing(of: Stand, key: Key) -> RawEl {
        RawEl {
            props: OwnProps(None),
            children: Vec::new(),
            stand: Some(Box::new(StandIn {
                of,
                key: Some(key),
                theme: None,
            })),
        }
    }

    pub(crate) fn key(&self) -> Option<&Key> {
        match &self.stand {
            Some(s) => s.key.as_ref(),
            None => self.props.key.as_ref(),
        }
    }

    pub(crate) fn set_key(&mut self, key: Key) {
        match &mut self.stand {
            Some(s) => s.key = Some(key),
            None => self.props.key = Some(key),
        }
    }
}

/// An element and a kept node are moved all the time: what is big in them is in a box.
const _: () = assert!(size_of::<RawEl>() <= 64 && size_of::<crate::keep::Node>() <= 8);

/// One node of a screen. `S` is the app's state; handlers receive `&mut S` (and, in the
/// `_with` forms, an `&mut Act`).
pub struct El<S = ()> {
    pub(crate) raw: RawEl,
    _state: PhantomData<fn(&mut S)>,
}

impl<S> El<S> {
    /// The element is drawn from the step `Cx::phased` answered with `phase`: the window does
    /// not wake for that ask's next step while every element drawn from it is out of the window
    /// or cut off by what clips around it. `None` (nothing was asked) marks nothing.
    pub fn phased(mut self, phase: impl Into<Option<crate::cx::Phased>>) -> Self {
        if let Some(phase) = phase.into() {
            self.p().phased = Some(phase.ask);
        }
        self
    }

    #[inline]
    pub(crate) fn from_raw(raw: RawEl) -> Self {
        El {
            raw,
            _state: PhantomData,
        }
    }

    #[inline]
    pub(crate) fn into_raw(self) -> RawEl {
        self.raw
    }
}

#[track_caller]
pub(crate) fn make_raw(dir: Dir, text: Option<String>) -> RawEl {
    RawEl {
        props: OwnProps(Some(Box::new(plain(dir, text)))),
        children: Vec::new(),
        stand: None,
    }
}

/// The props of an element nothing was said of yet.
#[track_caller]
#[inline]
fn plain(dir: Dir, text: Option<String>) -> Props {
    Props {
        site: Site::here(),
        text,
        key: None,
        role: None,
        label: None,
        icon: None,
        checked: None,
        dir,
        width: Len::Auto,
        height: Len::Auto,
        grow: 0.0,
        shrink: 1.0,
        gap: 0.0,
        line_gap: None,
        wrap: false,
        pad: Edges::all(0.0),
        margin: Edges::all(0.0),
        pad_start: None,
        pad_end: None,
        margin_start: None,
        margin_end: None,
        inset_start: None,
        inset_end: None,
        inset_start_frac: None,
        bidi: None,
        align: None,
        align_self: None,
        justify: None,
        absolute: false,
        left: None,
        top: None,
        right: None,
        bottom: None,
        min_w: None,
        max_w: None,
        min_h: None,
        max_h: None,
        aspect: None,
        fill: None,
        gradient: None,
        sheen: None,
        border: None,
        radii: [0.0; 4],
        shadows: Vec::new(),
        opacity: 1.0,
        blend: BlendMode::Normal,
        blur: 0.0,
        effect: None,
        backdrop_blur: 0.0,
        theme: None,
        material: None,
        titlebar: false,
        reveal: None,
        mirror: false,
        focus_scope: false,
        clip: false,
        path: None,
        clip_path: None,
        font_size: 14.0,
        weight: 400,
        color: None,
        on_press: None,
        on_hover: None,
        on_drag: None,
        drag_from_press: false,
        on_pointer_move: None,
        pointer_reads: 0,
        on_wheel: None,
        wheel_claim: None,
        on_key: None,
        shortcuts: None,
        on_context_menu: None,
        hover_fill: None,
        pressed_fill: None,
        hover_border: None,
        pressed_scale: None,
        hover_group: false,
        yield_fill: None,
        cursor: None,
        focusable: false,
        press_to_field: false,
        disabled: false,
        ignore_pointer: false,
        focus_ring: None,
        translate: Point::ZERO,
        round: None,
        toward: None,
        scale: Point::new(1.0, 1.0),
        rotate: 0.0,
        rotate_x: 0.0,
        rotate_y: 0.0,
        perspective: 0.0,
        transform_origin: Point::new(0.5, 0.5),
        z_index: 0,
        animate: None,
        shared: None,
        ease_height: None,
        ease_width: None,
        shake: 0,
        enter: None,
        exit: None,
        grid: None,
        para: Para::default(),
        link: None,
        on_link: None,
        trailing: false,
        trailing_close: false,
        on_link_hover: None,
        scroll: ScrollProps::default(),
        on_scroll: None,
        list: None,
        field: None,
        part: Part::None,
        selectable: None,
        copy_after: None,
        copy_prefix: None,
        source: None,
        selection_action: None,
        a11y: Default::default(),
        overlay: None,
        nav: None,
        tooltip: None,
        tooltip_w: None,
        tooltip_cut: false,
        on_drop: None,
        drop_accepts: None,
        drag_out: None,
        on_gesture: None,
        zoom: None,
        on_double_click: None,
        draggable: None,
        on_item_drop: None,
        sticky: false,
        sticky_rows: 0,
        image: None,
        video: None,
        drawn: None,
        interval: None,
        phased: None,
        on_focus: None,
        on_adjust: None,
        on_text_paste: None,
        on_expand: None,
        on_custom: Vec::new(),
    }
}

#[track_caller]
fn make<S>(dir: Dir, text: Option<String>) -> El<S> {
    El::from_raw(make_raw(dir, text))
}

/// A box whose children stack top to bottom.
#[track_caller]
pub fn el<S>() -> El<S> {
    make(Dir::Col, None)
}

/// A box whose children sit left to right.
#[track_caller]
pub fn row<S>() -> El<S> {
    make(Dir::Row, None)
}

/// A box whose children sit left to right and flow on to the next line when they do not fit:
/// buttons in a card, tags under a title. Each child keeps its own width (a child that is
/// wider than the row is shrunk to it, on a line of its own), and the lines are as tall as
/// their tallest child. `gap` is the space between children and between lines (`line_gap`
/// sets the space between lines alone), `justify` and `align` place the children in a line
/// and in the line's height. Without a width of its own the row is as wide as the box it is
/// in leaves it, and as tall as its lines.
#[track_caller]
pub fn wrap_row<S>() -> El<S> {
    let mut e = make(Dir::Row, None);
    e.raw.props.wrap = true;
    e
}

/// A box whose children stack top to bottom.
#[track_caller]
pub fn col<S>() -> El<S> {
    make(Dir::Col, None)
}

/// A run of text that wraps to the width it is given. Children of a text
/// element are ignored.
#[track_caller]
pub fn text<S>(s: impl Into<String>) -> El<S> {
    let mut e = make(Dir::Row, Some(s.into()));
    e.raw.props.role = Some(Role::Text);
    e
}

/// A keyed subtree that is built only when `version` differs from the one the kept tree
/// holds for the key: when it is the same, `build` does not run and the old elements, their
/// layout, shaped text and state stay as they were. Bump the version whenever what `build`
/// would make is not the same as last time.
///
/// `build` has no borrow of the state (the view's `&S` is gone when it runs), so it owns what
/// it needs: copies, or `Rc` and `Arc` of shared data. The element it returns takes the
/// place of this one, and takes `key`. Nothing else can be chained onto the return value of
/// `memo`: it would be dropped, so every builder but `key` panics when it is called on it
/// (with the line that did); put the styling and the children inside `build`.
#[track_caller]
pub fn memo<S: 'static>(
    key: impl Into<Key>,
    version: u64,
    build: impl FnOnce() -> El<S> + 'static,
) -> El<S> {
    let of = Stand::Memo {
        version: crate::hot::version(version),
        build: Box::new(move || build().into_raw()),
    };
    El::from_raw(RawEl::standing(of, key.into()))
}

impl<S> El<S> {
    /// The props to change. An element made by `memo` has none of its own: the one its
    /// `build` returns takes its place, so anything set on it would be lost.
    #[track_caller]
    pub(crate) fn p(&mut self) -> &mut Props {
        self.guard();
        &mut self.raw.props
    }

    #[track_caller]
    fn guard(&self) {
        assert!(
            self.raw.stand.is_none(),
            "styling or children chained after `memo(..)` would be dropped: the element `build` \
             returns takes the memo's place, so put them inside `build` (only `key` may follow)"
        );
    }

    /// The element is a part with a theme of its own. A part that `memo` makes takes it too.
    pub(crate) fn with_theme_of(mut self, theme: &Rc<Theme>) -> Self {
        // A part right in a part keeps the theme of the inner one: all of it is of that.
        let own = match &mut self.raw.stand {
            Some(s) => &mut s.theme,
            None => &mut self.raw.props.theme,
        };
        own.get_or_insert_with(|| Rc::clone(theme));
        self
    }

    /// Assigns a stable key to this element across frames.
    #[track_caller]
    pub fn key(mut self, key: impl Into<Key>) -> Self {
        self.raw.set_key(key.into());
        self
    }

    /// Sets an explicit width in logical px.
    #[track_caller]
    pub fn w(mut self, w: f32) -> Self {
        self.p().width = Len::Px(w);
        self
    }

    /// Sets an explicit height in logical px.
    #[track_caller]
    pub fn h(mut self, h: f32) -> Self {
        self.p().height = Len::Px(h);
        self
    }

    /// Sets explicit width and height in logical px.
    #[track_caller]
    pub fn size(self, w: f32, h: f32) -> Self {
        self.w(w).h(h)
    }

    /// Sets width to fill the parent's content box.
    #[track_caller]
    pub fn w_full(mut self) -> Self {
        self.p().width = Len::Full;
        self
    }

    /// Sets the width to a share `f` (0 to 1) of the parent's content box, whatever that turns out
    /// to be: a bar of a chart, a part of a meter.
    #[track_caller]
    pub fn w_frac(mut self, f: f32) -> Self {
        self.p().width = Len::Frac(if f.is_finite() { f.max(0.0) } else { 0.0 });
        self
    }

    /// Sets height to fill the parent's content box.
    #[track_caller]
    pub fn h_full(mut self) -> Self {
        self.p().height = Len::Full;
        self
    }

    /// Share of the free space on the main axis this element takes, relative to its siblings.
    #[track_caller]
    pub fn grow(mut self, factor: f32) -> Self {
        self.p().grow = factor;
        self
    }

    /// Share of the overflow on the main axis this element gives up (1 by default).
    #[track_caller]
    pub fn shrink(mut self, factor: f32) -> Self {
        self.p().shrink = factor;
        self
    }

    /// Space between children. In a row that wraps (`wrap_row`) it is the space between lines
    /// as well, unless `line_gap` says another.
    #[track_caller]
    pub fn gap(mut self, gap: f32) -> Self {
        self.p().gap = gap;
        self
    }

    /// For a row that wraps (`wrap_row`): the space between its lines, when it is not the
    /// `gap` between the children of a line.
    #[track_caller]
    pub fn line_gap(mut self, gap: f32) -> Self {
        self.p().line_gap = Some(gap);
        self
    }

    /// Sets uniform padding on all four sides, in logical px.
    #[track_caller]
    pub fn pad(self, pad: f32) -> Self {
        self.pad_xy(pad, pad)
    }

    /// Sets horizontal (`x`) and vertical (`y`) padding, in logical px.
    #[track_caller]
    pub fn pad_xy(self, x: f32, y: f32) -> Self {
        self.pad_edges(Edges::xy(x, y))
    }

    /// Room inside the box, a different amount on each side.
    #[track_caller]
    pub fn pad_edges(mut self, pad: Edges) -> Self {
        self.p().pad = pad;
        self
    }

    /// Room outside the box, the same on all four sides. The layout leaves it between the
    /// element and its neighbours and the edges of its parent's content box; margins do not
    /// collapse. It is part of what a scroll view's content is.
    #[track_caller]
    pub fn margin(self, margin: f32) -> Self {
        self.margin_edges(Edges::all(margin))
    }

    /// `x` of room at the left and right and `y` at the top and bottom, outside the box.
    #[track_caller]
    pub fn margin_xy(self, x: f32, y: f32) -> Self {
        self.margin_edges(Edges::xy(x, y))
    }

    /// Room outside the box, a different amount on each side.
    #[track_caller]
    pub fn margin_edges(mut self, margin: Edges) -> Self {
        self.p().margin = margin;
        self
    }

    /// Room inside the box at its start: the left, or the right when the box is laid out right
    /// to left (see `dir`). It takes the place of the left (right) of `pad`.
    #[track_caller]
    pub fn pad_start(mut self, pad: f32) -> Self {
        self.p().pad_start = Some(pad);
        self
    }

    /// Room inside the box at its end: the right, or the left when it is laid out right to left.
    #[track_caller]
    pub fn pad_end(mut self, pad: f32) -> Self {
        self.p().pad_end = Some(pad);
        self
    }

    /// Room outside the box at its start (see `pad_start`).
    #[track_caller]
    pub fn margin_start(mut self, margin: f32) -> Self {
        self.p().margin_start = Some(margin);
        self
    }

    /// Room outside the box at its end (see `pad_end`).
    #[track_caller]
    pub fn margin_end(mut self, margin: f32) -> Self {
        self.p().margin_end = Some(margin);
        self
    }

    /// Where an absolute element is from the start edge of its parent: `left` in a box laid
    /// out left to right, `right` in one laid out right to left.
    #[track_caller]
    pub fn start(mut self, v: f32) -> Self {
        self.p().inset_start = Some(v);
        self
    }

    /// Where an absolute element is from the end edge of its parent.
    #[track_caller]
    pub fn end(mut self, v: f32) -> Self {
        self.p().inset_end = Some(v);
        self
    }

    /// Where an absolute element's start edge is, as a share `f` (0 to 1) of its parent's width
    /// from the parent's start edge, whatever that width turns out to be: a mark at a place on a
    /// plot. `margin_start` moves it from there in px (a dot centred on the place). It takes the
    /// place of `start`.
    #[track_caller]
    pub fn start_frac(mut self, f: f32) -> Self {
        self.p().inset_start_frac = Some(f);
        self
    }

    /// The direction this element and everything in it is laid out and set in, until an element
    /// inside says another. `Ltr` and `Rtl` mirror what is in the box: a row runs from its
    /// right, `Align::Start` and `Justify::Start` mean the right, the padding, margin and inset
    /// of the start and the end (`pad_start`, `margin_end`, `start`) swap sides, a scroll bar goes
    /// to the left, an overlay lines up by its anchor's right edge, and the paragraphs of text in
    /// it start on the right. `Auto` takes the direction from the first strong letter of the
    /// text in the box (not counting the text of fields, which is the person's). What the
    /// window has not been told (`Runtime::set_direction`) is `Ltr` for layout, and each
    /// paragraph of text follows its own letters.
    #[track_caller]
    pub fn dir(mut self, direction: Direction) -> Self {
        self.p().bidi = Some(direction);
        self
    }

    /// Sets how children are aligned along the cross axis.
    #[track_caller]
    pub fn align(mut self, align: Align) -> Self {
        self.p().align = Some(align);
        self
    }

    /// Where this element sits on the cross axis of the box it is in, whatever that box says
    /// children do (`align`): a button at the end of a row of centred ones.
    #[track_caller]
    pub fn align_self(mut self, align: Align) -> Self {
        self.p().align_self = Some(align);
        self
    }

    /// Sets how children are distributed along the main axis.
    #[track_caller]
    pub fn justify(mut self, justify: Justify) -> Self {
        self.p().justify = Some(justify);
        self
    }

    /// Children centred on both axes.
    #[track_caller]
    pub fn center(self) -> Self {
        self.align(Align::Center).justify(Justify::Center)
    }

    /// Takes the element out of the flow; place it with `left`, `top`, `right`, `bottom`
    /// from its parent's edges.
    #[track_caller]
    pub fn absolute(mut self) -> Self {
        self.p().absolute = true;
        self
    }

    /// Sets the left offset in logical px for an absolutely positioned element.
    #[track_caller]
    pub fn left(mut self, v: f32) -> Self {
        self.p().left = Some(v);
        self
    }

    /// Sets the top offset in logical px for an absolutely positioned element.
    #[track_caller]
    pub fn top(mut self, v: f32) -> Self {
        self.p().top = Some(v);
        self
    }

    /// Sets the right offset in logical px for an absolutely positioned element.
    #[track_caller]
    pub fn right(mut self, v: f32) -> Self {
        self.p().right = Some(v);
        self
    }

    /// Sets the bottom offset in logical px for an absolutely positioned element.
    #[track_caller]
    pub fn bottom(mut self, v: f32) -> Self {
        self.p().bottom = Some(v);
        self
    }

    /// Sets the background fill color of the element's box.
    #[track_caller]
    pub fn fill(mut self, color: Color) -> Self {
        self.p().fill = Some(color);
        self
    }

    /// A colour that goes from one to another along a line at `angle` degrees clockwise from up
    /// (0 to the top, 90 to the right, 180 to the bottom), with `(offset, colour)` stops from 0
    /// to 1. It is drawn over the `fill`, under the border, the text and what is in the box.
    #[track_caller]
    pub fn linear_gradient(
        mut self,
        angle: f32,
        stops: impl IntoIterator<Item = (f32, Color)>,
    ) -> Self {
        self.p().gradient = Some(Gradient::Linear {
            angle,
            stops: stops_of(stops),
        });
        self
    }

    /// A colour that goes from one to another outwards from the middle of the box, in an
    /// ellipse that reaches the corners.
    #[track_caller]
    pub fn radial_gradient(self, stops: impl IntoIterator<Item = (f32, Color)>) -> Self {
        self.radial_gradient_at(0.5, 0.5, stops)
    }

    /// `radial_gradient` around a point given as fractions of the box (0.0, 0.0 is its top left
    /// corner); the ellipse reaches the farthest corner.
    #[track_caller]
    pub fn radial_gradient_at(
        mut self,
        x: f32,
        y: f32,
        stops: impl IntoIterator<Item = (f32, Color)>,
    ) -> Self {
        self.p().gradient = Some(Gradient::Radial {
            center: Point::new(x, y),
            stops: stops_of(stops),
        });
        self
    }

    /// A circular radial gradient around the middle of the box that reaches its farthest corner
    /// (CSS `radial-gradient(circle, …)`).
    #[track_caller]
    pub fn radial_circle_gradient(self, stops: impl IntoIterator<Item = (f32, Color)>) -> Self {
        self.radial_circle_gradient_at(0.5, 0.5, stops)
    }

    /// A circular radial gradient around `(x, y)` (fractions of the box, 0.0..=1.0) reaching the
    /// farthest corner.
    #[track_caller]
    pub fn radial_circle_gradient_at(
        mut self,
        x: f32,
        y: f32,
        stops: impl IntoIterator<Item = (f32, Color)>,
    ) -> Self {
        self.p().gradient = Some(Gradient::RadialCircle {
            center: Point::new(x, y),
            radius: None,
            stops: stops_of(stops),
        });
        self
    }

    /// A circular radial gradient around `(x, y)` (fractions of the box) with an explicit `radius`
    /// in logical px.
    #[track_caller]
    pub fn radial_circle_gradient_radius(
        mut self,
        x: f32,
        y: f32,
        radius: f32,
        stops: impl IntoIterator<Item = (f32, Color)>,
    ) -> Self {
        self.p().gradient = Some(Gradient::RadialCircle {
            center: Point::new(x, y),
            radius: Some(radius),
            stops: stops_of(stops),
        });
        self
    }

    /// A colour that turns round the middle of the box, like the hand of a clock: the stops run
    /// once round clockwise, from the top.
    #[track_caller]
    pub fn conic_gradient(self, stops: impl IntoIterator<Item = (f32, Color)>) -> Self {
        self.conic_gradient_at(0.5, 0.5, 0.0, stops)
    }

    /// `conic_gradient` round a point given as fractions of the box, starting at `angle` degrees
    /// clockwise from up.
    #[track_caller]
    pub fn conic_gradient_at(
        mut self,
        x: f32,
        y: f32,
        angle: f32,
        stops: impl IntoIterator<Item = (f32, Color)>,
    ) -> Self {
        self.p().gradient = Some(Gradient::Conic {
            center: Point::new(x, y),
            angle,
            stops: stops_of(stops),
        });
        self
    }

    /// The words drawn once, at `rest` opacity (0 to 1), lit to full by a soft band `band` px
    /// wide that runs along them: a "working on it" sheen with no second copy of the words. The
    /// band sits where the node's sweep puts it, 0 just before the first line's start and 1
    /// just past the last line's end; over wrapped words it runs along each line in turn, in
    /// reading order, and each line's start is on its right when it is laid out right to left.
    /// An `enter` of `Transition::sweep` on a motion that repeats for ever moves it on the
    /// renderer's clock. The band is measured on the laid-out lines, where they are drawn
    /// (aligned to the centre or the end too), so it crosses the words exactly. A node that
    /// does not move rests at 1, with the words at `rest`.
    #[track_caller]
    pub fn text_sheen(mut self, rest: f32, band: f32) -> Self {
        let rest = rest.clamp(0.0, 1.0);
        // A bell, sin² across the band: the light has no edge.
        let bell = [
            (0.0, 0.0),
            (0.2, 0.35),
            (0.35, 0.79),
            (0.5, 1.0),
            (0.65, 0.79),
            (0.8, 0.35),
            (1.0, 0.0),
        ];
        self.p().sheen = Some(Sheen {
            band: band.max(1.0),
            stops: stops_of(
                bell.map(|(at, lit)| (at, Color::WHITE.with_alpha(rest + (1.0 - rest) * lit))),
            ),
        });
        self
    }

    /// An outline that also takes `width` from the inside of the box.
    #[track_caller]
    pub fn border(mut self, width: f32, color: Color) -> Self {
        self.p().border = Some((width, color));
        self
    }

    /// The same radius at all four corners of the box, in px.
    #[track_caller]
    pub fn radius(mut self, radius: f32) -> Self {
        self.p().radii = [radius; 4];
        self
    }

    /// A radius for each corner, in px, as `[top left, top right, bottom right, bottom left]`:
    /// a tab with only its top corners round is `[8.0, 8.0, 0.0, 0.0]`. As the box is drawn,
    /// two radii along one side that add up to more than the side are scaled down together, so
    /// the corners never overlap. The fill, the border, the clip, the shadows and the focus
    /// ring follow it, and a change of it moves with `animate` like `radius` does.
    #[track_caller]
    pub fn radius_corners(mut self, radii: [f32; 4]) -> Self {
        self.p().radii = radii;
        self
    }

    /// One drop shadow under the box (replaces the ones it had).
    #[track_caller]
    pub fn shadow(mut self, shadow: Shadow) -> Self {
        self.p().shadows = vec![shadow];
        self
    }

    /// Several drop shadows under the box, the first on top: a tight one for the edge and a
    /// wide one for the lift, say. Replaces the ones it had.
    #[track_caller]
    pub fn shadows(mut self, shadows: impl IntoIterator<Item = Shadow>) -> Self {
        self.p().shadows = shadows.into_iter().collect();
        self
    }

    /// The element is at least this wide, in px, whatever its content or its parent says.
    #[track_caller]
    pub fn min_w(mut self, w: f32) -> Self {
        self.p().min_w = Some(w);
        self
    }

    /// The element is at most this wide, in px: a column that fills its room up to a limit.
    /// To have it in the middle of a wider room, the parent says `align(Align::Center)`.
    #[track_caller]
    pub fn max_w(mut self, w: f32) -> Self {
        self.p().max_w = Some(w);
        self
    }

    /// The element is at least this tall, in px.
    #[track_caller]
    pub fn min_h(mut self, h: f32) -> Self {
        self.p().min_h = Some(h);
        self
    }

    /// The element is at most this tall, in px.
    #[track_caller]
    pub fn max_h(mut self, h: f32) -> Self {
        self.p().max_h = Some(h);
        self
    }

    /// The box's width over its height: with one of them fixed, the other follows.
    #[track_caller]
    pub fn aspect(mut self, ratio: f32) -> Self {
        self.p().aspect = Some(ratio);
        self
    }

    /// The element, and what is in it, is drawn only while the element around it is reached:
    /// the pointer is over that element (its parent, or the nearest pressable element it is
    /// in) or the focus is in it or on that pressable element: a button that shows when its row
    /// is reached, the shaft of an arrow in a card. It keeps its place in the layout and can be
    /// found by the keyboard; with `animate` it fades.
    #[track_caller]
    pub fn show_on_hover(mut self) -> Self {
        let r = self.p().reveal.get_or_insert(crate::motion::Reveal {
            rest: Transition::new(Motion::ease(0.0)),
            held: None,
            motion: None,
        });
        r.rest = Transition::fade(Motion::ease(0.0));
        r.motion = None;
        self
    }

    /// Until the element around it is reached (as [`El::show_on_hover`] says), the element is
    /// drawn as `rest` names it away from the screen (moved by its offset, scaled, turned, its
    /// line drawn in part, faded), and it moves to its own look on `rest`'s motion when that
    /// element is reached, and back when it is left: the head of an arrow that steps forward
    /// while its card is hovered, a shaft that draws itself in. The renderer does it alone,
    /// with no view run. Under reduced motion only the fade is kept.
    #[track_caller]
    pub fn until_reached(mut self, rest: Transition) -> Self {
        let r = self.p().reveal.get_or_insert(crate::motion::Reveal {
            rest,
            held: None,
            motion: None,
        });
        r.rest = rest;
        r.motion = Some(rest.motion);
        self
    }

    /// While a press on the element around it (the nearest pressable element it is in) is held,
    /// the element is drawn as `pose` names it away from the screen, and it moves there on
    /// `pose`'s own motion (back on the motion of [`El::until_reached`], or its own when there
    /// is none): an arrow that steps further on while its card is held. It goes with
    /// [`El::until_reached`], whose look it takes the place of while the press is held. Under
    /// reduced motion only the fade is kept.
    #[track_caller]
    pub fn while_held(mut self, pose: Transition) -> Self {
        let r = self.p().reveal.get_or_insert(crate::motion::Reveal {
            rest: Transition::new(pose.motion),
            held: None,
            motion: Some(pose.motion),
        });
        r.held = Some(pose);
        self
    }

    /// Where the element is laid out right to left (its own `dir`, one around it, or the
    /// window's), it and everything in it are drawn turned about, left for right, about its
    /// middle, motion and all: a drawing that points a way, made once for left to right (an
    /// arrow of paths, as a mirrorable icon is). The element's own box stays, as it is turned
    /// about its own middle; what is in it is drawn, found by the pointer and told to tools
    /// where it is turned to. Not for words, whose letters it would turn about too.
    #[track_caller]
    pub fn mirror_rtl(mut self) -> Self {
        self.p().mirror = true;
        self
    }

    /// While the focus is in the element, Tab and Shift+Tab go round the focusable elements
    /// in it and do not leave it (`false` lets them out again). The focus is not moved in:
    /// focus the first element when the scope begins. The innermost scope holding the focus
    /// is the one that counts; an open overlay holds its focus without one.
    #[track_caller]
    pub fn focus_scope(mut self, on: bool) -> Self {
        self.p().focus_scope = on;
        self
    }

    /// 0 (gone) to 1 (as drawn); applies to the element and everything in it.
    #[track_caller]
    pub fn opacity(mut self, opacity: f32) -> Self {
        self.p().opacity = opacity;
        self
    }

    /// Blurs the element and what is in it by a standard deviation of `radius` px, 0 by
    /// default. With `animate` it moves to a new value.
    #[track_caller]
    pub fn blur(mut self, radius: f32) -> Self {
        self.p().blur = radius.max(0.0);
        self
    }

    /// How the element, and what is in it, mixes with what is drawn behind it.
    #[track_caller]
    pub fn blend(mut self, mode: BlendMode) -> Self {
        self.p().blend = mode;
        self
    }

    /// Makes the box a window of the system's translucent material (`Material::Sidebar`,
    /// `Content`, `Popover`): the window shows the system's material under it, which takes the
    /// wallpaper and the windows behind in, follows whether the window is the active one and gives
    /// way to a plain colour when the person asked for less transparency. The element is not
    /// given a fill of its own, nor is what it is in: they would cover it. Where the system has no
    /// material (and under a script) the box is a plain colour of the theme.
    #[track_caller]
    pub fn material(mut self, material: weft_platform::Material) -> Self {
        self.p().material = Some(material);
        self
    }

    /// Makes the element a title bar the app draws: a press on it where nothing inside takes the
    /// press moves the window, and a double click zooms it (or takes it back), as on the system's
    /// own title bar.
    #[track_caller]
    pub fn titlebar(mut self) -> Self {
        self.p().titlebar = true;
        self
    }

    /// Blurs what is behind the box, inside its rounded corners, by a standard deviation of
    /// `radius` px before the box is drawn: frosted glass, under a fill with some transparency.
    /// The blur takes in what is behind the box's bounds, so it is for boxes that are not
    /// turned (a turned box blurs the bounds of its turned shape).
    #[track_caller]
    pub fn backdrop_blur(mut self, radius: f32) -> Self {
        self.p().backdrop_blur = radius.max(0.0);
        self
    }

    /// Where the element is among its siblings, 0 by default: a higher one is drawn over a
    /// lower one and is found first by the pointer; with the same number, the one later in the
    /// tree is on top. It orders the children of one parent, and what is in an element stays
    /// with it (an element with a z-index is a stacking context of its own).
    #[track_caller]
    pub fn z_index(mut self, z: i32) -> Self {
        self.p().z_index = z;
        self
    }

    /// Cuts what is drawn inside this element to its rounded box.
    #[track_caller]
    pub fn clip(mut self) -> Self {
        self.p().clip = true;
        self
    }

    /// Sets the text font size in logical px.
    #[track_caller]
    pub fn font_size(mut self, size: f32) -> Self {
        self.p().font_size = size;
        self
    }

    /// 100 to 900.
    #[track_caller]
    pub fn weight(mut self, weight: u16) -> Self {
        self.p().weight = weight;
        self
    }

    /// The colour of the element's text.
    #[track_caller]
    pub fn color(mut self, color: Color) -> Self {
        self.p().color = Some(color);
        self
    }

    /// Sets the semantic accessibility role of this element.
    #[track_caller]
    pub fn role(mut self, role: Role) -> Self {
        self.p().role = Some(role);
        self
    }

    /// The name assistive tools and scripts know the element by.
    #[track_caller]
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.p().label = Some(label.into());
        self
    }

    /// The on/off state of a switch or checkbox, as the tree reports it.
    #[track_caller]
    pub fn checked(mut self, on: bool) -> Self {
        self.p().checked = Some(on);
        self
    }

    /// Appends a single child element.
    #[track_caller]
    pub fn child(mut self, child: El<S>) -> Self {
        self.guard();
        let mut child = child.into_raw();
        child.props.site.put();
        self.raw.children.push(child);
        self
    }

    /// Appends multiple child elements from an iterator.
    #[track_caller]
    pub fn children(mut self, children: impl IntoIterator<Item = El<S>>) -> Self {
        self.guard();
        self.raw
            .children
            .extend(children.into_iter().map(El::into_raw));
        self
    }

    /// The element's `on_wheel` gets the wheel from whatever is inside it (a scroll view, a list)
    /// when `when` is true of the modifier keys held, and only then: a zoom on Ctrl or Command
    /// over a list that scrolls on the wheel alone, for instance. Without a claim `on_wheel`
    /// takes every turn of the wheel that nothing deeper has a handler for.
    #[track_caller]
    pub fn claims_wheel(mut self, when: impl Fn(Mods) -> bool + 'static) -> Self {
        self.p().wheel_claim = Some(Rc::new(when));
        self
    }

    /// The fill while the pointer is over the element (or something in it).
    #[track_caller]
    pub fn hover_fill(mut self, color: Color) -> Self {
        self.p().hover_fill = Some(color);
        self
    }

    /// The fill while a press that started on this element (it needs `on_press`) is held and
    /// the pointer is still over it.
    #[track_caller]
    pub fn pressed_fill(mut self, color: Color) -> Self {
        self.p().pressed_fill = Some(color);
        self
    }

    /// The border colour while the pointer is over the element (requires a non-zero `border`).
    #[track_caller]
    pub fn hover_border(mut self, color: Color) -> Self {
        self.p().hover_border = Some(color);
        self
    }

    /// One light among the items in the element (a menu, a list, a bar, a tree): of the items
    /// in it that light up under the pointer (`hover_fill`), only one shows a fill at a time.
    /// At rest that is the chosen item, the one with a `yield_fill`. While the pointer is over
    /// another item, or the focus from the keyboard is on one, that item shows its hover fill
    /// and the chosen one takes its `yield_fill` instead. Give the items `animate` and the light
    /// slides from the item it was on to the next, under the words of both, as the pointer or
    /// a key moves it; it fades in and out where it comes to the group and leaves it. Over a
    /// gap between items, the item the pointer left keeps the light until it is over another or
    /// leaves the element; then the light goes back to the chosen item. A group inside a group
    /// holds a light of its own. It costs no view run: the runtime moves the light as it moves
    /// the hover.
    ///
    /// Items that are alike and near (the rows of a list, the buttons of a bar) need no group for
    /// the light to slide between them: `animate` is enough. A group adds the rest: one light, a
    /// chosen item that gives its own up, the keyboard, and the gaps.
    #[track_caller]
    pub fn hover_group(mut self) -> Self {
        self.p().hover_group = true;
        self
    }

    /// The element is the chosen item of its [`hover_group`](El::hover_group): it has its own
    /// `fill` at rest, and `color` (clear for none) while another item of the group has the
    /// light. Outside a hover group it keeps its own fill.
    #[track_caller]
    pub fn yield_fill(mut self, color: Color) -> Self {
        self.p().yield_fill = Some(color);
        self
    }

    /// Uniform scale factor applied about the element's centre while a press is held over it
    /// (for example `0.98` for a tactile button press). Animated smoothly when `animate` is set.
    #[track_caller]
    pub fn pressed_scale(mut self, scale: f32) -> Self {
        self.p().pressed_scale = Some(scale);
        self
    }

    /// The pointer shape over the element, and over what is in it that names none.
    #[track_caller]
    pub fn cursor(mut self, cursor: Cursor) -> Self {
        self.p().cursor = Some(cursor);
        self
    }

    /// The element can take the focus: by Tab, and by a press on it.
    #[track_caller]
    pub fn focusable(mut self) -> Self {
        self.p().focusable = true;
        self
    }

    /// A press in the element gives the focus to the first text field in it, unless it lands on
    /// something that takes the focus itself. For a control drawn round a field: a press on its
    /// picture, its padding or a heading in it then does not stop the typing. The caret stays
    /// where it was.
    #[track_caller]
    pub fn press_to_field(mut self) -> Self {
        self.p().press_to_field = true;
        self
    }

    /// A disabled element, and everything in it, takes no focus, no press and no drag, and has
    /// no hover or pressed fill.
    #[track_caller]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.p().disabled = disabled;
        self
    }

    /// The colour of the 2 px ring drawn 2 px outside the element while it has the focus
    /// from the keyboard.
    #[track_caller]
    pub fn focus_ring(mut self, color: Color) -> Self {
        self.p().focus_ring = Some(color);
        self
    }

    /// Moves the element and what is in it by `(x, y)` px when it is drawn. Layout does not
    /// see it, and a press lands where the element is drawn.
    #[track_caller]
    pub fn translate(mut self, x: f32, y: f32) -> Self {
        self.p().translate = Point::new(x, y);
        self
    }

    /// Has `translate` go round upwards and downwards: `period` px on, the element looks as it
    /// does now, as the strip of a wheel does that ends in the figure it begins with. A new
    /// translate, from `-period` to 0, is eased to `way` round, past the end of the strip and on
    /// from its beginning, and never by more than one turn.
    #[track_caller]
    pub fn translate_round(mut self, period: f32, way: RoundWay) -> Self {
        self.p().round = (period.is_finite() && period > 0.0).then_some((period, way));
        self
    }

    /// Draws the element, and what is in it, up to `(x, y)` px towards the pointer from where it
    /// is, wherever in the window the pointer is: the eyes of a face that looks at it. The nearer
    /// the pointer, the less. It goes there on its `animate` (without one it stays where it is),
    /// and back once the pointer has left the window. The runtime does it alone, with no view run,
    /// and draws nothing while the pointer rests. Under reduced motion the element stays put.
    #[track_caller]
    pub fn toward_pointer(mut self, x: f32, y: f32) -> Self {
        self.p().toward = Some(Point::new(x, y));
        self
    }

    /// Scales the element and what is in it about its centre when it is drawn. Layout does
    /// not see it, and a press lands where the element is drawn.
    #[track_caller]
    pub fn scale(mut self, scale: f32) -> Self {
        self.p().scale = Point::new(scale, scale);
        self
    }

    /// `scale` by a different amount across and down.
    #[track_caller]
    pub fn scale_xy(mut self, x: f32, y: f32) -> Self {
        self.p().scale = Point::new(x, y);
        self
    }

    /// Turns the element and what is in it about its centre by `degrees` clockwise when it is
    /// drawn (after it is scaled). Layout does not see it, and a press lands where the element
    /// is drawn: the turned box is hit, not the box it was laid out as.
    #[track_caller]
    pub fn rotate(mut self, degrees: f32) -> Self {
        self.p().rotate = degrees.to_radians();
        self
    }

    /// Tilts the element and what is in it about its horizontal X axis by `degrees` (CSS
    /// `rotateX`: positive tilts the bottom toward the viewer). Combine with [`El::perspective`]
    /// for 3D foreshortening. Animated by [`El::animate`] and hit-tested where drawn.
    #[track_caller]
    pub fn rotate_x(mut self, degrees: f32) -> Self {
        self.p().rotate_x = degrees.to_radians();
        self
    }

    /// Tilts the element and what is in it about its vertical Y axis by `degrees` (CSS
    /// `rotateY`: positive tilts the right edge away from the viewer). Combine with
    /// [`El::perspective`] for 3D foreshortening. Animated by [`El::animate`] and hit-tested
    /// where drawn.
    #[track_caller]
    pub fn rotate_y(mut self, degrees: f32) -> Self {
        self.p().rotate_y = degrees.to_radians();
        self
    }

    /// Sets the perspective viewing distance in logical px for [`El::rotate_x`] and
    /// [`El::rotate_y`] (matching CSS `perspective(px)`, e.g. `1200.0`). Values `<= 0.0` or
    /// non-finite disable perspective foreshortening.
    #[track_caller]
    pub fn perspective(mut self, px: f32) -> Self {
        self.p().perspective = if px.is_finite() { px.max(0.0) } else { 0.0 };
        self
    }

    /// Sets the normalized pivot point `(x, y)` for scale and rotation transforms (matching CSS
    /// `transform-origin`, where `(0.0, 0.0)` is top-left, `(0.5, 0.5)` is center, and
    /// `(1.0, 1.0)` is bottom-right). Non-finite coordinates default to `0.5`.
    #[track_caller]
    pub fn transform_origin(mut self, x: f32, y: f32) -> Self {
        self.p().transform_origin = Point::new(
            if x.is_finite() { x } else { 0.5 },
            if y.is_finite() { y } else { 0.5 },
        );
        self
    }

    /// Makes this element and its subtree transparent to pointer hit-testing (CSS
    /// `pointer-events: none`), so clicks, hover, and pointer moves pass through to whatever lies
    /// behind it.
    #[track_caller]
    pub fn ignore_pointer(mut self) -> Self {
        self.p().ignore_pointer = true;
        self
    }

    /// When the fill, text or border colour, opacity, radius, translate, scale, size or place
    /// (from layout) of this kept element differs from the last frame's, it moves to the new
    /// value with `motion`, a spring from the theme's tokens or one of `Motion`'s, instead of
    /// jumping. A change while it is moving carries on from where it is and, for a spring,
    /// at the speed it has. Needs a `key`, or the same place in the tree, to be the same
    /// element from frame to frame. What is in the element moves with it; its size changes
    /// but what is in it is placed at once.
    #[track_caller]
    pub fn animate(mut self, motion: impl Into<Motion>) -> Self {
        self.p().animate = Some(motion.into());
        self
    }

    /// The element stands for the same thing as every element given this `key` here: when it
    /// is new to the view and one of them was drawn before the view was built (a selection mark
    /// that went from one tab to another), it starts where and as big as that one was drawn and
    /// moves to its own place and size with its `animate` motion, which it needs. That is how an
    /// indicator slides between items laid out apart. Reduced motion puts it in its place at
    /// once. The key names the thing, not an element: it can be the same in many places, but
    /// only one element should have it at a time.
    #[track_caller]
    pub fn shared(mut self, key: impl Into<Key>) -> Self {
        self.p().shared = Some(key.into());
        self
    }

    /// When the height this element's content asks for changes (a reply that streams in grows
    /// by a line), the element takes the new height over `motion` instead of at once, and what
    /// is below it in the layout moves with it: the content is shown as it is uncovered. A list
    /// that sticks to its end stays on it while this grows, and a view that was scrolled up is
    /// not moved. The width changing (a resize) is not eased: the height that follows is taken at
    /// once, and so is the first height the element has. The element must lay its children out
    /// from its top and give none of them the room that is left (`grow` along the height), for
    /// what they ask for to be known while the height is held back; they do not shrink. What is
    /// below the held height is clipped until it is uncovered. Reduced motion takes the new
    /// height at once. Needs a `key`, or the same place in the tree, to be the same element from
    /// frame to frame.
    #[track_caller]
    pub fn ease_height(mut self, motion: impl Into<Motion>) -> Self {
        self.p().ease_height = Some(motion.into());
        self
    }

    /// [`ease_height`](El::ease_height) along the width: when the width the element asks for
    /// changes (its own `w`, or, without one, what its content takes up from its start), it
    /// takes the new width over `motion` instead of at once, and what is after it in the
    /// layout moves with it. What is in it is laid out at the width it is held to; give what
    /// must not reflow a width of its own. What is past the held width is clipped until it is
    /// uncovered; the children do not shrink. A change of height is never eased by it, and
    /// the first width the element has is taken at once. Reduced motion takes the new width
    /// at once. Needs a `key`, or the same place in the tree.
    #[track_caller]
    pub fn ease_width(mut self, motion: impl Into<Motion>) -> Self {
        self.p().ease_width = Some(motion.into());
        self
    }

    /// Shakes the element from side to side, once, whenever `attempt` is another number than it
    /// was: count the times an answer was refused and give that. It swings a few px out and
    /// settles within half a second, and a new shake takes over one under way. The first number
    /// an element has shakes nothing, and nothing shakes under reduced motion, so say what is
    /// wrong in words too. Needs a `key`, or the same place in the tree.
    #[track_caller]
    pub fn shake(mut self, attempt: u64) -> Self {
        self.p().shake = attempt;
        self
    }

    /// How the element comes in when it is new to the view (not in the first frame): it
    /// moves from the look `transition` names to its own. A transition that repeats for ever
    /// (`Repeat::Forever`) is a loop, not an entrance, and plays from the first frame too.
    #[track_caller]
    pub fn enter(mut self, transition: Transition) -> Self {
        self.p().enter = Some(transition);
        self
    }

    /// How a keyed element goes when the view stops having it: it stays, drawn but out of
    /// reach of the pointer, focus and keys (the tree dump marks it `leaving`), while it moves
    /// to the look `transition` names, and is dropped then. It is out of the layout at once.
    /// If the view has it again meanwhile it comes back.
    #[track_caller]
    pub fn exit(mut self, transition: Transition) -> Self {
        self.p().exit = Some(transition);
        self
    }
}

impl<S: 'static> El<S> {
    /// Runs when a press lands on this element, or on something inside it that
    /// has no handler of its own.
    #[track_caller]
    pub fn on_press(self, handler: impl Fn(&mut S) + 'static) -> Self {
        self.on_press_with(move |s, _| handler(s))
    }

    /// `on_press`, with the window to act on as the second argument.
    #[track_caller]
    pub fn on_press_with(mut self, handler: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.p().on_press = Some(Rc::new(move |s, a| handler(downcast_mut::<S>(s), a)));
        self
    }

    /// Runs when the second press of a double click is let go on this element, or on something
    /// inside it that has no such handler (the system counts a press in a row at about the same
    /// place, within its double-click time, as the second). The first click of it ran
    /// `on_press` as any click does; `Act::clicks` tells a handler which click it was in.
    #[track_caller]
    pub fn on_double_click(self, handler: impl Fn(&mut S) + 'static) -> Self {
        self.on_double_click_with(move |s, _| handler(s))
    }

    /// `on_double_click`, with the window to act on as the second argument.
    #[track_caller]
    pub fn on_double_click_with(mut self, handler: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.p().on_double_click = Some(Rc::new(move |s, a| handler(downcast_mut::<S>(s), a)));
        self
    }

    /// Runs when the pointer enters (`true`) or leaves (`false`) the element or anything in it.
    #[track_caller]
    pub fn on_hover(self, handler: impl Fn(&mut S, bool) + 'static) -> Self {
        self.on_hover_with(move |s, _, on| handler(s, on))
    }

    /// `on_hover`, with the window to act on as the second argument.
    #[track_caller]
    pub fn on_hover_with(mut self, handler: impl Fn(&mut S, &mut Act, bool) + 'static) -> Self {
        self.p().on_hover = Some(Rc::new(move |s, a, on| {
            handler(downcast_mut::<S>(s), a, on)
        }));
        self
    }

    /// Takes hold of a drag that starts on this element (or on something inside it that
    /// has no drag handler) until the button goes up.
    #[track_caller]
    pub fn on_drag(self, handler: impl Fn(&mut S, DragEvent) + 'static) -> Self {
        self.on_drag_with(move |s, _, e| handler(s, e))
    }

    /// `on_drag`, with the window to act on as the second argument.
    #[track_caller]
    pub fn on_drag_with(mut self, handler: impl Fn(&mut S, &mut Act, DragEvent) + 'static) -> Self {
        let p = self.p();
        p.on_drag = Some(Rc::new(move |s, a, e| handler(downcast_mut::<S>(s), a, e)));
        p.drag_from_press = false;
        self
    }

    /// `on_drag_with`, where the handler there was when the button went down hears the whole drag,
    /// even when the view puts the element somewhere else meanwhile, or nowhere. What the handler captured is
    /// then from before the drag: add `DragEvent::dx` and `dy` to it, which here count what
    /// scrolled under the pointer as well. With `on_drag_with` the
    /// handler is a new one after every rebuild, and the same sum would count the way twice.
    #[track_caller]
    pub fn on_drag_from_press(
        mut self,
        handler: impl Fn(&mut S, &mut Act, DragEvent) + 'static,
    ) -> Self {
        self = self.on_drag_with(handler);
        self.p().drag_from_press = true;
        self
    }

    /// Runs each time the pointer moves while it is over the element or anything in it, with
    /// where the pointer is in the element's own box: logical px from the top left corner of
    /// the box as it is on the screen; `Act::pointer` has the window point. The pointer coming
    /// onto the element is a move too. For a card that follows the pointer, a tilt or a glow
    /// that tracks it. Only elements with this handler are told, so moves cost nothing when
    /// none has one.
    #[track_caller]
    pub fn on_pointer_move_with(
        mut self,
        handler: impl Fn(&mut S, &mut Act, Point) + 'static,
    ) -> Self {
        self.p().on_pointer_move = Some(Rc::new(move |s, a, at| {
            handler(downcast_mut::<S>(s), a, at)
        }));
        self
    }

    /// What the element's `on_pointer_move_with` reads at a point, as a version: when a view
    /// changes it while the pointer rests on the element (other data under it, another window
    /// of it), the handler is told the point again. A box that moves or changes size under a
    /// resting pointer is told again without it. Keys the element takes (`on_key`) win over a
    /// resting pointer: it is not told again until the pointer moves.
    #[track_caller]
    pub fn pointer_reads(mut self, version: u64) -> Self {
        self.p().pointer_reads = version;
        self
    }

    /// Runs for the wheel over this element, or over something inside it that has no handler.
    #[track_caller]
    pub fn on_wheel(self, handler: impl Fn(&mut S, WheelEvent) + 'static) -> Self {
        self.on_wheel_with(move |s, _, e| handler(s, e))
    }

    /// `on_wheel`, with the window to act on as the second argument.
    #[track_caller]
    pub fn on_wheel_with(
        mut self,
        handler: impl Fn(&mut S, &mut Act, WheelEvent) + 'static,
    ) -> Self {
        self.p().on_wheel = Some(Rc::new(move |s, a, e| handler(downcast_mut::<S>(s), a, e)));
        self
    }

    /// Runs for a key pressed while this element or something inside it has the focus, after
    /// the handlers deeper in the tree. Return true when the key is dealt with; it then goes
    /// no further out.
    #[track_caller]
    pub fn on_key(self, handler: impl Fn(&mut S, &KeyEvent) -> bool + 'static) -> Self {
        self.on_key_with(move |s, _, ev| handler(s, ev))
    }

    /// `on_key`, with the window to act on as the second argument.
    #[track_caller]
    pub fn on_key_with(
        mut self,
        handler: impl Fn(&mut S, &mut Act, &KeyEvent) -> bool + 'static,
    ) -> Self {
        self.p().on_key = Some(Rc::new(move |s, a, ev| {
            handler(downcast_mut::<S>(s), a, ev)
        }));
        self
    }

    /// Runs with the text of a paste (Cmd+V, the Paste item of a menu) while this element or
    /// something inside it has the focus and no text field does: a control made of parts that
    /// are not fields (a date typed in segments) takes a whole value pasted at once. The
    /// nearest such element around the focus gets it.
    #[track_caller]
    pub fn on_text_paste(mut self, handler: impl Fn(&mut S, &mut Act, &str) + 'static) -> Self {
        self.p().on_text_paste = Some(Rc::new(move |s, a, text| {
            handler(downcast_mut::<S>(s), a, text)
        }));
        self
    }

    /// Runs for a secondary click on this element, or on something inside it that has no such
    /// handler (the right button, or Ctrl and the primary button on macOS), and for the Menu key
    /// and Shift+F10 while this element or something in it has the focus. `ContextEvent::at` is
    /// where a menu is to open (`context_menu` places one there): the point of the click, or the
    /// lower left corner of the element for the keyboard. A text field with no such handler
    /// shows a menu of Cut, Copy, Paste and Select All by itself.
    #[track_caller]
    pub fn on_context_menu(self, handler: impl Fn(&mut S, ContextEvent) + 'static) -> Self {
        self.on_context_menu_with(move |s, _, ev| handler(s, ev))
    }

    /// `on_context_menu`, with the window to act on as the second argument.
    #[track_caller]
    pub fn on_context_menu_with(
        mut self,
        handler: impl Fn(&mut S, &mut Act, ContextEvent) + 'static,
    ) -> Self {
        self.p().on_context_menu = Some(Rc::new(move |s, a, ev| {
            handler(downcast_mut::<S>(s), a, ev)
        }));
        self
    }

    /// Runs `handler` every `seconds` of the runtime's clock for as long as the element is in
    /// the view (the first time `seconds` after it came in), and wakes the window for it, so a
    /// window that is otherwise still draws a frame only when one is due. The clock is the one
    /// `Runtime::advance` moves, so a script's `tick` runs it. A timer that is to wait for a
    /// pointer or a state is an element that the view has only while it waits.
    /// `seconds` is held between a thousandth of a second and some thirty years; a time that is
    /// no number (NaN, infinite) sets no timer.
    #[track_caller]
    pub fn on_interval(self, seconds: f32, handler: impl Fn(&mut S) + 'static) -> Self {
        self.on_interval_with(seconds, move |s, _| handler(s))
    }

    /// `on_interval`, with the window to act on as the second argument.
    #[track_caller]
    pub fn on_interval_with(
        mut self,
        seconds: f32,
        handler: impl Fn(&mut S, &mut Act) + 'static,
    ) -> Self {
        self.p().interval = Interval::new(seconds, false, handler);
        self
    }

    /// `on_interval_with` for a timer that only moves what is drawn (the frames of an effect,
    /// a marquee): it neither runs nor wakes the window while the element is out of the window
    /// or cut off by what clips around it (a scroll view it is scrolled out of), and starts
    /// again, `seconds` after, when it can be seen. A timer that does work the person waits
    /// for (a toast that goes, a hold that confirms) is an `on_interval`, which runs wherever
    /// the element is.
    #[track_caller]
    pub fn on_visible_interval_with(
        mut self,
        seconds: f32,
        handler: impl Fn(&mut S, &mut Act) + 'static,
    ) -> Self {
        self.p().interval = Interval::new(seconds, true, handler);
        self
    }

    /// Runs when the focus comes into the element or something in it (`true`) and when it
    /// leaves (`false`); moving between two things inside it runs nothing. A field that commits
    /// what was typed when it is left, a list that closes when the focus goes elsewhere.
    #[track_caller]
    pub fn on_focus_change(self, handler: impl Fn(&mut S, bool) + 'static) -> Self {
        self.on_focus_change_with(move |s, _, within| handler(s, within))
    }

    /// `on_focus_change`, with the window to act on as the second argument.
    #[track_caller]
    pub fn on_focus_change_with(
        mut self,
        handler: impl Fn(&mut S, &mut Act, bool) + 'static,
    ) -> Self {
        self.p().on_focus = Some(Rc::new(move |s, a, within| {
            handler(downcast_mut::<S>(s), a, within)
        }));
        self
    }
}
