//! Tiles in a browser: the page's `fetch`, whose cache keeps them as long as the server says. The
//! browser names the page to the server (`Referer`), as the OSM tile usage policy asks.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;

use web_time::Duration;
use weft::{Picture, Proxy, page_fetch};
use weft_kit::TileId;

use super::{QUEUE_CAP, address, hand_over, push_capped};
use crate::App;

/// Fetches at once. The rest wait here and not in the browser, so that the newest go first and
/// those of a view long gone are dropped.
const AT_ONCE: usize = 6;
/// How long a fetch may take.
const LIMIT: Duration = Duration::from_secs(10);

/// The tiles that wait, and how many are being fetched.
pub struct Fetcher(Rc<Fetching>);

struct Fetching {
    proxy: Proxy<App>,
    queue: RefCell<VecDeque<TileId>>,
    running: Cell<usize>,
}

impl Fetcher {
    pub fn start(proxy: &Proxy<App>) -> Option<Fetcher> {
        Some(Fetcher(Rc::new(Fetching {
            proxy: proxy.clone(),
            queue: RefCell::default(),
            running: Cell::default(),
        })))
    }

    /// The browser's cache answers a fetch, and cannot be asked before one.
    pub fn cached(&self, _: TileId) -> Option<Picture> {
        None
    }

    /// Queues `id`; the tile pushed out of a full queue is returned.
    pub fn push(&self, id: TileId) -> Option<TileId> {
        push_capped(&mut self.0.queue.borrow_mut(), id, QUEUE_CAP)
    }

    /// Has what is queued fetched.
    pub fn wake(&self) {
        fetch_next(&self.0);
    }
}

/// Fetches the newest tiles that wait, up to `AT_ONCE` with those on their way; each that comes
/// makes room for the next.
fn fetch_next(all: &Rc<Fetching>) {
    while all.running.get() < AT_ONCE {
        let next = all.queue.borrow_mut().pop_back();
        let Some(id) = next else { return };
        all.running.set(all.running.get() + 1);
        let of = Rc::clone(all);
        // Why a tile did not come is in the browser's console.
        page_fetch(&address(id), LIMIT, move |got| {
            of.running.set(of.running.get() - 1);
            hand_over(&of.proxy, id, got.ok(), Picture::from_bytes);
            fetch_next(&of);
        });
    }
}
