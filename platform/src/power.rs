//! The machine going to sleep and waking again, and the session ending.
//!
//! `on_power` hears each, on a thread of the system's choosing, so that a program can stop what
//! must not run asleep (a connection) and take it up again. macOS says both through the
//! workspace's notifications, Windows through the power broadcast of a hidden window on a thread
//! of its own, other desktops through logind on the system bus. A page has no such event.

/// A change of the machine's power state.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Power {
    /// The machine is about to sleep.
    Sleep,
    /// The machine woke.
    Wake,
}

/// Sets what is called with each change. `false` when this system tells nothing of it (a page).
pub fn on_power(call: impl Fn(Power) + Send + Sync + 'static) -> bool {
    imp::on_power(std::sync::Arc::new(call))
}

type Call = std::sync::Arc<dyn Fn(Power) + Send + Sync>;

#[cfg(target_os = "macos")]
mod imp {
    use std::ptr::NonNull;

    use block2::RcBlock;
    use objc2::msg_send_id;
    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    use objc2_app_kit::NSWorkspace;
    use objc2_foundation::{NSNotification, NSString};

    use super::{Call, Power};

    thread_local! {
        /// The observers, which the center holds weakly: kept for the life of the thread.
        static TOKENS: std::cell::RefCell<Vec<Retained<AnyObject>>> =
            const { std::cell::RefCell::new(Vec::new()) };
    }

    /// Calls `call` for each posting of the workspace's notification `name`.
    pub(crate) fn observe(name: &str, call: impl Fn() + 'static) {
        let block = RcBlock::new(move |_: NonNull<NSNotification>| call());
        // SAFETY: plain getters of the workspace, and an observer whose block the center
        // copies; the token it returns is kept.
        unsafe {
            let center = NSWorkspace::sharedWorkspace().notificationCenter();
            let token: Retained<AnyObject> = msg_send_id![
                &*center,
                addObserverForName: &*NSString::from_str(name),
                object: std::ptr::null::<AnyObject>(),
                queue: std::ptr::null::<AnyObject>(),
                usingBlock: &*block
            ];
            TOKENS.with(|t| t.borrow_mut().push(token));
        }
    }

    /// `observe` for a notification posted to the centre of the process, not the workspace's.
    pub(crate) fn observe_default(name: &str, call: impl Fn() + 'static) {
        let block = RcBlock::new(move |_: NonNull<NSNotification>| call());
        // SAFETY: the process's notification centre, and an observer whose block the centre
        // copies; the token it returns is kept.
        unsafe {
            let center = objc2_foundation::NSNotificationCenter::defaultCenter();
            let token: Retained<AnyObject> = msg_send_id![
                &*center,
                addObserverForName: &*NSString::from_str(name),
                object: std::ptr::null::<AnyObject>(),
                queue: std::ptr::null::<AnyObject>(),
                usingBlock: &*block
            ];
            TOKENS.with(|t| t.borrow_mut().push(token));
        }
    }

    pub(super) fn on_power(call: Call) -> bool {
        if objc2_foundation::MainThreadMarker::new().is_none() {
            return false;
        }
        let sleep = call.clone();
        observe("NSWorkspaceWillSleepNotification", move || {
            sleep(Power::Sleep)
        });
        observe("NSWorkspaceDidWakeNotification", move || call(Power::Wake));
        true
    }
}

#[cfg(target_os = "windows")]
mod imp {
    use std::cell::RefCell;
    use std::ptr::{null, null_mut};

    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, HWND_MESSAGE, MSG,
        RegisterClassW, TranslateMessage, WM_POWERBROADCAST, WNDCLASSW,
    };

    use super::{Call, Power};

    const PBT_APMSUSPEND: usize = 0x0004;
    const PBT_APMRESUMEAUTOMATIC: usize = 0x0012;

    thread_local! {
        static CALL: RefCell<Option<Call>> = const { RefCell::new(None) };
    }

    unsafe extern "system" fn procedure(
        window: HWND,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        if message == WM_POWERBROADCAST {
            let change = match wparam {
                PBT_APMSUSPEND => Some(Power::Sleep),
                PBT_APMRESUMEAUTOMATIC => Some(Power::Wake),
                _ => None,
            };
            if let Some(change) = change {
                CALL.with(|c| {
                    if let Some(call) = c.borrow().as_ref() {
                        call(change);
                    }
                });
            }
            return 1;
        }
        // SAFETY: the arguments are the ones the system gave this procedure.
        unsafe { DefWindowProcW(window, message, wparam, lparam) }
    }

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub(super) fn on_power(call: Call) -> bool {
        let spawned = std::thread::Builder::new()
            .name("weft-power".into())
            .spawn(move || {
                CALL.with(|c| *c.borrow_mut() = Some(call));
                let class = wide("WeftPowerWatcher");
                // SAFETY: a window class and a message-only window of it, made and served on
                // this thread, which runs its messages until the process ends.
                unsafe {
                    let instance = GetModuleHandleW(null());
                    let mut description: WNDCLASSW = std::mem::zeroed();
                    description.lpfnWndProc = Some(procedure);
                    description.hInstance = instance;
                    description.lpszClassName = class.as_ptr();
                    RegisterClassW(&description);
                    let window = CreateWindowExW(
                        0,
                        class.as_ptr(),
                        class.as_ptr(),
                        0,
                        0,
                        0,
                        0,
                        0,
                        HWND_MESSAGE,
                        null_mut(),
                        instance,
                        null(),
                    );
                    if window.is_null() {
                        return;
                    }
                    let mut message: MSG = std::mem::zeroed();
                    while GetMessageW(&mut message, null_mut(), 0, 0) > 0 {
                        TranslateMessage(&message);
                        DispatchMessageW(&message);
                    }
                }
            });
        spawned.is_ok()
    }
}

#[cfg(not(any(target_os = "macos", target_os = "windows", target_family = "wasm")))]
mod imp {
    use zbus::blocking::{Connection, Proxy};

    use super::{Call, Power};

    pub(super) fn on_power(call: Call) -> bool {
        let spawned = std::thread::Builder::new()
            .name("weft-power".into())
            .spawn(move || {
                let Ok(connection) = Connection::system() else {
                    return;
                };
                let Ok(manager) = Proxy::new(
                    &connection,
                    "org.freedesktop.login1",
                    "/org/freedesktop/login1",
                    "org.freedesktop.login1.Manager",
                ) else {
                    return;
                };
                let Ok(signals) = manager.receive_signal("PrepareForSleep") else {
                    return;
                };
                for message in signals {
                    // The signal says `true` as the machine goes to sleep and `false` as it wakes.
                    if let Ok(going) = message.body().deserialize::<bool>() {
                        call(if going { Power::Sleep } else { Power::Wake });
                    }
                }
            });
        spawned.is_ok()
    }
}

#[cfg(target_family = "wasm")]
mod imp {
    use super::Call;

    pub(super) fn on_power(_: Call) -> bool {
        false
    }
}

#[cfg(target_os = "macos")]
pub(crate) use imp::{observe, observe_default};
