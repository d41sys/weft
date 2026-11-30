//! weft-devtools: an inspector for a weft document, itself built with weft.
//! It lives in its own window (its own `Ui`) and reads the inspected `Ui`.
//!
//! Panels: Elements (tree, expand/collapse, select), Styles (matched rules,
//! computed values, box model), Layers, Performance (frame times), Sheets,
//! Accessibility. A pick mode selects the element under the pointer in the
//! inspected window and highlights it.
//!
//! The inspector is a plain weft document (`devtools.css`); it only uses the
//! public `weft_ui::Ui` API on both sides.
//!
//! CONTRACT (fixed; other crates code against it): every `pub` item in this file.

mod a11y;
mod panels;
mod styles;
mod tree;
mod util;

use std::collections::{HashMap, HashSet, VecDeque};
use std::time::{Duration, Instant};

use weft_gfx::FrameStats;
use weft_ui::{Key, NodeId, Rect, SheetId, Ui, UiEvent};

use crate::a11y::A11yRow;
use crate::styles::StyleKey;
use crate::tree::Row;
use crate::util::{describe, num};

/// Frame-time samples kept and bars drawn.
pub(crate) const BARS: usize = 120;
/// Minimum interval between change checks of the inspected tree and panels.
const REFRESH: Duration = Duration::from_millis(250);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Tab {
    Elements,
    Styles,
    Layers,
    Performance,
    Sheets,
    Accessibility,
}

impl Tab {
    const ALL: [Tab; 6] = [
        Tab::Elements,
        Tab::Styles,
        Tab::Layers,
        Tab::Performance,
        Tab::Sheets,
        Tab::Accessibility,
    ];

    fn key(self) -> &'static str {
        match self {
            Tab::Elements => "elements",
            Tab::Styles => "styles",
            Tab::Layers => "layers",
            Tab::Performance => "performance",
            Tab::Sheets => "sheets",
            Tab::Accessibility => "accessibility",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Tab::Elements => "Elements",
            Tab::Styles => "Styles",
            Tab::Layers => "Layers",
            Tab::Performance => "Performance",
            Tab::Sheets => "Sheets",
            Tab::Accessibility => "Accessibility",
        }
    }

    fn from_key(key: &str) -> Option<Tab> {
        Tab::ALL.into_iter().find(|t| t.key() == key)
    }

    fn class(self) -> String {
        format!("t-{}", self.key())
    }
}

pub struct Devtools {
    root: NodeId,
    status: NodeId,
    status_text: String,
    pick_btn: NodeId,
    tab_btns: Vec<(Tab, NodeId)>,
    tab: Tab,
    picking: bool,
    pick_hover: Option<NodeId>,
    /// What the inspected window currently highlights.
    highlight: Option<NodeId>,
    selected: Option<NodeId>,
    /// Something happened that needs a panel refresh before the next throttle tick.
    wake: bool,
    last_refresh: Option<Instant>,
    initialized: bool,

    // Elements
    tree: NodeId,
    expanded: HashSet<NodeId>,
    rows: Vec<Row>,
    /// Own row element → inspected node.
    tree_rows: HashMap<NodeId, NodeId>,
    /// Inspected node → own row element.
    tree_rev: HashMap<NodeId, NodeId>,
    tree_hash: u64,
    tree_nodes: u32,
    tree_built: bool,
    pending_scroll: bool,

    // Styles
    st_head: NodeId,
    st_rules: NodeId,
    st_box: NodeId,
    st_filter: NodeId,
    st_computed: NodeId,
    filter: String,
    style_key: Option<StyleKey>,
    styles_empty: bool,
    computed_pairs: Vec<(&'static str, String)>,

    // Layers
    layers_list: NodeId,
    layers_count: NodeId,
    layers_cache: Vec<(NodeId, Rect, &'static str)>,
    layers_built: bool,
    layer_rows: HashMap<NodeId, NodeId>,

    // Performance
    perf_cells: Vec<NodeId>,
    perf_text: Vec<String>,
    bars: Vec<NodeId>,
    bar_h: Vec<i32>,
    bar_class: Vec<u8>,
    guide: NodeId,
    guide_label: NodeId,
    chart_scale: f32,
    chart_dirty: bool,
    samples: VecDeque<f32>,
    sample_times: VecDeque<Instant>,
    last_frame: Option<u64>,

    // Sheets
    sheet_list: NodeId,
    sheet_title: NodeId,
    sheet_src: NodeId,
    sheet_rows: HashMap<NodeId, SheetId>,
    sheet_sel: Option<SheetId>,
    sheets_key: Option<(u64, Option<SheetId>)>,

    // Accessibility
    a11y_list: NodeId,
    a11y_title: NodeId,
    a11y_cache: Vec<A11yRow>,
    a11y_built: bool,
    a11y_rows: HashMap<NodeId, NodeId>,
}

/// A `.sec-title` bar with `text`.
fn section(own: &mut Ui, parent: NodeId, text: &str) -> NodeId {
    let bar = own.el(parent, "div.sec-title");
    let label = own.el(bar, "span.name");
    own.set_text(label, text);
    bar
}

/// A titled grid of stat cells; returns the value elements in order.
fn stat_grid(own: &mut Ui, parent: NodeId, title: &str, labels: &[&str]) -> Vec<NodeId> {
    section(own, parent, title);
    let grid = own.el(parent, "div.grid");
    let mut values = Vec::with_capacity(labels.len());
    for label in labels {
        let cell = own.el(grid, "div.stat");
        let k = own.el(cell, "span.k");
        own.set_text(k, label);
        let v = own.el(cell, "span.v");
        own.set_text(v, "–");
        values.push(v);
    }
    values
}

impl Devtools {
    /// Builds the inspector document in `own` (adds its sheet and DOM).
    pub fn new(own: &mut Ui) -> Devtools {
        own.add_sheet("devtools", include_str!("devtools.css"));
        let body = own.body();
        let root = own.el(body, "div.dt.t-elements");

        let toolbar = own.el(root, "div.toolbar");
        let pick_btn = own.el(toolbar, "button.pick");
        own.set_attr(pick_btn, "data-action", "pick");
        own.set_attr(
            pick_btn,
            "title",
            "Select an element in the page to inspect it (Esc cancels)",
        );
        own.set_text(pick_btn, "Pick");
        let tabs = own.el(toolbar, "div.tabs");
        let mut tab_btns = Vec::new();
        for tab in Tab::ALL {
            let b = own.el(tabs, "button.tab");
            own.set_attr(b, "data-action", &format!("tab:{}", tab.key()));
            own.set_text(b, tab.label());
            own.set_class(b, "on", tab == Tab::Elements);
            tab_btns.push((tab, b));
        }
        own.el(toolbar, "div.spacer");
        let status = own.el(toolbar, "div.status");
        own.set_text(status, "No element selected");

        let main = own.el(root, "div.main");

        let p_tree = own.el(main, "div.pane.p-tree");
        let tree = own.el(p_tree, "div.tree");

        let p_styles = own.el(main, "div.pane.p-styles");
        let st_head = own.el(p_styles, "div.st-head");
        own.set_text(st_head, "No element selected");
        section(own, p_styles, "Box model");
        let st_box = own.el(p_styles, "div.box");
        section(own, p_styles, "Matched rules");
        let st_rules = own.el(p_styles, "div.rules");
        let computed_bar = section(own, p_styles, "Computed");
        let st_filter = own.el(computed_bar, "input.filter");
        own.set_attr(st_filter, "type", "text");
        own.set_attr(st_filter, "placeholder", "Filter");
        let st_computed = own.el(p_styles, "div.list");

        let p_layers = own.el(main, "div.pane.p-layers");
        let bar = section(own, p_layers, "Layers");
        let layers_count = own.el(bar, "span.count");
        let layers_list = own.el(p_layers, "div.list");

        let p_perf = own.el(main, "div.pane.p-perf");
        section(
            own,
            p_perf,
            "Frame time, last 120 frames (style + layout + paint + render)",
        );
        let chart = own.el(p_perf, "div.chart");
        let guide = own.el(chart, "div.guide");
        let guide_label = own.el(chart, "div.guide-label");
        own.set_text(guide_label, "16.7 ms");
        let bars: Vec<NodeId> = (0..BARS).map(|_| own.el(chart, "div.bar")).collect();
        let mut perf_cells = stat_grid(own, p_perf, "Recent frames", &["avg ms", "max ms", "fps"]);
        perf_cells.extend(stat_grid(
            own,
            p_perf,
            "Document",
            &[
                "nodes",
                "restyled",
                "relaid",
                "style ms",
                "layout ms",
                "paint ms",
                "animations",
                "frame",
            ],
        ));
        perf_cells.extend(stat_grid(
            own,
            p_perf,
            "Renderer",
            &[
                "commands",
                "draw calls",
                "layers",
                "backdrops",
                "glyphs",
                "atlas pages",
                "damage",
                "cpu ms",
            ],
        ));
        let perf_text = vec![String::new(); perf_cells.len()];

        let p_sheets = own.el(main, "div.pane.p-sheets");
        let sheet_list = own.el(p_sheets, "div.sheet-list");
        let view = own.el(p_sheets, "div.sheet-view");
        let sheet_title = own.el(view, "div.sec-title");
        let sheet_src = own.el(view, "pre.sheet-src");

        let p_a11y = own.el(main, "div.pane.p-a11y");
        let a11y_title = section(own, p_a11y, "Accessibility");
        let a11y_list = own.el(p_a11y, "div.list");

        Devtools {
            root,
            status,
            status_text: String::new(),
            pick_btn,
            tab_btns,
            tab: Tab::Elements,
            picking: false,
            pick_hover: None,
            highlight: None,
            selected: None,
            wake: true,
            last_refresh: None,
            initialized: false,
            tree,
            expanded: HashSet::new(),
            rows: Vec::new(),
            tree_rows: HashMap::new(),
            tree_rev: HashMap::new(),
            tree_hash: 0,
            tree_nodes: 0,
            tree_built: false,
            pending_scroll: false,
            st_head,
            st_rules,
            st_box,
            st_filter,
            st_computed,
            filter: String::new(),
            style_key: None,
            styles_empty: false,
            computed_pairs: Vec::new(),
            layers_list,
            layers_count,
            layers_cache: Vec::new(),
            layers_built: false,
            layer_rows: HashMap::new(),
            perf_cells,
            perf_text,
            bars,
            bar_h: vec![0; BARS],
            bar_class: vec![0; BARS],
            guide,
            guide_label,
            chart_scale: 0.0,
            chart_dirty: true,
            samples: VecDeque::with_capacity(BARS),
            sample_times: VecDeque::with_capacity(BARS),
            last_frame: None,
            sheet_list,
            sheet_title,
            sheet_src,
            sheet_rows: HashMap::new(),
            sheet_sel: None,
            sheets_key: None,
            a11y_list,
            a11y_title,
            a11y_cache: Vec::new(),
            a11y_built: false,
            a11y_rows: HashMap::new(),
        }
    }

    /// Refreshes panels from `inspected` and handles the inspector's own
    /// events (`own_events`, drained from `own` by the caller). Cheap when
    /// nothing changed. `render` is the inspected window's last frame stats.
    pub fn update(
        &mut self,
        own: &mut Ui,
        own_events: &[UiEvent],
        inspected: &mut Ui,
        render: &FrameStats,
    ) {
        let insp: &Ui = inspected;
        if !self.initialized {
            self.initialized = true;
            self.expanded.insert(insp.root());
            self.expanded.insert(insp.body());
        }
        if !own_events.is_empty() {
            self.wake = true;
        }
        for ev in own_events {
            self.on_event(own, inspected, ev);
        }
        let insp: &Ui = inspected;
        if let Some(sel) = self.selected
            && !insp.contains(sel)
        {
            self.select(own, inspected, None, false);
        }
        let insp: &Ui = inspected;
        self.record_sample(insp, render);

        let now = Instant::now();
        if self.wake
            || self
                .last_refresh
                .is_none_or(|t| now.duration_since(t) >= REFRESH)
        {
            self.wake = false;
            self.last_refresh = Some(now);
            self.refresh_panels(own, insp);
        }
        self.refresh_perf(own, insp, render);
        self.update_hover(own, inspected);
        self.flush_scroll(own);
    }

    /// Whether pick mode is on (the platform then sends pointer moves/clicks
    /// in the inspected window to `pick` instead of the app).
    pub fn picking(&self) -> bool {
        self.picking
    }

    /// Pick mode: `commit` false = hover (highlight), true = click (select, leave pick mode).
    pub fn pick(&mut self, own: &mut Ui, inspected: &mut Ui, node: Option<NodeId>, commit: bool) {
        if !self.picking {
            return;
        }
        if !commit {
            self.hover_pick(own, inspected, node);
            return;
        }
        self.end_pick(own, inspected);
        if let Some(n) = node.filter(|&n| inspected.contains(n)) {
            if !matches!(self.tab, Tab::Elements | Tab::Styles) {
                self.set_tab(own, Tab::Elements);
            }
            self.select(own, inspected, Some(n), true);
            self.wake = false;
            self.last_refresh = Some(Instant::now());
            self.refresh_panels(own, inspected);
            self.flush_scroll(own);
        }
    }

    /// The selected node in the inspected document.
    pub fn selected(&self) -> Option<NodeId> {
        self.selected
    }

    // ---- events ----

    fn on_event(&mut self, own: &mut Ui, insp: &mut Ui, ev: &UiEvent) {
        match ev {
            UiEvent::Action { node, action, .. } => self.on_action(own, insp, *node, action),
            UiEvent::Click { node, count, .. } if *count >= 2 => {
                if own.closest(*node, ".tog").is_none()
                    && let Some(target) = self.tree_target(own, *node)
                {
                    self.toggle(own, insp, target);
                }
            }
            UiEvent::Input { node, value } | UiEvent::Change { node, value }
                if *node == self.st_filter =>
            {
                if *value != self.filter {
                    self.filter = value.clone();
                    self.render_computed(own);
                }
            }
            UiEvent::KeyDown { node, key, .. } if *node != Some(self.st_filter) => {
                self.on_key(own, insp, key)
            }
            _ => {}
        }
    }

    fn on_action(&mut self, own: &mut Ui, insp: &mut Ui, node: NodeId, action: &str) {
        if let Some(key) = action.strip_prefix("tab:") {
            if let Some(tab) = Tab::from_key(key) {
                self.set_tab(own, tab);
            }
            return;
        }
        match action {
            "pick" => {
                if self.picking {
                    self.end_pick(own, insp);
                } else {
                    self.picking = true;
                    own.set_class(self.pick_btn, "on", true);
                    self.wake = true;
                }
            }
            "toggle" => {
                if let Some(target) = self.tree_target(own, node) {
                    self.toggle(own, insp, target);
                }
            }
            "sel" => {
                if let Some(target) = self.tree_target(own, node) {
                    self.select(own, insp, Some(target), false);
                }
            }
            "goto" => {
                if let Some(target) = self.goto_target(own, node) {
                    self.select(own, insp, Some(target), true);
                }
            }
            "sheet" => {
                if let Some(row) = own.closest(node, ".row")
                    && let Some(&id) = self.sheet_rows.get(&row)
                {
                    self.sheet_sel = Some(id);
                }
            }
            _ => {}
        }
    }

    fn on_key(&mut self, own: &mut Ui, insp: &mut Ui, key: &Key) {
        if *key == Key::Escape && self.picking {
            self.end_pick(own, insp);
            return;
        }
        if self.tab == Tab::Elements {
            self.tree_key(own, insp, key);
        }
    }

    // ---- state ----

    fn set_tab(&mut self, own: &mut Ui, tab: Tab) {
        if tab == self.tab {
            return;
        }
        own.set_class(self.root, &self.tab.class(), false);
        own.set_class(self.root, &tab.class(), true);
        for &(t, b) in &self.tab_btns {
            own.set_class(b, "on", t == tab);
        }
        self.tab = tab;
        self.wake = true;
        self.chart_dirty = true;
        if tab == Tab::Elements && self.selected.is_some() {
            self.pending_scroll = true;
        }
    }

    /// Selects `node`; with `reveal` its ancestors are expanded and its row scrolled into view.
    fn select(&mut self, own: &mut Ui, insp: &Ui, node: Option<NodeId>, reveal: bool) {
        if let Some(n) = node
            && !insp.contains(n)
        {
            return;
        }
        let old = self.selected;
        self.selected = node;
        if reveal && let Some(n) = node {
            let mut p = insp.parent(n);
            while let Some(a) = p {
                self.expanded.insert(a);
                p = insp.parent(a);
            }
            self.pending_scroll = true;
        }
        if old != node {
            if let Some(&row) = old.and_then(|o| self.tree_rev.get(&o)) {
                own.set_class(row, "sel", false);
            }
            if let Some(&row) = node.and_then(|n| self.tree_rev.get(&n)) {
                own.set_class(row, "sel", true);
            }
        }
        self.wake = true;
    }

    fn end_pick(&mut self, own: &mut Ui, insp: &mut Ui) {
        self.picking = false;
        own.set_class(self.pick_btn, "on", false);
        if let Some(&row) = self.pick_hover.and_then(|h| self.tree_rev.get(&h)) {
            own.set_class(row, "ph", false);
        }
        self.pick_hover = None;
        self.set_highlight(insp, None);
        self.update_status(own, insp);
    }

    fn hover_pick(&mut self, own: &mut Ui, insp: &mut Ui, node: Option<NodeId>) {
        if self.pick_hover == node {
            return;
        }
        if let Some(&row) = self.pick_hover.and_then(|h| self.tree_rev.get(&h)) {
            own.set_class(row, "ph", false);
        }
        self.pick_hover = node;
        self.set_highlight(insp, node);
        if let Some(&row) = node.and_then(|n| self.tree_rev.get(&n)) {
            own.set_class(row, "ph", true);
        }
        self.update_status(own, insp);
    }

    fn set_highlight(&mut self, insp: &mut Ui, node: Option<NodeId>) {
        if self.highlight != node {
            self.highlight = node;
            insp.set_highlight(node);
        }
    }

    /// Outside pick mode, hovering a node row (tree, layers, accessibility) highlights it in the inspected window.
    fn update_hover(&mut self, own: &Ui, insp: &mut Ui) {
        if self.picking {
            return;
        }
        let target = own.hovered().and_then(|h| {
            let row = own.closest(h, ".row")?;
            self.tree_rows
                .get(&row)
                .or_else(|| self.layer_rows.get(&row))
                .or_else(|| self.a11y_rows.get(&row))
                .copied()
        });
        self.set_highlight(insp, target);
    }

    fn flush_scroll(&mut self, own: &mut Ui) {
        if !self.pending_scroll || self.tab != Tab::Elements {
            return;
        }
        let Some(sel) = self.selected else {
            self.pending_scroll = false;
            return;
        };
        let Some(&row) = self.tree_rev.get(&sel) else {
            return;
        };
        own.layout();
        own.scroll_into_view(row, false);
        self.pending_scroll = false;
    }

    /// Refreshes whatever the current tab shows, plus the toolbar status.
    fn refresh_panels(&mut self, own: &mut Ui, insp: &Ui) {
        match self.tab {
            Tab::Elements => {
                self.refresh_tree(own, insp);
                self.refresh_styles(own, insp);
            }
            Tab::Styles => self.refresh_styles(own, insp),
            Tab::Layers => self.refresh_layers(own, insp),
            Tab::Performance => {}
            Tab::Sheets => self.refresh_sheets(own, insp),
            Tab::Accessibility => self.refresh_a11y(own, insp),
        }
        self.update_status(own, insp);
    }

    fn update_status(&mut self, own: &mut Ui, insp: &Ui) {
        let text = if let Some(h) = self.pick_hover.filter(|_| self.picking) {
            format!(
                "pick: {}  {} × {}",
                describe(insp, h),
                num(insp.rect(h).w),
                num(insp.rect(h).h)
            )
        } else if self.picking {
            "pick: click an element in the page".to_string()
        } else if let Some(sel) = self.selected {
            format!(
                "{}  {} × {}",
                describe(insp, sel),
                num(insp.rect(sel).w),
                num(insp.rect(sel).h)
            )
        } else {
            "No element selected".to_string()
        };
        if text != self.status_text {
            own.set_text(self.status, &text);
            self.status_text = text;
        }
    }
}
