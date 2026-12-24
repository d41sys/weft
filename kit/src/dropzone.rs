//! Modern file upload [`FileDropzone`] and [`UploadFile`] queue with progress bars and file icons.

use std::path::PathBuf;
use std::rc::Rc;

use weft::{Act, Align, Builtin, Cx, DropPhase, El, Family, Key, Role, col, el, icon, row, text};

use crate::button::{ButtonSize, IconButton};
use crate::card::{CardStyle, card_frame};
use crate::choice::Tone;
use crate::file_kind::FileKind;
use crate::look::{
    Action, Handler, Press, Pressing, collapse_exit, control_border, control_border_hover,
    hover_surface, mark_enter, pressable, quick, reveal_slip, slip_spring,
};
use crate::progress::ProgressBar;

type DragHandler<S> = Rc<dyn Fn(&mut S, bool)>;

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

/// The words a [`FileDropzone`] says, which the app gives (the kit has none of its own).
#[derive(Clone)]
pub struct FileDropzoneLabels {
    /// The headline, and the zone's name for tools ("Drop files to upload").
    pub title: String,
    /// The caption under it ("PNG, PDF or ZIP · up to 25 MB").
    pub hint: String,
    /// The browse button ("Browse files").
    pub browse: String,
    /// The name of the button that removes a file, for its file name ("Remove report.pdf").
    pub remove: Rc<dyn Fn(&str) -> String>,
    /// The name of a file's progress bar, for its file name ("Uploading report.pdf").
    pub uploading: Rc<dyn Fn(&str) -> String>,
}

impl Default for FileDropzoneLabels {
    /// No words; a file's controls are named by the file name alone.
    fn default() -> FileDropzoneLabels {
        FileDropzoneLabels {
            title: String::new(),
            hint: String::new(),
            browse: String::new(),
            remove: Rc::new(str::to_string),
            uploading: Rc::new(str::to_string),
        }
    }
}

/// A file drop & browse zone with clean bordered target, accepted-types caption, and an optional
/// attached file queue showing per-file progress and remove buttons. Files dragged from other
/// programs go to [`FileDropzone::on_drop`]; [`FileDropzone::on_drag`] hears them come over the
/// zone and leave it, for the app to keep and give back to [`FileDropzone::active`].
pub struct FileDropzone<S> {
    key: Key,
    labels: FileDropzoneLabels,
    active: bool,
    disabled: bool,
    files: Vec<UploadFile>,
    on_browse: Option<Action<S>>,
    on_remove: Option<Handler<S, usize>>,
    on_drag: Option<DragHandler<S>>,
    on_drop: Option<Handler<S, Vec<PathBuf>>>,
}

impl<S: 'static> FileDropzone<S> {
    /// Creates a file dropzone with `key`, saying `labels`.
    pub fn new(key: impl Into<Key>, labels: FileDropzoneLabels) -> FileDropzone<S> {
        FileDropzone {
            key: key.into(),
            labels,
            active: false,
            disabled: false,
            files: Vec::new(),
            on_browse: None,
            on_remove: None,
            on_drag: None,
            on_drop: None,
        }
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

    /// Hears `true` when files dragged from another program come over the zone, and `false`
    /// when they leave it or are dropped: what to give [`FileDropzone::active`].
    pub fn on_drag(mut self, f: impl Fn(&mut S, bool) + 'static) -> Self {
        self.on_drag = Some(Rc::new(f));
        self
    }

    /// Hears the files dropped on the zone. Nothing is opened or read.
    pub fn on_drop(mut self, f: impl Fn(&mut S, &mut Act, Vec<PathBuf>) + 'static) -> Self {
        self.on_drop = Some(Rc::new(f));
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
        let zone_border = if self.active {
            c.accent
        } else {
            control_border(t)
        };

        let mut zone = col()
            .key(format!("{}:zone", self.key))
            .role(Role::Button)
            .press(t, Press::Standard)
            .label(self.labels.title.clone())
            .w_full()
            .align(Align::Center)
            .gap(t.spacing.s2)
            .pad_xy(t.spacing.s4, 20.0)
            .radius(t.radii.medium)
            .fill(zone_fill)
            .hover_fill(if self.disabled {
                zone_fill
            } else {
                hover_surface(t, zone_fill)
            })
            .border(1.0, zone_border)
            .scale(if self.active { 1.01 } else { 1.0 })
            .hover_border(if self.disabled || self.active {
                zone_border
            } else {
                control_border_hover(t)
            })
            .animate(quick(t))
            .child(
                el().size(36.0, 36.0)
                    .radius(t.radii.pill)
                    .center()
                    .fill(c.raised)
                    .border(1.0, c.line)
                    // It lifts to meet what is being dragged over the zone.
                    .translate(0.0, if self.active { -3.0 } else { 0.0 })
                    .animate(slip_spring())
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
                        text(self.labels.title)
                            .font_size(t.text.sm.size)
                            .weight(t.text.weight.medium)
                            .color(c.text_strong),
                    )
                    .child(
                        text(self.labels.hint)
                            .font_size(t.text.xs.size)
                            .color(c.text_muted),
                    ),
            )
            .child(
                card_frame(t, CardStyle::Panel, row())
                    .pad_xy(10.0, 5.0)
                    .child(
                        text(self.labels.browse)
                            .font_size(t.text.xs.size)
                            .weight(t.text.weight.medium)
                            .color(c.text_strong),
                    ),
            );

        if !self.disabled {
            zone = zone.press(t, Press::Card);
            if let Some(cb) = self.on_browse {
                zone = zone.on_press_with(move |s, a| cb(s, a));
            }
            if self.on_drag.is_some() || self.on_drop.is_some() {
                let (drag, drop) = (self.on_drag, self.on_drop);
                zone = zone.on_drop_with(move |s, a, ev| {
                    if let Some(f) = &drag {
                        f(s, ev.phase == DropPhase::Enter);
                    }
                    if ev.phase == DropPhase::Drop
                        && !ev.paths.is_empty()
                        && let Some(f) = &drop
                    {
                        f(s, a, ev.paths.clone());
                    }
                });
            }
        }
        let zone = pressable(t, zone, self.disabled);

        let mut root = col()
            .key(self.key.clone())
            .w_full()
            .gap(t.spacing.s2)
            .child(zone);
        if !self.files.is_empty() {
            let mut list = col().w_full().gap(6.0);
            let mut seen: Vec<String> = Vec::with_capacity(self.files.len());
            for (i, file) in self.files.into_iter().enumerate() {
                let again = seen.iter().filter(|n| **n == file.name).count();
                seen.push(file.name.clone());
                let file_key = format!("{}:file:{again}:{}", self.key, file.name);
                let kind = FileKind::of(&file.name);
                let done = file.progress.is_some_and(|p| p >= 0.999);
                let mut header = row()
                    .w_full()
                    .align(Align::Center)
                    .gap(t.spacing.s2)
                    .child(icon(kind.icon(false)).size(15.0).color(c.text_strong).el())
                    .child(
                        text(file.name.clone())
                            .grow(1.0)
                            .font_size(t.text.sm.size)
                            .weight(t.text.weight.medium)
                            .color(c.text_strong)
                            .max_lines(1)
                            .tooltip_when_cut(),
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
                            .key(format!("{file_key}:done"))
                            .shrink(0.0)
                            .enter(mark_enter()),
                    );
                }
                if !self.disabled
                    && let Some(ref on_remove) = self.on_remove
                {
                    let f = Rc::clone(on_remove);
                    header = header.child(
                        IconButton::new(
                            format!("{}:rm:{i}", self.key),
                            (self.labels.remove)(&file.name),
                            Builtin::Close,
                        )
                        .size(ButtonSize::XSmall)
                        .tone(Tone::Neutral)
                        .on_press(move |s, a| f(s, a, i))
                        .build(cx)
                        // As far from the card's end as from its top.
                        .margin_end(t.spacing.s2 - t.spacing.s3),
                    );
                }

                let mut card = card_frame(t, CardStyle::Panel, col())
                    .key(file_key)
                    .animate(quick(t))
                    .enter(reveal_slip(-4.0))
                    .exit(collapse_exit(t))
                    .w_full()
                    .gap(6.0)
                    .pad_xy(t.spacing.s3, t.spacing.s2)
                    .child(header);

                if let Some(p) = file.progress
                    && p < 0.999
                {
                    card = card.child(
                        ProgressBar::new(
                            format!("{}:progress:{i}", self.key),
                            (self.labels.uploading)(&file.name),
                        )
                        .value(Some(f64::from(p)))
                        .build(cx)
                        .w_full(),
                    );
                }
                list = list.child(card);
            }
            root = root.child(list);
        }
        root
    }
}
