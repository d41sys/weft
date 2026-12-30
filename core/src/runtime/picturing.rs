//! Pictures in the runtime: sending what the views show to be decoded, taking what is decoded,
//! and telling the layout and the views that asked.

use web_time::{Duration, Instant};

use super::RuntimeCore;
use crate::image::{Picture, PictureKey, PictureState};

impl RuntimeCore {
    /// What the runtime knows of the pictures it holds, for a view to ask about (`Cx::picture`).
    pub(super) fn picture_snapshot(&self) -> Vec<(PictureKey, PictureState)> {
        self.pictures.states()
    }

    /// Makes the pictures the nodes show and the views asked about the ones that are kept and
    /// decoded: sends the new ones to a worker, with the size each is wanted at, drops the ones
    /// neither shows, and gives each node the size of its picture.
    pub(super) fn sync_pictures(&mut self) {
        // A picture not laid out yet is wanted at the size of the window, which no box of it
        // is larger than; one that was laid out, at the box it had. `fit_pictures` says what it
        // is drawn at once the layout is made, and takes the pixels the window does not need.
        let window = (self.size.0.max(self.size.1) * self.scale).ceil() as u32;
        let scale = self.scale;
        let shown: Vec<(&Picture, u32)> = self
            .pictured
            .iter()
            .map(|&i| &self.nodes[i])
            .filter(|n| !n.leaving)
            .filter_map(|n| {
                let spec = n.props.image.as_deref()?;
                let want = if n.rect.w > 0.0 && n.rect.h > 0.0 {
                    (n.rect.w.max(n.rect.h) * scale).ceil() as u32
                } else {
                    window
                };
                Some((&spec.picture, want.max(1)))
            })
            // A picture a view asked about but does not show (yet) is wanted at the window's
            // size, as one not laid out is.
            .chain(
                self.picture_asks
                    .iter()
                    .map(|a| (&a.picture, window.max(1))),
            )
            .collect();
        self.pictures.show(shown.into_iter());
        self.refresh_pictures();
    }

    /// Tells the cache how large each picture is drawn, now that the layout is made: a picture
    /// drawn larger than the pixels it has is decoded again at the size, and the pixels a drawing
    /// does not use are let go. A picture the views only ask about keeps its smallest level: its
    /// answer is its size, which that does not change, and showing it decodes it again.
    pub(super) fn fit_pictures(&mut self) {
        let mut wants: std::collections::HashMap<PictureKey, (f32, f32)> =
            std::collections::HashMap::new();
        let mut shown_keys = std::collections::HashSet::new();
        for n in self.pictured.iter().map(|&i| &self.nodes[i]) {
            if n.leaving {
                continue;
            }
            let Some(spec) = n.props.image.as_deref() else {
                continue;
            };
            shown_keys.insert(spec.picture.key());
            let Some(shown) = n.picture.as_ref() else {
                continue;
            };
            let at = self.drawn_picture(n, shown);
            let (w, h) = (at.w * self.scale, at.h * self.scale);
            let e = wants
                .entry(spec.picture.key().clone())
                .or_insert((0.0, 0.0));
            *e = (e.0.max(w), e.1.max(h));
        }
        for ask in &self.picture_asks {
            let key = ask.picture.key();
            if !shown_keys.contains(key) {
                wants.insert(key.clone(), (1.0, 1.0));
            }
        }
        if self.pictures.fit(&wants) {
            self.refresh_pictures();
            self.list = None;
        }
    }

    /// The box inside the border and padding of a node, in logical px.
    pub(super) fn picture_inner(&self, n: &crate::keep::Node) -> weft_base::Rect {
        weft_base::Rect::new(
            n.rect.x + n.border[3] + n.padding[3],
            n.rect.y + n.border[0] + n.padding[0],
            n.rect.w - n.border[1] - n.border[3] - n.padding[1] - n.padding[3],
            n.rect.h - n.border[0] - n.border[2] - n.padding[0] - n.padding[2],
        )
    }

    /// The box inside the border and padding of a node, and the box its picture is placed in
    /// there by its fit (before any zoom).
    pub(super) fn placed_picture(
        &self,
        n: &crate::keep::Node,
        shown: &crate::image::Shown,
    ) -> (weft_base::Rect, weft_base::Rect) {
        let inner = self.picture_inner(n);
        let fit = n
            .props
            .image
            .as_deref()
            .map_or_else(Default::default, |i| i.fit);
        let at = crate::image::placed(fit, inner, shown.decoded.width, shown.decoded.height).0;
        (inner, at)
    }

    /// The box a node draws its picture in, in logical px: placed by its fit in the box inside its
    /// border and padding, and zoomed.
    fn drawn_picture(&self, n: &crate::keep::Node, shown: &crate::image::Shown) -> weft_base::Rect {
        let (inner, at) = self.placed_picture(n, shown);
        if n.props.zoom.is_some() {
            n.zoom.within(at, inner).applied(at, inner)
        } else {
            at
        }
    }

    /// Gives each node the pixels and the frame its picture is at.
    fn refresh_pictures(&mut self) {
        let mut dirty = Vec::new();
        for &i in &self.pictured {
            let n = &mut self.nodes[i];
            let next = n
                .props
                .image
                .as_deref()
                .and_then(|img| self.pictures.data(img.picture.key()));
            let changed = match (&n.picture, &next) {
                (None, None) => false,
                (Some(a), Some(b)) => {
                    !std::sync::Arc::ptr_eq(&a.decoded, &b.decoded) || a.frame != b.frame
                }
                _ => true,
            };
            n.picture = next;
            if changed {
                dirty.push(i);
            }
        }
        for i in dirty {
            crate::keep::invalidate_paint(&mut self.nodes, i);
        }
    }

    /// Whether a picture that moves is being played: not while the window is hidden, and never
    /// under reduced motion, which holds the first frame.
    pub(super) fn pictures_playing(&self) -> bool {
        !self.reduced && !self.hidden && self.pictures.playing()
    }

    /// Plays the animated pictures `seconds` on.
    pub(super) fn advance_pictures(&mut self, seconds: f32) {
        if self.reduced || self.hidden || seconds <= 0.0 {
            return;
        }
        if self.pictures.advance(f64::from(seconds)) {
            self.refresh_pictures();
            self.list = None;
        }
    }

    /// Takes the animations back to their first frame (reduced motion holds them there).
    pub(super) fn rewind_pictures(&mut self) {
        if self.pictures.rewind() {
            self.refresh_pictures();
            self.list = None;
        }
    }

    /// The seconds until a picture that moves has another frame, when nothing else is moving.
    pub(super) fn picture_delay(&self) -> Option<f32> {
        if self.pictures_playing() {
            self.pictures.next_frame_in()
        } else {
            None
        }
    }

    /// What the pixels of the pictures no view shows may come to, in bytes, before the ones
    /// shown longest ago are dropped (256 MiB at first). A picture a view shows is kept, whatever
    /// this is.
    pub fn set_picture_cache_limit(&mut self, bytes: usize) {
        self.pictures.set_limit(bytes);
        self.refresh_pictures();
    }

    /// The bytes of the decoded pictures the runtime holds, mip levels and frames included.
    pub fn picture_cache_bytes(&self) -> usize {
        self.pictures.bytes()
    }

    /// How many pictures are decoded and kept.
    pub(super) fn pictures_decoded(&self) -> usize {
        self.pictures.decoded()
    }

    /// Takes what the workers decoded. The layout is made again with the sizes, and a view
    /// that asked about one of them runs again. True when something came.
    pub(super) fn take_pictures(&mut self) -> bool {
        if !self.pictures.take() {
            return false;
        }
        self.layout_stale = true;
        self.probe_stale = true;
        self.list = None;
        if self
            .picture_asks
            .iter()
            .any(|a| self.pictures.state(a.picture.key()) != a.answer)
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
