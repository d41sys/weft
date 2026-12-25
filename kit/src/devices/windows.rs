//! Windows around a picture of an app: a browser, a plain window, a terminal, an editor.

use std::rc::Rc;

use weft::{
    Act, Align, Builtin, ColorExt, Cx, Direction, El, Family, Justify, Key, Nav, Role, Theme, col,
    el, icon, rich, row, span, text,
};

use crate::devices::{clean_scale, framed};
use crate::look::{
    Action, Handler, Press, Pressing, held, held_surface, hover, hover_surface, pressable, quick,
    scaled,
};

/// Where a window's controls sit and how they look: the three ways desktops draw them. They are
/// for show.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WindowControls {
    /// Three dots at the start of the bar, the title in the middle.
    #[default]
    DotsStart,
    /// Square cells at the end of the bar, the title at the start.
    SquaresEnd,
    /// Round buttons at the end of the bar, the title in the middle.
    CirclesEnd,
    /// None.
    None,
}

/// The controls as they are drawn.
fn controls<S>(t: &Theme, kind: WindowControls) -> Option<El<S>> {
    let c = &t.colors;
    let glyph = |kind: usize, size: f32| -> El<S> {
        match kind {
            0 => el().size(size, 1.5).fill(c.text_muted),
            1 => el().size(size, size).radius(1.5).border(1.3, c.text_muted),
            _ => icon(Builtin::Close)
                .size(size + 3.0)
                .color(c.text_muted)
                .el(),
        }
    };
    let row = row().align(Align::Center).shrink(0.0).a11y_hidden(true);
    Some(match kind {
        WindowControls::DotsStart => (0..3).fold(row.gap(8.0).pad_xy(14.0, 0.0), |r, _| {
            r.child(el().size(12.0, 12.0).radius(6.0).fill(c.line_strong))
        }),
        WindowControls::CirclesEnd => (0..3).fold(row.gap(8.0).pad_xy(10.0, 0.0), |r, i| {
            r.child(
                col()
                    .size(22.0, 22.0)
                    .radius(11.0)
                    .align(Align::Center)
                    .justify(Justify::Center)
                    .fill(c.text_strong.with_alpha(0.08))
                    .child(glyph(i, 8.0)),
            )
        }),
        WindowControls::SquaresEnd => (0..3).fold(row.h_full(), |r, i| {
            r.child(
                col()
                    .w(42.0)
                    .h_full()
                    .align(Align::Center)
                    .justify(Justify::Center)
                    .child(glyph(i, 9.0)),
            )
        }),
        WindowControls::None => return None,
    })
}

/// A bar of `height` with the controls at their end and `middle` between.
fn bar<S>(t: &Theme, kind: WindowControls, height: f32, middle: El<S>) -> El<S> {
    let mut bar = row()
        .w_full()
        .h(height)
        .shrink(0.0)
        .align(Align::Center)
        .fill(t.colors.sunken);
    let set = controls(t, kind);
    if kind == WindowControls::DotsStart {
        if let Some(set) = set {
            bar = bar.child(set);
        }
        bar.child(middle)
    } else {
        bar = bar.child(middle);
        match set {
            Some(set) => bar.child(set),
            None => bar,
        }
    }
}

/// The title of a window's bar: in the middle beside dots (with room kept at the far end so it
/// is the middle of the window) and circles, at the start beside squares.
fn title<S>(t: &Theme, kind: WindowControls, words: String) -> El<S> {
    let name = text(words)
        .font_size(t.text.sm.size)
        .weight(t.text.weight.semibold)
        .color(t.colors.text_muted)
        .max_lines(1);
    let mut line = row().grow(1.0).min_w(0.0).align(Align::Center);
    match kind {
        WindowControls::SquaresEnd => line = line.pad_xy(14.0, 0.0),
        WindowControls::DotsStart => line = line.justify(Justify::Center).pad_end(80.0),
        _ => line = line.justify(Justify::Center).pad_start(100.0),
    }
    line.child(name)
}

/// The side of a button in a browser's bar, in px.
const TOOL: f32 = 28.0;

/// The window itself: its parts one under another, rounded and lined, at `scale`.
fn window<S>(t: &Theme, key: Key, w: f32, h: f32, scale: f32, parts: Vec<El<S>>) -> El<S> {
    let inner = col()
        .radius(t.radii.large)
        .clip()
        .fill(t.colors.page)
        .border(1.0, t.colors.line_strong)
        .pad(1.0)
        .children(parts);
    framed(key, w, h, scale, inner)
}

fn line_under<S>(t: &Theme) -> El<S> {
    el().w_full().h(1.0).shrink(0.0).fill(t.colors.line)
}

/// The room for the app under a window's bars.
fn room<S>(content: El<S>) -> El<S> {
    col().w_full().grow(1.0).min_h(0.0).clip().child(content)
}

/// A clean size, or the one given.
fn clean_size(v: f32, least: f32, default: f32) -> f32 {
    if v.is_finite() {
        v.clamp(least, 8192.0)
    } else {
        default
    }
}

/// The builder methods every window frame has.
macro_rules! window_options {
    ($name:ident) => {
        impl<S: 'static> $name<S> {
            /// The size of the window at scale 1 (720 by 440 by default).
            pub fn size(mut self, width: f32, height: f32) -> Self {
                self.w = clean_size(width, 240.0, 720.0);
                self.h = clean_size(height, 160.0, 440.0);
                self
            }

            /// How large the window and all in it are drawn, from 0.1 to 4.
            pub fn scale(mut self, scale: f32) -> Self {
                self.scale = clean_scale(scale);
                self
            }

            /// Where its controls sit.
            pub fn controls(mut self, controls: WindowControls) -> Self {
                self.controls = controls;
                self
            }
        }
    };
}

/// A window with a title bar round any element.
pub struct WindowFrame<S> {
    key: Key,
    content: El<S>,
    title: String,
    controls: WindowControls,
    w: f32,
    h: f32,
    scale: f32,
}

window_options!(WindowFrame);

impl<S: 'static> WindowFrame<S> {
    /// A window showing `content`.
    pub fn new(key: impl Into<Key>, content: El<S>) -> WindowFrame<S> {
        WindowFrame {
            key: key.into(),
            content,
            title: String::new(),
            controls: WindowControls::DotsStart,
            w: 720.0,
            h: 440.0,
            scale: 1.0,
        }
    }

    /// The words in its bar.
    pub fn title(mut self, words: impl Into<String>) -> Self {
        self.title = words.into();
        self
    }

    /// Builds the window.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let head = bar(t, self.controls, 40.0, title(t, self.controls, self.title));
        window(
            t,
            self.key,
            self.w,
            self.h,
            self.scale,
            vec![head, line_under(t), room(self.content)],
        )
    }
}

/// A terminal window round any element, set in the monospace family.
pub struct TerminalFrame<S> {
    key: Key,
    content: El<S>,
    title: String,
    controls: WindowControls,
    w: f32,
    h: f32,
    scale: f32,
}

window_options!(TerminalFrame);

impl<S: 'static> TerminalFrame<S> {
    /// A terminal showing `content`: the app's lines, or a [`Terminal`](crate::Terminal).
    pub fn new(key: impl Into<Key>, content: El<S>) -> TerminalFrame<S> {
        TerminalFrame {
            key: key.into(),
            content,
            title: String::new(),
            controls: WindowControls::DotsStart,
            w: 720.0,
            h: 440.0,
            scale: 1.0,
        }
    }

    /// The words in its bar.
    pub fn title(mut self, words: impl Into<String>) -> Self {
        self.title = words.into();
        self
    }

    /// Builds the window.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let head = bar(t, self.controls, 36.0, title(t, self.controls, self.title));
        let body = col()
            .w_full()
            .h_full()
            .pad(14.0)
            .fill(t.colors.sunken.mix(t.colors.page, 0.5))
            .family(Family::Mono)
            // Code and what a shell says read left to right in every language.
            .dir(Direction::Ltr)
            .child(self.content);
        window(
            t,
            self.key,
            self.w,
            self.h,
            self.scale,
            vec![head, line_under(t), room(body)],
        )
    }
}

/// A code editor window round any element: files in tabs, a list beside, line numbers and a
/// line of words at the foot, each there only when asked for.
pub struct EditorFrame<S> {
    key: Key,
    content: El<S>,
    title: String,
    tabs: Vec<BrowserTab>,
    active: usize,
    on_tab: Option<Handler<S, String>>,
    side: Option<El<S>>,
    lines: usize,
    footer: Vec<String>,
    controls: WindowControls,
    w: f32,
    h: f32,
    scale: f32,
}

window_options!(EditorFrame);

impl<S: 'static> EditorFrame<S> {
    /// An editor showing `content`.
    pub fn new(key: impl Into<Key>, content: El<S>) -> EditorFrame<S> {
        EditorFrame {
            key: key.into(),
            content,
            title: String::new(),
            tabs: Vec::new(),
            active: 0,
            on_tab: None,
            side: None,
            lines: 0,
            footer: Vec::new(),
            controls: WindowControls::DotsStart,
            w: 720.0,
            h: 440.0,
            scale: 1.0,
        }
    }

    /// The words in its bar.
    pub fn title(mut self, words: impl Into<String>) -> Self {
        self.title = words.into();
        self
    }

    /// The open files, the one at `active` shown.
    pub fn tabs(mut self, tabs: impl IntoIterator<Item = BrowserTab>, active: usize) -> Self {
        self.tabs = tabs.into_iter().collect();
        self.active = active.min(self.tabs.len().saturating_sub(1));
        self
    }

    /// Called with the id of a tab that is pressed.
    pub fn on_tab(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_tab = Some(Rc::new(f));
        self
    }

    /// The list at the start side (files), 180 wide.
    pub fn side(mut self, side: El<S>) -> Self {
        self.side = Some(side);
        self
    }

    /// Numbers `count` lines beside the content. They sit 20 px apart (more with a larger text
    /// scale), so give the content lines of that height.
    pub fn line_numbers(mut self, count: usize) -> Self {
        self.lines = count.min(999);
        self
    }

    /// Words at the foot (branch, place, language).
    pub fn footer(mut self, words: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.footer = words.into_iter().map(Into::into).collect();
        self
    }

    /// Builds the window.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let prefix = self.key.to_string();
        let mut parts = vec![
            bar(t, self.controls, 36.0, title(t, self.controls, self.title)),
            line_under(t),
        ];
        let mut main = col().grow(1.0).min_w(0.0).h_full();
        if !self.tabs.is_empty() {
            let strip = tab_strip(t, &prefix, None, self.tabs, self.active, self.on_tab, false);
            main = main
                // A tab is as far from the side of the strip as from its top and bottom.
                .child(strip.fill(c.sunken).h(34.0).pad(3.0))
                .child(line_under(t));
        }
        // Code reads left to right in every language.
        let mut code = row()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .clip()
            .pad_xy(0.0, 10.0)
            .dir(Direction::Ltr);
        if self.lines > 0 {
            let mut gutter = col()
                .w(46.0)
                .shrink(0.0)
                .align(Align::End)
                .pad_end(12.0)
                .a11y_hidden(true);
            for n in 1..=self.lines {
                gutter = gutter.child(
                    col().h(scaled(t, 20.0)).justify(Justify::Center).child(
                        rich([span(n.to_string()).tabular_nums()])
                            .family(Family::Mono)
                            .font_size(t.text.xs.size)
                            .color(c.text_faint),
                    ),
                );
            }
            code = code.child(gutter);
        } else {
            code = code.pad_start(14.0);
        }
        code = code.child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .family(Family::Mono)
                .child(self.content),
        );
        main = main.child(code);
        let mut middle = row().w_full().grow(1.0).min_h(0.0);
        if let Some(side) = self.side {
            middle = middle
                .child(
                    col()
                        .w(180.0)
                        .h_full()
                        .shrink(0.0)
                        .clip()
                        .pad(8.0)
                        .fill(c.sunken)
                        .child(side),
                )
                .child(el().w(1.0).h_full().shrink(0.0).fill(c.line));
        }
        parts.push(middle.child(main));
        if !self.footer.is_empty() {
            let mut foot = row()
                .w_full()
                .h(scaled(t, 26.0))
                .shrink(0.0)
                .align(Align::Center)
                .gap(18.0)
                .pad_xy(12.0, 0.0)
                .fill(c.sunken);
            for words in self.footer {
                foot = foot.child(
                    rich([span(words).tabular_nums()])
                        .font_size(t.text.xs.size)
                        .color(c.text_muted),
                );
            }
            parts.push(line_under(t));
            parts.push(foot);
        }
        window(t, self.key, self.w, self.h, self.scale, parts)
    }
}

// ---------------------------------------------------------------------------
// Browser
// ---------------------------------------------------------------------------

/// One tab of a [`BrowserFrame`] or an [`EditorFrame`].
#[derive(Clone, Debug)]
pub struct BrowserTab {
    id: String,
    title: String,
}

impl BrowserTab {
    /// A tab headed `title`.
    pub fn new(id: impl Into<String>, title: impl Into<String>) -> BrowserTab {
        BrowserTab {
            id: id.into(),
            title: title.into(),
        }
    }
}

/// How a [`BrowserFrame`]'s bars are laid out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BrowserStyle {
    /// A strip of tabs over a toolbar with the address.
    #[default]
    Tabbed,
    /// One bar: the controls, the arrows, the address in the middle, then the tabs.
    Compact,
    /// The address alone.
    Minimal,
}

/// The names of a [`BrowserFrame`]'s parts.
#[derive(Clone, Debug)]
pub struct BrowserLabels {
    /// The list of tabs.
    pub tabs: String,
    /// The arrow back.
    pub back: String,
    /// The arrow forward.
    pub forward: String,
    /// Loading again.
    pub reload: String,
    /// The address.
    pub address: String,
}

/// The tabs in a row: a tab list the arrows walk.
fn tab_strip<S: 'static>(
    t: &Theme,
    prefix: &str,
    name: Option<String>,
    tabs: Vec<BrowserTab>,
    active: usize,
    on_tab: Option<Handler<S, String>>,
    compact: bool,
) -> El<S> {
    let c = &t.colors;
    let mut strip = row()
        .key(format!("{prefix}:tabs"))
        .role(Role::TabList)
        .arrow_nav(Nav::Horizontal)
        .align(Align::Center)
        .gap(2.0)
        // In the one bar of a compact window the bar has the room at the ends.
        .pad_xy(if compact { 0.0 } else { 6.0 }, 0.0)
        .min_w(0.0);
    if let Some(name) = name {
        strip = strip.label(name);
    }
    if !compact {
        strip = strip.grow(1.0);
    }
    for (i, tab) in tabs.into_iter().enumerate() {
        let on = i == active;
        let mut item = row()
            .key(format!("{prefix}:tab:{}", tab.id))
            .h(28.0)
            .align(Align::Center)
            .gap(6.0)
            .pad_xy(12.0, 0.0)
            .radius(t.radii.small)
            .min_w(0.0)
            .fill(if on { c.page } else { c.page.with_alpha(0.0) })
            .hover_fill(if on {
                hover_surface(t, c.page)
            } else {
                hover(t)
            })
            .pressed_fill(if on { held_surface(t, c.page) } else { held(t) })
            .animate(quick(t))
            .child(
                text(tab.title.clone())
                    .font_size(t.text.xs.size)
                    .weight(t.text.weight.medium)
                    .color(if on { c.text_strong } else { c.text_muted })
                    .max_lines(1),
            );
        item = if compact {
            item.max_w(110.0)
        } else {
            item.w(160.0).shrink(1.0)
        };
        if on {
            item = item.border(1.0, c.line);
        }
        if let Some(f) = on_tab.clone() {
            let id = tab.id;
            item = pressable(t, item, false).on_press_with(move |s, a| f(s, a, id.clone()));
        }
        strip = strip.child(item.role(Role::Tab).label(tab.title).selected(on));
    }
    strip
}

/// A browser window round any element.
pub struct BrowserFrame<S> {
    key: Key,
    content: El<S>,
    labels: BrowserLabels,
    address: String,
    tabs: Vec<BrowserTab>,
    active: usize,
    style: BrowserStyle,
    on_tab: Option<Handler<S, String>>,
    back: Option<Action<S>>,
    forward: Option<Action<S>>,
    reload: Option<Action<S>>,
    controls: WindowControls,
    w: f32,
    h: f32,
    scale: f32,
}

window_options!(BrowserFrame);

impl<S: 'static> BrowserFrame<S> {
    /// A browser showing `content` at `address`.
    pub fn new(
        key: impl Into<Key>,
        address: impl Into<String>,
        labels: BrowserLabels,
        content: El<S>,
    ) -> BrowserFrame<S> {
        BrowserFrame {
            key: key.into(),
            content,
            labels,
            address: address.into(),
            tabs: Vec::new(),
            active: 0,
            style: BrowserStyle::Tabbed,
            on_tab: None,
            back: None,
            forward: None,
            reload: None,
            controls: WindowControls::DotsStart,
            w: 720.0,
            h: 440.0,
            scale: 1.0,
        }
    }

    /// The open tabs, the one at `active` shown.
    pub fn tabs(mut self, tabs: impl IntoIterator<Item = BrowserTab>, active: usize) -> Self {
        self.tabs = tabs.into_iter().collect();
        self.active = active.min(self.tabs.len().saturating_sub(1));
        self
    }

    /// The layout of its bars.
    pub fn style(mut self, style: BrowserStyle) -> Self {
        self.style = style;
        self
    }

    /// Called with the id of a tab that is pressed.
    pub fn on_tab(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_tab = Some(Rc::new(f));
        self
    }

    /// Lets the arrow back be pressed.
    pub fn on_back(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.back = Some(Rc::new(f));
        self
    }

    /// Lets the arrow forward be pressed.
    pub fn on_forward(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.forward = Some(Rc::new(f));
        self
    }

    /// Lets the page be loaded again.
    pub fn on_reload(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.reload = Some(Rc::new(f));
        self
    }

    /// Builds the window.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let prefix = self.key.to_string();
        let l = self.labels;
        // An arrow or reload: a button when it does something, else dimmed.
        let tool = |id: &str, name: String, glyph: Builtin, action: Option<Action<S>>| -> El<S> {
            let live = action.is_some();
            let face = row()
                .key(format!("{prefix}:{id}"))
                .size(TOOL, TOOL)
                .shrink(0.0)
                .radius(t.radii.small)
                .align(Align::Center)
                .justify(Justify::Center)
                .child(
                    icon(glyph)
                        .size(15.0)
                        .color(if live { c.text_muted } else { c.text_faint })
                        .el()
                        .a11y_hidden(true),
                );
            match action {
                Some(f) => pressable(t, face, false)
                    .role(Role::Button)
                    .label(name)
                    .hover_fill(hover(t))
                    .pressed_fill(held(t))
                    .press(t, Press::Compact)
                    .on_press_with(move |s, a| f(s, a)),
                None => face.a11y_hidden(true),
            }
        };
        let arrows = row()
            .shrink(0.0)
            .gap(2.0)
            .child(tool("back", l.back, Builtin::ChevronLeft, self.back))
            .child(tool(
                "forward",
                l.forward,
                Builtin::ChevronRight,
                self.forward,
            ));
        let reload = tool("reload", l.reload, Builtin::Refresh, self.reload);
        let address = row()
            .h(28.0)
            .grow(1.0)
            .min_w(0.0)
            .max_w(460.0)
            .align(Align::Center)
            .justify(Justify::Center)
            .gap(6.0)
            .pad_xy(12.0, 0.0)
            .radius(t.radii.pill)
            .fill(c.page)
            .border(1.0, c.line)
            .role(Role::Group)
            .label(l.address)
            .value_text(self.address.clone())
            .child(
                icon(Builtin::Lock)
                    .size(11.0)
                    .color(c.text_faint)
                    .el()
                    .a11y_hidden(true),
            )
            .child(
                text(self.address)
                    .font_size(t.text.xs.size)
                    .color(c.text_body)
                    .max_lines(1),
            );
        // In a bar `height` px high the tools are as far from its ends as from its top.
        let toolbar = |height: f32, first: El<S>, address: El<S>, last: El<S>| {
            row()
                .grow(1.0)
                .min_w(0.0)
                .align(Align::Center)
                .gap(8.0)
                .pad_xy((height - TOOL) * 0.5, 0.0)
                .child(first)
                .child(
                    row()
                        .grow(1.0)
                        .min_w(0.0)
                        .justify(Justify::Center)
                        .child(address),
                )
                .child(last)
        };
        let strip = |compact: bool| {
            (!self.tabs.is_empty()).then(|| {
                tab_strip(
                    t,
                    &prefix,
                    Some(l.tabs.clone()),
                    self.tabs,
                    self.active,
                    self.on_tab,
                    compact,
                )
            })
        };
        let mut parts = Vec::new();
        match self.style {
            BrowserStyle::Tabbed => {
                let mut top = row().grow(1.0).min_w(0.0).align(Align::Center);
                if let Some(strip) = strip(false) {
                    top = top.child(strip);
                }
                parts.push(bar(t, self.controls, 40.0, top));
                parts.push(
                    row()
                        .w_full()
                        .h(40.0)
                        .shrink(0.0)
                        .fill(c.sunken)
                        .child(toolbar(40.0, arrows, address, reload)),
                );
            }
            BrowserStyle::Compact => {
                let last = row().align(Align::Center).min_w(0.0).gap(4.0).child(reload);
                let last = match strip(true) {
                    Some(strip) => last.child(strip),
                    None => last,
                };
                let tools = toolbar(44.0, arrows, address, last);
                parts.push(bar(t, self.controls, 44.0, tools));
            }
            BrowserStyle::Minimal => {
                let mid = row()
                    .grow(1.0)
                    .min_w(0.0)
                    .justify(Justify::Center)
                    .pad_xy(48.0, 0.0)
                    .child(address);
                parts.push(bar(t, self.controls, 40.0, mid));
            }
        }
        parts.push(line_under(t));
        parts.push(room(self.content));
        window(t, self.key, self.w, self.h, self.scale, parts)
    }
}
