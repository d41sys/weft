//! The adapter that lets the window be read by assistive tools. The scene builds the tree and
//! carries out what is asked of it (see `Scene`); this file is the part that talks to the
//! system: it is made before the window is shown, hears when a tool attaches or detaches and
//! what it asks for, and hands it the scene's updates. Each window of the host has an adapter of
//! its own; the events name the window they are for.
//!
//! A page has no adapter in the window library, so on the web the tool is the mirror of the tree
//! in the page's elements (`web/a11y.rs`): it is attached when a screen reader presses the button
//! that asks for it (or the canvas says `data-a11y="on"`), and is given the same updates.

use accesskit_winit::{Adapter, Event, WindowEvent as Access};
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoopProxy};
use winit::window::Window;

use crate::scene::Scene;

/// What wakes the event loop from the adapter of a window or from a scene's thread.
pub(crate) enum HostEvent {
    /// For the window the event names (`Event::window_id`).
    Access(Event),
    /// Something the scene of the window waits for came in from another thread (see
    /// `Scene::attach`); the window is the app's name for it.
    Wake(crate::windows::WindowId),
    /// The display the window is on refreshed and its motion waits for that (see
    /// `frames::DisplayLink`); the window is the app's name for it.
    Frame(crate::windows::WindowId),
    /// An item the app made was chosen in a menu of the system.
    Menu(u32),
    /// The system asks the application to reopen (a click on its Dock icon).
    Reopen,
    /// The person changed a setting of the system that the windows follow (`settings::watch`).
    Settings,
    /// The room at the edges of a phone's screen changed (iOS: the keyboard came or went;
    /// Android's is read after each turn of the loop).
    #[cfg(target_os = "ios")]
    Insets,
    /// The page says something the window library does not (the web).
    #[cfg(target_family = "wasm")]
    Page(crate::web::PageEvent),
    /// The page's GPU was lost or the request for its replacement answered.
    #[cfg(target_family = "wasm")]
    GpuChanged,
}

impl From<Event> for HostEvent {
    fn from(event: Event) -> HostEvent {
        HostEvent::Access(event)
    }
}

pub(crate) struct Tool {
    adapter: Adapter,
    /// A tool is attached, so the scene builds its tree.
    attached: bool,
    /// The tree as the page's elements; none when the page says it is not wanted.
    #[cfg(target_family = "wasm")]
    mirror: Option<crate::web::Mirror>,
}

impl Tool {
    /// Must be made before `window` is first shown.
    pub(crate) fn new(
        el: &ActiveEventLoop,
        window: &Window,
        proxy: EventLoopProxy<HostEvent>,
    ) -> Tool {
        #[cfg(target_family = "wasm")]
        let mirror = match winit::platform::web::WindowExtWebSys::canvas(window)
            .ok_or_else(|| "the window has no canvas".to_string())
            .and_then(|canvas| crate::web::Mirror::new(&canvas, &proxy))
        {
            Ok(mirror) => mirror,
            Err(e) => {
                crate::web::warn(&format!("weft: no accessibility tree for the page: {e}"));
                None
            }
        };
        Tool {
            adapter: Adapter::with_event_loop_proxy(el, window, proxy),
            attached: false,
            #[cfg(target_family = "wasm")]
            mirror,
        }
    }

    /// Lets the adapter see a window event, before the window handles it.
    pub(crate) fn process_event(&mut self, window: &Window, event: &WindowEvent) {
        self.adapter.process_event(window, event);
    }

    /// A tool attached, detached or asked for something. `scale` is the window's.
    pub(crate) fn handle(&mut self, scene: &mut dyn Scene, event: Event, scale: f64) {
        match event.window_event {
            Access::InitialTreeRequested => self.attach(scene, scale),
            Access::ActionRequested(request) => self.action(scene, request, scale),
            Access::AccessibilityDeactivated => {
                self.attached = false;
                scene.a11y_set_active(false);
            }
        }
    }

    /// What a page's element asked of the tree.
    #[cfg(target_family = "wasm")]
    pub(crate) fn page(&mut self, scene: &mut dyn Scene, event: crate::web::A11yEvent, scale: f64) {
        match event {
            crate::web::A11yEvent::Activate => {
                self.attach(scene, scale);
                if let Some(mirror) = &mut self.mirror {
                    mirror.activated();
                }
            }
            crate::web::A11yEvent::Action(request) => self.action(scene, request, scale),
        }
    }

    /// A tool wants the tree: it is given all of it.
    fn attach(&mut self, scene: &mut dyn Scene, scale: f64) {
        if self.attached {
            return;
        }
        self.attached = true;
        scene.a11y_set_active(true);
        if let Some(tree) = scene.a11y_tree() {
            self.deliver(tree, scale);
        }
    }

    fn action(&mut self, scene: &mut dyn Scene, request: accesskit::ActionRequest, scale: f64) {
        if self.attached {
            scene.a11y_action(request);
            self.push(scene, scale);
        }
    }

    /// Gives the tool what changed in the tree since it last looked. `scale` is the window's, for
    /// a tool that wants places in px of the window (the page's).
    pub(crate) fn push(&mut self, scene: &mut dyn Scene, scale: f64) {
        if self.attached
            && let Some(update) = scene.a11y_update()
        {
            self.deliver(update, scale);
        }
    }

    fn deliver(&mut self, update: accesskit::TreeUpdate, scale: f64) {
        #[cfg(target_family = "wasm")]
        if let Some(mirror) = &mut self.mirror {
            mirror.apply(&update, scale);
        }
        #[cfg(not(target_family = "wasm"))]
        let _ = scale;
        self.adapter.update_if_active(|| update);
    }
}
