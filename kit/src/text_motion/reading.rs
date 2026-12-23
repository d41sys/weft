//! [`ReadingText`]: words that light up as far as a reader, or a voice, has come.

use weft::{Cx, El, Key, Role, col};

use super::face::{Face, face_options, words};
use crate::look::quick;

/// How faint a word not yet reached is.
const UNREAD: f32 = 0.28;

/// How many of `words` words are reached at `progress` (0 to 1), with the share of the next
/// one.
pub fn reading_index(progress: f32, words: usize) -> f32 {
    if progress.is_finite() {
        progress.clamp(0.0, 1.0) * words as f32
    } else {
        0.0
    }
}

/// Text whose words light up one after another as `progress` goes from 0 to 1: give it how far
/// a scroll has come, or where a recording is. Words ahead are faint, not gone, so the text can
/// be read before it is reached. Newlines start new paragraphs. Assistive tools read the whole
/// text at once.
pub struct ReadingText {
    key: Key,
    text: String,
    progress: f32,
    mark: bool,
    face: Face,
}

impl ReadingText {
    /// Lights `text` up to `progress`.
    pub fn new(key: impl Into<Key>, text: impl Into<String>, progress: f32) -> ReadingText {
        ReadingText {
            key: key.into(),
            text: text.into(),
            progress,
            mark: false,
            face: Face::default(),
        }
    }

    face_options!();

    /// Sets the word being reached in the accent.
    pub fn mark_current(mut self) -> Self {
        self.mark = true;
        self
    }

    /// Builds the text.
    pub fn build<S: 'static>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let ink = self.face.ink(cx, t.text.lg.size);
        let count = self.text.split_whitespace().count();
        let at = reading_index(self.progress, count);
        let mut n = 0;
        let mut block = col()
            .key(self.key.clone())
            .gap((ink.size * 0.6).round())
            .role(Role::Text);
        for line in self.text.lines().filter(|l| !l.trim().is_empty()) {
            let mut flow = words(line)
                .gap(ink.space())
                .line_gap((ink.size * 0.2).round());
            for word in line.split_whitespace() {
                let lit = (at - n as f32).clamp(0.0, 1.0);
                let mut look = ink;
                if self.mark && lit > 0.0 && lit < 1.0 {
                    look.color = t.colors.accent;
                }
                flow = flow.child(
                    look.glyphs(word.to_string())
                        .key(format!("{}:{n}", self.key))
                        .opacity(UNREAD + (1.0 - UNREAD) * lit)
                        .animate(quick(t)),
                );
                n += 1;
            }
            block = block.child(flow);
        }
        block.label(self.text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_is_counted_in_words() {
        assert_eq!(reading_index(0.0, 10), 0.0);
        assert_eq!(reading_index(0.25, 10), 2.5);
        assert_eq!(reading_index(2.0, 10), 10.0);
        assert_eq!(reading_index(f32::NAN, 10), 0.0);
        assert_eq!(reading_index(0.5, 0), 0.0);
    }
}
