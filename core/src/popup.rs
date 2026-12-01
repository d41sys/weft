//! A menu and a select, made of [`overlay`](crate::overlay), `arrow_nav` and the theme. The
//! app keeps whether each is open in its state; the view says so with what it returns.

use std::rc::Rc;

use crate::act::Act;
use crate::cx::Cx;
use crate::el::{Align, El, Key, KeyEvent, Role, col, el, row, text};
use crate::icon::{Builtin, icon};
use crate::nav::Nav;
use crate::overlay::overlay;
use crate::place::{Cross, Placement, Side};
use weft_base::{Color, Point, Rect};

type Action<S> = Rc<dyn Fn(&mut S, &mut Act)>;

/// One line of a [`menu`].
pub struct MenuItem<S> {
    label: String,
    shortcut: Option<String>,
    checked: Option<bool>,
    disabled: bool,
    separator: bool,
    on_press: Option<Action<S>>,
}

impl<S> MenuItem<S> {
    pub fn new(label: impl Into<String>) -> MenuItem<S> {
        MenuItem {
            label: label.into(),
            shortcut: None,
            checked: None,
            disabled: false,
            separator: false,
            on_press: None,
        }
    }

    /// A line between groups of items; it takes no focus.
    pub fn separator() -> MenuItem<S> {
        MenuItem {
            separator: true,
            ..MenuItem::new("")
        }
    }

    /// Shows the chord of the app's shortcut named `id` (`Runtime::set_shortcuts`) in the right
    /// column. Nothing is shown when the table has no such name.
    pub fn shortcut(mut self, cx: &Cx, id: &str) -> MenuItem<S> {
        self.shortcut = cx.shortcut(id).map(str::to_string);
        self
    }

    /// Writes `text` in the right column, whatever it is.
    pub fn hint(mut self, text: impl Into<String>) -> MenuItem<S> {
        self.shortcut = Some(text.into());
        self
    }

    /// The item is a choice that is on (`true`) or off (`false`): a check shows when it is on.
    pub fn checked(mut self, on: bool) -> MenuItem<S> {
        self.checked = Some(on);
        self
    }

    /// A disabled item is shown dimmed, takes no focus and does nothing.
    pub fn disabled(mut self, disabled: bool) -> MenuItem<S> {
        self.disabled = disabled;
        self
    }

    /// Runs when the item is pressed, after the menu has been closed.
    pub fn on_press(self, handler: impl Fn(&mut S) + 'static) -> MenuItem<S> {
        self.on_press_with(move |s, _| handler(s))
    }

    pub fn on_press_with(mut self, handler: impl Fn(&mut S, &mut Act) + 'static) -> MenuItem<S> {
        self.on_press = Some(Rc::new(handler));
        self
    }
}

/// The width of the column that holds a check, so the labels line up whether or not any item
/// has one.
const CHECK_SLOT: f32 = 16.0;

fn panel<S>(cx: &Cx) -> El<S> {
    let t = cx.theme();
    col()
        .pad(t.spacing.s1)
        .fill(t.colors.overlay)
        .border(1.0, t.colors.line)
        .radius(t.radii.medium)
        .shadow(t.shadows.high)
        .min_w(160.0)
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
        .pad_xy(t.spacing.s3, t.spacing.s2)
        .radius(t.radii.small)
        .fill(if on {
            t.colors.accent
        } else {
            Color::TRANSPARENT
        })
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
    menu_at(
        cx,
        key.into(),
        Opens::Under(anchor.into()),
        items,
        Rc::new(move |s, _| close(s)),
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
    menu_at(
        cx,
        key.into(),
        Opens::At(at),
        items,
        Rc::new(move |s, _| close(s)),
    )
}

/// What a menu opens against.
pub(crate) enum Opens {
    /// Under the element with this key.
    Under(Key),
    /// At a point in the window.
    At(Point),
}

/// The menu both builders make; `close` also gets the window to act on.
pub(crate) fn menu_at<S: 'static>(
    cx: &Cx,
    key: Key,
    opens: Opens,
    items: Vec<MenuItem<S>>,
    close: Rc<dyn Fn(&mut S, &mut Act)>,
) -> El<S> {
    let t = cx.theme();
    let list = overlay()
        .key(key.clone())
        .role(Role::Menu)
        .arrow_nav(Nav::Vertical);
    let list = match opens {
        Opens::Under(anchor) => list
            .anchor(anchor)
            .placement(Placement::default().side(Side::Bottom).cross(Cross::Start)),
        Opens::At(at) => list.anchor_rect(Rect::new(at.x, at.y, 0.0, 0.0)).placement(
            Placement::default()
                .side(Side::Bottom)
                .cross(Cross::Start)
                .gap(0.0),
        ),
    };
    let shut = Rc::clone(&close);
    let list = list.on_dismiss_with(move |s, a| shut(s, a));
    let mut panel = panel::<S>(cx);
    let mut have_check = false;
    let mut shown = Vec::new();
    for item in &items {
        have_check |= item.checked == Some(true);
    }
    for (i, item) in items.into_iter().enumerate() {
        if item.separator {
            shown.push(
                col()
                    .pad_xy(0.0, t.spacing.s1)
                    .child(el().h(1.0).fill(t.colors.line)),
            );
            continue;
        }
        let ikey = format!("{}:{i}", key.as_str());
        let mut row = line::<S>(cx, &ikey, Role::MenuItem, &item.label).disabled(item.disabled);
        let on = cx.is_focused(&ikey);
        let ink = if on {
            t.colors.on_accent
        } else if item.disabled {
            t.colors.text_faint
        } else {
            t.colors.text_strong
        };
        if have_check {
            let mark = if item.checked == Some(true) {
                icon(Builtin::Check).size(CHECK_SLOT - 2.0).color(ink).el()
            } else {
                el()
            };
            row = row.child(mark.w(CHECK_SLOT).h(CHECK_SLOT));
        }
        row = row.child(
            text(item.label.clone())
                .font_size(t.text.menu)
                .color(ink)
                .grow(1.0),
        );
        if let Some(chord) = item.shortcut {
            row = row.child(text(chord).font_size(t.text.menu).color(if on {
                t.colors.on_accent
            } else {
                t.colors.text_muted
            }));
        }
        if let Some(checked) = item.checked {
            row = row.role(Role::MenuItem).checked(checked);
        }
        if !item.disabled {
            let hover_key = ikey.clone();
            row = row.on_hover_with(move |_, a, over| {
                if over {
                    a.focus(hover_key.as_str());
                }
            });
        }
        let shut = Rc::clone(&close);
        let action = item.on_press;
        row = row.on_press_with(move |s, a| {
            shut(s, a);
            if let Some(h) = &action {
                h(s, a);
            }
        });
        shown.push(row);
    }
    panel = panel.children(shown);
    list.child(panel)
}

/// One choice of a [`select`]: its text, and whether it can be chosen. A `&str` or a `String`
/// stands for an option that can.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SelectOption {
    label: String,
    disabled: bool,
}

impl SelectOption {
    pub fn new(label: impl Into<String>) -> SelectOption {
        SelectOption {
            label: label.into(),
            disabled: false,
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

/// A select: a button that shows the chosen option and opens a list of the `options` against
/// itself. `open` is whether the list is open, and `selected` the position of the chosen one.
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
    selected: Option<usize>,
    open: bool,
    on_open: impl Fn(&mut S, bool) + 'static,
    on_choose: impl Fn(&mut S, usize) + 'static,
) -> El<S> {
    let t = cx.theme();
    let key: Key = key.into();
    let options: Vec<SelectOption> = options.into_iter().map(Into::into).collect();
    let on_open: Rc<dyn Fn(&mut S, bool)> = Rc::new(on_open);
    let on_choose: Rc<dyn Fn(&mut S, usize)> = Rc::new(on_choose);
    let shown = selected
        .and_then(|i| options.get(i))
        .map(|o| o.label.as_str());
    let toggle = Rc::clone(&on_open);
    let arrows = Rc::clone(&on_open);
    let mut trigger = row()
        .key(key.clone())
        .role(Role::ComboBox)
        .label(shown.unwrap_or(placeholder))
        .expanded(open)
        .focusable()
        .align(Align::Center)
        .gap(t.spacing.s2)
        .pad_xy(t.spacing.s3, t.spacing.s2)
        .fill(t.colors.raised)
        .border(1.0, t.colors.line)
        .radius(t.radii.medium)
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
            .placement(Placement::default().side(Side::Bottom).cross(Cross::Start))
            .arrow_nav(Nav::Vertical)
            .match_anchor_width()
            .on_dismiss(move |s| dismiss(s, false));
        if let Some(i) = selected {
            list = list.initial_focus(format!("{list_key}:{i}"));
        }
        let mut rows = Vec::new();
        for (i, option) in options.iter().enumerate() {
            let okey = format!("{list_key}:{i}");
            let on = cx.is_focused(&okey);
            let ink = if on {
                t.colors.on_accent
            } else if option.disabled {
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
                .child(mark.w(CHECK_SLOT).h(CHECK_SLOT))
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
