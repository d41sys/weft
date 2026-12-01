//! The windows of a host: how a scene asks for another window to be opened, or for one to be
//! closed, and how those asks reach the host's event loop.
//!
//! The host hands every scene the same `Windows` (`Scene::attach_windows`). What a scene asks for
//! is kept in a queue that the host empties at the end of each turn of its loop, in the order the
//! asks were made.

use std::cell::RefCell;
use std::rc::Rc;

use weft_base::Size;

use crate::scene::Scene;

/// A window of the host, named by the app. `WindowId::MAIN` is the window `run_scene` opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct WindowId(pub u64);

impl WindowId {
    pub const MAIN: WindowId = WindowId(0);
}

/// A scene the host and its owner both hold.
pub type SharedScene = Rc<RefCell<dyn Scene>>;

/// What the host is asked to do about a window.
pub(crate) enum WindowCommand {
    Open {
        id: WindowId,
        title: String,
        size: Size,
        scene: SharedScene,
    },
    Close(WindowId),
    /// Opens the main window again if it is closed.
    ShowMain,
    /// The badge on the Dock icon.
    Badge(Option<String>),
    /// Ends the run.
    Quit,
}

/// What a scene asks of the host about windows. Main thread only; cheap to clone; all clones
/// share one queue.
#[derive(Clone, Default)]
pub struct Windows {
    queue: Rc<RefCell<Vec<WindowCommand>>>,
}

impl Windows {
    pub fn new() -> Windows {
        Windows::default()
    }

    /// Asks for a window with this id, title and logical size showing `scene`. Done by the host
    /// at the end of the current turn of its loop. An id that already has a window is ignored.
    /// When the window cannot be made, `scene` is told it was closed.
    pub fn open(&self, id: WindowId, title: impl Into<String>, size: Size, scene: SharedScene) {
        self.queue.borrow_mut().push(WindowCommand::Open {
            id,
            title: title.into(),
            size,
            scene,
        });
    }

    /// Asks for the window to be closed (as if the person closed it). An id the host has no
    /// window for (already closed, never opened) is ignored.
    pub fn close(&self, id: WindowId) {
        self.queue.borrow_mut().push(WindowCommand::Close(id));
    }

    /// Asks for the main window (`WindowId::MAIN`, the one `run_scene` opened) to be opened again
    /// when it was closed while the application kept running. Ignored while it is open.
    pub fn show_main(&self) {
        self.queue.borrow_mut().push(WindowCommand::ShowMain);
    }

    /// Puts `label` on the application's Dock icon; `None` takes it off.
    pub fn set_badge(&self, label: Option<String>) {
        self.queue.borrow_mut().push(WindowCommand::Badge(label));
    }

    /// Asks the application to quit: every window is closed and the run ends, whatever the
    /// `Lifetime` is.
    pub fn quit(&self) {
        self.queue.borrow_mut().push(WindowCommand::Quit);
    }

    /// What was asked since the last call, oldest first.
    pub(crate) fn take(&self) -> Vec<WindowCommand> {
        std::mem::take(&mut *self.queue.borrow_mut())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use weft_base::Point;
    use weft_gfx::DisplayList;
    use weft_text::FontSystem;

    use crate::scene::{Cursor, KeyEvent, Mods};

    /// A scene that shows nothing.
    #[derive(Default)]
    struct Blank {
        list: DisplayList,
        fonts: FontSystem,
    }

    impl Scene for Blank {
        fn resize(&mut self, _: Size, _: f32) {}
        fn set_dark(&mut self, _: bool) {}
        fn set_reduced_motion(&mut self, _: bool) {}
        fn pointer_move(&mut self, _: Point) {}
        fn pointer_leave(&mut self) {}
        fn pointer_down(&mut self, _: Point, _: u8, _: Mods) {}
        fn pointer_up(&mut self, _: Point) {}
        fn wheel(&mut self, _: Point, _: f32, _: f32) {}
        fn key_down(&mut self, _: &KeyEvent) {}
        fn cursor(&self) -> Cursor {
            Cursor::Default
        }
        fn is_dirty(&self) -> bool {
            false
        }
        fn frame(&mut self) -> (&DisplayList, &mut FontSystem) {
            (&self.list, &mut self.fonts)
        }
    }

    fn blank() -> SharedScene {
        Rc::new(RefCell::new(Blank::default()))
    }

    #[test]
    fn the_main_window_is_id_zero() {
        assert_eq!(WindowId::MAIN, WindowId(0));
        assert_ne!(WindowId::MAIN, WindowId(1));
    }

    #[test]
    fn a_new_queue_is_empty() {
        assert!(Windows::new().take().is_empty());
    }

    #[test]
    fn asks_come_out_in_the_order_they_were_made_and_only_once() {
        let windows = Windows::new();
        let scene = blank();
        windows.open(
            WindowId(1),
            "Settings",
            Size::new(400.0, 300.0),
            scene.clone(),
        );
        windows.close(WindowId(2));
        windows.open(
            WindowId(3),
            String::from("Notes"),
            Size::new(10.0, 20.0),
            scene,
        );
        windows.close(WindowId(1));

        let taken = windows.take();
        assert_eq!(taken.len(), 4);
        match &taken[0] {
            WindowCommand::Open {
                id, title, size, ..
            } => {
                assert_eq!(*id, WindowId(1));
                assert_eq!(title, "Settings");
                assert_eq!(*size, Size::new(400.0, 300.0));
            }
            _ => panic!("the first ask was to open"),
        }
        assert!(matches!(taken[1], WindowCommand::Close(WindowId(2))));
        match &taken[2] {
            WindowCommand::Open { id, title, .. } => {
                assert_eq!(*id, WindowId(3));
                assert_eq!(title, "Notes");
            }
            _ => panic!("the third ask was to open"),
        }
        assert!(matches!(taken[3], WindowCommand::Close(WindowId(1))));

        assert!(windows.take().is_empty(), "what was taken is gone");
    }

    #[test]
    fn the_asks_of_the_application_are_queued_with_the_others() {
        let windows = Windows::new();
        windows.set_badge(Some("3".into()));
        windows.show_main();
        windows.set_badge(None);
        windows.quit();
        let taken = windows.take();
        assert_eq!(taken.len(), 4);
        assert!(matches!(&taken[0], WindowCommand::Badge(Some(b)) if b == "3"));
        assert!(matches!(taken[1], WindowCommand::ShowMain));
        assert!(matches!(taken[2], WindowCommand::Badge(None)));
        assert!(matches!(taken[3], WindowCommand::Quit));
    }

    #[test]
    fn clones_share_one_queue() {
        let windows = Windows::new();
        let other = windows.clone();
        other.close(WindowId(7));
        windows.open(WindowId(8), "B", Size::new(1.0, 1.0), blank());
        other.close(WindowId(8));

        let taken = other.take();
        assert_eq!(taken.len(), 3);
        assert!(matches!(taken[0], WindowCommand::Close(WindowId(7))));
        assert!(matches!(
            taken[1],
            WindowCommand::Open {
                id: WindowId(8),
                ..
            }
        ));
        assert!(matches!(taken[2], WindowCommand::Close(WindowId(8))));
        assert!(
            windows.take().is_empty(),
            "the other handle sees the same drain"
        );
    }

    #[test]
    fn a_queued_scene_is_the_one_that_was_handed_over() {
        let windows = Windows::new();
        let scene = blank();
        windows.open(WindowId(1), "A", Size::new(1.0, 1.0), scene.clone());
        let taken = windows.take();
        let WindowCommand::Open { scene: queued, .. } = &taken[0] else {
            panic!("an open");
        };
        assert!(Rc::ptr_eq(queued, &scene));
    }
}
