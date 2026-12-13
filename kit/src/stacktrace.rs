//! Structured stacktrace viewer: [`StacktraceView`], [`TraceFrame`], and [`StacktraceLabels`].
//!
//! Displays an error header and a keyboard-navigable list of stack frames with optional source
//! line preview, language badges, frame highlighting, and per-frame copy action.
//! Every user-visible word is supplied by the caller through [`StacktraceLabels`] or frame data.

use std::rc::Rc;

use weft::{Act, Align, Builtin, Color, Cx, El, Family, Key, Role, col, el, icon, row, text};

use crate::ai_ops::StackFrame;
use crate::button::{ButtonSize, IconButton};
use crate::card::{CardStyle, card_frame};
use crate::choice::Tone;
use crate::divider::Divider;
use crate::look::{
    Handler, Press, Pressing, held, hover, hover_selected, pressable, quick, selected_fill,
    tone_color, tone_ink, tone_tint,
};
use crate::tag::{Tag, TagSize};

/// One stack frame in a [`StacktraceView`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TraceFrame {
    /// Function or symbol name.
    pub symbol: String,
    /// Source file path.
    pub file: String,
    /// Optional 1-based line number.
    pub line: Option<u32>,
    /// Optional 1-based column number.
    pub column: Option<u32>,
    /// Optional language badge (e.g. `"rust"`, `"ts"`).
    pub language: Option<String>,
    /// Whether this frame belongs to user/application code rather than an external dependency.
    pub highlighted: bool,
    /// Optional source line excerpt revealed when the frame is selected.
    pub source_line: Option<String>,
}

impl TraceFrame {
    /// Creates a stack frame for `symbol` in `file`.
    pub fn new(symbol: impl Into<String>, file: impl Into<String>) -> TraceFrame {
        TraceFrame {
            symbol: symbol.into(),
            file: file.into(),
            line: None,
            column: None,
            language: None,
            highlighted: false,
            source_line: None,
        }
    }

    /// Sets the 1-based line number.
    pub fn line(mut self, line: u32) -> Self {
        self.line = Some(line);
        self
    }

    /// Sets the 1-based column number.
    pub fn column(mut self, column: u32) -> Self {
        self.column = Some(column);
        self
    }

    /// Attaches a language badge string.
    pub fn language(mut self, lang: impl Into<String>) -> Self {
        self.language = Some(lang.into());
        self
    }

    /// Marks the frame as an application/highlighted frame.
    pub fn highlighted(mut self, on: bool) -> Self {
        self.highlighted = on;
        self
    }

    /// Attaches an inline source line preview shown when this frame is selected.
    pub fn source_line(mut self, line: impl Into<String>) -> Self {
        self.source_line = Some(line.into());
        self
    }

    /// Formats `file`, `file:line`, or `file:line:column`.
    pub fn location(&self) -> String {
        match (self.line, self.column) {
            (Some(l), Some(col)) => format!("{}:{l}:{col}", self.file),
            (Some(l), None) => format!("{}:{l}", self.file),
            (None, _) => self.file.clone(),
        }
    }
}

impl From<StackFrame> for TraceFrame {
    fn from(frame: StackFrame) -> TraceFrame {
        let (file, line, column) = parse_location(&frame.location);
        TraceFrame {
            symbol: frame.symbol,
            file,
            line,
            column,
            language: None,
            highlighted: false,
            source_line: None,
        }
    }
}

/// Splits `"path:line:col"` or `"path:line"` from the right so Windows drive letters survive.
fn parse_location(loc: &str) -> (String, Option<u32>, Option<u32>) {
    if let Some((rest, last)) = loc.rsplit_once(':')
        && let Ok(n1) = last.parse::<u32>()
    {
        if let Some((file, mid)) = rest.rsplit_once(':')
            && let Ok(n0) = mid.parse::<u32>()
        {
            return (file.to_string(), Some(n0), Some(n1));
        }
        return (rest.to_string(), Some(n1), None);
    }
    (loc.to_string(), None, None)
}

/// Caller-supplied words for a [`StacktraceView`] (the kit carries no strings of its own).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StacktraceLabels {
    /// Accessible name for the stacktrace region.
    pub region: String,
    /// Optional heading above the frames list.
    pub frames_heading: String,
    /// Accessible label for the per-frame copy action.
    pub copy_frame: String,
    /// Label used when a frame has just been copied.
    pub copied: String,
    /// Optional badge label shown on highlighted application frames.
    pub app_frame: String,
}

/// Callback invoked when the user copies a frame: `(frame_index, formatted_text)`.
type CopyFrameHandler<S> = Rc<dyn Fn(&mut S, &mut Act, usize, String)>;

/// Structured error header and clickable/keyboard-navigable stack frames.
///
/// Keys emitted:
/// - `<key>` — root region
/// - `<key>:frame:<i>` — frame row button
/// - `<key>:copy:<i>` — per-frame copy button (when `on_copy_frame` is set)
pub struct StacktraceView<S> {
    key: Key,
    error_type: String,
    message: String,
    frames: Vec<TraceFrame>,
    labels: StacktraceLabels,
    selected: Option<usize>,
    copied_frame: Option<usize>,
    on_select_frame: Option<Handler<S, usize>>,
    on_copy_frame: Option<CopyFrameHandler<S>>,
}

impl<S: 'static> StacktraceView<S> {
    /// Creates a stacktrace view for `error_type`, `message`, `frames`, and `labels`.
    pub fn new(
        key: impl Into<Key>,
        error_type: impl Into<String>,
        message: impl Into<String>,
        frames: impl IntoIterator<Item = TraceFrame>,
        labels: StacktraceLabels,
    ) -> StacktraceView<S> {
        StacktraceView {
            key: key.into(),
            error_type: error_type.into(),
            message: message.into(),
            frames: frames.into_iter().collect(),
            labels,
            selected: None,
            copied_frame: None,
            on_select_frame: None,
            on_copy_frame: None,
        }
    }

    /// Sets the currently selected frame index.
    pub fn selected(mut self, index: Option<usize>) -> Self {
        self.selected = index;
        self
    }

    /// Marks frame `index` as recently copied (shows a check glyph on its copy button).
    pub fn copied_frame(mut self, index: Option<usize>) -> Self {
        self.copied_frame = index;
        self
    }

    /// Invoked with the frame index when a frame is clicked or activated via keyboard.
    pub fn on_select_frame(mut self, f: impl Fn(&mut S, &mut Act, usize) + 'static) -> Self {
        self.on_select_frame = Some(Rc::new(f));
        self
    }

    /// Invoked with `(frame_index, formatted_frame)` when a frame's copy button is pressed.
    pub fn on_copy_frame(mut self, f: impl Fn(&mut S, &mut Act, usize, String) + 'static) -> Self {
        self.on_copy_frame = Some(Rc::new(f));
        self
    }

    /// Builds the stacktrace view element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let k = self.key.as_str().to_owned();
        let count = self.frames.len();
        let region_label = if self.labels.region.is_empty() {
            self.error_type.clone()
        } else {
            self.labels.region.clone()
        };

        let header = col()
            .w_full()
            .pad(t.spacing.s3)
            .gap(t.spacing.s1)
            .fill(tone_tint(t, Tone::Danger))
            .child(
                row()
                    .w_full()
                    .align(Align::Center)
                    .gap(t.spacing.s2)
                    .child(
                        icon(Builtin::Bug)
                            .size(15.0)
                            .color(c.danger)
                            .el()
                            .shrink(0.0),
                    )
                    .child(
                        text(self.error_type.clone())
                            .family(Family::Mono)
                            .font_size(t.text.sm.size)
                            .weight(t.text.weight.semibold)
                            .color(tone_ink(t, Tone::Danger))
                            .grow(1.0)
                            .min_w(0.0)
                            .max_lines(1),
                    )
                    .child(
                        Tag::new(count.to_string())
                            .tone(Tone::Danger)
                            .size(TagSize::Small)
                            .build(cx),
                    ),
            )
            .child(
                text(self.message.clone())
                    .font_size(t.text.sm.size)
                    .color(c.text_strong),
            );

        let mut list_wrap = col().w_full().pad(t.spacing.s2).gap(t.spacing.s1);
        if !self.labels.frames_heading.is_empty() {
            list_wrap = list_wrap.child(
                text(self.labels.frames_heading.clone())
                    .font_size(t.text.xs.size)
                    .weight(t.text.weight.semibold)
                    .color(c.text_muted)
                    .pad_xy(t.spacing.s2, 2.0),
            );
        }

        let mut frame_list = col().role(Role::List).w_full().gap(t.spacing.s1 * 0.5);
        for (i, frame) in self.frames.into_iter().enumerate() {
            let is_sel = self.selected == Some(i);
            let is_copied = self.copied_frame == Some(i);
            let loc = frame.location();
            let frame_key = format!("{k}:frame:{i}");
            let copy_payload = format!("{} ({loc})", frame.symbol);

            let mut row_content = row()
                .w_full()
                .align(Align::Center)
                .gap(t.spacing.s2)
                .child(
                    el().w(3.0)
                        .h(t.text.sm.line)
                        .radius(t.radii.pill)
                        .shrink(0.0)
                        .fill(if is_sel {
                            c.accent
                        } else if frame.highlighted {
                            tone_color(t, Tone::Danger).with_alpha(0.75)
                        } else {
                            Color::TRANSPARENT
                        }),
                )
                .child(
                    text(format!("#{i}"))
                        .family(Family::Mono)
                        .font_size(t.text.xs.size)
                        .color(c.text_muted)
                        .w(t.spacing.s5)
                        .shrink(0.0)
                        .wrap(false),
                )
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(t.spacing.s1 * 0.25)
                        .child(
                            text(frame.symbol.clone())
                                .family(Family::Mono)
                                .font_size(t.text.xs.size)
                                .weight(if frame.highlighted || is_sel {
                                    t.text.weight.semibold
                                } else {
                                    t.text.weight.regular
                                })
                                .color(if frame.highlighted || is_sel {
                                    c.text_strong
                                } else {
                                    c.text_muted
                                })
                                .max_lines(1),
                        )
                        .child(
                            text(loc.clone())
                                .family(Family::Mono)
                                .font_size(t.text.xs.size)
                                .color(if is_sel { c.accent } else { c.text_muted })
                                .max_lines(1),
                        ),
                );

            if frame.highlighted && !self.labels.app_frame.is_empty() {
                row_content = row_content.child(
                    Tag::new(self.labels.app_frame.clone())
                        .tone(Tone::Accent)
                        .size(TagSize::Small)
                        .build(cx),
                );
            }
            if let Some(lang) = &frame.language {
                row_content = row_content.child(
                    Tag::new(lang.clone())
                        .tone(Tone::Neutral)
                        .size(TagSize::Small)
                        .build(cx),
                );
            }

            let k_nav = k.clone();
            let mut item_btn = row()
                .key(frame_key.clone())
                .role(Role::Button)
                .label(copy_payload.clone())
                .selected(is_sel)
                .grow(1.0)
                .min_w(0.0)
                .pad_xy(t.spacing.s2, 5.0)
                .radius(t.radii.small)
                .fill(if is_sel {
                    selected_fill(t)
                } else {
                    Color::TRANSPARENT
                })
                .hover_fill(if is_sel { hover_selected(t) } else { hover(t) })
                .pressed_fill(held(t))
                .press(t, Press::Card)
                .animate(quick(t))
                .on_key_with(move |_s, a, ev| {
                    let target = match ev.key.as_str() {
                        "ArrowDown" => Some((i + 1).min(count.saturating_sub(1))),
                        "ArrowUp" => Some(i.saturating_sub(1)),
                        "Home" => Some(0),
                        "End" => Some(count.saturating_sub(1)),
                        _ => None,
                    };
                    if let Some(next) = target
                        && next != i
                    {
                        a.focus(format!("{k_nav}:frame:{next}"));
                        return true;
                    }
                    false
                })
                .child(row_content);
            if let Some(cb) = &self.on_select_frame {
                let f = Rc::clone(cb);
                item_btn = item_btn.on_press_with(move |s, a| f(s, a, i));
            }

            let mut line_row = row()
                .role(Role::ListItem)
                .w_full()
                .align(Align::Center)
                .gap(t.spacing.s1)
                .child(pressable(t, item_btn, false));

            if let Some(cb) = &self.on_copy_frame {
                let f = Rc::clone(cb);
                let payload = copy_payload.clone();
                let copy_label = if is_copied && !self.labels.copied.is_empty() {
                    self.labels.copied.clone()
                } else {
                    self.labels.copy_frame.clone()
                };
                line_row = line_row.child(
                    IconButton::new(
                        format!("{k}:copy:{i}"),
                        copy_label,
                        if is_copied {
                            Builtin::Check
                        } else {
                            Builtin::Copy
                        },
                    )
                    .size(ButtonSize::XSmall)
                    .tone(if is_copied {
                        Tone::Success
                    } else {
                        Tone::Neutral
                    })
                    .on_press(move |s, a| {
                        a.copy(payload.clone());
                        f(s, a, i, payload.clone());
                    })
                    .build(cx),
                );
            }

            let mut item_col = col().w_full().gap(t.spacing.s1 * 0.5).child(line_row);
            if is_sel && let Some(src) = &frame.source_line {
                item_col = item_col.child(
                    row()
                        .key(format!("{k}:src:{i}"))
                        .w_full()
                        .pad_xy(t.spacing.s3, t.spacing.s2)
                        .fill(c.sunken)
                        .radius(t.radii.small)
                        .border(1.0, c.line)
                        .child(
                            text(src.clone())
                                .family(Family::Mono)
                                .font_size(t.text.xs.size)
                                .color(c.text_strong),
                        ),
                );
            }
            frame_list = frame_list.child(item_col);
        }

        list_wrap = list_wrap.child(frame_list);

        card_frame(t, CardStyle::Panel, col())
            .key(self.key)
            .role(Role::Region)
            .label(region_label)
            .w_full()
            .clip()
            .border(
                1.0,
                tone_color(t, Tone::Danger).with_alpha(if t.scheme.is_dark() {
                    0.45
                } else {
                    0.35
                }),
            )
            .child(header)
            .child(Divider::horizontal().build(cx))
            .child(list_wrap)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trace_frame_converts_from_stack_frame() {
        let f1 = TraceFrame::from(StackFrame::new("foo::bar", "src/lib.rs:42"));
        assert_eq!(f1.symbol, "foo::bar");
        assert_eq!(f1.file, "src/lib.rs");
        assert_eq!(f1.line, Some(42));
        assert_eq!(f1.column, None);
        assert_eq!(f1.location(), "src/lib.rs:42");

        let f2 = TraceFrame::from(StackFrame::new("baz", "C:\\app\\main.rs:120:9"));
        assert_eq!(f2.file, "C:\\app\\main.rs");
        assert_eq!(f2.line, Some(120));
        assert_eq!(f2.column, Some(9));
        assert_eq!(f2.location(), "C:\\app\\main.rs:120:9");

        let f3 = TraceFrame::from(StackFrame::new("native", "<unknown>"));
        assert_eq!(f3.file, "<unknown>");
        assert_eq!(f3.line, None);
        assert_eq!(f3.column, None);
    }
}
