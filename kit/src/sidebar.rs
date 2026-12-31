//! A sidebar: a pane that collapses to a rail of pictures, with sections that fold and rows that
//! have a picture, a subtitle, a status and a badge, are renamed in place, and are reordered.

use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Color, Cx, El, Key, KeyEvent, Nav, Reorder, Role, col, el, icon, row,
    text, text_field,
};

use crate::button::{ButtonSize, IconButton};
use crate::choice::Tone;
use crate::disclosure::{Disclosure, DisclosureSize};
use crate::divider::Divider;
use crate::input_shell::{InputShell, InputSize};
use crate::look::{
    collapse_exit, eased_height, eased_width, expand_body, held, hover, quick, reveal_slip,
    selected_fill, tone_ink,
};
use crate::status_indicator::{StatusIndicator, StatusSize};
use crate::tag::Tag;

/// Widths of the pane: open, and collapsed to the rail.
const OPEN: f32 = 232.0;
const RAIL: f32 = 52.0;

/// One row: what it is called (the app's words) and what it shows beside the name. The `id` is
/// what the app hears of it and what its element is named by, so it stays with the row when the
/// rows are reordered.
#[derive(Clone, Debug, PartialEq)]
pub struct SidebarRow {
    /// Stable identifier for this row.
    pub id: String,
    /// Display label for this row.
    pub label: String,
    /// Optional leading icon.
    pub icon: Option<Builtin>,
    /// Optional secondary subtitle shown below the label.
    pub subtitle: Option<String>,
    /// Optional status dot tone and accessible status label.
    pub status: Option<(Tone, String)>,
    /// Optional trailing badge text.
    pub badge: Option<String>,
}

impl SidebarRow {
    /// Creates a sidebar row with identifier `id` and display `label`.
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> SidebarRow {
        SidebarRow {
            id: id.into(),
            label: label.into(),
            icon: None,
            subtitle: None,
            status: None,
            badge: None,
        }
    }

    /// Sets a leading icon for the row.
    pub fn icon(mut self, glyph: Builtin) -> Self {
        self.icon = Some(glyph);
        self
    }

    /// Sets secondary subtitle text beneath the label.
    pub fn subtitle(mut self, words: impl Into<String>) -> Self {
        self.subtitle = Some(words.into());
        self
    }

    /// A dot in the tone's colour, named `label` for tools ("Running").
    pub fn status(mut self, tone: Tone, label: impl Into<String>) -> Self {
        self.status = Some((tone, label.into()));
        self
    }

    /// A count or a word in a pill at the end.
    pub fn badge(mut self, words: impl Into<String>) -> Self {
        self.badge = Some(words.into());
        self
    }
}

/// A section: a title that folds its rows when it is pressed (no title, no fold), and the rows.
#[derive(Clone, Debug, PartialEq)]
pub struct SidebarSection {
    /// Stable identifier for this section.
    pub id: String,
    /// Section heading (empty string disables folding).
    pub title: String,
    /// Rows contained in this section.
    pub rows: Vec<SidebarRow>,
}

impl SidebarSection {
    /// Creates a sidebar section with identifier `id`, heading `title`, and `rows`.
    pub fn new(
        id: impl Into<String>,
        title: impl Into<String>,
        rows: impl IntoIterator<Item = SidebarRow>,
    ) -> SidebarSection {
        SidebarSection {
            id: id.into(),
            title: title.into(),
            rows: rows.into_iter().collect(),
        }
    }
}

/// What a sidebar needs the app to keep: whether the pane is collapsed, which sections are
/// folded, and the row that is being renamed with the text so far. Keep one in the state and
/// bind the sidebar to it ([`Sidebar::bind`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SidebarModel {
    collapsed: bool,
    folded: Vec<String>,
    renaming: Option<(String, String)>,
}

impl SidebarModel {
    /// Creates an expanded sidebar model with all sections unfolded.
    pub fn new() -> SidebarModel {
        SidebarModel::default()
    }

    /// Returns `true` when the sidebar is collapsed to its icon rail.
    pub fn is_collapsed(&self) -> bool {
        self.collapsed
    }

    /// Sets whether the sidebar is collapsed to its icon rail.
    pub fn set_collapsed(&mut self, collapsed: bool) {
        self.collapsed = collapsed;
    }

    /// Returns `true` if the section with id `section` is folded.
    pub fn is_folded(&self, section: &str) -> bool {
        self.folded.iter().any(|f| f == section)
    }

    /// Toggles the folded state of the section with id `section`.
    pub fn toggle_section(&mut self, section: &str) {
        if self.is_folded(section) {
            self.folded.retain(|f| f != section);
        } else {
            self.folded.push(section.to_string());
        }
    }

    /// The row being renamed and the text so far.
    pub fn renaming(&self) -> Option<(&str, &str)> {
        self.renaming
            .as_ref()
            .map(|(i, t)| (i.as_str(), t.as_str()))
    }

    /// Begins a rename of the row `id` that is now called `current`.
    pub fn start_rename(&mut self, id: &str, current: &str) {
        self.renaming = Some((id.to_string(), current.to_string()));
    }

    fn edit(&mut self, text: &str) {
        if let Some((_, t)) = &mut self.renaming {
            *t = text.to_string();
        }
    }

    /// Ends the rename and gives the row and the new name, unless the name is empty.
    fn finish(&mut self) -> Option<(String, String)> {
        self.renaming
            .take()
            .filter(|(_, name)| !name.trim().is_empty())
            .map(|(id, name)| (id, name.trim().to_string()))
    }

    fn cancel(&mut self) {
        self.renaming = None;
    }
}

type Pick<S> = Rc<dyn Fn(&mut S, &mut Act, &str)>;
type Renamed<S> = Rc<dyn Fn(&mut S, &mut Act, &str, &str)>;
type Moved<S> = Rc<dyn Fn(&mut S, &str, usize, usize)>;

/// A sidebar. A row opens when pressed (Up and Down walk the rows, Enter presses); F2 or a
/// double press renames it in place (Enter keeps the name, Escape drops it, the focus leaving
/// keeps it); with `on_move` the rows are dragged to a new place, or moved with Alt and the
/// arrows. A section with a title folds on a press. The button at the top collapses the pane to
/// a rail of pictures, which grows back the same way. For tools it is a navigation named
/// `label` with a list of rows; the words are the app's.
pub struct Sidebar<S> {
    key: Key,
    label: String,
    toggle_label: String,
    sections: Vec<SidebarSection>,
    selected: Option<String>,
    model: SidebarModel,
    get: Option<fn(&mut S) -> &mut SidebarModel>,
    on_select: Option<Pick<S>>,
    on_rename: Option<Renamed<S>>,
    on_move: Option<Moved<S>>,
    header: Option<El<S>>,
}

impl<S: 'static> Sidebar<S> {
    /// `toggle_label` names the button that collapses and opens the pane.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        toggle_label: impl Into<String>,
        sections: impl IntoIterator<Item = SidebarSection>,
    ) -> Sidebar<S> {
        Sidebar {
            key: key.into(),
            label: label.into(),
            toggle_label: toggle_label.into(),
            sections: sections.into_iter().collect(),
            selected: None,
            model: SidebarModel::default(),
            get: None,
            on_select: None,
            on_rename: None,
            on_move: None,
            header: None,
        }
    }

    /// The row that is open, by id.
    pub fn selected(mut self, id: Option<&str>) -> Self {
        self.selected = id.map(String::from);
        self
    }

    /// Something above the sections, shown while the pane is open (an app's name, a search).
    pub fn header(mut self, header: El<S>) -> Self {
        self.header = Some(header);
        self
    }

    /// Runs with the id of the row that was pressed.
    pub fn on_select(mut self, f: impl Fn(&mut S, &mut Act, &str) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Makes rows renamable: runs with the id and the new name (not empty).
    pub fn on_rename(mut self, f: impl Fn(&mut S, &mut Act, &str, &str) + 'static) -> Self {
        self.on_rename = Some(Rc::new(f));
        self
    }

    /// Makes rows reorderable: runs with the id of the section and the place a row was at and
    /// is to be at.
    pub fn on_move(mut self, f: impl Fn(&mut S, &str, usize, usize) + 'static) -> Self {
        self.on_move = Some(Rc::new(f));
        self
    }

    /// The sidebar shows and changes the model `get` finds in the state.
    pub fn bind(mut self, model: &SidebarModel, get: fn(&mut S) -> &mut SidebarModel) -> Self {
        self.model = model.clone();
        self.get = Some(get);
        self
    }

    /// Builds the sidebar element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str().to_string();
        let rail = self.model.collapsed;
        let get = self.get;
        let row_key = |id: &str| format!("{key}:row:{id}");

        let mut focused_row: Option<(String, String)> = None;
        let mut body = col()
            .gap(t.spacing.s1)
            .pad(t.spacing.s2)
            .grow(1.0)
            .scroll_y();

        let mut first = true;
        for section in &self.sections {
            let folded = !rail && self.model.is_folded(&section.id) && !section.title.is_empty();
            // The heading, or the line that stands for it in the rail, with the gap to the rows:
            // the one takes room as the other gives it up, while the pane goes to its width.
            let mut head_el = None;
            if !section.title.is_empty() && !rail {
                let mut head = Disclosure::new(
                    format!("{key}:section:{}", section.id),
                    section.title.clone(),
                    !folded,
                )
                .size(DisclosureSize::Small);
                if let Some(get) = get {
                    let id = section.id.clone();
                    head = head.on_press(move |s, _| get(s).toggle_section(&id));
                }
                head_el = Some(
                    col()
                        .key(format!("{key}:sec:{}:title", section.id))
                        .w_full()
                        .child(head.build(cx)),
                );
            } else if rail && !first {
                head_el = Some(
                    col()
                        .key(format!("{key}:sec:{}:line", section.id))
                        .w_full()
                        .child(Divider::horizontal().build(cx)),
                );
            }
            first = false;
            let mut head_slot =
                eased_height(col().key(format!("{key}:sec:{}:head", section.id)).w_full());
            if let Some(head) = head_el {
                head_slot = head_slot.child(
                    head.pad_edges(weft::Edges {
                        bottom: t.spacing.s1,
                        ..Default::default()
                    })
                    .enter(reveal_slip(0.0))
                    .exit(collapse_exit(t)),
                );
            }
            let sec_wrap = col().key(format!("{key}:sec:{}:wrap", section.id)).w_full();
            let mut sec_rows = None;
            if !folded {
                let order = self.on_move.as_ref().map(|m| {
                    let (m, section_id) = (Rc::clone(m), section.id.clone());
                    Reorder::new(
                        format!("{key}:{}", section.id),
                        section.rows.len(),
                        move |s: &mut S, from, to| m(s, &section_id, from, to),
                    )
                });
                let mut rows = col()
                    .key(format!("{key}:sec:{}:rows", section.id))
                    .role(Role::List)
                    .label(section.title.clone())
                    .gap(2.0);
                let any_icon = !rail && section.rows.iter().any(|r| r.icon.is_some());
                for (i, r) in section.rows.iter().enumerate() {
                    let name = row_key(&r.id);
                    let on = self.selected.as_deref() == Some(r.id.as_str());
                    if cx.is_focused(&name) {
                        focused_row = Some((r.id.clone(), r.label.clone()));
                    }
                    let renaming = if rail {
                        None
                    } else {
                        self.model
                            .renaming()
                            .filter(|(id, _)| *id == r.id)
                            .map(|(_, draft)| draft.to_string())
                    };
                    let item = self.row(cx, r, on, rail, any_icon, renaming, &name);
                    rows = rows.child(match &order {
                        Some(order) => order.item(cx, i, name, item).focus_ring(c.focus_ring),
                        None => item.key(name).focusable().focus_ring(c.focus_ring),
                    });
                }
                sec_rows = Some(rows);
            }
            body = body.child(
                col()
                    .w_full()
                    .child(head_slot)
                    .child(expand_body(sec_wrap, sec_rows, t)),
            );
        }
        body = body.arrow_nav(Nav::Vertical).hover_group();
        if let (Some(get), Some(_), false) = (get, &self.on_rename, rail) {
            let field = format!("{key}:rename");
            body = body.on_key_with(move |s, a: &mut Act, ev: &KeyEvent| {
                let m = ev.mods;
                if ev.key != "F2" || m.alt || m.ctrl || m.cmd || m.shift {
                    return false;
                }
                match &focused_row {
                    Some((id, label)) => {
                        get(s).start_rename(id, label);
                        a.focus(field.clone());
                        true
                    }
                    None => false,
                }
            });
        }

        let mut top = row()
            .align(Align::Center)
            .pad(t.spacing.s2)
            .gap(t.spacing.s1);
        if rail {
            // Over the pictures of the rows.
            top = top.center();
        } else if let Some(h) = self.header {
            top = top.child(h.grow(1.0));
        }
        let toggle: Option<crate::look::Action<S>> = get.map(|get| -> crate::look::Action<S> {
            Rc::new(move |s, _| {
                let m = get(s);
                let to = !m.collapsed;
                m.set_collapsed(to);
            })
        });
        if let Some(toggle) = toggle {
            top = top.child(
                IconButton::new(
                    format!("{key}:toggle"),
                    self.toggle_label.clone(),
                    Builtin::Sidebar,
                )
                .size(ButtonSize::XSmall)
                .tone(Tone::Neutral)
                .on_press(move |s, a| toggle(s, a))
                .build(cx)
                .expanded(!rail),
            );
        }

        // The pane eases to its new width and what is beside it moves with it; what is in it is
        // laid out at that width from the start, so nothing in it reflows on the way: opening, it
        // is uncovered from the start side, and closing, the rail is there as the pane narrows.
        let width = if rail { RAIL } else { OPEN };
        eased_width(
            col()
                .key(self.key)
                .role(Role::Navigation)
                .label(self.label)
                .w(width)
                .h_full()
                .shrink(0.0)
                .fill(c.sunken)
                .radius(t.radii.medium)
                .clip(),
        )
        .child(col().w(width).h_full().shrink(0.0).child(top).child(body))
    }

    #[allow(clippy::too_many_arguments)]
    fn row(
        &self,
        cx: &Cx,
        r: &SidebarRow,
        on: bool,
        rail: bool,
        any_icon: bool,
        renaming: Option<String>,
        name: &str,
    ) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str().to_string();
        let get = self.get;
        let mut item = row()
            .role(Role::ListItem)
            .label(r.label.clone())
            .selected(on)
            .align(Align::Center)
            .gap(t.spacing.s2)
            .pad_xy(t.spacing.s2, t.spacing.s1 + 2.0)
            .radius(t.radii.small)
            .fill(if on {
                selected_fill(t)
            } else {
                Color::TRANSPARENT
            })
            .hover_fill(if on {
                crate::look::hover_selected(t)
            } else {
                hover(t)
            })
            .pressed_fill(held(t))
            .animate(quick(t))
            .cursor(weft::Cursor::Pointer);
        if on {
            // The sidebar's one light: the row under the pointer or the keyboard takes it.
            item = item.yield_fill(Color::TRANSPARENT);
        }
        if let Some(g) = r.icon {
            item = item.child(
                icon(g)
                    .size(16.0)
                    .color(if on {
                        tone_ink(t, Tone::Accent)
                    } else {
                        c.text_muted
                    })
                    .el()
                    .shrink(0.0),
            );
        } else if any_icon {
            item = item.child(el().w(16.0).shrink(0.0));
        }
        if rail {
            // A square tile with its picture in the middle.
            item = item.h(RAIL - 2.0 * t.spacing.s2).pad(0.0).center();
            if let Some((tone, label)) = &r.status {
                item = item.child(
                    StatusIndicator::tone(*tone)
                        .label(label.clone())
                        .dot_only()
                        .size(StatusSize::Small)
                        .build(cx)
                        .absolute()
                        .end(3.0)
                        .top(3.0),
                );
            }
            return self.wire(item, r, name, false);
        }
        let label: El<S> = match renaming {
            Some(draft) => {
                let rename_key = format!("{key}:rename");
                let rename_focused = cx.is_focused(&rename_key);
                let mut f = text_field(rename_key)
                    .label(r.label.clone())
                    .value(&draft)
                    .grow(1.0)
                    .min_w(0.0)
                    .focus_ring(Color::TRANSPARENT)
                    .font_size(crate::look::input_font_size(t))
                    .color(c.text_strong);
                if let Some(get) = get {
                    let commit = self.commit();
                    let row_name = name.to_string();
                    f = f
                        .on_change(move |s, _, v: &str| get(s).edit(v))
                        .on_submit(move |s, a| {
                            commit(s, a);
                            a.focus(row_name.clone());
                        })
                        .on_key_with({
                            let row_name = name.to_string();
                            move |s, a: &mut Act, ev: &KeyEvent| {
                                if ev.key == "Escape" {
                                    get(s).cancel();
                                    a.focus(row_name.clone());
                                    true
                                } else {
                                    false
                                }
                            }
                        });
                    let blur = self.commit();
                    f = f.on_focus_change_with(move |s, a, within| {
                        if !within {
                            blur(s, a);
                        }
                    });
                }
                InputShell::new()
                    .size(InputSize::Small)
                    .focused(rename_focused)
                    .child(f)
                    .build(cx)
                    .min_w(0.0)
            }
            None => {
                let mut words = col().grow(1.0).gap(0.0).child(
                    text(r.label.clone())
                        .font_size(t.text.md.size)
                        .weight(if on {
                            t.text.weight.semibold
                        } else {
                            t.text.weight.medium
                        })
                        .color(if on {
                            tone_ink(t, Tone::Accent)
                        } else {
                            c.text_body
                        }),
                );
                if let Some(sub) = &r.subtitle {
                    words = words.child(
                        text(sub.clone())
                            .font_size(t.text.xs.size)
                            .color(c.text_muted),
                    );
                }
                words
            }
        };
        item = item.child(label.grow(1.0));
        if let Some((tone, label)) = &r.status {
            item = item.child(
                StatusIndicator::tone(*tone)
                    .label(label.clone())
                    .dot_only()
                    .build(cx),
            );
        }
        if let Some(b) = &r.badge {
            item = item.child(Tag::new(b.clone()).build(cx));
        }
        self.wire(item, r, name, true)
    }

    /// What a row does when pressed, and on a double press.
    fn wire(&self, mut item: El<S>, r: &SidebarRow, _name: &str, can_rename: bool) -> El<S> {
        if let Some(h) = &self.on_select {
            let (h, id) = (Rc::clone(h), r.id.clone());
            item = item.on_press_with(move |s, a| h(s, a, &id));
        }
        if let (Some(get), true, true) = (self.get, can_rename, self.on_rename.is_some()) {
            let (id, label) = (r.id.clone(), r.label.clone());
            let field = format!("{}:rename", self.key.as_str());
            item = item.on_double_click_with(move |s, a| {
                get(s).start_rename(&id, &label);
                a.focus(field.clone());
            });
        }
        item
    }

    /// Keeps the name that was typed, once, and tells the app.
    fn commit(&self) -> crate::look::Action<S> {
        let get = self.get;
        let rename = self.on_rename.clone();
        Rc::new(move |s, a| {
            let Some(get) = get else { return };
            if let Some((id, name)) = get(s).finish()
                && let Some(f) = &rename
            {
                f(s, a, &id, &name);
            }
        })
    }
}
