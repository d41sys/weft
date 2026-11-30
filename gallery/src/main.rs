//! weft-gallery: every weft feature on one window.
//!
//! Windowed:  `cargo run -p weft-gallery`
//! Headless:  `WEFT_HEADLESS=1 WEFT_SCRIPT=gallery/scripts/smoke.weft cargo run -p weft-gallery`
//! Live harness: `WEFT_CONTROL=/tmp/weft.sock cargo run -p weft-gallery`, then send commands to the socket.

use std::time::Duration;

use weft_platform::{
    App, Cx, Material, Point, Size, ThemeMode, Titlebar, UiEvent, WindowEvent, WindowOptions, run,
};
use weft_ui::{Key, NodeId, Ui};

const CSS: &str = include_str!("gallery.css");

/// A small star, drawn from SVG and registered as an image.
const STAR_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#ffb340"/><stop offset="1" stop-color="#ff375f"/></linearGradient></defs><path fill="url(#g)" d="M12 2l2.9 6.6 7.1.7-5.3 4.8 1.5 7-6.2-3.7-6.2 3.7 1.5-7L2 9.3l7.1-.7z"/></svg>"##;

/// Sidebar sections: (page id, label).
const PAGES: &[(&str, &str)] = &[
    ("controls", "Controls"),
    ("layout", "Flex and grid"),
    ("list", "Long list"),
    ("glass", "Glass and paint"),
    ("motion", "Motion"),
    ("type", "Typography"),
    ("icons", "Images"),
];

/// Row height of the long list, px.
const ROW_HEIGHT: f32 = 36.0;

const MATERIALS: &[Option<Material>] = &[
    Some(Material::Sidebar),
    Some(Material::HudWindow),
    Some(Material::UnderWindowBackground),
    None,
];

enum Message {
    /// Sent from a worker thread through `Proxy`.
    Pong(u32),
}

struct Gallery {
    status: NodeId,
    count: NodeId,
    volume_out: NodeId,
    size: NodeId,
    list: NodeId,
    clicks: u32,
    pings: u32,
    material: usize,
}

impl Gallery {
    fn new() -> Gallery {
        Gallery {
            status: NodeId::default(),
            count: NodeId::default(),
            volume_out: NodeId::default(),
            size: NodeId::default(),
            list: NodeId::default(),
            clicks: 0,
            pings: 0,
            material: 0,
        }
    }

    fn say(&self, ui: &mut Ui, text: &str) {
        ui.set_text(self.status, text);
    }

    fn show(&self, ui: &mut Ui, page: &str) {
        for (id, _) in PAGES {
            if let Some(nav) = ui.query(&format!("#nav-{id}")) {
                ui.set_class(nav, "active", *id == page);
            }
            if let Some(section) = ui.query(&format!("#page-{id}")) {
                ui.set_class(section, "active", *id == page);
            }
        }
        if let Some(content) = ui.query("#content") {
            ui.scroll_to(content, Point::ZERO, false);
        }
    }

    /// Status text for a form control event: `name = value`.
    fn control_text(ui: &Ui, node: NodeId, value: &str) -> String {
        let name = ui.attr(node, "name").unwrap_or("control").to_string();
        match ui.attr(node, "type") {
            Some("checkbox") => format!("{name} = {}", if ui.checked(node) { "on" } else { "off" }),
            Some("radio") => format!("{name} = {}", ui.attr(node, "value").unwrap_or(value)),
            _ => format!("{name} = {value}"),
        }
    }
}

impl App for Gallery {
    type Message = Message;

    fn init(&mut self, cx: &mut Cx<'_, Message>) {
        let ui = cx.ui();
        let (_, errors) = ui.add_sheet("gallery", CSS);
        for e in errors {
            eprintln!("gallery.css:{}:{}: {}", e.line, e.column, e.message);
        }
        if let Err(e) = ui.register_image("icon-star", STAR_SVG.as_bytes().to_vec()) {
            eprintln!("icon-star: {e}");
        }
        let body = ui.body();
        ui.append_html(body, &page_html());
        self.status = ui.query("#status-text").unwrap_or_default();
        self.count = ui.query("#count").unwrap_or_default();
        self.volume_out = ui.query("#volume-out").unwrap_or_default();
        self.size = ui.query("#size").unwrap_or_default();
        self.list = ui.query("#list").unwrap_or_default();
        let size = ui.viewport();
        ui.set_text(
            self.size,
            &format!("{} × {}", size.w.round(), size.h.round()),
        );
    }

    fn event(&mut self, cx: &mut Cx<'_, Message>, event: UiEvent) {
        match event {
            UiEvent::Action { action, .. } => match action.as_str() {
                a if a.starts_with("nav:") => {
                    let page = &a["nav:".len()..];
                    self.show(cx.ui(), page);
                    self.say(cx.ui(), &format!("page: {page}"));
                }
                "count" => {
                    self.clicks += 1;
                    let ui = cx.ui();
                    ui.set_text(self.count, &self.clicks.to_string());
                    self.say(ui, &format!("clicked {} times", self.clicks));
                }
                "theme" => {
                    let ui = cx.ui();
                    let next = match ui.theme() {
                        ThemeMode::Dark => ThemeMode::Light,
                        ThemeMode::Light => ThemeMode::Dark,
                    };
                    ui.set_theme(next);
                    self.say(ui, &format!("theme: {next:?}"));
                }
                "material" => {
                    self.material = (self.material + 1) % MATERIALS.len();
                    let material = MATERIALS[self.material];
                    cx.set_material(material);
                    self.say(cx.ui(), &format!("material: {material:?}"));
                }
                "devtools" => cx.toggle_devtools(),
                "ping" => {
                    self.pings += 1;
                    let n = self.pings;
                    let proxy = cx.proxy();
                    std::thread::spawn(move || {
                        std::thread::sleep(Duration::from_millis(200));
                        proxy.send(Message::Pong(n));
                    });
                    self.say(cx.ui(), "message sent from a worker thread");
                }
                "move" => {
                    let ui = cx.ui();
                    if let Some(ball) = ui.query(".ball") {
                        let moved = ui.has_class(ball, "moved");
                        ui.set_class(ball, "moved", !moved);
                    }
                    self.say(ui, "spring: transform with spring(0.5s 0.45)");
                }
                other => self.say(cx.ui(), &format!("action: {other}")),
            },
            UiEvent::Input { node, value } | UiEvent::Change { node, value } => {
                let ui = cx.ui();
                let text = Gallery::control_text(ui, node, &value);
                if ui.attr(node, "name") == Some("volume") {
                    ui.set_text(self.volume_out, &value);
                }
                self.say(ui, &text);
            }
            UiEvent::Submit { node, value } => {
                let ui = cx.ui();
                let name = ui.attr(node, "name").unwrap_or("input").to_string();
                self.say(ui, &format!("submitted {name}: {value}"));
            }
            UiEvent::Scroll { node, offset } if node == self.list => {
                let row = (offset.y / ROW_HEIGHT).floor() as i32 + 1;
                self.say(cx.ui(), &format!("list: first visible row {row}"));
            }
            UiEvent::FileDrop { paths, .. } => {
                self.say(cx.ui(), &format!("dropped {} file(s)", paths.len()))
            }
            UiEvent::ContextMenu { pos, .. } => self.say(
                cx.ui(),
                &format!("context menu at {:.0}, {:.0}", pos.x, pos.y),
            ),
            UiEvent::KeyDown {
                key: Key::Escape, ..
            } => cx.ui().focus(None),
            _ => {}
        }
    }

    fn message(&mut self, cx: &mut Cx<'_, Message>, message: Message) {
        match message {
            Message::Pong(n) => self.say(
                cx.ui(),
                &format!("message #{n} arrived from the worker thread"),
            ),
        }
    }

    fn window_event(&mut self, cx: &mut Cx<'_, Message>, event: WindowEvent) {
        match event {
            WindowEvent::Resized(size) => cx.ui().set_text(
                self.size,
                &format!("{} × {}", size.w.round(), size.h.round()),
            ),
            WindowEvent::SystemTheme(mode) => {
                let ui = cx.ui();
                self.say(ui, &format!("system theme changed to {mode:?}"));
            }
            WindowEvent::Focused(_) | WindowEvent::ScaleChanged(_) => {}
        }
    }
}

fn page_html() -> String {
    let mut nav = String::new();
    for (i, (id, label)) in PAGES.iter().enumerate() {
        let active = if i == 0 { " active" } else { "" };
        nav.push_str(&format!(r#"<button id="nav-{id}" class="nav-item{active}" data-action="nav:{id}">{label}</button>"#));
    }

    let mut rows = String::new();
    for i in 1..=500 {
        rows.push_str(&format!(r#"<div class="list-row"><span class="idx">{i}</span><span>Row {i}: item with a short description</span></div>"#));
    }

    let mut weights = String::new();
    for w in [100, 300, 400, 500, 600, 700, 900] {
        weights.push_str(&format!(
            r#"<p style="font-weight: {w}">Weight {w}: The quick brown fox</p>"#
        ));
    }

    format!(
        r##"
<div id="app">
  <aside id="sidebar">
    <div class="strip"></div>
    <div class="brand">weft gallery</div>
    <nav>{nav}</nav>
  </aside>
  <div id="main">
    <header id="titlebar">
      <div class="title">A small engine for native apps, in Rust</div>
      <div class="spacer"></div>
      <div class="actions">
        <button class="btn" data-action="material">Material</button>
        <button class="btn" data-action="theme">Light / dark</button>
        <button class="btn primary" id="btn-devtools" data-action="devtools">Devtools</button>
      </div>
    </header>
    <div id="content">
      <section id="page-controls" class="page active">
        <h1>Controls</h1>
        <div class="card">
          <h2>Buttons</h2>
          <div class="row-wrap">
            <button id="btn-count" class="btn primary" data-action="count">Clicked <b id="count">0</b> times</button>
            <button class="btn spring" data-action="spring">Spring</button>
            <button class="btn ghost" data-action="ghost">Ghost</button>
            <button class="btn" disabled>Disabled</button>
            <button id="btn-ping" class="btn" data-action="ping">Message from a thread</button>
          </div>
        </div>
        <div class="card">
          <h2>Text</h2>
          <div class="field"><label for="name">Name (Enter submits)</label>
            <input id="name" name="name" type="text" placeholder="Your name"></div>
          <div class="field"><label for="notes">Notes (Enter submits, Shift+Enter adds a line)</label>
            <textarea id="notes" name="notes" data-submit="true" placeholder="Write something"></textarea></div>
        </div>
        <div class="card">
          <h2>Choices</h2>
          <div class="field">
            <label class="check"><input id="notify" name="notify" type="checkbox" checked> Notifications</label>
          </div>
          <div class="field">
            <div class="label">Size</div>
            <div class="row-wrap">
              <label class="check"><input id="size-s" type="radio" name="size" value="small"> Small</label>
              <label class="check"><input id="size-m" type="radio" name="size" value="medium" checked> Medium</label>
              <label class="check"><input id="size-l" type="radio" name="size" value="large"> Large</label>
            </div>
          </div>
          <div class="field"><label for="flavor">Flavour</label>
            <select id="flavor" name="flavor">
              <option value="vanilla">Vanilla</option>
              <option value="chocolate">Chocolate</option>
              <option value="pistachio">Pistachio</option>
            </select></div>
          <div class="field"><label for="volume">Volume</label>
            <div class="slider"><input id="volume" name="volume" type="range" min="0" max="100" value="40"><span id="volume-out">40</span></div></div>
        </div>
      </section>

      <section id="page-layout" class="page">
        <h1>Flex and grid</h1>
        <div class="card">
          <h2>Flex</h2>
          <div class="flex-demo"><div class="box g1">flex: 1</div><div class="box g2">flex: 2</div><div class="box fixed">120 px</div></div>
          <div class="flex-wrap-demo">
            <span class="chip">wrap</span><span class="chip">items</span><span class="chip">onto</span><span class="chip">new</span>
            <span class="chip">lines</span><span class="chip">when</span><span class="chip">the</span><span class="chip">row</span>
            <span class="chip">is</span><span class="chip">full</span><span class="chip">and</span><span class="chip">keep</span>
            <span class="chip">going</span><span class="chip">until</span><span class="chip">they</span><span class="chip">fit</span>
          </div>
        </div>
        <div class="card">
          <h2>Grid</h2>
          <div class="grid-demo">
            <div class="box wide">span 2 columns</div>
            <div class="box tall">span 2 rows</div>
            <div class="box">a</div><div class="box">b</div>
            <div class="box">c</div><div class="box wide">span 2 columns</div>
          </div>
        </div>
      </section>

      <section id="page-list" class="page">
        <h1>Long list</h1>
        <p>500 rows in a scroll container; wheel and trackpad scroll it.</p>
        <div id="list" class="list">{rows}</div>
      </section>

      <section id="page-glass" class="page">
        <h1>Glass and paint</h1>
        <div class="card">
          <h2>backdrop-filter: blur(20px) saturate(1.6)</h2>
          <div class="stage">
            <div class="blob b1"></div><div class="blob b2"></div><div class="blob b3"></div>
            <div id="glass-card" class="glass"><h3>Frosted glass</h3><p>The shapes behind this card are blurred and saturated by the renderer, not by the window.</p></div>
          </div>
        </div>
        <div class="card">
          <h2>Gradients and shadows</h2>
          <div class="swatches">
            <div class="swatch sw-grad"></div><div class="swatch sw-radial"></div><div class="swatch sw-stripes"></div>
            <div class="swatch sw-shadow"></div><div class="swatch sw-inset"></div>
          </div>
        </div>
      </section>

      <section id="page-motion" class="page">
        <h1>Motion</h1>
        <div class="card">
          <h2>Keyframes</h2>
          <div class="motion">
            <div class="spinner"></div>
            <div class="pulse-dot"></div>
            <div class="progress"><div class="bar"></div></div>
          </div>
        </div>
        <div class="card">
          <h2>Spring transition</h2>
          <button id="btn-move" class="btn primary" data-action="move">Move the ball</button>
          <div class="track"><div class="ball"></div></div>
        </div>
      </section>

      <section id="page-type" class="page">
        <h1>Typography</h1>
        <div class="card"><h2>Weights</h2><div class="weights">{weights}</div></div>
        <div class="card">
          <h2>Sizes</h2>
          <div class="sizes"><span style="font-size: 11px">11</span><span style="font-size: 14px">14</span><span style="font-size: 18px">18</span><span style="font-size: 24px">24</span><span style="font-size: 34px">34</span></div>
        </div>
        <div class="card">
          <h2>Overflow</h2>
          <p class="ellipsis">This single line is far too long for its box and ends in an ellipsis.</p>
          <p class="clamp">This paragraph is clamped to two lines. It keeps going with more and more words so that the third line is cut off and replaced by an ellipsis at the end of the second.</p>
        </div>
        <div class="card">
          <h2>Inline</h2>
          <p>Mixed <b>bold</b>, <i>italic</i>, <code>code</code> and <a href="https://example.com">a link</a> in one paragraph that wraps across lines when the window is narrow.</p>
        </div>
      </section>

      <section id="page-icons" class="page">
        <h1>Images</h1>
        <div class="card">
          <h2>SVG registered with register_image</h2>
          <div class="icons">
            <img src="icon-star" width="24" height="24"><img src="icon-star" width="48" height="48"><img src="icon-star" width="96" height="96">
          </div>
        </div>
      </section>
    </div>
    <footer id="statusbar">
      <span id="status-text" class="grow">Ready</span>
      <span id="size"></span>
    </footer>
  </div>
</div>
"##
    )
}

fn main() {
    let options = WindowOptions {
        title: "weft gallery".to_string(),
        size: Size::new(1100.0, 760.0),
        min_size: Some(Size::new(720.0, 480.0)),
        transparent: true,
        material: Some(Material::Sidebar),
        titlebar: Titlebar::Transparent {
            traffic_lights: Some(Point::new(18.0, 26.0)),
        },
        ..WindowOptions::default()
    };
    if let Err(e) = run(options, Gallery::new()) {
        eprintln!("weft-gallery: {e}");
        std::process::exit(1);
    }
}
