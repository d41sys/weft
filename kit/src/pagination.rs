//! Smart [`Pagination`] strip modeled on shadcn/ui v4 `pagination.tsx` with Previous/Next
//! controls, ellipsis collapsing, and active outline page indicator.

use std::rc::Rc;

use weft::{Act, Align, Builtin, Color, Cx, El, Key, Role, icon, row, text};

use crate::look::{Handler, held, hover, pressable, quick};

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
        let slots = page_slots(current, total, self.siblings);

        let nav_btn = |suffix: &str,
                       label: String,
                       target: usize,
                       disabled: bool,
                       leading: Option<Builtin>,
                       trailing: Option<Builtin>|
         -> El<S> {
            let mut b = row()
                .key(format!("{}:{suffix}", self.key))
                .role(Role::Button)
                .label(label.clone())
                .h(34.0)
                .pad_xy(10.0, 0.0)
                .gap(4.0)
                .center()
                .radius(t.radii.small)
                .fill(Color::TRANSPARENT)
                .hover_fill(hover(t))
                .pressed_fill(held(t))
                .pressed_scale(0.97)
                .animate(quick(t));
            if let Some(g) = leading {
                b = b.child(icon(g).size(14.0).color(c.text_strong).el());
            }
            b = b.child(
                text(label)
                    .font_size(t.text.sm.size)
                    .weight(t.text.weight.medium)
                    .color(c.text_strong),
            );
            if let Some(g) = trailing {
                b = b.child(icon(g).size(14.0).color(c.text_strong).el());
            }
            if let Some(cb) = &self.on_change
                && !disabled
            {
                let cb = Rc::clone(cb);
                b = b.on_press_with(move |s, a| cb(s, a, target));
            }
            pressable(t, b, disabled)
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
                            .size(32.0, 34.0)
                            .center()
                            .child(text("…").font_size(t.text.sm.size).color(c.text_muted)),
                    );
                }
                Slot::Page(n) => {
                    let active = n == current;
                    let mut p = row()
                        .key(format!("{}:p{n}", self.key))
                        .role(Role::Button)
                        .label(format!("Page {n}"))
                        .size(34.0, 34.0)
                        .shrink(0.0)
                        .center()
                        .radius(t.radii.small)
                        .fill(if active { c.raised } else { Color::TRANSPARENT })
                        .hover_fill(hover(t))
                        .pressed_fill(held(t))
                        .pressed_scale(0.96)
                        .animate(quick(t))
                        .child(
                            text(n.to_string())
                                .font_size(t.text.sm.size)
                                .weight(t.text.weight.medium)
                                .color(if active { c.text_strong } else { c.text_muted }),
                        );
                    if active {
                        p = p
                            .current()
                            .border(1.0, c.line)
                            .hover_border(c.line_strong)
                            .shadow(t.shadows.low);
                    }
                    if let Some(cb) = &self.on_change
                        && !active
                    {
                        let cb = Rc::clone(cb);
                        p = p.on_press_with(move |s, a| cb(s, a, n));
                    }
                    bar = bar.child(pressable(t, p, false));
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
