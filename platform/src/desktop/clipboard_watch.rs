use std::io;
use std::os::unix::net::UnixStream;
use std::thread;

use rustix::event::{PollFd, PollFlags, poll};
use wl_clipboard_rs::paste::Seat;
use wl_clipboard_rs::watch::{ClipboardType, Watcher};
use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::xfixes::{ConnectionExt as _, SelectionEventMask};
use x11rb::protocol::xproto::{ConnectionExt as _, CreateWindowAux, WindowClass};

use super::{ClipboardWatch, ClipboardWatchError, Waker};

pub(super) fn watch(changed: Waker) -> Result<ClipboardWatch, ClipboardWatchError> {
    if let Ok(mut watcher) = Watcher::new(ClipboardType::Regular, Seat::Unspecified) {
        let stop = watcher.cancel_handle();
        let worker = thread::Builder::new()
            .name("weft-clipboard".into())
            .spawn(move || {
                // Wayland reports the current selection on the first event; it is not a change.
                if watcher.next_event().is_ok_and(|event| event.is_some()) {
                    while watcher.next_event().is_ok_and(|event| event.is_some()) {
                        changed();
                    }
                }
            })
            .map_err(|_| ClipboardWatchError::Unavailable)?;
        return Ok(ClipboardWatch::new(move || {
            stop.cancel();
            // The thread may be posting to the window loop. Cancellation suffices here.
            drop(worker);
        }));
    }
    if std::env::var_os("DISPLAY").is_none() {
        return Err(ClipboardWatchError::Unsupported);
    }
    x11(changed).map_err(|_| ClipboardWatchError::Unavailable)
}

fn x11(changed: Waker) -> Result<ClipboardWatch, Box<dyn std::error::Error>> {
    let (conn, screen) = x11rb::connect(None)?;
    conn.xfixes_query_version(1, 0)?.reply()?;
    let clipboard = conn.intern_atom(false, b"CLIPBOARD")?.reply()?.atom;
    let window = conn.generate_id()?;
    let root = conn.setup().roots[screen].root;
    conn.create_window(
        0,
        window,
        root,
        0,
        0,
        1,
        1,
        0,
        WindowClass::INPUT_ONLY,
        0,
        &CreateWindowAux::default(),
    )?
    .check()?;
    conn.xfixes_select_selection_input(
        window,
        clipboard,
        SelectionEventMask::SET_SELECTION_OWNER
            | SelectionEventMask::SELECTION_WINDOW_DESTROY
            | SelectionEventMask::SELECTION_CLIENT_CLOSE,
    )?
    .check()?;
    let (stop, closed) = UnixStream::pair()?;
    thread::Builder::new()
        .name("weft-clipboard".into())
        .spawn(move || {
            let mut fds = [
                PollFd::new(conn.stream(), PollFlags::IN),
                PollFd::new(&closed, PollFlags::IN),
            ];
            loop {
                loop {
                    match conn.poll_for_event() {
                        Ok(Some(Event::XfixesSelectionNotify(event)))
                            if event.selection == clipboard =>
                        {
                            changed()
                        }
                        Ok(Some(_)) => {}
                        Ok(None) => break,
                        Err(_) => return,
                    }
                }
                match poll(&mut fds, None) {
                    Err(error) if io::Error::from(error).kind() == io::ErrorKind::Interrupted => {
                        continue;
                    }
                    Ok(_)
                        if fds[1].revents().is_empty()
                            && fds[0].revents().contains(PollFlags::IN) => {}
                    _ => return,
                }
            }
        })?;
    Ok(ClipboardWatch::new(move || drop(stop)))
}
