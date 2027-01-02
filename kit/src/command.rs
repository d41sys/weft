//! Searchable [`Command`] box and `⌘K` [`CommandPalette`]. A command can show what it is about
//! beside the list ([`Command::preview`]), and ask for what it needs before it runs
//! ([`CommandItem::asks`]).

use std::rc::Rc;

use weft::motion::Transition;
use weft::{
    Act, Align, Builtin, Cross, Cx, El, FieldList, Key, KeyEvent, ListAsk, Mods, Placement, Rect,
    Role, col, icon, overlay, row, text, text_field,
};

use crate::button::{Button, ButtonSize, ButtonVariant};
use crate::card::{CardStyle, card_frame};
use crate::divider::Divider;
use crate::look::{
    Action, Handler, Inset, Travel, dialog_enter, dialog_exit, eased_height, overlay_border,
    overlay_radius, quick, scrim_for, switch_in,
};
use crate::option_row::{OptionHeading, OptionRow, menu_inset};

/// State for a [`Command`] box or [`CommandPalette`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CommandModel {
    query: String,
    active: usize,
    open: bool,
    asking: Option<Asking>,
    travel: Travel,
}

/// A command that was taken and is asking for what it needs.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Asking {
    id: String,
    answers: Vec<String>,
    /// The words and the light of the list and of each question that was gone on from: what going
    /// back shows again.
    left: Vec<(String, usize)>,
}

impl CommandModel {
    /// Creates a closed command model with an empty query.
    pub fn new() -> CommandModel {
        CommandModel::default()
    }

    /// Current search filter text.
    pub fn query(&self) -> &str {
        &self.query
    }

    /// Currently highlighted visible option index.
    pub fn active(&self) -> usize {
        self.active
    }

    /// Returns `true` while a [`CommandPalette`] modal is open.
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Opens the palette and resets the highlight.
    pub fn open(&mut self) {
        self.open = true;
        self.active = 0;
    }

    /// The command that is asking, while one is.
    pub fn asking(&self) -> Option<&str> {
        self.asking.as_ref().map(|a| a.id.as_str())
    }

    /// Goes to the first question of the command `id`, as taking it in the list does. Nothing is
    /// asked when the box has no such command, or one that [asks](CommandItem::asks) nothing.
    pub fn ask(&mut self, id: impl Into<String>) {
        self.asking = Some(Asking {
            id: id.into(),
            answers: Vec::new(),
            left: Vec::new(),
        });
        self.leave();
    }

    /// Goes back to the last question, or from the first one to the list. False when nothing is
    /// being asked.
    pub fn back(&mut self) -> bool {
        let Some(asking) = &mut self.asking else {
            return false;
        };
        asking.answers.pop();
        let (query, active) = asking.left.pop().unwrap_or_default();
        if asking.left.is_empty() {
            self.asking = None;
        }
        self.query = query;
        self.active = active;
        self.travel = Travel::Back;
        true
    }

    /// Keeps what is on the page that is left, and clears it for the next one.
    fn leave(&mut self) {
        let left = (std::mem::take(&mut self.query), self.active);
        if let Some(asking) = &mut self.asking {
            asking.left.push(left);
        }
        self.active = 0;
        self.travel = Travel::Forward;
    }

    /// Answers the question of a command that asks `count` of them. The command and its answers,
    /// when that was the last one.
    fn answer(&mut self, words: String, count: usize) -> Option<(String, Vec<String>)> {
        let asking = self.asking.as_mut()?;
        asking.answers.push(words);
        if asking.answers.len() < count {
            self.leave();
            return None;
        }
        let Asking { id, answers, .. } = self.asking.take()?;
        self.query.clear();
        self.active = 0;
        self.travel = Travel::Back;
        Some((id, answers))
    }

    /// Closes the palette and clears the search query.
    pub fn close(&mut self) {
        *self = CommandModel::default();
    }

    /// Updates the search filter and resets highlight to the first match.
    pub fn set_query(&mut self, q: impl Into<String>) {
        self.query = q.into();
        self.active = 0;
    }

    /// Steps the highlighted index across `count` visible items.
    pub fn step(&mut self, delta: isize, count: usize) {
        if count == 0 {
            self.active = 0;
        } else {
            self.active = (self.active as isize + delta).rem_euclid(count as isize) as usize;
        }
    }
}

/// One thing a command asks for before it runs, answered in the search field of the box.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommandAsk {
    label: String,
    placeholder: String,
    /// What can be chosen; `None` takes any words.
    options: Option<Vec<String>>,
}

impl CommandAsk {
    /// Asks for words: `label` names what is asked ("New name"), `placeholder` shows in the field
    /// while it is empty. An empty answer is not taken.
    pub fn text(label: impl Into<String>, placeholder: impl Into<String>) -> CommandAsk {
        CommandAsk {
            label: label.into(),
            placeholder: placeholder.into(),
            options: None,
        }
    }

    /// Asks for one of `options`, which what is typed narrows down.
    pub fn choice(
        label: impl Into<String>,
        placeholder: impl Into<String>,
        options: impl IntoIterator<Item = impl Into<String>>,
    ) -> CommandAsk {
        CommandAsk {
            label: label.into(),
            placeholder: placeholder.into(),
            options: Some(options.into_iter().map(Into::into).collect()),
        }
    }

    /// The question as a group of rows, with `words` typed.
    fn group(&self, words: &str) -> CommandGroup {
        let typed = || (!words.is_empty()).then(|| words.to_string());
        let rows: Vec<String> = match &self.options {
            Some(options) => options.clone(),
            None => typed().into_iter().collect(),
        };
        CommandGroup::new(
            self.label.clone(),
            rows.into_iter().map(|o| CommandItem::new(o.clone(), o)),
        )
    }
}

/// One executable action inside a [`CommandGroup`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommandItem {
    /// Stable command identifier passed to `on_select`.
    pub id: String,
    /// Primary display label.
    pub label: String,
    /// Optional search keywords (matched in addition to `label`).
    pub keywords: Vec<String>,
    /// Optional leading vector icon.
    pub icon: Option<Builtin>,
    /// Optional trailing keyboard shortcut keycaps.
    pub shortcut: Option<Vec<String>>,
    /// Whether this item is disabled.
    pub disabled: bool,
    /// What it asks for before it runs, in order.
    pub asks: Vec<CommandAsk>,
}

impl CommandItem {
    /// Creates a command item with `id` and `label`.
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> CommandItem {
        CommandItem {
            id: id.into(),
            label: label.into(),
            keywords: Vec::new(),
            icon: None,
            shortcut: None,
            disabled: false,
            asks: Vec::new(),
        }
    }

    /// What the command asks for before it runs, one question after the other, in the box it was
    /// taken in. The answers go to [`Command::on_run`]; `on_select` does not hear of it. End its
    /// label with "…", as a menu item that asks for more.
    pub fn asks(mut self, asks: impl IntoIterator<Item = CommandAsk>) -> Self {
        self.asks = asks.into_iter().collect();
        self
    }

    /// Sets a leading vector icon.
    pub fn icon(mut self, glyph: Builtin) -> Self {
        self.icon = Some(glyph);
        self
    }

    /// Adds extra search keywords.
    pub fn keywords(mut self, words: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.keywords = words.into_iter().map(Into::into).collect();
        self
    }

    /// Adds a trailing shortcut hint.
    pub fn shortcut(mut self, keys: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.shortcut = Some(keys.into_iter().map(Into::into).collect());
        self
    }

    /// Disables this command when `true`.
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }

    fn matches(&self, needle: &str) -> bool {
        if needle.is_empty() {
            return true;
        }
        self.label.to_lowercase().contains(needle)
            || self
                .keywords
                .iter()
                .any(|k| k.to_lowercase().contains(needle))
    }
}

/// A named section of [`CommandItem`]s inside a [`Command`] box.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommandGroup {
    /// Group heading shown above its items.
    pub heading: String,
    /// Items in this group.
    pub items: Vec<CommandItem>,
}

impl CommandGroup {
    /// Creates a command group with `heading` and `items`.
    pub fn new(
        heading: impl Into<String>,
        items: impl IntoIterator<Item = CommandItem>,
    ) -> CommandGroup {
        CommandGroup {
            heading: heading.into(),
            items: items.into_iter().collect(),
        }
    }
}

/// The height of the bar with the search field.
const HEADER_H: f32 = 40.0;

/// Inline searchable command list (or pass into [`CommandPalette`] for a `⌘K` modal dialog).
pub struct Command<S> {
    key: Key,
    placeholder: String,
    empty_text: String,
    groups: Vec<CommandGroup>,
    max_height: f32,
    floating: bool,
    model: CommandModel,
    get: fn(&mut S) -> &mut CommandModel,
    on_select: Option<Handler<S, String>>,
    on_run: Option<RunHandler<S>>,
    preview: Option<Preview<S>>,
    back_label: String,
}

type RunHandler<S> = Rc<dyn Fn(&mut S, &mut Act, String, Vec<String>)>;
type Preview<S> = Box<dyn Fn(&str, &Cx) -> Option<El<S>>>;

/// The narrowest window a preview shows beside the list in, px.
const PREVIEW_MIN_W: f32 = 560.0;

impl<S: 'static> Command<S> {
    /// Creates a searchable command box bound to `model`.
    pub fn new(
        key: impl Into<Key>,
        model: &CommandModel,
        get: fn(&mut S) -> &mut CommandModel,
    ) -> Command<S> {
        Command {
            key: key.into(),
            placeholder: "Type a command or search…".to_string(),
            empty_text: "No results found.".to_string(),
            groups: Vec::new(),
            max_height: 280.0,
            floating: false,
            model: model.clone(),
            get,
            on_select: None,
            on_run: None,
            preview: None,
            back_label: String::new(),
        }
    }

    /// Sets the search input placeholder.
    pub fn placeholder(mut self, words: impl Into<String>) -> Self {
        self.placeholder = words.into();
        self
    }

    /// Sets empty-state copy when no items match.
    pub fn empty_text(mut self, words: impl Into<String>) -> Self {
        self.empty_text = words.into();
        self
    }

    /// Appends a [`CommandGroup`].
    pub fn group(mut self, group: CommandGroup) -> Self {
        self.groups.push(group);
        self
    }

    /// Sets max scroll height of the results list in px. Beside a [preview](Command::preview) it
    /// is the height of the list whatever is in it, so the box does not change size as the light
    /// moves.
    pub fn max_height(mut self, px: f32) -> Self {
        self.max_height = px.max(120.0);
        self
    }

    /// Called with the selected [`CommandItem::id`].
    pub fn on_select(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Called with the id and the answers of a command that [asks](CommandItem::asks), once the
    /// last question is answered. The box is back at its list by then. `back` is what tools call
    /// the button that goes back from a question ("Back"), before the name of the command.
    pub fn on_run(
        mut self,
        back: impl Into<String>,
        f: impl Fn(&mut S, &mut Act, String, Vec<String>) + 'static,
    ) -> Self {
        self.back_label = back.into();
        self.on_run = Some(Rc::new(f));
        self
    }

    /// Shows beside the list what the command with the light is about: `f` is given its id and
    /// draws it, or has nothing to show. The list and the preview keep their size as the light
    /// moves; in a window too narrow for both there is only the list.
    pub fn preview(mut self, f: impl Fn(&str, &Cx) -> Option<El<S>> + 'static) -> Self {
        self.preview = Some(Box::new(f));
        self
    }

    /// Builds the inline command box element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let get = self.get;
        let search_key = self.field_key();
        let words = self.model.query.trim();
        let needle = words.to_lowercase();

        // A command that is asking has the box to itself: its question is the only group.
        let any_asks = (self.groups.iter()).any(|g| g.items.iter().any(|it| !it.asks.is_empty()));
        let asked: Option<(CommandItem, usize)> = self.model.asking.as_ref().and_then(|a| {
            let item = (self.groups.iter().flat_map(|g| &g.items))
                .find(|it| it.id == a.id && !it.disabled && a.answers.len() < it.asks.len())?;
            Some((item.clone(), a.answers.len()))
        });
        let preview = self
            .preview
            .filter(|_| cx.size().0 >= PREVIEW_MIN_W && asked.is_none());
        let ask = asked.as_ref().map(|(item, n)| &item.asks[*n]);
        let page = match &asked {
            Some((_, n)) => format!("ask{n}"),
            None => "item".to_string(),
        };
        let free = ask.is_some_and(|a| a.options.is_none());
        let groups = match ask {
            Some(ask) => vec![ask.group(words)],
            None => self.groups,
        };

        let mut visible_ids: Vec<(String, bool)> = Vec::new();
        let mut asks: Vec<usize> = Vec::new();
        let mut filtered: Vec<(String, Vec<(usize, CommandItem)>)> = Vec::new();
        for g in groups {
            let mut items = Vec::new();
            for it in g.items {
                if it.matches(&needle) {
                    let idx = visible_ids.len();
                    visible_ids.push((it.id.clone(), it.disabled));
                    asks.push(it.asks.len());
                    items.push((idx, it));
                }
            }
            if !items.is_empty() || ask.is_some() {
                filtered.push((g.heading, items));
            }
        }
        let count = visible_ids.len();
        // The light goes past a row that is off, so Return runs the first match that can run.
        let at = self.model.active.min(count.saturating_sub(1));
        let active = (at..count)
            .chain(0..at)
            .find(|&i| !visible_ids[i].1)
            .unwrap_or(at);

        let list_key = match &asked {
            Some(_) => format!("{}:{page}:list", self.key),
            None => format!("{}:list", self.key),
        };
        // The row of typed words is the same row as they change.
        let row_key = {
            let prefix = format!("{}:{page}:", self.key);
            move |id: &str| format!("{prefix}{}", if free { "words" } else { id })
        };
        let lit_id = visible_ids.get(active).filter(|(_, off)| !off);
        let shown = preview.map(|f| lit_id.map(|(id, _)| (id.clone(), f(id, cx))));
        let off = visible_ids.iter().map(|(_, off)| *off).collect();
        let (on_select, on_run) = (self.on_select, self.on_run);
        let ids: Rc<[String]> = visible_ids.into_iter().map(|(id, _)| id).collect();
        let keys = Rc::clone(&ids);
        let count_asked = asked.as_ref().map(|(item, _)| item.asks.len());
        let walk = FieldList::new(search_key.clone(), list_key.clone(), count, {
            let row_key = row_key.clone();
            move |i| row_key(&keys[i])
        })
        .lit(Some(active))
        .off(off)
        .on_ask(move |s, a, ask| match (ask, count_asked) {
            (ListAsk::Light(i), _) => {
                get(s).active = i;
                true
            }
            (ListAsk::Take(i), Some(n)) => {
                let done = get(s).answer(ids[i].clone(), n);
                if let (Some((id, answers)), Some(f)) = (done, &on_run) {
                    f(s, a, id, answers);
                }
                true
            }
            (ListAsk::Take(i), None) if asks[i] > 0 => {
                get(s).ask(ids[i].clone());
                true
            }
            (ListAsk::Take(i), None) => on_select.as_ref().is_some_and(|f| {
                f(s, a, ids[i].clone());
                true
            }),
            (ListAsk::Close, Some(_)) => get(s).back(),
            (ListAsk::Close, None) => false,
        });

        let search_input = text_field(search_key.clone())
            .role(Role::ComboBox)
            .label(ask.map_or("Command search", |a| &a.label))
            .placeholder(ask.map_or(&self.placeholder, |a| &a.placeholder))
            .value(&self.model.query)
            .expanded(true)
            // The caret says where the typing goes: no line comes round the box for it.
            .focus_ring(weft::Color::TRANSPARENT)
            .grow(1.0)
            .h_full()
            .min_w(0.0)
            .font_size(crate::look::input_font_size(t))
            .color(c.text_strong)
            .on_change(move |s, _, v: &str| get(s).set_query(v));
        let search_input = if asked.is_some() {
            search_input.on_key_with(move |s, _, ev: &KeyEvent| {
                if ev.mods != Mods::default() {
                    return false;
                }
                match ev.key.as_str() {
                    "Backspace" => get(s).query.is_empty() && get(s).back(),
                    // There is no answer to take: it is not for what is under the palette.
                    "Enter" => true,
                    _ => false,
                }
            })
        } else {
            search_input
        };
        let search_input = walk.field(search_input);

        let mut header = row()
            .w_full()
            .h(HEADER_H)
            .shrink(0.0)
            .pad_xy(t.spacing.s3, 0.0)
            .gap(t.spacing.s2)
            .align(Align::Center);
        header = match &asked {
            None => header.child(icon(Builtin::Search).size(15.0).color(c.text_muted).el()),
            Some((item, _)) => {
                // What is being run, and the way back from it: as far from the start of the bar
                // as from its top and bottom.
                let field = search_key.clone();
                let size = ButtonSize::XSmall;
                let inset = (HEADER_H - size.height()) * 0.5;
                let back = Button::new(format!("{}:back", self.key), item.label.clone())
                    .icon(Builtin::ChevronLeft)
                    .variant(ButtonVariant::Secondary)
                    .size(size)
                    .on_press(move |s, a| {
                        get(s).back();
                        a.focus(field.clone());
                    })
                    .build(cx)
                    .label(format!("{}: {}", self.back_label, item.label))
                    .margin_start(inset - t.spacing.s3)
                    .enter(Transition::fade(quick(t)))
                    .exit(Transition::fade(quick(t)));
                header.child(back)
            }
        };
        header = header.child(search_input);
        if let Some((item, n)) = &asked
            && item.asks.len() > 1
        {
            header = header.child(
                text(format!("{} / {}", n + 1, item.asks.len()))
                    .font_size(t.text.xs.size)
                    .color(c.text_muted)
                    .shrink(0.0),
            );
        }

        let mut list = col()
            .key(list_key)
            .role(Role::ListBox)
            .w_full()
            .scroll_y()
            .pad(menu_inset(t))
            .hover_group();
        list = if shown.is_some() {
            list.h(self.max_height)
        } else {
            list.max_h(self.max_height)
        };

        if count == 0 && !free {
            list = list.child(
                row().w_full().pad(t.spacing.s5).center().child(
                    text(self.empty_text)
                        .font_size(t.text.sm.size)
                        .color(c.text_muted),
                ),
            );
        } else {
            let any_icon = filtered
                .iter()
                .any(|(_, items)| items.iter().any(|(_, it)| it.icon.is_some()));
            for (gi, (heading, items)) in filtered.into_iter().enumerate() {
                if gi > 0 {
                    list = list.child(Divider::horizontal().build(cx).margin_xy(0.0, 2.0));
                }
                if !heading.is_empty() {
                    list = list.child(OptionHeading::new(heading).lead_slot(any_icon).build(cx));
                }
                for (idx, item) in items {
                    let is_active = idx == active && !item.disabled;
                    let mut opt = OptionRow::new(row_key(&item.id), item.label)
                        .selected(is_active)
                        .highlighted(is_active)
                        .lead_slot(any_icon)
                        .in_menu(true)
                        .disabled(item.disabled);
                    if let Some(g) = item.icon {
                        opt = opt.icon(g);
                    }
                    if let Some(sc) = item.shortcut {
                        opt = opt.shortcut(sc);
                    }
                    list = list.child(walk.row(idx, opt.build(cx)));
                }
            }
        }

        let mut body = list;
        if let Some(shown) = shown {
            let mut pane = col().w(0.0).grow(1.0).h_full();
            if let Some((id, Some(content))) = shown {
                pane = pane.child(
                    col()
                        .key(format!("{}:preview:{id}", self.key))
                        .w_full()
                        .h_full()
                        .pad(t.spacing.s4)
                        .scroll_y()
                        .enter(Transition::fade(quick(t)))
                        .exit(Transition::fade(quick(t)))
                        .child(content),
                );
            }
            body = row()
                .w_full()
                .h(self.max_height)
                .child(col().w(0.0).grow(1.0).child(body))
                .child(Divider::vertical().build(cx))
                .child(pane);
        }
        if any_asks {
            let travel = self.model.travel;
            body = switch_in(
                format!("{}:page:{page}", self.key),
                travel,
                t,
                col().w_full().child(body),
            );
            if travel == Travel::Fade {
                // The list is there when the box opens.
                body = body.enter(Transition::fade(quick(t)));
            }
        }
        // The box is as tall as what is in it, and eases there as that changes.
        let body = eased_height(
            col()
                .key(format!("{}:body", self.key))
                .w_full()
                .clip()
                .child(body),
        );

        // The card holds its rows at the kit's one inset, so it rounds by the inset's frame.
        let mut card = card_frame(t, CardStyle::Raised, col()).radius(Inset::of(t).outer());
        if self.floating {
            card = card.border(1.0, overlay_border(t));
        }

        if asked.is_some() {
            // From the button that goes back too, Escape goes back and does not close the palette.
            card = card.on_key_with(move |s, a, ev: &KeyEvent| {
                let back = ev.key == "Escape" && ev.mods == Mods::default() && get(s).back();
                if back {
                    a.focus(search_key.clone());
                }
                back
            });
        }

        card.key(self.key)
            .role(Role::Group)
            .label("Command menu")
            .press_to_field()
            .w_full()
            .clip()
            .child(header)
            .child(Divider::horizontal().build(cx))
            .child(body)
    }

    fn field_key(&self) -> String {
        format!("{}:search", self.key)
    }
}

/// Modal `⌘K` [`CommandPalette`] dialog wrapping a [`Command`] box over a dimmed scrim.
pub struct CommandPalette<S> {
    key: Key,
    width: Option<f32>,
    command: Command<S>,
    on_dismiss: Option<Action<S>>,
}

impl<S: 'static> CommandPalette<S> {
    /// Creates a modal command palette dialog wrapping `command`.
    pub fn new(key: impl Into<Key>, command: Command<S>) -> CommandPalette<S> {
        CommandPalette {
            key: key.into(),
            width: None,
            command,
            on_dismiss: None,
        }
    }

    /// Sets the palette width in logical px (default `512.0`, or `720.0` with a
    /// [preview](Command::preview)).
    pub fn width(mut self, px: f32) -> Self {
        self.width = Some(px.max(280.0));
        self
    }

    /// Called when dismissed via Escape or outside click.
    pub fn on_dismiss(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_dismiss = Some(Rc::new(f));
        self
    }

    /// Builds `[scrim, palette_dialog]` overlays to append at the end of the root view.
    pub fn build(mut self, cx: &Cx) -> [El<S>; 2] {
        let t = cx.theme();
        let (w, h) = cx.size();
        let search_key = self.command.field_key();
        let wide = if self.command.preview.is_some() {
            720.0
        } else {
            512.0
        };
        self.command.floating = true;
        // With a full list it is in the middle of the window. A shorter one leaves the top, and
        // the field with it, where they are: only the bottom edge moves under the typing.
        let place = Placement::default().cross(Cross::Center).gap(0.0);
        let full = HEADER_H + self.command.max_height + 3.0; // its border and the line
        let top = ((h - full) * 0.5).round().max(place.margin);

        let dim = overlay()
            .key(format!("{}:scrim", self.key))
            .passive()
            .placement(Placement::default().margin(0.0))
            .size(w, h)
            .fill(scrim_for(cx))
            .enter(weft::motion::Transition::fade(weft::motion::Motion::ease(
                t.motion.normal,
            )))
            .exit(weft::motion::Transition::fade(weft::motion::Motion::ease(
                t.motion.fast,
            )));

        let mut panel = overlay()
            .key(self.key)
            .role(Role::Dialog)
            .label("Command palette")
            .modal()
            .anchor_rect(Rect::new(w * 0.5, top, 0.0, 0.0))
            .placement(place)
            .w(self.width.unwrap_or(wide))
            .max_w((w - 32.0).max(200.0))
            .radius(overlay_radius(t))
            .initial_focus(search_key)
            .enter(dialog_enter(t))
            .exit(dialog_exit(t))
            .child(self.command.build(cx));
        if let Some(d) = self.on_dismiss {
            panel = panel.on_dismiss_with(move |s, a| d(s, a));
        }
        [dim, panel]
    }
}
