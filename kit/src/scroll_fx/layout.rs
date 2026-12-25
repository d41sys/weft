//! [`OverflowList`]: a row that folds what does not fit into a "+N" menu.

use weft::{Align, Cx, El, Key, Role, el, row, text};

use crate::context_menu::MenuOption;
use crate::dropdown::{Dropdown, DropdownModel};
use crate::look::{held_surface, hover_surface, more_words};
use crate::scroll_fx::{finite, length};

/// How many of the items as wide as `widths`, `gap` apart, a row of `room` px shows: all of
/// them when they fit, else as many from the start as leave room for the "+N" button `more`
/// px wide.
///
/// ```
/// use weft_kit::overflow_fit;
///
/// assert_eq!(overflow_fit(&[40.0, 40.0, 40.0], 30.0, 10.0, 140.0), 3);
/// assert_eq!(overflow_fit(&[40.0, 40.0, 40.0], 30.0, 10.0, 130.0), 2);
/// assert_eq!(overflow_fit(&[40.0, 40.0, 40.0], 30.0, 10.0, 20.0), 0);
/// ```
pub fn overflow_fit(widths: &[f32], more: f32, gap: f32, room: f32) -> usize {
    let (gap, room) = (length(gap), length(room));
    let n = widths.len();
    let all: f32 =
        widths.iter().map(|w| length(*w)).sum::<f32>() + gap * n.saturating_sub(1) as f32;
    if all <= room + 0.5 {
        return n;
    }
    let mut used = length(finite(more));
    let mut shown = 0;
    for w in widths {
        used += length(*w) + gap;
        if used > room + 0.5 {
            break;
        }
        shown += 1;
    }
    shown
}

/// Room kept round each item inside its measuring box, so that a focus ring is not cut.
const RING: f32 = 4.0;

type Item<S> = Box<dyn Fn(&Cx, usize) -> El<S>>;
type MenuItemOf<S> = Box<dyn Fn(usize) -> MenuOption<S>>;

/// A row of items (tags, buttons, chips) that never wraps and is never cut: what does not fit
/// is folded into a "+N" button at the end, which opens a menu of the folded ones.
///
/// Each item is built once, by `item`; `menu` says what a folded item is in the menu. The row
/// takes the width it is given and measures its items as they are laid out, so the first frame
/// of a new row may still be folding.
pub struct OverflowList<S> {
    key: Key,
    label: String,
    count: usize,
    item: Item<S>,
    menu: MenuItemOf<S>,
    more: Box<dyn Fn(usize) -> String>,
    gap: Option<f32>,
    model: DropdownModel,
    get: Option<fn(&mut S) -> &mut DropdownModel>,
}

impl<S: 'static> OverflowList<S> {
    /// A row named `label` of `count` items made by `item`. `more(n)` names the button that
    /// stands for `n` folded items ("3 more"); `menu(i)` is item `i` in its menu.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        count: usize,
        item: impl Fn(&Cx, usize) -> El<S> + 'static,
        menu: impl Fn(usize) -> MenuOption<S> + 'static,
        more: impl Fn(usize) -> String + 'static,
    ) -> Self {
        OverflowList {
            key: key.into(),
            label: label.into(),
            count,
            item: Box::new(item),
            menu: Box::new(menu),
            more: Box::new(more),
            gap: None,
            model: DropdownModel::default(),
            get: None,
        }
    }

    /// Where the menu's open state is kept. Unbound, the menu does not open.
    pub fn bind(mut self, model: &DropdownModel, get: fn(&mut S) -> &mut DropdownModel) -> Self {
        self.model = *model;
        self.get = Some(get);
        self
    }

    /// The room between items, px (the theme's `s2` by default).
    pub fn gap(mut self, px: f32) -> Self {
        self.gap = Some(length(px));
        self
    }

    /// Builds the row.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let key = self.key.as_str().to_owned();
        let gap = self.gap.unwrap_or(t.spacing.s2);
        let room_key = format!("{key}:room");
        let measured = |k: &str| {
            cx.horizontal_viewport(k)
                .map(|(_, w)| (w - 2.0 * RING).max(0.0))
        };
        let widths: Vec<Option<f32>> = (0..self.count)
            .map(|i| measured(&format!("{key}:m:{i}")))
            .collect();
        // Until every width and the row's own are known, all show (and are cut at the end).
        let shown = match (measured(&room_key), widths.iter().copied().collect()) {
            (Some(room), Some(widths)) => {
                let widths: Vec<f32> = widths;
                // The "+N" pill: its words and its padding.
                let more = measured(&format!("{key}:m:more")).unwrap_or(40.0);
                overflow_fit(&widths, more, gap, room)
            }
            _ => self.count,
        };
        let folded = self.count - shown;
        let boxed = |i: usize, child: El<S>| {
            row()
                .key(format!("{key}:m:{i}"))
                .scroll_x()
                .hide_bar_x()
                .shrink(0.0)
                .pad(RING)
                .margin(-RING)
                .child(child)
        };
        let pill = |words: String| {
            row()
                .h(crate::tag::TagSize::Small.height() * crate::look::text_scale(t))
                .pad_xy(t.spacing.s2, 0.0)
                .center()
                .radius(t.radii.pill)
                .fill(t.colors.sunken)
                .border(1.0, t.colors.line)
                .child(
                    text(words)
                        .font_size(t.text.xs.size)
                        .weight(t.text.weight.semibold)
                        .color(t.colors.text_body),
                )
        };

        let mut line = row().align(Align::Center).gap(gap);
        let mut hidden = row()
            .absolute()
            .left(0.0)
            .top(0.0)
            .gap(gap)
            .opacity(0.0)
            .ignore_pointer()
            .disabled(true)
            .a11y_hidden(true);
        for i in 0..self.count {
            let item = boxed(i, (self.item)(cx, i));
            if i < shown {
                line = line.child(item);
            } else {
                hidden = hidden.child(item);
            }
        }
        // The widest the pill can be, measured out of sight so that folding does not flicker.
        hidden = hidden.child(
            row()
                .key(format!("{key}:m:more"))
                .scroll_x()
                .hide_bar_x()
                .shrink(0.0)
                .pad(RING)
                .margin(-RING)
                .child(pill(more_words(cx, self.count))),
        );
        if folded > 0 {
            let items = (shown..self.count).map(|i| (self.menu)(i)).collect();
            let trigger = pill(more_words(cx, folded))
                .hover_fill(hover_surface(t, t.colors.sunken))
                .pressed_fill(held_surface(t, t.colors.sunken));
            let mut more = Dropdown::custom(format!("{key}:more"), (self.more)(folded), trigger)
                .items(items)
                .open(self.model.is_open());
            if let Some(get) = self.get {
                more = more.on_open(move |s, open| get(s).set_open(open));
            }
            line = line.child(more.build(cx));
        }
        el().key(self.key)
            .w_full()
            .clip()
            .pad(RING)
            .margin(-RING)
            .role(Role::Group)
            .label(self.label)
            .child(
                row()
                    .key(room_key)
                    .w_full()
                    .scroll_x()
                    .hide_bar_x()
                    .pad(RING)
                    .margin(-RING)
                    .child(line),
            )
            .child(hidden)
    }
}
