//! Streaming APC frame parser, multi-chunk reassembler, and outbound wire encoders.
//!
//! Splits TSP Application Program Command frames of the form:
//!
//! ```text
//! ESC _ tsp;<verb>;<params>;<body> ESC \
//! ```
//!
//! from ordinary PTY terminal output without wedging the terminal on malformed,
//! truncated, aborted (`CAN`/`SUB`), or oversized frames.

use std::collections::BTreeMap;
use std::fmt;

use crate::base64::MAX_BLOB_BYTES as BASE64_MAX_BLOB_BYTES;
use crate::protocol::{HelloPayload, TspVerb, WireEvent};

/// Maximum payload length (bytes between `ESC _` and terminator) of a single APC frame.
pub const TSP_APC_LIMIT: usize = 65_536;

/// Maximum number of chunks allowed for a single reassembled message.
pub const MAX_CHUNKS_PER_MSG: usize = 512;

/// Maximum number of concurrent in-flight chunked message assemblies.
pub const MAX_CONCURRENT_CHUNKS: usize = 16;

/// Maximum assembled byte length for JSON / text TSP messages (4 MiB).
pub const MAX_JSON_BYTES: usize = 4 * 1024 * 1024;

/// Maximum assembled Base64 byte length for `blob` messages (24 MiB).
pub const MAX_BLOB_BASE64_BYTES: usize = 24 * 1024 * 1024;

/// Maximum decoded binary blob size (16 MiB).
pub const MAX_BLOB_BYTES: usize = BASE64_MAX_BLOB_BYTES;

/// Maximum number of header `key=value` parameters allowed in a single or reassembled message.
pub const MAX_HEADER_PARAMS: usize = 32;

/// Maximum combined `key + value` byte length of header parameters across a chunked assembly.
pub const MAX_ASSEMBLY_PARAM_BYTES: usize = TSP_APC_LIMIT;

const MAX_CHUNK_ID_LEN: usize = 64;

/// Decoded, reassembled TSP message emitted by [`ApcParser`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RawMessage {
    /// Wire verb token (e.g. `"open"`, `"frame"`, `"blob"`).
    pub verb: String,
    /// Parsed `key=value` header parameters (excluding transport chunk parameter `c`).
    pub params: BTreeMap<String, String>,
    /// Raw reassembled body bytes.
    pub body: Vec<u8>,
}

impl RawMessage {
    /// Parses [`Self::verb`] as a known [`TspVerb`].
    #[must_use]
    pub fn parsed_verb(&self) -> Option<TspVerb> {
        TspVerb::parse(&self.verb)
    }

    /// Returns a header parameter value by key.
    #[must_use]
    pub fn param(&self, key: &str) -> Option<&str> {
        self.params.get(key).map(String::as_str)
    }
}

/// Output event yielded by [`ApcParser::feed`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ApcEvent {
    /// Plain PTY bytes outside of TSP APC frames, to forward to the ANSI screen.
    TerminalBytes(Vec<u8>),
    /// Complete (and reassembled, if chunked) TSP wire message.
    Message(RawMessage),
    /// Non-fatal framing or reassembly error (parser recovers cleanly to ground state).
    Error(ApcError),
}

/// Framing or reassembly error reported by [`ApcParser`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ApcError {
    /// A single APC frame exceeded [`TSP_APC_LIMIT`].
    FrameTooLarge {
        /// Maximum allowed single-frame byte count.
        limit: usize,
    },
    /// An in-progress APC frame was explicitly aborted by `CAN` (`0x18`) or `SUB` (`0x1A`).
    Aborted,
    /// An in-progress APC frame was interrupted before its terminator arrived.
    Unterminated,
    /// The `tsp;<verb>;<params>;<body>` header was malformed or invalid UTF-8.
    MalformedHeader(String),
    /// A chunk header `c=<id>/<idx>/<total>` failed validation.
    InvalidChunkHeader(String),
    /// A chunk arrived for an in-flight ID with a mismatched verb or total count.
    ChunkMismatch {
        /// Chunk assembly identifier.
        id: String,
    },
    /// A duplicate chunk index arrived for an in-flight assembly.
    DuplicateChunk {
        /// Chunk assembly identifier.
        id: String,
        /// Duplicate zero-based chunk index.
        index: usize,
    },
    /// Too many distinct chunked messages are simultaneously in flight.
    TooManyConcurrentChunks {
        /// Configured concurrency limit.
        limit: usize,
    },
    /// Assembled payload bytes would exceed the message byte limit.
    PayloadTooLarge {
        /// Byte size that exceeded the bound.
        size: usize,
        /// Maximum permitted payload bytes.
        limit: usize,
    },
}

impl fmt::Display for ApcError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::FrameTooLarge { limit } => {
                write!(f, "APC frame exceeded single-frame limit ({limit} bytes)")
            }
            Self::Aborted => f.write_str("APC frame aborted by CAN/SUB"),
            Self::Unterminated => f.write_str("APC frame interrupted before terminator"),
            Self::MalformedHeader(msg) => write!(f, "malformed TSP header: {msg}"),
            Self::InvalidChunkHeader(msg) => write!(f, "invalid TSP chunk header: {msg}"),
            Self::ChunkMismatch { id } => write!(f, "mismatched chunk metadata for id '{id}'"),
            Self::DuplicateChunk { id, index } => {
                write!(f, "duplicate chunk index {index} for id '{id}'")
            }
            Self::TooManyConcurrentChunks { limit } => {
                write!(f, "concurrent chunked assemblies exceeded limit ({limit})")
            }
            Self::PayloadTooLarge { size, limit } => {
                write!(
                    f,
                    "assembled TSP payload ({size} bytes) exceeds limit ({limit} bytes)"
                )
            }
        }
    }
}

impl std::error::Error for ApcError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ParserState {
    Ground,
    Esc,
    ApcBody,
    ApcEsc,
    ApcIgnore,
    ApcIgnoreEsc,
}

#[derive(Clone, Debug)]
struct ChunkAssembly {
    verb: String,
    params: BTreeMap<String, String>,
    param_bytes: usize,
    total: usize,
    received: usize,
    total_bytes: usize,
    chunks: Vec<Option<Vec<u8>>>,
}

struct IncomingChunk<'a> {
    id: String,
    idx: usize,
    total: usize,
    verb: &'a str,
    params: BTreeMap<String, String>,
    body: Vec<u8>,
    limit: usize,
}

/// Byte-driven streaming parser splitting TSP APC frames from raw terminal bytes.
#[derive(Clone, Debug)]
pub struct ApcParser {
    state: ParserState,
    terminal_buf: Vec<u8>,
    apc_buf: Vec<u8>,
    utf8_rem: u8,
    in_flight: BTreeMap<String, ChunkAssembly>,
}

impl Default for ApcParser {
    fn default() -> Self {
        Self::new()
    }
}

impl ApcParser {
    /// Creates a new [`ApcParser`] in ground state.
    #[must_use]
    pub fn new() -> Self {
        Self {
            state: ParserState::Ground,
            terminal_buf: Vec::new(),
            apc_buf: Vec::new(),
            utf8_rem: 0,
            in_flight: BTreeMap::new(),
        }
    }

    /// Returns the number of incomplete multi-chunk assemblies currently buffered.
    #[must_use]
    pub fn in_flight_chunks(&self) -> usize {
        self.in_flight.len()
    }

    /// Drops all incomplete multi-chunk assemblies.
    pub fn clear_chunks(&mut self) {
        self.in_flight.clear();
    }

    /// Feeds an arbitrary slice of PTY bytes and returns all produced [`ApcEvent`]s.
    pub fn feed(&mut self, bytes: &[u8]) -> Vec<ApcEvent> {
        let mut events = Vec::new();
        for &b in bytes {
            self.step(b, &mut events);
        }
        self.flush_terminal(&mut events);
        events
    }

    /// Flushes any trailing buffered state at end-of-stream (for example a trailing `ESC`).
    pub fn flush(&mut self) -> Vec<ApcEvent> {
        let mut events = Vec::new();
        match self.state {
            ParserState::Esc => {
                self.terminal_buf.push(0x1b);
                self.state = ParserState::Ground;
            }
            ParserState::ApcBody | ParserState::ApcEsc => {
                self.apc_buf.clear();
                self.utf8_rem = 0;
                self.state = ParserState::Ground;
                events.push(ApcEvent::Error(ApcError::Unterminated));
            }
            ParserState::ApcIgnore | ParserState::ApcIgnoreEsc => {
                self.utf8_rem = 0;
                self.state = ParserState::Ground;
            }
            ParserState::Ground => {}
        }
        self.flush_terminal(&mut events);
        events
    }

    fn flush_terminal(&mut self, events: &mut Vec<ApcEvent>) {
        if !self.terminal_buf.is_empty() {
            events.push(ApcEvent::TerminalBytes(std::mem::take(
                &mut self.terminal_buf,
            )));
        }
    }

    fn step(&mut self, b: u8, events: &mut Vec<ApcEvent>) {
        match self.state {
            ParserState::Ground => {
                if b == 0x1b {
                    self.state = ParserState::Esc;
                } else {
                    self.terminal_buf.push(b);
                }
            }
            ParserState::Esc => match b {
                b'_' => {
                    self.flush_terminal(events);
                    self.apc_buf.clear();
                    self.utf8_rem = 0;
                    self.state = ParserState::ApcBody;
                }
                0x1b => {
                    self.terminal_buf.push(0x1b);
                }
                _ => {
                    self.terminal_buf.push(0x1b);
                    self.terminal_buf.push(b);
                    self.state = ParserState::Ground;
                }
            },
            ParserState::ApcBody => {
                if self.is_c1_st(b) {
                    self.utf8_rem = 0;
                    self.state = ParserState::Ground;
                    self.finish_apc(events);
                    return;
                }
                match b {
                    0x1b => {
                        self.utf8_rem = 0;
                        self.state = ParserState::ApcEsc;
                    }
                    0x07 => {
                        self.utf8_rem = 0;
                        self.state = ParserState::Ground;
                        self.finish_apc(events);
                    }
                    0x18 | 0x1a => {
                        self.apc_buf.clear();
                        self.utf8_rem = 0;
                        self.state = ParserState::Ground;
                        events.push(ApcEvent::Error(ApcError::Aborted));
                    }
                    _ => {
                        if self.apc_buf.len() >= TSP_APC_LIMIT {
                            self.apc_buf.clear();
                            self.utf8_rem = 0;
                            self.state = ParserState::ApcIgnore;
                            events.push(ApcEvent::Error(ApcError::FrameTooLarge {
                                limit: TSP_APC_LIMIT,
                            }));
                        } else {
                            self.update_utf8_state(b);
                            self.apc_buf.push(b);
                        }
                    }
                }
            }
            ParserState::ApcEsc => match b {
                b'\\' => {
                    self.state = ParserState::Ground;
                    self.finish_apc(events);
                }
                0x18 | 0x1a => {
                    self.apc_buf.clear();
                    self.state = ParserState::Ground;
                    events.push(ApcEvent::Error(ApcError::Aborted));
                }
                b'_' => {
                    self.apc_buf.clear();
                    self.utf8_rem = 0;
                    self.state = ParserState::ApcBody;
                    events.push(ApcEvent::Error(ApcError::Unterminated));
                }
                0x1b => {}
                _ => {
                    self.apc_buf.clear();
                    self.state = ParserState::Ground;
                    events.push(ApcEvent::Error(ApcError::Unterminated));
                    self.terminal_buf.push(0x1b);
                    self.terminal_buf.push(b);
                }
            },
            ParserState::ApcIgnore => {
                if self.is_c1_st(b) {
                    self.utf8_rem = 0;
                    self.state = ParserState::Ground;
                    return;
                }
                match b {
                    0x1b => {
                        self.utf8_rem = 0;
                        self.state = ParserState::ApcIgnoreEsc;
                    }
                    0x07 | 0x18 | 0x1a => {
                        self.utf8_rem = 0;
                        self.state = ParserState::Ground;
                    }
                    _ => {
                        self.update_utf8_state(b);
                    }
                }
            }
            ParserState::ApcIgnoreEsc => match b {
                b'\\' | 0x07 | 0x18 | 0x1a => {
                    self.state = ParserState::Ground;
                }
                b'_' => {
                    self.apc_buf.clear();
                    self.utf8_rem = 0;
                    self.state = ParserState::ApcBody;
                }
                0x1b => {}
                _ => {
                    self.state = ParserState::Ground;
                    self.terminal_buf.push(0x1b);
                    self.terminal_buf.push(b);
                }
            },
        }
    }

    fn is_c1_st(&self, b: u8) -> bool {
        b == 0x9c && self.utf8_rem == 0
    }

    fn update_utf8_state(&mut self, b: u8) {
        if self.utf8_rem > 0 {
            if (b & 0xc0) == 0x80 {
                self.utf8_rem -= 1;
                return;
            }
            self.utf8_rem = 0;
        }
        self.utf8_rem = match b {
            0xc2..=0xdf => 1,
            0xe0..=0xef => 2,
            0xf0..=0xf4 => 3,
            _ => 0,
        };
    }

    fn finish_apc(&mut self, events: &mut Vec<ApcEvent>) {
        let raw = std::mem::take(&mut self.apc_buf);
        if !raw.starts_with(b"tsp;") {
            if raw == b"tsp" {
                events.push(ApcEvent::Error(ApcError::MalformedHeader(
                    "missing verb separator after 'tsp'".to_string(),
                )));
            }
            return;
        }
        match self.parse_tsp_frame(&raw[4..]) {
            Ok(Some(msg)) => events.push(ApcEvent::Message(msg)),
            Ok(None) => {}
            Err(err) => events.push(ApcEvent::Error(err)),
        }
    }

    fn parse_tsp_frame(&mut self, rest: &[u8]) -> Result<Option<RawMessage>, ApcError> {
        let verb_end = rest
            .iter()
            .position(|&b| b == b';')
            .ok_or_else(|| ApcError::MalformedHeader("missing params separator".to_string()))?;
        let verb_bytes = &rest[..verb_end];
        let after_verb = &rest[verb_end + 1..];
        let params_end = after_verb
            .iter()
            .position(|&b| b == b';')
            .ok_or_else(|| ApcError::MalformedHeader("missing body separator".to_string()))?;
        let params_bytes = &after_verb[..params_end];
        let body = after_verb[params_end + 1..].to_vec();

        let verb = std::str::from_utf8(verb_bytes)
            .map_err(|_| ApcError::MalformedHeader("verb is not valid UTF-8".to_string()))?;
        if verb.is_empty()
            || !verb
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
        {
            return Err(ApcError::MalformedHeader(format!(
                "invalid verb token '{verb}'"
            )));
        }

        let params_str = std::str::from_utf8(params_bytes)
            .map_err(|_| ApcError::MalformedHeader("params are not valid UTF-8".to_string()))?;
        let mut params = parse_params(params_str)?;

        let limit = payload_limit_for_verb(verb);
        if let Some(chunk_spec) = params.remove("c") {
            let (id, idx, total) = parse_chunk_spec(&chunk_spec)?;
            if total == 1 {
                if body.len() > limit {
                    return Err(ApcError::PayloadTooLarge {
                        size: body.len(),
                        limit,
                    });
                }
                return Ok(Some(RawMessage {
                    verb: verb.to_string(),
                    params,
                    body,
                }));
            }
            return self.ingest_chunk(IncomingChunk {
                id,
                idx,
                total,
                verb,
                params,
                body,
                limit,
            });
        }

        if body.len() > limit {
            return Err(ApcError::PayloadTooLarge {
                size: body.len(),
                limit,
            });
        }

        Ok(Some(RawMessage {
            verb: verb.to_string(),
            params,
            body,
        }))
    }

    fn ingest_chunk(&mut self, chunk: IncomingChunk<'_>) -> Result<Option<RawMessage>, ApcError> {
        let IncomingChunk {
            id,
            idx,
            total,
            verb,
            params,
            body,
            limit,
        } = chunk;
        if !self.in_flight.contains_key(&id) {
            if self.in_flight.len() >= MAX_CONCURRENT_CHUNKS {
                return Err(ApcError::TooManyConcurrentChunks {
                    limit: MAX_CONCURRENT_CHUNKS,
                });
            }
            if body.len() > limit {
                return Err(ApcError::PayloadTooLarge {
                    size: body.len(),
                    limit,
                });
            }
            let param_bytes = checked_params_bytes(&params)?;
            let mut chunks = vec![None; total];
            let body_len = body.len();
            chunks[idx] = Some(body);
            self.in_flight.insert(
                id,
                ChunkAssembly {
                    verb: verb.to_string(),
                    params,
                    param_bytes,
                    total,
                    received: 1,
                    total_bytes: body_len,
                    chunks,
                },
            );
            return Ok(None);
        }

        let merge_result: Result<bool, ApcError> = {
            let assembly = self
                .in_flight
                .get_mut(&id)
                .expect("checked contains_key above");
            if assembly.total != total || assembly.verb != verb {
                return Err(ApcError::ChunkMismatch { id });
            }
            if assembly.chunks[idx].is_some() {
                return Err(ApcError::DuplicateChunk { id, index: idx });
            }
            let next_total = match assembly.total_bytes.checked_add(body.len()) {
                Some(n) if n <= limit => n,
                Some(n) => {
                    self.in_flight.remove(&id);
                    return Err(ApcError::PayloadTooLarge { size: n, limit });
                }
                None => {
                    self.in_flight.remove(&id);
                    return Err(ApcError::PayloadTooLarge {
                        size: usize::MAX,
                        limit,
                    });
                }
            };
            merge_assembly_params(assembly, idx, params).map(|()| {
                assembly.chunks[idx] = Some(body);
                assembly.received += 1;
                assembly.total_bytes = next_total;
                assembly.received == assembly.total
            })
        };

        let is_complete = match merge_result {
            Ok(done) => done,
            Err(err) => {
                self.in_flight.remove(&id);
                return Err(err);
            }
        };
        if !is_complete {
            return Ok(None);
        }

        let assembly = self.in_flight.remove(&id).expect("assembly present");
        let mut checked_total: usize = 0;
        for chunk in &assembly.chunks {
            let len = chunk.as_ref().map_or(0, Vec::len);
            checked_total = checked_total
                .checked_add(len)
                .filter(|&n| n <= limit)
                .ok_or(ApcError::PayloadTooLarge {
                    size: assembly.total_bytes,
                    limit,
                })?;
        }

        let mut assembled = Vec::with_capacity(checked_total);
        for chunk in assembly.chunks.into_iter().flatten() {
            assembled.extend_from_slice(&chunk);
        }

        Ok(Some(RawMessage {
            verb: assembly.verb,
            params: assembly.params,
            body: assembled,
        }))
    }
}

fn checked_params_bytes(params: &BTreeMap<String, String>) -> Result<usize, ApcError> {
    if params.len() > MAX_HEADER_PARAMS {
        return Err(ApcError::MalformedHeader(format!(
            "too many header parameters (limit {MAX_HEADER_PARAMS})"
        )));
    }
    let mut total = 0usize;
    for (k, v) in params {
        total = total
            .checked_add(k.len())
            .and_then(|n| n.checked_add(v.len()))
            .filter(|&n| n <= MAX_ASSEMBLY_PARAM_BYTES)
            .ok_or_else(|| {
                ApcError::MalformedHeader(format!(
                    "header parameter bytes exceeded limit ({MAX_ASSEMBLY_PARAM_BYTES})"
                ))
            })?;
    }
    Ok(total)
}

fn merge_assembly_params(
    assembly: &mut ChunkAssembly,
    idx: usize,
    params: BTreeMap<String, String>,
) -> Result<(), ApcError> {
    for (k, v) in params {
        if let Some(existing) = assembly.params.get(&k) {
            if idx == 0 {
                let old_bytes = k.len().saturating_add(existing.len());
                let new_bytes = k.len().saturating_add(v.len());
                let next = assembly
                    .param_bytes
                    .saturating_sub(old_bytes)
                    .checked_add(new_bytes)
                    .filter(|&n| n <= MAX_ASSEMBLY_PARAM_BYTES)
                    .ok_or_else(|| {
                        ApcError::MalformedHeader(format!(
                            "chunked header parameter bytes exceeded limit ({MAX_ASSEMBLY_PARAM_BYTES})"
                        ))
                    })?;
                assembly.param_bytes = next;
                assembly.params.insert(k, v);
            }
        } else {
            if assembly.params.len() >= MAX_HEADER_PARAMS {
                return Err(ApcError::MalformedHeader(format!(
                    "chunked header parameter count exceeded limit ({MAX_HEADER_PARAMS})"
                )));
            }
            let entry_bytes = k.len().checked_add(v.len()).ok_or_else(|| {
                ApcError::MalformedHeader(format!(
                    "chunked header parameter bytes exceeded limit ({MAX_ASSEMBLY_PARAM_BYTES})"
                ))
            })?;
            let next = assembly
                .param_bytes
                .checked_add(entry_bytes)
                .filter(|&n| n <= MAX_ASSEMBLY_PARAM_BYTES)
                .ok_or_else(|| {
                    ApcError::MalformedHeader(format!(
                        "chunked header parameter bytes exceeded limit ({MAX_ASSEMBLY_PARAM_BYTES})"
                    ))
                })?;
            assembly.param_bytes = next;
            assembly.params.insert(k, v);
        }
    }
    Ok(())
}

fn payload_limit_for_verb(verb: &str) -> usize {
    if verb == "blob" {
        MAX_BLOB_BASE64_BYTES
    } else {
        MAX_JSON_BYTES
    }
}

fn parse_params(params_str: &str) -> Result<BTreeMap<String, String>, ApcError> {
    let mut map = BTreeMap::new();
    if params_str.is_empty() {
        return Ok(map);
    }
    for pair in params_str.split(',') {
        if map.len() >= MAX_HEADER_PARAMS {
            return Err(ApcError::MalformedHeader(format!(
                "too many header parameters (limit {MAX_HEADER_PARAMS})"
            )));
        }
        let (key, val) = pair
            .split_once('=')
            .ok_or_else(|| ApcError::MalformedHeader(format!("parameter '{pair}' missing '='")))?;
        if key.is_empty()
            || !key
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
        {
            return Err(ApcError::MalformedHeader(format!(
                "invalid parameter key '{key}'"
            )));
        }
        map.insert(key.to_string(), val.to_string());
    }
    Ok(map)
}

fn parse_chunk_spec(spec: &str) -> Result<(String, usize, usize), ApcError> {
    let mut parts = spec.split('/');
    let id = parts
        .next()
        .filter(|s| !s.is_empty() && s.len() <= MAX_CHUNK_ID_LEN)
        .ok_or_else(|| ApcError::InvalidChunkHeader(format!("invalid chunk id in '{spec}'")))?;
    let idx_str = parts
        .next()
        .ok_or_else(|| ApcError::InvalidChunkHeader(format!("missing chunk index in '{spec}'")))?;
    let total_str = parts
        .next()
        .ok_or_else(|| ApcError::InvalidChunkHeader(format!("missing chunk total in '{spec}'")))?;
    if parts.next().is_some() {
        return Err(ApcError::InvalidChunkHeader(format!(
            "extra '/' components in '{spec}'"
        )));
    }
    let idx = idx_str
        .parse::<usize>()
        .map_err(|_| ApcError::InvalidChunkHeader(format!("invalid chunk index '{idx_str}'")))?;
    let total = total_str
        .parse::<usize>()
        .map_err(|_| ApcError::InvalidChunkHeader(format!("invalid chunk total '{total_str}'")))?;
    if total == 0 || total > MAX_CHUNKS_PER_MSG {
        return Err(ApcError::InvalidChunkHeader(format!(
            "chunk total {total} out of range 1..={MAX_CHUNKS_PER_MSG}"
        )));
    }
    if idx >= total {
        return Err(ApcError::InvalidChunkHeader(format!(
            "chunk index {idx} must be < total {total}"
        )));
    }
    Ok((id.to_string(), idx, total))
}

/// Encodes an outbound TSP APC frame (`ESC _ tsp;<verb>;<params>;<body> ESC \`).
#[must_use]
pub fn encode_reply(verb: &str, params: &[(&str, &str)], body: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(16 + verb.len() + body.len());
    out.extend_from_slice(b"\x1b_tsp;");
    out.extend_from_slice(verb.as_bytes());
    out.push(b';');
    for (i, (k, v)) in params.iter().enumerate() {
        if i > 0 {
            out.push(b',');
        }
        out.extend_from_slice(k.as_bytes());
        out.push(b'=');
        out.extend_from_slice(v.as_bytes());
    }
    out.push(b';');
    out.extend_from_slice(body);
    out.extend_from_slice(b"\x1b\\");
    out
}

/// Encodes an outbound [`HelloPayload`] handshake reply frame.
#[must_use]
pub fn encode_hello(payload: &HelloPayload) -> Vec<u8> {
    let body = serde_json::to_vec(&payload.to_json()).unwrap_or_default();
    encode_reply("hello", &[], &body)
}

/// Encodes an outbound [`WireEvent`] targeting `surface_id`.
#[must_use]
pub fn encode_event(surface_id: &str, event: &WireEvent) -> Vec<u8> {
    let body = serde_json::to_vec(&event.to_json()).unwrap_or_default();
    encode_reply("event", &[("s", surface_id)], &body)
}

/// Encodes a potentially large payload into one or more chunked APC frames.
#[must_use]
pub fn encode_chunked(
    verb: &str,
    params: &[(&str, &str)],
    chunk_id: &str,
    body: &[u8],
    max_chunk_body: usize,
) -> Vec<Vec<u8>> {
    let step = max_chunk_body.clamp(1, TSP_APC_LIMIT.saturating_sub(256));
    if body.len() <= step {
        return vec![encode_reply(verb, params, body)];
    }
    let total = body.len().div_ceil(step);
    let mut frames = Vec::with_capacity(total);
    for (idx, slice) in body.chunks(step).enumerate() {
        let c_val = format!("{chunk_id}/{idx}/{total}");
        let mut frame_params = Vec::with_capacity(params.len() + 1);
        frame_params.push(("c", c_val.as_str()));
        if idx == 0 {
            frame_params.extend_from_slice(params);
        }
        frames.push(encode_reply(verb, &frame_params, slice));
    }
    frames
}
