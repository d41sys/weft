//! A menu and a select, made of [`overlay`](crate::overlay), `arrow_nav` and the theme. The
//! app keeps whether each is open in its state; the view says so with what it returns.

use std::marker::PhantomData;
use std::rc::Rc;

use crate::a11y::Popup;
use crate::act::Act;
use crate::cx::Cx;
use crate::el::{Align, El, Handler, Key, KeyEvent, RawEl, Role, col, downcast_mut, el, row, text};
use crate::icon::{Builtin, icon};
use crate::motion::{Motion, Transition};
use crate::nav::Nav;
use crate::overlay::overlay;
use crate::place::{Cross, Placement, Side};
use crate::strings::key;
use crate::theme::ColorExt;
use weft_base::{Color, Point, Rect};

fn popup_enter(t: &crate::Theme) -> Transition {
    Transition::fade(t.motion.spring_snappy)
        .scale(0.95)
        .offset(0.0, 4.0)
}

fn popup_exit(t: &crate::Theme) -> Transition {
    Transition::fade(Motion::ease(t.motion.fast)).scale(0.95)
}

/// Type-erased menu item consumed by [`menu_at_raw`].
pub(crate) struct RawMenuItem {
    label: String,
    shortcut: Option<String>,
    checked: Option<bool>,
    disabled: bool,
    separator: bool,
    heading: bool,
    icon: Option<Builtin>,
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
    pub fn checked(mut self, on: bool) -> MenuItem<S> {
        self.raw.checked = Some(on);
        self
    }

    /// A picture before the words. Every item of the menu has the room for one when any has it,
    /// so the words line up.
    pub fn icon(mut self, glyph: Builtin) -> MenuItem<S> {
        self.raw.icon = Some(glyph);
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

/// The width of the column that holds a check, so the labels line up whether or not any item
/// has one.
const CHECK_SLOT: f32 = 16.0;

fn panel<S>(cx: &Cx) -> El<S> {
    let t = cx.theme();
    let border = if t.scheme.is_dark() {
        t.colors.line_strong
    } else {
        t.colors.line
    };
    col()
        .pad(t.spacing.s1)
        .fill(t.colors.raised)
        .border(1.0, border)
        .radius(t.radii.medium)
        .min_w(160.0)
}

/// Translucent hover/focus veil for menu and select items (composites cleanly over any surface).
fn menu_focus_fill(t: &crate::Theme) -> Color {
    if t.scheme.is_dark() {
        Color::WHITE.with_alpha(0.08)
    } else {
        Color::BLACK.with_alpha(0.06)
    }
}

/// The look of a line that holds the focus: what a menu or a list shows as the item under the
/// pointer or the arrow keys.
fn line<S>(cx: &Cx, key: &str, role: Role, label: &str) -> El<S> {
    let t = cx.theme();
    let on = cx.is_focused(key);
    row()
        .key(key)
        .role(role)
        .label(label)
        .focusable()
        .focus_ring(Color::TRANSPARENT)
        .align(Align::Center)
        .gap(t.spacing.s2)
        .pad_xy(t.spacing.s2 + 2.0, t.spacing.s1 + 2.0)
        .radius(t.radii.small)
        .fill(if on {
            menu_focus_fill(t)
        } else {
            Color::TRANSPARENT
        })
        .pressed_scale(0.98)
        .animate(Motion::ease(t.motion.fast))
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
    El::from_raw(menu_at_raw(
        cx,
        key.into(),
        Opens::Under(anchor.into()),
        items.into_iter().map(|i| i.raw).collect(),
        Rc::new(move |s, _| close(downcast_mut::<S>(s))),
    ))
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
    El::from_raw(menu_at_raw(
        cx,
        key.into(),
        Opens::At(at),
        items.into_iter().map(|i| i.raw).collect(),
        Rc::new(move |s, _| close(downcast_mut::<S>(s))),
    ))
}

/// What a menu opens against.
pub(crate) enum Opens {
    /// Under the element with this key.
    Under(Key),
    /// At a point in the window.
    At(Point),
}

/// The non-generic menu builder shared by `menu`, `context_menu`, and runtime auto-menus.
pub(crate) fn menu_at_raw(
    cx: &Cx,
    key: Key,
    opens: Opens,
    items: Vec<RawMenuItem>,
    close: Handler,
) -> RawEl {
    let t = cx.theme();
    let list = overlay::<()>()
        .key(key.clone())
        .role(Role::Menu)
        .arrow_nav(Nav::Vertical)
        .press_through(true)
        .enter(popup_enter(t))
        .exit(popup_exit(t));
    let list = match opens {
        Opens::Under(anchor) => list.anchor(anchor).placement(
            Placement::default()
                .side(Side::Bottom)
                .cross(Cross::Start)
                .gap(4.0),
        ),
        Opens::At(at) => list.anchor_rect(Rect::new(at.x, at.y, 0.0, 0.0)).placement(
            Placement::default()
                .side(Side::Bottom)
                .cross(Cross::Start)
                .gap(0.0),
        ),
    };
    let mut raw = list
        .child(El::from_raw(menu_panel(cx, key.as_str(), items, &close)))
        .into_raw();
    raw.props
        .overlay
        .as_deref_mut()
        .expect("overlay")
        .on_dismiss = Some(close);
    raw
}

/// The room a menu item's picture has, so that the words line up whether or not any item has
/// one.
const ICON_SLOT: f32 = 16.0;

/// The panel of one level of a menu: the items of `items`, keyed `<prefix>:<n>`, with the
/// submenus they open written inside them.
fn menu_panel(cx: &Cx, prefix: &str, items: Vec<RawMenuItem>, close: &Handler) -> RawEl {
    let t = cx.theme();
    let have_lead = items
        .iter()
        .any(|i| i.checked == Some(true) || i.icon.is_some());
    let mut shown = Vec::new();
    for (i, item) in items.into_iter().enumerate() {
        if item.separator {
            shown.push(
                col::<()>()
                    .pad_xy(0.0, t.spacing.s1)
                    .child(el().h(1.0).fill(t.colors.line)),
            );
            continue;
        }
        if item.heading {
            shown.push(
                text(item.label)
                    .role(Role::Heading)
                    .pad_xy(t.spacing.s2 + 2.0, t.spacing.s1)
                    .font_size(t.text.xs.size)
                    .weight(t.text.weight.semibold)
                    .color(t.colors.text_muted),
            );
            continue;
        }
        let ikey = format!("{prefix}:{i}");
        let sub_key = format!("{ikey}:sub");
        let has_sub = item.submenu.is_some();
        let first = item.submenu.as_ref().and_then(|subs| {
            subs.iter()
                .position(RawMenuItem::focusable)
                .map(|j| Key::from(format!("{sub_key}:{j}")))
        });
        let on = cx.is_focused(&ikey) || (has_sub && cx.focus_within(&sub_key));
        let name = match &item.badge {
            Some(b) => cx.format(key::LABEL_STATUS, &[("label", &item.label), ("status", b)]),
            None => item.label.clone(),
        };
        let active_bg = if item.danger {
            t.colors
                .danger
                .with_alpha(if t.scheme.is_dark() { 0.16 } else { 0.10 })
        } else {
            menu_focus_fill(t)
        };
        let mut row = line::<()>(cx, &ikey, Role::MenuItem, &name)
            .disabled(item.disabled)
            .fill(if on { active_bg } else { Color::TRANSPARENT });
        let ink = if item.disabled {
            t.colors.text_faint
        } else if item.danger {
            t.colors.danger
        } else {
            t.colors.text_strong
        };
        if have_lead {
            let lead = if item.checked == Some(true) {
                icon(Builtin::Check).size(CHECK_SLOT - 2.0).color(ink).el()
            } else if let Some(g) = item.icon {
                icon(g)
                    .size(ICON_SLOT - 2.0)
                    .color(if item.danger {
                        ink
                    } else if on {
                        t.colors.text_strong
                    } else {
                        t.colors.text_muted
                    })
                    .el()
            } else {
                el()
            };
            row = row.child(lead.w(ICON_SLOT).h(ICON_SLOT).center());
        }
        row = row.child(
            text(item.label.clone())
                .font_size(t.text.menu)
                .color(ink)
                .grow(1.0),
        );
        if let Some(badge) = item.badge {
            row = row.child(
                text(badge)
                    .pad_xy(6.0, 2.0)
                    .radius(t.radii.pill)
                    .font_size(t.text.xs.size)
                    .weight(t.text.weight.medium)
                    .color(t.colors.text_muted)
                    .fill(if t.scheme.is_dark() {
                        Color::WHITE.with_alpha(0.09)
                    } else {
                        Color::BLACK.with_alpha(0.06)
                    }),
            );
        }
        if let Some(chord) = item.shortcut {
            row = row.child(text(chord).font_size(t.text.xs.size).color(if on {
                t.colors.text_body
            } else {
                t.colors.text_muted
            }));
        }
        if has_sub {
            row = row.child(
                icon(Builtin::ChevronRight)
                    .size(12.0)
                    .color(if on {
                        t.colors.text_strong
                    } else {
                        t.colors.text_muted
                    })
                    .el(),
            );
        }
        if let Some(checked) = item.checked {
            row = row.role(Role::MenuItem).checked(checked);
        }
        if !item.disabled {
            let hover_key = Key::from(ikey.clone());
            row.raw.props.on_hover = Some(Rc::new(move |_, a, over| {
                if over {
                    a.menu_hover(hover_key.clone(), has_sub);
                }
            }));
        }
        if let Some(subs) = item.submenu {
            let open_key = Key::from(ikey.clone());
            let back = Key::from(ikey.clone());
            let go = first.clone();
            row = row.has_popup(Popup::Menu).expanded(false);
            row.raw.props.on_key = Some(Rc::new(move |_, a, ev| {
                let m = ev.mods;
                let forward = if a.rtl() { "ArrowLeft" } else { "ArrowRight" };
                if ev.key != forward || m.shift || m.ctrl || m.alt || m.cmd {
                    return false;
                }
                a.menu_open(open_key.clone(), go.clone());
                true
            }));
            let go = first.clone();
            let open_key = Key::from(ikey.clone());
            row.raw.props.on_press = Some(Rc::new(move |_, a| {
                a.menu_open(open_key.clone(), go.clone())
            }));
            let panel = menu_panel(cx, &sub_key, subs, close);
            let mut sub = overlay::<()>()
                .key(sub_key.as_str())
                .role(Role::Menu)
                .label(item.label)
                .submenu_of(ikey.as_str())
                .arrow_nav(Nav::Vertical)
                .anchor(ikey.as_str())
                .placement(
                    Placement::default()
                        .side(Side::End)
                        .cross(Cross::Start)
                        .gap(2.0),
                )
                .child(El::from_raw(panel));
            sub.raw.props.on_key = Some(Rc::new(move |_, a, ev| {
                let m = ev.mods;
                let backward = if a.rtl() { "ArrowRight" } else { "ArrowLeft" };
                let plain = !(m.shift || m.ctrl || m.alt || m.cmd);
                if plain && (ev.key == backward || ev.key == "Escape") {
                    a.menu_close(back.clone(), true);
                    return true;
                }
                false
            }));
            row = row.child(sub);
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
    panel::<()>(cx).children(shown).into_raw()
}

/// One line of a [`select`]: an option, with its text and whether it can be chosen (a `&str` or a
/// `String` stands for an option that can), or a group's heading or a separator, which are
/// shown between the options and cannot be chosen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SelectOption {
    label: String,
    disabled: bool,
    kind: SelectKind,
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

type ToggleFn<S> = Rc<dyn Fn(&mut S, bool)>;
type ChooseFn<S> = Rc<dyn Fn(&mut S, usize)>;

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
    let SelectState { selected, open } = state;
    let t = cx.theme();
    let key: Key = key.into();
    let options: Vec<SelectOption> = options.into_iter().map(Into::into).collect();
    let on_open: ToggleFn<S> = Rc::new(on_open);
    let on_choose: ChooseFn<S> = Rc::new(on_choose);
    let shown = selected
        .and_then(|i| options.get(i))
        .map(|o| o.label.as_str());
    let toggle = Rc::clone(&on_open);
    let arrows = Rc::clone(&on_open);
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
    let mut trigger = row()
        .key(key.clone())
        .role(Role::ComboBox)
        .label(shown.unwrap_or(placeholder))
        .expanded(open)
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
        )
        .on_press(move |s| toggle(s, !open))
        .on_key(move |s, ev: &KeyEvent| {
            if !open && matches!(ev.key.as_str(), "ArrowDown" | "ArrowUp") {
                arrows(s, true);
                return true;
            }
            false
        });
    if open {
        let list_key = format!("{}:list", key.as_str());
        let dismiss = Rc::clone(&on_open);
        let mut list = overlay()
            .key(list_key.as_str())
            .role(Role::ListBox)
            .anchor(key.clone())
            .placement(
                Placement::default()
                    .side(Side::Bottom)
                    .cross(Cross::Start)
                    .gap(4.0),
            )
            .arrow_nav(Nav::Vertical)
            .match_anchor_width()
            .enter(popup_enter(t))
            .exit(popup_exit(t))
            .on_dismiss(move |s| dismiss(s, false));
        if let Some(i) = selected {
            list = list.initial_focus(format!("{list_key}:{i}"));
        }
        let mut rows = Vec::new();
        for (i, option) in options.iter().enumerate() {
            match option.kind {
                SelectKind::Separator => {
                    rows.push(
                        col()
                            .pad_xy(0.0, t.spacing.s1)
                            .child(el().role(Role::Separator).h(1.0).fill(t.colors.line)),
                    );
                    continue;
                }
                SelectKind::Heading => {
                    rows.push(
                        text(option.label.clone())
                            .role(Role::Heading)
                            .pad_xy(t.spacing.s3, t.spacing.s1)
                            .font_size(t.text.xs.size)
                            .weight(t.text.weight.semibold)
                            .color(t.colors.text_muted),
                    );
                    continue;
                }
                SelectKind::Option => {}
            }
            let okey = format!("{list_key}:{i}");
            let ink = if option.disabled {
                t.colors.text_faint
            } else {
                t.colors.text_strong
            };
            let mark = if selected == Some(i) {
                icon(Builtin::Check).size(CHECK_SLOT - 2.0).color(ink).el()
            } else {
                el()
            };
            let mut item = line::<S>(cx, &okey, Role::Option, &option.label)
                .selected(selected == Some(i))
                .disabled(option.disabled)
                .child(mark.w(CHECK_SLOT).h(CHECK_SLOT).center())
                .child(
                    text(option.label.clone())
                        .font_size(t.text.select)
                        .color(ink)
                        .grow(1.0),
                );
            if !option.disabled {
                let choose = Rc::clone(&on_choose);
                let close = Rc::clone(&on_open);
                let hover_key = okey.clone();
                item = item
                    .on_hover_with(move |_, a, over| {
                        if over {
                            a.focus(hover_key.as_str());
                        }
                    })
                    .on_press(move |s| {
                        close(s, false);
                        choose(s, i);
                    });
            }
            rows.push(item);
        }
        trigger = trigger.child(list.child(panel::<S>(cx).children(rows)));
    }
    trigger
}
