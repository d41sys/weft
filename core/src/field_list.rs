//! A list walked from a text field: the focus stays in the field while its keys move the light
//! over the rows, as in a combobox, a command box or the suggestions under a word.

use std::rc::Rc;

use crate::a11y::Popup;
use crate::act::Act;
use crate::el::{Align, El, Key, KeyEvent, Mods};

/// How many rows a page key goes over.
const PAGE: usize = 6;

/// What a [`FieldList`] asks of the app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListAsk {
    /// The light goes to this row (and the list opens, when it is closed).
    Light(usize),
    /// This row was taken: Enter with the light on it, or a press.
    Take(usize),
    /// Escape was pressed.
    Close,
}

/// The keys, the pointer and what tools hear of a list whose rows are walked from a text field.
/// The app keeps which row is lit and draws the field and the rows; [`FieldList::field`] and
/// [`FieldList::row`] make them the two halves of one control.
///
/// Down and Up, or Ctrl+N and Ctrl+P, go from row to row and round the ends; Page Down and Page
/// Up go six rows; Home and End go to the ends; Enter takes the row with the light, and Escape
/// closes. Rows that are off are gone past. The row the keys reach is scrolled into view. An
/// Enter that is still held from before takes nothing: it was not pressed for this row.
///
/// ```
/// use weft_core::{Cx, El, FieldList, ListAsk, col, text, text_field};
///
/// struct App {
///     query: String,
///     lit: usize,
/// }
///
/// fn view(s: &App, _: &Cx) -> El<App> {
///     let names = ["Ada", "Grace", "Alan"];
///     let list = FieldList::new("find", "names", names.len(), |i| format!("names:{i}"))
///         .lit(Some(s.lit))
///         .on_ask(|s: &mut App, _, ask| match ask {
///             ListAsk::Light(i) | ListAsk::Take(i) => {
///                 s.lit = i;
///                 true
///             }
///             ListAsk::Close => false,
///         });
///     let field = text_field("find").value(&s.query);
///     let rows = names.iter().enumerate().map(|(i, name)| list.row(i, text(*name)));
///     col().child(list.field(field)).child(col().key("names").children(rows))
/// }
/// ```
pub struct FieldList<S> {
    field: Key,
    list: Key,
    count: usize,
    row_key: Rc<dyn Fn(usize) -> String>,
    lit: Option<usize>,
    open: bool,
    off: Rc<[bool]>,
    virtual_list: Option<Key>,
    tab_takes: bool,
    on_ask: Option<OnAsk<S>>,
}

type OnAsk<S> = Rc<dyn Fn(&mut S, &mut Act, ListAsk) -> bool>;

impl<S: 'static> FieldList<S> {
    /// The list keyed `list`, of `count` rows keyed by `row_key`, walked from the field keyed
    /// `field`. It is open, with no light, until told otherwise.
    pub fn new(
        field: impl Into<Key>,
        list: impl Into<Key>,
        count: usize,
        row_key: impl Fn(usize) -> String + 'static,
    ) -> FieldList<S> {
        FieldList {
            field: field.into(),
            list: list.into(),
            count,
            row_key: Rc::new(row_key),
            lit: None,
            open: true,
            off: Rc::from([]),
            virtual_list: None,
            tab_takes: false,
            on_ask: None,
        }
    }

    /// The row with the light; one past the end is none.
    pub fn lit(mut self, row: Option<usize>) -> Self {
        self.lit = row.filter(|&i| i < self.count);
        self
    }

    /// Whether the list shows. While it does not, Down and Up ask for the light (which opens
    /// it) and the other keys are the field's.
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// The rows that are off, by place: the light goes past them and they are not taken. A
    /// place past the end of `off` is on.
    pub fn off(mut self, off: Vec<bool>) -> Self {
        self.off = off.into();
        self
    }

    /// The rows are those of the [`list`](crate::list) keyed `list`, which has only the ones in
    /// view.
    pub fn virtual_rows(mut self, list: impl Into<Key>) -> Self {
        self.virtual_list = Some(list.into());
        self
    }

    /// Tab takes the row with the light too.
    pub fn tab_takes(mut self) -> Self {
        self.tab_takes = true;
        self
    }

    /// Hears what is asked, and says whether it was done; when it was not, the key goes on to
    /// whatever is round the field.
    pub fn on_ask(mut self, f: impl Fn(&mut S, &mut Act, ListAsk) -> bool + 'static) -> Self {
        self.on_ask = Some(Rc::new(f));
        self
    }

    fn is_off(off: &[bool], i: usize) -> bool {
        off.get(i).copied().unwrap_or(false)
    }

    /// The key of the row with the light, while the list shows it.
    pub fn lit_key(&self) -> Option<String> {
        self.lit
            .filter(|&i| self.open && !Self::is_off(&self.off, i))
            .map(|i| (self.row_key)(i))
    }

    /// Makes `field` the field of the list: its keys walk it, and tools hear what it controls
    /// and which row has the light. A key it does not take goes on to the `on_key` that `field`
    /// already has.
    pub fn field(&self, field: El<S>) -> El<S> {
        let mut field = field.has_popup(Popup::ListBox);
        if self.open {
            field = field.controls(self.list.clone());
        }
        if let Some(key) = self.lit_key() {
            field = field.active_descendant(key);
        }
        let Some(ask) = self.on_ask.clone() else {
            return field;
        };
        let (n, lit, open, tab) = (self.count, self.lit, self.open, self.tab_takes);
        let (off, row_key) = (Rc::clone(&self.off), Rc::clone(&self.row_key));
        let virtual_list = self.virtual_list.clone();
        let own = field.p().on_key.take();
        let mut field = field.on_key_with(move |s, a, ev: &KeyEvent| {
            let on = |i: usize| !Self::is_off(&off, i);
            if let Some(to) = target(ev, lit, n, open, &on) {
                if !ask(s, a, ListAsk::Light(to)) {
                    return false;
                }
                match &virtual_list {
                    Some(list) => a.scroll_to_row(list.clone(), to, Align::Stretch),
                    None => a.scroll_into_view(row_key(to)),
                }
                return true;
            }
            if !open || ev.mods != Mods::default() {
                return false;
            }
            match ev.key.as_str() {
                "Enter" => lit.is_some_and(|i| on(i) && (ev.repeat || ask(s, a, ListAsk::Take(i)))),
                "Tab" if tab => lit.is_some_and(|i| on(i) && ask(s, a, ListAsk::Take(i))),
                "Escape" => ask(s, a, ListAsk::Close),
                _ => false,
            }
        });
        if let Some(own) = own
            && let Some(walk) = field.p().on_key.take()
        {
            field.p().on_key = Some(Rc::new(move |s, a, ev| walk(s, a, ev) || own(s, a, ev)));
        }
        field
    }

    /// Makes `row` the row at place `i`: the light comes to it with the pointer, and a press
    /// takes it and leaves the focus in the field.
    pub fn row(&self, i: usize, row: El<S>) -> El<S> {
        let Some(ask) = self.on_ask.clone() else {
            return row;
        };
        if Self::is_off(&self.off, i) {
            return row;
        }
        let (over, field) = (Rc::clone(&ask), self.field.clone());
        let lit = self.lit == Some(i);
        row.on_hover_with(move |s, a, on| {
            if !on || lit || !over(s, a, ListAsk::Light(i)) {
                a.view_unchanged();
            }
        })
        .on_press_with(move |s, a| {
            a.focus(field.clone());
            ask(s, a, ListAsk::Take(i));
        })
    }
}

/// Where a key takes the light, over the rows that are `on`; `None` for a key that does not.
fn target(
    ev: &KeyEvent,
    lit: Option<usize>,
    n: usize,
    open: bool,
    on: &dyn Fn(usize) -> bool,
) -> Option<usize> {
    let m = ev.mods;
    let next = || {
        let from = lit.map_or(0, |i| i + 1);
        (0..n).map(|d| (from + d) % n).find(|&i| on(i))
    };
    let back = || {
        let from = lit.unwrap_or(0) + n;
        (1..=n).map(|d| (from - d) % n).find(|&i| on(i))
    };
    if m.ctrl && !(m.cmd || m.alt || m.shift) && open {
        return match ev.key.as_str() {
            "n" | "N" => next(),
            "p" | "P" => back(),
            _ => None,
        };
    }
    if m != Mods::default() {
        return None;
    }
    match ev.key.as_str() {
        "ArrowDown" => next(),
        "ArrowUp" => back(),
        _ if !open || n == 0 => None,
        "Home" => (0..n).find(|&i| on(i)),
        "End" => (0..n).rev().find(|&i| on(i)),
        "PageDown" => {
            let to = lit.map_or(0, |i| i + PAGE).min(n - 1);
            (to..n).chain((0..to).rev()).find(|&i| on(i))
        }
        "PageUp" => {
            let to = lit.unwrap_or(0).saturating_sub(PAGE);
            (0..=to).rev().chain(to..n).find(|&i| on(i))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::target;
    use crate::el::KeyEvent;

    fn go(key: &str, lit: Option<usize>, off: &[usize], n: usize, open: bool) -> Option<usize> {
        target(&KeyEvent::new(key), lit, n, open, &|i| !off.contains(&i))
    }

    #[test]
    fn the_arrows_go_round_and_past_rows_that_are_off() {
        assert_eq!(go("ArrowDown", None, &[], 3, false), Some(0));
        assert_eq!(go("ArrowUp", None, &[], 3, false), Some(2));
        assert_eq!(go("ArrowDown", Some(2), &[], 3, true), Some(0));
        assert_eq!(go("ArrowUp", Some(0), &[], 3, true), Some(2));
        assert_eq!(go("ArrowDown", Some(0), &[1], 3, true), Some(2));
        assert_eq!(go("ArrowUp", Some(2), &[1, 0], 3, true), Some(2));
        assert_eq!(go("ArrowDown", None, &[0, 1, 2], 3, true), None);
        assert_eq!(go("ArrowDown", None, &[], 0, true), None);
    }

    #[test]
    fn the_ends_and_pages_stay_in_the_list_and_need_it_open() {
        assert_eq!(go("Home", Some(5), &[0], 20, true), Some(1));
        assert_eq!(go("End", Some(5), &[19], 20, true), Some(18));
        assert_eq!(go("PageDown", Some(5), &[], 20, true), Some(11));
        assert_eq!(go("PageDown", Some(15), &[19], 20, true), Some(18));
        assert_eq!(go("PageUp", Some(5), &[0], 20, true), Some(1));
        assert_eq!(go("End", Some(5), &[], 20, false), None);
        assert_eq!(go("Home", None, &[], 0, true), None);
    }
}
