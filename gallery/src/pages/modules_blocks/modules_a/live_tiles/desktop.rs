//! Tiles on a desktop: two threads fetch them with `curl` into a cache on disk, which outlives the
//! gallery.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};

use weft::{Picture, Proxy};
use weft_kit::TileId;

use super::{QUEUE_CAP, address, hand_over, push_capped};
use crate::App;

/// Fetches at once.
const WORKERS: usize = 2;
const USER_AGENT: &str = "weft-kit-gallery/0.1 (+https://github.com/d41sys/weft)";

/// Tiles waiting for a worker; the newest is taken first, as it is the likeliest in view.
type Queue = Arc<(Mutex<VecDeque<TileId>>, Condvar)>;

/// The queue the workers take from and the cache they fill.
pub struct Fetcher {
    queue: Queue,
    cache: Arc<Path>,
}

impl Fetcher {
    /// Starts the workers; `None` with no cache directory for the person (no home).
    pub fn start(proxy: &Proxy<App>) -> Option<Fetcher> {
        let cache: Arc<Path> = Arc::from(cache_dir()?);
        let queue = Queue::default();
        for worker in 0..WORKERS {
            let (queue, cache, proxy) = (Arc::clone(&queue), Arc::clone(&cache), proxy.clone());
            std::thread::spawn(move || work(worker, &queue, &cache, &proxy));
        }
        Some(Fetcher { queue, cache })
    }

    /// With no workers, and a cache that holds nothing.
    #[cfg(test)]
    pub fn idle() -> Fetcher {
        Fetcher {
            queue: Queue::default(),
            cache: Arc::from(std::env::temp_dir().join("weft-kit-gallery-no-such-cache")),
        }
    }

    pub fn queue(&self) -> MutexGuard<'_, VecDeque<TileId>> {
        lock(&self.queue.0)
    }

    /// Tile `id` if it is there already.
    pub fn cached(&self, id: TileId) -> Option<Picture> {
        let path = cache_path(&self.cache, id);
        path.is_file().then(|| Picture::from_file(path))
    }

    /// Queues `id`; the tile pushed out of a full queue is returned.
    pub fn push(&self, id: TileId) -> Option<TileId> {
        push_capped(&mut self.queue(), id, QUEUE_CAP)
    }

    /// Has what is queued fetched.
    pub fn wake(&self) {
        self.queue.1.notify_all();
    }
}

fn work(worker: usize, queue: &Queue, cache: &Path, proxy: &Proxy<App>) {
    let (tiles, ready) = &**queue;
    loop {
        let id = {
            let mut tiles = lock(tiles);
            loop {
                if let Some(id) = tiles.pop_back() {
                    break id;
                }
                tiles = ready.wait(tiles).unwrap_or_else(PoisonError::into_inner);
            }
        };
        let got = fetch(worker, cache, id).then(|| cache_path(cache, id));
        hand_over(proxy, id, got, Picture::from_file);
    }
}

/// Fetches `id` into the cache. It is written to a file of this process and worker first and
/// renamed into place, so a half-written tile is never read, by this gallery or another.
fn fetch(worker: usize, cache: &Path, id: TileId) -> bool {
    let path = cache_path(cache, id);
    if path.is_file() {
        return true;
    }
    if path
        .parent()
        .is_none_or(|dir| std::fs::create_dir_all(dir).is_err())
    {
        return false;
    }
    let part = path.with_extension(format!("png.{}-{worker}.part", std::process::id()));
    let fetched = Command::new("curl")
        .args(["-sf", "--max-time", "10", "-A", USER_AGENT])
        .arg(address(id))
        .arg("-o")
        .arg(&part)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success());
    if fetched && std::fs::rename(&part, &path).is_ok() {
        return true;
    }
    let _ = std::fs::remove_file(&part);
    false
}

/// The person's own cache directory for tiles: `~/Library/Caches` on macOS, `%LOCALAPPDATA%`
/// on Windows, else `$XDG_CACHE_HOME` or `~/.cache`; then `weft-kit-gallery/tiles`.
fn cache_dir() -> Option<PathBuf> {
    let var = |name: &str| {
        std::env::var_os(name)
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
    };
    let base = match std::env::consts::OS {
        "macos" => var("HOME").map(|home| home.join("Library").join("Caches")),
        "windows" => var("LOCALAPPDATA"),
        _ => var("XDG_CACHE_HOME").or_else(|| var("HOME").map(|home| home.join(".cache"))),
    };
    Some(base?.join("weft-kit-gallery").join("tiles"))
}

/// Where tile `id` is kept: `<cache>/z/x/y.png`.
fn cache_path(cache: &Path, id: TileId) -> PathBuf {
    cache
        .join(id.z.to_string())
        .join(id.x.to_string())
        .join(format!("{}.png", id.y))
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}
