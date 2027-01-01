//! A real panel of macOS opens and closes, and the program goes on. Closing a window ends in
//! AppKit, where a mistake is an exception that ends the process, so no test without a window can
//! see it. The event loop needs the main thread: this test has no harness.

#[cfg(target_os = "macos")]
fn main() {
    use std::thread::sleep;
    use std::time::Duration;

    use weft_core::{Act, Cx, El, Material, Window, WindowLevel, text};

    type State = Option<Window<()>>;

    fn view(_: &State, _: &Cx) -> El<State> {
        text("The window behind the panel")
    }

    fn panel() -> Window<()> {
        Window::new("Panel", (200.0, 80.0), (), |(), _| text("A panel"))
            .level(WindowLevel::Floating)
            .borderless()
    }

    /// The panels the system has for this program, as whether each can take the keys.
    fn panels() -> Vec<bool> {
        use objc2::rc::Retained;
        use objc2::runtime::AnyObject;
        use objc2::{class, msg_send};
        // SAFETY: plain getters of AppKit, on the main thread.
        unsafe {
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
                .map(|w| {
                    let hides: bool = msg_send![&*w, hidesOnDeactivate];
                    assert!(!hides, "the panel stays when another program is in front");
                    msg_send![&*w, canBecomeKeyWindow]
                })
                .collect()
        }
    }

    fn show(shown: &mut State, a: &mut Act, window: Window<()>) {
        a.open_window(&window);
        *shown = Some(window);
    }

    fn open(shown: &mut State, a: &mut Act) {
        show(shown, a, panel().non_activating());
    }

    // AppKit's title bar and its glass observe the window too, from when it is shown.
    fn open_framed(shown: &mut State, a: &mut Act) {
        let framed = Window::new("Framed", (200.0, 80.0), (), |(), _| text("A framed panel"));
        show(shown, a, framed.non_activating());
    }

    fn open_glass(shown: &mut State, a: &mut Act) {
        let glass = panel().material(Material::Glass);
        show(shown, a, glass.non_activating());
    }

    fn open_sign(shown: &mut State, a: &mut Act) {
        show(shown, a, panel().takes_no_keys());
    }

    fn close(shown: &mut State, a: &mut Act) {
        let window = shown.take().expect("the panel was opened");
        assert!(window.is_open(), "the panel is open before it is closed");
        // Of the two windows of the system, the one behind is no panel.
        let keys = window.runtime().window_options().takes_keys;
        assert_eq!(
            panels(),
            [keys],
            "a panel, and whether it can take the keys"
        );
        a.close_window(window.id());
    }

    // The test ends here, as the event loop may end the process itself.
    fn done(_: &mut State, _: &mut Act) {
        println!("panels and a sign open and close: ok");
        std::process::exit(0);
    }

    weft_core::run_with("Behind", (200.0, 80.0), None, view, |rt| {
        let proxy = rt.proxy();
        std::thread::spawn(move || {
            let (told, hears) = std::sync::mpsc::channel();
            // Each step waits for the one before, and then a moment for the system to take in
            // what it did: a closed window is let go at a later turn of its loop.
            let steps: [fn(&mut State, &mut Act); 10] = [
                |_, _| (),
                open,
                close,
                open_framed,
                close,
                open_glass,
                close,
                open_sign,
                close,
                done,
            ];
            for step in steps {
                let told = told.clone();
                proxy.send(move |shown: &mut State, a: &mut Act| {
                    step(shown, a);
                    let _ = told.send(());
                });
                if hears.recv_timeout(Duration::from_secs(60)).is_err() {
                    eprintln!("the window stopped answering");
                    std::process::exit(1);
                }
                sleep(Duration::from_millis(500));
            }
        });
    })
    .expect("the window opens");
    panic!("the application ended before the panel was closed");
}

#[cfg(not(target_os = "macos"))]
fn main() {}
