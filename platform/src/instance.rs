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
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{Duration, Instant};

    /// How long a second copy waits for the first to be listening and to answer.
    const WAIT: Duration = Duration::from_secs(3);

    /// The longest argument list, and argument, a launch may hand over.
    pub(super) const MAX_ARGS: usize = 1024;
    pub(super) const MAX_ARG_BYTES: usize = 64 * 1024;

    /// Maximum size accepted for an `.addr` file (`{port}\n{token}\n`).
    const MAX_ADDR_BYTES: u64 = 512;

    /// Best-effort write timeout for the single-byte ack reply.
    const ACK_WRITE_TIMEOUT: Duration = Duration::from_millis(500);

    /// Backoff after a transient `accept()` error so the listener thread cannot busy-spin.
    const ACCEPT_ERROR_BACKOFF: Duration = Duration::from_millis(50);

    static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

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
    pub fn file_name(id: &str) -> String {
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

    /// Makes the first copy, or hands what `args` makes to the one that runs, with the lock file
    /// in the current user's runtime directory. `args` is called only for a second copy.
    pub fn acquire(id: &str, args: impl FnOnce() -> Vec<String>) -> Result<Instance, String> {
        acquire_in(&runtime_dir(), id, args)
    }

    /// `acquire` with the lock file in `dir`.
    pub fn acquire_in(
        dir: &Path,
        id: &str,
        args: impl FnOnce() -> Vec<String>,
    ) -> Result<Instance, String> {
        let path = dir.join(file_name(id));
        let address = path.with_extension("addr");
        match std::fs::symlink_metadata(&path) {
            Ok(meta) if meta.file_type().is_symlink() => {
                return Err(format!("refusing symlink lock file {}", path.display()));
            }
            Ok(meta) if !meta.file_type().is_file() => {
                return Err(format!(
                    "lock path is not a regular file: {}",
                    path.display()
                ));
            }
            Ok(_) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("cannot inspect {}: {e}", path.display())),
        }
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
        let meta = lock
            .metadata()
            .map_err(|e| format!("cannot inspect {}: {e}", path.display()))?;
        if !meta.is_file() {
            return Err(format!(
                "lock path is not a regular file: {}",
                path.display()
            ));
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            lock.set_permissions(std::fs::Permissions::from_mode(0o600))
                .map_err(|e| format!("cannot secure {}: {e}", path.display()))?;
        }
        match lock.try_lock() {
            Ok(()) => first(lock, &address),
            Err(std::fs::TryLockError::WouldBlock) => {
                hand_over(&address, &args())?;
                Ok(Instance::Handed)
            }
            Err(std::fs::TryLockError::Error(e)) => {
                Err(format!("cannot lock {}: {e}", path.display()))
            }
        }
    }

    fn replace_file(tmp: &Path, target: &Path) -> std::io::Result<()> {
        match std::fs::rename(tmp, target) {
            Ok(()) => Ok(()),
            #[cfg(windows)]
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::AlreadyExists | std::io::ErrorKind::PermissionDenied
                ) =>
            {
                let _ = std::fs::remove_file(target);
                std::fs::rename(tmp, target)
            }
            Err(e) => Err(e),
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
        let file_name = address
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("weft.addr");
        let seq = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let nonce = &token[..token.len().min(12)];
        let tmp = address.with_file_name(format!(
            ".{file_name}.{}.{seq}.{nonce}.tmp",
            std::process::id()
        ));
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            // Only this user may read the token.
            options.mode(0o600);
        }
        let mut f = options
            .open(&tmp)
            .map_err(|e| format!("cannot create {}: {e}", tmp.display()))?;
        let write_res = write!(f, "{port}\n{token}\n");
        drop(f);
        if let Err(e) = write_res {
            let _ = std::fs::remove_file(&tmp);
            return Err(format!("cannot write {}: {e}", address.display()));
        }
        if let Err(e) = replace_file(&tmp, address) {
            let _ = std::fs::remove_file(&tmp);
            return Err(format!("cannot publish {}: {e}", address.display()));
        }
        Ok(Instance::First(Primary {
            _lock: lock,
            listener,
            token,
        }))
    }

    #[cfg(unix)]
    fn hex_encode(bytes: &[u8]) -> String {
        const HEX: &[u8; 16] = b"0123456789abcdef";
        let mut out = String::with_capacity(bytes.len() * 2);
        for &b in bytes {
            out.push(HEX[(b >> 4) as usize] as char);
            out.push(HEX[(b & 0x0f) as usize] as char);
        }
        out
    }

    fn token_fallback() -> String {
        use std::collections::hash_map::RandomState;
        use std::hash::{BuildHasher, Hasher};
        let mut out = String::with_capacity(64);
        for i in 0u64..4 {
            // `RandomState` is seeded by the system for each new value.
            let mut h = RandomState::new().build_hasher();
            h.write_u64(i);
            h.write_u128(
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |d| d.as_nanos()),
            );
            out.push_str(&format!("{:016x}", h.finish()));
        }
        out
    }

    /// A string a program that cannot read the lock file cannot guess.
    pub(super) fn token() -> String {
        #[cfg(unix)]
        {
            let mut bytes = [0u8; 32];
            if File::open("/dev/urandom")
                .and_then(|mut f| f.read_exact(&mut bytes))
                .is_ok()
            {
                return hex_encode(&bytes);
            }
        }
        token_fallback()
    }

    /// Constant-time equality over byte slices.
    pub(super) fn ct_eq(a: &[u8], b: &[u8]) -> bool {
        if a.len() != b.len() {
            return false;
        }
        let mut diff = 0u8;
        for (&x, &y) in a.iter().zip(b.iter()) {
            diff |= x ^ y;
        }
        std::hint::black_box(diff) == 0
    }

    /// Reads the port and the token the first copy wrote, waiting for it to have written them.
    pub(super) fn read_address(path: &Path, until: Instant) -> Result<(u16, String), String> {
        loop {
            match read_address_once(path) {
                Ok(Some(addr)) => return Ok(addr),
                Ok(None) => {
                    if Instant::now() >= until {
                        return Err("the running copy did not say where it listens".to_string());
                    }
                    std::thread::sleep(Duration::from_millis(20));
                }
                Err(e) => return Err(e),
            }
        }
    }

    fn read_address_once(path: &Path) -> Result<Option<(u16, String)>, String> {
        let meta = match std::fs::symlink_metadata(path) {
            Ok(meta) => meta,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(format!("cannot inspect {}: {e}", path.display())),
        };
        if !meta.file_type().is_file() {
            return Err(format!(
                "refusing non-regular address file {}",
                path.display()
            ));
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if meta.permissions().mode() & 0o077 != 0 {
                return Err(format!(
                    "refusing insecure permissions on {}",
                    path.display()
                ));
            }
        }
        let file = match File::open(path) {
            Ok(f) => f,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(format!("cannot open {}: {e}", path.display())),
        };
        let fmeta = file
            .metadata()
            .map_err(|e| format!("cannot inspect {}: {e}", path.display()))?;
        if !fmeta.is_file() {
            return Err(format!(
                "refusing non-regular address file {}",
                path.display()
            ));
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::{MetadataExt, PermissionsExt};
            if fmeta.permissions().mode() & 0o077 != 0 {
                return Err(format!(
                    "refusing insecure permissions on {}",
                    path.display()
                ));
            }
            if meta.dev() != fmeta.dev() || meta.ino() != fmeta.ino() {
                return Ok(None);
            }
        }
        let mut buf = Vec::new();
        let mut limited = file.take(MAX_ADDR_BYTES);
        limited
            .read_to_end(&mut buf)
            .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
        let mut overflow = [0u8; 1];
        if limited
            .into_inner()
            .read(&mut overflow)
            .map_err(|e| format!("cannot read {}: {e}", path.display()))?
            > 0
        {
            return Err(format!("address file {} is too large", path.display()));
        }
        let text = String::from_utf8(buf)
            .map_err(|_| format!("invalid address file {}", path.display()))?;
        let mut lines = text.lines();
        if let (Some(port), Some(token), None) = (lines.next(), lines.next(), lines.next())
            && let Ok(port) = port.parse::<u16>()
            && port != 0
            && !token.is_empty()
        {
            return Ok(Some((port, token.to_string())));
        }
        Ok(None)
    }

    fn validate_args(args: &[String]) -> Result<(), String> {
        if args.len() > MAX_ARGS {
            return Err(format!(
                "too many launch arguments ({}, limit {MAX_ARGS})",
                args.len()
            ));
        }
        for arg in args {
            if arg.len() > MAX_ARG_BYTES {
                return Err(format!(
                    "launch argument too large ({} bytes, limit {MAX_ARG_BYTES})",
                    arg.len()
                ));
            }
        }
        Ok(())
    }

    fn hand_over(path: &Path, args: &[String]) -> Result<(), String> {
        validate_args(args)?;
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

    pub(super) fn send(port: u16, token: &str, args: &[String]) -> Result<(), String> {
        validate_args(args)?;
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

    fn read_exact_until(stream: &mut TcpStream, mut buf: &mut [u8], deadline: Instant) -> bool {
        while !buf.is_empty() {
            let Some(rem) = deadline.checked_duration_since(Instant::now()) else {
                return false;
            };
            if rem.is_zero() || stream.set_read_timeout(Some(rem)).is_err() {
                return false;
            }
            match stream.read(buf) {
                Ok(0) => return false,
                Ok(n) => buf = &mut buf[n..],
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(_) => return false,
            }
        }
        true
    }

    fn take(stream: &mut TcpStream, limit: usize, deadline: Instant) -> Option<Vec<u8>> {
        let mut len = [0u8; 4];
        if !read_exact_until(stream, &mut len, deadline) {
            return None;
        }
        let len = u32::from_le_bytes(len) as usize;
        if len > limit {
            return None;
        }
        let mut bytes = vec![0u8; len];
        if !read_exact_until(stream, &mut bytes, deadline) {
            return None;
        }
        Some(bytes)
    }

    impl Primary {
        /// The arguments of one launch that was handed over, read from `stream`; `None` when it
        /// did not carry the token or was not well formed.
        fn read_launch(&self, stream: &mut TcpStream) -> Option<Vec<String>> {
            self.read_launch_until(stream, Instant::now() + WAIT)
        }

        pub(super) fn read_launch_until(
            &self,
            stream: &mut TcpStream,
            deadline: Instant,
        ) -> Option<Vec<String>> {
            let token = take(stream, 256, deadline)?;
            if !ct_eq(&token, self.token.as_bytes()) {
                return None;
            }
            let mut count = [0u8; 4];
            if !read_exact_until(stream, &mut count, deadline) {
                return None;
            }
            let count = u32::from_le_bytes(count) as usize;
            if count > MAX_ARGS {
                return None;
            }
            let mut args = Vec::with_capacity(count);
            for _ in 0..count {
                args.push(String::from_utf8(take(stream, MAX_ARG_BYTES, deadline)?).ok()?);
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
                            std::thread::sleep(ACCEPT_ERROR_BACKOFF);
                            continue;
                        };
                        let launch = self.read_launch(&mut stream);
                        let ok = launch.is_some();
                        // A stuck peer must not hold the loop: the answer is best effort.
                        drop(stream.set_write_timeout(Some(ACK_WRITE_TIMEOUT)));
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
pub use desktop::{Instance, Primary, acquire, acquire_in, file_name, runtime_dir};

/// What a page answers: it is the only copy there is.
#[cfg(target_family = "wasm")]
pub fn acquire(_: &str, _: impl FnOnce() -> Vec<String>) -> Result<Instance, String> {
    Err("a page is one copy: there is no second launch to hand over".to_string())
}

/// Never made on a page: `acquire` is always an `Err` there.
#[cfg(target_family = "wasm")]
pub enum Instance {
    /// Never made on a page.
    First(Primary),
    /// Never made on a page.
    Handed,
}

/// Never made on a page.
#[cfg(target_family = "wasm")]
pub struct Primary;

#[cfg(target_family = "wasm")]
impl Primary {
    /// Does nothing on a page, where no second launch can hand over arguments.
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
        let Instance::First(first) = acquire_in(&dir, "app.one", || args(&["first"])).unwrap()
        else {
            panic!("nothing was running: this is the first copy");
        };
        let (tx, rx) = mpsc::channel();
        first.listen(move |a| tx.send(a).unwrap());

        let second =
            acquire_in(&dir, "app.one", || args(&["bate://chat/7", "notes ü.txt"])).unwrap();
        assert!(matches!(second, Instance::Handed));
        assert_eq!(
            rx.recv_timeout(Duration::from_secs(3)).unwrap(),
            args(&["bate://chat/7", "notes ü.txt"])
        );
        // And a third, with no arguments at all, still reaches the first.
        assert!(matches!(
            acquire_in(&dir, "app.one", Vec::new).unwrap(),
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
        let a = acquire_in(&dir, "app.a", || {
            unreachable!("a first copy hands nothing over")
        })
        .unwrap();
        let b = acquire_in(&dir, "app.b", Vec::new).unwrap();
        assert!(matches!(a, Instance::First(_)));
        assert!(matches!(b, Instance::First(_)));
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn the_name_comes_free_when_the_first_copy_ends() {
        let dir = dir("free");
        let first = acquire_in(&dir, "app.free", Vec::new).unwrap();
        drop(first);
        assert!(matches!(
            acquire_in(&dir, "app.free", Vec::new).unwrap(),
            Instance::First(_)
        ));
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn a_launch_without_the_token_is_not_taken() {
        use std::io::{Read, Write};
        use std::net::TcpStream;
        let dir = dir("token");
        let Instance::First(first) = acquire_in(&dir, "app.token", Vec::new).unwrap() else {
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

    #[cfg(unix)]
    #[test]
    fn acquire_rejects_symlink_lock_and_sets_restrictive_permissions() {
        use std::os::unix::fs::{PermissionsExt, symlink};

        let dir = dir("unix-lock");
        let target = dir.join("decoy.txt");
        std::fs::write(&target, b"decoy").unwrap();
        let lock_path = dir.join(desktop::file_name("app.sym"));
        symlink(&target, &lock_path).unwrap();
        assert!(
            acquire_in(&dir, "app.sym", Vec::new).is_err(),
            "symlink lock must be rejected"
        );

        let perm_lock = dir.join(desktop::file_name("app.perm"));
        std::fs::write(&perm_lock, b"").unwrap();
        std::fs::set_permissions(&perm_lock, std::fs::Permissions::from_mode(0o644)).unwrap();
        let first = acquire_in(&dir, "app.perm", Vec::new).unwrap();
        assert!(matches!(first, Instance::First(_)));
        let lock_mode = std::fs::symlink_metadata(&perm_lock)
            .unwrap()
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(lock_mode, 0o600);
        let addr_path = perm_lock.with_extension("addr");
        let addr_mode = std::fs::symlink_metadata(&addr_path)
            .unwrap()
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(addr_mode, 0o600);
        let leftovers: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
            .collect();
        assert!(leftovers.is_empty(), "no temp files left behind");
        drop(first);
        std::fs::remove_dir_all(dir).ok();
    }

    #[cfg(unix)]
    #[test]
    fn read_address_rejects_symlink_and_insecure_permissions() {
        use std::os::unix::fs::{PermissionsExt, symlink};
        use std::time::Instant;

        let dir = dir("unix-addr");
        let real = dir.join("real.addr");
        std::fs::write(&real, "12345\nabcdef\n").unwrap();
        std::fs::set_permissions(&real, std::fs::Permissions::from_mode(0o600)).unwrap();

        let link = dir.join("link.addr");
        symlink(&real, &link).unwrap();
        assert!(desktop::read_address(&link, Instant::now() + Duration::from_secs(1)).is_err());

        std::fs::set_permissions(&real, std::fs::Permissions::from_mode(0o644)).unwrap();
        assert!(desktop::read_address(&real, Instant::now() + Duration::from_secs(1)).is_err());

        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn read_address_rejects_oversized_file_and_reads_valid_file() {
        use std::time::Instant;

        let dir = dir("addr-size");
        let addr = dir.join("bounded.addr");
        let mut oversized = String::from("12345\nabcdef\n");
        oversized.push_str(&"x".repeat(600));
        std::fs::write(&addr, &oversized).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&addr, std::fs::Permissions::from_mode(0o600)).unwrap();
        }
        assert!(
            desktop::read_address(&addr, Instant::now() + Duration::from_secs(1)).is_err(),
            "oversized .addr must be rejected instead of truncated"
        );

        std::fs::write(&addr, "12345\nabcdef\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&addr, std::fs::Permissions::from_mode(0o600)).unwrap();
        }
        assert_eq!(
            desktop::read_address(&addr, Instant::now() + Duration::from_secs(1)).unwrap(),
            (12345, "abcdef".to_string())
        );
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn token_and_constant_time_equality_work() {
        let a = desktop::token();
        let b = desktop::token();
        assert_eq!(a.len(), 64);
        assert_eq!(b.len(), 64);
        assert!(a.bytes().all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f')));
        assert_ne!(a, b);

        assert!(desktop::ct_eq(b"", b""));
        assert!(desktop::ct_eq(a.as_bytes(), a.as_bytes()));
        assert!(!desktop::ct_eq(a.as_bytes(), b.as_bytes()));
        assert!(!desktop::ct_eq(b"short", b"longer"));
        assert!(!desktop::ct_eq(b"abcd", b"abce"));
    }

    #[test]
    fn send_validates_argument_limits_before_sending() {
        let too_many = vec![String::new(); desktop::MAX_ARGS + 1];
        assert!(desktop::send(1, "tok", &too_many).is_err());

        let too_big = vec!["a".repeat(desktop::MAX_ARG_BYTES + 1)];
        assert!(desktop::send(1, "tok", &too_big).is_err());
    }

    #[test]
    fn read_launch_enforces_single_deadline_on_trickling_peer() {
        use std::io::Write;
        use std::net::{TcpListener, TcpStream};
        use std::time::Instant;

        let dir = dir("slowloris");
        let Instance::First(first) = acquire_in(&dir, "app.slow", Vec::new).unwrap() else {
            panic!("first copy");
        };
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let handle = std::thread::spawn(move || {
            if let Ok(mut client) = TcpStream::connect(("127.0.0.1", port)) {
                let _ = client.write_all(&64u32.to_le_bytes());
                for _ in 0..25 {
                    std::thread::sleep(Duration::from_millis(30));
                    if client.write_all(b"a").is_err() {
                        break;
                    }
                }
            }
        });
        let (mut server, _) = listener.accept().unwrap();
        let start = Instant::now();
        let res = first.read_launch_until(&mut server, start + Duration::from_millis(120));
        let elapsed = start.elapsed();
        drop(server);
        assert!(res.is_none());
        assert!(
            elapsed < Duration::from_millis(500),
            "trickling peer extended past overall deadline: {elapsed:?}"
        );
        let _ = handle.join();
        drop(first);
        std::fs::remove_dir_all(dir).ok();
    }
}
