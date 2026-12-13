//! Rich file [`AttachmentCard`] displaying a file's icon or thumbnail preview, formatted size,
//! upload progress, error state, and preview/retry/remove actions.
//!
//! Reuses [`FileKind`] for extension-to-icon mapping and converts directly from
//! [`Attachment`](crate::Attachment) via [`From<&Attachment>`].

use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Cx, El, Family, ImageFit, Key, Picture, Role, col, el, icon, image, row,
    text,
};

use crate::button::{ButtonSize, ButtonVariant, IconButton};
use crate::card::{CardStyle, card_frame};
use crate::choice::Tone;
use crate::composer::Attachment;
use crate::file_kind::FileKind;
use crate::look::{Action, tone_ink};
use crate::progress::ProgressBar;
use crate::typography::{Text, TextInk, TypeSize, TypeWeight};

/// Transfer or validation state of an [`AttachmentCard`].
#[derive(Clone, Debug, Default, PartialEq)]
pub enum AttachmentState {
    /// Attached and ready to send or inspect.
    #[default]
    Ready,
    /// Upload in progress (`0.0..=1.0`, clamped and sanitized if non-finite).
    Uploading(f32),
    /// Upload or validation failed with a caller-supplied error message.
    Error(String),
}

/// Caller-supplied words and byte-size formatter for [`AttachmentCard`] (the kit holds no
/// English strings or unit suffixes of its own).
#[derive(Clone)]
pub struct AttachmentCardLabels {
    /// Accessible name and tooltip for the remove button.
    pub remove: String,
    /// Accessible name and tooltip for the preview button.
    pub preview: String,
    /// Accessible name and tooltip for the retry button shown in [`AttachmentState::Error`].
    pub retry: String,
    /// Accessible label for the upload progress bar.
    pub uploading: String,
    /// Formats a byte count into a human-readable size string in the caller's locale and units.
    pub format_size: Rc<dyn Fn(u64) -> String>,
}

impl Default for AttachmentCardLabels {
    /// Empty labels and a plain numeric byte formatter.
    fn default() -> AttachmentCardLabels {
        AttachmentCardLabels {
            remove: String::new(),
            preview: String::new(),
            retry: String::new(),
            uploading: String::new(),
            format_size: Rc::new(|b| b.to_string()),
        }
    }
}

impl AttachmentCardLabels {
    /// Builds a byte-size formatter using caller-supplied unit labels (for example `"B"`, `"KB"`,
    /// `"MB"`, `"GB"`).
    pub fn with_units(
        mut self,
        bytes_unit: impl Into<String>,
        kib_unit: impl Into<String>,
        mib_unit: impl Into<String>,
        gib_unit: impl Into<String>,
    ) -> Self {
        let u_b = bytes_unit.into();
        let u_k = kib_unit.into();
        let u_m = mib_unit.into();
        let u_g = gib_unit.into();
        self.format_size = Rc::new(move |n| format_bytes_with_units(n, &u_b, &u_k, &u_m, &u_g));
        self
    }
}

/// Formats `bytes` using caller-supplied unit suffixes (`1024`-based binary thresholds).
pub fn format_bytes_with_units(
    bytes: u64,
    bytes_unit: &str,
    kib_unit: &str,
    mib_unit: &str,
    gib_unit: &str,
) -> String {
    const KIB: f64 = 1024.0;
    const MIB: f64 = 1024.0 * 1024.0;
    const GIB: f64 = 1024.0 * 1024.0 * 1024.0;
    let b = bytes as f64;
    if bytes < 1024 {
        format!("{bytes} {bytes_unit}")
    } else if b < MIB {
        format!("{:.1} {kib_unit}", b / KIB)
    } else if b < GIB {
        format!("{:.1} {mib_unit}", b / MIB)
    } else {
        format!("{:.2} {gib_unit}", b / GIB)
    }
}

/// Rich file attachment card showing a file-kind icon or thumbnail preview, filename, formatted
/// size or metadata, upload progress bar, error message, and preview/retry/remove actions.
pub struct AttachmentCard<S> {
    key: Key,
    name: String,
    kind: FileKind,
    bytes: Option<u64>,
    size_text: Option<String>,
    meta: Option<String>,
    thumbnail: Option<Picture>,
    state: AttachmentState,
    labels: AttachmentCardLabels,
    compact: bool,
    on_preview: Option<Action<S>>,
    on_remove: Option<Action<S>>,
    on_retry: Option<Action<S>>,
}

impl<S: 'static> From<&Attachment> for AttachmentCard<S> {
    fn from(attachment: &Attachment) -> AttachmentCard<S> {
        let kind = FileKind::of(&attachment.name);
        AttachmentCard {
            key: Key::from(format!("att:{}", attachment.id)),
            name: attachment.name.clone(),
            kind,
            bytes: None,
            size_text: None,
            meta: None,
            thumbnail: None,
            state: AttachmentState::Ready,
            labels: AttachmentCardLabels::default(),
            compact: false,
            on_preview: None,
            on_remove: None,
            on_retry: None,
        }
    }
}

impl<S: 'static> AttachmentCard<S> {
    /// Creates an attachment card for `name`, inferring [`FileKind`] from its extension.
    pub fn new(
        key: impl Into<Key>,
        name: impl Into<String>,
        labels: AttachmentCardLabels,
    ) -> AttachmentCard<S> {
        let name = name.into();
        let kind = FileKind::of(&name);
        AttachmentCard {
            key: key.into(),
            name,
            kind,
            bytes: None,
            size_text: None,
            meta: None,
            thumbnail: None,
            state: AttachmentState::Ready,
            labels,
            compact: false,
            on_preview: None,
            on_remove: None,
            on_retry: None,
        }
    }

    /// Creates an attachment card from a composer [`Attachment`] with explicit `key` and `labels`.
    pub fn from_attachment(
        key: impl Into<Key>,
        attachment: &Attachment,
        labels: AttachmentCardLabels,
    ) -> AttachmentCard<S> {
        AttachmentCard::from(attachment).key(key).labels(labels)
    }

    /// Overrides the element key.
    pub fn key(mut self, key: impl Into<Key>) -> Self {
        self.key = key.into();
        self
    }

    /// Replaces the card's labels and byte-size formatter.
    pub fn labels(mut self, labels: AttachmentCardLabels) -> Self {
        self.labels = labels;
        self
    }

    /// Overrides the inferred [`FileKind`].
    pub fn kind(mut self, kind: FileKind) -> Self {
        self.kind = kind;
        self
    }

    /// Sets the raw file size in bytes (formatted through `labels.format_size` unless
    /// [`Self::size_text`] is provided).
    pub fn bytes(mut self, bytes: u64) -> Self {
        self.bytes = Some(bytes);
        self
    }

    /// Sets a pre-formatted size string displayed beside optional metadata.
    pub fn size_text(mut self, words: impl Into<String>) -> Self {
        self.size_text = Some(words.into());
        self
    }

    /// Sets optional secondary metadata (for example MIME type or line count).
    pub fn meta(mut self, words: impl Into<String>) -> Self {
        self.meta = Some(words.into());
        self
    }

    /// Displays a raster/vector [`Picture`] thumbnail in place of the file-kind icon.
    pub fn thumbnail(mut self, picture: Picture) -> Self {
        self.thumbnail = Some(picture);
        self
    }

    /// Sets the attachment's transfer or error state.
    pub fn state(mut self, state: AttachmentState) -> Self {
        self.state = state;
        self
    }

    /// Renders a tighter horizontal layout when `true`.
    pub fn compact(mut self, on: bool) -> Self {
        self.compact = on;
        self
    }

    /// Adds a preview action button calling `f`.
    pub fn on_preview(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_preview = Some(Rc::new(f));
        self
    }

    /// Adds a remove action button calling `f`.
    pub fn on_remove(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_remove = Some(Rc::new(f));
        self
    }

    /// Adds a retry action button (shown when in [`AttachmentState::Error`]) calling `f`.
    pub fn on_retry(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_retry = Some(Rc::new(f));
        self
    }

    /// Builds the attachment card element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key_str = self.key.as_str().to_string();
        let is_error = matches!(self.state, AttachmentState::Error(_));
        let style = if is_error {
            CardStyle::Tone(Tone::Danger)
        } else {
            CardStyle::Panel
        };

        let thumb_size = if self.compact { 28.0 } else { 36.0 };
        let leading = if let Some(pic) = self.thumbnail {
            el().size(thumb_size, thumb_size)
                .shrink(0.0)
                .radius(t.radii.small)
                .fill(c.sunken)
                .clip()
                .child(image(&pic).fit(ImageFit::Cover).w_full().h_full())
        } else {
            let glyph_color = if is_error {
                tone_ink(t, Tone::Danger)
            } else {
                c.text_muted
            };
            row()
                .size(thumb_size, thumb_size)
                .shrink(0.0)
                .center()
                .radius(t.radii.small)
                .fill(c.sunken)
                .child(
                    icon(self.kind.icon(false))
                        .size(if self.compact { 15.0 } else { 18.0 })
                        .color(glyph_color)
                        .el(),
                )
        };

        let formatted_size = self
            .size_text
            .or_else(|| self.bytes.map(|b| (self.labels.format_size)(b)));

        let subtitle = match &self.state {
            AttachmentState::Error(err) => Some((err.clone(), true)),
            AttachmentState::Ready | AttachmentState::Uploading(_) => {
                match (formatted_size, self.meta) {
                    (Some(sz), Some(meta)) => Some((format!("{sz} · {meta}"), false)),
                    (Some(sz), None) => Some((sz, false)),
                    (None, Some(meta)) => Some((meta, false)),
                    (None, None) => None,
                }
            }
        };

        let mut info = col().grow(1.0).min_w(0.0).gap(t.spacing.s1 * 0.5).child(
            Text::new(self.name.clone())
                .size(if self.compact {
                    TypeSize::Xs
                } else {
                    TypeSize::Sm
                })
                .weight(TypeWeight::Medium)
                .ink(TextInk::Strong)
                .wrap(false)
                .build(cx),
        );

        if let Some((sub, err)) = subtitle {
            let mut sub_el = Text::new(sub).size(TypeSize::Xs).wrap(false);
            sub_el = if err {
                sub_el.tone(Tone::Danger)
            } else {
                sub_el.ink(TextInk::Muted)
            };
            info = info.child(sub_el.build(cx));
        }

        if let AttachmentState::Uploading(progress) = self.state {
            let clamped = if progress.is_finite() {
                progress.clamp(0.0, 1.0)
            } else {
                0.0
            };
            let pct = (clamped * 100.0).round();
            info = info.child(
                row()
                    .w_full()
                    .align(Align::Center)
                    .gap(t.spacing.s2)
                    .child(
                        el().grow(1.0).child(
                            ProgressBar::new(
                                format!("{key_str}:progress"),
                                self.labels.uploading.clone(),
                            )
                            .value(Some(f64::from(clamped)))
                            .tone(Tone::Accent)
                            .build(cx),
                        ),
                    )
                    .child(
                        text(format!("{pct:.0}%"))
                            .family(Family::Mono)
                            .tabular_nums()
                            .font_size(t.text.xs.size)
                            .color(c.text_muted),
                    ),
            );
        }

        let mut actions = row()
            .align(Align::Center)
            .gap(t.spacing.s1 * 0.5)
            .shrink(0.0);
        if let Some(cb) = self.on_preview {
            let mut btn = IconButton::new(
                format!("{key_str}:preview"),
                self.labels.preview.clone(),
                Builtin::Eye,
            )
            .variant(ButtonVariant::Ghost)
            .size(ButtonSize::XSmall)
            .on_press(move |s, a| cb(s, a))
            .build(cx);
            if !self.labels.preview.is_empty() {
                btn = btn.tooltip(self.labels.preview.clone());
            }
            actions = actions.child(btn);
        }
        if is_error && let Some(cb) = self.on_retry {
            let mut btn = IconButton::new(
                format!("{key_str}:retry"),
                self.labels.retry.clone(),
                Builtin::Refresh,
            )
            .variant(ButtonVariant::Ghost)
            .size(ButtonSize::XSmall)
            .tone(Tone::Danger)
            .on_press(move |s, a| cb(s, a))
            .build(cx);
            if !self.labels.retry.is_empty() {
                btn = btn.tooltip(self.labels.retry.clone());
            }
            actions = actions.child(btn);
        }
        if let Some(cb) = self.on_remove {
            let mut btn = IconButton::new(
                format!("{key_str}:remove"),
                self.labels.remove.clone(),
                Builtin::Close,
            )
            .variant(ButtonVariant::Ghost)
            .size(ButtonSize::XSmall)
            .on_press(move |s, a| cb(s, a))
            .build(cx);
            if !self.labels.remove.is_empty() {
                btn = btn.tooltip(self.labels.remove.clone());
            }
            actions = actions.child(btn);
        }

        let pad_x = if self.compact {
            t.spacing.s2
        } else {
            t.spacing.s3
        };
        let pad_y = if self.compact {
            t.spacing.s1
        } else {
            t.spacing.s2
        };

        card_frame(
            t,
            style,
            row()
                .w_full()
                .align(Align::Center)
                .gap(t.spacing.s3)
                .pad_xy(pad_x, pad_y)
                .child(leading)
                .child(info)
                .child(actions),
        )
        .key(self.key)
        .role(Role::Group)
        .label(self.name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_bytes_with_caller_units() {
        assert_eq!(format_bytes_with_units(512, "B", "KB", "MB", "GB"), "512 B");
        assert_eq!(
            format_bytes_with_units(2048, "B", "KB", "MB", "GB"),
            "2.0 KB"
        );
        assert_eq!(
            format_bytes_with_units(3 * 1024 * 1024, "B", "KB", "MB", "GB"),
            "3.0 MB"
        );
        assert_eq!(
            format_bytes_with_units(2 * 1024 * 1024 * 1024, "B", "KB", "MB", "GB"),
            "2.00 GB"
        );
    }

    #[test]
    fn converts_from_composer_attachment() {
        let att = Attachment::new("f1", "architecture.rs");
        let card = AttachmentCard::<()>::from(&att);
        assert_eq!(card.name, "architecture.rs");
        assert_eq!(card.kind, FileKind::Code);
    }
}
