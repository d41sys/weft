//! Real panels of macOS open and close, and the program goes on. Closing a window ends in AppKit,
//! where a mistake is an exception that ends the process, so no test without a window can see it.
//! The event loop needs the main thread, so this test has no harness.

#[cfg(target_os = "macos")]
mod mac {
    use std::cell::RefCell;
    use std::rc::Rc;
    use std::sync::mpsc::{Receiver, Sender, channel};
    use std::thread::sleep;
    use std::time::Duration;

    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    use objc2::{class, msg_send, sel};
    use weft_base::{Point, Size};
    use weft_gfx::DisplayList;
    use weft_platform::{
        Cursor, KeyEvent, Material, Mods, Scene, Waker, WindowId, WindowLevel, WindowOptions,
        Windows, run_scene,
    };
    use weft_text::FontSystem;

    const PANEL: WindowId = WindowId(1);
    const SIZE: Size = Size { w: 200.0, h: 80.0 };

    /// Shows nothing. The first window's has the panels to open, and is told when to go on.
    #[derive(Default)]
    struct Blank {
        list: DisplayList,
        fonts: FontSystem,
        options: WindowOptions,
        focus: Vec<bool>,
        windows: Windows,
        todo: Vec<WindowOptions>,
        turns: Option<(Receiver<()>, Sender<()>)>,
        shown: Option<Rc<RefCell<Blank>>>,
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
        fn window_options(&self) -> WindowOptions {
            self.options.clone()
        }
        fn focus_changed(&mut self, focused: bool) {
            self.focus.push(focused);
        }
        fn attach_windows(&mut self, windows: Windows) {
            self.windows = windows;
        }
        fn attach(&mut self, waker: Waker) {
            if self.todo.is_empty() {
                return;
            }
            let (go, next) = channel();
            let (did, done) = channel();
            self.turns = Some((next, did));
            // Each step waits for the one before, and then a moment for the system to take in
            // what it did: a closed window is let go of at a later turn of its loop.
            std::thread::spawn(move || {
                loop {
                    sleep(Duration::from_millis(500));
                    let _ = go.send(());
                    waker();
                    if done.recv_timeout(Duration::from_secs(60)).is_err() {
                        eprintln!("the window stopped answering");
                        std::process::exit(1);
                    }
                }
            });
        }
        fn poll(&mut self) {
            if let Some((next, _)) = &self.turns
                && next.try_recv().is_ok()
            {
                self.step();
                if let Some((_, did)) = &self.turns {
                    let _ = did.send(());
                }
            }
        }
    }

    impl Blank {
        /// Opens the next panel, or looks at the open one and closes it.
        fn step(&mut self) {
            if let Some(shown) = self.shown.take() {
                let shown = shown.borrow();
                look(&shown.options);
                assert_ne!(
                    shown.focus.first(),
                    Some(&false),
                    "a window loses only the focus it had"
                );
                self.windows.close(PANEL);
            } else if let Some(options) = self.todo.pop() {
                let panel = Rc::new(RefCell::new(Blank {
                    options,
                    ..Blank::default()
                }));
                self.windows.open(PANEL, "Panel", SIZE, panel.clone());
                self.shown = Some(panel);
            } else {
                println!("panels and a sign open and close: ok");
                // The event loop may end the process itself, with nothing said.
                std::process::exit(0);
            }
        }
    }

    /// Of the windows the system has for this program, one is a panel, as `options` ask for.
    fn look(options: &WindowOptions) {
        // SAFETY: plain getters of AppKit, on the main thread.
        let panels: Vec<Retained<AnyObject>> = unsafe {
            let app: Retained<AnyObject> = msg_send![class!(NSApplication), sharedApplication];
            let windows: Retained<AnyObject> = msg_send![&*app, windows];
            let count: usize = msg_send![&*windows, count];
            (0..count)
                .map(|i| msg_send![&*windows, objectAtIndex: i])
                .filter(|w: &Retained<AnyObject>| {
                    w.class().name().to_string_lossy().contains("Weft")
                })
                // A closed one may be in the list until the system lets it go.
                .filter(|w| msg_send![&**w, isVisible])
                .collect()
        };
        let [panel] = &panels[..] else {
            panic!("one panel is open, not {}", panels.len());
        };
        // SAFETY: as above, and the private getter is asked only of a window that has it.
        unsafe {
            let keys: bool = msg_send![&**panel, canBecomeKeyWindow];
            assert_eq!(keys, options.takes_keys, "whether it can take the keys");
            let hides: bool = msg_send![&**panel, hidesOnDeactivate];
            assert!(!hides, "it stays when another program is in front");
            // What the window server goes by when a panel is clicked. It has no public name, and
            // the style alone can say that a click activates nothing when it does.
            if msg_send![&**panel, respondsToSelector: sel!(_preventsActivation)] {
                let kept: bool = msg_send![&**panel, _preventsActivation];
                assert!(kept, "a click leaves the application as it is");
            }
        }
    }

    pub fn main() {
        let panel = WindowOptions {
            activating: false,
            level: WindowLevel::Floating,
            borderless: true,
            ..WindowOptions::default()
        };
        // AppKit's title bar and its glass observe the window too, from when it is shown.
        let framed = WindowOptions {
            activating: false,
            ..WindowOptions::default()
        };
        let glass = WindowOptions {
            material: Some(Material::Glass),
            ..panel.clone()
        };
        let sign = WindowOptions {
            takes_keys: false,
            ..panel.clone()
        };
        let scene = Blank {
            todo: vec![sign, glass, framed, panel],
            ..Blank::default()
        };
        run_scene("Behind", SIZE, scene).expect("the window opens");
        panic!("the application ended before the panels were closed");
    }
}

#[cfg(target_os = "macos")]
fn main() {
    mac::main();
}

#[cfg(not(target_os = "macos"))]
fn main() {}
