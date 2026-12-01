//! The adapter that lets the window be read by assistive tools. The scene builds the tree and
//! carries out what is asked of it (see `Scene`); this file is the part that talks to the
//! system: it is made before the window is shown, hears when a tool attaches or detaches and
//! what it asks for, and hands it the scene's updates. Each window of the host has an adapter of
//! its own; the events name the window they are for.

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
    /// An item the app made was chosen in a menu of the system.
    Menu(u32),
    /// The system asks the application to reopen (a click on its Dock icon).
    Reopen,
    /// The page says something the window library does not (the web).
    #[cfg(target_family = "wasm")]
    Page(crate::web::PageEvent),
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
}

impl Tool {
    /// Must be made before `window` is first shown.
    pub(crate) fn new(
        el: &ActiveEventLoop,
        window: &Window,
        proxy: EventLoopProxy<HostEvent>,
    ) -> Tool {
        Tool {
            adapter: Adapter::with_event_loop_proxy(el, window, proxy),
            attached: false,
        }
    }

    /// Lets the adapter see a window event, before the window handles it.
    pub(crate) fn process_event(&mut self, window: &Window, event: &WindowEvent) {
        self.adapter.process_event(window, event);
    }

    /// A tool attached, detached or asked for something.
    pub(crate) fn handle(&mut self, scene: &mut dyn Scene, event: Event) {
        match event.window_event {
            Access::InitialTreeRequested => {
                self.attached = true;
                scene.a11y_set_active(true);
                if let Some(tree) = scene.a11y_tree() {
                    self.adapter.update_if_active(|| tree);
                }
            }
            Access::ActionRequested(request) => {
                scene.a11y_action(request);
                self.push(scene);
            }
            Access::AccessibilityDeactivated => {
                self.attached = false;
                scene.a11y_set_active(false);
            }
        }
    }

    /// Gives the tool what changed in the tree since it last looked.
    pub(crate) fn push(&mut self, scene: &mut dyn Scene) {
        if self.attached
            && let Some(update) = scene.a11y_update()
        {
            self.adapter.update_if_active(|| update);
        }
    }
}
