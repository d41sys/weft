//! System-wide hot keys: a chord that works in any program, not only while a window of the app
//! has the focus.
//!
//! `register_hotkey` asks the system for a chord and keeps it until the `HotKey` it returns is
//! dropped. The system tells one handler for the whole application which chord was pressed, by the
//! number the registration was given, and the handler calls what was registered under it. It
//! runs in the loop of the application's main thread, between events, like the rest of the
//! system's calls, so what is called is to hand the press on (to the loop of the host, with a
//! proxy that may be sent from any thread) and not to reach into the state of a scene.
//!
//! A chord is told when it goes down and when its key comes up (`HotKeyEvent`), which is what
//! a push-to-talk key needs. macOS has both; no other system has hot keys here at all.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard};

use crate::scene::KeyEvent;

/// What happened to a registered chord.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HotKeyEvent {
    /// The chord went down.
    Pressed,
    /// The key of the chord came up, whether or not the modifiers are still held.
    Released,
}

/// What a registered chord does when it is pressed or let go.
type Callback = Arc<dyn Fn(HotKeyEvent) + Send + Sync>;

/// The chords that are registered, by the number each was given.
static TABLE: LazyLock<Mutex<HashMap<u32, Callback>>> = LazyLock::new(Mutex::default);

/// The number the next registration gets; 0 is not given.
static NEXT_ID: AtomicU32 = AtomicU32::new(1);

fn table() -> MutexGuard<'static, HashMap<u32, Callback>> {
    // A callback that panicked did not hold the lock: the table is as it was.
    TABLE.lock().unwrap_or_else(|e| e.into_inner())
}

/// A system-wide key chord that is registered until this value is dropped.
pub struct HotKey {
    handle: sys::Handle,
    id: u32,
}

impl HotKey {
    /// Gives the chord back to the system. The same as dropping the value.
    pub fn unregister(self) {}
}

impl Drop for HotKey {
    fn drop(&mut self) {
        table().remove(&self.id);
        sys::unregister(&self.handle);
    }
}

/// Registers `chord` (a `KeyEvent`: `key` named as `KeyEvent` documents, letters in either case;
/// `mods` cmd, ctrl, alt, shift) as a system-wide hot key: while it is registered, pressing it in
/// any program calls `on_press`, on the main thread, in the loop of the application. `Err` when
/// the key is not one that can be registered, or the system refuses (another program or
/// registration already holds the chord).
pub fn register_hotkey(
    chord: &KeyEvent,
    on_press: impl Fn() + Send + Sync + 'static,
) -> Result<HotKey, String> {
    register_hotkey_events(chord, move |event| {
        if event == HotKeyEvent::Pressed {
            on_press();
        }
    })
}

/// `register_hotkey` for a callback that is told when the chord goes down and when its key comes
/// up again.
pub fn register_hotkey_events(
    chord: &KeyEvent,
    on_event: impl Fn(HotKeyEvent) + Send + Sync + 'static,
) -> Result<HotKey, String> {
    let code = key_code(&chord.key)
        .ok_or_else(|| format!("{:?} is not a key that can be a hot key", chord.key))?;
    let mods = modifier_bits(chord);
    sys::install_handler()?;
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    // In the table first: the chord can be pressed the moment it is registered.
    table().insert(id, Arc::new(on_event));
    match sys::register(code, mods, id) {
        Ok(handle) => Ok(HotKey { handle, id }),
        Err(e) => {
            table().remove(&id);
            Err(e)
        }
    }
}

/// The chord registered under `id` was pressed or let go.
#[cfg(any(target_os = "macos", test))]
pub(crate) fn fire(id: u32, event: HotKeyEvent) {
    // The callback runs with the table free: it may register or drop hot keys itself.
    let callback = table().get(&id).cloned();
    if let Some(callback) = callback {
        callback(event);
    }
}

/// The system's modifier bits of the chord: command, shift, option, control.
fn modifier_bits(chord: &KeyEvent) -> u32 {
    const COMMAND: u32 = 0x100;
    const SHIFT: u32 = 0x200;
    const OPTION: u32 = 0x800;
    const CONTROL: u32 = 0x1000;
    let m = chord.mods;
    [
        (m.cmd, COMMAND),
        (m.shift, SHIFT),
        (m.alt, OPTION),
        (m.ctrl, CONTROL),
    ]
    .into_iter()
    .filter(|(held, _)| *held)
    .fold(0, |bits, (_, bit)| bits | bit)
}

/// The system's code of the key a `KeyEvent` names, on an ANSI keyboard; `None` for a key with no
/// such name.
fn key_code(key: &str) -> Option<u32> {
    let mut chars = key.chars();
    if let (Some(c), None) = (chars.next(), chars.next()) {
        return Some(match c.to_ascii_lowercase() {
            'a' => 0,
            's' => 1,
            'd' => 2,
            'f' => 3,
            'h' => 4,
            'g' => 5,
            'z' => 6,
            'x' => 7,
            'c' => 8,
            'v' => 9,
            'b' => 11,
            'q' => 12,
            'w' => 13,
            'e' => 14,
            'r' => 15,
            'y' => 16,
            't' => 17,
            '1' => 18,
            '2' => 19,
            '3' => 20,
            '4' => 21,
            '6' => 22,
            '5' => 23,
            '=' => 24,
            '9' => 25,
            '7' => 26,
            '-' => 27,
            '8' => 28,
            '0' => 29,
            ']' => 30,
            'o' => 31,
            'u' => 32,
            '[' => 33,
            'i' => 34,
            'p' => 35,
            'l' => 37,
            'j' => 38,
            '\'' => 39,
            'k' => 40,
            ';' => 41,
            '\\' => 42,
            ',' => 43,
            '/' => 44,
            'n' => 45,
            'm' => 46,
            '.' => 47,
            ' ' => 49,
            '`' => 50,
            _ => return None,
        });
    }
    Some(match key {
        "Enter" => 36,
        "Tab" => 48,
        "Space" => 49,
        "Backspace" => 51,
        "Escape" => 53,
        "Delete" => 117,
        "Home" => 115,
        "End" => 119,
        "PageUp" => 116,
        "PageDown" => 121,
        "ArrowLeft" => 123,
        "ArrowRight" => 124,
        "ArrowDown" => 125,
        "ArrowUp" => 126,
        "F1" => 122,
        "F2" => 120,
        "F3" => 99,
        "F4" => 118,
        "F5" => 96,
        "F6" => 97,
        "F7" => 98,
        "F8" => 100,
        "F9" => 101,
        "F10" => 109,
        "F11" => 103,
        "F12" => 111,
        _ => return None,
    })
}

#[cfg(target_os = "macos")]
mod sys {
    //! Carbon's hot key calls. They are the system's own way to a chord that works in every
    //! program, and need no permission from the person.

    use std::ffi::c_void;
    use std::ptr;
    use std::sync::LazyLock;

    use super::{HotKeyEvent, fire};

    /// The handle the system gives a registered chord.
    pub(super) struct Handle(*mut c_void);

    /// Tells the registrations of this application from others (`'WFHK'`).
    const SIGNATURE: u32 = u32::from_be_bytes(*b"WFHK");
    /// `'keyb'`: the class of keyboard events, and `kEventHotKeyPressed`.
    const EVENT_CLASS_KEYBOARD: u32 = u32::from_be_bytes(*b"keyb");
    const EVENT_HOT_KEY_PRESSED: u32 = 5;
    const EVENT_HOT_KEY_RELEASED: u32 = 6;
    /// `kEventParamDirectObject` and `typeEventHotKeyID`.
    const PARAM_DIRECT_OBJECT: u32 = u32::from_be_bytes(*b"----");
    const TYPE_HOT_KEY_ID: u32 = u32::from_be_bytes(*b"hkid");
    const NO_ERR: i32 = 0;
    pub(super) const EVENT_NOT_HANDLED: i32 = -9874;
    const HOT_KEY_EXISTS: i32 = -9878;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct EventHotKeyId {
        signature: u32,
        id: u32,
    }

    #[repr(C)]
    struct EventTypeSpec {
        class: u32,
        kind: u32,
    }

    type EventHandler = extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> i32;

    #[link(name = "Carbon", kind = "framework")]
    unsafe extern "C" {
        fn GetApplicationEventTarget() -> *mut c_void;
        fn InstallEventHandler(
            target: *mut c_void,
            handler: EventHandler,
            count: usize,
            types: *const EventTypeSpec,
            user_data: *mut c_void,
            out: *mut *mut c_void,
        ) -> i32;
        fn GetEventKind(event: *mut c_void) -> u32;
        fn GetEventParameter(
            event: *mut c_void,
            name: u32,
            wanted: u32,
            actual: *mut u32,
            size: usize,
            actual_size: *mut usize,
            out: *mut c_void,
        ) -> i32;
        fn RegisterEventHotKey(
            code: u32,
            modifiers: u32,
            id: EventHotKeyId,
            target: *mut c_void,
            options: u32,
            out: *mut *mut c_void,
        ) -> i32;
        fn UnregisterEventHotKey(handle: *mut c_void) -> i32;
    }

    /// Runs the callback for `id` without letting a panic unwind across the C boundary.
    pub(super) fn dispatch(id: u32, event: HotKeyEvent) -> i32 {
        if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| fire(id, event))).is_err() {
            return EVENT_NOT_HANDLED;
        }
        NO_ERR
    }

    /// The system calls this for every hot key of the application that is pressed or let go.
    extern "C" fn on_event(_next: *mut c_void, event: *mut c_void, _data: *mut c_void) -> i32 {
        let mut id = EventHotKeyId {
            signature: 0,
            id: 0,
        };
        // SAFETY: `event` is the event the system is handing over, and `id` is as big as the
        // value asked for.
        let status = unsafe {
            GetEventParameter(
                event,
                PARAM_DIRECT_OBJECT,
                TYPE_HOT_KEY_ID,
                ptr::null_mut(),
                size_of::<EventHotKeyId>(),
                ptr::null_mut(),
                (&mut id as *mut EventHotKeyId).cast(),
            )
        };
        if status != NO_ERR || id.signature != SIGNATURE {
            return EVENT_NOT_HANDLED;
        }
        // SAFETY: `event` is the event the system is handing over.
        let event = match unsafe { GetEventKind(event) } {
            EVENT_HOT_KEY_PRESSED => HotKeyEvent::Pressed,
            EVENT_HOT_KEY_RELEASED => HotKeyEvent::Released,
            _ => return EVENT_NOT_HANDLED,
        };
        dispatch(id.id, event)
    }

    /// The one handler for the whole application, installed the first time it is asked.
    static HANDLER: LazyLock<Result<(), String>> = LazyLock::new(|| {
        let spec = [
            EventTypeSpec {
                class: EVENT_CLASS_KEYBOARD,
                kind: EVENT_HOT_KEY_PRESSED,
            },
            EventTypeSpec {
                class: EVENT_CLASS_KEYBOARD,
                kind: EVENT_HOT_KEY_RELEASED,
            },
        ];
        // SAFETY: the target is the application's, the handler has the signature the system
        // calls it with, and `spec` is read during the call only.
        let status = unsafe {
            InstallEventHandler(
                GetApplicationEventTarget(),
                on_event,
                spec.len(),
                spec.as_ptr(),
                ptr::null_mut(),
                ptr::null_mut(),
            )
        };
        if status == NO_ERR {
            Ok(())
        } else {
            Err(format!(
                "cannot listen for hot keys: the system answered {status}"
            ))
        }
    });

    pub(super) fn install_handler() -> Result<(), String> {
        HANDLER.clone()
    }

    pub(super) fn register(code: u32, modifiers: u32, id: u32) -> Result<Handle, String> {
        let mut handle: *mut c_void = ptr::null_mut();
        // SAFETY: plain values and a place for the handle; the target is the application's.
        let status = unsafe {
            RegisterEventHotKey(
                code,
                modifiers,
                EventHotKeyId {
                    signature: SIGNATURE,
                    id,
                },
                GetApplicationEventTarget(),
                0,
                &mut handle,
            )
        };
        match status {
            NO_ERR if !handle.is_null() => Ok(Handle(handle)),
            NO_ERR => Err("the system gave no handle for the hot key".to_string()),
            HOT_KEY_EXISTS => {
                Err("another program or registration already holds the chord".to_string())
            }
            other => Err(format!("the system refused the hot key ({other})")),
        }
    }

    pub(super) fn unregister(handle: &Handle) {
        // SAFETY: the handle came from `RegisterEventHotKey` and is given back once, when its
        // `HotKey` is dropped.
        unsafe { UnregisterEventHotKey(handle.0) };
    }
}

#[cfg(not(target_os = "macos"))]
mod sys {
    //! Hot keys are not available on this system.

    pub(super) struct Handle;

    pub(super) fn install_handler() -> Result<(), String> {
        Err("system-wide hot keys are not available on this system".to_string())
    }

    pub(super) fn register(_code: u32, _modifiers: u32, _id: u32) -> Result<Handle, String> {
        Err("system-wide hot keys are not available on this system".to_string())
    }

    pub(super) fn unregister(_handle: &Handle) {}
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    /// A chord nobody uses: control, option, command and F12.
    fn rare() -> KeyEvent {
        KeyEvent::new("F12").ctrl().alt().cmd()
    }

    #[test]
    fn letters_in_either_case_are_one_key() {
        assert_eq!(key_code("a"), Some(0));
        assert_eq!(key_code("A"), Some(0));
        assert_eq!(key_code("z"), Some(6));
        assert_eq!(key_code("Z"), Some(6));
        assert_eq!(key_code("5"), Some(23));
        assert_eq!(key_code("`"), Some(50));
        assert_eq!(key_code("-"), Some(27));
        assert_eq!(key_code("="), Some(24));
        assert_eq!(key_code("["), Some(33));
        assert_eq!(key_code("]"), Some(30));
        assert_eq!(key_code(";"), Some(41));
        assert_eq!(key_code("'"), Some(39));
        assert_eq!(key_code("\\"), Some(42));
        assert_eq!(key_code(","), Some(43));
        assert_eq!(key_code("."), Some(47));
        assert_eq!(key_code("/"), Some(44));
    }

    #[test]
    fn named_keys_have_codes_and_space_is_either_name() {
        assert_eq!(key_code("Enter"), Some(36));
        assert_eq!(key_code("Space"), Some(49));
        assert_eq!(key_code(" "), Some(49));
        assert_eq!(key_code("Backspace"), Some(51));
        assert_eq!(key_code("Delete"), Some(117));
        assert_eq!(key_code("ArrowUp"), Some(126));
        assert_eq!(key_code("F1"), Some(122));
        assert_eq!(key_code("F12"), Some(111));
    }

    #[test]
    fn unknown_names_have_no_code() {
        for name in ["", "Hyper", "F13", "enter", "ab", "?", "é"] {
            assert_eq!(key_code(name), None, "{name:?}");
        }
    }

    #[test]
    fn every_letter_and_digit_has_its_own_code() {
        let mut seen = std::collections::HashSet::new();
        for c in ('a'..='z').chain('0'..='9') {
            let code = key_code(&c.to_string()).expect("a code");
            assert!(seen.insert(code), "{c} shares its code");
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn named_keys_agree_with_the_names_the_window_gives_them() {
        // `input::named_key` goes from the system's code to the name; the codes here are the
        // inverse of it.
        for code in 0..=127_u16 {
            let Some(name) = crate::input::named_key(code) else {
                continue;
            };
            let found = key_code(name).expect("a name that is a key");
            let back = crate::input::named_key(found as u16);
            assert_eq!(back, Some(name), "{name}: {code} vs {found}");
        }
    }

    #[test]
    fn modifiers_are_the_systems_bits() {
        assert_eq!(modifier_bits(&KeyEvent::new("a")), 0);
        assert_eq!(modifier_bits(&KeyEvent::new("a").cmd()), 0x100);
        assert_eq!(modifier_bits(&KeyEvent::new("a").shift()), 0x200);
        assert_eq!(modifier_bits(&KeyEvent::new("a").alt()), 0x800);
        assert_eq!(modifier_bits(&KeyEvent::new("a").ctrl()), 0x1000);
        assert_eq!(modifier_bits(&rare()), 0x1900);
    }

    #[test]
    fn an_unknown_key_is_refused_before_the_system_is_asked() {
        let Err(e) = register_hotkey(&KeyEvent::new("Hyper").cmd(), || {}) else {
            panic!("an unknown key was accepted");
        };
        assert!(e.contains("Hyper"), "{e}");
    }

    #[test]
    fn a_press_reaches_the_callback_of_its_number_only() {
        let first = Arc::new(AtomicUsize::new(0));
        let second = Arc::new(AtomicUsize::new(0));
        let (a, b) = (
            NEXT_ID.fetch_add(1, Ordering::Relaxed),
            NEXT_ID.fetch_add(1, Ordering::Relaxed),
        );
        {
            let mut table = table();
            let counter = Arc::clone(&first);
            table.insert(
                a,
                Arc::new(move |_| {
                    counter.fetch_add(1, Ordering::SeqCst);
                }),
            );
            let counter = Arc::clone(&second);
            table.insert(
                b,
                Arc::new(move |_| {
                    counter.fetch_add(1, Ordering::SeqCst);
                }),
            );
        }
        fire(a, HotKeyEvent::Pressed);
        fire(a, HotKeyEvent::Pressed);
        fire(b, HotKeyEvent::Pressed);
        assert_eq!(first.load(Ordering::SeqCst), 2);
        assert_eq!(second.load(Ordering::SeqCst), 1);

        // A number nobody holds is nothing.
        fire(u32::MAX, HotKeyEvent::Pressed);
        assert_eq!(first.load(Ordering::SeqCst), 2);

        {
            let mut table = table();
            table.remove(&a);
            table.remove(&b);
        }
        fire(a, HotKeyEvent::Pressed);
        assert_eq!(first.load(Ordering::SeqCst), 2, "a removed chord is silent");
    }

    #[test]
    fn a_release_is_told_as_a_release() {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let log = Arc::clone(&seen);
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        table().insert(id, Arc::new(move |e| log.lock().unwrap().push(e)));
        fire(id, HotKeyEvent::Pressed);
        fire(id, HotKeyEvent::Released);
        assert_eq!(
            *seen.lock().unwrap(),
            [HotKeyEvent::Pressed, HotKeyEvent::Released]
        );
        table().remove(&id);
    }

    #[test]
    fn a_callback_may_register_and_drop_hot_keys_itself() {
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let done = Arc::new(AtomicUsize::new(0));
        let flag = Arc::clone(&done);
        table().insert(
            id,
            Arc::new(move |_| {
                // Takes the table lock itself, which `fire` must not be holding.
                let _ = register_hotkey(&KeyEvent::new("Hyper"), || {});
                flag.fetch_add(1, Ordering::SeqCst);
            }),
        );
        fire(id, HotKeyEvent::Pressed);
        assert_eq!(done.load(Ordering::SeqCst), 1);
        table().remove(&id);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_panicking_callback_does_not_unwind_past_the_handler() {
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        table().insert(
            id,
            Arc::new(|_| {
                panic!("hotkey callback failure");
            }),
        );
        let status = sys::dispatch(id, HotKeyEvent::Pressed);
        table().remove(&id);
        assert_eq!(status, sys::EVENT_NOT_HANDLED);
    }

    /// Registers with the system: a chord can be held once, and is free again when its `HotKey`
    /// is dropped. Passes quietly where the system gives no hot keys to a process of this kind.
    #[cfg(target_os = "macos")]
    #[test]
    fn the_system_holds_a_chord_once_until_it_is_given_back() {
        let first = match register_hotkey(&rare(), || {}) {
            Ok(first) => first,
            Err(e) => {
                eprintln!("the system gave no hot key to the test process: {e}: skipped");
                return;
            }
        };
        let Err(e) = register_hotkey(&rare(), || {}) else {
            panic!("the chord was registered twice");
        };
        assert!(e.contains("already holds"), "{e}");
        // A different chord is no trouble.
        let other = register_hotkey(&KeyEvent::new("F11").ctrl().alt().cmd(), || {})
            .expect("a different chord");
        first.unregister();
        let again = register_hotkey(&rare(), || {}).expect("the chord is free once dropped");
        drop(again);
        drop(other);
    }
}
