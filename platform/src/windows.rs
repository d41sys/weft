//! The windows of a host: how a scene asks for another window to be opened, or for one to be
//! closed, and how those asks reach the host's event loop.
//!
//! The host hands every scene the same `Windows` (`Scene::attach_windows`). What a scene asks for
//! is kept in a queue that the host empties at the end of each turn of its loop, in the order the
//! asks were made.

use std::cell::RefCell;
use std::rc::Rc;

use std::path::PathBuf;
use weft_base::Size;
use weft_gfx::RgbaImage;

use crate::scene::{KeyEvent, Scene};

/// A window of the host, named by the app. `WindowId::MAIN` is the window `run_scene` opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct WindowId(pub u64);

impl WindowId {
    /// Identifier of the primary window opened by `run_scene`.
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
    /// Brings the window forward: opens the main window again if it is closed, and for a window
    /// that is open takes it out of the Dock and puts it in front (`front::steps`).
    Front(WindowId),
    /// The badge on the Dock icon.
    Badge(Option<String>),
    /// The window's title.
    Title(WindowId, String),
    RepresentedFile(WindowId, Option<PathBuf>, bool),
    AppIcon(Option<RgbaImage>),
    /// Ends the run, when the first scene lets it.
    Quit,
    Minimise(WindowId),
    /// Zooms the window, or takes it back to the size it had.
    Zoom(WindowId),
    FullScreen(WindowId, bool),
    /// Puts the window in the middle of the main screen.
    Center(WindowId),
}

/// What a scene asks of the host about windows. Main thread only; cheap to clone; all clones
/// share one queue.
#[derive(Clone, Default)]
pub struct Windows {
    queue: Rc<RefCell<Vec<WindowCommand>>>,
}

impl Windows {
    /// Creates an empty window command queue.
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

    /// Asks for the window to be brought forward: out of the Dock if it was minimised, above
    /// the other windows with the keys, and, when it is a window that activates the application
    /// and the application is behind other programs, the application made the active one. A
    /// window that is in front already is left as it is. Only the main window can be opened by
    /// this, when it was closed while the application kept running; an id the host has no
    /// window for is ignored.
    pub fn bring_forward(&self, id: WindowId) {
        self.queue.borrow_mut().push(WindowCommand::Front(id));
    }

    /// `bring_forward` for the main window (`WindowId::MAIN`, the one `run_scene` opened), which
    /// is opened again when it was closed while the application kept running.
    pub fn show_main(&self) {
        self.bring_forward(WindowId::MAIN);
    }

    /// Puts `label` on the application's Dock icon; `None` takes it off.
    pub fn set_badge(&self, label: Option<String>) {
        self.queue.borrow_mut().push(WindowCommand::Badge(label));
    }

    /// Names a window: its title bar, the system's window list, and the page's title on the
    /// web. An id the host has no window for is ignored.
    pub fn set_title(&self, id: WindowId, title: String) {
        self.queue
            .borrow_mut()
            .push(WindowCommand::Title(id, title));
    }

    /// Sets the file shown in a window's title bar and whether it has unsaved changes.
    pub fn set_represented_file(&self, id: WindowId, path: Option<PathBuf>, edited: bool) {
        self.queue
            .borrow_mut()
            .push(WindowCommand::RepresentedFile(id, path, edited));
    }

    /// Changes the icon of the running application.
    pub fn set_app_icon(&self, icon: Option<RgbaImage>) {
        self.queue.borrow_mut().push(WindowCommand::AppIcon(icon));
    }

    /// Asks for the window to go into the Dock (the taskbar).
    pub fn minimise(&self, id: WindowId) {
        self.queue.borrow_mut().push(WindowCommand::Minimise(id));
    }

    /// Asks for the window to be zoomed to the size the system gives it, or back.
    pub fn toggle_zoom(&self, id: WindowId) {
        self.queue.borrow_mut().push(WindowCommand::Zoom(id));
    }

    /// Asks for the window to be full screen, or not.
    pub fn set_full_screen(&self, id: WindowId, on: bool) {
        self.queue
            .borrow_mut()
            .push(WindowCommand::FullScreen(id, on));
    }

    /// Asks for the window to be put in the middle of the main screen.
    pub fn center(&self, id: WindowId) {
        self.queue.borrow_mut().push(WindowCommand::Center(id));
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

/// Who an item of the menu bar went to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuTarget {
    /// The window that has the keys, which had a shortcut for the item's chord.
    KeyWindow,
    /// The first window, which owns the menu bar.
    Main,
}

/// Tells the scenes that an item of the menu bar was chosen: the window that has the keys
/// (`key`) first, then the main window (`main`), which owns the bar.
///
/// An item numbered by the main scene can be run by it alone; but an item that shows a chord
/// stands for that chord, and a window other than the main one that has the keys may have its
/// own shortcut for it (`Scene::shortcut_chosen`). That window answers first. When it has none,
/// or no window has the keys, or the main window has them, the item goes to the main scene as
/// `Scene::menu_chosen(id)`. A scene that is borrowed at the moment (it is running) is passed
/// over.
pub fn route_menu(
    key: Option<&SharedScene>,
    main: &SharedScene,
    id: u32,
    chord: Option<&KeyEvent>,
) -> MenuTarget {
    if let (Some(key), Some(chord)) = (key, chord)
        && !std::ptr::addr_eq(Rc::as_ptr(key), Rc::as_ptr(main))
        && let Ok(mut scene) = key.try_borrow_mut()
        && scene.shortcut_chosen(chord)
    {
        return MenuTarget::KeyWindow;
    }
    if let Ok(mut scene) = main.try_borrow_mut() {
        scene.menu_chosen(id);
    }
    MenuTarget::Main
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
        assert!(matches!(taken[1], WindowCommand::Front(WindowId::MAIN)));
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

    /// A scene that writes down what it is told about the menu, and whether it takes chords.
    struct Rec {
        name: &'static str,
        takes: bool,
        log: Rc<RefCell<Vec<String>>>,
        list: DisplayList,
        fonts: FontSystem,
    }

    impl Rec {
        fn shared(name: &'static str, takes: bool, log: &Rc<RefCell<Vec<String>>>) -> SharedScene {
            Rc::new(RefCell::new(Rec {
                name,
                takes,
                log: Rc::clone(log),
                list: DisplayList::default(),
                fonts: FontSystem::default(),
            }))
        }
    }

    impl Scene for Rec {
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
        fn menu_chosen(&mut self, id: u32) {
            self.log
                .borrow_mut()
                .push(format!("{} menu {id}", self.name));
        }
        fn shortcut_chosen(&mut self, chord: &KeyEvent) -> bool {
            self.log
                .borrow_mut()
                .push(format!("{} chord {}", self.name, chord.key));
            self.takes
        }
        fn frame(&mut self) -> (&DisplayList, &mut FontSystem) {
            (&self.list, &mut self.fonts)
        }
    }

    #[test]
    fn a_menu_item_is_offered_to_the_key_window_and_then_goes_to_the_main_one() {
        let log = Rc::new(RefCell::new(Vec::new()));
        let (main, key) = (
            Rec::shared("main", true, &log),
            Rec::shared("key", true, &log),
        );
        let chord = KeyEvent::new("n").cmd();
        // The key window has a shortcut for it: the main window hears nothing.
        assert_eq!(
            route_menu(Some(&key), &main, 3, Some(&chord)),
            MenuTarget::KeyWindow
        );
        assert_eq!(*log.borrow(), ["key chord n"]);
        log.borrow_mut().clear();

        // It has none: the item goes to the main window, after the key window was asked.
        let key = Rec::shared("key", false, &log);
        assert_eq!(
            route_menu(Some(&key), &main, 3, Some(&chord)),
            MenuTarget::Main
        );
        assert_eq!(*log.borrow(), ["key chord n", "main menu 3"]);
        log.borrow_mut().clear();

        // An item with no chord cannot be a window's shortcut: straight to the main window.
        assert_eq!(route_menu(Some(&key), &main, 4, None), MenuTarget::Main);
        assert_eq!(*log.borrow(), ["main menu 4"]);
        log.borrow_mut().clear();

        // No window has the keys: the main window.
        assert_eq!(route_menu(None, &main, 5, Some(&chord)), MenuTarget::Main);
        assert_eq!(*log.borrow(), ["main menu 5"]);
    }

    #[test]
    fn the_main_window_is_not_asked_for_a_chord_when_it_has_the_keys() {
        let log = Rc::new(RefCell::new(Vec::new()));
        let main = Rec::shared("main", true, &log);
        let chord = KeyEvent::new("n").cmd();
        assert_eq!(
            route_menu(Some(&main), &main, 1, Some(&chord)),
            MenuTarget::Main
        );
        assert_eq!(*log.borrow(), ["main menu 1"]);
    }

    #[test]
    fn a_window_that_is_running_is_passed_over() {
        let log = Rc::new(RefCell::new(Vec::new()));
        let (main, key) = (
            Rec::shared("main", true, &log),
            Rec::shared("key", true, &log),
        );
        let chord = KeyEvent::new("n").cmd();
        let busy = key.borrow_mut();
        assert_eq!(
            route_menu(Some(&key), &main, 2, Some(&chord)),
            MenuTarget::Main
        );
        drop(busy);
        assert_eq!(*log.borrow(), ["main menu 2"]);
    }

    #[test]
    fn a_window_is_brought_forward_by_the_ask_of_any_scene() {
        let windows = Windows::new();
        windows.bring_forward(WindowId(4));
        windows.show_main();
        let taken = windows.take();
        assert_eq!(taken.len(), 2);
        assert!(matches!(taken[0], WindowCommand::Front(WindowId(4))));
        assert!(matches!(taken[1], WindowCommand::Front(WindowId::MAIN)));
    }
}
