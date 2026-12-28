//! When frames are drawn: the display's refresh, the choice of vsync, the ceiling an app sets,
//! and the cap on motion nobody is steering.
//!
//! A window that is animating draws frame after frame. What paces them is the display: a
//! surface that presents in step with it (`Vsync::On`) makes the present wait for the next
//! refresh; where the system has a display link (`DisplayLink`, macOS) the next frame starts
//! at the display's next refresh, otherwise the loop asks for it at once. One that does not
//! present in step (`Vsync::Off`) would draw as fast as it can, so the loop waits for the next
//! refresh itself. On a fast display, and while motion misses refreshes that it would not miss
//! with the CPU and the GPU at work side by side, a second frame may wait to be shown
//! (`frame_latency`, `FrameQueue`).
//! The refresh is the most the screen can show (`display_millihertz`): 120 Hz on a ProMotion
//! screen, 144 or 240 on a fast external one. `Pacing::max_fps` brings every frame down to a
//! lower rate, to save power or to measure. Motion that nobody is steering (a spinner, a
//! looping animation: no input for a moment) needs no more than about `Pacing::unsteered_fps`
//! frames a second, whatever the display can show, and spends the rest of the time asleep. Its
//! rate is one that divides the display's (every third refresh at 200 Hz, where 60 a second
//! would be three, then four). A timer paces it, not the display, so it is that many refreshes on
//! average and not each time: measured at 200 Hz, about half the frames are a refresh or two
//! early or late. Motion that comes to rest (`Scene::is_settling`) follows the display to its
//! end, however long ago the input was. Input that
//! changes what is drawn (a drag, a scroll, a key, a hover that lights something) lifts that
//! cap at once, so dragging and scrolling follow the display; a pointer passing over things
//! that do not answer it does not. While motion is held to the cap or the ceiling, its frames
//! also serve whatever else falls due between them (a caret's blink, a timer), so nothing
//! draws between two of them.

use web_time::{Duration, Instant};

/// Whether a frame waits for the display's refresh.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Vsync {
    /// A frame is shown at a refresh: no tearing; the present waits for it.
    #[default]
    On,
    /// A frame is shown as soon as it is ready, and may tear. The loop still paces itself by
    /// the display's refresh, so it does not spin.
    Off,
    /// As `On`, but a frame that is late for a refresh is shown at once (and may tear) instead
    /// of waiting for the next. Where the system cannot, it is `On`.
    Adaptive,
}

/// How a window paces its frames (`Scene::pacing`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pacing {
    /// Whether presentation waits for the display refresh.
    pub vsync: Vsync,
    /// About how many frames a second are drawn for motion that nobody is steering and that does
    /// not come to rest: the nearest rate that divides the display's. `None` lets it run at the
    /// display's rate. 60 by default: on a display that refreshes faster the spinner of a
    /// 120 Hz screen costs half of what it would.
    pub unsteered_fps: Option<u16>,
    /// The most frames a second drawn at all, steered or not; `None` (the default) is the
    /// display's top rate. A ceiling above the display's rate changes nothing.
    pub max_fps: Option<u16>,
    /// `false` starts each frame as soon as the one before was submitted, with no cap, no
    /// ceiling and no wait for the display's next refresh, so that frames a second measure
    /// what the app and the GPU can do. With `Vsync::Off` nothing waits at all; with `On` the
    /// present still waits for the refresh. It is for measuring: an app that does this draws
    /// without rest. `true` (the default) is the pacing the rest of this type describes.
    pub paced: bool,
}

impl Default for Pacing {
    fn default() -> Pacing {
        Pacing {
            vsync: Vsync::On,
            unsteered_fps: Some(60),
            max_fps: None,
            paced: true,
        }
    }
}

impl Pacing {
    /// This pacing, changed by the environment: `WEFT_VSYNC` (`on`, `off`, `adaptive`),
    /// `WEFT_FRAME_CAP` (`off` or a number of frames a second, for motion nobody steers) and
    /// `WEFT_MAX_FPS` (`off` or a number of frames a second, for every frame) and
    /// `WEFT_PACED` (`off` for no pacing at all), which are for measuring and are read in debug
    /// builds only (`weft_base::dev`).
    pub fn with_env(self) -> Pacing {
        self.with_overrides(
            weft_base::dev::var("WEFT_VSYNC").as_deref(),
            weft_base::dev::var("WEFT_FRAME_CAP").as_deref(),
            weft_base::dev::var("WEFT_MAX_FPS").as_deref(),
            weft_base::dev::var("WEFT_PACED").as_deref(),
        )
    }

    fn with_overrides(
        mut self,
        vsync: Option<&str>,
        cap: Option<&str>,
        max: Option<&str>,
        paced: Option<&str>,
    ) -> Pacing {
        match vsync.map(str::trim) {
            Some("on") => self.vsync = Vsync::On,
            Some("off") => self.vsync = Vsync::Off,
            Some("adaptive") => self.vsync = Vsync::Adaptive,
            _ => {}
        }
        if let Some(fps) = cap.and_then(fps_override) {
            self.unsteered_fps = fps;
        }
        if let Some(fps) = max.and_then(fps_override) {
            self.max_fps = fps;
        }
        match paced.map(str::trim) {
            Some("on") => self.paced = true,
            Some("off") => self.paced = false,
            _ => {}
        }
        self
    }
}

/// A rate the environment gives: `off` is no limit, a positive number is that many frames a
/// second, anything else is not an override.
fn fps_override(text: &str) -> Option<Option<u16>> {
    match text.trim() {
        "off" => Some(None),
        n => n.parse::<u16>().ok().filter(|n| *n > 0).map(Some),
    }
}

/// How long after the last input motion is taken to be steered by it.
pub(crate) const STEER_WINDOW: Duration = Duration::from_millis(250);

/// The refresh rate assumed when the system does not say.
const DEFAULT_MILLIHERTZ: u32 = 60_000;

/// The pace of one window's frames: what the display refreshes at, the ceiling, the cap, when
/// the last input was, and a phase anchor so software-paced frames do not drift with OS timer
/// jitter.
#[derive(Clone, Copy, Debug)]
pub(crate) struct FrameClock {
    /// Seconds between refreshes of the display the window is on.
    refresh: Duration,
    max: Option<u16>,
    cap: Option<u16>,
    /// Whether frames wait for anything but the GPU (`Pacing::paced`).
    paced: bool,
    steered_at: Option<Instant>,
    /// Start of the current paced run; ticks snap to `phase + k * interval`.
    phase: Option<Instant>,
    /// Frames that lacked glyphs, less those since that did not.
    behind: u32,
}

impl Default for FrameClock {
    fn default() -> FrameClock {
        let mut clock = FrameClock {
            refresh: Duration::ZERO,
            max: None,
            cap: None,
            paced: true,
            steered_at: None,
            phase: None,
            behind: 0,
        };
        clock.set_refresh(None);
        clock
    }
}

impl FrameClock {
    /// The display's refresh in millihertz, as the window library reports it for the window's
    /// monitor; `None` (or nonsense) is 60 Hz.
    pub(crate) fn set_refresh(&mut self, millihertz: Option<u32>) {
        let mhz = millihertz
            .filter(|m| (10_000..=1_000_000).contains(m))
            .unwrap_or(DEFAULT_MILLIHERTZ);
        let next = Duration::from_secs_f64(1000.0 / f64::from(mhz));
        if self.refresh != next {
            self.refresh = next;
            self.phase = None;
        }
    }

    pub(crate) fn set_cap(&mut self, fps: Option<u16>) {
        let next = fps.filter(|f| *f > 0);
        if self.cap != next {
            self.cap = next;
            self.phase = None;
        }
    }

    pub(crate) fn set_max(&mut self, fps: Option<u16>) {
        let next = fps.filter(|f| *f > 0);
        if self.max != next {
            self.max = next;
            self.phase = None;
        }
    }

    pub(crate) fn set_paced(&mut self, paced: bool) {
        if self.paced != paced {
            self.paced = paced;
            self.phase = None;
        }
    }

    /// Seconds between refreshes of the display.
    pub(crate) fn refresh(&self) -> Duration {
        self.refresh
    }

    /// Clears the display-sync phase anchor when an animation stops or the device recovers.
    pub(crate) fn reset_phase(&mut self) {
        self.phase = None;
    }

    /// Something steered the window (input) at `now`.
    pub(crate) fn steer(&mut self, now: Instant) {
        self.steered_at = Some(now);
    }

    pub(crate) fn steered(&self, now: Instant) -> bool {
        self.steered_at
            .is_some_and(|at| now.saturating_duration_since(at) < STEER_WINDOW)
    }

    /// How long a frame of a motion, started at `now`, may take for glyphs never drawn before
    /// (see `Renderer::limit_new_glyphs`): a third of a refresh, which leaves it time for the
    /// rest, and more with each frame that had too little, as text that comes faster than it is
    /// drawn would leave the window empty. `None` when the frame `before` is a while ago: nothing
    /// moves that would be seen to stop, and a whole frame is better than one that fills in.
    pub(crate) fn new_glyphs(&mut self, before: Option<Instant>, now: Instant) -> Option<Duration> {
        let recent = self.interval(now) * 4;
        if before.is_none_or(|at| now.saturating_duration_since(at) >= recent) {
            self.behind = 0;
            return None;
        }
        Some(self.refresh / 3 + self.refresh / 6 * self.behind)
    }

    /// A frame was drawn, without some of its new glyphs when `unfinished`.
    pub(crate) fn drew(&mut self, unfinished: bool) {
        self.behind = if unfinished {
            self.behind + 1
        } else {
            self.behind.saturating_sub(1)
        };
    }

    /// Seconds between the frames of motion now: the display's refresh, or the ceiling's when
    /// slower; and while not steered, the whole number of refreshes nearest the cap's when slower
    /// still.
    pub(crate) fn interval(&self, now: Instant) -> Duration {
        let per = |fps: u16| Duration::from_secs_f64(1.0 / f64::from(fps));
        let steady = self
            .max
            .map_or(self.refresh, |fps| self.refresh.max(per(fps)));
        match self.cap {
            Some(fps) if !self.steered(now) => {
                let every = (per(fps).as_secs_f64() / self.refresh.as_secs_f64()).round();
                steady.max(self.refresh.mul_f64(every.max(1.0)))
            }
            _ => steady,
        }
    }

    /// When the frame that follows one started at `started` is due, for motion that goes on. At
    /// once when frames are not paced (`Pacing::paced`). A frame that presents in step with the
    /// display waits at the present, so it is due at once unless the cap holds it back; one
    /// that does not wait snaps to the next tick of the display-synced phase grid so OS timer
    /// wake jitter does not accumulate drift.
    pub(crate) fn next_frame(
        &mut self,
        started: Instant,
        now: Instant,
        waits_at_present: bool,
    ) -> Instant {
        if !self.paced {
            self.phase = None;
            return now;
        }
        let interval = self.interval(now);
        if waits_at_present && interval <= self.refresh {
            self.phase = None;
            return now;
        }
        let step_ns = interval.as_nanos().max(1);
        let anchor = match self.phase {
            Some(p) if started >= p && started.duration_since(p) <= interval * 4 => p,
            _ => started,
        };
        let elapsed_ns = now.saturating_duration_since(anchor).as_nanos();
        // Snap to the next grid tick strictly after `anchor` (and at least `started + interval`
        // if a single frame overran the interval, returning `now` immediately).
        if now.saturating_duration_since(started) >= interval {
            self.phase = Some(now);
            return now;
        }
        let k = (elapsed_ns / step_ns) + 1;
        let target = anchor + Duration::from_nanos((k * step_ns).min(u128::from(u64::MAX)) as u64);
        // Keep the anchor sliding forward by whole intervals so long animations never overflow.
        let prev_tick =
            anchor + Duration::from_nanos(((k - 1) * step_ns).min(u128::from(u64::MAX)) as u64);
        self.phase = Some(prev_tick);
        target.max(now)
    }
}

/// How many frames may wait to be shown behind the one on screen, on a display of
/// `refresh_millihertz`. One keeps input close to what is shown. On macOS from 144 Hz a frame
/// lasts no more than 7 ms, so a second costs less than one frame does at 70 Hz, and it is
/// needed there: the system gives back the drawable that was shown about 2.5 ms after a
/// refresh, so with one frame in flight each frame of 5 ms at 200 Hz waited for it and missed
/// refreshes (measured when all of a frame waited, not only its copy to the drawable). On a
/// slower one there is a second while `behind` (`FrameQueue::wants_two`).
/// Elsewhere neither was measured, and one stays.
pub(crate) fn frame_latency(refresh_millihertz: Option<u32>, behind: bool) -> u32 {
    let fast = refresh_millihertz.is_some_and(|mhz| mhz >= 144_000);
    if cfg!(target_os = "macos") && (fast || behind) {
        2
    } else {
        1
    }
}

/// Lets a second frame wait to be shown while motion needs it. With one, the CPU starts a frame
/// when the GPU is done with the last, so a frame whose CPU and GPU time are each under a refresh
/// but together over it is shown at every other refresh; with two they work side by side. A
/// second frame waiting is up to a refresh more between input and picture, so it is for motion
/// seen to miss refreshes only, and only until it rests.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct FrameQueue {
    state: Queue,
    /// When the last frame that asked for the next one at once started, and whether what the
    /// CPU did for it fits in a refresh.
    last: Option<(Instant, bool)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Queue {
    /// One frame waits; so many in a row were late with the CPU in time.
    One { late: u32 },
    /// Two wait, on trial: so many frames were seen, so many of them late.
    Trial { seen: u32, late: u32 },
    /// Two wait, and it helps.
    Two,
    /// Two did not help (the GPU alone is over a refresh, say): one until the motion rests.
    GaveUp,
}

impl Default for Queue {
    fn default() -> Queue {
        Queue::One { late: 0 }
    }
}

impl FrameQueue {
    /// Late frames in a row that are no hiccup.
    const LATE: u32 = 5;
    /// Frames after which a second one waiting is judged, and how many of the first of them,
    /// which fill the queue, do not count.
    const TRIAL: u32 = 20;
    const FILL: u32 = 4;

    /// A frame started at `started` for which the CPU worked for `spent`, waits apart, and the
    /// next is wanted at the next refresh.
    pub(crate) fn drawn(&mut self, started: Instant, spent: Duration, refresh: Duration) {
        let before = self.last.replace((started, spent < refresh));
        let Some((at, in_time)) = before else {
            return;
        };
        let late = started.saturating_duration_since(at) > refresh.mul_f32(1.5);
        self.state = match self.state {
            Queue::One { late: n } if late && in_time => {
                if n + 1 < Self::LATE {
                    Queue::One { late: n + 1 }
                } else {
                    Queue::Trial { seen: 0, late: 0 }
                }
            }
            Queue::One { .. } => Queue::One { late: 0 },
            Queue::Trial { seen, late: n } => {
                let seen = seen + 1;
                let n = n + u32::from(late && seen > Self::FILL);
                if seen < Self::TRIAL {
                    Queue::Trial { seen, late: n }
                } else if n * 2 > Self::TRIAL - Self::FILL {
                    Queue::GaveUp
                } else {
                    Queue::Two
                }
            }
            settled @ (Queue::Two | Queue::GaveUp) => settled,
        };
    }

    /// The next frame is not wanted at the next refresh, but `resting` says whether the motion
    /// is over or only slower.
    pub(crate) fn pause(&mut self, resting: bool) {
        self.last = None;
        if resting {
            self.state = Queue::default();
        }
    }

    /// Whether a second frame may wait.
    pub(crate) fn wants_two(&self) -> bool {
        matches!(self.state, Queue::Trial { .. } | Queue::Two)
    }
}

/// The refresh of the display `window` is on, in millihertz, when the system says. On macOS it
/// is the screen's `maximumFramesPerSecond`, the top rate a ProMotion or fast external screen
/// can show and the one its own animation asks for; elsewhere, and where the screen does not
/// say, the rate the window library reports for the window's monitor.
pub(crate) fn display_millihertz(window: &winit::window::Window) -> Option<u32> {
    #[cfg(target_os = "macos")]
    if let Some(fps) = screen_top_fps(window) {
        return Some(fps.saturating_mul(1000));
    }
    window
        .current_monitor()
        .and_then(|m| m.refresh_rate_millihertz())
}

/// `maximumFramesPerSecond` of the screen `window` is on (macOS 12 and later).
#[cfg(target_os = "macos")]
fn screen_top_fps(window: &winit::window::Window) -> Option<u32> {
    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    use objc2::{msg_send, sel};
    let win = crate::panel::ns_window(window)?;
    // SAFETY: `screen` is an NSWindow getter answering an NSScreen or nil; the screen is asked
    // for its top rate only when it has the method, and it answers an NSInteger. On the main
    // thread, where the window's events are.
    let fps: isize = unsafe {
        let screen: Option<Retained<AnyObject>> = msg_send![&*win, screen];
        let screen = screen?;
        let has: bool = msg_send![&*screen, respondsToSelector: sel!(maximumFramesPerSecond)];
        if !has {
            return None;
        }
        msg_send![&*screen, maximumFramesPerSecond]
    };
    u32::try_from(fps).ok().filter(|f| *f > 0)
}

/// Calls for a frame of a window at each refresh of the display it is on, so motion that the
/// display paces starts each frame at a refresh rather than when the last present returned
/// (macOS; elsewhere there is none). Stopped while nothing asks for frames at the display's
/// rate. It is CoreVideo's link: the link a view or a screen makes keeps to 120 calls a second
/// on a faster screen.
#[cfg(target_os = "macos")]
pub(crate) use link::DisplayLink;

#[cfg(not(target_os = "macos"))]
pub(crate) enum DisplayLink {}

#[cfg(not(target_os = "macos"))]
impl DisplayLink {
    pub(crate) fn new(_call: impl Fn() + Send + Sync + 'static) -> Option<DisplayLink> {
        None
    }

    pub(crate) fn running(&self) -> bool {
        match *self {}
    }

    pub(crate) fn run(&mut self, _on: bool) {
        match *self {}
    }

    pub(crate) fn taken(&self) {
        match *self {}
    }

    pub(crate) fn follow(&mut self, _window: &winit::window::Window) {
        match *self {}
    }
}

#[cfg(target_os = "macos")]
// CoreVideo's link is deprecated for the view's, which keeps to 120 a second (see above).
#[allow(deprecated)]
mod link {
    use std::ffi::c_void;
    use std::ptr::NonNull;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    use objc2::msg_send;
    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    use objc2_core_foundation::CFRetained;
    use objc2_core_video::{CVDisplayLink, CVOptionFlags, CVReturn, CVTimeStamp, kCVReturnSuccess};
    use objc2_foundation::NSString;
    use winit::window::Window;

    /// What the link's thread shares with the window.
    struct Shared {
        /// A call for a frame is on its way to the loop and not taken yet: the next refresh
        /// sends none.
        queued: AtomicBool,
        call: Box<dyn Fn() + Send + Sync>,
    }

    pub(crate) struct DisplayLink {
        link: CFRetained<CVDisplayLink>,
        /// Dropped after `link`, which `Drop` stops first: its thread reads this.
        shared: Arc<Shared>,
        /// The display the link follows (`CGDirectDisplayID`); 0 before it is told.
        display: u32,
        running: bool,
    }

    /// Runs on the link's thread at each refresh.
    unsafe extern "C-unwind" fn output(
        _link: NonNull<CVDisplayLink>,
        _now: NonNull<CVTimeStamp>,
        _out: NonNull<CVTimeStamp>,
        _flags: CVOptionFlags,
        _flags_out: NonNull<CVOptionFlags>,
        info: *mut c_void,
    ) -> CVReturn {
        // SAFETY: `info` is the link's `Shared`, which lives until the link is stopped.
        let shared = unsafe { &*info.cast::<Shared>() };
        if !shared.queued.swap(true, Ordering::AcqRel) {
            (shared.call)();
        }
        kCVReturnSuccess
    }

    impl DisplayLink {
        /// A link, stopped, that calls `call` on its own thread at each refresh; `None` where
        /// the system makes none.
        pub(crate) fn new(call: impl Fn() + Send + Sync + 'static) -> Option<DisplayLink> {
            let mut raw: *mut CVDisplayLink = std::ptr::null_mut();
            // SAFETY: `raw` is a place for the link made.
            let made =
                unsafe { CVDisplayLink::create_with_active_cg_displays(NonNull::from(&mut raw)) };
            if made != kCVReturnSuccess {
                return None;
            }
            // SAFETY: the link was just made, and its one reference is handed over.
            let link = unsafe { CFRetained::from_raw(NonNull::new(raw)?) };
            let shared = Arc::new(Shared {
                queued: AtomicBool::new(false),
                call: Box::new(call),
            });
            let info = Arc::as_ptr(&shared).cast_mut().cast::<c_void>();
            // SAFETY: `output` has the callback's signature, and the `Shared` it is given
            // outlives the link's thread: `Drop` stops the link before `shared` is dropped.
            let set = unsafe { link.set_output_callback(Some(output), info) };
            (set == kCVReturnSuccess).then_some(DisplayLink {
                link,
                shared,
                display: 0,
                running: false,
            })
        }

        /// Whether it calls for frames now.
        pub(crate) fn running(&self) -> bool {
            self.running
        }

        /// Calls for frames at each refresh, or stops.
        pub(crate) fn run(&mut self, on: bool) {
            if self.running == on {
                return;
            }
            self.running = on;
            if on {
                self.shared.queued.store(false, Ordering::Release);
                self.link.start();
            } else {
                self.link.stop();
            }
        }

        /// The loop took the last call: the next refresh may send another.
        pub(crate) fn taken(&self) {
            self.shared.queued.store(false, Ordering::Release);
        }

        /// Follows the display `window` is on now.
        pub(crate) fn follow(&mut self, window: &Window) {
            if let Some(display) = display_of(window)
                && display != self.display
            {
                self.display = display;
                self.link.set_current_cg_display(display);
            }
        }
    }

    impl Drop for DisplayLink {
        fn drop(&mut self) {
            self.link.stop();
        }
    }

    /// The display id (`CGDirectDisplayID`) of the screen `window` is on.
    fn display_of(window: &Window) -> Option<u32> {
        let win = crate::panel::ns_window(window)?;
        let key = NSString::from_str("NSScreenNumber");
        // SAFETY: `screen` is an NSWindow getter answering an NSScreen or nil, whose
        // `deviceDescription` is a dictionary; under "NSScreenNumber" it holds an NSNumber, read
        // as an unsigned int, or nothing. On the main thread, where the window's events are.
        unsafe {
            let screen: Option<Retained<AnyObject>> = msg_send![&*win, screen];
            let info: Option<Retained<AnyObject>> = msg_send![&*screen?, deviceDescription];
            let number: Option<Retained<AnyObject>> = msg_send![&*info?, objectForKey: &*key];
            let id: u32 = msg_send![&*number?, unsignedIntValue];
            Some(id)
        }
    }
}

/// The present mode a choice of vsync comes to among the modes the surface offers.
pub(crate) fn present_mode(vsync: Vsync, offered: &[wgpu::PresentMode]) -> wgpu::PresentMode {
    use wgpu::PresentMode::{FifoRelaxed, Immediate, Mailbox};
    let first = |wanted: &[wgpu::PresentMode]| wanted.iter().copied().find(|m| offered.contains(m));
    match vsync {
        // Fifo is the mode every surface has.
        Vsync::On => wgpu::PresentMode::Fifo,
        Vsync::Off => first(&[Immediate, Mailbox]).unwrap_or(wgpu::PresentMode::Fifo),
        Vsync::Adaptive => first(&[FifoRelaxed]).unwrap_or(wgpu::PresentMode::Fifo),
    }
}

/// Whether a surface in `mode` makes a present wait for the display's refresh.
pub(crate) fn waits_at_present(mode: wgpu::PresentMode) -> bool {
    matches!(
        mode,
        wgpu::PresentMode::Fifo | wgpu::PresentMode::FifoRelaxed | wgpu::PresentMode::AutoVsync
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    #[test]
    fn the_refresh_comes_from_the_display() {
        let mut clock = FrameClock::default();
        assert_eq!(clock.refresh.as_micros(), 16_666);
        clock.set_refresh(Some(120_000));
        assert_eq!(clock.refresh.as_micros(), 8_333);
        // 0 and nonsense are what a window system says when it does not know.
        clock.set_refresh(Some(0));
        assert_eq!(clock.refresh.as_micros(), 16_666);
        clock.set_refresh(Some(u32::MAX));
        assert_eq!(clock.refresh.as_micros(), 16_666);
    }

    #[test]
    fn text_that_comes_faster_than_it_is_drawn_gets_more_time() {
        let mut clock = FrameClock::default();
        clock.set_refresh(Some(100_000));
        let t0 = Instant::now();
        let limit = |clock: &mut FrameClock, after| clock.new_glyphs(Some(t0), t0 + ms(after));
        // The first frame, and one after a rest, take the time they need.
        assert_eq!(clock.new_glyphs(None, t0), None);
        assert_eq!(limit(&mut clock, 100), None);
        let at_first = limit(&mut clock, 10).expect("one of a motion");
        clock.drew(true);
        clock.drew(true);
        assert!(limit(&mut clock, 10) > Some(at_first + ms(3)));
        for _ in 0..3 {
            clock.drew(false);
        }
        assert_eq!(limit(&mut clock, 10), Some(at_first));
        // A rest ends the debt of the motion before it.
        clock.drew(true);
        assert_eq!(limit(&mut clock, 100), None);
        assert_eq!(limit(&mut clock, 10), Some(at_first));
    }

    #[test]
    fn motion_nobody_steers_is_held_to_the_cap() {
        let mut clock = FrameClock::default();
        clock.set_refresh(Some(120_000));
        clock.set_cap(Some(60));
        let t0 = Instant::now();
        // No input yet: 60 a second on a 120 Hz display.
        assert_eq!(clock.interval(t0).as_micros(), 16_666);
        clock.steer(t0);
        // Input lifts the cap: the display's rate.
        assert_eq!(clock.interval(t0 + ms(10)).as_micros(), 8_333);
        // And it comes back when the input stopped.
        assert_eq!(
            clock.interval(t0 + STEER_WINDOW + ms(1)).as_micros(),
            16_666
        );
        // No cap: the display's rate throughout.
        clock.set_cap(None);
        assert_eq!(clock.interval(t0 + STEER_WINDOW + ms(1)).as_micros(), 8_333);
        // On a display it does not divide, it is the nearest whole number of refreshes.
        clock.set_cap(Some(60));
        for (hz, every) in [(200, 3), (165, 3), (144, 2), (75, 1), (60, 1)] {
            clock.set_refresh(Some(hz * 1000));
            assert_eq!(
                clock.interval(t0 + STEER_WINDOW + ms(1)).as_micros() / 10,
                (clock.refresh * every).as_micros() / 10,
                "{hz} Hz"
            );
        }
        clock.set_refresh(Some(120_000));
        // A cap faster than the display changes nothing.
        clock.set_cap(Some(240));
        assert_eq!(clock.interval(t0 + STEER_WINDOW + ms(1)).as_micros(), 8_333);
    }

    #[test]
    fn the_ceiling_holds_every_frame_down_steered_or_not() {
        let mut clock = FrameClock::default();
        clock.set_refresh(Some(120_000));
        clock.set_cap(Some(60));
        clock.set_max(Some(30));
        let t0 = Instant::now();
        // Steered: input lifts the cap but not the ceiling.
        clock.steer(t0);
        assert_eq!(clock.interval(t0 + ms(10)).as_micros(), 33_333);
        // Not steered: the ceiling is below the cap, so it is the ceiling.
        assert_eq!(
            clock.interval(t0 + STEER_WINDOW + ms(1)).as_micros(),
            33_333
        );
        // A ceiling between the cap and the display: steered motion runs at the ceiling, the
        // rest at the cap.
        clock.set_max(Some(90));
        assert_eq!(clock.interval(t0 + ms(10)).as_micros(), 11_111);
        assert_eq!(
            clock.interval(t0 + STEER_WINDOW + ms(1)).as_micros(),
            16_666
        );
        // A ceiling above the display changes nothing.
        clock.set_max(Some(240));
        assert_eq!(clock.interval(t0 + ms(10)).as_micros(), 8_333);
        // With the present waiting for a 120 Hz display, a 30 fps ceiling still holds the next
        // frame back rather than asking for it at once.
        clock.set_max(Some(30));
        let due = clock.next_frame(t0, t0 + ms(2), true);
        assert_eq!(due.duration_since(t0).as_micros(), 33_333);
    }

    #[test]
    fn a_present_that_waits_for_the_display_is_not_waited_for_twice() {
        let mut clock = FrameClock::default();
        let t0 = Instant::now();
        clock.steer(t0);
        // Steered, vsync on: the next frame is asked for at once; the present waits.
        assert_eq!(clock.next_frame(t0, t0 + ms(2), true), t0 + ms(2));
        // Vsync off: a refresh after the start of the last frame.
        let due = clock.next_frame(t0, t0 + ms(2), false);
        assert_eq!(due.duration_since(t0).as_micros(), 16_666);
        // Not steered and capped on a 120 Hz display, vsync on: held back to the cap.
        let mut fast = FrameClock::default();
        fast.set_refresh(Some(120_000));
        fast.set_cap(Some(60));
        let due = fast.next_frame(t0, t0 + ms(2), true);
        assert_eq!(due.duration_since(t0).as_micros(), 16_666);
        // A frame that took longer than the interval is followed at once.
        assert_eq!(fast.next_frame(t0, t0 + ms(40), true), t0 + ms(40));
    }

    #[test]
    fn frames_that_are_not_paced_follow_each_other_at_once() {
        let mut clock = FrameClock::default();
        clock.set_refresh(Some(60_000));
        clock.set_cap(Some(30));
        clock.set_max(Some(30));
        clock.set_paced(false);
        let t0 = Instant::now();
        // Whatever the display, the cap, the ceiling and the present: the next frame is due now.
        for waits in [false, true] {
            assert_eq!(clock.next_frame(t0, t0 + ms(2), waits), t0 + ms(2));
        }
        // And paced again, the display's refresh holds the frame back as before.
        clock.set_paced(true);
        clock.set_cap(None);
        clock.set_max(None);
        let due = clock.next_frame(t0, t0 + ms(2), false);
        assert_eq!(due.duration_since(t0).as_micros(), 16_666);
    }

    #[test]
    fn the_environment_can_turn_pacing_off() {
        let p = Pacing::default().with_overrides(None, None, None, Some("off"));
        assert!(!p.paced);
        assert!(p.with_overrides(None, None, None, Some("on")).paced);
    }

    #[test]
    fn vsync_choice_names_a_mode_the_surface_has() {
        use wgpu::PresentMode::*;
        let all = [Fifo, FifoRelaxed, Mailbox, Immediate];
        assert_eq!(present_mode(Vsync::On, &all), Fifo);
        assert_eq!(present_mode(Vsync::Off, &all), Immediate);
        assert_eq!(present_mode(Vsync::Off, &[Fifo, Mailbox]), Mailbox);
        assert_eq!(present_mode(Vsync::Off, &[Fifo]), Fifo);
        assert_eq!(present_mode(Vsync::Adaptive, &all), FifoRelaxed);
        assert_eq!(present_mode(Vsync::Adaptive, &[Fifo]), Fifo);
        assert!(waits_at_present(Fifo) && waits_at_present(FifoRelaxed));
        assert!(!waits_at_present(Immediate) && !waits_at_present(Mailbox));
    }

    #[test]
    fn phase_locked_pacing_does_not_drift_with_wake_jitter() {
        let mut clock = FrameClock::default();
        clock.set_refresh(Some(60_000));
        let t0 = Instant::now();
        let interval = clock.interval(t0);

        // Frame 0 starts on time, finishes in 2 ms -> due at t0 + 1 * interval.
        let due1 = clock.next_frame(t0, t0 + ms(2), false);
        assert_eq!(due1.duration_since(t0), interval);

        // Frame 1 wakes 1.5 ms late because of OS timer jitter, finishes 2 ms later ->
        // still snaps to t0 + 2 * interval instead of drifting by +1.5 ms.
        let start1 = due1 + Duration::from_micros(1_500);
        let due2 = clock.next_frame(start1, start1 + ms(2), false);
        assert_eq!(due2.duration_since(t0), interval * 2);

        // Stopping animation resets the phase cleanly.
        clock.reset_phase();
        let later = t0 + ms(500);
        let due3 = clock.next_frame(later, later + ms(1), false);
        assert_eq!(due3.duration_since(later), interval);
    }

    #[test]
    fn the_environment_changes_the_pacing_for_measuring() {
        let base = Pacing::default();
        assert_eq!(base.with_overrides(None, None, None, None), base);
        let p = base.with_overrides(Some("off"), Some("30"), None, None);
        assert_eq!((p.vsync, p.unsteered_fps), (Vsync::Off, Some(30)));
        let p = base.with_overrides(Some("adaptive"), Some("off"), None, None);
        assert_eq!((p.vsync, p.unsteered_fps), (Vsync::Adaptive, None));
        let p = base.with_overrides(None, None, Some("45"), None);
        assert_eq!((p.unsteered_fps, p.max_fps), (Some(60), Some(45)));
        let capped = Pacing {
            max_fps: Some(30),
            ..base
        };
        assert_eq!(capped.with_overrides(None, None, Some("off"), None), base);
        // Nonsense changes nothing.
        assert_eq!(
            base.with_overrides(Some("maybe"), Some("0"), Some("-1"), Some("maybe")),
            base
        );
        assert_eq!(
            base.with_overrides(None, Some("fast"), Some("fast"), None),
            base
        );
    }

    #[test]
    fn only_a_fast_display_or_one_behind_lets_a_second_frame_wait() {
        assert_eq!(frame_latency(None, false), 1);
        assert_eq!(frame_latency(Some(120_000), false), 1);
        assert_eq!(frame_latency(Some(143_856), false), 1);
        let two = if cfg!(target_os = "macos") { 2 } else { 1 };
        assert_eq!(frame_latency(Some(144_000), false), two);
        assert_eq!(frame_latency(Some(120_000), true), two);
    }

    /// Feeds `queue` a frame for each of `intervals` (in refreshes since the one before), with
    /// `spent` of a refresh of CPU time each.
    fn run(queue: &mut FrameQueue, at: &mut Instant, intervals: &[f32], spent: f32) {
        let refresh = Duration::from_micros(8_333);
        for i in intervals {
            *at += refresh.mul_f32(*i);
            queue.drawn(*at, refresh.mul_f32(spent), refresh);
        }
    }

    #[test]
    fn a_second_frame_waits_only_while_motion_misses_refreshes_it_need_not() {
        let mut at = Instant::now();
        let mut q = FrameQueue::default();
        // On time, or late now and then: one.
        run(&mut q, &mut at, &[1.0; 50], 0.7);
        run(&mut q, &mut at, &[2.0, 2.0, 2.0, 1.0].repeat(10), 0.7);
        assert!(!q.wants_two());
        // Late because the CPU alone takes longer than a refresh: a second would not help.
        run(&mut q, &mut at, &[2.0; 50], 1.2);
        assert!(!q.wants_two());
        // Late with the CPU in time: two, which stay through a hiccup and go when it rests.
        run(&mut q, &mut at, &[2.0; 6], 0.7);
        assert!(q.wants_two());
        run(&mut q, &mut at, &[1.0; 30], 0.7);
        run(&mut q, &mut at, &[3.0; 30], 0.7);
        assert!(q.wants_two());
        q.pause(false);
        assert!(q.wants_two());
        q.pause(true);
        assert!(!q.wants_two());
    }

    #[test]
    fn a_second_frame_that_does_not_help_is_given_up_until_the_motion_rests() {
        let mut at = Instant::now();
        let mut q = FrameQueue::default();
        run(&mut q, &mut at, &[3.0; 7], 0.2);
        assert!(q.wants_two());
        run(&mut q, &mut at, &[3.0; 20], 0.2);
        assert!(!q.wants_two());
        run(&mut q, &mut at, &[3.0; 100], 0.2);
        assert!(!q.wants_two());
        // Time asleep between two motions is no late frame.
        q.pause(true);
        for _ in 0..20 {
            run(&mut q, &mut at, &[40.0], 0.2);
            q.pause(true);
        }
        assert!(!q.wants_two());
    }
}
