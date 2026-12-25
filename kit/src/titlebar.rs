//! Unified window titlebar respecting macOS full-size content insets and clean toolbar alignment.

use weft::{Align, Cx, El, Key, Role, col, el, row, text};

use crate::divider::Divider;

/// Clean unified window titlebar with automatic leading traffic-light inset room on macOS,
/// optional subtitle, and leading/trailing tool slots. Where the content runs under the system's
/// title bar it is the window's own: it moves the window, and a double click zooms it.
pub struct WindowTitlebar<S> {
    key: Key,
    title: String,
    subtitle: Option<String>,
    leading: Vec<El<S>>,
    trailing: Vec<El<S>>,
    centered: bool,
    divider: bool,
    height: f32,
}

impl<S: 'static> WindowTitlebar<S> {
    /// Creates a window titlebar displaying `title`.
    pub fn new(key: impl Into<Key>, title: impl Into<String>) -> WindowTitlebar<S> {
        WindowTitlebar {
            key: key.into(),
            title: title.into(),
            subtitle: None,
            leading: Vec::new(),
            trailing: Vec::new(),
            centered: false,
            divider: true,
            height: 44.0,
        }
    }

    /// Adds a subtle secondary subtitle beside or below the title.
    pub fn subtitle(mut self, words: impl Into<String>) -> Self {
        self.subtitle = Some(words.into());
        self
    }

    /// Appends a control on the leading side (after traffic lights).
    pub fn leading(mut self, control: El<S>) -> Self {
        self.leading.push(control);
        self
    }

    /// Appends a control on the trailing side.
    pub fn trailing(mut self, control: El<S>) -> Self {
        self.trailing.push(control);
        self
    }

    /// Centers the title horizontally inside the bar.
    pub fn centered(mut self, on: bool) -> Self {
        self.centered = on;
        self
    }

    /// Shows or hides the `1 px` bottom divider (default `true`; disable inside bordered frames).
    pub fn divider(mut self, on: bool) -> Self {
        self.divider = on;
        self
    }

    /// Sets the bar height in logical px (default `44.0`).
    pub fn height(mut self, px: f32) -> Self {
        self.height = px.max(28.0);
        self
    }

    /// Builds the titlebar element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let inset = cx.titlebar_inset();
        let h = self.height.max(inset.height);
        // Symmetric inset so standard 32 px (`ButtonSize::Small`) leading/trailing controls have
        // top == bottom == left/right (e.g. 6 px on a 44 px bar).
        let edge_pad = ((h - 32.0) * 0.5).clamp(4.0, 12.0);
        let lead_pad = inset.leading.max(edge_pad);
        let trail_pad = inset.trailing.max(edge_pad);

        let mut heading = col()
            .align(if self.centered {
                Align::Center
            } else {
                Align::Start
            })
            .gap(1.0)
            .child(
                text(self.title.clone())
                    .font_size(t.text.sm.size)
                    .weight(t.text.weight.semibold)
                    .color(c.text_strong),
            );
        if let Some(sub) = &self.subtitle {
            heading = heading.child(
                text(sub.clone())
                    .font_size(t.text.xs.size)
                    .color(c.text_muted),
            );
        }

        let mut lead_row = row().align(Align::Center).gap(t.spacing.s2);
        for item in self.leading {
            lead_row = lead_row.child(item);
        }
        let mut trail_row = row().align(Align::Center).gap(t.spacing.s2);
        for item in self.trailing {
            trail_row = trail_row.child(item);
        }

        let mut bar = row()
            .key(self.key)
            .role(Role::Banner)
            .label(self.title)
            .w_full()
            .h(h)
            .shrink(0.0)
            .align(Align::Center)
            .gap(t.spacing.s3)
            .pad_edges(weft::Edges {
                top: 0.0,
                right: trail_pad,
                bottom: 0.0,
                left: lead_pad,
            })
            .fill(c.raised);
        if let Some(sub) = self.subtitle {
            bar = bar.describe(sub);
        }
        if inset.height > 0.0 {
            bar = bar.titlebar();
        }

        if self.centered {
            bar = bar
                .child(lead_row.grow(1.0))
                .child(heading.shrink(0.0))
                .child(row().grow(1.0).child(el().grow(1.0)).child(trail_row));
        } else {
            bar = bar
                .child(lead_row)
                .child(heading)
                .child(el().grow(1.0))
                .child(trail_row);
        }
        let mut out = col().w_full().shrink(0.0).child(bar);
        if self.divider {
            out = out.child(Divider::horizontal().build(cx));
        }
        out
    }
}
