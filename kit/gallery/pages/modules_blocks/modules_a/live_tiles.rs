//! OpenStreetMap tiles fetched on demand for the Map page. The kit draws what it is handed and
//! asks through `TileMap::on_need` for what it lacks; this answers from a cache on disk, or
//! queues the tile for two worker threads that fetch it with `curl` (at most two at a time, as
//! the OSM tile usage policy asks) and send it back through the runtime's `Proxy`.
//!
//! A window is online; a script, a snapshot or a tree is not (see `main.rs`), so the goldens
//! never depend on the network. Offline, `LiveTiles` stays empty and the map draws the bundled
//! zooms 0 to 2 larger.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::rc::Rc;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use weft::{Picture, Proxy, Runtime};
use weft_kit::{MapView, TileId};

use crate::App;

/// The deepest zoom tile.openstreetmap.org serves.
pub const MAX_ZOOM: u8 = 19;
/// Fetches at once: the OSM tile usage policy allows two connections.
const WORKERS: usize = 2;
/// The most tiles that wait for a worker. The newest are kept: they are the ones in view, and
/// a map shows far fewer tiles than this at once.
const QUEUE_CAP: usize = 64;
const USER_AGENT: &str = "weft-kit-gallery/0.1 (+https://github.com/d41sys/weft)";
/// The wait before a tile that failed is asked for again, doubled at each failure up to
/// `MOST_BACKOFF`.
const FIRST_BACKOFF: Duration = Duration::from_secs(5);
const MOST_BACKOFF: Duration = Duration::from_secs(300);

/// Tiles waiting for a worker; the newest is taken first, as it is the likeliest in view.
type Queue = Arc<(Mutex<VecDeque<TileId>>, Condvar)>;

/// What fetching needs: the queue the workers take from and the cache they fill.
struct Online {
    queue: Queue,
    cache: Arc<Path>,
}

/// A tile that failed: how many times, and when it may be asked for again.
struct Failure {
    times: u32,
    retry_at: Instant,
}

/// The fetched tiles and the fetching. `Default` is offline: it holds nothing and fetches
/// nothing until `go_online`.
#[derive(Default)]
pub struct LiveTiles {
    online: Option<Online>,
    pictures: Rc<RefCell<HashMap<TileId, Picture>>>,
    /// Queued or being fetched: a tile is fetched once at a time.
    pending: HashSet<TileId>,
    failed: HashMap<TileId, Failure>,
    /// Failed tiles the map still believes asked for; released to it when their wait is over.
    waiting: Vec<TileId>,
}

impl LiveTiles {
    pub fn online(&self) -> bool {
        self.online.is_some()
    }

    /// The tiles fetched so far, for `TileMap::tiles`.
    pub fn source(&self) -> impl Fn(TileId) -> Option<Picture> + 'static {
        let pictures = Rc::clone(&self.pictures);
        move |id| pictures.borrow().get(&id).cloned()
    }

    /// Answers `TileMap::on_need`: a cached tile is shown at once, the rest are queued. A tile
    /// pushed out of a full queue is given back to `view`, which asks for it again if it is
    /// still in sight.
    pub fn need(&mut self, ids: Vec<TileId>, view: &mut MapView) {
        let LiveTiles {
            online: Some(online),
            pictures,
            pending,
            failed,
            ..
        } = self
        else {
            return;
        };
        let now = Instant::now();
        let mut queued = false;
        {
            let mut queue = lock(&online.queue.0);
            for id in ids {
                if pending.contains(&id)
                    || pictures.borrow().contains_key(&id)
                    || failed.get(&id).is_some_and(|f| f.retry_at > now)
                {
                    continue;
                }
                let path = cache_path(&online.cache, id);
                if path.is_file() {
                    pictures.borrow_mut().insert(id, Picture::from_file(path));
                    continue;
                }
                pending.insert(id);
                queued = true;
                if let Some(stale) = push_capped(&mut queue, id, QUEUE_CAP) {
                    pending.remove(&stale);
                    view.forget(stale);
                }
            }
        }
        if queued {
            online.queue.1.notify_all();
        }
    }

    /// A worker is done with `id`: the tile is in the cache, or it failed and waits.
    fn finished(&mut self, id: TileId, ok: bool) {
        self.pending.remove(&id);
        if ok {
            self.failed.remove(&id);
            if let Some(online) = &self.online {
                self.pictures
                    .borrow_mut()
                    .insert(id, Picture::from_file(cache_path(&online.cache, id)));
            }
            return;
        }
        let times = self.failed.get(&id).map_or(1, |f| f.times + 1);
        let wait = FIRST_BACKOFF
            .saturating_mul(1 << (times - 1).min(16))
            .min(MOST_BACKOFF);
        self.failed.insert(
            id,
            Failure {
                times,
                retry_at: Instant::now() + wait,
            },
        );
        if !self.waiting.contains(&id) {
            self.waiting.push(id);
        }
    }

    /// Seconds until the first failed tile may be asked for again; `None` when none waits.
    pub fn retry_in(&self) -> Option<f32> {
        let now = Instant::now();
        self.waiting
            .iter()
            .filter_map(|id| self.failed.get(id))
            .map(|f| f.retry_at.saturating_duration_since(now).as_secs_f32())
            .reduce(f32::min)
            .map(|s| s.max(0.25))
    }

    /// Lets the map ask again for the failed tiles whose wait is over.
    pub fn release_due(&mut self, view: &mut MapView) {
        let now = Instant::now();
        let failed = &self.failed;
        self.waiting.retain(|&id| {
            let due = failed.get(&id).is_none_or(|f| f.retry_at <= now);
            if due {
                view.forget(id);
            }
            !due
        });
    }
}

/// Queues `id` as the newest; past `cap`, the oldest is pushed out and returned.
fn push_capped(queue: &mut VecDeque<TileId>, id: TileId, cap: usize) -> Option<TileId> {
    queue.push_back(id);
    if queue.len() > cap {
        queue.pop_front()
    } else {
        None
    }
}

/// Starts the workers and lets the map zoom as deep as OSM draws. With no cache directory for
/// the person (no home), the map stays on the bundled tiles.
pub fn go_online(rt: &mut Runtime<App>) {
    let Some(cache) = cache_dir() else {
        return;
    };
    let cache: Arc<Path> = Arc::from(cache);
    let queue: Queue = Arc::default();
    for worker in 0..WORKERS {
        let queue = Arc::clone(&queue);
        let cache = Arc::clone(&cache);
        let proxy = rt.proxy();
        std::thread::spawn(move || work(worker, &queue, &cache, &proxy));
    }
    rt.update(move |s, _| {
        let m = &mut s.modules_blocks.modules_a;
        m.map_live.online = Some(Online { queue, cache });
        m.map_view.max_zoom = f32::from(MAX_ZOOM);
    });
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
        let ok = fetch(worker, cache, id);
        proxy.send(move |s: &mut App, _| s.modules_blocks.modules_a.map_live.finished(id, ok));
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
        .arg(format!(
            "https://tile.openstreetmap.org/{}/{}/{}.png",
            id.z, id.x, id.y
        ))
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
    let base = if cfg!(target_os = "macos") {
        var("HOME").map(|home| home.join("Library").join("Caches"))
    } else if cfg!(windows) {
        var("LOCALAPPDATA")
    } else {
        var("XDG_CACHE_HOME").or_else(|| var("HOME").map(|home| home.join(".cache")))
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A full queue keeps the newest tiles and gives back the oldest, one for each it takes.
    #[test]
    fn a_full_queue_pushes_out_its_oldest_tiles() {
        let mut queue = VecDeque::new();
        let tile = |x| TileId::new(5, x, 0);
        let mut stale = Vec::new();
        for x in 0..QUEUE_CAP as u32 + 3 {
            stale.extend(push_capped(&mut queue, tile(x), QUEUE_CAP));
        }
        assert_eq!(stale, [tile(0), tile(1), tile(2)]);
        assert_eq!(queue.len(), QUEUE_CAP);
        assert_eq!(queue.front(), Some(&tile(3)));
        assert_eq!(queue.back(), Some(&tile(QUEUE_CAP as u32 + 2)));
    }
}
