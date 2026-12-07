//! Searchable [`Command`] box and `⌘K` [`CommandPalette`].

use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Cx, El, Key, KeyEvent, Placement, Popup, Role, col, el, icon, overlay,
    row, text, text_field,
};

use crate::containers::{Keybind, KeybindVariant};
use crate::look::{
    Action, Handler, dialog_enter, dialog_exit, held, hover, hover_selected, overlay_border,
    pressable, quick, scrim_for, selected_fill,
};

/// State for a [`Command`] box or [`CommandPalette`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CommandModel {
    query: String,
    active: usize,
    open: bool,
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

    /// Closes the palette and clears the search query.
    pub fn close(&mut self) {
        self.open = false;
        self.query.clear();
        self.active = 0;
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
        }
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
}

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

    /// Sets max scroll height of the results list in px.
    pub fn max_height(mut self, px: f32) -> Self {
        self.max_height = px.max(120.0);
        self
    }

    /// Called with the selected [`CommandItem::id`].
    pub fn on_select(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Builds the inline command box element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let get = self.get;
        let needle = self.model.query.trim().to_lowercase();

        let mut visible_ids: Vec<(String, bool)> = Vec::new();
        let mut filtered: Vec<(String, Vec<(usize, CommandItem)>)> = Vec::new();
        for g in self.groups {
            let mut items = Vec::new();
            for it in g.items {
                if it.matches(&needle) {
                    let idx = visible_ids.len();
                    visible_ids.push((it.id.clone(), it.disabled));
                    items.push((idx, it));
                }
            }
            if !items.is_empty() {
                filtered.push((g.heading, items));
            }
        }
        let count = visible_ids.len();
        let active = if count == 0 {
            0
        } else {
            self.model.active.min(count - 1)
        };

        let search_key = format!("{}:search", self.key);
        let list_key = format!("{}:list", self.key);
        let item_prefix = format!("{}:item:", self.key);
        let active_item_key = visible_ids
            .get(active)
            .filter(|(_, disabled)| !*disabled)
            .map(|(id, _)| format!("{item_prefix}{id}"));

        let focused = cx.focus_within(&search_key);
        let on_select = self.on_select.clone();
        let nav_ids = visible_ids.clone();
        let mut search_input = text_field(search_key)
            .role(Role::ComboBox)
            .label("Command search")
            .placeholder(&self.placeholder)
            .value(&self.model.query)
            .expanded(true)
            .has_popup(Popup::ListBox)
            .controls(list_key.clone())
            .focus_ring(weft::Color::TRANSPARENT)
            .grow(1.0)
            .h_full()
            .min_w(0.0)
            .font_size(crate::look::input_font_size(t))
            .color(c.text_strong)
            .on_change(move |s, _, v: &str| get(s).set_query(v))
            .on_key_with(move |s, a, ev: &KeyEvent| {
                let plain = !(ev.mods.ctrl || ev.mods.alt || ev.mods.cmd || ev.mods.shift);
                match ev.key.as_str() {
                    "ArrowDown" if plain => {
                        get(s).step(1, count);
                        if let Some((id, _)) = nav_ids.get(get(s).active()) {
                            a.scroll_into_view(format!("{item_prefix}{id}"));
                        }
                        true
                    }
                    "ArrowUp" if plain => {
                        get(s).step(-1, count);
                        if let Some((id, _)) = nav_ids.get(get(s).active()) {
                            a.scroll_into_view(format!("{item_prefix}{id}"));
                        }
                        true
                    }
                    "Home" if plain && count > 0 => {
                        get(s).active = 0;
                        if let Some((id, _)) = nav_ids.first() {
                            a.scroll_into_view(format!("{item_prefix}{id}"));
                        }
                        true
                    }
                    "End" if plain && count > 0 => {
                        get(s).active = count - 1;
                        if let Some((id, _)) = nav_ids.last() {
                            a.scroll_into_view(format!("{item_prefix}{id}"));
                        }
                        true
                    }
                    "Enter" => {
                        let idx = get(s).active();
                        if let Some((id, disabled)) = nav_ids.get(idx)
                            && !*disabled
                            && let Some(cb) = &on_select
                        {
                            cb(s, a, id.clone());
                            return true;
                        }
                        false
                    }
                    _ => false,
                }
            });
        if let Some(active_key) = active_item_key {
            search_input = search_input.active_descendant(active_key);
        }

        let header = row()
            .w_full()
            .h(40.0)
            .pad_xy(t.spacing.s3, 0.0)
            .gap(t.spacing.s2)
            .align(Align::Center)
            .child(icon(Builtin::Search).size(15.0).color(c.text_muted).el())
            .child(search_input);

        let mut list = col()
            .key(list_key)
            .role(Role::ListBox)
            .w_full()
            .max_h(self.max_height)
            .scroll_y()
            .pad(t.spacing.s1)
            .gap(t.spacing.s1);

        if filtered.is_empty() {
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
                    list = list.child(el().w_full().h(1.0).fill(c.line).margin_xy(0.0, 2.0));
                }
                if !heading.is_empty() {
                    list = list.child(
                        row().pad_xy(t.spacing.s2, t.spacing.s1).child(
                            text(heading)
                                .font_size(t.text.xs.size)
                                .weight(t.text.weight.medium)
                                .color(c.text_muted),
                        ),
                    );
                }
                for (idx, item) in items {
                    let is_active = idx == active && !item.disabled;
                    let mut opt = row()
                        .key(format!("{}:item:{}", self.key, item.id))
                        .role(Role::Option)
                        .label(item.label.clone())
                        .selected(is_active)
                        .w_full()
                        .h(34.0)
                        .pad_xy(t.spacing.s2, 0.0)
                        .gap(t.spacing.s2)
                        .align(Align::Center)
                        .radius(t.radii.small)
                        .fill(if is_active {
                            selected_fill(t)
                        } else {
                            weft::Color::TRANSPARENT
                        })
                        .hover_fill(if is_active {
                            hover_selected(t)
                        } else {
                            hover(t)
                        })
                        .pressed_fill(held(t))
                        .animate(quick(t));
                    if let Some(g) = item.icon {
                        opt = opt.child(
                            icon(g)
                                .size(15.0)
                                .color(if is_active {
                                    c.text_strong
                                } else {
                                    c.text_muted
                                })
                                .el()
                                .shrink(0.0),
                        );
                    } else if any_icon {
                        opt = opt.child(el().w(15.0).shrink(0.0));
                    }
                    opt = opt.child(
                        text(item.label)
                            .grow(1.0)
                            .font_size(t.text.sm.size)
                            .weight(if is_active {
                                t.text.weight.medium
                            } else {
                                t.text.weight.regular
                            })
                            .color(c.text_strong),
                    );
                    if let Some(sc) = item.shortcut {
                        opt = opt.child(Keybind::new(sc).variant(KeybindVariant::Inline).build(cx));
                    }
                    if let Some(cb) = &self.on_select
                        && !item.disabled
                    {
                        let cb = Rc::clone(cb);
                        let id = item.id;
                        opt = opt.on_press_with(move |s, a| cb(s, a, id.clone()));
                    }
                    list = list.child(pressable(t, opt, item.disabled));
                }
            }
        }

        let card_border = if focused {
            c.accent
        } else if self.floating {
            overlay_border(t)
        } else {
            c.line
        };

        col()
            .key(self.key)
            .role(Role::Group)
            .label("Command menu")
            .w_full()
            .fill(c.raised)
            .border(1.0, card_border)
            .radius(t.radii.large)
            .clip()
            .child(header)
            .child(el().w_full().h(1.0).fill(c.line))
            .child(list)
    }
}

/// Modal `⌘K` [`CommandPalette`] dialog wrapping a [`Command`] box over a dimmed scrim.
pub struct CommandPalette<S> {
    key: Key,
    width: f32,
    command: Command<S>,
    on_dismiss: Option<Action<S>>,
}

impl<S: 'static> CommandPalette<S> {
    /// Creates a modal command palette dialog wrapping `command`.
    pub fn new(key: impl Into<Key>, command: Command<S>) -> CommandPalette<S> {
        CommandPalette {
            key: key.into(),
            width: 512.0,
            command,
            on_dismiss: None,
        }
    }

    /// Sets the palette width in logical px (default `512.0`).
    pub fn width(mut self, px: f32) -> Self {
        self.width = px.max(280.0);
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
        let search_key = format!("{}:search", self.command.key);
        self.command.floating = true;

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
            .w(self.width)
            .max_w((w - 32.0).max(200.0))
            .radius(t.radii.large)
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
