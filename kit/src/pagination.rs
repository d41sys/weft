//! Smart [`Pagination`] strip with Previous/Next
//! controls, ellipsis collapsing, and active outline page indicator.

use std::rc::Rc;

use weft::{Act, Align, Builtin, Cx, El, Key, Role, el, row, text};

use crate::breakpoint::is_narrow;
use crate::button::{Button, ButtonSize, ButtonVariant, IconButton};
use crate::look::{Handler, hover, selection_mark};

/// One slot produced by [`page_slots`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Slot {
    Page(usize),
    Ellipsis,
}

/// Computes compact 1-indexed pagination slots (e.g. `1 … 4 5 6 … 20`).
fn page_slots(current: usize, total: usize, siblings: usize) -> Vec<Slot> {
    if total == 0 {
        return Vec::new();
    }
    let current = current.clamp(1, total);
    let mut out = Vec::new();
    let left = current.saturating_sub(siblings).max(2);
    let right = (current + siblings).min(total.saturating_sub(1));

    out.push(Slot::Page(1));
    if left > 2 {
        out.push(Slot::Ellipsis);
    }
    for p in left..=right {
        out.push(Slot::Page(p));
    }
    if right + 1 < total {
        out.push(Slot::Ellipsis);
    }
    if total > 1 {
        out.push(Slot::Page(total));
    }
    out
}

/// Horizontal pagination bar with Previous, numbered page buttons, ellipsis, and Next.
pub struct Pagination<S> {
    key: Key,
    label: String,
    page: usize,
    total: usize,
    siblings: usize,
    prev_label: String,
    next_label: String,
    on_change: Option<Handler<S, usize>>,
}

impl<S: 'static> Pagination<S> {
    /// Creates a 1-indexed pagination bar showing `page` out of `total` pages.
    pub fn new(key: impl Into<Key>, page: usize, total: usize) -> Pagination<S> {
        let total = total.max(1);
        Pagination {
            key: key.into(),
            label: "Pagination".to_string(),
            page: page.clamp(1, total),
            total,
            siblings: 1,
            prev_label: "Previous".to_string(),
            next_label: "Next".to_string(),
            on_change: None,
        }
    }

    /// Sets how many sibling pages appear on each side of the current page (default `1`).
    pub fn siblings(mut self, count: usize) -> Self {
        self.siblings = count.min(3);
        self
    }

    /// Sets custom labels for the Previous and Next controls.
    pub fn labels(mut self, prev: impl Into<String>, next: impl Into<String>) -> Self {
        self.prev_label = prev.into();
        self.next_label = next.into();
        self
    }

    /// Called with the newly selected 1-indexed page number.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, usize) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Builds the pagination element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let current = self.page;
        let total = self.total;
        let narrow = is_narrow(cx);
        let mut slots = page_slots(current, total, self.siblings);
        if narrow {
            // As many pages round the current one as there is room for, in cells of 36 px with
            // their gap, two of them the arrows at the ends.
            let room = ((cx.size().0 - 96.0) / 36.0) as usize;
            let mut siblings = self.siblings;
            while siblings > 0 && slots.len() + 2 > room {
                siblings -= 1;
                slots = page_slots(current, total, siblings);
            }
        }

        let nav_btn = |suffix: &str,
                       label: String,
                       target: usize,
                       disabled: bool,
                       leading: Option<Builtin>,
                       trailing: Option<Builtin>|
         -> El<S> {
            // In a narrow window the arrow alone: its word is for tools.
            if narrow && let Some(glyph) = leading.or(trailing) {
                let mut b = IconButton::new(format!("{}:{suffix}", self.key), label, glyph)
                    .variant(ButtonVariant::Ghost)
                    .size(ButtonSize::Small)
                    .disabled(disabled);
                if let Some(cb) = &self.on_change {
                    let cb = Rc::clone(cb);
                    b = b.on_press(move |s, a| cb(s, a, target));
                }
                return b.build(cx);
            }
            let mut b = Button::new(format!("{}:{suffix}", self.key), label)
                .variant(ButtonVariant::Ghost)
                .size(ButtonSize::Small)
                .disabled(disabled);
            if let Some(g) = leading {
                b = b.icon(g);
            }
            if let Some(g) = trailing {
                b = b.trailing_icon(g);
            }
            if let Some(cb) = &self.on_change {
                let cb = Rc::clone(cb);
                b = b.on_press(move |s, a| cb(s, a, target));
            }
            b.build(cx)
        };

        let mut bar = row()
            .key(self.key.clone())
            .role(Role::Navigation)
            .label(self.label)
            .align(Align::Center)
            .gap(4.0)
            .shrink(0.0)
            .child(nav_btn(
                "prev",
                self.prev_label,
                current.saturating_sub(1).max(1),
                current <= 1,
                Some(Builtin::ChevronLeft),
                None,
            ));

        for slot in slots {
            match slot {
                Slot::Ellipsis => {
                    bar = bar.child(
                        row()
                            .size(32.0, 32.0)
                            .center()
                            .a11y_hidden(true)
                            .child(text("…").font_size(t.text.sm.size).color(c.text_muted)),
                    );
                }
                Slot::Page(n) => {
                    let active = n == current;
                    let mut p = Button::new(format!("{}:p{n}", self.key), n.to_string())
                        .variant(ButtonVariant::Ghost)
                        .size(ButtonSize::Small);
                    if active {
                        // One pill on the screen: it slides to the page that is chosen. Its
                        // fill is a wash, so the numbers it passes over still read.
                        p = p.mark(selection_mark(
                            format!("{}:mark", self.key),
                            el().key(format!("{}:pill", self.key))
                                .absolute()
                                .left(0.0)
                                .top(0.0)
                                .right(0.0)
                                .bottom(0.0)
                                .radius(ButtonSize::Small.radius(t))
                                .fill(hover(t))
                                .border(1.0, c.line),
                        ));
                    }
                    if let Some(cb) = &self.on_change
                        && !active
                    {
                        let cb = Rc::clone(cb);
                        p = p.on_press(move |s, a| cb(s, a, n));
                    }
                    let mut p = p.build(cx).label(format!("Page {n}")).min_w(32.0);
                    if active {
                        p = p.current();
                    }
                    bar = bar.child(p);
                }
            }
        }

        bar.child(nav_btn(
            "next",
            self.next_label,
            (current + 1).min(total),
            current >= total,
            None,
            Some(Builtin::ChevronRight),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pagination_slots_collapse_middle_ranges_cleanly() {
        assert_eq!(
            page_slots(5, 20, 1),
            vec![
                Slot::Page(1),
                Slot::Ellipsis,
                Slot::Page(4),
                Slot::Page(5),
                Slot::Page(6),
                Slot::Ellipsis,
                Slot::Page(20),
            ]
        );
        assert_eq!(
            page_slots(1, 3, 1),
            vec![Slot::Page(1), Slot::Page(2), Slot::Page(3)]
        );
    }
}
