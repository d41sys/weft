//! The agent's process: `omp acp`, which speaks the Agent Client Protocol, one JSON message a
//! line, over its standard input and output.
//!
//! The protocol's own Rust library is made for an async runtime, which weft has not and a dozen
//! messages do not need.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use serde_json::Value;

/// What the agent's process says.
pub enum Heard {
    /// A message.
    Message(Value),
    /// It is gone, and this is why.
    Ended(String),
}

/// The running process. Dropped, it is ended.
pub struct Agent {
    to: Sender<Value>,
    child: Arc<Mutex<Child>>,
}

/// By itself omp asks nobody before it changes a file or runs a command.
const ARGS: [&str; 2] = ["acp", "--approval-mode=always-ask"];

/// The longest message that is read, in bytes: a longer one is no message of an agent.
const LONGEST: u64 = 256 << 20;

/// How much is kept of what the process says at its end, in bytes.
const LAST_WORDS: usize = 2_000;

impl Agent {
    /// Starts the agent in `folder`. `hear` runs on a thread of its own with what it says.
    pub fn start(folder: &Path, hear: impl Fn(Heard) + Send + 'static) -> io::Result<Agent> {
        std::fs::create_dir_all(folder)?;
        let mut child = spawn(folder)?;
        let pipe = || io::Error::other("the agent has no pipe");
        let mut input = child.stdin.take().ok_or_else(pipe)?;
        let output = child.stdout.take().ok_or_else(pipe)?;
        let errors = child.stderr.take().ok_or_else(pipe)?;
        let child = Arc::new(Mutex::new(child));
        let (to, messages) = channel::<Value>();
        thread::spawn(move || {
            for message in messages {
                // A pipe that closed is told of by the thread that reads.
                if writeln!(input, "{message}")
                    .and_then(|()| input.flush())
                    .is_err()
                {
                    break;
                }
            }
        });
        let last_words = thread::spawn(move || tail(errors));
        let ended = Arc::clone(&child);
        thread::spawn(move || {
            let mut output = BufReader::new(output);
            let mut line = Vec::new();
            loop {
                line.clear();
                match (&mut output).take(LONGEST).read_until(b'\n', &mut line) {
                    Ok(n) if n > 0 && line.ends_with(b"\n") => {}
                    _ => break,
                }
                // What is not a message is something the agent prints for a person at a terminal.
                if let Ok(message) = serde_json::from_slice(&line) {
                    hear(Heard::Message(message));
                }
            }
            // It said its last, or something that is no message: it is over in either case.
            let status = leave(&ended);
            hear(Heard::Ended(match status {
                // What a shell says of a command it does not find.
                Some(s) if s.code() == Some(127) => NOT_FOUND.to_string(),
                _ => match last_words.join().unwrap_or_default().trim() {
                    "" => "The agent stopped.".to_string(),
                    words => format!("The agent stopped: {words}"),
                },
            }));
        });
        Ok(Agent { to, child })
    }

    /// Sends a message. One sent after the process ended goes nowhere.
    pub fn send(&self, message: Value) {
        drop(self.to.send(message));
    }
}

impl Drop for Agent {
    fn drop(&mut self) {
        // It may have ended by itself.
        drop(
            self.child
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .kill(),
        );
    }
}

/// How the process ended, which is done talking: it is given a moment to end by itself.
fn leave(child: &Mutex<Child>) -> Option<ExitStatus> {
    let held = || child.lock().unwrap_or_else(PoisonError::into_inner);
    for _ in 0..50 {
        if let Ok(Some(status)) = held().try_wait() {
            return Some(status);
        }
        thread::sleep(Duration::from_millis(20));
    }
    let mut child = held();
    child.kill().ok()?;
    child.wait().ok()
}

/// The end of what comes through `pipe`, when nothing more does.
fn tail(mut pipe: impl Read) -> String {
    let (mut kept, mut some) = (Vec::new(), [0; 4096]);
    while let Ok(n @ 1..) = pipe.read(&mut some) {
        kept.extend_from_slice(&some[..n]);
        kept.drain(..kept.len().saturating_sub(LAST_WORDS));
    }
    String::from_utf8_lossy(&kept).into_owned()
}

const NOT_FOUND: &str = "omp was not found. Install it, then try again.";

fn spawn(folder: &Path) -> io::Result<Child> {
    let piped = |command: &mut Command| {
        command
            .current_dir(folder)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
    };
    match piped(Command::new("omp").args(ARGS)) {
        // An application opened from the Finder does not have the person's PATH; their shell has.
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            let shell = std::env::var_os("SHELL").unwrap_or_else(|| "/bin/sh".into());
            piped(Command::new(shell).args(["-lc", &format!("exec omp {}", ARGS.join(" "))]))
        }
        started => started,
    }
}
