//! Virtualized windowed [`CatalogPicker`] backed by [`weft::list`], with scopes, category tabs,
//! filter chips, multi-column fact rows, sticky group headers, an optional confirmation strip, and
//! a bottom action bar.

use std::collections::BTreeMap;
use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Color, Cx, El, Family, Justify, Key, KeyEvent, Role, col, icon, list, row,
    text, wrap_row,
};

use crate::button::{Button, ButtonSize, ButtonVariant};
use crate::card::{CardStyle, card_frame};
use crate::choice::Tone;
use crate::divider::Divider;
use crate::input_shell::InputSize;
use crate::look::{
    Handler, held, hover, hover_selected, pressable, quick, selected_fill, tone_ink,
};
use crate::search::fuzzy_match;
use crate::segment_track::{Segment, SegmentTrack};
use crate::tag::{Tag, TagSize};
use crate::text_input::TextInput;
use crate::typography::{Text, TextInk, TypeSize, TypeWeight};

/// Top-level scope pill for narrowing a [`CatalogPicker`] (for example workspace, user, global).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CatalogScope {
    /// Stable scope identifier.
    pub id: String,
    /// Display label.
    pub label: String,
    /// Optional leading vector icon.
    pub icon: Option<Builtin>,
}

impl CatalogScope {
    /// Creates a catalog scope with `id` and `label`.
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> CatalogScope {
        CatalogScope {
            id: id.into(),
            label: label.into(),
            icon: None,
        }
    }

    /// Sets an optional leading icon.
    pub fn icon(mut self, glyph: Builtin) -> Self {
        self.icon = Some(glyph);
        self
    }
}

/// Named section header grouping [`CatalogEntry`] rows inside a [`CatalogPicker`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CatalogGroup {
    /// Stable group identifier referenced by [`CatalogEntry::group`].
    pub id: String,
    /// Display heading for the group.
    pub label: String,
}

impl CatalogGroup {
    /// Creates a catalog group with `id` and `label`.
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> CatalogGroup {
        CatalogGroup {
            id: id.into(),
            label: label.into(),
        }
    }
}

/// One selectable item row inside a [`CatalogPicker`], carrying optional metadata facts and tags.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CatalogEntry {
    /// Unique entry identifier.
    pub id: String,
    /// Primary row title.
    pub title: String,
    /// Optional secondary subtitle or description.
    pub subtitle: Option<String>,
    /// Identifier of the [`CatalogGroup`] this entry belongs to.
    pub group: String,
    /// Optional [`CatalogScope`] identifier.
    pub scope: Option<String>,
    /// Optional category tab identifier.
    pub tab: Option<String>,
    /// Filterable capability or category tags.
    pub tags: Vec<String>,
    /// Multi-column `(label, value)` facts aligned on the right of the row.
    pub facts: Vec<(String, String)>,
    /// Optional leading vector icon.
    pub icon: Option<Builtin>,
    /// Optional semantic tone for the leading icon or accent badge.
    pub tone: Option<Tone>,
    /// Prevents selection when `true`.
    pub disabled: bool,
}

impl CatalogEntry {
    /// Creates an enabled catalog entry with `id`, `title`, and `group`.
    pub fn new(
        id: impl Into<String>,
        title: impl Into<String>,
        group: impl Into<String>,
    ) -> CatalogEntry {
        CatalogEntry {
            id: id.into(),
            title: title.into(),
            subtitle: None,
            group: group.into(),
            scope: None,
            tab: None,
            tags: Vec::new(),
            facts: Vec::new(),
            icon: None,
            tone: None,
            disabled: false,
        }
    }

    /// Sets secondary description text.
    pub fn subtitle(mut self, words: impl Into<String>) -> Self {
        self.subtitle = Some(words.into());
        self
    }

    /// Assigns the entry to a [`CatalogScope`] id.
    pub fn scope(mut self, id: impl Into<String>) -> Self {
        self.scope = Some(id.into());
        self
    }

    /// Assigns the entry to a tab id.
    pub fn tab(mut self, id: impl Into<String>) -> Self {
        self.tab = Some(id.into());
        self
    }

    /// Sets filterable tags on the entry.
    pub fn tags(mut self, tags: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.tags = tags.into_iter().map(Into::into).collect();
        self
    }

    /// Sets right-aligned multi-column `(label, value)` facts.
    pub fn facts(
        mut self,
        facts: impl IntoIterator<Item = (impl Into<String>, impl Into<String>)>,
    ) -> Self {
        self.facts = facts
            .into_iter()
            .map(|(k, v)| (k.into(), v.into()))
            .collect();
        self
    }

    /// Sets a leading vector icon.
    pub fn icon(mut self, glyph: Builtin) -> Self {
        self.icon = Some(glyph);
        self
    }

    /// Sets a semantic tone for the leading icon.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = Some(tone);
        self
    }

    /// Marks the entry disabled when `true`.
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }
}

/// Persistent filter, selection, keyboard focus, and confirm-strip state for [`CatalogPicker`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CatalogPickerModel {
    query: String,
    scope: Option<String>,
    tab: Option<String>,
    active_tags: Vec<String>,
    selected: Option<String>,
    focused_index: usize,
    confirming: Option<String>,
}

impl CatalogPickerModel {
    /// Creates an empty picker model with no active filters or selection.
    pub fn new() -> CatalogPickerModel {
        CatalogPickerModel::default()
    }

    /// Current search query.
    pub fn query(&self) -> &str {
        &self.query
    }

    /// Updates the search query and resets keyboard focus to the top match.
    pub fn set_query(&mut self, query: impl Into<String>) {
        self.query = query.into();
        self.focused_index = 0;
    }

    /// Active scope identifier (`None` means all scopes).
    pub fn scope(&self) -> Option<&str> {
        self.scope.as_deref()
    }

    /// Sets the active scope filter (`None` clears it).
    pub fn set_scope(&mut self, scope: Option<String>) {
        self.scope = scope;
        self.focused_index = 0;
    }

    /// Active tab identifier (`None` means first/all).
    pub fn tab(&self) -> Option<&str> {
        self.tab.as_deref()
    }

    /// Sets the active tab filter.
    pub fn set_tab(&mut self, tab: Option<String>) {
        self.tab = tab;
        self.focused_index = 0;
    }

    /// Currently toggled filter tags.
    pub fn active_tags(&self) -> &[String] {
        &self.active_tags
    }

    /// Toggles `tag` in or out of the active tag filter set.
    pub fn toggle_tag(&mut self, tag: &str) {
        if let Some(pos) = self.active_tags.iter().position(|t| t == tag) {
            self.active_tags.remove(pos);
        } else {
            self.active_tags.push(tag.to_string());
        }
        self.focused_index = 0;
    }

    /// Clears query, scope, tab, and active filter tags.
    pub fn clear_filters(&mut self) {
        self.query.clear();
        self.scope = None;
        self.tab = None;
        self.active_tags.clear();
        self.focused_index = 0;
    }

    /// Returns `true` when any query, scope, tab, or tag filter is active.
    pub fn has_filters(&self) -> bool {
        !self.query.trim().is_empty()
            || self.scope.is_some()
            || self.tab.is_some()
            || !self.active_tags.is_empty()
    }

    /// Currently selected entry identifier.
    pub fn selected(&self) -> Option<&str> {
        self.selected.as_deref()
    }

    /// Sets the selected entry identifier and clears any pending confirmation strip.
    pub fn select(&mut self, id: Option<String>) {
        self.selected = id;
        self.confirming = None;
    }

    /// Index of the keyboard-highlighted entry among filtered entries.
    pub fn focused_index(&self) -> usize {
        self.focused_index
    }

    /// Sets the keyboard-highlighted entry index.
    pub fn set_focused_index(&mut self, index: usize) {
        self.focused_index = index;
    }

    /// Entry identifier currently awaiting confirmation in the confirm strip, if any.
    pub fn confirming(&self) -> Option<&str> {
        self.confirming.as_deref()
    }

    /// Opens the inline confirmation strip for `id`.
    pub fn request_confirm(&mut self, id: impl Into<String>) {
        self.confirming = Some(id.into());
    }

    /// Dismisses the inline confirmation strip.
    pub fn cancel_confirm(&mut self) {
        self.confirming = None;
    }
}

/// Caller-supplied words for [`CatalogPicker`] (the kit carries no English copy of its own).
#[derive(Clone)]
pub struct CatalogPickerLabels {
    /// Accessible region label for the picker.
    pub name: String,
    /// Accessible label for the search field.
    pub search_label: String,
    /// Placeholder text inside the search field.
    pub search_placeholder: String,
    /// Label for the "all scopes" pill when scopes are present.
    pub all_scopes: String,
    /// Empty-state text when no entries match the active filters.
    pub empty: String,
    /// Prompt shown in the confirmation strip before applying a selection.
    pub confirm_prompt: String,
    /// Confirm button label inside the confirmation strip.
    pub confirm_action: String,
    /// Cancel button label inside the confirmation strip.
    pub cancel_action: String,
    /// Primary apply/open action button label in the bottom bar.
    pub primary_action: String,
    /// Reset-filters button label in the bottom bar.
    pub clear_filters: String,
    /// Formats the filtered item count shown in the bottom bar.
    pub count: Rc<dyn Fn(usize) -> String>,
}

impl Default for CatalogPickerLabels {
    fn default() -> CatalogPickerLabels {
        CatalogPickerLabels {
            name: String::new(),
            search_label: String::new(),
            search_placeholder: String::new(),
            all_scopes: String::new(),
            empty: String::new(),
            confirm_prompt: String::new(),
            confirm_action: String::new(),
            cancel_action: String::new(),
            primary_action: String::new(),
            clear_filters: String::new(),
            count: Rc::new(|n| n.to_string()),
        }
    }
}

/// Filters `entries` against `model`'s active scope, tab, tags, and search query.
pub fn filter_catalog_entries<'a>(
    entries: &'a [CatalogEntry],
    model: &CatalogPickerModel,
) -> Vec<&'a CatalogEntry> {
    let q = model.query.trim();
    entries
        .iter()
        .filter(|e| {
            if let Some(scope) = &model.scope
                && e.scope.as_deref() != Some(scope.as_str())
            {
                return false;
            }
            if let Some(tab) = &model.tab
                && e.tab.as_deref() != Some(tab.as_str())
            {
                return false;
            }
            if !model
                .active_tags
                .iter()
                .all(|need| e.tags.iter().any(|t| t == need))
            {
                return false;
            }
            if q.is_empty() {
                return true;
            }
            fuzzy_match(q, &e.title, false).is_some()
                || e.subtitle
                    .as_deref()
                    .is_some_and(|s| fuzzy_match(q, s, false).is_some())
                || e.tags.iter().any(|t| fuzzy_match(q, t, false).is_some())
                || e.facts.iter().any(|(k, v)| {
                    fuzzy_match(q, k, false).is_some() || fuzzy_match(q, v, false).is_some()
                })
        })
        .collect()
}

#[derive(Clone)]
enum DisplayRow {
    Header {
        id: String,
        label: String,
    },
    Entry {
        entry: CatalogEntry,
        entry_idx: usize,
    },
}

type ModelGetter<S> = fn(&mut S) -> &mut CatalogPickerModel;

/// Virtualized windowed picker backed by [`weft::list`] with scope pills, category tabs, filter
/// chips, sticky group headers, multi-column fact rows, confirmation strip, and action bar.
pub struct CatalogPicker<S> {
    key: Key,
    labels: CatalogPickerLabels,
    model: CatalogPickerModel,
    get: ModelGetter<S>,
    scopes: Vec<CatalogScope>,
    tabs: Vec<(String, String)>,
    filter_tags: Vec<String>,
    groups: Vec<CatalogGroup>,
    entries: Vec<CatalogEntry>,
    height: f32,
    require_confirm: bool,
    on_select: Option<Handler<S, String>>,
    on_confirm: Option<Handler<S, String>>,
}

impl<S: 'static> CatalogPicker<S> {
    /// Creates a catalog picker bound to `model` via `get`.
    pub fn new(
        key: impl Into<Key>,
        labels: CatalogPickerLabels,
        model: &CatalogPickerModel,
        get: ModelGetter<S>,
    ) -> CatalogPicker<S> {
        CatalogPicker {
            key: key.into(),
            labels,
            model: model.clone(),
            get,
            scopes: Vec::new(),
            tabs: Vec::new(),
            filter_tags: Vec::new(),
            groups: Vec::new(),
            entries: Vec::new(),
            height: 280.0,
            require_confirm: false,
            on_select: None,
            on_confirm: None,
        }
    }

    /// Sets top-level scope pills.
    pub fn scopes(mut self, scopes: impl IntoIterator<Item = CatalogScope>) -> Self {
        self.scopes = scopes.into_iter().collect();
        self
    }

    /// Sets category tabs as `(id, label)` pairs.
    pub fn tabs(
        mut self,
        tabs: impl IntoIterator<Item = (impl Into<String>, impl Into<String>)>,
    ) -> Self {
        self.tabs = tabs
            .into_iter()
            .map(|(id, lbl)| (id.into(), lbl.into()))
            .collect();
        self
    }

    /// Sets toggleable filter chip tags.
    pub fn filter_tags(mut self, tags: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.filter_tags = tags.into_iter().map(Into::into).collect();
        self
    }

    /// Sets ordered group definitions for section headers.
    pub fn groups(mut self, groups: impl IntoIterator<Item = CatalogGroup>) -> Self {
        self.groups = groups.into_iter().collect();
        self
    }

    /// Sets the catalog entries to filter and display.
    pub fn entries(mut self, entries: impl IntoIterator<Item = CatalogEntry>) -> Self {
        self.entries = entries.into_iter().collect();
        self
    }

    /// Sets the virtualized list viewport height in logical px (default `280.0`).
    pub fn height(mut self, px: f32) -> Self {
        if px.is_finite() {
            self.height = px.clamp(120.0, 720.0);
        }
        self
    }

    /// When `true`, choosing an item opens the inline confirm strip before calling `on_confirm`.
    pub fn require_confirm(mut self, on: bool) -> Self {
        self.require_confirm = on;
        self
    }

    /// Called when an entry is highlighted or selected.
    pub fn on_select(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Called when the user confirms or applies the chosen entry.
    pub fn on_confirm(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_confirm = Some(Rc::new(f));
        self
    }

    /// Builds the virtualized catalog picker element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key_str = self.key.as_str().to_string();
        let get = self.get;

        let filtered: Vec<CatalogEntry> = filter_catalog_entries(&self.entries, &self.model)
            .into_iter()
            .cloned()
            .collect();

        // Build grouped display rows in group order, preserving ungrouped entries at the end.
        let mut group_labels: BTreeMap<String, String> = BTreeMap::new();
        for g in &self.groups {
            group_labels.insert(g.id.clone(), g.label.clone());
        }
        let mut group_order: Vec<String> = self.groups.iter().map(|g| g.id.clone()).collect();
        for e in &filtered {
            if !group_order.contains(&e.group) {
                group_order.push(e.group.clone());
            }
        }

        let mut rows: Vec<DisplayRow> = Vec::new();
        let mut header_indices: Vec<usize> = Vec::new();
        let mut entry_ids: Vec<(String, bool)> = Vec::new();
        for gid in &group_order {
            let group_entries: Vec<&CatalogEntry> =
                filtered.iter().filter(|e| &e.group == gid).collect();
            if group_entries.is_empty() {
                continue;
            }
            if !gid.is_empty() {
                header_indices.push(rows.len());
                rows.push(DisplayRow::Header {
                    id: gid.clone(),
                    label: group_labels
                        .get(gid)
                        .cloned()
                        .unwrap_or_else(|| gid.clone()),
                });
            }
            for e in group_entries {
                let idx = entry_ids.len();
                entry_ids.push((e.id.clone(), e.disabled));
                rows.push(DisplayRow::Entry {
                    entry: e.clone(),
                    entry_idx: idx,
                });
            }
        }

        let total_matches = entry_ids.len();
        let focused_idx = if total_matches == 0 {
            0
        } else {
            self.model.focused_index.min(total_matches - 1)
        };

        let mut header_col = col()
            .w_full()
            .pad(t.spacing.s3)
            .gap(t.spacing.s2)
            .fill(c.sunken);

        // Scope pills + tabs row
        if !self.scopes.is_empty() || !self.tabs.is_empty() {
            let mut top_strip = wrap_row().w_full().align(Align::Center).gap(t.spacing.s2);
            if !self.scopes.is_empty() {
                let mut scope_row = wrap_row().align(Align::Center).gap(t.spacing.s1);
                let all_selected = self.model.scope.is_none();
                scope_row = scope_row.child(
                    Tag::new(self.labels.all_scopes.clone())
                        .key(format!("{key_str}:scope:all"))
                        .size(TagSize::Small)
                        .selected(all_selected)
                        .on_press(move |s, _| get(s).set_scope(None))
                        .build(cx),
                );
                for sc in &self.scopes {
                    let is_on = self.model.scope.as_deref() == Some(sc.id.as_str());
                    let sc_id = sc.id.clone();
                    let mut chip = Tag::new(sc.label.clone())
                        .key(format!("{key_str}:scope:{}", sc.id))
                        .size(TagSize::Small)
                        .selected(is_on)
                        .on_press(move |s, _| get(s).set_scope(Some(sc_id.clone())));
                    if let Some(g) = sc.icon {
                        chip = chip.icon(g);
                    }
                    scope_row = scope_row.child(chip.build(cx));
                }
                top_strip = top_strip.child(scope_row);
            }

            if !self.tabs.is_empty() {
                let active_tab_pos = self
                    .model
                    .tab
                    .as_deref()
                    .and_then(|id| self.tabs.iter().position(|(tid, _)| tid == id));
                let mut track =
                    SegmentTrack::new(format!("{key_str}:tabs"), self.labels.name.clone())
                        .role(Role::TabList)
                        .size(ButtonSize::Compact)
                        .equal(false)
                        .selected(active_tab_pos);
                for (_, lbl) in &self.tabs {
                    track = track.segment(Segment::new(lbl.clone()));
                }
                let tabs_owned = self.tabs.clone();
                let key_tab = key_str.clone();
                let built_tabs = track.build_with(cx, move |i, cell| {
                    let (tid, lbl) = &tabs_owned[i];
                    let tid_click = tid.clone();
                    let is_active = active_tab_pos == Some(i);
                    cell.key(format!("{key_tab}:tab:{tid}"))
                        .role(Role::Tab)
                        .label(lbl.clone())
                        .selected(is_active)
                        .focusable()
                        .on_press_with(move |s, _| {
                            let m = get(s);
                            if m.tab() == Some(tid_click.as_str()) {
                                m.set_tab(None);
                            } else {
                                m.set_tab(Some(tid_click.clone()));
                            }
                        })
                });
                top_strip = top_strip.child(built_tabs);
            }

            header_col = header_col.child(top_strip);
        }

        // Search bar
        let search = TextInput::new(
            format!("{key_str}:search"),
            self.labels.search_label.clone(),
            self.model.query.clone(),
        )
        .size(InputSize::Small)
        .leading_icon(Builtin::Search)
        .placeholder(self.labels.search_placeholder.clone())
        .clearable(true)
        .on_change(move |s, _, val| get(s).set_query(val))
        .build(cx);
        header_col = header_col.child(search);

        // Filter tag chips
        if !self.filter_tags.is_empty() {
            let mut chips = wrap_row().w_full().align(Align::Center).gap(t.spacing.s1);
            for tag in &self.filter_tags {
                let on = self.model.active_tags.iter().any(|a| a == tag);
                let tag_c = tag.clone();
                chips = chips.child(
                    Tag::new(tag.clone())
                        .key(format!("{key_str}:tag:{tag}"))
                        .size(TagSize::Small)
                        .selected(on)
                        .on_press(move |s, _| get(s).toggle_tag(&tag_c))
                        .build(cx),
                );
            }
            header_col = header_col.child(chips);
        }

        // Virtualized list body
        let body: El<S> = if rows.is_empty() {
            row().w_full().h(self.height.min(120.0)).center().child(
                Text::new(self.labels.empty.clone())
                    .size(TypeSize::Xs)
                    .ink(TextInk::Muted)
                    .build(cx),
            )
        } else {
            let rows_rc = Rc::new(rows);
            let rows_key = Rc::clone(&rows_rc);
            let rows_est = Rc::clone(&rows_rc);
            let rows_view = Rc::clone(&rows_rc);
            let key_row_k = key_str.clone();
            let selected_id = self.model.selected.clone();
            let on_select = self.on_select.clone();
            let on_confirm = self.on_confirm.clone();
            let require_confirm = self.require_confirm;

            let mut vlist = list(
                format!("{key_str}:list"),
                rows_rc.len(),
                move |i| match &rows_key[i] {
                    DisplayRow::Header { id, .. } => format!("{key_row_k}:grp:{id}"),
                    DisplayRow::Entry { entry, .. } => format!("{key_row_k}:item:{}", entry.id),
                },
                move |_s: &S, cx: &Cx, i| {
                    let t = cx.theme();
                    let c = &t.colors;
                    match &rows_view[i] {
                        DisplayRow::Header { label, .. } => row()
                            .w_full()
                            .h(t.spacing.s5 + t.spacing.s1 * 0.5)
                            .pad_xy(t.spacing.s3, 0.0)
                            .align(Align::Center)
                            .fill(c.sunken)
                            .child(
                                Text::new(label.clone())
                                    .size(TypeSize::Xs)
                                    .weight(TypeWeight::Semibold)
                                    .ink(TextInk::Muted)
                                    .build(cx),
                            ),
                        DisplayRow::Entry { entry, entry_idx } => {
                            let is_sel = selected_id.as_deref() == Some(entry.id.as_str());
                            let is_lit = is_sel || *entry_idx == focused_idx;
                            let mut lead =
                                col().grow(1.0).min_w(0.0).gap(t.spacing.s1 * 0.5).child(
                                    row()
                                        .align(Align::Center)
                                        .gap((t.spacing.s1 + t.spacing.s2) * 0.5)
                                        .child(
                                            Text::new(entry.title.clone())
                                                .size(TypeSize::Sm)
                                                .weight(if is_sel {
                                                    TypeWeight::Semibold
                                                } else {
                                                    TypeWeight::Medium
                                                })
                                                .ink(TextInk::Strong)
                                                .wrap(false)
                                                .build(cx),
                                        ),
                                );
                            if let Some(sub) = &entry.subtitle {
                                lead = lead.child(
                                    Text::new(sub.clone())
                                        .size(TypeSize::Xs)
                                        .ink(TextInk::Muted)
                                        .wrap(false)
                                        .build(cx),
                                );
                            }

                            let mut facts_row =
                                row().align(Align::Center).gap(t.spacing.s3).shrink(0.0);
                            for (fk, fv) in &entry.facts {
                                facts_row = facts_row.child(
                                    col()
                                        .align(Align::End)
                                        .gap(t.spacing.s1 * 0.25)
                                        .child(
                                            text(fv.clone())
                                                .family(Family::Mono)
                                                .tabular_nums()
                                                .font_size(t.text.xs.size)
                                                .weight(t.text.weight.medium)
                                                .color(c.text_strong),
                                        )
                                        .child(
                                            text(fk.clone())
                                                .font_size(t.text.xs.size)
                                                .color(c.text_muted),
                                        ),
                                );
                            }

                            let fill = if is_lit {
                                selected_fill(t)
                            } else {
                                Color::TRANSPARENT
                            };
                            let h_fill = if is_lit { hover_selected(t) } else { hover(t) };

                            let mut r = row()
                                .role(Role::Option)
                                .label(entry.title.clone())
                                .selected(is_sel)
                                .w_full()
                                .min_h(t.spacing.s7 - t.spacing.s1)
                                .pad_xy(t.spacing.s3, (t.spacing.s1 + t.spacing.s2) * 0.5)
                                .gap((t.spacing.s2 + t.spacing.s3) * 0.5)
                                .align(Align::Center)
                                .fill(fill)
                                .hover_fill(h_fill)
                                .pressed_fill(held(t))
                                .animate(quick(t));

                            if let Some(g) = entry.icon {
                                let g_col =
                                    entry.tone.map_or(c.text_muted, |tone| tone_ink(t, tone));
                                r = r.child(icon(g).size(15.0).color(g_col).el().shrink(0.0));
                            }

                            r = r.child(lead).child(facts_row);
                            if is_sel {
                                r = r.child(
                                    icon(Builtin::Check)
                                        .size(14.0)
                                        .color(tone_ink(t, Tone::Accent))
                                        .el()
                                        .shrink(0.0),
                                );
                            }

                            if !entry.disabled {
                                let eid = entry.id.clone();
                                let idx = *entry_idx;
                                let cb_sel = on_select.clone();
                                let cb_conf = on_confirm.clone();
                                r = pressable(
                                    t,
                                    r.on_press_with(move |s, a| {
                                        let m = get(s);
                                        m.set_focused_index(idx);
                                        if require_confirm {
                                            m.request_confirm(eid.clone());
                                        } else {
                                            m.select(Some(eid.clone()));
                                            if let Some(cb) = &cb_conf {
                                                cb(s, a, eid.clone());
                                            }
                                        }
                                        if let Some(cb) = &cb_sel {
                                            cb(s, a, eid.clone());
                                        }
                                    }),
                                    false,
                                );
                            } else {
                                r = r.opacity(0.5);
                            }
                            r
                        }
                    }
                },
            )
            .estimate(move |i| match rows_est[i] {
                DisplayRow::Header { .. } => 26.0,
                DisplayRow::Entry { .. } => 46.0,
            })
            .w_full()
            .h(self.height)
            .scroll_y();

            if !header_indices.is_empty() {
                let hdrs = Rc::new(header_indices);
                let count = hdrs.len();
                vlist = vlist.sticky_header_rows(count, move |k| hdrs[k]);
            }
            vlist
        };

        // Optional confirmation strip
        let confirm_strip = self.model.confirming.clone().map(|pending_id| {
            let pending_title = self
                .entries
                .iter()
                .find(|e| e.id == pending_id)
                .map_or_else(|| pending_id.clone(), |e| e.title.clone());
            let pid_ok = pending_id.clone();
            let cb_confirm = self.on_confirm.clone();
            let confirm_btn = Button::new(
                format!("{key_str}:confirm"),
                self.labels.confirm_action.clone(),
            )
            .variant(ButtonVariant::Primary)
            .size(ButtonSize::XSmall)
            .on_press(move |s, a| {
                get(s).select(Some(pid_ok.clone()));
                if let Some(cb) = &cb_confirm {
                    cb(s, a, pid_ok.clone());
                }
            })
            .build(cx);

            let cancel_btn = Button::new(
                format!("{key_str}:cancel"),
                self.labels.cancel_action.clone(),
            )
            .variant(ButtonVariant::Ghost)
            .size(ButtonSize::XSmall)
            .on_press(move |s, _| get(s).cancel_confirm())
            .build(cx);

            card_frame(
                t,
                CardStyle::Tone(Tone::Warning),
                row()
                    .w_full()
                    .pad_xy(t.spacing.s3, (t.spacing.s1 + t.spacing.s2) * 0.5)
                    .gap(t.spacing.s2)
                    .align(Align::Center)
                    .child(
                        Text::new(format!("{} {}", self.labels.confirm_prompt, pending_title))
                            .size(TypeSize::Xs)
                            .weight(TypeWeight::Medium)
                            .ink(TextInk::Strong)
                            .build(cx)
                            .grow(1.0),
                    )
                    .child(cancel_btn)
                    .child(confirm_btn),
            )
            .key(format!("{key_str}:confirm-strip"))
        });

        // Bottom action bar
        let mut footer = row()
            .w_full()
            .pad_xy(t.spacing.s3, t.spacing.s2)
            .gap(t.spacing.s2)
            .align(Align::Center)
            .justify(Justify::SpaceBetween)
            .fill(c.sunken)
            .child(
                Text::new((self.labels.count)(total_matches))
                    .size(TypeSize::Xs)
                    .ink(TextInk::Muted)
                    .build(cx),
            );

        let mut right_actions = row().align(Align::Center).gap(t.spacing.s2);
        if self.model.has_filters() {
            right_actions = right_actions.child(
                Button::new(
                    format!("{key_str}:clear"),
                    self.labels.clear_filters.clone(),
                )
                .variant(ButtonVariant::Ghost)
                .size(ButtonSize::XSmall)
                .on_press(move |s, _| get(s).clear_filters())
                .build(cx),
            );
        }

        let target_id = self
            .model
            .selected
            .clone()
            .or_else(|| entry_ids.get(focused_idx).map(|(id, _)| id.clone()));
        let can_apply = target_id.is_some();
        let cb_apply = self.on_confirm.clone();
        let req_conf = self.require_confirm;
        let mut apply_btn = Button::new(
            format!("{key_str}:apply"),
            self.labels.primary_action.clone(),
        )
        .variant(ButtonVariant::Primary)
        .size(ButtonSize::XSmall)
        .disabled(!can_apply);
        if let Some(tid) = target_id {
            apply_btn = apply_btn.on_press(move |s, a| {
                let m = get(s);
                if req_conf && m.confirming() != Some(tid.as_str()) {
                    m.request_confirm(tid.clone());
                } else {
                    m.select(Some(tid.clone()));
                    if let Some(cb) = &cb_apply {
                        cb(s, a, tid.clone());
                    }
                }
            });
        }
        right_actions = right_actions.child(apply_btn.build(cx));
        footer = footer.child(right_actions);

        // Keyboard navigation wrapper
        let nav_entries = Rc::new(entry_ids);
        let cb_key_sel = self.on_select;
        let cb_key_conf = self.on_confirm;
        let key_req_conf = self.require_confirm;

        let mut root_col = col()
            .w_full()
            .clip()
            .child(header_col)
            .child(Divider::horizontal().build(cx))
            .child(body);
        if let Some(strip) = confirm_strip {
            root_col = root_col.child(Divider::horizontal().build(cx)).child(
                row()
                    .w_full()
                    .pad_xy(t.spacing.s2, (t.spacing.s1 + t.spacing.s2) * 0.5)
                    .child(strip),
            );
        }
        root_col = root_col
            .child(Divider::horizontal().build(cx))
            .child(footer);

        card_frame(t, CardStyle::Panel, root_col)
            .key(self.key)
            .role(Role::Region)
            .label(self.labels.name)
            .focusable()
            .on_key_with(move |s, a, ev: &KeyEvent| {
                let n = nav_entries.len();
                match ev.key.as_str() {
                    "ArrowDown" if n > 0 => {
                        let m = get(s);
                        let mut next = (m.focused_index() + 1) % n;
                        for _ in 0..n {
                            if !nav_entries[next].1 {
                                break;
                            }
                            next = (next + 1) % n;
                        }
                        m.set_focused_index(next);
                        true
                    }
                    "ArrowUp" if n > 0 => {
                        let m = get(s);
                        let mut prev = if m.focused_index() == 0 {
                            n - 1
                        } else {
                            m.focused_index() - 1
                        };
                        for _ in 0..n {
                            if !nav_entries[prev].1 {
                                break;
                            }
                            prev = if prev == 0 { n - 1 } else { prev - 1 };
                        }
                        m.set_focused_index(prev);
                        true
                    }
                    "Home" if n > 0 => {
                        get(s).set_focused_index(0);
                        true
                    }
                    "End" if n > 0 => {
                        get(s).set_focused_index(n - 1);
                        true
                    }
                    "Enter" if n > 0 => {
                        let idx = get(s).focused_index().min(n - 1);
                        let (ref id, disabled) = nav_entries[idx];
                        if !disabled {
                            let id = id.clone();
                            let m = get(s);
                            if key_req_conf && m.confirming() != Some(id.as_str()) {
                                m.request_confirm(id.clone());
                            } else {
                                m.select(Some(id.clone()));
                                if let Some(cb) = &cb_key_conf {
                                    cb(s, a, id.clone());
                                }
                            }
                            if let Some(cb) = &cb_key_sel {
                                cb(s, a, id);
                            }
                            return true;
                        }
                        false
                    }
                    "Escape" => {
                        let m = get(s);
                        let had = m.confirming().is_some();
                        m.cancel_confirm();
                        had
                    }
                    _ => false,
                }
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filter_catalog_entries_respects_scope_tab_tags_and_query() {
        let entries = vec![
            CatalogEntry::new("m1", "Fast Planner", "models")
                .scope("workspace")
                .tab("chat")
                .tags(["fast", "tools"]),
            CatalogEntry::new("m2", "Deep Reasoner", "models")
                .scope("global")
                .tab("chat")
                .tags(["reasoning"]),
            CatalogEntry::new("t1", "Code Search", "tools")
                .scope("workspace")
                .tab("tools")
                .tags(["fast"]),
        ];
        let mut model = CatalogPickerModel::new();
        assert_eq!(filter_catalog_entries(&entries, &model).len(), 3);

        model.set_scope(Some("workspace".into()));
        assert_eq!(filter_catalog_entries(&entries, &model).len(), 2);

        model.toggle_tag("tools");
        let matched = filter_catalog_entries(&entries, &model);
        assert_eq!(matched.len(), 1);
        assert_eq!(matched[0].id, "m1");

        model.clear_filters();
        model.set_query("deep");
        let matched = filter_catalog_entries(&entries, &model);
        assert_eq!(matched.len(), 1);
        assert_eq!(matched[0].id, "m2");
    }
}
