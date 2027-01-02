//! A menu and a select, made of [`overlay`](crate::overlay), `arrow_nav` and the theme. The
//! app keeps whether each is open in its state; the view says so with what it returns.
//!
//! What they do (keys, hover, submenus, closing, what tools hear) is written once, here. What
//! they look like is a [`PopupLook`]: [`menu`], [`context_menu`] and [`select`] draw with the
//! toolkit's own, and [`menu_with`] and [`select_with`] with another, such as the kit's.

use std::marker::PhantomData;
use std::rc::Rc;

use crate::a11y::Popup;
use crate::act::Act;
use crate::cx::Cx;
use crate::el::{Align, El, Handler, Key, KeyEvent, Role, col, downcast_mut, el, row, text};
use crate::icon::{Builtin, Icon, icon};
use crate::motion::Motion;
use crate::nav::Nav;
use crate::overlay::overlay;
use crate::place::{Cross, Placement, Side};
use crate::strings::key;
use crate::theme::ColorExt;
use weft_base::{Color, Point, Rect};

/// Type-erased menu item, for [`menu_el`].
pub(crate) struct RawMenuItem {
    label: String,
    shortcut: Option<String>,
    checked: Option<bool>,
    disabled: bool,
    separator: bool,
    heading: bool,
    icon: Option<Icon>,
    badge: Option<String>,
    danger: bool,
    submenu: Option<Vec<RawMenuItem>>,
    on_press: Option<Handler>,
}

impl RawMenuItem {
    pub(crate) fn new(label: impl Into<String>) -> RawMenuItem {
        RawMenuItem {
            label: label.into(),
            shortcut: None,
            checked: None,
            disabled: false,
            separator: false,
            heading: false,
            icon: None,
            badge: None,
            danger: false,
            submenu: None,
            on_press: None,
        }
    }

    pub(crate) fn separator() -> RawMenuItem {
        RawMenuItem {
            separator: true,
            ..RawMenuItem::new("")
        }
    }

    pub(crate) fn hint(mut self, text: impl Into<String>) -> RawMenuItem {
        self.shortcut = Some(text.into());
        self
    }

    pub(crate) fn disabled(mut self, disabled: bool) -> RawMenuItem {
        self.disabled = disabled;
        self
    }

    pub(crate) fn on_press_raw(mut self, handler: Handler) -> RawMenuItem {
        self.on_press = Some(handler);
        self
    }

    fn focusable(&self) -> bool {
        !self.separator && !self.heading && !self.disabled
    }
}

/// One line of a [`menu`]: a command, a choice that is on or off, a group's heading, a line
/// between groups, or the door of a submenu.
pub struct MenuItem<S> {
    raw: RawMenuItem,
    _state: PhantomData<fn(&mut S)>,
}

impl<S> MenuItem<S> {
    /// Creates a menu item with the given label.
    pub fn new(label: impl Into<String>) -> MenuItem<S> {
        MenuItem {
            raw: RawMenuItem::new(label),
            _state: PhantomData,
        }
    }

    /// A line between groups of items; it takes no focus.
    pub fn separator() -> MenuItem<S> {
        MenuItem {
            raw: RawMenuItem::separator(),
            _state: PhantomData,
        }
    }

    /// The name of the group of items that follows: quiet words that take no focus and do
    /// nothing.
    pub fn heading(label: impl Into<String>) -> MenuItem<S> {
        let mut raw = RawMenuItem::new(label);
        raw.heading = true;
        MenuItem {
            raw,
            _state: PhantomData,
        }
    }

    /// Shows the chord of the app's shortcut named `id` (`Runtime::set_shortcuts`) in the right
    /// column. Nothing is shown when the table has no such name.
    pub fn shortcut(mut self, cx: &Cx, id: &str) -> MenuItem<S> {
        self.raw.shortcut = cx.shortcut(id).map(str::to_string);
        self
    }

    /// Writes `text` in the right column, whatever it is.
    pub fn hint(mut self, text: impl Into<String>) -> MenuItem<S> {
        self.raw.shortcut = Some(text.into());
        self
    }

    /// The item is a choice that is on (`true`) or off (`false`): a check shows when it is on.
    /// Every item of the menu has the room for one when any is a choice.
    pub fn checked(mut self, on: bool) -> MenuItem<S> {
        self.raw.checked = Some(on);
        self
    }

    /// A picture before the words. Every item of the menu has the room for one when any has it,
    /// so the words line up.
    pub fn icon(mut self, glyph: impl Into<Icon>) -> MenuItem<S> {
        self.raw.icon = Some(glyph.into());
        self
    }

    /// A small count or tag after the words (`3`, `New`). Tools hear it after the label.
    pub fn badge(mut self, text: impl Into<String>) -> MenuItem<S> {
        self.raw.badge = Some(text.into());
        self
    }

    /// The item does something that cannot be taken back (delete, sign out): its words are in the
    /// danger colour, and it is lit in it when it has the focus.
    pub fn danger(mut self, danger: bool) -> MenuItem<S> {
        self.raw.danger = danger;
        self
    }

    /// The item opens a submenu of `items`, beside the menu: with the pointer after it has rested
    /// on the item for `Motion::submenu_delay`, and with Right (Left when laid out right to left),
    /// Enter or Space. In the submenu Left and Escape close it, and the arrow keys go through its
    /// items. A press on one of them closes the whole menu, as in the menu itself. The item's own
    /// `on_press` is not used.
    pub fn submenu(mut self, items: Vec<MenuItem<S>>) -> MenuItem<S> {
        self.raw.submenu = Some(items.into_iter().map(|i| i.raw).collect());
        self
    }

    /// A disabled item is shown dimmed, takes no focus and does nothing.
    pub fn disabled(mut self, disabled: bool) -> MenuItem<S> {
        self.raw.disabled = disabled;
        self
    }
}

impl<S: 'static> MenuItem<S> {
    /// Runs when the item is pressed, after the menu has been closed.
    pub fn on_press(self, handler: impl Fn(&mut S) + 'static) -> MenuItem<S> {
        self.on_press_with(move |s, _| handler(s))
    }

    /// Runs when the item is pressed, receiving both application state and [`Act`].
    pub fn on_press_with(mut self, handler: impl Fn(&mut S, &mut Act) + 'static) -> MenuItem<S> {
        self.raw.on_press = Some(Rc::new(move |s, a| handler(downcast_mut::<S>(s), a)));
        self
    }
}

/// Which list a [`PopupLook`] draws the surface of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PopupKind {
    /// A menu under the element it opens from.
    Menu,
    /// A menu with its corner at a point in the window.
    ContextMenu,
    /// A menu beside the item it opens from.
    Submenu,
    /// The options of a select, under its button.
    Select,
}

/// One row of a menu or of a select's list, as a [`PopupLook`] is given it to draw.
#[derive(Clone, Copy)]
#[non_exhaustive]
pub struct PopupRow<'a> {
    /// The row's key, for a look that asks whether it has the focus (`Cx::is_focused`).
    pub key: &'a str,
    /// Its words.
    pub label: &'a str,
    /// `Role::MenuItem`, or `Role::Option` in a select's list.
    pub role: Role,
    /// The picture before the words.
    pub icon: Option<&'a Icon>,
    /// The quiet words under the label.
    pub description: Option<&'a str>,
    /// The quiet words in the right column, such as a chord.
    pub hint: Option<&'a str>,
    /// The caps of a shortcut, for the right column.
    pub keys: &'a [String],
    /// The small count or tag after the words.
    pub badge: Option<&'a str>,
    /// Whether the choice is on; `None` for a row that is no choice.
    pub checked: Option<bool>,
    /// The row does something that cannot be taken back.
    pub danger: bool,
    /// The row takes no focus and does nothing.
    pub disabled: bool,
    /// The row opens a submenu.
    pub submenu: bool,
    /// The rows of this list keep a column for a check or a picture before their words.
    pub lead: bool,
    /// The list's light is on this row while no row has the pointer or the focus: its submenu
    /// holds the focus, or it is the chosen option.
    pub lit: bool,
}

/// How a menu and a select's list are drawn, for [`menu_with`] and [`select_with`]. A look only
/// draws: the keys, the focus, the handlers, the roles and what tools hear are put on what it
/// returns, over what it sets itself.
pub trait PopupLook<S> {
    /// The list: `overlay` is the popup itself and `rows` the column of what is in it. Returns
    /// `overlay` with `rows` in it, dressed.
    fn surface(&self, cx: &Cx, kind: PopupKind, overlay: El<S>, rows: El<S>) -> El<S>;

    /// The name of a group of rows. `lead` is as in [`PopupRow::lead`].
    fn heading(&self, cx: &Cx, label: &str, lead: bool) -> El<S>;

    /// A line between groups of rows.
    fn separator(&self, cx: &Cx) -> El<S>;

    /// A row.
    fn row(&self, cx: &Cx, row: PopupRow<'_>) -> El<S>;
}

/// The width of the column that holds a check or a picture, so the labels line up whether or
/// not every item has one.
const LEAD_SLOT: f32 = 16.0;

/// The toolkit's own look.
pub(crate) struct PlainLook;

impl<S: 'static> PopupLook<S> for PlainLook {
    fn surface(&self, cx: &Cx, _: PopupKind, overlay: El<S>, rows: El<S>) -> El<S> {
        let t = cx.theme();
        overlay.child(
            rows.pad(t.spacing.s1)
                .fill(t.colors.raised)
                .border(
                    1.0,
                    if t.scheme.is_dark() {
                        t.colors.line_strong
                    } else {
                        t.colors.line
                    },
                )
                .radius(t.radii.medium)
                .min_w(160.0),
        )
    }

    fn heading(&self, cx: &Cx, label: &str, _: bool) -> El<S> {
        let t = cx.theme();
        text(label)
            .role(Role::Heading)
            .pad_xy(t.spacing.s2 + 2.0, t.spacing.s1)
            .font_size(t.text.xs.size)
            .weight(t.text.weight.semibold)
            .color(t.colors.text_muted)
    }

    fn separator(&self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        col()
            .pad_xy(0.0, t.spacing.s1)
            .child(el().role(Role::Separator).h(1.0).fill(t.colors.line))
    }

    fn row(&self, cx: &Cx, r: PopupRow<'_>) -> El<S> {
        let t = cx.theme();
        let dark = t.scheme.is_dark();
        // The item under the pointer or the arrow keys has the focus; a chosen option at rest
        // has only its check.
        let on = cx.is_focused(r.key) || (r.submenu && r.lit);
        let ink = if r.disabled {
            t.colors.text_faint
        } else if r.danger {
            t.colors.danger
        } else {
            t.colors.text_strong
        };
        let quiet = |lit: Color| if on { lit } else { t.colors.text_muted };
        let mut row = row()
            .align(Align::Center)
            .gap(t.spacing.s2)
            .pad_xy(t.spacing.s2 + 2.0, t.spacing.s1 + 2.0)
            .radius(t.radii.small)
            .fill(if !on {
                Color::TRANSPARENT
            } else if r.danger {
                t.colors.danger.with_alpha(if dark { 0.16 } else { 0.10 })
            } else if dark {
                Color::WHITE.with_alpha(0.08)
            } else {
                Color::BLACK.with_alpha(0.06)
            })
            .pressed_scale(0.98)
            .animate(Motion::ease(t.motion.fast));
        if r.lead {
            let lead = if r.checked == Some(true) {
                icon(Builtin::Check).size(LEAD_SLOT - 2.0).color(ink).el()
            } else if let Some(g) = r.icon {
                icon(g.clone())
                    .size(LEAD_SLOT - 2.0)
                    .color(if r.danger {
                        ink
                    } else {
                        quiet(t.colors.text_strong)
                    })
                    .el()
            } else {
                el()
            };
            row = row.child(lead.w(LEAD_SLOT).h(LEAD_SLOT).center());
        }
        let words = text(r.label)
            .font_size(if r.role == Role::Option {
                t.text.select
            } else {
                t.text.menu
            })
            .color(ink);
        row = row.child(match r.description {
            Some(d) => col()
                .grow(1.0)
                .child(words)
                .child(text(d).font_size(t.text.xs.size).color(t.colors.text_muted)),
            None => words.grow(1.0),
        });
        if let Some(badge) = r.badge {
            row = row.child(
                text(badge)
                    .pad_xy(6.0, 2.0)
                    .radius(t.radii.pill)
                    .font_size(t.text.xs.size)
                    .weight(t.text.weight.medium)
                    .color(t.colors.text_muted)
                    .fill(if dark {
                        Color::WHITE.with_alpha(0.09)
                    } else {
                        Color::BLACK.with_alpha(0.06)
                    }),
            );
        }
        let caps = (!r.keys.is_empty()).then(|| r.keys.concat());
        for words in [r.hint, caps.as_deref()].into_iter().flatten() {
            row = row.child(
                text(words)
                    .font_size(t.text.xs.size)
                    .color(quiet(t.colors.text_body)),
            );
        }
        if r.submenu {
            row = row.child(
                icon(Builtin::ChevronRight)
                    .size(12.0)
                    .color(quiet(t.colors.text_strong))
                    .el(),
            );
        }
        row
    }
}

/// The row a look draws, made one the keys and tools can find.
fn drawn<S>(cx: &Cx, look: &dyn PopupLook<S>, r: PopupRow<'_>) -> El<S> {
    let row = look
        .row(cx, r)
        .key(r.key)
        .role(r.role)
        .focusable()
        .focus_ring(Color::TRANSPARENT)
        .disabled(r.disabled);
    match r.badge {
        Some(b) => row.label(cx.format(key::LABEL_STATUS, &[("label", &r.label), ("status", &b)])),
        None => row.label(r.label),
    }
}

/// A menu: a list of items that opens against the element keyed `anchor`. Return it where the
/// view has the menu open, in the element it opens from or beside it. It closes with `close`
/// (which changes the state the view reads) on Escape, on a press outside, and when an item is
/// pressed, before that item's handler runs. Arrow keys, Home, End and typing a letter move
/// through the items; Enter and Space press the one that has the focus.
pub fn menu<S: 'static>(
    cx: &Cx,
    key: impl Into<Key>,
    anchor: impl Into<Key>,
    items: Vec<MenuItem<S>>,
    close: impl Fn(&mut S) + 'static,
) -> El<S> {
    menu_with(
        cx,
        &PlainLook,
        key,
        MenuAt::Under(anchor.into()),
        items,
        move |s, _| close(s),
    )
}

/// A menu that opens at a point in the window, its top left corner there (it moves as far as it
/// takes to be inside the window, and goes above the point when there is no room under it): the
/// context menu of an element, at the `at` of its `ContextEvent`. It is the same as [`menu`] in
/// what it does with keys, presses, `close` and the focus.
pub fn context_menu<S: 'static>(
    cx: &Cx,
    key: impl Into<Key>,
    at: Point,
    items: Vec<MenuItem<S>>,
    close: impl Fn(&mut S) + 'static,
) -> El<S> {
    menu_with(
        cx,
        &PlainLook,
        key,
        MenuAt::Point(at),
        items,
        move |s, _| close(s),
    )
}

/// What a menu opens against.
#[derive(Clone, Debug, PartialEq)]
pub enum MenuAt {
    /// Under the element with this key.
    Under(Key),
    /// At a point in the window.
    Point(Point),
}

/// A [`menu`] or a [`context_menu`] drawn by `look`. It does what they do; `close` is given the
/// [`Act`] too. Its items are keyed `<key>:<n>`, and those of the submenu of an item
/// `<item>:sub:<n>`.
pub fn menu_with<S: 'static>(
    cx: &Cx,
    look: &dyn PopupLook<S>,
    key: impl Into<Key>,
    at: MenuAt,
    items: Vec<MenuItem<S>>,
    close: impl Fn(&mut S, &mut Act) + 'static,
) -> El<S> {
    menu_el(
        cx,
        look,
        key.into(),
        at,
        items.into_iter().map(|i| i.raw).collect(),
        Rc::new(move |s, a| close(downcast_mut::<S>(s), a)),
    )
}

/// The menu itself, shared by [`menu_with`] and the menus the runtime opens by itself.
pub(crate) fn menu_el<S: 'static>(
    cx: &Cx,
    look: &dyn PopupLook<S>,
    key: Key,
    at: MenuAt,
    items: Vec<RawMenuItem>,
    close: Handler,
) -> El<S> {
    let under = Placement::default().side(Side::Bottom).cross(Cross::Start);
    let list = overlay()
        .key(key.clone())
        .role(Role::Menu)
        .arrow_nav(Nav::Vertical)
        .press_through(true);
    let (kind, list) = match at {
        MenuAt::Under(anchor) => (
            PopupKind::Menu,
            list.anchor(anchor).placement(under.gap(4.0)),
        ),
        MenuAt::Point(at) => (
            PopupKind::ContextMenu,
            list.anchor_rect(Rect::new(at.x, at.y, 0.0, 0.0))
                .placement(under.gap(0.0)),
        ),
    };
    let rows = menu_rows(cx, look, key.as_str(), items, &close);
    let mut list = look.surface(cx, kind, list, rows);
    list.raw
        .props
        .overlay
        .as_deref_mut()
        .expect("a look returns the overlay it was given")
        .on_dismiss = Some(close);
    list
}

/// The column of one level of a menu: the items of `items`, keyed `<prefix>:<n>`, with the
/// submenus they open written inside them.
fn menu_rows<S: 'static>(
    cx: &Cx,
    look: &dyn PopupLook<S>,
    prefix: &str,
    items: Vec<RawMenuItem>,
    close: &Handler,
) -> El<S> {
    let lead = items
        .iter()
        .any(|i| i.checked.is_some() || i.icon.is_some());
    let mut shown = Vec::with_capacity(items.len());
    for (i, item) in items.into_iter().enumerate() {
        if item.separator {
            shown.push(look.separator(cx));
            continue;
        }
        if item.heading {
            shown.push(look.heading(cx, &item.label, lead));
            continue;
        }
        let ikey = Key::from(format!("{prefix}:{i}"));
        let sub_key = format!("{ikey}:sub");
        let has_sub = item.submenu.is_some();
        let mut row = drawn(
            cx,
            look,
            PopupRow {
                key: ikey.as_str(),
                label: &item.label,
                role: Role::MenuItem,
                icon: item.icon.as_ref(),
                description: None,
                hint: item.shortcut.as_deref(),
                keys: &[],
                badge: item.badge.as_deref(),
                checked: item.checked,
                danger: item.danger,
                disabled: item.disabled,
                submenu: has_sub,
                lead,
                lit: has_sub && cx.focus_within(&sub_key),
            },
        );
        if let Some(checked) = item.checked {
            row = row.checked(checked);
        }
        if !item.disabled {
            let hover_key = ikey.clone();
            // Not `on_hover_with`, which reads the state as an `S`: the menus the runtime opens
            // by itself are built with no app state to name.
            row.raw.props.on_hover = Some(Rc::new(move |_, a, over| {
                // The focus moves; a view that asks where it is runs again for that.
                a.view_unchanged();
                if over {
                    a.menu_hover(hover_key.clone(), has_sub);
                }
            }));
        }
        if let Some(subs) = item.submenu {
            let first = subs
                .iter()
                .position(RawMenuItem::focusable)
                .map(|j| Key::from(format!("{sub_key}:{j}")));
            let (open_key, go) = (ikey.clone(), first.clone());
            let press_key = ikey.clone();
            let back = ikey.clone();
            let sub = overlay()
                .key(sub_key.as_str())
                .role(Role::Menu)
                .label(item.label)
                .submenu_of(ikey.clone())
                .arrow_nav(Nav::Vertical)
                .anchor(ikey)
                .placement(
                    Placement::default()
                        .side(Side::End)
                        .cross(Cross::Start)
                        .gap(2.0)
                        .overlap(true),
                )
                .on_key_with(move |_, a, ev: &KeyEvent| {
                    let backward = if a.rtl() { "ArrowRight" } else { "ArrowLeft" };
                    if plain(ev) && (ev.key == backward || ev.key == "Escape") {
                        a.menu_close(back.clone(), true);
                        return true;
                    }
                    false
                });
            let rows = menu_rows(cx, look, &sub_key, subs, close);
            row = row
                .has_popup(Popup::Menu)
                .expanded(false)
                .on_key_with(move |_, a, ev: &KeyEvent| {
                    let forward = if a.rtl() { "ArrowLeft" } else { "ArrowRight" };
                    if ev.key != forward || !plain(ev) {
                        return false;
                    }
                    a.menu_open(open_key.clone(), go.clone());
                    true
                })
                .on_press_with(move |_, a| a.menu_open(press_key.clone(), first.clone()))
                .child(look.surface(cx, PopupKind::Submenu, sub, rows));
        } else {
            let shut = Rc::clone(close);
            let action = item.on_press;
            row.raw.props.on_press = Some(Rc::new(move |s, a| {
                shut(s, a);
                if let Some(h) = &action {
                    h(s, a);
                }
            }));
        }
        shown.push(row);
    }
    col().children(shown)
}

/// A key with no modifier held.
fn plain(ev: &KeyEvent) -> bool {
    let m = ev.mods;
    !(m.shift || m.ctrl || m.alt || m.cmd)
}

/// One line of a [`select`]: an option, with its text and whether it can be chosen (a `&str` or a
/// `String` stands for an option that can), or a group's heading or a separator, which are
/// shown between the options and cannot be chosen.
#[derive(Clone)]
pub struct SelectOption {
    label: String,
    disabled: bool,
    kind: SelectKind,
    id: Option<String>,
    icon: Option<Icon>,
    description: Option<String>,
    keys: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SelectKind {
    Option,
    Heading,
    Separator,
}

impl SelectOption {
    /// Creates a selectable option with the given label.
    pub fn new(label: impl Into<String>) -> SelectOption {
        SelectOption {
            label: label.into(),
            disabled: false,
            kind: SelectKind::Option,
            id: None,
            icon: None,
            description: None,
            keys: Vec::new(),
        }
    }

    /// The name of a group: a line of small words over the options that follow it. It takes no
    /// focus and cannot be chosen, but it still counts as a place in the list.
    pub fn heading(label: impl Into<String>) -> SelectOption {
        SelectOption {
            kind: SelectKind::Heading,
            ..SelectOption::new(label)
        }
    }

    /// A line between groups. Like a heading, it is a place in the list that cannot be chosen.
    pub fn separator() -> SelectOption {
        SelectOption {
            kind: SelectKind::Separator,
            ..SelectOption::new("")
        }
    }

    /// A disabled option is shown dimmed, takes no focus (the arrow keys, Home, End and typing a
    /// letter go past it), and does nothing when pressed.
    pub fn disabled(mut self, disabled: bool) -> SelectOption {
        self.disabled = disabled;
        self
    }

    /// The row is keyed `<list>:<id>` rather than by its place, so that it is the same row when
    /// the list round it changes.
    pub fn id(mut self, id: impl Into<String>) -> SelectOption {
        self.id = Some(id.into());
        self
    }

    /// A picture before the words. Every option has the room for one when any has it.
    pub fn icon(mut self, glyph: impl Into<Icon>) -> SelectOption {
        self.icon = Some(glyph.into());
        self
    }

    /// Quiet words under the label.
    pub fn description(mut self, words: impl Into<String>) -> SelectOption {
        self.description = Some(words.into());
        self
    }

    /// The caps of a shortcut, in the right column.
    pub fn keys(mut self, caps: impl IntoIterator<Item = impl Into<String>>) -> SelectOption {
        self.keys = caps.into_iter().map(Into::into).collect();
        self
    }

    /// The words of the option or of the heading; empty for a separator.
    pub fn label(&self) -> &str {
        &self.label
    }
}

impl From<&str> for SelectOption {
    fn from(label: &str) -> SelectOption {
        SelectOption::new(label)
    }
}

impl From<&&str> for SelectOption {
    fn from(label: &&str) -> SelectOption {
        SelectOption::new(*label)
    }
}

impl From<String> for SelectOption {
    fn from(label: String) -> SelectOption {
        SelectOption::new(label)
    }
}

impl From<&String> for SelectOption {
    fn from(label: &String) -> SelectOption {
        SelectOption::new(label.as_str())
    }
}

/// Current selection and open state passed to [`select`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SelectState {
    /// Index of the currently chosen option, if any.
    pub selected: Option<usize>,
    /// Whether the options list popup is currently open.
    pub open: bool,
}

impl SelectState {
    /// Creates a [`SelectState`] from the chosen option index and open flag.
    pub fn new(selected: Option<usize>, open: bool) -> Self {
        Self { selected, open }
    }
}

/// A select: a button that shows the chosen option and opens a list of the `options` against
/// itself. `state` carries whether the list is open and the position of the chosen option.
/// `on_open` is called with the state to go to: when the button is pressed, and when the list
/// closes by Escape or a press outside; `on_choose` with the position of the option pressed
/// (the list is closed too). Arrow keys on the button open it; in the list they move through
/// the options, and typing a letter finds one. An option can be given as text, or as a
/// [`SelectOption`] that is `disabled`. The text is `Type::select` px.
pub fn select<S: 'static, O: Into<SelectOption>>(
    cx: &Cx,
    key: impl Into<Key>,
    placeholder: &str,
    options: impl IntoIterator<Item = O>,
    state: SelectState,
    on_open: impl Fn(&mut S, bool) + 'static,
    on_choose: impl Fn(&mut S, usize) + 'static,
) -> El<S> {
    let t = cx.theme();
    let options: Vec<SelectOption> = options.into_iter().map(Into::into).collect();
    let shown = state
        .selected
        .and_then(|i| options.get(i))
        .map(|o| o.label.as_str());
    let hover_bg = if t.scheme.is_dark() {
        t.colors.raised.mix(Color::WHITE, 0.065)
    } else {
        t.colors.raised.mix(Color::BLACK, 0.055)
    };
    let pressed_bg = if t.scheme.is_dark() {
        t.colors.raised.mix(Color::WHITE, 0.12)
    } else {
        t.colors.raised.mix(Color::BLACK, 0.10)
    };
    let trigger = row()
        .key(key)
        .label(shown.unwrap_or(placeholder))
        .focusable()
        .focus_ring(t.colors.focus_ring)
        .cursor(weft_platform::Cursor::Pointer)
        .h(36.0)
        .align(Align::Center)
        .gap(t.spacing.s2)
        .pad_xy(t.spacing.s3, 0.0)
        .fill(t.colors.raised)
        .hover_fill(hover_bg)
        .hover_border(t.colors.line_strong)
        .pressed_fill(pressed_bg)
        .border(1.0, t.colors.line)
        .radius(t.radii.medium)
        .animate(crate::motion::Motion::ease(t.motion.fast))
        .child(
            text(shown.unwrap_or(placeholder))
                .font_size(t.text.select)
                .color(if shown.is_some() {
                    t.colors.text_strong
                } else {
                    t.colors.text_muted
                })
                .grow(1.0),
        )
        .child(
            icon(Builtin::ChevronDown)
                .size(14.0)
                .color(t.colors.text_muted)
                .el(),
        );
    select_with(cx, &PlainLook, trigger, options, state, on_open, on_choose)
}

/// The most height the options of an open [`select`] take, in px; more of them scroll.
pub const SELECT_MAX_H: f32 = 300.0;

/// A [`select`] whose button is the app's own and whose list is drawn by `look`. `trigger` is
/// any element with a key, a label that says what is chosen and the keyboard focus; it is made
/// the button of the list: it gets the role `Role::ComboBox`, the expanded state, and the press
/// and the arrow keys that open the list. The list is keyed `<key>:list` and its options, with
/// headings and separators counted, `<key>:list:<n>`. A list taller than [`SELECT_MAX_H`], or
/// than the room beside the button, scrolls, and opens with the chosen option in view.
///
/// Panics when `trigger` has no key.
#[track_caller]
pub fn select_with<S: 'static>(
    cx: &Cx,
    look: &dyn PopupLook<S>,
    trigger: El<S>,
    options: Vec<SelectOption>,
    state: SelectState,
    on_open: impl Fn(&mut S, bool) + 'static,
    on_choose: impl Fn(&mut S, usize) + 'static,
) -> El<S> {
    let SelectState { selected, open } = state;
    let key = trigger
        .raw
        .props
        .key
        .clone()
        .expect("the button of a select has a key");
    let on_open = Rc::new(on_open);
    let toggle = Rc::clone(&on_open);
    let arrows = Rc::clone(&on_open);
    let trigger = trigger
        .role(Role::ComboBox)
        .expanded(open)
        .has_popup(Popup::ListBox)
        .on_press(move |s| toggle(s, !open))
        .on_key(move |s, ev: &KeyEvent| {
            if !open && matches!(ev.key.as_str(), "ArrowDown" | "ArrowUp") {
                arrows(s, true);
                return true;
            }
            false
        });
    if !open {
        return trigger;
    }
    let list_key = format!("{key}:list");
    let dismiss = Rc::clone(&on_open);
    let mut list = overlay()
        .key(list_key.as_str())
        .role(Role::ListBox)
        .anchor(key)
        .placement(
            Placement::default()
                .side(Side::Bottom)
                .cross(Cross::Start)
                .gap(4.0),
        )
        .arrow_nav(Nav::Vertical)
        .match_anchor_width()
        .on_dismiss(move |s| dismiss(s, false));
    if let Some(i) = selected
        && let Some(option) = options.get(i)
    {
        list = list.initial_focus(option_key(&list_key, option, i));
    }
    let close = Rc::clone(&on_open);
    let rows = options_with(
        cx,
        look,
        &list_key,
        options,
        selected,
        true,
        move |s, _, i| {
            close(s, false);
            on_choose(s, i);
        },
    );
    let rows = col().max_h(SELECT_MAX_H).scroll_y().children(rows);
    let list = look.surface(cx, PopupKind::Select, list, rows);
    trigger.controls(list_key).child(list)
}

/// The key of the row of `option`, which is the `i`th of the list with the key `list`.
fn option_key(list: &str, option: &SelectOption, i: usize) -> Key {
    Key::from(match &option.id {
        Some(id) => format!("{list}:{id}"),
        None => format!("{list}:{i}"),
    })
}

/// The rows of a list of `options`, for a list box that the app puts round them (an [`overlay`]
/// or a column with [`Role::ListBox`] and `arrow_nav`): [`select_with`] makes its own of them.
/// Each has the role `Role::Option`, takes the focus from the pointer that comes over it, so the
/// arrow keys go on from there, and runs `on_choose` with its place in `options` when it is
/// pressed. The one at `selected` is told to be selected, with a check when `checks`. A row is
/// keyed `<key>:<n>`, or `<key>:<id>` when the option has an id.
pub fn options_with<S: 'static>(
    cx: &Cx,
    look: &dyn PopupLook<S>,
    key: &str,
    options: Vec<SelectOption>,
    selected: Option<usize>,
    checks: bool,
    on_choose: impl Fn(&mut S, &mut Act, usize) + 'static,
) -> Vec<El<S>> {
    let lead = checks || options.iter().any(|o| o.icon.is_some());
    let on_choose = Rc::new(on_choose);
    let mut rows = Vec::with_capacity(options.len());
    for (i, option) in options.into_iter().enumerate() {
        match option.kind {
            SelectKind::Separator => {
                rows.push(look.separator(cx));
                continue;
            }
            SelectKind::Heading => {
                rows.push(look.heading(cx, &option.label, lead));
                continue;
            }
            SelectKind::Option => {}
        }
        let okey = option_key(key, &option, i);
        let chosen = selected == Some(i);
        let mut row = drawn(
            cx,
            look,
            PopupRow {
                key: okey.as_str(),
                label: &option.label,
                role: Role::Option,
                icon: option.icon.as_ref(),
                description: option.description.as_deref(),
                hint: None,
                keys: &option.keys,
                badge: None,
                checked: checks.then_some(chosen),
                danger: false,
                disabled: option.disabled,
                submenu: false,
                lead,
                lit: chosen,
            },
        )
        .selected(chosen);
        if !option.disabled {
            let choose = Rc::clone(&on_choose);
            row = row
                .on_hover_with(move |_, a, over| {
                    // The arrow keys go on from the row the pointer is on; a view that asks
                    // where the focus is runs again for that.
                    a.view_unchanged();
                    if over {
                        a.focus(okey.clone());
                    }
                })
                .on_press_with(move |s, a| choose(s, a, i));
        }
        rows.push(row);
    }
    rows
}
