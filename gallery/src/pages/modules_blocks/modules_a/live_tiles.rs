//! OpenStreetMap tiles fetched on demand for the Map page. The kit draws what it is handed and
//! asks through `TileMap::on_need` for what it lacks; this answers from a cache on disk, or
//! queues the tile for two worker threads that fetch it with `curl` (at most two at a time, as
//! the OSM tile usage policy asks) and send it back through the runtime's `Proxy`.
//!
//! A window is online; a script, a snapshot or a tree is not (see `main.rs`), so the goldens
//! never depend on the network; nor is a page in a browser, which has no directory to cache in.
//! Offline, `LiveTiles` stays empty and the map draws the bundled zooms 0 to 2 larger.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::rc::Rc;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};

use web_time::{Duration, Instant};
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

    /// Answers `TileMap::on_need` at `now`: a cached tile is shown at once, the rest are
    /// queued, but for a failed tile still waiting. A tile pushed out of a full queue is given
    /// back to `view`, which asks for it again if it is still in sight.
    pub fn need(&mut self, ids: Vec<TileId>, view: &mut MapView, now: Instant) {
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

    /// A worker was done with `id` at `now`: the tile is in the cache, or it failed and waits,
    /// twice as long as the time before, up to `MOST_BACKOFF`.
    fn finished(&mut self, id: TileId, ok: bool, now: Instant) {
        self.pending.remove(&id);
        if ok {
            self.waiting.retain(|&w| w != id);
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
                retry_at: now + wait,
            },
        );
        if !self.waiting.contains(&id) {
            self.waiting.push(id);
        }
    }

    /// Seconds from `now` until the first failed tile may be asked for again (a quarter of a
    /// second at least); `None` when none waits.
    pub fn retry_in(&self, now: Instant) -> Option<f32> {
        self.waiting
            .iter()
            .filter_map(|id| self.failed.get(id))
            .map(|f| f.retry_at.saturating_duration_since(now).as_secs_f32())
            .reduce(f32::min)
            .map(|s| s.max(0.25))
    }

    /// Lets the map ask again for the failed tiles whose wait is over at `now`.
    pub fn release_due(&mut self, view: &mut MapView, now: Instant) {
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
        proxy.send(move |s: &mut App, _| {
            s.modules_blocks
                .modules_a
                .map_live
                .finished(id, ok, Instant::now());
        });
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

#[cfg(test)]
mod tests {
    use super::*;
    use weft_kit::GeoPoint;

    const A: TileId = TileId { z: 5, x: 16, y: 10 };
    const B: TileId = TileId { z: 5, x: 17, y: 10 };

    /// Online, with no workers and a cache that holds nothing.
    fn online() -> LiveTiles {
        LiveTiles {
            online: Some(Online {
                queue: Arc::default(),
                cache: Arc::from(std::env::temp_dir().join("weft-kit-gallery-no-such-cache")),
            }),
            ..LiveTiles::default()
        }
    }

    fn view() -> MapView {
        MapView::new(GeoPoint::new(48.86, 2.35), 5.0)
    }

    /// What waits for a worker, oldest first.
    fn queued(tiles: &LiveTiles) -> Vec<TileId> {
        let online = tiles.online.as_ref().unwrap();
        lock(&online.queue.0).iter().copied().collect()
    }

    /// What a worker would do: take the newest tile off the queue.
    fn take(tiles: &LiveTiles) -> Option<TileId> {
        lock(&tiles.online.as_ref().unwrap().queue.0).pop_back()
    }

    fn secs(s: u64) -> Duration {
        Duration::from_secs(s)
    }

    #[test]
    fn a_failed_tile_is_not_queued_again_until_its_wait_is_over() {
        let (mut tiles, mut view, t0) = (online(), view(), Instant::now());
        tiles.need(vec![A], &mut view, t0);
        assert_eq!(queued(&tiles), [A]);
        assert_eq!(take(&tiles), Some(A));
        tiles.finished(A, false, t0);
        assert_eq!(tiles.retry_in(t0), Some(5.0));
        tiles.need(vec![A], &mut view, t0 + secs(4));
        assert!(queued(&tiles).is_empty(), "asked again 4 s into a 5 s wait");
        tiles.need(vec![A], &mut view, t0 + secs(5));
        assert_eq!(queued(&tiles), [A]);
    }

    #[test]
    fn the_wait_doubles_at_each_failure_up_to_five_minutes() {
        let (mut tiles, t0) = (online(), Instant::now());
        let mut waits = Vec::new();
        for _ in 0..8 {
            tiles.finished(A, false, t0);
            waits.push(tiles.failed[&A].retry_at - t0);
        }
        let expected = [5, 10, 20, 40, 80, 160, 300, 300].map(secs);
        assert_eq!(waits, expected);
    }

    #[test]
    fn a_fetch_that_succeeds_ends_the_wait() {
        let (mut tiles, mut view, t0) = (online(), view(), Instant::now());
        tiles.finished(A, false, t0);
        tiles.finished(A, false, t0);
        tiles.finished(A, true, t0 + secs(11));
        assert_eq!(tiles.retry_in(t0 + secs(11)), None);
        assert!(tiles.pictures.borrow().contains_key(&A));
        // It is shown, so it is never fetched again; failing later starts from 5 s.
        tiles.need(vec![A], &mut view, t0 + secs(12));
        assert!(queued(&tiles).is_empty());
        tiles.finished(A, false, t0 + secs(20));
        assert_eq!(tiles.retry_in(t0 + secs(20)), Some(5.0));
    }

    #[test]
    fn the_retry_timer_wakes_at_the_first_wait_to_end() {
        let (mut tiles, mut view, t0) = (online(), view(), Instant::now());
        assert_eq!(tiles.retry_in(t0), None);
        tiles.finished(A, false, t0); // due at 5 s
        tiles.finished(B, false, t0 - secs(1));
        tiles.finished(B, false, t0 + secs(2)); // due at 12 s
        assert_eq!(tiles.retry_in(t0 + secs(1)), Some(4.0));
        tiles.release_due(&mut view, t0 + secs(5));
        assert_eq!(tiles.retry_in(t0 + secs(5)), Some(7.0));
        tiles.release_due(&mut view, t0 + secs(12));
        assert_eq!(tiles.retry_in(t0 + secs(12)), None);
    }

    /// The Map page has its retry timer only while a failed tile waits.
    #[test]
    fn the_map_page_has_a_retry_timer_only_while_a_tile_waits() {
        let entry = crate::catalog::find("map").unwrap();
        let mut rt = Runtime::new(App::new(entry), crate::view, (1100.0, 900.0), 1.0, false);
        let has_timer = |rt: &mut Runtime<App>| rt.tree().to_string().contains("\"map-retry\"");
        rt.frame();
        assert!(!has_timer(&mut rt));
        let t0 = Instant::now();
        rt.update(|s, _| s.modules_blocks.modules_a.map_live.finished(A, false, t0));
        assert!(has_timer(&mut rt));
        rt.update(|s, _| {
            let m = &mut s.modules_blocks.modules_a;
            m.map_live.release_due(&mut m.map_view, t0 + secs(5));
        });
        assert!(!has_timer(&mut rt));
    }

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
