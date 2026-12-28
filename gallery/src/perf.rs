//! What each page of the gallery costs: the time to build, lay out and paint it, and the frames
//! it asks for once it is at rest. A page at rest that asks for frames keeps the machine awake
//! for nothing that changes; the guard below holds every page to none but the ones that show
//! something that moves for ever.
//!
//! ```text
//! cargo test --release -p weft-gallery -- --ignored --nocapture perf_report
//! cargo test --release -p weft-gallery -- --ignored --nocapture perf_moves
//! cargo test --release -p weft-gallery -- --ignored --nocapture perf_draw
//! ```

use std::cell::RefCell;
use std::io::Write;
use std::process::Command;
use std::rc::Rc;
use std::time::{Duration, Instant};

use weft::{Cx, El, Runtime, Theme, el, wrap_row};

use crate::catalog::{ENTRIES, Entry, find};
use crate::{App, setup, sidebar, view};

const STEP: f32 = 1.0 / 60.0;

/// The page a page under test is gone to from, as a reader goes to it: a page shown in the
/// first frame of a runtime does not play what it has to play when it comes in (`enter`).
/// Nothing on it moves.
const START: [&str; 2] = ["spacing", "border"];

/// The lines of the frame trace, kept to be read back.
#[derive(Clone, Default)]
struct Lines(Rc<RefCell<Vec<u8>>>);

impl Write for Lines {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.borrow_mut().extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Lines {
    fn take(&self) -> Vec<serde_json::Value> {
        let bytes = std::mem::take(&mut *self.0.borrow_mut());
        String::from_utf8_lossy(&bytes)
            .lines()
            .filter_map(|l| serde_json::from_str(l).ok())
            .collect()
    }
}

/// `entry`'s page in the first frame of a new runtime.
fn first(entry: &'static Entry) -> Runtime<App> {
    let mut rt = Runtime::new(App::new(entry), view, (1100.0, 900.0), 1.0, false);
    setup(&mut rt, false);
    rt
}

/// `entry`'s page gone to from the `START` page, as a reader comes to it, and settled.
pub(crate) fn page(entry: &'static Entry) -> Runtime<App> {
    let start = START.iter().find(|id| **id != entry.id).expect("two pages");
    let mut rt = first(find(start).expect("the start page is a page"));
    rt.frame();
    rt.update(|s, a| s.go(entry, a));
    settle(&mut rt);
    rt
}

/// The CPU time the process has used so far, every thread, user and system, to 10 ms. Read
/// from `ps`, since the gallery runs no unsafe code to ask the kernel itself.
fn cpu() -> Duration {
    let out = Command::new("ps")
        .args(["-o", "cputime=", "-p", &std::process::id().to_string()])
        .output()
        .expect("ps runs");
    let text = String::from_utf8_lossy(&out.stdout);
    let secs = text
        .trim()
        .split(':')
        .try_fold(0.0, |acc, part| part.parse::<f64>().map(|v| acc * 60.0 + v))
        .unwrap_or_else(|_| panic!("ps said {text:?}"));
    Duration::from_secs_f64(secs)
}

/// Milliseconds of CPU and of the wall clock `work` takes.
fn timed(work: impl FnOnce()) -> (f64, f64) {
    let (cpu0, wall) = (cpu(), Instant::now());
    work();
    let wall = wall.elapsed().as_secs_f64() * 1e3;
    ((cpu() - cpu0).as_secs_f64() * 1e3, wall)
}

/// Steps the page at 60 Hz until nothing but what moves for ever is moving, for at most three
/// seconds of its clock.
pub(crate) fn settle(rt: &mut Runtime<App>) {
    rt.frame();
    for _ in 0..180 {
        if !rt.is_settling() {
            break;
        }
        rt.advance(STEP);
        rt.frame();
    }
}

/// What the page does at rest in `seconds` of its clock, run as a window would: a frame at the
/// display's rate while something moves, else at the next timer or step, else none.
struct Idle {
    frames: u32,
    views: u64,
    layouts: u64,
    busy: Duration,
    /// Of the frames' own trace: view, layout and paint, in milliseconds.
    view_ms: f64,
    layout_ms: f64,
    paint_ms: f64,
    awake: Vec<String>,
}

fn idle(rt: &mut Runtime<App>, seconds: f32) -> Idle {
    let lines = Lines::default();
    rt.trace_frames(Some(Box::new(lines.clone())));
    let views = rt.stats().views_run;
    let (mut t, mut frames, mut busy) = (0.0, 0, Duration::ZERO);
    loop {
        let dt = if rt.is_animating() {
            rt.frame_delay().unwrap_or(STEP)
        } else {
            match rt.timer_delay() {
                Some(d) => d.max(0.001),
                None => break,
            }
        };
        if t + dt > seconds {
            break;
        }
        let at = Instant::now();
        rt.advance(dt);
        rt.frame();
        busy += at.elapsed();
        frames += 1;
        t += dt;
    }
    rt.trace_frames(None);
    let lines = lines.take();
    let sum = |f: &dyn Fn(&serde_json::Value) -> f64| lines.iter().map(f).sum::<f64>();
    let (view_ms, layout_ms, paint_ms) = (
        sum(&|l| ms(l, "view")),
        sum(&|l| layout_ms(l)),
        sum(&|l| ms(l, "paint")),
    );
    let layouts = sum(&|l| l["layouts"].as_f64().unwrap_or(0.0)) as u64;
    let mut awake: Vec<String> = lines
        .iter()
        .flat_map(|l| l["awake"].as_array().cloned().unwrap_or_default())
        .filter_map(|v| v.as_str().map(str::to_string))
        .collect();
    awake.sort();
    awake.dedup();
    if rt.timer_delay().is_some() && frames > 0 {
        awake.push("timer".into());
    }
    Idle {
        frames,
        views: rt.stats().views_run - views,
        layouts,
        busy,
        view_ms,
        layout_ms,
        paint_ms,
        awake,
    }
}

fn ms(line: &serde_json::Value, phase: &str) -> f64 {
    line[phase].as_f64().unwrap_or(0.0)
}

/// The phases of a frame that place the nodes: the rows, the flex tree, the solve, reading it
/// back and settling scroll views.
fn layout_ms(line: &serde_json::Value) -> f64 {
    ["rows", "place", "solve", "collect", "settle"]
        .iter()
        .map(|p| ms(line, p))
        .sum()
}

/// The layers (`PushLayer`) the page's display list opens: each is an offscreen texture.
fn layers(rt: &mut Runtime<App>) -> usize {
    rt.frame()
        .cmds
        .iter()
        .filter(|c| matches!(c, weft_gfx::Cmd::PushLayer(_)))
        .count()
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    v[v.len() / 2]
}

/// 300 cells at half opacity, each one shape: drawn fainter with no layer each.
fn faded_cells(_: &(), _: &Cx) -> El<()> {
    let mut out = wrap_row().w(1100.0);
    for i in 0..300 {
        let shade = (i % 10) as f32 / 10.0;
        out = out.child(
            el().size(40.0, 24.0)
                .radius(4.0)
                .fill(weft::Color::new(shade, 0.4, 1.0 - shade, 1.0))
                .opacity(0.5),
        );
    }
    out
}

/// One page's row of the report.
struct Row {
    id: &'static str,
    layers: usize,
    /// Of the first frame of a new runtime, the median of five: the whole frame, then its view,
    /// layout and paint, in milliseconds of the wall clock.
    cold: [f64; 4],
    rest: Idle,
    /// Milliseconds of CPU the page took in its ten seconds at rest.
    rest_cpu: f64,
}

/// The report: for each page, the median of five first frames (view, layout and paint of the
/// whole page in a new runtime) and its phases, then what it does in ten seconds at rest once
/// it is gone to from another page; then the sidebar, a spinner and 300 faded cells alone. CPU
/// is the process's, all threads; the rest is the wall clock.
#[test]
#[ignore = "a report, run in release by hand"]
fn perf_report() {
    // The fonts and the icons are loaded once for the process: not counted in any page.
    settle(&mut first(&ENTRIES[0]));
    let (cold_cpu, cold_wall) = timed(|| {
        for entry in ENTRIES.iter() {
            first(entry).frame();
        }
    });
    let mut rows = Vec::new();
    for entry in ENTRIES.iter() {
        let mut cold = [Vec::new(), Vec::new(), Vec::new(), Vec::new()];
        for _ in 0..5 {
            let mut rt = first(entry);
            let lines = Lines::default();
            rt.trace_frames(Some(Box::new(lines.clone())));
            let at = Instant::now();
            rt.frame();
            cold[0].push(at.elapsed().as_secs_f64() * 1e3);
            rt.trace_frames(None);
            let l = &lines.take()[0];
            cold[1].push(ms(l, "view"));
            cold[2].push(layout_ms(l));
            cold[3].push(ms(l, "paint"));
        }
        let mut rt = page(entry);
        let layers = layers(&mut rt);
        // A page that asks for nothing at rest does no work in it: `ps` is asked only of the
        // others, so that its 10 ms steps add up over few pages.
        let awake = rt.is_animating() || rt.timer_delay().is_some();
        let before = awake.then(cpu);
        let rest = idle(&mut rt, 10.0);
        let rest_cpu = before.map_or(0.0, |b| (cpu() - b).as_secs_f64() * 1e3);
        rows.push(Row {
            id: entry.id,
            layers,
            cold: cold.map(median),
            rest,
            rest_cpu,
        });
    }
    rows.sort_by(|a, b| b.cold[0].total_cmp(&a.cold[0]));
    println!("| page | frame ms | view | layout | paint | layers |");
    println!("|---|---:|---:|---:|---:|---:|");
    for r in rows.iter().take(25) {
        let [f, v, l, p] = r.cold;
        println!(
            "| {} | {f:.2} | {v:.2} | {l:.2} | {p:.2} | {} |",
            r.id, r.layers
        );
    }
    let layers: usize = rows.iter().map(|r| r.layers).sum();
    rows.sort_by(|a, b| b.layers.cmp(&a.layers));
    println!(
        "most layers: {:?}",
        rows.iter()
            .take(8)
            .map(|r| (r.id, r.layers))
            .collect::<Vec<_>>()
    );
    rows.sort_by(|a, b| b.rest.frames.cmp(&a.rest.frames));
    println!(
        "\n| page | idle frames /10 s | views | layouts | CPU ms | busy ms | view | layout | paint | awake |"
    );
    println!("|---|---:|---:|---:|---:|---:|---:|---:|---:|---|");
    for r in rows.iter().filter(|r| r.rest.frames > 0) {
        let i = &r.rest;
        println!(
            "| {} | {} | {} | {} | {:.0} | {:.1} | {:.1} | {:.1} | {:.1} | {} |",
            r.id,
            i.frames,
            i.views,
            i.layouts,
            r.rest_cpu,
            i.busy.as_secs_f64() * 1e3,
            i.view_ms,
            i.layout_ms,
            i.paint_ms,
            i.awake.join(",")
        );
    }

    let spinner = rows
        .iter()
        .find(|r| r.id == "spinner")
        .expect("a spinner page");
    let spinner_view = spinner.rest.view_ms / spinner.rest.views.max(1) as f64;

    let app = App::new(&ENTRIES[0]);
    let theme = Theme::light();
    let cx = Cx::new(&theme, (1100.0, 900.0), 1.0, false);
    const BUILDS: u32 = 2000;
    let (sidebar_cpu, sidebar_wall) = timed(|| {
        for _ in 0..BUILDS {
            std::hint::black_box(sidebar(&app, &cx));
        }
    });

    let mut faded = Runtime::new((), faded_cells, (1100.0, 900.0), 1.0, false);
    let faded_layers = faded
        .frame()
        .cmds
        .iter()
        .filter(|c| matches!(c, weft_gfx::Cmd::PushLayer(_)))
        .count();
    let faded_paint = median(
        (0..5)
            .map(|_| {
                let mut rt = Runtime::new((), faded_cells, (1100.0, 900.0), 1.0, false);
                let lines = Lines::default();
                rt.trace_frames(Some(Box::new(lines.clone())));
                rt.frame();
                ms(&lines.take()[0], "paint")
            })
            .collect(),
    );

    let awake = rows.iter().filter(|r| r.rest.frames > 0).count();
    let frames: u32 = rows.iter().map(|r| r.rest.frames).sum();
    let busy: f64 = rows.iter().map(|r| r.rest.busy.as_secs_f64() * 1e3).sum();
    let rest_cpu: f64 = rows.iter().map(|r| r.rest_cpu).sum();
    println!(
        "\n{awake} of {} pages ask for frames at rest: {frames} frames, {rest_cpu:.0} ms CPU, \
         {busy:.0} ms busy in 10 s each",
        rows.len()
    );
    println!(
        "first frames of all pages: {cold_cpu:.0} ms CPU, {cold_wall:.0} ms wall; {layers} layers \
         once settled"
    );
    println!("spinner page: {spinner_view:.3} ms of view per step at rest");
    println!(
        "sidebar: {:.4} ms CPU, {:.4} ms wall a build",
        sidebar_cpu / f64::from(BUILDS),
        sidebar_wall / f64::from(BUILDS)
    );
    println!("300 faded cells: {faded_layers} layers, {faded_paint:.2} ms paint (CPU side)");
}

/// What a page costs while a hand is on it, in milliseconds of the wall clock: the frames of one
/// kind of move, one frame for each move, as a 60 Hz display would ask for them.
struct Moves {
    /// The time of each frame, the events before it counted in.
    frames: Vec<f64>,
    /// The phases of the slowest of them: view, layout and paint.
    worst: [f64; 3],
    views: u64,
    layouts: u64,
}

impl Moves {
    fn most(&self) -> f64 {
        self.frames.iter().copied().fold(0.0, f64::max)
    }
}

/// Runs `step` for each of `count` moves and draws a frame after each.
fn moves(rt: &mut Runtime<App>, count: usize, step: impl Fn(&mut Runtime<App>, usize)) -> Moves {
    let lines = Lines::default();
    rt.trace_frames(Some(Box::new(lines.clone())));
    let before = rt.stats();
    let mut out = Moves {
        frames: Vec::with_capacity(count),
        worst: [0.0; 3],
        views: 0,
        layouts: 0,
    };
    for i in 0..count {
        let at = Instant::now();
        step(rt, i);
        rt.advance(STEP);
        rt.frame();
        let took = at.elapsed().as_secs_f64() * 1e3;
        if took > out.most() {
            out.worst = lines
                .take()
                .last()
                .map_or([0.0; 3], |l| [ms(l, "view"), layout_ms(l), ms(l, "paint")]);
        }
        out.frames.push(took);
    }
    rt.trace_frames(None);
    let after = rt.stats();
    out.views = after.views_run - before.views_run;
    out.layouts = after.layouts_run - before.layouts_run;
    out
}

/// The report of the frames a hand asks for: going to a page, scrolling it, and the pointer
/// swept over it. The pages whose slowest frame is the longest, for each.
#[test]
#[ignore = "a report, run in release by hand"]
fn perf_moves() {
    settle(&mut first(&ENTRIES[0]));
    let mut rows: [Vec<(&str, Moves)>; 3] = Default::default();
    let round = |entry: &'static Entry| {
        let start = START.iter().find(|id| **id != entry.id).expect("two pages");
        let mut rt = first(find(start).expect("the start page is a page"));
        settle(&mut rt);
        let go = moves(&mut rt, 30, |rt, i| {
            if i == 0 {
                rt.update(|s, a| s.go(entry, a));
            }
        });
        settle(&mut rt);
        let wheel = moves(&mut rt, 60, |rt, i| {
            rt.wheel(680.0, 500.0, 0.0, if i < 40 { 60.0 } else { -60.0 });
        });
        settle(&mut rt);
        let sweep = moves(&mut rt, 120, |rt, i| {
            let (row, along) = (i / 20, (i % 20) as f32 / 19.0);
            rt.pointer_move(300.0 + 760.0 * along, 230.0 + 110.0 * row as f32);
        });
        [go, wheel, sweep]
    };
    for entry in ENTRIES.iter() {
        // The run whose slowest frame was the shortest: the others had something else running.
        let mut best = round(entry);
        for _ in 0..2 {
            for (best, again) in best.iter_mut().zip(round(entry)) {
                if again.most() < best.most() {
                    *best = again;
                }
            }
        }
        for (rows, m) in rows.iter_mut().zip(best) {
            rows.push((entry.id, m));
        }
    }
    for (name, mut rows) in ["go to", "wheel", "pointer"].into_iter().zip(rows) {
        rows.sort_by(|a, b| b.1.most().total_cmp(&a.1.most()));
        println!("\n| {name} | worst ms | view | layout | paint | median ms | views | layouts |");
        println!("|---|---:|---:|---:|---:|---:|---:|---:|");
        for (id, m) in rows.iter().take(22) {
            let [v, l, p] = m.worst;
            println!(
                "| {id} | {:.2} | {v:.2} | {l:.2} | {p:.2} | {:.2} | {} | {} |",
                m.most(),
                median(m.frames.clone()),
                m.views,
                m.layouts
            );
        }
        let slow = |over: f64| rows.iter().filter(|r| r.1.most() > over).count();
        println!(
            "over 4 ms: {} pages, over 8 ms: {}, of {}; median worst {:.2} ms",
            slow(4.0),
            slow(8.0),
            rows.len(),
            median(rows.iter().map(|r| r.1.most()).collect())
        );
    }
}

/// The GPU a window would draw with, a page's frame on it, and the time it took.
struct Gpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
    renderer: weft_gfx::Renderer,
    timer: weft_gfx::FrameTimer,
    target: wgpu::TextureView,
}

const SCALE: f32 = 2.0;
const WIDE: u32 = 2200;
const HIGH: u32 = 1800;

impl Gpu {
    fn new() -> Option<Gpu> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter =
            pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
                .ok()?;
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            required_features: adapter.features() & wgpu::Features::TIMESTAMP_QUERY,
            required_limits: adapter.limits(),
            ..Default::default()
        }))
        .ok()?;
        let format = wgpu::TextureFormat::Bgra8Unorm;
        let target = device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d {
                width: WIDE,
                height: HIGH,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        Some(Gpu {
            renderer: weft_gfx::Renderer::new(&device, &queue, format),
            timer: weft_gfx::FrameTimer::new(&device, &queue)?,
            target: target.create_view(&wgpu::TextureViewDescriptor::default()),
            device,
            queue,
        })
    }

    /// Draws the runtime's frame and waits for it: the milliseconds the CPU took to say it, and
    /// the ones the GPU took to do it.
    fn draw(&mut self, rt: &mut Runtime<App>) -> (f64, f64) {
        let (list, fonts) = rt.parts();
        let (stats, timing) = self.renderer.render_with_timing(
            &self.device,
            &self.queue,
            fonts,
            list,
            weft_gfx::Target::Here(self.target.clone()),
            WIDE,
            HIGH,
            Some(&mut self.timer),
        );
        let timing = timing.expect("the timer waits for each frame");
        while timing.get().is_none() {
            self.timer.poll(&self.device, &self.queue);
        }
        let gpu = timing.get().copied().flatten().unwrap_or(0.0);
        (f64::from(stats.cpu_ms), f64::from(gpu))
    }
}

/// The report of what drawing a page costs on this machine's GPU, at two pixels a point: the
/// whole window at once, then the frames of what moves on it (or, where nothing does, of
/// scrolling it).
#[test]
#[ignore = "a report, run in release by hand"]
fn perf_draw() {
    let Some(mut gpu) = Gpu::new() else {
        println!("no GPU with a clock: nothing measured");
        return;
    };
    let mut rows = Vec::new();
    for entry in ENTRIES.iter() {
        let mut rt = page(entry);
        rt.resize((1100.0, 900.0), SCALE);
        settle(&mut rt);
        gpu.draw(&mut rt);
        let whole: Vec<(f64, f64)> = (0..5)
            .map(|_| {
                gpu.renderer.invalidate();
                gpu.draw(&mut rt)
            })
            .collect();
        let stats = gpu.renderer.last_stats();
        let moving = rt.is_animating();
        let step: Vec<(f64, f64)> = (0..30)
            .map(|i| {
                if !moving {
                    rt.wheel(680.0, 500.0, 0.0, if i < 20 { 60.0 } else { -60.0 });
                }
                rt.advance(STEP);
                gpu.draw(&mut rt)
            })
            .collect();
        let of = |v: &[(f64, f64)], gpu: bool| {
            median(v.iter().map(|t| if gpu { t.1 } else { t.0 }).collect())
        };
        rows.push((
            entry.id,
            stats,
            moving,
            [
                of(&whole, false),
                of(&whole, true),
                of(&step, false),
                of(&step, true),
            ],
        ));
    }
    let line = |(id, s, moving, [a, b, c, d]): &(&str, weft_gfx::FrameStats, bool, [f64; 4])| {
        println!(
            "| {id} | {a:.2} | {b:.2} | {c:.2} | {d:.2} | {} | {} | {moving} |",
            s.layers, s.draw_calls
        );
    };
    for (name, by) in [("whole window", 1), ("while it moves", 3)] {
        for cpu in [false, true] {
            let by = if cpu { by - 1 } else { by };
            rows.sort_by(|a, b| b.3[by].total_cmp(&a.3[by]));
            println!("\n{name}, by {}", if cpu { "CPU" } else { "GPU" });
            println!(
                "| page | whole CPU | whole GPU | step CPU | step GPU | layers | draws | loops |"
            );
            println!("|---|---:|---:|---:|---:|---:|---:|---|");
            for row in rows.iter().take(20) {
                line(row);
            }
        }
    }
    rows.sort_by(|a, b| b.1.layers.cmp(&a.1.layers));
    println!("\nthe most layers");
    for row in rows.iter().take(12) {
        line(row);
    }
}

/// The pages whose first screen shows something that moves for as long as it is shown: a
/// spinner, a loop of an effect, a pulse. Every other page goes to sleep once it is at rest.
const MOVING: &[&str] = &[
    // An ambient mascot breathes and blinks.
    "ai-mascot",
    "animated-beam",
    "blob-fx",
    "border-beam",
    "border-beam-card",
    "bounce-loader",
    "contextual-save-bar",
    // The clock of the page runs.
    "countdown",
    "cradle",
    // The dot moves by the curve, again and again.
    "curve-editor",
    // One of the rings turns.
    "curved-text",
    // One of the two globes turns by itself.
    "dot-globe",
    "effect",
    "flip-fx",
    "glitch-fx",
    "gradient-fx",
    "icon-button",
    // One of the four states is a spinner.
    "infinite-loader",
    "infinite-scroll",
    "letter-backdrop",
    "live-backdrop",
    "logo-loader",
    // The marks take turns.
    "logo-rotator",
    "mascot-panel",
    // Someone is typing.
    "message-thread",
    "orbits",
    // The stage it is at pulses.
    "order-tracker",
    "particle-fx",
    // The picture under the look moves.
    "picture-fx",
    "plasma-bar",
    // A live person's ring breathes.
    "presence-ring",
    "progress-bar",
    "progress-circle",
    "quote-wall",
    // A step that is thinking shimmers.
    "reasoning-card",
    // It counts the seconds down.
    "resend-button",
    // The words take turns.
    "rotating-word",
    "scene",
    "shader-backdrop",
    "shader-studio",
    "shine-fx",
    "skeleton",
    "spinner",
    // A running state turns.
    "status-glyph",
    "status-indicator",
    "status-pill",
    "submit-button",
    // A running tool call shimmers.
    "tool-call-card",
    "typing-indicator",
    // The ring drains.
    "undo-button",
    "voice-visualizer",
    "wall3d",
    "weather-fx",
    "working-indicator",
];

/// The gallery at rest asks for no frame: no page keeps the window drawing for what nobody can
/// see (a loop below the fold, a closed group's links), and no page but those of `MOVING`
/// for anything at all once its effects have played. Each of those does ask, so the list
/// holds no page that has stopped moving.
#[test]
fn every_page_at_rest_sleeps() {
    for id in MOVING {
        assert!(
            ENTRIES.iter().any(|e| e.id == *id),
            "{id} is not a page of the gallery"
        );
    }
    let asks = |rt: &Runtime<App>| rt.is_animating() || rt.timer_delay().is_some();
    let (mut awake, mut still) = (Vec::new(), Vec::new());
    for entry in ENTRIES.iter() {
        let mut rt = page(entry);
        if MOVING.contains(&entry.id) {
            if !asks(&rt) {
                still.push(entry.id);
            }
            continue;
        }
        idle(&mut rt, 10.0);
        if asks(&rt) {
            awake.push(entry.id);
        }
    }
    assert!(
        awake.is_empty(),
        "pages that still ask for frames after ten seconds at rest: {awake:?}"
    );
    assert!(
        still.is_empty(),
        "pages of `MOVING` with nothing moving once settled: {still:?}"
    );
}
