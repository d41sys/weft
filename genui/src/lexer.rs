//! Streaming-aware lexical scanner for the Weft generative UI DSL.

use crate::ast::{Diagnostic, DiagnosticKind, ParserLimits, Span};

/// Lexical token kinds produced by [`Lexer`].
#[derive(Clone, Debug, PartialEq)]
pub enum TokenKind {
    /// Lowercase or underscore-prefixed identifier (`foo`, `header_1`).
    Ident(String),
    /// Uppercase-prefixed identifier (`Card`, `Stack`, `Action`, `Query`, `Mutation`).
    UpperIdent(String),
    /// Reactive state identifier without leading `$` (`$filter` -> `"filter"`).
    StateIdent(String),
    /// Builtin identifier without leading `@` (`@Percent` -> `"Percent"`).
    BuiltinIdent(String),
    /// Decoded string literal.
    String(String),
    /// Parsed finite numeric literal.
    Number(f64),
    /// Boolean literal (`true` or `false`).
    Bool(bool),
    /// `null` literal.
    Null,
    /// `=`
    Eq,
    /// `(`
    LParen,
    /// `)`
    RParen,
    /// `[`
    LBracket,
    /// `]`
    RBracket,
    /// `{`
    LBrace,
    /// `}`
    RBrace,
    /// `,`
    Comma,
    /// `:`
    Colon,
    /// `?`
    Question,
    /// `.`
    Dot,
    /// `;`
    Semicolon,
    /// Line break (`\n` or `\r\n`).
    Newline,
    /// Trailing partial token at EOF during streaming (`-`, `12e+`, `@`, `$`).
    Pending,
    /// End of input.
    Eof,
}

/// One scanned token with its byte span.
#[derive(Clone, Debug, PartialEq)]
pub struct Token {
    /// Token variant.
    pub kind: TokenKind,
    /// Byte span in the original source.
    pub span: Span,
}

/// Result of lexing a source string.
#[derive(Clone, Debug)]
pub struct LexOutput {
    /// Scanned tokens ending with [`TokenKind::Eof`].
    pub tokens: Vec<Token>,
    /// True if an incomplete string, escape, surrogate, or partial token was closed at EOF.
    pub incomplete: bool,
    /// Diagnostics recorded during lexing.
    pub diagnostics: Vec<Diagnostic>,
}

/// Scans `source` into tokens under `limits`.
///
/// When `streaming` is `true`, incomplete trailing strings, partial `\uXXXX` escapes, lone high
/// surrogates, and unfinished numbers/sigils at EOF are closed cleanly and set
/// `LexOutput::incomplete = true`.
pub fn lex(source: &str, streaming: bool, limits: ParserLimits) -> LexOutput {
    let mut output = LexOutput {
        tokens: Vec::new(),
        incomplete: false,
        diagnostics: Vec::new(),
    };
    if source.len() > limits.max_source_bytes {
        output.diagnostics.push(Diagnostic::error(
            DiagnosticKind::SourceLimitExceeded,
            Some(Span::new(limits.max_source_bytes, source.len())),
            format!(
                "source length {} exceeds limit of {} bytes",
                source.len(),
                limits.max_source_bytes
            ),
        ));
        output.tokens.push(Token {
            kind: TokenKind::Eof,
            span: Span::new(0, 0),
        });
        return output;
    }

    let bytes = source.as_bytes();
    let len = bytes.len();
    let mut pos = 0usize;

    while pos < len {
        let b = bytes[pos];
        match b {
            b' ' | b'\t' | 0x0C => {
                pos += 1;
            }
            b'\r' => {
                let start = pos;
                pos += 1;
                if pos < len && bytes[pos] == b'\n' {
                    pos += 1;
                }
                output.tokens.push(Token {
                    kind: TokenKind::Newline,
                    span: Span::new(start, pos),
                });
            }
            b'\n' => {
                let start = pos;
                pos += 1;
                output.tokens.push(Token {
                    kind: TokenKind::Newline,
                    span: Span::new(start, pos),
                });
            }
            b'/' if pos + 1 < len && bytes[pos + 1] == b'/' => {
                pos += 2;
                while pos < len && bytes[pos] != b'\n' && bytes[pos] != b'\r' {
                    pos += 1;
                }
            }
            b'/' if streaming && pos + 1 == len => {
                // Lone `/` at EOF while streaming might be the start of a `//` comment.
                output.incomplete = true;
                pos += 1;
            }
            b'#' => {
                pos += 1;
                while pos < len && bytes[pos] != b'\n' && bytes[pos] != b'\r' {
                    pos += 1;
                }
            }
            b'=' => {
                output.tokens.push(Token {
                    kind: TokenKind::Eq,
                    span: Span::new(pos, pos + 1),
                });
                pos += 1;
            }
            b'(' => {
                output.tokens.push(Token {
                    kind: TokenKind::LParen,
                    span: Span::new(pos, pos + 1),
                });
                pos += 1;
            }
            b')' => {
                output.tokens.push(Token {
                    kind: TokenKind::RParen,
                    span: Span::new(pos, pos + 1),
                });
                pos += 1;
            }
            b'[' => {
                output.tokens.push(Token {
                    kind: TokenKind::LBracket,
                    span: Span::new(pos, pos + 1),
                });
                pos += 1;
            }
            b']' => {
                output.tokens.push(Token {
                    kind: TokenKind::RBracket,
                    span: Span::new(pos, pos + 1),
                });
                pos += 1;
            }
            b'{' => {
                output.tokens.push(Token {
                    kind: TokenKind::LBrace,
                    span: Span::new(pos, pos + 1),
                });
                pos += 1;
            }
            b'}' => {
                output.tokens.push(Token {
                    kind: TokenKind::RBrace,
                    span: Span::new(pos, pos + 1),
                });
                pos += 1;
            }
            b',' => {
                output.tokens.push(Token {
                    kind: TokenKind::Comma,
                    span: Span::new(pos, pos + 1),
                });
                pos += 1;
            }
            b':' => {
                output.tokens.push(Token {
                    kind: TokenKind::Colon,
                    span: Span::new(pos, pos + 1),
                });
                pos += 1;
            }
            b'?' => {
                output.tokens.push(Token {
                    kind: TokenKind::Question,
                    span: Span::new(pos, pos + 1),
                });
                pos += 1;
            }
            b'.' => {
                output.tokens.push(Token {
                    kind: TokenKind::Dot,
                    span: Span::new(pos, pos + 1),
                });
                pos += 1;
            }
            b';' => {
                output.tokens.push(Token {
                    kind: TokenKind::Semicolon,
                    span: Span::new(pos, pos + 1),
                });
                pos += 1;
            }
            b'"' | b'\'' => {
                let tok = scan_string(
                    source,
                    &mut pos,
                    b,
                    streaming,
                    limits.max_string_bytes,
                    &mut output.incomplete,
                    &mut output.diagnostics,
                );
                output.tokens.push(tok);
            }
            b'$' => {
                let start = pos;
                pos += 1;
                if pos < len && is_ident_start(bytes[pos]) {
                    let name_start = pos;
                    pos += 1;
                    while pos < len && is_ident_continue(bytes[pos]) {
                        pos += 1;
                    }
                    output.tokens.push(Token {
                        kind: TokenKind::StateIdent(source[name_start..pos].to_string()),
                        span: Span::new(start, pos),
                    });
                } else if streaming && pos == len {
                    output.incomplete = true;
                    output.tokens.push(Token {
                        kind: TokenKind::Pending,
                        span: Span::new(start, pos),
                    });
                } else {
                    output.diagnostics.push(Diagnostic::error(
                        DiagnosticKind::SyntaxError("expected identifier after '$'".to_string()),
                        Some(Span::new(start, pos)),
                        "expected identifier after '$'",
                    ));
                }
            }
            b'@' => {
                let start = pos;
                pos += 1;
                if pos < len && is_ident_start(bytes[pos]) {
                    let name_start = pos;
                    pos += 1;
                    while pos < len && is_ident_continue(bytes[pos]) {
                        pos += 1;
                    }
                    output.tokens.push(Token {
                        kind: TokenKind::BuiltinIdent(source[name_start..pos].to_string()),
                        span: Span::new(start, pos),
                    });
                } else if streaming && pos == len {
                    output.incomplete = true;
                    output.tokens.push(Token {
                        kind: TokenKind::Pending,
                        span: Span::new(start, pos),
                    });
                } else {
                    output.diagnostics.push(Diagnostic::error(
                        DiagnosticKind::SyntaxError("expected builtin name after '@'".to_string()),
                        Some(Span::new(start, pos)),
                        "expected builtin name after '@'",
                    ));
                }
            }
            b'-' | b'0'..=b'9' => {
                let start = pos;
                if b == b'-' {
                    if pos + 1 == len && streaming {
                        output.incomplete = true;
                        pos += 1;
                        output.tokens.push(Token {
                            kind: TokenKind::Pending,
                            span: Span::new(start, pos),
                        });
                        continue;
                    }
                    if pos + 1 >= len || !bytes[pos + 1].is_ascii_digit() {
                        pos += 1;
                        output.diagnostics.push(Diagnostic::error(
                            DiagnosticKind::SyntaxError("unexpected '-'".to_string()),
                            Some(Span::new(start, pos)),
                            "unexpected '-' not followed by digit",
                        ));
                        continue;
                    }
                }
                let tok = scan_number(
                    source,
                    &mut pos,
                    streaming,
                    &mut output.incomplete,
                    &mut output.diagnostics,
                );
                output.tokens.push(tok);
            }
            c if is_ident_start(c) => {
                let start = pos;
                pos += 1;
                while pos < len && is_ident_continue(bytes[pos]) {
                    pos += 1;
                }
                let text = &source[start..pos];
                let kind = match text {
                    "true" => TokenKind::Bool(true),
                    "false" => TokenKind::Bool(false),
                    "null" => TokenKind::Null,
                    _ if c.is_ascii_uppercase() => TokenKind::UpperIdent(text.to_string()),
                    _ => TokenKind::Ident(text.to_string()),
                };
                output.tokens.push(Token {
                    kind,
                    span: Span::new(start, pos),
                });
            }
            _ => {
                let start = pos;
                let ch = source[pos..].chars().next().unwrap_or('\u{FFFD}');
                pos += ch.len_utf8();
                output.diagnostics.push(Diagnostic::error(
                    DiagnosticKind::SyntaxError(format!("unexpected character '{ch}'")),
                    Some(Span::new(start, pos)),
                    format!("unexpected character '{ch}'"),
                ));
            }
        }
    }

    output.tokens.push(Token {
        kind: TokenKind::Eof,
        span: Span::new(len, len),
    });
    output
}

fn is_ident_start(b: u8) -> bool {
    b.is_ascii_alphabetic() || b == b'_'
}

fn is_ident_continue(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

fn scan_number(
    source: &str,
    pos: &mut usize,
    streaming: bool,
    incomplete: &mut bool,
    diagnostics: &mut Vec<Diagnostic>,
) -> Token {
    let bytes = source.as_bytes();
    let len = bytes.len();
    let start = *pos;

    if bytes[*pos] == b'-' {
        *pos += 1;
    }
    while *pos < len && bytes[*pos].is_ascii_digit() {
        *pos += 1;
    }

    if *pos < len && bytes[*pos] == b'.' {
        if *pos + 1 < len && bytes[*pos + 1].is_ascii_digit() {
            *pos += 1;
            while *pos < len && bytes[*pos].is_ascii_digit() {
                *pos += 1;
            }
        } else if streaming && *pos + 1 == len {
            *pos += 1;
            *incomplete = true;
            return Token {
                kind: TokenKind::Pending,
                span: Span::new(start, *pos),
            };
        }
    }

    if *pos < len && (bytes[*pos] == b'e' || bytes[*pos] == b'E') {
        let exp_start = *pos;
        *pos += 1;
        if *pos < len && (bytes[*pos] == b'+' || bytes[*pos] == b'-') {
            *pos += 1;
        }
        let digits_start = *pos;
        while *pos < len && bytes[*pos].is_ascii_digit() {
            *pos += 1;
        }
        if *pos == digits_start {
            if streaming && *pos == len {
                *incomplete = true;
                return Token {
                    kind: TokenKind::Pending,
                    span: Span::new(start, *pos),
                };
            }
            // Rewind malformed exponent if not at EOF.
            *pos = exp_start;
        }
    }

    let raw = &source[start..*pos];
    match raw.parse::<f64>() {
        Ok(n) if n.is_finite() => Token {
            kind: TokenKind::Number(n),
            span: Span::new(start, *pos),
        },
        _ => {
            diagnostics.push(Diagnostic::error(
                DiagnosticKind::SyntaxError(format!("invalid number literal '{raw}'")),
                Some(Span::new(start, *pos)),
                format!("invalid number literal '{raw}'"),
            ));
            Token {
                kind: TokenKind::Number(0.0),
                span: Span::new(start, *pos),
            }
        }
    }
}

fn scan_string(
    source: &str,
    pos: &mut usize,
    quote: u8,
    streaming: bool,
    max_string_bytes: usize,
    incomplete: &mut bool,
    diagnostics: &mut Vec<Diagnostic>,
) -> Token {
    let bytes = source.as_bytes();
    let len = bytes.len();
    let start = *pos;
    *pos += 1; // opening quote

    let mut out = String::new();
    let mut hit_limit = false;

    let push_char = |out: &mut String,
                     ch: char,
                     hit_limit: &mut bool,
                     diagnostics: &mut Vec<Diagnostic>,
                     span_start: usize,
                     cur_pos: usize| {
        if out.len() + ch.len_utf8() <= max_string_bytes {
            out.push(ch);
        } else if !*hit_limit {
            *hit_limit = true;
            diagnostics.push(Diagnostic::error(
                DiagnosticKind::StringLimit,
                Some(Span::new(span_start, cur_pos)),
                format!("string literal exceeded limit of {max_string_bytes} bytes"),
            ));
        }
    };

    while *pos < len {
        let b = bytes[*pos];
        if b == quote {
            *pos += 1;
            return Token {
                kind: TokenKind::String(out),
                span: Span::new(start, *pos),
            };
        }
        if b == b'\n' || b == b'\r' {
            // Do not swallow subsequent statements on unclosed/mismatched quotes.
            diagnostics.push(Diagnostic::warning(
                DiagnosticKind::UnterminatedString,
                Some(Span::new(start, *pos)),
                "unterminated string literal closed at line break",
            ));
            return Token {
                kind: TokenKind::String(out),
                span: Span::new(start, *pos),
            };
        }
        if b == b'\\' {
            let esc_pos = *pos;
            *pos += 1;
            if *pos >= len {
                if streaming {
                    // Strip trailing `\` at EOF during streaming.
                    *incomplete = true;
                } else {
                    diagnostics.push(Diagnostic::warning(
                        DiagnosticKind::UnterminatedString,
                        Some(Span::new(start, *pos)),
                        "unterminated escape sequence at end of input",
                    ));
                }
                return Token {
                    kind: TokenKind::String(out),
                    span: Span::new(start, *pos),
                };
            }
            let esc = bytes[*pos];
            *pos += 1;
            match esc {
                b'"' => push_char(&mut out, '"', &mut hit_limit, diagnostics, start, *pos),
                b'\'' => push_char(&mut out, '\'', &mut hit_limit, diagnostics, start, *pos),
                b'\\' => push_char(&mut out, '\\', &mut hit_limit, diagnostics, start, *pos),
                b'/' => push_char(&mut out, '/', &mut hit_limit, diagnostics, start, *pos),
                b'b' => push_char(
                    &mut out,
                    '\u{0008}',
                    &mut hit_limit,
                    diagnostics,
                    start,
                    *pos,
                ),
                b'f' => push_char(
                    &mut out,
                    '\u{000C}',
                    &mut hit_limit,
                    diagnostics,
                    start,
                    *pos,
                ),
                b'n' => push_char(&mut out, '\n', &mut hit_limit, diagnostics, start, *pos),
                b'r' => push_char(&mut out, '\r', &mut hit_limit, diagnostics, start, *pos),
                b't' => push_char(&mut out, '\t', &mut hit_limit, diagnostics, start, *pos),
                b'u' => {
                    let avail = len - *pos;
                    if avail < 4 {
                        // Incomplete `\u`, `\u0`, `\u00`, `\u00e` at EOF.
                        let rest = &bytes[*pos..len];
                        if streaming && rest.iter().all(|c| c.is_ascii_hexdigit()) {
                            *pos = len;
                            *incomplete = true;
                            return Token {
                                kind: TokenKind::String(out),
                                span: Span::new(start, *pos),
                            };
                        }
                        push_char(
                            &mut out,
                            '\u{FFFD}',
                            &mut hit_limit,
                            diagnostics,
                            start,
                            *pos,
                        );
                        continue;
                    }
                    let Some(code_unit) = parse_hex4_bytes(&bytes[*pos..*pos + 4]) else {
                        push_char(
                            &mut out,
                            '\u{FFFD}',
                            &mut hit_limit,
                            diagnostics,
                            start,
                            *pos,
                        );
                        continue;
                    };
                    *pos += 4;
                    if (0xD800..=0xDBFF).contains(&code_unit) {
                        // High surrogate: look ahead for a paired low surrogate `\uDC00..\uDFFF`.
                        if let Some(low) = try_consume_low_surrogate(bytes, pos) {
                            let scalar = 0x10000
                                + (((code_unit as u32) - 0xD800) << 10)
                                + ((low as u32) - 0xDC00);
                            let ch = char::from_u32(scalar).unwrap_or('\u{FFFD}');
                            push_char(&mut out, ch, &mut hit_limit, diagnostics, start, *pos);
                        } else if streaming && is_incomplete_low_surrogate_suffix(&bytes[*pos..len])
                        {
                            // Strip lone high surrogate (and any partial `\u...` low surrogate
                            // prefix) at EOF while streaming to avoid U+FFFD flicker.
                            *pos = len;
                            *incomplete = true;
                            return Token {
                                kind: TokenKind::String(out),
                                span: Span::new(start, *pos),
                            };
                        } else {
                            push_char(
                                &mut out,
                                '\u{FFFD}',
                                &mut hit_limit,
                                diagnostics,
                                start,
                                *pos,
                            );
                        }
                    } else if (0xDC00..=0xDFFF).contains(&code_unit) {
                        // Unpaired low surrogate.
                        push_char(
                            &mut out,
                            '\u{FFFD}',
                            &mut hit_limit,
                            diagnostics,
                            start,
                            *pos,
                        );
                    } else if let Some(ch) = char::from_u32(code_unit as u32) {
                        push_char(&mut out, ch, &mut hit_limit, diagnostics, start, *pos);
                    } else {
                        push_char(
                            &mut out,
                            '\u{FFFD}',
                            &mut hit_limit,
                            diagnostics,
                            start,
                            *pos,
                        );
                    }
                }
                _ => {
                    // Preserve unknown escape literal cleanly instead of panicking.
                    let ch = source[esc_pos + 1..].chars().next().unwrap_or('\u{FFFD}');
                    *pos = esc_pos + 1 + ch.len_utf8();
                    push_char(&mut out, ch, &mut hit_limit, diagnostics, start, *pos);
                }
            }
        } else {
            let ch = source[*pos..].chars().next().unwrap_or('\u{FFFD}');
            *pos += ch.len_utf8();
            push_char(&mut out, ch, &mut hit_limit, diagnostics, start, *pos);
        }
    }

    // Reached EOF inside string literal.
    if streaming {
        *incomplete = true;
    } else {
        diagnostics.push(Diagnostic::warning(
            DiagnosticKind::UnterminatedString,
            Some(Span::new(start, *pos)),
            "unterminated string literal at end of input",
        ));
    }
    Token {
        kind: TokenKind::String(out),
        span: Span::new(start, *pos),
    }
}

fn parse_hex4_bytes(b: &[u8]) -> Option<u16> {
    if b.len() != 4 {
        return None;
    }
    let mut val = 0u16;
    for &byte in b {
        let digit = match byte {
            b'0'..=b'9' => (byte - b'0') as u16,
            b'a'..=b'f' => (byte - b'a' + 10) as u16,
            b'A'..=b'F' => (byte - b'A' + 10) as u16,
            _ => return None,
        };
        val = (val << 4) | digit;
    }
    Some(val)
}

fn try_consume_low_surrogate(bytes: &[u8], pos: &mut usize) -> Option<u16> {
    if *pos + 6 > bytes.len() {
        return None;
    }
    if bytes[*pos] != b'\\' || bytes[*pos + 1] != b'u' {
        return None;
    }
    let low = parse_hex4_bytes(&bytes[*pos + 2..*pos + 6])?;
    if (0xDC00..=0xDFFF).contains(&low) {
        *pos += 6;
        Some(low)
    } else {
        None
    }
}

fn is_incomplete_low_surrogate_suffix(rest: &[u8]) -> bool {
    match rest.len() {
        0 => true,
        1 => rest[0] == b'\\',
        2 => rest[0] == b'\\' && rest[1] == b'u',
        3..=5 => {
            rest[0] == b'\\' && rest[1] == b'u' && rest[2..].iter().all(|b| b.is_ascii_hexdigit())
        }
        _ => false,
    }
}
