//! [`InfiniteScroll`]: a feed that asks for more as its end comes into view.

use std::rc::Rc;

use weft::{Act, Align, Cx, El, Key, Role, ScrollState, col, row};

use crate::divider::Divider;
use crate::look::Action;
use crate::progress::Spinner;

/// Whether a view that shows `state` is within `threshold` px of the end of its content (a
/// view whose content fits is at its end).
///
/// ```
/// use weft::{Point, ScrollState, Size};
/// use weft_kit::near_end;
///
/// let at = |y| ScrollState {
///     offset: Point::new(0.0, y),
///     content: Size::new(300.0, 1000.0),
///     viewport: Size::new(300.0, 400.0),
///     at_end: false,
/// };
/// assert!(!near_end(at(0.0), 100.0));
/// assert!(near_end(at(520.0), 100.0));
/// ```
pub fn near_end(state: ScrollState, threshold: f32) -> bool {
    let left = state.content.h - state.offset.y - state.viewport.h;
    !left.is_finite() || left <= threshold.max(0.0)
}

/// A feed that grows as it is read (Once UI's `InfiniteScroll`): its items scroll up and down,
/// and when the end comes within `threshold` px of the view (on its first layout too, so a short
/// feed fills itself) it runs [`InfiniteScroll::on_load_more`], unless it is loading or done.
/// While loading a spinner shows under the items; once done, a line that says so.
///
/// The app adds what it loads to the items and says when it is loading and when there is no
/// more. Items are keyed by the app; the feed is `key`.
pub struct InfiniteScroll<S> {
    key: Key,
    label: String,
    items: Vec<El<S>>,
    loading: bool,
    done: bool,
    threshold: f32,
    height: Option<f32>,
    gap: Option<f32>,
    loading_label: String,
    done_label: Option<String>,
    on_load_more: Option<Action<S>>,
}

impl<S: 'static> InfiniteScroll<S> {
    /// A feed named `label` of `items`.
    pub fn new(key: impl Into<Key>, label: impl Into<String>, items: Vec<El<S>>) -> Self {
        InfiniteScroll {
            key: key.into(),
            label: label.into(),
            items,
            loading: false,
            done: false,
            threshold: 160.0,
            height: None,
            gap: None,
            loading_label: "Loading more".to_string(),
            done_label: None,
            on_load_more: None,
        }
    }

    /// Whether more is being loaded: a spinner shows and no more is asked for.
    pub fn loading(mut self, on: bool) -> Self {
        self.loading = on;
        self
    }

    /// Whether everything is loaded: no more is asked for.
    pub fn done(mut self, on: bool) -> Self {
        self.done = on;
        self
    }

    /// How near the end, px, the view comes before more is asked for (160 by default).
    pub fn threshold(mut self, px: f32) -> Self {
        self.threshold = px.max(0.0);
        self
    }

    /// The height of the feed, px (the room it is given by default).
    pub fn height(mut self, px: f32) -> Self {
        self.height = Some(px.max(0.0));
        self
    }

    /// The room between items, px (the theme's `s2` by default).
    pub fn gap(mut self, px: f32) -> Self {
        self.gap = Some(px.max(0.0));
        self
    }

    /// The name of the spinner for tools ("Loading more" by default).
    pub fn loading_label(mut self, words: impl Into<String>) -> Self {
        self.loading_label = words.into();
        self
    }

    /// The words under the items once done ("You're all caught up"); nothing by default.
    pub fn done_label(mut self, words: impl Into<String>) -> Self {
        self.done_label = Some(words.into());
        self
    }

    /// Runs when the end comes near and the feed is neither loading nor done.
    pub fn on_load_more(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_load_more = Some(Rc::new(f));
        self
    }

    /// Builds the feed.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let key = self.key.as_str().to_string();
        let mut feed = col()
            .key(self.key)
            .role(Role::Feed)
            .label(self.label)
            .busy(self.loading)
            .w_full()
            .gap(self.gap.unwrap_or(t.spacing.s2))
            .scroll_y()
            .children(self.items);
        feed = match self.height {
            Some(h) => feed.h(h),
            None => feed.grow(1.0).min_h(0.0),
        };
        if self.loading {
            feed = feed.child(
                row()
                    .key(format!("{key}:loading"))
                    .w_full()
                    .justify(weft::Justify::Center)
                    .pad_xy(0.0, t.spacing.s3)
                    .child(Spinner::new(format!("{key}:spinner"), self.loading_label).build(cx)),
            );
        } else if self.done
            && let Some(words) = self.done_label
        {
            feed = feed.child(
                col()
                    .key(format!("{key}:done"))
                    .w_full()
                    .align(Align::Center)
                    .pad_xy(0.0, t.spacing.s3)
                    .child(Divider::horizontal().label(words).build(cx)),
            );
        }
        if let Some(more) = self.on_load_more
            && !self.loading
            && !self.done
        {
            let threshold = self.threshold;
            feed = feed.on_scroll_with(move |s, a, state| {
                if near_end(state, threshold) {
                    more(s, a);
                }
            });
        }
        feed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use weft::{Point, Size};

    fn state(offset: f32, content: f32, view: f32) -> ScrollState {
        ScrollState {
            offset: Point::new(0.0, offset),
            content: Size::new(100.0, content),
            viewport: Size::new(100.0, view),
            at_end: false,
        }
    }

    #[test]
    fn the_end_is_near_within_the_threshold_and_when_the_content_fits() {
        assert!(!near_end(state(0.0, 1000.0, 400.0), 100.0));
        assert!(near_end(state(500.0, 1000.0, 400.0), 100.0));
        assert!(near_end(state(600.0, 1000.0, 400.0), 0.0));
        assert!(
            near_end(state(0.0, 200.0, 400.0), 0.0),
            "short content is at its end"
        );
    }
}
