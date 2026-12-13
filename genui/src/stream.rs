//! Incremental streaming parser (`GenUiStream`) with UTF-8 byte staging.

use crate::ast::{Diagnostic, DiagnosticKind, Document, ParserLimits, Span};
use crate::parser::{parse_document, parse_partial_document, parse_with_mode};

/// Incremental streaming parser for the Weft generative UI DSL.
///
/// Accepts arbitrary UTF-8 string chunks via [`GenUiStream::push_str`] or arbitrary raw byte
/// slices via [`GenUiStream::push_bytes`], staging incomplete multi-byte UTF-8 sequences in a
/// 4-byte buffer until complete before re-parsing with monotonic prefix auto-closing.
#[derive(Clone, Debug)]
pub struct GenUiStream {
    source: String,
    pending_utf8: [u8; 4],
    pending_len: usize,
    limits: ParserLimits,
    finished: bool,
    overflowed: bool,
    doc: Document,
}

impl Default for GenUiStream {
    fn default() -> Self {
        Self::new()
    }
}

impl GenUiStream {
    /// Creates a new streaming parser with default [`ParserLimits`].
    pub fn new() -> Self {
        Self::with_limits(ParserLimits::default())
    }

    /// Creates a new streaming parser with explicit [`ParserLimits`].
    pub fn with_limits(limits: ParserLimits) -> Self {
        Self {
            source: String::new(),
            pending_utf8: [0; 4],
            pending_len: 0,
            limits,
            finished: false,
            overflowed: false,
            doc: Document::default(),
        }
    }

    /// Parses a partial DSL prefix in one shot with streaming auto-closing enabled.
    pub fn parse_partial(input: &str) -> Document {
        parse_partial_document(input, ParserLimits::default())
    }

    /// Parses a complete DSL document in one shot.
    pub fn parse_complete(input: &str) -> Document {
        parse_document(input, ParserLimits::default())
    }

    /// Appends a UTF-8 string chunk and returns the updated [`Document`].
    pub fn push_str(&mut self, chunk: &str) -> &Document {
        if self.finished {
            return &self.doc;
        }
        // Flush any dangling pending UTF-8 bytes as U+FFFD if a caller mixes push_bytes & push_str.
        if self.pending_len > 0 {
            self.pending_len = 0;
            self.append_bounded_str("\u{FFFD}");
        }
        self.append_bounded_str(chunk);
        self.reparse(true);
        &self.doc
    }

    /// Appends an arbitrary raw byte chunk, staging split multi-byte UTF-8 sequences across calls.
    ///
    /// Invalid UTF-8 byte sequences are replaced with `U+FFFD` rather than failing the stream.
    pub fn push_bytes(&mut self, chunk: &[u8]) -> &Document {
        if self.finished {
            return &self.doc;
        }
        if self.overflowed {
            return &self.doc;
        }

        // First resolve any pending UTF-8 prefix from a previous chunk.
        let mut rest = chunk;
        if self.pending_len > 0 {
            let mut combined = [0u8; 8];
            combined[..self.pending_len].copy_from_slice(&self.pending_utf8[..self.pending_len]);
            let take = rest.len().min(4);
            combined[self.pending_len..self.pending_len + take].copy_from_slice(&rest[..take]);
            let total = self.pending_len + take;
            let prev_pending = self.pending_len;
            self.pending_len = 0;

            let mut offset = 0usize;
            while offset < prev_pending {
                match std::str::from_utf8(&combined[offset..total]) {
                    Ok(valid) => {
                        // Consumed at least the pending bytes; advance `rest` by how many new bytes
                        // were part of the completed character(s) spanning the boundary.
                        let mut char_end = 0usize;
                        for ch in valid.chars() {
                            char_end += ch.len_utf8();
                            if offset + char_end >= prev_pending {
                                break;
                            }
                        }
                        self.append_bounded_str(&valid[..char_end]);
                        let consumed_from_rest = (offset + char_end).saturating_sub(prev_pending);
                        rest = &rest[consumed_from_rest..];
                        offset = prev_pending;
                    }
                    Err(e) => {
                        let valid_len = e.valid_up_to();
                        if valid_len > 0 {
                            let valid = &combined[offset..offset + valid_len];
                            if let Ok(s) = std::str::from_utf8(valid) {
                                self.append_bounded_str(s);
                            }
                            offset += valid_len;
                            if offset >= prev_pending {
                                rest = &rest[offset - prev_pending..];
                                break;
                            }
                        }
                        if let Some(err_len) = e.error_len() {
                            self.append_bounded_str("\u{FFFD}");
                            offset += err_len;
                            if offset >= prev_pending {
                                rest = &rest[offset - prev_pending..];
                                break;
                            }
                        } else {
                            // Still incomplete UTF-8 sequence (total < 4 bytes and rest exhausted).
                            let rem = total - offset;
                            debug_assert!(rem <= 3);
                            self.pending_utf8[..rem].copy_from_slice(&combined[offset..total]);
                            self.pending_len = rem;
                            rest = &[];
                            break;
                        }
                    }
                }
            }
        }

        // Now process the remaining bytes in `rest`.
        let mut cursor = 0usize;
        while cursor < rest.len() && !self.overflowed {
            match std::str::from_utf8(&rest[cursor..]) {
                Ok(valid) => {
                    self.append_bounded_str(valid);
                    cursor = rest.len();
                }
                Err(e) => {
                    let valid_len = e.valid_up_to();
                    if valid_len > 0 {
                        if let Ok(valid) = std::str::from_utf8(&rest[cursor..cursor + valid_len]) {
                            self.append_bounded_str(valid);
                        }
                        cursor += valid_len;
                    }
                    if let Some(err_len) = e.error_len() {
                        self.append_bounded_str("\u{FFFD}");
                        cursor += err_len;
                    } else {
                        // Incomplete trailing UTF-8 sequence of 1..=3 bytes.
                        let rem = rest.len() - cursor;
                        let store = rem.min(3);
                        self.pending_utf8[..store].copy_from_slice(&rest[cursor..cursor + store]);
                        self.pending_len = store;
                        break;
                    }
                }
            }
        }

        self.reparse(true);
        &self.doc
    }

    /// Marks the stream complete, flushes any dangling incomplete UTF-8 bytes as `U+FFFD`, and
    /// performs a final non-streaming parse.
    pub fn finish(&mut self) -> &Document {
        if self.finished {
            return &self.doc;
        }
        if self.pending_len > 0 {
            self.pending_len = 0;
            self.append_bounded_str("\u{FFFD}");
        }
        self.finished = true;
        self.reparse(false);
        &self.doc
    }

    /// Returns the most recently parsed [`Document`].
    pub fn document(&self) -> &Document {
        &self.doc
    }

    /// Returns the accumulated UTF-8 source text.
    pub fn source(&self) -> &str {
        &self.source
    }

    /// Returns `true` after [`GenUiStream::finish`] has been called.
    pub fn is_finished(&self) -> bool {
        self.finished
    }

    /// Returns the active [`ParserLimits`].
    pub fn limits(&self) -> ParserLimits {
        self.limits
    }

    /// Resets the stream back to an empty initial state while keeping its limits.
    pub fn reset(&mut self) {
        self.source.clear();
        self.pending_utf8 = [0; 4];
        self.pending_len = 0;
        self.finished = false;
        self.overflowed = false;
        self.doc = Document::default();
    }

    fn append_bounded_str(&mut self, s: &str) {
        if self.overflowed || s.is_empty() {
            return;
        }
        let remaining = self
            .limits
            .max_source_bytes
            .saturating_sub(self.source.len());
        if s.len() <= remaining {
            self.source.push_str(s);
        } else {
            // Take the largest valid UTF-8 prefix that fits within `max_source_bytes`.
            let cut = s.floor_char_boundary(remaining);
            self.source.push_str(&s[..cut]);
            self.overflowed = true;
        }
    }

    fn reparse(&mut self, streaming: bool) {
        let mut doc = parse_with_mode(&self.source, streaming, self.limits);
        if self.overflowed {
            doc.diagnostics.push(Diagnostic::error(
                DiagnosticKind::SourceLimitExceeded,
                Some(Span::new(self.source.len(), self.source.len())),
                format!(
                    "stream input exceeded limit of {} bytes",
                    self.limits.max_source_bytes
                ),
            ));
        }
        if streaming && self.pending_len > 0 {
            doc.incomplete = true;
        }
        self.doc = doc;
    }
}
