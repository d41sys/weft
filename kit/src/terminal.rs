//! Interactive command-line [`Terminal`] console (inspired by PrimeReact `Terminal` & Warp):
//! displays a scrollable command/output transcript with semantic tones, live `$` prompt input,
//! Enter command submission, and `ArrowUp` / `ArrowDown` command history recall.

use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Color, Cx, El, Family, Key, KeyEvent, Role, col, el, icon, row, text,
    text_field,
};

use crate::choice::Tone;
use crate::look::{Handler, tone_color};

/// One entry in a [`TerminalModel`] transcript.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TerminalLine {
    /// Whether this line is a user-entered command (`true`) or program output (`false`).
    pub is_command: bool,
    /// Line text content.
    pub text: String,
    /// Semantic output tone (ignored for command lines).
    pub tone: Tone,
}

impl TerminalLine {
    /// Creates a command echo line (`$ <cmd>`).
    pub fn command(cmd: impl Into<String>) -> TerminalLine {
        TerminalLine {
            is_command: true,
            text: cmd.into(),
            tone: Tone::Neutral,
        }
    }

    /// Creates a neutral output line.
    pub fn output(text: impl Into<String>) -> TerminalLine {
        TerminalLine {
            is_command: false,
            text: text.into(),
            tone: Tone::Neutral,
        }
    }

    /// Creates a toned output line (e.g. `Tone::Success` or `Tone::Danger`).
    pub fn toned(tone: Tone, text: impl Into<String>) -> TerminalLine {
        TerminalLine {
            is_command: false,
            text: text.into(),
            tone,
        }
    }
}

/// Persistent transcript, draft input, and command history for [`Terminal`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TerminalModel {
    lines: Vec<TerminalLine>,
    history: Vec<String>,
    history_cursor: Option<usize>,
    input: String,
}

impl TerminalModel {
    /// Creates an empty terminal model.
    pub fn new() -> TerminalModel {
        TerminalModel::default()
    }

    /// Seeds the transcript with initial lines.
    pub fn with_lines(lines: impl IntoIterator<Item = TerminalLine>) -> TerminalModel {
        TerminalModel {
            lines: lines.into_iter().collect(),
            history: Vec::new(),
            history_cursor: None,
            input: String::new(),
        }
    }

    /// All transcript lines in chronological order.
    pub fn lines(&self) -> &[TerminalLine] {
        &self.lines
    }

    /// Current live prompt input text.
    pub fn input(&self) -> &str {
        &self.input
    }

    /// Updates the live prompt input string.
    pub fn set_input(&mut self, next: impl Into<String>) {
        self.input = next.into();
        self.history_cursor = None;
    }

    /// Appends an output line to the transcript.
    pub fn push(&mut self, line: TerminalLine) {
        self.lines.push(line);
    }

    /// Clears all transcript lines (command history is preserved).
    pub fn clear(&mut self) {
        self.lines.clear();
    }

    /// Submits the current input, recording it in history & transcript, and returns the trimmed
    /// command if non-empty.
    pub fn submit(&mut self) -> Option<String> {
        let cmd = self.input.trim().to_string();
        self.input.clear();
        self.history_cursor = None;
        if cmd.is_empty() {
            return None;
        }
        self.history.push(cmd.clone());
        self.lines.push(TerminalLine::command(cmd.clone()));
        Some(cmd)
    }

    /// Steps backward (`ArrowUp`) through command history.
    pub fn history_prev(&mut self) {
        if self.history.is_empty() {
            return;
        }
        let next = match self.history_cursor {
            None => self.history.len() - 1,
            Some(i) => i.saturating_sub(1),
        };
        self.history_cursor = Some(next);
        self.input = self.history[next].clone();
    }

    /// Steps forward (`ArrowDown`) through command history.
    pub fn history_next(&mut self) {
        let Some(i) = self.history_cursor else {
            return;
        };
        if i + 1 >= self.history.len() {
            self.history_cursor = None;
            self.input.clear();
        } else {
            let next = i + 1;
            self.history_cursor = Some(next);
            self.input = self.history[next].clone();
        }
    }
}

type TerminalGetter<S> = fn(&mut S) -> &mut TerminalModel;

/// Interactive monospace console with command history and tonal output transcript.
pub struct Terminal<S> {
    key: Key,
    title: String,
    prompt: String,
    placeholder: String,
    height: f32,
    model: Option<(TerminalModel, TerminalGetter<S>)>,
    on_command: Option<Handler<S, String>>,
}

impl<S: 'static> Terminal<S> {
    /// Creates an interactive terminal bound to `model`.
    pub fn new(
        key: impl Into<Key>,
        title: impl Into<String>,
        model: &TerminalModel,
        get: TerminalGetter<S>,
    ) -> Terminal<S> {
        Terminal {
            key: key.into(),
            title: title.into(),
            prompt: "weft $".to_string(),
            placeholder: "Type help, status, or clear…".to_string(),
            height: 200.0,
            model: Some((model.clone(), get)),
            on_command: None,
        }
    }

    /// Sets the prompt prefix (default `"weft $"`).
    pub fn prompt(mut self, prefix: impl Into<String>) -> Self {
        self.prompt = prefix.into();
        self
    }

    /// Sets the prompt input placeholder text.
    pub fn placeholder(mut self, words: impl Into<String>) -> Self {
        self.placeholder = words.into();
        self
    }

    /// Sets the scrollable console height in logical px (default `200.0`).
    pub fn height(mut self, px: f32) -> Self {
        self.height = px.max(100.0);
        self
    }

    /// Runs with the trimmed command string whenever the user presses `Enter`.
    pub fn on_command(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_command = Some(Rc::new(f));
        self
    }

    /// Builds the interactive terminal element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key_str = self.key.as_str().to_string();
        let input_key = format!("{key_str}:input");
        let focused = cx.focus_within(&key_str);
        let (m, get) = match self.model {
            Some((m, g)) => (m, Some(g)),
            None => (TerminalModel::default(), None),
        };

        let header = row()
            .w_full()
            .h(34.0)
            .pad_xy(t.spacing.s3, 0.0)
            .gap(8.0)
            .align(Align::Center)
            .fill(c.sunken)
            .child(
                icon(Builtin::SquareTerminal)
                    .size(13.0)
                    .color(c.text_muted)
                    .el(),
            )
            .child(
                text(self.title.clone())
                    .font_size(t.text.xs.size)
                    .weight(t.text.weight.semibold)
                    .color(c.text_strong)
                    .grow(1.0),
            )
            .child(
                text(format!("{} lines", m.lines.len()))
                    .family(Family::Mono)
                    .font_size(t.text.xs.size)
                    .color(c.text_muted),
            );

        let mut body = col()
            .w_full()
            .h(self.height)
            .scroll_y()
            .pad(t.spacing.s3)
            .gap(4.0);
        for line in &m.lines {
            if line.is_command {
                body = body.child(
                    row()
                        .w_full()
                        .gap(6.0)
                        .align(Align::Start)
                        .child(
                            text(self.prompt.clone())
                                .family(Family::Mono)
                                .font_size(t.text.xs.size)
                                .weight(t.text.weight.semibold)
                                .color(c.accent)
                                .shrink(0.0),
                        )
                        .child(
                            text(line.text.clone())
                                .family(Family::Mono)
                                .font_size(t.text.xs.size)
                                .color(c.text_strong),
                        ),
                );
            } else {
                let ink = if line.tone == Tone::Neutral {
                    c.text_muted
                } else {
                    tone_color(t, line.tone)
                };
                body = body.child(
                    text(line.text.clone())
                        .family(Family::Mono)
                        .font_size(t.text.xs.size)
                        .color(ink),
                );
            }
        }

        let mut field = text_field(input_key)
            .label("Terminal command")
            .value(&m.input)
            .placeholder(&self.placeholder)
            .family(Family::Mono)
            .font_size(t.text.xs.size)
            .color(c.text_strong)
            .focus_ring(Color::TRANSPARENT)
            .grow(1.0)
            .min_w(0.0);
        if let Some(get) = get {
            let on_cmd = self.on_command;
            field = field
                .on_change(move |s, _, v: &str| get(s).set_input(v))
                .on_submit(move |s, a| {
                    if let Some(cmd) = get(s).submit()
                        && let Some(cb) = &on_cmd
                    {
                        cb(s, a, cmd);
                    }
                })
                .on_key_with(move |s, _, ev: &KeyEvent| match ev.key.as_str() {
                    "ArrowUp" => {
                        get(s).history_prev();
                        true
                    }
                    "ArrowDown" => {
                        get(s).history_next();
                        true
                    }
                    _ => false,
                });
        }

        let prompt_row = row()
            .w_full()
            .h(34.0)
            .pad_xy(t.spacing.s3, 0.0)
            .gap(8.0)
            .align(Align::Center)
            .fill(c.sunken.with_alpha(0.65))
            .child(
                text(self.prompt)
                    .family(Family::Mono)
                    .font_size(t.text.xs.size)
                    .weight(t.text.weight.semibold)
                    .color(c.accent)
                    .shrink(0.0),
            )
            .child(field);

        col()
            .key(self.key)
            .role(Role::Region)
            .label(self.title)
            .w_full()
            .fill(c.page)
            .border(1.0, if focused { c.accent } else { c.line })
            .radius(t.radii.medium)
            .clip()
            .child(header)
            .child(el().w_full().h(1.0).fill(c.line))
            .child(body)
            .child(el().w_full().h(1.0).fill(c.line))
            .child(prompt_row)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terminal_model_submits_and_recalls_history() {
        let mut m = TerminalModel::new();
        m.set_input("status");
        assert_eq!(m.submit().as_deref(), Some("status"));
        m.set_input("version");
        assert_eq!(m.submit().as_deref(), Some("version"));
        assert_eq!(m.lines().len(), 2);

        m.history_prev();
        assert_eq!(m.input(), "version");
        m.history_prev();
        assert_eq!(m.input(), "status");
        m.history_next();
        assert_eq!(m.input(), "version");
        m.history_next();
        assert_eq!(m.input(), "");
    }
}
