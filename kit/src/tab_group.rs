//! Color-coded collapsible [`TabGroups`] strip for browser and IDE workspaces.

use std::rc::Rc;

use weft::{Act, Align, Builtin, Color, Cx, El, Key, Role, col, el, icon, row, text};

use crate::button::{ButtonSize, IconButton};
use crate::choice::Tone;
use crate::divider::Divider;
use crate::look::{
    Handler, Inset, disclosure_chevron, expand_along, held, hover, pressable, quick, reveal_slip,
    selection_mark, tone_color, tone_ink,
};

/// How high the head of a tab is, in px.
const TAB_H: f32 = 28.0;

/// One tab inside a [`TabGroups`] strip.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GroupedTab {
    /// Stable tab identifier.
    pub id: String,
    /// Tab title text.
    pub label: String,
    /// Optional color-coded group id (`None` renders as an ungrouped tab).
    pub group: Option<String>,
    /// Optional leading vector icon.
    pub icon: Option<Builtin>,
}

impl GroupedTab {
    /// Creates a tab optionally belonging to `group`.
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> GroupedTab {
        GroupedTab {
            id: id.into(),
            label: label.into(),
            group: None,
            icon: None,
        }
    }

    /// Assigns this tab to a [`TabGroupSpec`] by `group_id`.
    pub fn group(mut self, group_id: impl Into<String>) -> Self {
        self.group = Some(group_id.into());
        self
    }

    /// Sets an optional leading vector icon.
    pub fn icon(mut self, glyph: Builtin) -> Self {
        self.icon = Some(glyph);
        self
    }
}

/// Definition of a collapsible color-coded tab group.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TabGroupSpec {
    /// Stable group identifier.
    pub id: String,
    /// Short pill label (e.g. `"Core"`, `"Docs"`).
    pub label: String,
    /// Semantic color tone for the group pill and underline.
    pub tone: Tone,
    /// Whether the group's tabs are collapsed into the pill.
    pub collapsed: bool,
}

impl TabGroupSpec {
    /// Creates a tab group definition.
    pub fn new(
        id: impl Into<String>,
        label: impl Into<String>,
        tone: Tone,
        collapsed: bool,
    ) -> TabGroupSpec {
        TabGroupSpec {
            id: id.into(),
            label: label.into(),
            tone,
            collapsed,
        }
    }
}

/// A horizontal tab strip supporting color-coded collapsible tab groups alongside ungrouped tabs.
pub struct TabGroups<S> {
    key: Key,
    groups: Vec<TabGroupSpec>,
    tabs: Vec<GroupedTab>,
    active: String,
    on_select: Option<Handler<S, String>>,
    on_toggle_group: Option<Handler<S, String>>,
    on_close: Option<Handler<S, String>>,
}

impl<S: 'static> TabGroups<S> {
    /// Creates a grouped tab strip.
    pub fn new(
        key: impl Into<Key>,
        groups: impl IntoIterator<Item = TabGroupSpec>,
        tabs: impl IntoIterator<Item = GroupedTab>,
        active: impl Into<String>,
    ) -> TabGroups<S> {
        TabGroups {
            key: key.into(),
            groups: groups.into_iter().collect(),
            tabs: tabs.into_iter().collect(),
            active: active.into(),
            on_select: None,
            on_toggle_group: None,
            on_close: None,
        }
    }

    /// Called with the selected tab `id`.
    pub fn on_select(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Called with a group's `id` when its header is clicked to collapse or expand.
    pub fn on_toggle_group(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_toggle_group = Some(Rc::new(f));
        self
    }

    /// Called with a tab's `id` when its close (`×`) button is pressed.
    pub fn on_close(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_close = Some(Rc::new(f));
        self
    }

    /// Builds the grouped tab strip element.
    ///
    /// A group is its header followed by all its tabs, gap-free, over one continuous line in
    /// the group's tone; the active tab's mark sits on that line.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let mut strip = row()
            .w_full()
            .align(Align::End)
            .gap(4.0)
            .hover_group()
            .scroll_x()
            .hide_bar_x();

        let mut emitted_groups: Vec<&str> = Vec::new();

        for tab in &self.tabs {
            let Some(spec) = tab
                .group
                .as_ref()
                .and_then(|gid| self.groups.iter().find(|g| &g.id == gid))
            else {
                strip = strip.child(self.tab_item(cx, tab, None));
                continue;
            };
            if emitted_groups.contains(&spec.id.as_str()) {
                continue;
            }
            emitted_groups.push(&spec.id);
            let members = self
                .tabs
                .iter()
                .filter(|t| t.group.as_deref() == Some(spec.id.as_str()));
            let gcolor = tone_color(t, spec.tone);
            // The group folds along the strip: its block eases to its new width (what follows
            // moves with it, the line under it stretches with it) and its tabs fade out where
            // they were as it closes over them, or are uncovered as it opens.
            let block = row()
                .key(format!("{}:g:{}", self.key, spec.id))
                .shrink(0.0)
                .align(Align::End)
                // The group's line is a hairline under the whole group, lighter and thinner
                // than the active tab's mark, which stands out on it.
                .child(
                    el().absolute()
                        .left(0.0)
                        .right(0.0)
                        .bottom(0.0)
                        .h(1.0)
                        .fill(gcolor.with_alpha(0.45)),
                )
                .child(self.group_header(cx, spec, members.clone().count()));
            let tabs = (!spec.collapsed).then(|| {
                members.fold(
                    row()
                        .key(format!("{}:g:{}:tabs", self.key, spec.id))
                        .shrink(0.0)
                        .align(Align::End),
                    |tabs, m| tabs.child(self.tab_item(cx, m, Some(gcolor))),
                )
            });
            strip = strip.child(expand_along(block, tabs, t));
        }

        col()
            .key(self.key)
            .role(Role::TabList)
            .w_full()
            .gap(0.0)
            .child(strip)
            .child(Divider::horizontal().build(cx))
    }

    /// The ghost header of a group: chevron and label in the group's ink.
    fn group_header(&self, cx: &Cx, spec: &TabGroupSpec, count: usize) -> El<S> {
        let t = cx.theme();
        let ink = tone_ink(t, spec.tone);
        let label_txt = if spec.collapsed {
            format!("{} ({count})", spec.label)
        } else {
            spec.label.clone()
        };
        let head = row()
            .key(format!("{}:grp:{}", self.key, spec.id))
            .h(28.0)
            .align(Align::Center)
            .gap(4.0)
            .pad_xy(8.0, 0.0)
            .child(disclosure_chevron(!spec.collapsed, 12.0, ink))
            .child(
                text(label_txt)
                    .font_size(t.text.sm.size)
                    .weight(t.text.weight.semibold)
                    .color(ink),
            );
        // It folds the group only when the app takes the press; otherwise it is a label.
        let head = match &self.on_toggle_group {
            Some(on_tg) => {
                let f = Rc::clone(on_tg);
                let id = spec.id.clone();
                let head = head
                    .role(Role::Button)
                    .label(format!("Toggle group {}", spec.label))
                    .expanded(!spec.collapsed)
                    .radius(t.radii.small)
                    .hover_fill(hover(t))
                    .pressed_fill(held(t))
                    .animate(quick(t))
                    .on_press_with(move |s, a| f(s, a, id.clone()));
                pressable(t, head, false)
            }
            None => head,
        };
        col().shrink(0.0).child(head).child(el().h(6.0))
    }

    /// One tab: an underline-style head over the room of the strip's one mark, which is drawn
    /// on the group's line under the active tab and slides there from the tab it left.
    fn tab_item(&self, cx: &Cx, tab: &GroupedTab, group_color: Option<Color>) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let is_active = tab.id == self.active;
        let ink = if is_active {
            c.text_strong
        } else {
            c.text_muted
        };
        // The × sits as far from the end of the tab as from its top and bottom, and the tab's
        // corners go round it.
        let nest = Inset {
            gap: (TAB_H - ButtonSize::XSmall.height()) * 0.5,
            radius: t.radii.small,
        };
        let closes = self.on_close.is_some();
        let mut head = row()
            .h(TAB_H)
            .align(Align::Center)
            .gap(6.0)
            .pad_edges(weft::Edges {
                top: 0.0,
                right: if closes { nest.gap } else { 10.0 },
                bottom: 0.0,
                left: 10.0,
            })
            .margin_edges(weft::Edges {
                top: 0.0,
                right: 0.0,
                bottom: 4.0,
                left: 0.0,
            })
            .radius(if closes { nest.outer() } else { t.radii.small })
            .hover_fill(if is_active {
                Color::TRANSPARENT
            } else {
                hover(t)
            })
            .pressed_fill(held(t))
            .animate(quick(t));
        if let Some(g) = tab.icon {
            head = head.child(icon(g).size(13.0).color(ink).el());
        }
        head = head.child(
            text(tab.label.clone())
                .font_size(t.text.sm.size)
                .weight(if is_active {
                    t.text.weight.semibold
                } else {
                    t.text.weight.medium
                })
                .color(ink),
        );

        if let Some(on_close) = &self.on_close {
            let f = Rc::clone(on_close);
            let id = tab.id.clone();
            head = head.child(
                IconButton::new(
                    format!("{}:x:{}", self.key, tab.id),
                    format!("Close {}", tab.label),
                    Builtin::Close,
                )
                .size(ButtonSize::XSmall)
                .tone(Tone::Neutral)
                .on_press(move |s, a| f(s, a, id.clone()))
                .build(cx),
            );
        }

        let mut item = col()
            .key(format!("{}:t:{}", self.key, tab.id))
            .role(Role::Tab)
            .label(tab.label.clone())
            .selected(is_active)
            .shrink(0.0)
            // A tab of a group comes in with the group's fold; one on its own slips in.
            .enter(if group_color.is_some() {
                weft::motion::Transition::fade(quick(t))
            } else {
                reveal_slip(-3.0)
            })
            .child(head)
            .child(if is_active {
                selection_mark(
                    format!("{}:mark", self.key),
                    el().key(format!("{}:bar:{}", self.key, tab.id))
                        .w_full()
                        .h(2.0)
                        .radius(t.radii.pill)
                        .fill(group_color.unwrap_or(c.accent)),
                )
            } else {
                el().h(2.0)
            });
        if let Some(on_sel) = &self.on_select {
            let f = Rc::clone(on_sel);
            let id = tab.id.clone();
            item = item.on_press_with(move |s, a| f(s, a, id.clone()));
        }
        pressable(t, item, false)
    }
}
