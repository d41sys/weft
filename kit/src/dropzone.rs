//! Modern file upload [`FileDropzone`] and [`UploadFile`] queue with progress bars and file icons.

use std::rc::Rc;

use weft::{Act, Align, Builtin, Color, Cx, El, Family, Key, Role, col, el, icon, row, text};

use crate::file_kind::FileKind;
use crate::look::{Action, Handler, gentle, held, hover, hover_surface, pressable, quick, snappy};

/// One queued or uploading file displayed inside a [`FileDropzone`].
#[derive(Clone, Debug, PartialEq)]
pub struct UploadFile {
    /// File name (used to pick the matching [`FileKind`] icon).
    pub name: String,
    /// Human-readable size label (e.g. `"2.4 MB"`).
    pub size: String,
    /// Optional upload progress in `0.0..=1.0` (`Some(1.0)` shows a complete checkmark).
    pub progress: Option<f32>,
}

impl UploadFile {
    /// Creates an upload queue entry.
    pub fn new(name: impl Into<String>, size: impl Into<String>) -> UploadFile {
        UploadFile {
            name: name.into(),
            size: size.into(),
            progress: None,
        }
    }

    /// Sets the upload progress in `0.0..=1.0`.
    pub fn progress(mut self, frac: f32) -> Self {
        self.progress = Some(frac.clamp(0.0, 1.0));
        self
    }
}

/// A file drop & browse zone with clean bordered target, accepted-types caption, and an optional
/// attached file queue showing per-file progress and remove buttons.
pub struct FileDropzone<S> {
    key: Key,
    title: String,
    hint: String,
    browse_label: String,
    active: bool,
    disabled: bool,
    files: Vec<UploadFile>,
    on_browse: Option<Action<S>>,
    on_remove: Option<Handler<S, usize>>,
}

impl<S: 'static> FileDropzone<S> {
    /// Creates a file dropzone with `key` and headline `title`.
    pub fn new(key: impl Into<Key>, title: impl Into<String>) -> FileDropzone<S> {
        FileDropzone {
            key: key.into(),
            title: title.into(),
            hint: "PNG, PDF, Rust or ZIP · up to 25 MB".to_string(),
            browse_label: "Browse files".to_string(),
            active: false,
            disabled: false,
            files: Vec::new(),
            on_browse: None,
            on_remove: None,
        }
    }

    /// Sets the helper caption below the title.
    pub fn hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = hint.into();
        self
    }

    /// Sets the label of the inline browse action button.
    pub fn browse_label(mut self, label: impl Into<String>) -> Self {
        self.browse_label = label.into();
        self
    }

    /// Highlights the dropzone border/surface while an external file drag hovers over it.
    pub fn active(mut self, on: bool) -> Self {
        self.active = on;
        self
    }

    /// Disables browsing and removal when `true`.
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }

    /// Displays queued or uploaded files underneath the drop surface.
    pub fn files(mut self, files: impl IntoIterator<Item = UploadFile>) -> Self {
        self.files = files.into_iter().collect();
        self
    }

    /// Called when the user clicks the dropzone or browse button.
    pub fn on_browse(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_browse = Some(Rc::new(f));
        self
    }

    /// Called with the index of a file removed from the queue.
    pub fn on_remove(mut self, f: impl Fn(&mut S, &mut Act, usize) + 'static) -> Self {
        self.on_remove = Some(Rc::new(f));
        self
    }

    /// Builds the file dropzone element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;

        let zone_fill = if self.active {
            c.accent
                .with_alpha(if t.scheme.is_dark() { 0.08 } else { 0.05 })
        } else {
            c.sunken
        };
        let zone_border = if self.active { c.accent } else { c.line_strong };

        let mut zone = col()
            .key(format!("{}:zone", self.key))
            .role(Role::Button)
            .pressed_scale(crate::look::PRESS_SCALE)
            .label(self.title.clone())
            .w_full()
            .align(Align::Center)
            .gap(8.0)
            .pad_xy(16.0, 20.0)
            .radius(t.radii.medium)
            .fill(zone_fill)
            .hover_fill(if self.disabled {
                zone_fill
            } else {
                hover_surface(t, zone_fill)
            })
            .border(1.0, zone_border)
            .hover_border(if self.disabled { zone_border } else { c.accent })
            .animate(quick(t))
            .child(
                el().size(36.0, 36.0)
                    .radius(18.0)
                    .center()
                    .fill(c.raised)
                    .border(1.0, c.line)
                    .child(
                        icon(Builtin::Folder)
                            .size(16.0)
                            .color(if self.active { c.accent } else { c.text_strong })
                            .el(),
                    ),
            )
            .child(
                col()
                    .align(Align::Center)
                    .gap(2.0)
                    .child(
                        text(self.title)
                            .font_size(t.text.sm.size)
                            .weight(t.text.weight.medium)
                            .color(c.text_strong),
                    )
                    .child(
                        text(self.hint)
                            .font_size(t.text.xs.size)
                            .color(c.text_muted),
                    ),
            )
            .child(
                row()
                    .pad_xy(10.0, 5.0)
                    .radius(t.radii.small)
                    .fill(c.raised)
                    .border(1.0, c.line)
                    .child(
                        text(self.browse_label)
                            .font_size(t.text.xs.size)
                            .weight(t.text.weight.medium)
                            .color(c.text_strong),
                    ),
            );

        if !self.disabled {
            zone = zone.pressed_scale(crate::look::PRESS_SCALE_CARD);
            if let Some(cb) = self.on_browse {
                zone = zone.on_press_with(move |s, a| cb(s, a));
            }
        }
        let zone = pressable(t, zone, self.disabled).focus_ring(Color::TRANSPARENT);

        let mut root = col().key(self.key.clone()).w_full().gap(8.0).child(zone);
        if !self.files.is_empty() {
            let mut list = col().w_full().gap(6.0);
            for (i, file) in self.files.into_iter().enumerate() {
                let kind = FileKind::of(&file.name);
                let done = file.progress.is_some_and(|p| p >= 0.999);
                let mut header = row()
                    .w_full()
                    .align(Align::Center)
                    .gap(8.0)
                    .child(icon(kind.icon(false)).size(15.0).color(c.text_strong).el())
                    .child(
                        text(file.name.clone())
                            .grow(1.0)
                            .font_size(t.text.sm.size)
                            .weight(t.text.weight.medium)
                            .color(c.text_strong)
                            .max_lines(1),
                    )
                    .child(
                        text(file.size)
                            .shrink(0.0)
                            .font_size(t.text.xs.size)
                            .family(Family::Mono)
                            .color(c.text_muted),
                    );
                if done {
                    header = header.child(
                        icon(Builtin::CircleCheck)
                            .size(14.0)
                            .color(c.success)
                            .el()
                            .shrink(0.0),
                    );
                }
                if !self.disabled
                    && let Some(ref on_remove) = self.on_remove
                {
                    let f = Rc::clone(on_remove);
                    header = header.child(
                        pressable(
                            t,
                            el().key(format!("{}:rm:{i}", self.key))
                                .role(Role::Button)
                                .label(format!("Remove {}", file.name))
                                .size(20.0, 20.0)
                                .shrink(0.0)
                                .center()
                                .radius(10.0)
                                .fill(Color::TRANSPARENT)
                                .hover_fill(hover(t))
                                .pressed_fill(held(t))
                                .pressed_scale(crate::look::PRESS_SCALE_COMPACT)
                                .animate(snappy(t))
                                .child(icon(Builtin::Close).size(11.0).color(c.text_muted).el())
                                .on_press_with(move |s, a| f(s, a, i)),
                            false,
                        )
                        .focus_ring(Color::TRANSPARENT),
                    );
                }

                let mut card = col()
                    .w_full()
                    .gap(6.0)
                    .pad_xy(10.0, 8.0)
                    .radius(t.radii.small)
                    .fill(c.raised)
                    .border(1.0, c.line)
                    .child(header);

                if let Some(p) = file.progress
                    && p < 0.999
                {
                    let mut track = row().w_full().h(4.0).radius(2.0).fill(c.sunken).clip();
                    if p > 0.0 {
                        track = track.child(
                            el().w(0.0)
                                .grow(p)
                                .h_full()
                                .radius(2.0)
                                .fill(c.accent)
                                .animate(gentle(t)),
                        );
                    }
                    if p < 1.0 {
                        track = track.child(el().w(0.0).grow(1.0 - p).h_full());
                    }
                    card = card.child(track);
                }
                list = list.child(card);
            }
            root = root.child(list);
        }
        root
    }
}
