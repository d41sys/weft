//! Terminal Surface Protocol v1 (`weft-tsp`): streaming APC framing, protocol wire types,
//! stateful document/surface model, VT500/ANSI screen, ShellViz playback model, and wire
//! session recording.

#![forbid(unsafe_code)]

pub mod ansi;
pub mod apc;
pub mod base64;
pub mod document;
pub mod protocol;
pub mod record;
pub mod sha256;
pub mod shell_viz;

pub use ansi::{
    AnsiColor, AnsiScreen, Cell, CellAttrs, MAX_COLS, MAX_CSI_PARAMS, MAX_CSI_SUBPARAMS,
    MAX_INTERNED_LINKS, MAX_OSC_LEN, MAX_ROWS, MAX_SCROLLBACK, PromptMark, StyledLine, StyledSpan,
};
pub use apc::{
    ApcError, ApcEvent, ApcParser, MAX_ASSEMBLY_PARAM_BYTES, MAX_BLOB_BASE64_BYTES, MAX_BLOB_BYTES,
    MAX_CHUNKS_PER_MSG, MAX_CONCURRENT_CHUNKS, MAX_HEADER_PARAMS, MAX_JSON_BYTES, RawMessage,
    TSP_APC_LIMIT, encode_chunked, encode_event, encode_hello, encode_reply,
};
pub use base64::Base64Error;
pub use document::{
    BlobEntry, BlobStore, DocumentError, MAX_BLOBS_BYTES, MAX_DEPTH, MAX_NODE_TEXT_BYTES,
    MAX_NODES, MAX_SHEET_BYTES, MAX_SHEETS, MAX_SURFACES, StyleSheetStore, Surface, SurfaceNode,
    TspDocument,
};
pub use protocol::{
    Capability, FrameBatch, FrameOp, HelloPayload, MAX_OPS_PER_FRAME, NodeKind, OpenSurface,
    ProtocolError, Region, RevealAlign, ScrollStep, SurfaceMode, TSP_CREDITS, TSP_VERSION,
    TextMode, TspVerb, WireEvent,
};
pub use record::{
    MAX_REPLAY_RECORDS, RecordError, ReplayTape, TapeRecorder, WireDir, WireRecord,
    record_path_from_env,
};
pub use sha256::Sha256;
pub use shell_viz::{
    MAX_PLAYBACK_SPEED, MAX_SHELL_VIZ_ROWS, MIN_PLAYBACK_SPEED, PlaybackState, ShellState,
    ShellVizEffect, ShellVizLayers, ShellVizMode, ShellVizPresentation, ShellVizRow,
    ShellVizSegment, ShellVizWatch, TRAIL_DURATION_MS,
};
