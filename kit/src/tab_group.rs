//! Color-coded collapsible [`TabGroups`] strip for browser and IDE workspaces.

use std::rc::Rc;

use weft::{Act, Align, Builtin, Color, Cx, El, Key, Role, col, el, icon, row, text};

use crate::choice::Tone;
use crate::look::{
    Handler, held, hover, pressable, quick, reveal_slip, selected_fill, slip_spring, tone_color,
    tone_ink, tone_tint,
};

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

    /// Called with a group's `id` when its colored header pill is clicked to collapse or expand.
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
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let mut strip = row()
            .w_full()
            .align(Align::End)
            .gap(4.0)
            .scroll_x()
            .hide_bar_x();

        let mut emitted_groups: Vec<String> = Vec::new();

        for tab in &self.tabs {
            if let Some(ref gid) = tab.group
                && let Some(spec) = self.groups.iter().find(|g| &g.id == gid)
            {
                if !emitted_groups.contains(gid) {
                    emitted_groups.push(gid.clone());
                    let count = self
                        .tabs
                        .iter()
                        .filter(|t| t.group.as_deref() == Some(gid.as_str()))
                        .count();
                    let gcolor = tone_color(t, spec.tone);
                    let gink = tone_ink(t, spec.tone);
                    let label_txt = if spec.collapsed {
                        format!("{} ({count})", spec.label)
                    } else {
                        spec.label.clone()
                    };
                    let mut gpill = row()
                        .key(format!("{}:grp:{}", self.key, spec.id))
                        .role(Role::Button)
                        .label(format!("Toggle group {}", spec.label))
                        .expanded(!spec.collapsed)
                        .h(28.0)
                        .shrink(0.0)
                        .align(Align::Center)
                        .gap(5.0)
                        .pad_xy(8.0, 0.0)
                        .margin_edges(weft::Edges {
                            top: 0.0,
                            right: 0.0,
                            bottom: 4.0,
                            left: 0.0,
                        })
                        .radius(t.radii.small)
                        .fill(tone_tint(t, spec.tone))
                        .hover_fill(gcolor.with_alpha(if t.scheme.is_dark() { 0.26 } else { 0.16 }))
                        .pressed_scale(crate::look::PRESS_SCALE)
                        .animate(quick(t))
                        .child(el().size(6.0, 6.0).radius(3.0).fill(gcolor))
                        .child(
                            text(label_txt)
                                .font_size(11.5)
                                .weight(t.text.weight.semibold)
                                .color(gink),
                        )
                        .child(
                            icon(Builtin::ChevronRight)
                                .size(11.0)
                                .color(gink)
                                .el()
                                .key(format!("{}:grp:{}:chev", self.key, spec.id))
                                .rotate(if spec.collapsed { 0.0 } else { 90.0 })
                                .animate(slip_spring()),
                        );
                    if let Some(ref on_tg) = self.on_toggle_group {
                        let f = Rc::clone(on_tg);
                        let id = spec.id.clone();
                        gpill = gpill.on_press_with(move |s, a| f(s, a, id.clone()));
                    }
                    let gpill_wrap = col()
                        .shrink(0.0)
                        .child(pressable(t, gpill, false).focus_ring(Color::TRANSPARENT))
                        .child(
                            el().w_full()
                                .h(2.0)
                                .radius(1.0)
                                .fill(if spec.collapsed {
                                    Color::TRANSPARENT
                                } else {
                                    gcolor.with_alpha(0.55)
                                })
                                .animate(slip_spring()),
                        );
                    strip = strip.child(gpill_wrap);
                }
                if spec.collapsed {
                    continue;
                }
            }

            let is_active = tab.id == self.active;
            let group_color = tab
                .group
                .as_ref()
                .and_then(|gid| self.groups.iter().find(|g| &g.id == gid))
                .map(|g| tone_color(t, g.tone));
            let indicator = if is_active {
                group_color.unwrap_or(c.accent)
            } else if let Some(gc) = group_color {
                gc.with_alpha(0.4)
            } else {
                Color::TRANSPARENT
            };

            let mut head = row()
                .h(28.0)
                .align(Align::Center)
                .gap(6.0)
                .pad_edges(weft::Edges {
                    top: 0.0,
                    right: if self.on_close.is_some() { 6.0 } else { 10.0 },
                    bottom: 0.0,
                    left: 10.0,
                })
                .margin_edges(weft::Edges {
                    top: 0.0,
                    right: 0.0,
                    bottom: 4.0,
                    left: 0.0,
                })
                .radius(t.radii.small)
                .fill(if is_active {
                    selected_fill(t)
                } else {
                    Color::TRANSPARENT
                })
                .hover_fill(if is_active {
                    crate::look::hover_selected(t)
                } else {
                    hover(t)
                })
                .pressed_fill(held(t))
                .animate(quick(t));
            if let Some(g) = tab.icon {
                head = head.child(
                    icon(g)
                        .size(13.0)
                        .color(if is_active {
                            c.text_strong
                        } else {
                            c.text_muted
                        })
                        .el(),
                );
            }
            head = head.child(
                text(tab.label.clone())
                    .font_size(t.text.sm.size)
                    .weight(if is_active {
                        t.text.weight.semibold
                    } else {
                        t.text.weight.medium
                    })
                    .color(if is_active {
                        c.text_strong
                    } else {
                        c.text_muted
                    }),
            );

            if let Some(ref on_close) = self.on_close {
                let f = Rc::clone(on_close);
                let id = tab.id.clone();
                head = head.child(
                    pressable(
                        t,
                        el().key(format!("{}:x:{}", self.key, tab.id))
                            .role(Role::Button)
                            .pressed_scale(crate::look::PRESS_SCALE)
                            .label(format!("Close {}", tab.label))
                            .size(16.0, 16.0)
                            .shrink(0.0)
                            .center()
                            .radius(4.0)
                            .hover_fill(hover(t))
                            .child(icon(Builtin::Close).size(10.0).color(c.text_muted).el())
                            .on_press_with(move |s, a| f(s, a, id.clone())),
                        false,
                    )
                    .focus_ring(Color::TRANSPARENT),
                );
            }

            let mut item = col()
                .key(format!("{}:t:{}", self.key, tab.id))
                .role(Role::Tab)
                .label(tab.label.clone())
                .selected(is_active)
                .shrink(0.0)
                .enter(reveal_slip(-3.0))
                .child(head)
                .child(
                    el().key(format!("{}:bar:{}", self.key, tab.id))
                        .w_full()
                        .h(2.0)
                        .radius(1.0)
                        .fill(indicator)
                        .animate(slip_spring()),
                );
            if let Some(ref on_sel) = self.on_select {
                let f = Rc::clone(on_sel);
                let id = tab.id.clone();
                item = item.on_press_with(move |s, a| f(s, a, id.clone()));
            }
            strip = strip.child(pressable(t, item, false).focus_ring(Color::TRANSPARENT));
        }

        col()
            .key(self.key)
            .role(Role::TabList)
            .w_full()
            .gap(0.0)
            .child(strip)
            .child(el().w_full().h(1.0).fill(c.line))
    }
}
