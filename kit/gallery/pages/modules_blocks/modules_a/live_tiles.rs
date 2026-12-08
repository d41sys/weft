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
use std::path::PathBuf;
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
const USER_AGENT: &str = "weft-kit-gallery/0.1 (+https://github.com/d41sys/weft)";
/// The wait before a tile that failed is asked for again, doubled at each failure up to
/// `MOST_BACKOFF`.
const FIRST_BACKOFF: Duration = Duration::from_secs(5);
const MOST_BACKOFF: Duration = Duration::from_secs(300);

/// Tiles waiting for a worker; the newest is taken first, as it is the likeliest in view.
type Queue = Arc<(Mutex<VecDeque<TileId>>, Condvar)>;

/// A tile that failed: how many times, and when it may be asked for again.
struct Failure {
    times: u32,
    retry_at: Instant,
}

/// The fetched tiles and the fetching. `Default` is offline: it holds nothing and fetches
/// nothing until `go_online`.
#[derive(Default)]
pub struct LiveTiles {
    queue: Option<Queue>,
    pictures: Rc<RefCell<HashMap<TileId, Picture>>>,
    /// Queued or being fetched: a tile is fetched once at a time.
    pending: HashSet<TileId>,
    failed: HashMap<TileId, Failure>,
    /// Failed tiles the map still believes asked for; released to it when their wait is over.
    waiting: Vec<TileId>,
}

impl LiveTiles {
    pub fn online(&self) -> bool {
        self.queue.is_some()
    }

    /// The tiles fetched so far, for `TileMap::tiles`.
    pub fn source(&self) -> impl Fn(TileId) -> Option<Picture> + 'static {
        let pictures = Rc::clone(&self.pictures);
        move |id| pictures.borrow().get(&id).cloned()
    }

    /// Answers `TileMap::on_need`: a cached tile is shown at once, the rest are queued.
    pub fn need(&mut self, ids: Vec<TileId>) {
        let Some(queue) = &self.queue else {
            return;
        };
        let now = Instant::now();
        let mut queued = false;
        for id in ids {
            if self.pending.contains(&id)
                || self.pictures.borrow().contains_key(&id)
                || self.failed.get(&id).is_some_and(|f| f.retry_at > now)
            {
                continue;
            }
            let path = cache_path(id);
            if path.is_file() {
                self.pictures
                    .borrow_mut()
                    .insert(id, Picture::from_file(path));
                continue;
            }
            self.pending.insert(id);
            lock(&queue.0).push_back(id);
            queued = true;
        }
        if queued {
            queue.1.notify_all();
        }
    }

    /// A worker is done with `id`: the tile is in the cache, or it failed and waits.
    fn finished(&mut self, id: TileId, ok: bool) {
        self.pending.remove(&id);
        if ok {
            self.failed.remove(&id);
            self.pictures
                .borrow_mut()
                .insert(id, Picture::from_file(cache_path(id)));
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

    /// Whether failed tiles wait to be asked for again.
    pub fn retrying(&self) -> bool {
        !self.waiting.is_empty()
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

/// Starts the workers and lets the map zoom as deep as OSM draws.
pub fn go_online(rt: &mut Runtime<App>) {
    let queue: Queue = Arc::default();
    for _ in 0..WORKERS {
        let queue = Arc::clone(&queue);
        let proxy = rt.proxy();
        std::thread::spawn(move || work(&queue, &proxy));
    }
    rt.update(move |s, _| {
        let m = &mut s.modules_blocks.modules_a;
        m.map_live.queue = Some(queue);
        m.map_view.max_zoom = f32::from(MAX_ZOOM);
    });
}

fn work(queue: &Queue, proxy: &Proxy<App>) {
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
        let ok = fetch(id);
        proxy.send(move |s: &mut App, _| s.modules_blocks.modules_a.map_live.finished(id, ok));
    }
}

/// Fetches `id` into the cache; written beside it first, so a half-written file is never read.
fn fetch(id: TileId) -> bool {
    let path = cache_path(id);
    if path.is_file() {
        return true;
    }
    if path
        .parent()
        .is_none_or(|dir| std::fs::create_dir_all(dir).is_err())
    {
        return false;
    }
    let part = path.with_extension("part");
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

/// Where tile `id` is kept: `<temp>/weft-kit-gallery-tiles/z/x/y.png`.
fn cache_path(id: TileId) -> PathBuf {
    std::env::temp_dir()
        .join("weft-kit-gallery-tiles")
        .join(id.z.to_string())
        .join(id.x.to_string())
        .join(format!("{}.png", id.y))
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}
