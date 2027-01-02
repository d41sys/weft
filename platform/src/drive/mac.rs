//! Self-drive: the window host plays a list of key presses and clicks into its own window as
//! real `NSEvent`s, then writes the scene's tree to a file and quits.
//!
//! It exists to run the path no test goes through: a key handed to the window's `sendEvent:`
//! reaches the view whose class `input` swapped, whose `keyDown:` offers it to
//! `interpretKeyEvents:` and so to `insertText:` and `doCommandBySelector:`. Events an app
//! sends to its own window are not gated by the system's permission for posting events to
//! others, so this needs no permission and does not touch the keyboard, the pointer or the
//! pasteboard of the person running it.
//!
//! It is inert unless `WEFT_SELF_DRIVE` names a steps file. `WEFT_SELF_DRIVE_OUT`, when set,
//! names the file the scene's tree (`Scene::tree_json`) is written to when the steps are done.
//! The run ends with exit code 0 then; a steps file that cannot be read, a failure to send, a
//! frame that does not come within [`FRAME_DEADLINE`], or a panic ends it with a failure.
//!
//! The steps file has one step per line; a line that starts with `#` and a blank one are
//! comments:
//!
//! ```text
//! click 120 80        # the primary button goes down and up at a point (logical px from the
//!                     # window's top left)
//! key Tab             # a key, with any of: shift cmd alt ctrl
//! key a cmd
//! key Enter repeat    # a key the system types again because it is held
//! type ab c           # the rest of the line, a key for each character
//! move 120 80         # the pointer goes to a point
//! down 120 80         # the primary button goes down, and stays down
//! drag 140 90         # the pointer goes to a point with the button held
//! up 140 90           # the button goes up
//! wheel 120 80 -40    # a trackpad scrolls by that many px, with the pointer at a point
//! wheel 120 80 9 cmd  # the same with Cmd held, which zooms
//! wait 500            # nothing for that many milliseconds; what moves goes on
//! ```
//!
//! A key is a character of a US keyboard (a shifted one, `A` or `!`, holds Shift) or one of
//! `Enter`, `Tab`, `Space`, `Backspace`, `Delete` (forward), `Escape`, `ArrowUp`, `ArrowDown`,
//! `ArrowLeft`, `ArrowRight`, `Home`, `End`, `PageUp`, `PageDown`, `F1` to `F12`.
//!
//! Each step is sent in a turn of the event loop of its own, and the next is sent only after a
//! frame was drawn: what the host does between two inputs of a person (it turns the input
//! method on for a field that took the focus) has happened by then.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Bool};
use objc2::{class, msg_send};
use objc2_foundation::{NSPoint, NSString};
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::Window;

use super::Turn;
use crate::arrival::uptime;
use crate::input::{COMMAND, CONTROL, OPTION, SHIFT};

/// The file of steps.
const STEPS_VAR: &str = "WEFT_SELF_DRIVE";
/// Where the tree goes at the end.
const OUT_VAR: &str = "WEFT_SELF_DRIVE_OUT";

/// The longest wait for a frame, from the start and after each step.
const FRAME_DEADLINE: Duration = Duration::from_secs(10);

const NUMERIC_PAD: usize = 1 << 21;
const FUNCTION: usize = 1 << 23;

const KEY_DOWN: usize = 10;
const MOUSE_DOWN: usize = 1;
const MOUSE_UP: usize = 2;
const MOUSE_MOVED: usize = 5;
const MOUSE_DRAGGED: usize = 6;

/// Keys with a character, on a US keyboard: the key, the key with Shift, and its code.
const ANSI: &[(char, char, u16)] = &[
    ('a', 'A', 0),
    ('s', 'S', 1),
    ('d', 'D', 2),
    ('f', 'F', 3),
    ('h', 'H', 4),
    ('g', 'G', 5),
    ('z', 'Z', 6),
    ('x', 'X', 7),
    ('c', 'C', 8),
    ('v', 'V', 9),
    ('b', 'B', 11),
    ('q', 'Q', 12),
    ('w', 'W', 13),
    ('e', 'E', 14),
    ('r', 'R', 15),
    ('y', 'Y', 16),
    ('t', 'T', 17),
    ('1', '!', 18),
    ('2', '@', 19),
    ('3', '#', 20),
    ('4', '$', 21),
    ('6', '^', 22),
    ('5', '%', 23),
    ('=', '+', 24),
    ('9', '(', 25),
    ('7', '&', 26),
    ('-', '_', 27),
    ('8', '*', 28),
    (']', '}', 30),
    ('0', ')', 29),
    ('o', 'O', 31),
    ('u', 'U', 32),
    ('[', '{', 33),
    ('i', 'I', 34),
    ('p', 'P', 35),
    ('l', 'L', 37),
    ('j', 'J', 38),
    ('\'', '"', 39),
    ('k', 'K', 40),
    (';', ':', 41),
    ('\\', '|', 42),
    (',', '<', 43),
    ('/', '?', 44),
    ('n', 'N', 45),
    ('m', 'M', 46),
    ('.', '>', 47),
    ('`', '~', 50),
];

/// The function keys, with their codes; the character of the key is a private-use one that
/// goes up by one for each.
const FUNCTION_KEYS: [(&str, u16); 12] = [
    ("F1", 122),
    ("F2", 120),
    ("F3", 99),
    ("F4", 118),
    ("F5", 96),
    ("F6", 97),
    ("F7", 98),
    ("F8", 100),
    ("F9", 101),
    ("F10", 109),
    ("F11", 103),
    ("F12", 111),
];

/// A key press as the system makes it: the code of the key, what it types with and without the
/// modifiers, and the flags of the event.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Chord {
    code: u16,
    chars: String,
    plain: String,
    flags: usize,
    repeat: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Step {
    Key(Chord),
    Down(f64, f64),
    Up(f64, f64),
    Move(f64, f64),
    /// A move with the button held.
    Drag(f64, f64),
    /// Where, how far down the content goes, and whether Cmd is held.
    Wheel(f64, f64, f64, bool),
    Wait(Duration),
}

/// The key named `name` with the modifier `flags` held.
fn chord(name: &str, mut flags: usize) -> Result<Chord, String> {
    let named = |code: u16, chars: &str, extra: usize| Chord {
        code,
        chars: chars.to_string(),
        plain: chars.to_string(),
        flags: flags | extra,
        repeat: false,
    };
    let key = match name {
        "Enter" => named(36, "\r", 0),
        // Shift+Tab types the "end of medium" character, and so does it without the modifiers.
        "Tab" if flags & SHIFT != 0 => named(48, "\u{19}", 0),
        "Tab" => named(48, "\t", 0),
        "Space" | " " => named(49, " ", 0),
        "Backspace" => named(51, "\u{7f}", 0),
        "Escape" => named(53, "\u{1b}", 0),
        "Delete" => named(117, "\u{f728}", FUNCTION),
        "ArrowUp" => named(126, "\u{f700}", FUNCTION | NUMERIC_PAD),
        "ArrowDown" => named(125, "\u{f701}", FUNCTION | NUMERIC_PAD),
        "ArrowLeft" => named(123, "\u{f702}", FUNCTION | NUMERIC_PAD),
        "ArrowRight" => named(124, "\u{f703}", FUNCTION | NUMERIC_PAD),
        "Home" => named(115, "\u{f729}", FUNCTION),
        "End" => named(119, "\u{f72b}", FUNCTION),
        "PageUp" => named(116, "\u{f72c}", FUNCTION),
        "PageDown" => named(121, "\u{f72d}", FUNCTION),
        _ => {
            if let Some(i) = FUNCTION_KEYS.iter().position(|(n, _)| *n == name) {
                let ch = char::from_u32(0xF704 + i as u32).unwrap_or('\u{f704}');
                named(FUNCTION_KEYS[i].1, &ch.to_string(), FUNCTION)
            } else {
                let mut cs = name.chars();
                let (Some(c), None) = (cs.next(), cs.next()) else {
                    return Err(format!("unknown key `{name}`"));
                };
                let &(base, shifted, code) = ANSI
                    .iter()
                    .find(|(b, s, _)| *b == c || *s == c)
                    .ok_or_else(|| format!("unknown key `{name}`"))?;
                // A shifted character is the key with Shift held.
                if c == shifted && c != base {
                    flags |= SHIFT;
                }
                let shift = flags & SHIFT != 0;
                let plain = if shift { shifted } else { base };
                let chars = if flags & CONTROL != 0 && base.is_ascii_lowercase() {
                    char::from(base as u8 & 0x1f)
                } else {
                    plain
                };
                Chord {
                    code,
                    chars: chars.to_string(),
                    plain: plain.to_string(),
                    flags,
                    repeat: false,
                }
            }
        }
    };
    Ok(key)
}

/// The steps a file says, one line at a time.
pub(crate) fn parse(source: &str) -> Result<Vec<Step>, String> {
    let mut steps = Vec::new();
    for (n, line) in source.lines().enumerate() {
        let at = |e: String| format!("line {}: {e}", n + 1);
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if let Some(text) = line.strip_prefix("type ") {
            for c in text.chars() {
                steps.push(Step::Key(chord(&c.to_string(), 0).map_err(at)?));
            }
            continue;
        }
        let mut words = trimmed.split_whitespace();
        match words.next() {
            Some(verb @ ("click" | "down" | "drag" | "up" | "move" | "wheel" | "wait")) => {
                let mut cmd = false;
                let numbers = words
                    .filter(|w| {
                        let held = verb == "wheel" && *w == "cmd";
                        cmd |= held;
                        !held
                    })
                    .map(|w| w.parse::<f64>().ok().filter(|v| v.is_finite()))
                    .collect::<Option<Vec<f64>>>()
                    .unwrap_or_default();
                match (verb, &numbers[..]) {
                    ("click", &[x, y]) => steps.extend([Step::Down(x, y), Step::Up(x, y)]),
                    ("down", &[x, y]) => steps.push(Step::Down(x, y)),
                    ("drag", &[x, y]) => steps.push(Step::Drag(x, y)),
                    ("up", &[x, y]) => steps.push(Step::Up(x, y)),
                    ("move", &[x, y]) => steps.push(Step::Move(x, y)),
                    ("wheel", &[x, y, dy]) => steps.push(Step::Wheel(x, y, dy, cmd)),
                    ("wait", &[ms]) if ms >= 0.0 => {
                        steps.push(Step::Wait(Duration::from_secs_f64(ms / 1e3)));
                    }
                    _ => return Err(at(format!("`{trimmed}` has the wrong numbers"))),
                }
            }
            Some("key") => {
                let name = words
                    .next()
                    .ok_or_else(|| at("key wants a key".to_string()))?;
                let mut flags = 0;
                let mut repeat = false;
                for m in words {
                    flags |= match m {
                        "repeat" => {
                            repeat = true;
                            0
                        }
                        "shift" => SHIFT,
                        "ctrl" => CONTROL,
                        "alt" => OPTION,
                        "cmd" => COMMAND,
                        other => return Err(at(format!("unknown modifier `{other}`"))),
                    };
                }
                let key = chord(name, flags).map_err(at)?;
                steps.push(Step::Key(Chord { repeat, ..key }));
            }
            Some(other) => return Err(at(format!("unknown step `{other}`"))),
            None => {}
        }
    }
    Ok(steps)
}

pub(crate) struct Drive {
    steps: VecDeque<Step>,
    /// Where the tree goes at the end.
    pub(crate) out: Option<PathBuf>,
    /// A frame was drawn since the last step went in.
    ready: bool,
    /// When a step last went in or a frame last came.
    progress: Instant,
    started: bool,
    sent: isize,
    /// The end of a `wait` that is running.
    until: Option<Instant>,
}

impl Drive {
    /// The drive the environment asks for; `None` when it asks for none.
    pub(crate) fn from_env() -> Result<Option<Drive>, String> {
        let Some(path) = weft_base::dev::var_os(STEPS_VAR).filter(|p| !p.is_empty()) else {
            return Ok(None);
        };
        let source = std::fs::read_to_string(&path)
            .map_err(|e| format!("{STEPS_VAR}: cannot read {}: {e}", path.to_string_lossy()))?;
        let steps =
            parse(&source).map_err(|e| format!("{STEPS_VAR}: {}: {e}", path.to_string_lossy()))?;
        Ok(Some(Drive {
            steps: steps.into(),
            out: weft_base::dev::var_os(OUT_VAR)
                .filter(|p| !p.is_empty())
                .map(PathBuf::from),
            ready: false,
            progress: Instant::now(),
            started: false,
            sent: 0,
            until: None,
        }))
    }

    /// A frame was drawn.
    pub(crate) fn frame_drawn(&mut self) {
        self.ready = true;
        self.progress = Instant::now();
    }

    /// Sends the next step into `window` when a frame came since the last.
    pub(crate) fn turn(&mut self, window: &Window) -> Turn {
        if let Some(until) = self.until {
            if Instant::now() < until {
                return Turn::Wait;
            }
            self.until = None;
        }
        if !self.ready {
            return if self.progress.elapsed() > FRAME_DEADLINE {
                Turn::Failed(format!(
                    "{STEPS_VAR}: no frame within {} s, {} steps left",
                    FRAME_DEADLINE.as_secs(),
                    self.steps.len()
                ))
            } else {
                Turn::Wait
            };
        }
        if !self.started {
            self.started = true;
            window.focus_window();
        }
        let Some(step) = self.steps.pop_front() else {
            return Turn::Finished;
        };
        if let Step::Wait(time) = step {
            self.until = Some(Instant::now() + time);
            return Turn::Wait;
        }
        self.ready = false;
        self.progress = Instant::now();
        self.sent += 1;
        match send(window, &step, self.sent) {
            Ok(()) => Turn::Sent,
            Err(e) => Turn::Failed(format!("{STEPS_VAR}: {e}")),
        }
    }
}

/// Builds the event of `step` and hands it to the window's own `sendEvent:`.
fn send(window: &Window, step: &Step, number: isize) -> Result<(), String> {
    let handle = window
        .window_handle()
        .map_err(|e| format!("the window has no handle: {e}"))?;
    let RawWindowHandle::AppKit(h) = handle.as_raw() else {
        return Err("the window is not a macOS one".to_string());
    };
    // SAFETY: the handle's view is the window's content view, which lives as long as the window.
    let view: &AnyObject = unsafe { h.ns_view.cast::<AnyObject>().as_ref() };
    // SAFETY: plain getters of a live view and window.
    let (ns_window, number_of_window): (Retained<AnyObject>, isize) = unsafe {
        let w: Option<Retained<AnyObject>> = msg_send![view, window];
        let w = w.ok_or("the view has no window")?;
        let n: isize = msg_send![&*w, windowNumber];
        (w, n)
    };
    let event: Option<Retained<AnyObject>> = match step {
        Step::Key(c) => {
            let chars = NSString::from_str(&c.chars);
            let plain = NSString::from_str(&c.plain);
            // SAFETY: the documented constructor of a key event, with its argument types.
            unsafe {
                msg_send![
                    class!(NSEvent),
                    keyEventWithType: KEY_DOWN,
                    location: NSPoint::new(0.0, 0.0),
                    modifierFlags: c.flags,
                    timestamp: uptime(),
                    windowNumber: number_of_window,
                    context: None::<&AnyObject>,
                    characters: &*chars,
                    charactersIgnoringModifiers: &*plain,
                    isARepeat: Bool::new(c.repeat),
                    keyCode: c.code
                ]
            }
        }
        Step::Wait(_) => return Ok(()),
        Step::Wheel(x, y, dy, cmd) => return wheel(view, *x, *y, *dy, *cmd),
        Step::Down(x, y) | Step::Up(x, y) | Step::Move(x, y) | Step::Drag(x, y) => {
            let kind = match step {
                Step::Down(..) => MOUSE_DOWN,
                Step::Up(..) => MOUSE_UP,
                Step::Drag(..) => MOUSE_DRAGGED,
                _ => MOUSE_MOVED,
            };
            // SAFETY: the view is flipped, so its points are the scene's; the window's are
            // what the event wants. The documented constructor of a mouse event.
            unsafe {
                let at: NSPoint = msg_send![
                    view,
                    convertPoint: NSPoint::new(*x, *y),
                    toView: None::<&AnyObject>
                ];
                msg_send![
                    class!(NSEvent),
                    mouseEventWithType: kind,
                    location: at,
                    modifierFlags: 0usize,
                    timestamp: uptime(),
                    windowNumber: number_of_window,
                    context: None::<&AnyObject>,
                    eventNumber: number,
                    clickCount: 1isize,
                    pressure: if matches!(step, Step::Down(..) | Step::Drag(..)) { 1.0f32 } else { 0.0f32 }
                ]
            }
        }
    };
    let event = event.ok_or("the system made no event")?;
    // SAFETY: a plain message to the window, as the application makes it.
    let _: () = unsafe { msg_send![&*ns_window, sendEvent: &*event] };
    Ok(())
}

/// Hands `view` the wheel event of a trackpad: the content goes up by `-dy` px under a point,
/// or is zoomed there when `cmd` is held.
fn wheel(view: &AnyObject, x: f64, y: f64, dy: f64, cmd: bool) -> Result<(), String> {
    use objc2_core_graphics::{CGEvent, CGEventFlags, CGScrollEventUnit};

    let cg = CGEvent::new_scroll_wheel_event2(None, CGScrollEventUnit::Pixel, 1, dy as i32, 0, 0)
        .ok_or("the system made no wheel event")?;
    // Else the keys a person happens to hold would be in it.
    let flags = if cmd { COMMAND as u64 } else { 0 };
    CGEvent::set_flags(Some(&cg), CGEventFlags(flags));
    // SAFETY: getters and conversions of a live view and of the screens, on the main thread. The
    // event has no window, so it says where it is on the screen, from the bottom; the window
    // library reads that as a place in the window, so it is given one.
    unsafe {
        let at: NSPoint = msg_send![
            view,
            convertPoint: NSPoint::new(x, y),
            toView: None::<&AnyObject>
        ];
        let screens: Retained<AnyObject> = msg_send![class!(NSScreen), screens];
        let first: Option<Retained<AnyObject>> = msg_send![&*screens, firstObject];
        let frame: objc2_foundation::NSRect =
            msg_send![&*first.ok_or("there is no screen")?, frame];
        CGEvent::set_location(Some(&cg), NSPoint::new(at.x, frame.size.height - at.y));
        let event: Option<Retained<AnyObject>> = msg_send![class!(NSEvent), eventWithCGEvent: &*cg];
        let _: () = msg_send![view, scrollWheel: &*event.ok_or("the system made no event")?];
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(step: &Step) -> &Chord {
        match step {
            Step::Key(c) => c,
            other => panic!("not a key: {other:?}"),
        }
    }

    #[test]
    fn letters_and_shifted_symbols() {
        let steps = parse("key a\nkey A\nkey !\nkey 1\n").unwrap();
        let a = key(&steps[0]);
        assert_eq!((a.code, a.chars.as_str(), a.flags), (0, "a", 0));
        let upper = key(&steps[1]);
        assert_eq!(
            (upper.code, upper.chars.as_str(), upper.flags),
            (0, "A", SHIFT)
        );
        let bang = key(&steps[2]);
        assert_eq!(
            (bang.code, bang.chars.as_str(), bang.flags),
            (18, "!", SHIFT)
        );
        assert_eq!(key(&steps[3]).code, 18);
    }

    #[test]
    fn keys_the_host_names() {
        // The codes `input::named_key` reads.
        let code = |name: &str| chord(name, 0).unwrap().code;
        assert_eq!(code("Enter"), 36);
        assert_eq!(code("Tab"), 48);
        assert_eq!(code("Space"), 49);
        assert_eq!(code("Backspace"), 51);
        assert_eq!(code("Delete"), 117);
        assert_eq!(code("Escape"), 53);
        assert_eq!(code("ArrowLeft"), 123);
        assert_eq!(code("ArrowRight"), 124);
        assert_eq!(code("ArrowDown"), 125);
        assert_eq!(code("ArrowUp"), 126);
        assert_eq!(code("F1"), 122);
        assert_eq!(code("F12"), 111);
        assert_eq!(chord("F2", 0).unwrap().chars, "\u{f705}");
    }

    #[test]
    fn modifiers_and_type() {
        let held = parse("key Enter\nkey Enter repeat\n").unwrap();
        assert!(!key(&held[0]).repeat && key(&held[1]).repeat);
        let steps = parse("key a cmd\nkey Enter shift\ntype Hi !\n").unwrap();
        assert_eq!(key(&steps[0]).flags, COMMAND);
        assert_eq!(key(&steps[0]).chars, "a");
        assert_eq!(key(&steps[1]).flags, SHIFT);
        let typed: Vec<&str> = steps[2..].iter().map(|s| key(s).chars.as_str()).collect();
        assert_eq!(typed, ["H", "i", " ", "!"]);
        assert_eq!(key(&steps[4]).code, 49);
    }

    #[test]
    fn a_click_is_a_press_and_a_release() {
        let steps = parse("# a comment\n\nclick 12.5 30\n").unwrap();
        assert_eq!(steps, [Step::Down(12.5, 30.0), Step::Up(12.5, 30.0)]);
    }

    #[test]
    fn moves_wheels_and_waits() {
        let steps = parse("move 1 2\nwheel 3 4 -40\nwheel 3 4 9 cmd\nwait 250\n").unwrap();
        let wait = Step::Wait(Duration::from_millis(250));
        assert_eq!(
            steps,
            [
                Step::Move(1.0, 2.0),
                Step::Wheel(3.0, 4.0, -40.0, false),
                Step::Wheel(3.0, 4.0, 9.0, true),
                wait
            ]
        );
        assert!(parse("move 1 2 cmd").is_err());
    }

    #[test]
    fn a_drag_is_a_press_that_moves() {
        assert_eq!(
            parse("down 1 2\ndrag 3 4\nup 3 4\n").unwrap(),
            [
                Step::Down(1.0, 2.0),
                Step::Drag(3.0, 4.0),
                Step::Up(3.0, 4.0)
            ]
        );
    }

    #[test]
    fn bad_lines_are_named() {
        assert!(parse("key").unwrap_err().starts_with("line 1:"));
        assert!(parse("\nkey Nope").unwrap_err().starts_with("line 2:"));
        assert!(parse("key a hyper").is_err());
        assert!(parse("click 1").is_err());
        assert!(parse("wheel 1 2").is_err());
        assert!(parse("wait -1").is_err());
        assert!(parse("jump").is_err());
    }
}
