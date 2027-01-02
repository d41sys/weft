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
use std::time::{Duration, Instant};

use serde_json::Value;

/// What the agent's process says.
pub enum Heard {
    /// A message.
    Message(Value),
    /// It is gone, and this is why.
    Ended(String),
}

/// The running process. Dropped, it is ended, with all it started.
pub struct Agent {
    /// None once it is to end.
    to: Option<Sender<Value>>,
    /// None once it is gone.
    child: Arc<Mutex<Option<Child>>>,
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
        let child = Arc::new(Mutex::new(Some(child)));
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
            let status = leave(&ended, LAST_MOMENT);
            hear(Heard::Ended(match status {
                // What a shell says of a command it does not find.
                Some(s) if s.code() == Some(127) => NOT_FOUND.to_string(),
                _ => match last_words.join().unwrap_or_default().trim() {
                    "" => "The agent stopped.".to_string(),
                    words => format!("The agent stopped: {words}"),
                },
            }));
        });
        Ok(Agent {
            to: Some(to),
            child,
        })
    }

    /// Sends a message. One sent after the process ended goes nowhere.
    pub fn send(&self, message: Value) {
        drop(self.to.as_ref().map(|to| to.send(message)));
    }
}

impl Drop for Agent {
    fn drop(&mut self) {
        // Its input closes, which tells it to end and to end what it runs.
        self.to = None;
        leave(&self.child, LAST_MOMENT);
    }
}

/// How long the process has to end by itself.
const LAST_MOMENT: Duration = Duration::from_secs(1);

/// How the process ended: it is given `moment` to end by itself. What it started ends with it.
fn leave(child: &Mutex<Option<Child>>, moment: Duration) -> Option<ExitStatus> {
    let mut held = child.lock().unwrap_or_else(PoisonError::into_inner);
    let mut child = held.take()?;
    let agent = child.id().to_string();
    // Each command it runs leads a group of its own, and is nobody's child once it is gone.
    let before = started_by(&processes(), &agent);
    let until = Instant::now() + moment;
    let mut ended = false;
    while !ended && Instant::now() < until {
        thread::sleep(Duration::from_millis(20));
        ended = matches!(child.try_wait(), Ok(Some(_)));
    }
    let now = processes();
    // Its number may be another's once it ended.
    let mut left = if ended {
        Vec::new()
    } else {
        started_by(&now, &agent)
    };
    // Another process may have got the number of one that ended: it began at another time.
    left.extend(
        before
            .into_iter()
            .filter(|p| now.iter().any(|(one, _)| one == p)),
    );
    let left = left.iter().map(|p| p.id.as_str());
    drop(child.kill());
    drop(
        Command::new("/bin/kill")
            .arg("-KILL")
            .args(left)
            .stderr(Stdio::null())
            .status(),
    );
    child.wait().ok()
}

/// A process as the system lists it.
#[derive(Clone, PartialEq)]
struct Process {
    id: String,
    began: String,
}

/// The processes that run, each with the number of the one that started it.
fn processes() -> Vec<(Process, String)> {
    let listed = Command::new("/bin/ps")
        .args(["-axo", "pid=,ppid=,lstart="])
        .stderr(Stdio::null())
        .output();
    let listed = listed.map(|l| l.stdout).unwrap_or_default();
    let words = |line: &str| {
        let mut words = line.split_whitespace().map(String::from);
        let (id, parent) = (words.next()?, words.next()?);
        let began = words.collect::<Vec<_>>().join(" ");
        Some((Process { id, began }, parent))
    };
    let listed = String::from_utf8_lossy(&listed);
    listed.lines().filter_map(words).collect()
}

/// What the process `id` started, and what those started.
fn started_by(all: &[(Process, String)], id: &str) -> Vec<Process> {
    let mut found: Vec<Process> = Vec::new();
    let mut next = 0;
    let mut parent = id.to_string();
    loop {
        let children = all.iter().filter(|(_, p)| *p == parent);
        found.extend(children.map(|(child, _)| child.clone()));
        let Some(child) = found.get(next) else {
            return found;
        };
        parent = child.id.clone();
        next += 1;
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    fn runs(pid: &str) -> bool {
        let seen = Command::new("/bin/kill")
            .args(["-0", pid])
            .stderr(Stdio::null())
            .status();
        seen.is_ok_and(|s| s.success())
    }

    /// A process that does not heed its closed input, and what it started, are gone with it.
    #[test]
    fn what_the_agent_started_ends_with_it() {
        let mut child = Command::new("/bin/sh")
            .args(["-c", "set -m; sleep 100 & echo $!; exec sleep 100"])
            .stdout(Stdio::piped())
            .spawn()
            .expect("a shell");
        let mut pid = String::new();
        let output = child.stdout.take().expect("a pipe");
        BufReader::new(output).read_line(&mut pid).expect("a line");
        let (pid, leader) = (pid.trim().to_string(), child.id().to_string());
        assert!(runs(&pid) && runs(&leader));
        leave(&Mutex::new(Some(child)), Duration::from_millis(50));
        assert!(!runs(&leader));
        // The system takes the other one away by itself, soon.
        let until = Instant::now() + Duration::from_secs(5);
        while runs(&pid) {
            assert!(Instant::now() < until, "it still runs");
            thread::sleep(Duration::from_millis(10));
        }
    }
}
