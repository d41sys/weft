//! One running copy of an app: a second launch hands its arguments to the first and exits.
//!
//! The first copy holds a lock file (`File::try_lock`, which the system releases when the
//! process ends, however it ends) and listens on a loopback port; a file beside it says the port
//! and a token that only the same user can read. A second copy finds the lock held, reads the port
//! and the token, connects, sends the token and its arguments, and waits for the first to answer.
//! The same code runs on every desktop system, so the handoff is checked by the tests wherever
//! they run.
//!
//! A page is one copy by nature: `acquire` there answers `Err`.

#[cfg(not(target_family = "wasm"))]
mod desktop {
    use std::fs::{File, OpenOptions};
    use std::io::{Read, Write};
    use std::net::{Ipv4Addr, TcpListener, TcpStream};
    use std::path::{Path, PathBuf};
    use std::time::{Duration, Instant};

    /// How long a second copy waits for the first to be listening and to answer.
    const WAIT: Duration = Duration::from_secs(3);

    /// The longest argument list, and argument, a launch may hand over.
    const MAX_ARGS: usize = 1024;
    const MAX_ARG_BYTES: usize = 64 * 1024;

    /// What `acquire` found.
    pub enum Instance {
        /// This is the first copy: it keeps the lock and hears the launches that follow.
        First(Primary),
        /// Another copy is running and has taken the arguments; this one is to end.
        Handed,
    }

    /// The first copy's hold on the app's name. The lock is let go when it is dropped or the
    /// process ends.
    pub struct Primary {
        _lock: File,
        listener: TcpListener,
        token: String,
    }

    /// Where the lock files of the current user live.
    pub fn runtime_dir() -> PathBuf {
        #[cfg(unix)]
        if let Some(dir) = std::env::var_os("XDG_RUNTIME_DIR").filter(|d| !d.is_empty()) {
            return PathBuf::from(dir);
        }
        std::env::temp_dir()
    }

    /// A name for the app's lock file: its id and the user, hashed so that any id is a name.
    pub(super) fn file_name(id: &str) -> String {
        let user = std::env::var("USER")
            .or_else(|_| std::env::var("USERNAME"))
            .unwrap_or_default();
        // FNV-1a: stable between runs and between copies, which `DefaultHasher` does not promise.
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for b in id.bytes().chain([0]).chain(user.bytes()) {
            h ^= u64::from(b);
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
        format!("weft-{h:016x}.lock")
    }

    /// Makes the first copy, or hands `args` to the one that runs, with the lock file in the
    /// current user's runtime directory.
    pub fn acquire(id: &str, args: &[String]) -> Result<Instance, String> {
        acquire_in(&runtime_dir(), id, args)
    }

    /// `acquire` with the lock file in `dir`.
    pub fn acquire_in(dir: &Path, id: &str, args: &[String]) -> Result<Instance, String> {
        let path = dir.join(file_name(id));
        let address = path.with_extension("addr");
        let mut options = OpenOptions::new();
        options.read(true).write(true).create(true).truncate(false);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let lock = options
            .open(&path)
            .map_err(|e| format!("cannot open {}: {e}", path.display()))?;
        match lock.try_lock() {
            Ok(()) => first(lock, &address),
            Err(std::fs::TryLockError::WouldBlock) => {
                hand_over(&address, args)?;
                Ok(Instance::Handed)
            }
            Err(std::fs::TryLockError::Error(e)) => {
                Err(format!("cannot lock {}: {e}", path.display()))
            }
        }
    }

    /// Makes the first copy. The lock is a file of its own, empty: where the other copies are told
    /// to connect is written to `address`, since a system that locks by force (Windows) does not
    /// let a second copy read the file it has locked.
    fn first(lock: File, address: &Path) -> Result<Instance, String> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
            .map_err(|e| format!("cannot listen for a second launch: {e}"))?;
        let port = listener
            .local_addr()
            .map_err(|e| format!("cannot read the port: {e}"))?
            .port();
        let token = token();
        let mut options = OpenOptions::new();
        options.write(true).create(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            // Only this user may read the token.
            options.mode(0o600);
        }
        options
            .open(address)
            .and_then(|mut f| write!(f, "{port}\n{token}\n"))
            .map_err(|e| format!("cannot write {}: {e}", address.display()))?;
        Ok(Instance::First(Primary {
            _lock: lock,
            listener,
            token,
        }))
    }

    /// A string a program that cannot read the lock file cannot guess.
    fn token() -> String {
        use std::collections::hash_map::RandomState;
        use std::hash::{BuildHasher, Hasher};
        let mut out = String::new();
        for _ in 0..4 {
            // `RandomState` is seeded by the system for each new value.
            let mut h = RandomState::new().build_hasher();
            h.write_u128(
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |d| d.as_nanos()),
            );
            out.push_str(&format!("{:016x}", h.finish()));
        }
        out
    }

    /// Reads the port and the token the first copy wrote, waiting for it to have written them.
    fn read_address(path: &Path, until: Instant) -> Result<(u16, String), String> {
        loop {
            let text = std::fs::read_to_string(path).unwrap_or_default();
            let mut lines = text.lines();
            if let (Some(port), Some(token)) = (lines.next(), lines.next())
                && let Ok(port) = port.parse::<u16>()
                && !token.is_empty()
            {
                return Ok((port, token.to_string()));
            }
            if Instant::now() >= until {
                return Err("the running copy did not say where it listens".to_string());
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn hand_over(path: &Path, args: &[String]) -> Result<(), String> {
        let until = Instant::now() + WAIT;
        loop {
            let (port, token) = read_address(path, until)?;
            let Err(last) = send(port, &token, args) else {
                return Ok(());
            };
            if Instant::now() >= until {
                return Err(format!("the running copy did not take the launch: {last}"));
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    fn send(port: u16, token: &str, args: &[String]) -> Result<(), String> {
        let mut stream = TcpStream::connect_timeout(
            &(Ipv4Addr::LOCALHOST, port).into(),
            Duration::from_millis(500),
        )
        .map_err(|e| e.to_string())?;
        stream
            .set_read_timeout(Some(WAIT))
            .and_then(|()| stream.set_write_timeout(Some(WAIT)))
            .map_err(|e| e.to_string())?;
        let mut message = Vec::new();
        put(&mut message, token.as_bytes());
        message.extend_from_slice(&(args.len() as u32).to_le_bytes());
        for arg in args {
            put(&mut message, arg.as_bytes());
        }
        stream.write_all(&message).map_err(|e| e.to_string())?;
        let mut answer = [0u8; 1];
        stream.read_exact(&mut answer).map_err(|e| e.to_string())?;
        if answer[0] == 1 {
            Ok(())
        } else {
            Err("the running copy refused the launch".to_string())
        }
    }

    fn put(out: &mut Vec<u8>, bytes: &[u8]) {
        out.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
        out.extend_from_slice(bytes);
    }

    fn take(stream: &mut TcpStream, limit: usize) -> Option<Vec<u8>> {
        let mut len = [0u8; 4];
        stream.read_exact(&mut len).ok()?;
        let len = u32::from_le_bytes(len) as usize;
        if len > limit {
            return None;
        }
        let mut bytes = vec![0u8; len];
        stream.read_exact(&mut bytes).ok()?;
        Some(bytes)
    }

    impl Primary {
        /// The arguments of one launch that was handed over, read from `stream`; `None` when it
        /// did not carry the token or was not well formed.
        fn read_launch(&self, stream: &mut TcpStream) -> Option<Vec<String>> {
            stream.set_read_timeout(Some(WAIT)).ok()?;
            let token = take(stream, 256)?;
            if token != self.token.as_bytes() {
                return None;
            }
            let mut count = [0u8; 4];
            stream.read_exact(&mut count).ok()?;
            let count = u32::from_le_bytes(count) as usize;
            if count > MAX_ARGS {
                return None;
            }
            let mut args = Vec::with_capacity(count);
            for _ in 0..count {
                args.push(String::from_utf8(take(stream, MAX_ARG_BYTES)?).ok()?);
            }
            Some(args)
        }

        /// Hears the launches that follow on a thread of its own: `on_launch` is called there
        /// with each one's arguments. The lock is held for as long as the thread runs, which is
        /// until the process ends.
        pub fn listen(self, on_launch: impl Fn(Vec<String>) + Send + 'static) {
            std::thread::Builder::new()
                .name("weft-instance".into())
                .spawn(move || {
                    for stream in self.listener.incoming() {
                        let Ok(mut stream) = stream else {
                            continue;
                        };
                        let launch = self.read_launch(&mut stream);
                        let ok = launch.is_some();
                        // A stuck peer must not hold the loop: the answer is best effort.
                        drop(stream.write_all(&[u8::from(ok)]));
                        if let Some(args) = launch {
                            on_launch(args);
                        }
                    }
                })
                .map_or_else(|e| eprintln!("weft: cannot listen for launches: {e}"), drop);
        }
    }
}

#[cfg(not(target_family = "wasm"))]
pub use desktop::{Instance, Primary, acquire, acquire_in, runtime_dir};

/// What a page answers: it is the only copy there is.
#[cfg(target_family = "wasm")]
pub fn acquire(_: &str, _: &[String]) -> Result<Instance, String> {
    Err("a page is one copy: there is no second launch to hand over".to_string())
}

/// Never made on a page: `acquire` is always an `Err` there.
#[cfg(target_family = "wasm")]
pub enum Instance {
    /// This is the first copy; never constructed on a page.
    First(Primary),
    /// Another copy took the launch; never constructed on a page.
    Handed,
}

/// Never made on a page.
#[cfg(target_family = "wasm")]
pub struct Primary;

#[cfg(target_family = "wasm")]
impl Primary {
    /// No-op on a page, where a second launch cannot hand over arguments.
    pub fn listen(self, _: impl Fn(Vec<String>) + Send + 'static) {}
}

#[cfg(all(test, not(target_family = "wasm")))]
mod tests {
    use super::*;
    use std::sync::mpsc;
    use std::time::Duration;

    fn dir(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("weft-instance-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn args(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| (*s).to_string()).collect()
    }

    #[test]
    fn a_second_launch_hands_its_arguments_to_the_first_and_is_told_to_end() {
        let dir = dir("handoff");
        let Instance::First(first) = acquire_in(&dir, "app.one", &args(&["first"])).unwrap() else {
            panic!("nothing was running: this is the first copy");
        };
        let (tx, rx) = mpsc::channel();
        first.listen(move |a| tx.send(a).unwrap());

        let second = acquire_in(&dir, "app.one", &args(&["bate://chat/7", "notes ü.txt"])).unwrap();
        assert!(matches!(second, Instance::Handed));
        assert_eq!(
            rx.recv_timeout(Duration::from_secs(3)).unwrap(),
            args(&["bate://chat/7", "notes ü.txt"])
        );
        // And a third, with no arguments at all, still reaches the first.
        assert!(matches!(
            acquire_in(&dir, "app.one", &[]).unwrap(),
            Instance::Handed
        ));
        assert_eq!(
            rx.recv_timeout(Duration::from_secs(3)).unwrap(),
            Vec::<String>::new()
        );
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn two_apps_do_not_share_a_copy() {
        let dir = dir("apps");
        let a = acquire_in(&dir, "app.a", &[]).unwrap();
        let b = acquire_in(&dir, "app.b", &[]).unwrap();
        assert!(matches!(a, Instance::First(_)));
        assert!(matches!(b, Instance::First(_)));
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn the_name_comes_free_when_the_first_copy_ends() {
        let dir = dir("free");
        let first = acquire_in(&dir, "app.free", &[]).unwrap();
        drop(first);
        assert!(matches!(
            acquire_in(&dir, "app.free", &[]).unwrap(),
            Instance::First(_)
        ));
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn a_launch_without_the_token_is_not_taken() {
        use std::io::{Read, Write};
        use std::net::TcpStream;
        let dir = dir("token");
        let Instance::First(first) = acquire_in(&dir, "app.token", &[]).unwrap() else {
            panic!("first copy");
        };
        let (tx, rx) = mpsc::channel();
        first.listen(move |a| tx.send(a).unwrap());
        let text = std::fs::read_to_string(
            dir.join(desktop::file_name("app.token"))
                .with_extension("addr"),
        )
        .unwrap();
        let port: u16 = text.lines().next().unwrap().parse().unwrap();

        let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
        let wrong = b"not the token";
        let mut message = (wrong.len() as u32).to_le_bytes().to_vec();
        message.extend_from_slice(wrong);
        message.extend_from_slice(&1u32.to_le_bytes());
        message.extend_from_slice(&3u32.to_le_bytes());
        message.extend_from_slice(b"bad");
        stream.write_all(&message).unwrap();
        let mut answer = [9u8; 1];
        stream.read_exact(&mut answer).unwrap();
        assert_eq!(answer[0], 0, "refused");
        assert!(rx.recv_timeout(Duration::from_millis(300)).is_err());
        std::fs::remove_dir_all(dir).ok();
    }
}
