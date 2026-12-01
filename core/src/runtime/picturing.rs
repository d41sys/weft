//! Pictures in the runtime: sending what the views show to be decoded, taking what is decoded,
//! and telling the layout and the views that asked.

use std::time::{Duration, Instant};

use super::Runtime;
use crate::image::{Picture, PictureKey, PictureState};

impl<S: 'static> Runtime<S> {
    /// What the runtime knows of the pictures it holds, for a view to ask about (`Cx::picture`).
    pub(super) fn picture_snapshot(&self) -> Vec<(PictureKey, PictureState)> {
        self.pictures.states()
    }

    /// Makes the pictures the nodes show the ones that are kept and decoded: sends the new ones
    /// to a worker, drops the ones no node shows, and gives each node the size of its picture.
    pub(super) fn sync_pictures(&mut self) {
        let shown: Vec<&Picture> = self
            .nodes
            .iter()
            .filter(|n| !n.leaving)
            .filter_map(|n| n.props.image.as_deref().map(|i| &i.picture))
            .collect();
        self.pictures.show(shown.into_iter());
        for n in &mut self.nodes {
            n.picture = n
                .props
                .image
                .as_deref()
                .and_then(|i| self.pictures.data(i.picture.key()))
                .cloned();
        }
    }

    /// Takes what the workers decoded. The layout is made again with the sizes, and a view
    /// that asked about one of them runs again. True when something came.
    pub(super) fn take_pictures(&mut self) -> bool {
        if !self.pictures.take() {
            return false;
        }
        self.layout_stale = true;
        self.list = None;
        if self
            .picture_asks
            .iter()
            .any(|a| self.pictures.state(&a.key) != a.answer)
        {
            self.state_changed();
        }
        true
    }

    /// What is known of this picture: `Loading` until a view has shown it and a worker has
    /// finished with it.
    pub fn picture_state(&mut self, picture: &Picture) -> PictureState {
        self.run_proxied();
        self.pictures.state(picture.key())
    }

    /// Waits until every picture the views show is decoded or has failed, or `limit` has
    /// passed, for a test or a script, which have no window to be woken. True when none is
    /// left to wait for.
    pub fn wait_for_pictures(&mut self, limit: Duration) -> bool {
        // The views are run, so that what they show is sent to be decoded.
        self.ensure_layout();
        let start = Instant::now();
        loop {
            self.run_proxied();
            if !self.pictures.loading() {
                break;
            }
            if start.elapsed() >= limit {
                return false;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        self.ensure_layout();
        true
    }
}
