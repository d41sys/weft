//! JSONL wire session recorder and bounded replay tape for TSP streams.

use std::fmt;
use std::fs::File;
use std::io::{self, BufRead, BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};

use serde_json::{Map, Value};

use crate::apc::MAX_JSON_BYTES;
use crate::base64::{self, Base64Error};

/// Maximum number of wire records loaded by [`ReplayTape`].
pub const MAX_REPLAY_RECORDS: usize = 100_000;

/// Direction of a recorded wire packet relative to the host.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WireDir {
    /// Bytes received by the host from the PTY/client program.
    In,
    /// Bytes sent by the host back to the PTY/client program.
    Out,
}

impl WireDir {
    /// Canonical wire string (`"in"` or `"out"`).
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::In => "in",
            Self::Out => "out",
        }
    }

    /// Parses `"in"` or `"out"` into a [`WireDir`].
    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "in" => Some(Self::In),
            "out" => Some(Self::Out),
            _ => None,
        }
    }
}

/// Error returned while recording or loading a JSONL wire tape.
#[derive(Debug)]
pub enum RecordError {
    /// Underlying filesystem or stream I/O error.
    Io(io::Error),
    /// A JSONL record line exceeded [`MAX_JSON_BYTES`].
    LineTooLarge {
        /// Line number (1-based).
        line: usize,
        /// Configured byte limit.
        limit: usize,
    },
    /// Total record count exceeded [`MAX_REPLAY_RECORDS`].
    TooManyRecords {
        /// Configured record count limit.
        limit: usize,
    },
    /// A line could not be parsed as a valid [`WireRecord`] JSON object.
    MalformedLine {
        /// Line number (1-based).
        line: usize,
        /// Parse error description.
        message: String,
    },
    /// Base64 payload decoding failed.
    Base64(Base64Error),
}

impl fmt::Display for RecordError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(e) => write!(f, "record I/O error: {e}"),
            Self::LineTooLarge { line, limit } => {
                write!(f, "tape line {line} exceeded {limit} bytes")
            }
            Self::TooManyRecords { limit } => {
                write!(f, "tape record count exceeded limit ({limit})")
            }
            Self::MalformedLine { line, message } => {
                write!(f, "malformed tape line {line}: {message}")
            }
            Self::Base64(e) => write!(f, "record base64 error: {e}"),
        }
    }
}

impl std::error::Error for RecordError {}

impl From<io::Error> for RecordError {
    fn from(value: io::Error) -> Self {
        Self::Io(value)
    }
}

impl From<Base64Error> for RecordError {
    fn from(value: Base64Error) -> Self {
        Self::Base64(value)
    }
}

/// Single timestamped wire record persisted as one JSONL line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WireRecord {
    /// Timestamp in milliseconds relative to session start.
    pub ts_ms: u64,
    /// Traffic direction (`in` or `out`).
    pub dir: WireDir,
    /// Standard Base64-encoded raw wire bytes.
    pub bytes_b64: String,
    /// Optional decoded TSP verb tag for diagnostics.
    pub verb: Option<String>,
}

impl WireRecord {
    /// Builds a [`WireRecord`] by Base64-encoding `raw` bytes.
    #[must_use]
    pub fn from_bytes(ts_ms: u64, dir: WireDir, raw: &[u8], verb: Option<&str>) -> Self {
        Self {
            ts_ms,
            dir,
            bytes_b64: base64::encode(raw),
            verb: verb.map(str::to_string),
        }
    }

    /// Decodes [`Self::bytes_b64`] back into raw wire bytes.
    pub fn payload_bytes(&self) -> Result<Vec<u8>, Base64Error> {
        base64::decode(self.bytes_b64.as_bytes())
    }

    /// Serializes this record as a single compact JSON line (without trailing newline).
    #[must_use]
    pub fn to_jsonl_line(&self) -> String {
        let mut obj = Map::new();
        obj.insert("ts_ms".to_string(), Value::from(self.ts_ms));
        obj.insert(
            "dir".to_string(),
            Value::String(self.dir.as_str().to_string()),
        );
        obj.insert(
            "bytes_b64".to_string(),
            Value::String(self.bytes_b64.clone()),
        );
        if let Some(v) = &self.verb {
            obj.insert("verb".to_string(), Value::String(v.clone()));
        }
        serde_json::to_string(&Value::Object(obj)).unwrap_or_default()
    }

    /// Parses one JSONL line bounded by [`MAX_JSON_BYTES`].
    pub fn from_jsonl_line(line: &str, line_no: usize) -> Result<Self, RecordError> {
        if line.len() > MAX_JSON_BYTES {
            return Err(RecordError::LineTooLarge {
                line: line_no,
                limit: MAX_JSON_BYTES,
            });
        }
        let val: Value = serde_json::from_str(line).map_err(|e| RecordError::MalformedLine {
            line: line_no,
            message: e.to_string(),
        })?;
        let obj = val.as_object().ok_or_else(|| RecordError::MalformedLine {
            line: line_no,
            message: "expected JSON object".to_string(),
        })?;
        let ts_ms =
            obj.get("ts_ms")
                .and_then(Value::as_u64)
                .ok_or_else(|| RecordError::MalformedLine {
                    line: line_no,
                    message: "missing u64 'ts_ms'".to_string(),
                })?;
        let dir_str =
            obj.get("dir")
                .and_then(Value::as_str)
                .ok_or_else(|| RecordError::MalformedLine {
                    line: line_no,
                    message: "missing string 'dir'".to_string(),
                })?;
        let dir = WireDir::parse(dir_str).ok_or_else(|| RecordError::MalformedLine {
            line: line_no,
            message: format!("invalid dir '{dir_str}'"),
        })?;
        let bytes_b64 = obj
            .get("bytes_b64")
            .and_then(Value::as_str)
            .ok_or_else(|| RecordError::MalformedLine {
                line: line_no,
                message: "missing string 'bytes_b64'".to_string(),
            })?
            .to_string();
        let verb = obj.get("verb").and_then(Value::as_str).map(str::to_string);
        Ok(Self {
            ts_ms,
            dir,
            bytes_b64,
            verb,
        })
    }
}

/// Streaming JSONL writer for capturing live TSP wire sessions.
pub struct TapeRecorder {
    writer: Box<dyn Write + Send>,
}

impl fmt::Debug for TapeRecorder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TapeRecorder").finish_non_exhaustive()
    }
}

impl TapeRecorder {
    /// Opens or creates a JSONL tape file at `path`.
    pub fn create(path: impl AsRef<Path>) -> Result<Self, RecordError> {
        let file = File::create(path)?;
        Ok(Self {
            writer: Box::new(BufWriter::new(file)),
        })
    }

    /// Wraps an arbitrary [`Write`] sink for in-memory or custom recording.
    #[must_use]
    pub fn from_writer(writer: Box<dyn Write + Send>) -> Self {
        Self { writer }
    }

    /// Writes one [`WireRecord`] line to the tape.
    pub fn record_entry(&mut self, record: &WireRecord) -> Result<(), RecordError> {
        let line = record.to_jsonl_line();
        self.writer.write_all(line.as_bytes())?;
        self.writer.write_all(b"\n")?;
        Ok(())
    }

    /// Encodes `raw` bytes and appends a [`WireRecord`] line to the tape.
    pub fn record(
        &mut self,
        ts_ms: u64,
        dir: WireDir,
        raw: &[u8],
        verb: Option<&str>,
    ) -> Result<(), RecordError> {
        let entry = WireRecord::from_bytes(ts_ms, dir, raw, verb);
        self.record_entry(&entry)
    }

    /// Flushes buffered tape bytes to the underlying writer.
    pub fn flush(&mut self) -> Result<(), RecordError> {
        self.writer.flush()?;
        Ok(())
    }
}

/// Loaded JSONL session tape for deterministic replay.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReplayTape {
    /// Recorded wire entries in chronological order.
    pub records: Vec<WireRecord>,
}

impl ReplayTape {
    /// Loads a [`ReplayTape`] from a file on disk with bounded per-line reads.
    pub fn load(path: impl AsRef<Path>) -> Result<Self, RecordError> {
        let file = File::open(path)?;
        Self::from_jsonl_reader(BufReader::new(file))
    }

    /// Parses a [`ReplayTape`] from an in-memory JSONL string.
    pub fn from_jsonl_str(source: &str) -> Result<Self, RecordError> {
        Self::from_jsonl_reader(source.as_bytes())
    }

    /// Parses a [`ReplayTape`] from any [`BufRead`], bounding every line to [`MAX_JSON_BYTES`]
    /// before allocating the full line buffer.
    pub fn from_jsonl_reader<R: BufRead>(mut reader: R) -> Result<Self, RecordError> {
        let mut records = Vec::new();
        let mut line_no = 0usize;
        let mut buf = Vec::new();
        let max_with_nl = MAX_JSON_BYTES.saturating_add(2) as u64;

        loop {
            buf.clear();
            let n = (&mut reader)
                .take(max_with_nl)
                .read_until(b'\n', &mut buf)?;
            if n == 0 {
                break;
            }
            line_no += 1;
            let trimmed_len = trim_line_ending(&buf).len();
            if trimmed_len > MAX_JSON_BYTES {
                return Err(RecordError::LineTooLarge {
                    line: line_no,
                    limit: MAX_JSON_BYTES,
                });
            }
            let slice = trim_line_ending(&buf);
            if slice.is_empty() {
                continue;
            }
            if records.len() >= MAX_REPLAY_RECORDS {
                return Err(RecordError::TooManyRecords {
                    limit: MAX_REPLAY_RECORDS,
                });
            }
            let line_str = std::str::from_utf8(slice).map_err(|e| RecordError::MalformedLine {
                line: line_no,
                message: format!("invalid UTF-8: {e}"),
            })?;
            records.push(WireRecord::from_jsonl_line(line_str, line_no)?);
        }

        Ok(Self { records })
    }

    /// Serializes all records in this tape back into JSONL format.
    #[must_use]
    pub fn to_jsonl(&self) -> String {
        let mut out = String::new();
        for rec in &self.records {
            out.push_str(&rec.to_jsonl_line());
            out.push('\n');
        }
        out
    }
}

fn trim_line_ending(bytes: &[u8]) -> &[u8] {
    let mut end = bytes.len();
    while end > 0 && (bytes[end - 1] == b'\n' || bytes[end - 1] == b'\r') {
        end -= 1;
    }
    &bytes[..end]
}

/// Reads the optional development wire-recording path from `WEFT_TSP_RECORD`.
///
/// Always uses [`weft_base::dev::var_os`] so release builds ignore environment switches.
#[must_use]
pub fn record_path_from_env() -> Option<PathBuf> {
    let val = weft_base::dev::var_os("WEFT_TSP_RECORD")?;
    if val.is_empty() {
        None
    } else {
        Some(PathBuf::from(val))
    }
}
