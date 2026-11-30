//! The harness control socket (`WEFT_CONTROL=<path>`): one command per line in,
//! one JSON line out. Connections are served on threads; every command runs
//! on the main thread, which owns the window.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;
use std::sync::mpsc;
use std::thread;

use winit::event_loop::EventLoopProxy;

use crate::runner::UserEvent;

/// A command line and where to send the reply line.
pub struct ControlRequest {
    pub line: String,
    pub reply: mpsc::Sender<String>,
}

/// The one-line JSON reply for a harness result: `{"ok":VALUE}` or `{"error":"..."}`.
pub fn reply_line(result: Result<String, String>) -> String {
    match result {
        Ok(value) => {
            // The harness replies with JSON; keep the line single even if a value spans lines.
            let value =
                serde_json::from_str::<serde_json::Value>(&value).map_or(value, |v| v.to_string());
            format!("{{\"ok\":{value}}}")
        }
        Err(message) => format!(
            "{{\"error\":{}}}",
            serde_json::to_string(&message).unwrap_or_else(|_| "\"error\"".to_string())
        ),
    }
}

/// Binds the socket at `path` (replacing a stale file) and serves it on a thread.
pub fn serve(path: &Path, wake: EventLoopProxy<UserEvent>) -> Result<(), String> {
    let _ = std::fs::remove_file(path);
    let listener = UnixListener::bind(path)
        .map_err(|e| format!("cannot listen on {}: {e}", path.display()))?;
    thread::Builder::new()
        .name("weft-control".to_string())
        .spawn(move || {
            for stream in listener.incoming() {
                let Ok(stream) = stream else { continue };
                let wake = wake.clone();
                let _ = thread::Builder::new()
                    .name("weft-control-conn".to_string())
                    .spawn(move || connection(stream, wake));
            }
        })
        .map_err(|e| format!("cannot start the control thread: {e}"))?;
    Ok(())
}

fn connection(stream: UnixStream, wake: EventLoopProxy<UserEvent>) {
    let Ok(read_half) = stream.try_clone() else {
        return;
    };
    let mut out = stream;
    for line in BufReader::new(read_half).lines() {
        let Ok(line) = line else { break };
        let (reply, answer) = mpsc::channel();
        if wake
            .send_event(UserEvent::Control(ControlRequest { line, reply }))
            .is_err()
        {
            break;
        }
        let Ok(text) = answer.recv() else { break };
        if writeln!(out, "{text}").is_err() {
            break;
        }
    }
}
