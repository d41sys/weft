//! `WEFT_HEADLESS=1 WEFT_SCRIPT=<file>`: runs the app without a window,
//! drives it with a harness script and renders offscreen.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use weft_base::Size;
use weft_gfx::{FrameStats, Renderer, RgbaImage};
use weft_harness::{Harness, Host};
use weft_ui::{Clipboard, Ui};

use crate::control::reply_line;
use crate::gpu::Gpu;
use crate::mac;
use crate::state::{Core, Rt};
use crate::{App, Proxy, WindowOptions};

/// Scale of the offscreen window: screenshots are retina size.
const SCALE: f32 = 2.0;

/// A clipboard that stays inside the process, so scripts never touch the real pasteboard.
#[derive(Default)]
struct MemClipboard(Option<String>);

impl Clipboard for MemClipboard {
    fn get(&mut self) -> Option<String> {
        self.0.clone()
    }
    fn set(&mut self, text: String) {
        self.0 = Some(text);
    }
}

struct HeadlessHost<A: App> {
    rt: Rt<A>,
    gpu: Gpu,
    renderer: Renderer,
    stats: FrameStats,
}

impl<A: App> Host for HeadlessHost<A> {
    fn ui(&mut self) -> &mut Ui {
        &mut self.rt.core.ui
    }

    fn pump(&mut self) {
        self.rt.deliver();
        let out = self.rt.begin_frame(Instant::now());
        self.rt.deliver();
        let ui = &mut self.rt.core.ui;
        self.renderer
            .render_to_image(&self.gpu.device, &self.gpu.queue, ui.fonts(), &out.list);
        self.stats = self.renderer.last_stats();
    }

    fn screenshot(&mut self) -> RgbaImage {
        self.rt.deliver();
        let out = self.rt.begin_frame(Instant::now());
        let ui = &mut self.rt.core.ui;
        let image =
            self.renderer
                .render_to_image(&self.gpu.device, &self.gpu.queue, ui.fonts(), &out.list);
        self.stats = self.renderer.last_stats();
        image
    }

    fn resize(&mut self, size: Size) {
        self.rt.core.ui.set_viewport(size, SCALE);
        self.rt.core.want_frame = true;
    }

    fn render_stats(&self) -> FrameStats {
        self.stats
    }

    fn wait(&mut self, d: Duration) {
        let end = Instant::now() + d;
        loop {
            self.pump();
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            std::thread::sleep(left.min(Duration::from_millis(16)));
        }
    }
}

pub fn run<A: App>(options: WindowOptions, app: A) -> Result<(), String> {
    let path = std::env::var_os("WEFT_SCRIPT")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .ok_or("WEFT_HEADLESS needs WEFT_SCRIPT=<file>")?;
    let script = std::fs::read_to_string(&path)
        .map_err(|e| format!("cannot read {}: {e}", path.display()))?;

    let gpu = Gpu::headless()?;
    let renderer = Renderer::new(&gpu.device, &gpu.queue, wgpu::TextureFormat::Rgba8Unorm);

    let theme = mac::system_theme();
    let mut ui = Ui::new();
    ui.set_viewport(options.size, SCALE);
    ui.set_theme(theme);
    ui.set_clipboard(Box::new(MemClipboard::default()));
    if options.transparent || options.material.is_some() {
        ui.set_clear_color(weft_base::Color::TRANSPARENT);
    }
    let mut rt = Rt {
        app,
        core: Core::new(ui, Proxy::new(None), theme),
    };
    rt.init();
    rt.deliver();

    let mut host = HeadlessHost {
        rt,
        gpu,
        renderer,
        stats: FrameStats::default(),
    };
    let mut harness = Harness::new();
    for (index, line) in script.lines().enumerate() {
        let result = harness.run(&mut host, line);
        let trimmed = line.trim();
        match result {
            Ok(value) => {
                if !trimmed.is_empty() && !trimmed.starts_with('#') {
                    println!("{}", reply_line(Ok(value)));
                }
            }
            Err(message) => {
                println!("{}", reply_line(Err(message.clone())));
                eprintln!("{}:{}: {message}", path.display(), index + 1);
                std::process::exit(1);
            }
        }
    }
    Ok(())
}
