//! [`Workspace`]: the shell of a desktop app. A titlebar that leaves room for the window's
//! controls, a sidebar to resize or hide, tabs over the main content, an inspector to resize
//! or hide at the end, and a status bar.
//!
//! It is put together from [`WindowTitlebar`], [`Split`], [`Tabs`] and [`StatusBar`]; the
//! sidebar, the content of the open tab and the inspector are the app's. Everything that
//! changes lives in the [`WorkspaceModel`] the app keeps, which the state hands out through
//! [`WorkspaceHost`]: the split views and the tab strip inside bind to parts of it, and they
//! take plain function pointers, which a getter given at run time could not make. An app with
//! several workspaces names each with a type and hosts each under its name
//! ([`Workspace::hosted`]).

use std::marker::PhantomData;
use std::rc::Rc;

use weft::motion::Transition;
use weft::{Act, Builtin, Cx, El, Key, Role, col, el, row};

use crate::button::{ButtonSize, IconButton};
use crate::look::{Action, expand_spring, quick};
use crate::split::{Split, SplitModel};
use crate::status_bar::StatusBar;
use crate::tabs::{TabItem, Tabs, TabsModel};
use crate::titlebar::WindowTitlebar;

/// One tab of a [`Workspace`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkspaceTab {
    /// Stable id, unique in the workspace.
    pub id: String,
    /// What the tab says.
    pub label: String,
    /// An icon before the words.
    pub icon: Option<Builtin>,
    /// Whether it has a close button.
    pub closable: bool,
}

impl WorkspaceTab {
    /// A closable tab.
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> WorkspaceTab {
        WorkspaceTab {
            id: id.into(),
            label: label.into(),
            icon: None,
            closable: true,
        }
    }

    /// An icon before the words.
    pub fn icon(mut self, glyph: Builtin) -> Self {
        self.icon = Some(glyph);
        self
    }

    /// Whether it has a close button.
    pub fn closable(mut self, on: bool) -> Self {
        self.closable = on;
        self
    }
}

/// What a [`Workspace`] keeps: the sizes and visibility of the sidebar and the inspector, the
/// tabs in order and which is open.
#[derive(Clone, Debug, PartialEq)]
pub struct WorkspaceModel {
    /// The sidebar's width.
    pub sidebar: SplitModel,
    /// Whether the sidebar shows.
    pub sidebar_open: bool,
    /// The inspector's width.
    pub inspector: SplitModel,
    /// Whether the inspector shows.
    pub inspector_open: bool,
    /// The tabs, in order.
    pub tabs: Vec<WorkspaceTab>,
    /// The id of the open tab.
    pub active: Option<String>,
    /// The tab strip's overflow state.
    pub tabs_model: TabsModel,
}

impl Default for WorkspaceModel {
    fn default() -> Self {
        WorkspaceModel::new()
    }
}

impl WorkspaceModel {
    /// A 240 px sidebar (180 to 420) and a 280 px inspector (220 to 480), both open, no tabs.
    pub fn new() -> WorkspaceModel {
        WorkspaceModel {
            sidebar: SplitModel::new(240.0).range(180.0, 420.0),
            sidebar_open: true,
            inspector: SplitModel::new(280.0).range(220.0, 480.0),
            inspector_open: true,
            tabs: Vec::new(),
            active: None,
            tabs_model: TabsModel::new(),
        }
    }

    /// The open tab.
    pub fn active_tab(&self) -> Option<&WorkspaceTab> {
        let id = self.active.as_deref()?;
        self.tabs.iter().find(|t| t.id == id)
    }

    fn active_index(&self) -> Option<usize> {
        let id = self.active.as_deref()?;
        self.tabs.iter().position(|t| t.id == id)
    }

    /// Opens `tab`: adds it after the open one unless a tab of its id is there already.
    pub fn open_tab(&mut self, tab: WorkspaceTab) {
        if !self.tabs.iter().any(|t| t.id == tab.id) {
            let at = self.active_index().map_or(self.tabs.len(), |i| i + 1);
            self.active = Some(tab.id.clone());
            self.tabs.insert(at, tab);
        } else {
            self.active = Some(tab.id);
        }
    }

    /// Opens the tab `id`, if there is one.
    pub fn select(&mut self, id: &str) {
        if self.tabs.iter().any(|t| t.id == id) {
            self.active = Some(id.to_string());
        }
    }

    /// Closes the tab `id` and returns it; when it was open, the tab after it opens (or the
    /// one before, for the last).
    pub fn close_tab(&mut self, id: &str) -> Option<WorkspaceTab> {
        let i = self.tabs.iter().position(|t| t.id == id)?;
        let gone = self.tabs.remove(i);
        if self.active.as_deref() == Some(id) {
            self.active = self
                .tabs
                .get(i)
                .or_else(|| self.tabs.last())
                .map(|t| t.id.clone());
        }
        Some(gone)
    }

    /// Moves the tab at `from` to `to` (held to the ends).
    pub fn move_tab(&mut self, from: usize, to: usize) {
        if from < self.tabs.len() {
            let tab = self.tabs.remove(from);
            let to = to.min(self.tabs.len());
            self.tabs.insert(to, tab);
        }
    }

    /// Shows or hides the sidebar.
    pub fn toggle_sidebar(&mut self) {
        self.sidebar_open = !self.sidebar_open;
    }

    /// Shows or hides the inspector.
    pub fn toggle_inspector(&mut self) {
        self.inspector_open = !self.inspector_open;
    }
}

/// A state that keeps a [`WorkspaceModel`]. `W` names the workspace when the state keeps
/// several: `struct Editor; impl WorkspaceHost<Editor> for App { ... }`, built with
/// [`Workspace::hosted`]. A state with one implements `WorkspaceHost` and builds it with
/// [`Workspace::new`].
pub trait WorkspaceHost<W = ()> {
    /// The workspace's model.
    fn workspace(&mut self) -> &mut WorkspaceModel;
}

type CloseName = Rc<dyn Fn(&str) -> String>;

/// The names a [`Workspace`] gives its controls, all from the app.
#[derive(Clone)]
pub struct WorkspaceLabels {
    /// The button that shows or hides the sidebar.
    pub toggle_sidebar: String,
    /// The button that shows or hides the inspector.
    pub toggle_inspector: String,
    /// The divider after the sidebar.
    pub resize_sidebar: String,
    /// The divider before the inspector.
    pub resize_inspector: String,
    /// The tab strip.
    pub tabs: String,
    /// The close button of the tab with a name ("Close Inbox").
    pub close_tab: CloseName,
}

impl WorkspaceLabels {
    /// Names for the controls; `close_tab` names a tab's close button from the tab's words.
    pub fn new(
        toggle_sidebar: impl Into<String>,
        toggle_inspector: impl Into<String>,
        tabs: impl Into<String>,
        close_tab: impl Fn(&str) -> String + 'static,
    ) -> WorkspaceLabels {
        WorkspaceLabels {
            toggle_sidebar: toggle_sidebar.into(),
            toggle_inspector: toggle_inspector.into(),
            resize_sidebar: String::new(),
            resize_inspector: String::new(),
            tabs: tabs.into(),
            close_tab: Rc::new(close_tab),
        }
    }

    /// Names the dividers after the sidebar and before the inspector.
    pub fn dividers(mut self, sidebar: impl Into<String>, inspector: impl Into<String>) -> Self {
        self.resize_sidebar = sidebar.into();
        self.resize_inspector = inspector.into();
        self
    }
}

/// The shell of a desktop app: titlebar, sidebar, tabbed content, inspector, status bar.
///
/// Given a titlebar, the workspace puts a sidebar toggle (`{key}:toggle-sidebar`) at its start
/// when there is a sidebar and an inspector toggle (`{key}:toggle-inspector`) at its end when
/// there is an inspector. The sidebar's divider is `{key}:sidebar:divider` and the
/// inspector's `{key}:inspector:divider`; the tab strip is `{key}:tabs` and its tabs
/// `{key}:tabs:{id}`. Without tabs, the content fills the middle as it is.
pub struct Workspace<S, W = ()> {
    key: Key,
    labels: WorkspaceLabels,
    model: WorkspaceModel,
    titlebar: Option<WindowTitlebar<S>>,
    sidebar: Option<El<S>>,
    content: Option<El<S>>,
    inspector: Option<El<S>>,
    status_bar: Option<StatusBar<S>>,
    on_close: Option<Action<S>>,
    host: PhantomData<fn() -> W>,
}

impl<S: WorkspaceHost + 'static> Workspace<S> {
    /// A workspace showing `model`, the one the state hands out ([`WorkspaceHost`]).
    pub fn new(
        key: impl Into<Key>,
        labels: WorkspaceLabels,
        model: &WorkspaceModel,
    ) -> Workspace<S> {
        Workspace::hosted(key, labels, model)
    }
}

impl<S: WorkspaceHost<W> + 'static, W: 'static> Workspace<S, W> {
    /// A workspace showing `model`, the one the state hands out as the workspace `W`
    /// (`Workspace::<App, Editor>::hosted`), for a state that keeps several.
    pub fn hosted(
        key: impl Into<Key>,
        labels: WorkspaceLabels,
        model: &WorkspaceModel,
    ) -> Workspace<S, W> {
        Workspace {
            key: key.into(),
            labels,
            model: model.clone(),
            titlebar: None,
            sidebar: None,
            content: None,
            inspector: None,
            status_bar: None,
            on_close: None,
            host: PhantomData,
        }
    }

    /// The titlebar along the top; the workspace adds the toggles to it.
    pub fn titlebar(mut self, bar: WindowTitlebar<S>) -> Self {
        self.titlebar = Some(bar);
        self
    }

    /// What the sidebar holds (a [`crate::Sidebar`], a tree, a list).
    pub fn sidebar(mut self, el: El<S>) -> Self {
        self.sidebar = Some(el);
        self
    }

    /// What the open tab shows.
    pub fn content(mut self, el: El<S>) -> Self {
        self.content = Some(el);
        self
    }

    /// What the inspector holds.
    pub fn inspector(mut self, el: El<S>) -> Self {
        self.inspector = Some(el);
        self
    }

    /// The status bar along the bottom.
    pub fn status_bar(mut self, bar: StatusBar<S>) -> Self {
        self.status_bar = Some(bar);
        self
    }

    /// Runs after a tab was closed (the model has opened the next one).
    pub fn on_close_tab(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_close = Some(Rc::new(f));
        self
    }

    /// Builds the workspace, filling the space it is given.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let k = self.key.as_str().to_string();
        let get: fn(&mut S) -> &mut WorkspaceModel = <S as WorkspaceHost<W>>::workspace;
        let m = &self.model;

        let mut root = col()
            .key(k.clone())
            .role(Role::Group)
            .w_full()
            .h_full()
            .fill(c.page);

        if let Some(mut bar) = self.titlebar {
            if self.sidebar.is_some() {
                bar = bar.leading(
                    IconButton::new(
                        format!("{k}:toggle-sidebar"),
                        self.labels.toggle_sidebar.clone(),
                        Builtin::Sidebar,
                    )
                    .size(ButtonSize::Small)
                    .selected(m.sidebar_open)
                    .on_press(move |s, _| get(s).toggle_sidebar())
                    .build(cx),
                );
            }
            if self.inspector.is_some() {
                bar = bar.trailing(
                    IconButton::new(
                        format!("{k}:toggle-inspector"),
                        self.labels.toggle_inspector.clone(),
                        Builtin::Sidebar,
                    )
                    .size(ButtonSize::Small)
                    .selected(m.inspector_open)
                    .on_press(move |s, _| get(s).toggle_inspector())
                    .build(cx)
                    // The sidebar glyph, its bar on the inspector's side.
                    .scale_xy(-1.0, 1.0),
                );
            }
            root = root.child(bar.build(cx));
        }

        // The middle: tabs over the content.
        let content = self.content.unwrap_or_else(col);
        let mut main = col().h_full().min_w(0.0);
        if m.tabs.is_empty() {
            main = main.child(content.grow(1.0));
        } else {
            let tabs_key = format!("{k}:tabs");
            let items: Vec<TabItem> = m
                .tabs
                .iter()
                .map(|tab| {
                    let mut item = TabItem::new(tab.label.clone())
                        .id(tab.id.clone())
                        .closable(tab.closable);
                    if let Some(g) = tab.icon {
                        item = item.icon(g);
                    }
                    item
                })
                .collect();
            let open = m.active_index().unwrap_or(0);
            let close_name = Rc::clone(&self.labels.close_tab);
            let on_close = self.on_close.clone();
            let strip = Tabs::new(tabs_key.clone(), self.labels.tabs.clone(), items)
                .selected(open)
                .bind(&m.tabs_model, |s: &mut S| {
                    &mut <S as WorkspaceHost<W>>::workspace(s).tabs_model
                })
                .on_select(move |s, _, i| {
                    let m = get(s);
                    if let Some(id) = m.tabs.get(i).map(|t| t.id.clone()) {
                        m.active = Some(id);
                    }
                })
                .on_move(move |s, from, to| get(s).move_tab(from, to))
                .on_close(
                    move |name| close_name(name),
                    move |s, a, i| {
                        let m = get(s);
                        if let Some(id) = m.tabs.get(i).map(|t| t.id.clone()) {
                            m.close_tab(&id);
                            if let Some(f) = &on_close {
                                f(s, a);
                            }
                        }
                    },
                )
                .build(cx);
            let label = m.active_tab().map(|t| t.label.clone()).unwrap_or_default();
            main = main
                .child(strip)
                .child(Tabs::panel(tabs_key, label, content.grow(1.0)).grow(1.0));
        }

        // A pane that opens and closes by easing its width, the rest of the workspace giving
        // way as it does; a resize by drag follows the pointer at once. Its content keeps the
        // pane's open width, so it never reflows, and fades in and out; a closed pane holds
        // nothing, so nothing in it can take the focus.
        let pane = |name: &str, open: bool, model: &SplitModel, fill, body: El<S>| {
            let mut pane = col().key(format!("{k}:{name}:pane")).h_full().fill(fill);
            if !model.is_dragging() {
                pane = pane.animate(expand_spring());
            }
            if open {
                pane = pane.child(
                    col()
                        .key(format!("{k}:{name}:body"))
                        .w(model.size())
                        .h_full()
                        .shrink(0.0)
                        .enter(Transition::fade(quick(t)))
                        .exit(Transition::fade(quick(t)))
                        .child(body),
                );
            }
            pane
        };
        // A closed pane: the split's own row, its pane and divider at no width.
        let folded = |name: &str, first: El<S>, second: El<S>| {
            row()
                .key(format!("{k}:{name}"))
                .h_full()
                .child(first)
                .child(
                    el().key(format!("{k}:{name}:divider"))
                        .w(0.0)
                        .h_full()
                        .animate(expand_spring()),
                )
                .child(second)
        };
        let shut = |pane: El<S>| pane.w(0.0).min_w(0.0).shrink(0.0).clip();
        let rest = |middle: El<S>| middle.w(0.0).grow(1.0).shrink(1.0).min_w(240.0).clip();

        // The middle glides with the panes beside it, so it gives way instead of jumping.
        let dragging = m.sidebar.is_dragging() || m.inspector.is_dragging();
        let glide = |e: El<S>| {
            if dragging {
                e
            } else {
                e.animate(expand_spring())
            }
        };
        let mut middle = glide(main.key(format!("{k}:main")));
        if let Some(inspector) = self.inspector {
            let open = m.inspector_open;
            let body = pane("inspector", open, &m.inspector, c.raised, inspector);
            middle = if open {
                Split::new(
                    format!("{k}:inspector"),
                    self.labels.resize_inspector.clone(),
                    middle,
                    body,
                )
                .size_second(true)
                .min_second(240.0)
                .bind(&m.inspector, |s: &mut S| {
                    &mut <S as WorkspaceHost<W>>::workspace(s).inspector
                })
                .build(cx)
            } else {
                folded("inspector", rest(middle), shut(body))
            };
        }
        middle = glide(middle);
        if let Some(sidebar) = self.sidebar {
            let open = m.sidebar_open;
            let body = pane("sidebar", open, &m.sidebar, c.sunken, sidebar);
            middle = if open {
                Split::new(
                    format!("{k}:sidebar"),
                    self.labels.resize_sidebar.clone(),
                    body,
                    middle,
                )
                .min_second(240.0)
                .bind(&m.sidebar, |s: &mut S| {
                    &mut <S as WorkspaceHost<W>>::workspace(s).sidebar
                })
                .build(cx)
            } else {
                folded("sidebar", shut(body), rest(middle))
            };
        }
        root = root.child(middle.w_full().grow(1.0).min_h(0.0));

        if let Some(bar) = self.status_bar {
            root = root.child(bar.build(cx));
        }
        root
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model() -> WorkspaceModel {
        let mut m = WorkspaceModel::new();
        for id in ["a", "b", "c"] {
            m.open_tab(WorkspaceTab::new(id, id.to_uppercase()));
        }
        m
    }

    #[test]
    fn tabs_open_after_the_open_one_and_closing_opens_the_next() {
        let mut m = model();
        assert_eq!(m.active.as_deref(), Some("c"));
        m.select("a");
        m.open_tab(WorkspaceTab::new("d", "D"));
        let ids: Vec<&str> = m.tabs.iter().map(|t| t.id.as_str()).collect();
        assert_eq!(ids, ["a", "d", "b", "c"]);
        m.open_tab(WorkspaceTab::new("b", "B again"));
        assert_eq!((m.tabs.len(), m.active.as_deref()), (4, Some("b")));
        assert_eq!(m.close_tab("b").map(|t| t.id), Some("b".into()));
        assert_eq!(m.active.as_deref(), Some("c"));
        m.close_tab("c");
        assert_eq!(
            m.active.as_deref(),
            Some("d"),
            "the last closed: the one before opens"
        );
        m.close_tab("a");
        assert_eq!(
            m.active.as_deref(),
            Some("d"),
            "closing another keeps the open one"
        );
        assert!(m.close_tab("zz").is_none());
    }

    #[test]
    fn tabs_move_and_panels_toggle() {
        let mut m = model();
        m.move_tab(0, 9);
        let ids: Vec<&str> = m.tabs.iter().map(|t| t.id.as_str()).collect();
        assert_eq!(ids, ["b", "c", "a"]);
        m.toggle_sidebar();
        m.toggle_inspector();
        assert!(!m.sidebar_open && !m.inspector_open);
    }
}
