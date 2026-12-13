//! Stateful TSP v1 document model, surface trees, verified blob store, and stylesheet store.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use serde_json::Value;

use crate::apc::{RawMessage, encode_event, encode_hello};
use crate::base64::{self, Base64Error, MAX_BLOB_BYTES};
use crate::protocol::{
    FrameBatch, FrameOp, HelloPayload, NodeKind, OpenSurface, ProtocolError, Region, RevealAlign,
    ScrollStep, SurfaceMode, TSP_CREDITS, TextMode, TspVerb, WireEvent,
};
use crate::sha256;

/// Maximum number of nodes permitted in a single [`Surface`].
pub const MAX_NODES: usize = 4_000;

/// Maximum tree depth permitted in a [`Surface`] (root nodes have depth `1`).
pub const MAX_DEPTH: usize = 48;

/// Maximum UTF-8 byte length of text stored on a single [`SurfaceNode`] (1 MiB).
pub const MAX_NODE_TEXT_BYTES: usize = 1024 * 1024;

/// Maximum total decoded bytes stored across all blobs in [`BlobStore`] (64 MiB).
pub const MAX_BLOBS_BYTES: usize = 64 * 1024 * 1024;

/// Maximum number of stylesheets stored in [`StyleSheetStore`].
pub const MAX_SHEETS: usize = 64;

/// Maximum UTF-8 byte size of a single stylesheet (64 KiB).
pub const MAX_SHEET_BYTES: usize = 64 * 1024;

/// Maximum number of open surfaces allowed in a [`TspDocument`].
pub const MAX_SURFACES: usize = 64;

/// Error returned when applying a TSP message or mutation fails validation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DocumentError {
    /// Wire verb is unknown or unsupported.
    UnknownVerb(String),
    /// JSON payload could not be parsed or failed schema validation.
    Protocol(ProtocolError),
    /// Target surface identifier was not found.
    SurfaceNotFound(String),
    /// Opening another surface would exceed [`MAX_SURFACES`].
    TooManySurfaces {
        /// Configured surface cap.
        limit: usize,
    },
    /// Surface has no remaining flow-control credits for new frames.
    CreditsExhausted {
        /// Surface identifier.
        surface_id: String,
    },
    /// Node identifier is empty.
    EmptyNodeId,
    /// Node identifier already exists on the surface.
    DuplicateNodeId(String),
    /// Target node identifier does not exist on the surface.
    NodeNotFound(String),
    /// Adding a node would exceed [`MAX_NODES`].
    TooManyNodes {
        /// Configured node cap.
        limit: usize,
    },
    /// Adding or moving a node would exceed [`MAX_DEPTH`].
    MaxDepthExceeded {
        /// Resulting depth that violated the cap.
        depth: usize,
        /// Configured depth cap.
        limit: usize,
    },
    /// Moving a node under itself or one of its descendants would form a cycle.
    CycleDetected {
        /// Node being moved.
        node_id: String,
        /// Illegal target parent.
        target_parent: String,
    },
    /// Node text mutation would exceed [`MAX_NODE_TEXT_BYTES`].
    TextTooLarge {
        /// Resulting byte length.
        bytes: usize,
        /// Configured byte cap.
        limit: usize,
    },
    /// Base64 decoding failed on a blob upload.
    Base64(Base64Error),
    /// Blob SHA-256 hex digest header was missing or malformed.
    InvalidBlobDigest(String),
    /// Decoded blob SHA-256 digest did not match the declared digest.
    BlobDigestMismatch {
        /// Declared digest hex.
        expected: String,
        /// Computed digest hex.
        actual: String,
    },
    /// Storing the blob would exceed [`MAX_BLOB_BYTES`] or [`MAX_BLOBS_BYTES`].
    BlobBudgetExceeded {
        /// Requested byte count.
        requested: usize,
        /// Remaining or maximum budget.
        limit: usize,
    },
    /// Stylesheet count would exceed [`MAX_SHEETS`].
    TooManySheets {
        /// Configured sheet cap.
        limit: usize,
    },
    /// Stylesheet source exceeds [`MAX_SHEET_BYTES`].
    SheetTooLarge {
        /// Byte size of the rejected stylesheet.
        bytes: usize,
        /// Configured byte cap.
        limit: usize,
    },
}

impl fmt::Display for DocumentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownVerb(v) => write!(f, "unknown TSP verb '{v}'"),
            Self::Protocol(e) => write!(f, "protocol error: {e}"),
            Self::SurfaceNotFound(id) => write!(f, "surface '{id}' not found"),
            Self::TooManySurfaces { limit } => {
                write!(f, "open surface count exceeded limit ({limit})")
            }
            Self::CreditsExhausted { surface_id } => {
                write!(f, "frame credits exhausted for surface '{surface_id}'")
            }
            Self::EmptyNodeId => f.write_str("node id must not be empty"),
            Self::DuplicateNodeId(id) => write!(f, "duplicate node id '{id}'"),
            Self::NodeNotFound(id) => write!(f, "node '{id}' not found"),
            Self::TooManyNodes { limit } => write!(f, "node count exceeded limit ({limit})"),
            Self::MaxDepthExceeded { depth, limit } => {
                write!(f, "tree depth {depth} exceeds limit ({limit})")
            }
            Self::CycleDetected {
                node_id,
                target_parent,
            } => write!(
                f,
                "cannot move node '{node_id}' under descendant or self '{target_parent}'"
            ),
            Self::TextTooLarge { bytes, limit } => {
                write!(f, "node text ({bytes} bytes) exceeds limit ({limit} bytes)")
            }
            Self::Base64(e) => write!(f, "blob base64 error: {e}"),
            Self::InvalidBlobDigest(s) => write!(f, "invalid blob sha256 digest '{s}'"),
            Self::BlobDigestMismatch { expected, actual } => {
                write!(f, "blob digest mismatch: expected {expected}, got {actual}")
            }
            Self::BlobBudgetExceeded { requested, limit } => write!(
                f,
                "blob size ({requested} bytes) exceeds remaining budget ({limit} bytes)"
            ),
            Self::TooManySheets { limit } => write!(f, "stylesheet count exceeded limit ({limit})"),
            Self::SheetTooLarge { bytes, limit } => {
                write!(
                    f,
                    "stylesheet ({bytes} bytes) exceeds limit ({limit} bytes)"
                )
            }
        }
    }
}

impl std::error::Error for DocumentError {}

impl From<ProtocolError> for DocumentError {
    fn from(value: ProtocolError) -> Self {
        Self::Protocol(value)
    }
}

impl From<Base64Error> for DocumentError {
    fn from(value: Base64Error) -> Self {
        Self::Base64(value)
    }
}

/// Verified binary blob stored in [`BlobStore`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BlobEntry {
    /// Verified 32-byte SHA-256 digest.
    pub digest: [u8; 32],
    /// Declared MIME type (e.g. `"image/png"`).
    pub mime: String,
    /// Decoded raw bytes.
    pub bytes: Vec<u8>,
}

/// Content-addressed, SHA-256 verified binary blob store bounded by [`MAX_BLOBS_BYTES`].
#[derive(Clone, Debug, Default)]
pub struct BlobStore {
    entries: BTreeMap<String, BlobEntry>,
    total_bytes: usize,
}

impl BlobStore {
    /// Creates an empty [`BlobStore`].
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Decodes Base64 `encoded`, verifies its SHA-256 digest, and stores the blob.
    ///
    /// Rejects payloads exceeding [`MAX_BLOB_BYTES`] or remaining [`MAX_BLOBS_BYTES`] budget
    /// before allocating the decoded buffer.
    pub fn insert_base64(
        &mut self,
        expected_sha256: &str,
        mime: impl Into<String>,
        encoded: &[u8],
    ) -> Result<[u8; 32], DocumentError> {
        let expected = sha256::parse_digest(expected_sha256)
            .ok_or_else(|| DocumentError::InvalidBlobDigest(expected_sha256.to_string()))?;
        let key = sha256::to_hex(&expected);
        let existing_len = self.entries.get(&key).map_or(0, |e| e.bytes.len());
        let remaining = MAX_BLOBS_BYTES
            .saturating_sub(self.total_bytes.saturating_sub(existing_len))
            .min(MAX_BLOB_BYTES);

        let bytes = base64::decode_bounded(encoded, remaining).map_err(|err| match err {
            Base64Error::TooLarge {
                estimated_bytes,
                max_bytes,
            } => DocumentError::BlobBudgetExceeded {
                requested: estimated_bytes,
                limit: max_bytes,
            },
            other => DocumentError::Base64(other),
        })?;

        self.insert_verified(expected, key, mime.into(), bytes)
    }

    /// Verifies `bytes` against `expected_sha256` and stores the blob.
    pub fn insert_bytes(
        &mut self,
        expected_sha256: &str,
        mime: impl Into<String>,
        bytes: Vec<u8>,
    ) -> Result<[u8; 32], DocumentError> {
        let expected = sha256::parse_digest(expected_sha256)
            .ok_or_else(|| DocumentError::InvalidBlobDigest(expected_sha256.to_string()))?;
        let key = sha256::to_hex(&expected);
        let existing_len = self.entries.get(&key).map_or(0, |e| e.bytes.len());
        let remaining = MAX_BLOBS_BYTES
            .saturating_sub(self.total_bytes.saturating_sub(existing_len))
            .min(MAX_BLOB_BYTES);
        if bytes.len() > remaining {
            return Err(DocumentError::BlobBudgetExceeded {
                requested: bytes.len(),
                limit: remaining,
            });
        }
        self.insert_verified(expected, key, mime.into(), bytes)
    }

    fn insert_verified(
        &mut self,
        expected: [u8; 32],
        key: String,
        mime: String,
        bytes: Vec<u8>,
    ) -> Result<[u8; 32], DocumentError> {
        let actual = sha256::digest(&bytes);
        if !sha256::constant_time_eq(&actual, &expected) {
            return Err(DocumentError::BlobDigestMismatch {
                expected: key,
                actual: sha256::to_hex(&actual),
            });
        }
        let new_len = bytes.len();
        if let Some(prev) = self.entries.insert(
            key,
            BlobEntry {
                digest: actual,
                mime,
                bytes,
            },
        ) {
            self.total_bytes = self.total_bytes.saturating_sub(prev.bytes.len());
        }
        self.total_bytes = self.total_bytes.saturating_add(new_len);
        Ok(actual)
    }

    /// Looks up a stored blob by bare 64-character hex or `"sha256:<hex>"`.
    #[must_use]
    pub fn get(&self, sha256_spec: &str) -> Option<&BlobEntry> {
        let digest = sha256::parse_digest(sha256_spec)?;
        let key = sha256::to_hex(&digest);
        self.entries.get(&key)
    }

    /// Removes a stored blob and reclaims its byte budget.
    pub fn remove(&mut self, sha256_spec: &str) -> bool {
        let Some(digest) = sha256::parse_digest(sha256_spec) else {
            return false;
        };
        let key = sha256::to_hex(&digest);
        if let Some(prev) = self.entries.remove(&key) {
            self.total_bytes = self.total_bytes.saturating_sub(prev.bytes.len());
            true
        } else {
            false
        }
    }

    /// Total decoded bytes currently retained in the store.
    #[must_use]
    pub fn total_bytes(&self) -> usize {
        self.total_bytes
    }

    /// Number of blobs stored.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` when no blobs are stored.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// Session stylesheet store bounded by [`MAX_SHEETS`] and [`MAX_SHEET_BYTES`].
#[derive(Clone, Debug, Default)]
pub struct StyleSheetStore {
    sheets: BTreeMap<String, String>,
}

impl StyleSheetStore {
    /// Creates an empty [`StyleSheetStore`].
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Inserts or replaces a stylesheet by identifier.
    pub fn upsert(&mut self, id: impl Into<String>, source: String) -> Result<(), DocumentError> {
        if source.len() > MAX_SHEET_BYTES {
            return Err(DocumentError::SheetTooLarge {
                bytes: source.len(),
                limit: MAX_SHEET_BYTES,
            });
        }
        let id = id.into();
        if !self.sheets.contains_key(&id) && self.sheets.len() >= MAX_SHEETS {
            return Err(DocumentError::TooManySheets { limit: MAX_SHEETS });
        }
        self.sheets.insert(id, source);
        Ok(())
    }

    /// Retrieves a stylesheet's text by identifier.
    #[must_use]
    pub fn get(&self, id: &str) -> Option<&str> {
        self.sheets.get(id).map(String::as_str)
    }

    /// Removes a stylesheet by identifier.
    pub fn remove(&mut self, id: &str) -> bool {
        self.sheets.remove(id).is_some()
    }

    /// Number of stored stylesheets.
    #[must_use]
    pub fn len(&self) -> usize {
        self.sheets.len()
    }

    /// Returns `true` when no stylesheets are stored.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.sheets.is_empty()
    }
}

/// A single node inside a [`Surface`] tree.
#[derive(Clone, Debug, PartialEq)]
pub struct SurfaceNode {
    /// Unique identifier within the owning surface.
    pub id: String,
    /// Semantic kind of this node.
    pub kind: NodeKind,
    /// Optional parent node identifier (`None` for root nodes).
    pub parent: Option<String>,
    /// Ordered child node identifiers.
    pub children: Vec<String>,
    /// Optional surface region tag.
    pub region: Option<Region>,
    /// Arbitrary JSON properties attached to the node.
    pub props: BTreeMap<String, Value>,
    /// UTF-8 text content of the node (capped at [`MAX_NODE_TEXT_BYTES`]).
    pub text: String,
}

/// Retained node tree and flow-control state for a single TSP surface.
#[derive(Clone, Debug)]
pub struct Surface {
    /// Surface identifier.
    pub id: String,
    /// Surface presentation mode.
    pub mode: SurfaceMode,
    /// Primary surface region.
    pub region: Region,
    /// Optional surface title.
    pub title: Option<String>,
    /// Optional requested terminal width in cells.
    pub cols: Option<u16>,
    /// Optional requested terminal height in cells.
    pub rows: Option<u16>,
    /// Ordered root node identifiers.
    pub roots: Vec<String>,
    /// Retained nodes indexed by identifier.
    pub nodes: BTreeMap<String, SurfaceNode>,
    /// Currently focused node identifier, if any.
    pub focused: Option<String>,
    /// Most recent reveal request (`(node_id, align)`).
    pub last_revealed: Option<(String, RevealAlign)>,
    /// Most recent scroll request (`(node_id, step)`).
    pub last_scroll: Option<(String, ScrollStep)>,
    /// Whether rendering updates are currently suspended.
    pub suspended: bool,
    /// Highest settled frame sequence number.
    pub settled_seq: u64,
    /// Number of unsettled frames currently consuming credits.
    pub credits_in_flight: u32,
    /// Maximum concurrent unsettled frames allowed (defaults to [`TSP_CREDITS`]).
    pub max_credits: u32,
}

impl Surface {
    /// Creates a new empty [`Surface`] from an [`OpenSurface`] descriptor.
    #[must_use]
    pub fn new(open: OpenSurface) -> Self {
        Self {
            id: open.id,
            mode: open.mode,
            region: open.region,
            title: open.title,
            cols: open.cols,
            rows: open.rows,
            roots: Vec::new(),
            nodes: BTreeMap::new(),
            focused: None,
            last_revealed: None,
            last_scroll: None,
            suspended: false,
            settled_seq: 0,
            credits_in_flight: 0,
            max_credits: TSP_CREDITS,
        }
    }

    /// Consumes one flow-control credit, failing if [`Self::credits_in_flight`] reached [`Self::max_credits`].
    pub fn consume_credit(&mut self) -> Result<(), DocumentError> {
        if self.credits_in_flight >= self.max_credits {
            return Err(DocumentError::CreditsExhausted {
                surface_id: self.id.clone(),
            });
        }
        self.credits_in_flight += 1;
        Ok(())
    }

    /// Releases `count` flow-control credits and constructs the corresponding [`WireEvent::Credit`].
    pub fn grant_credit(&mut self, count: u32) -> WireEvent {
        self.credits_in_flight = self.credits_in_flight.saturating_sub(count);
        WireEvent::Credit {
            granted: count,
            settled_seq: self.settled_seq,
        }
    }

    /// Returns the 1-based depth of `node_id` (`1` for root nodes), or `None` if absent.
    #[must_use]
    pub fn node_depth(&self, node_id: &str) -> Option<usize> {
        let mut depth = 0usize;
        let mut cur = Some(node_id);
        while let Some(id) = cur {
            let node = self.nodes.get(id)?;
            depth += 1;
            if depth > MAX_DEPTH + 1 {
                return Some(depth);
            }
            cur = node.parent.as_deref();
        }
        Some(depth)
    }

    /// Computes the height of the subtree rooted at `node_id` (`0` for a leaf) iteratively.
    #[must_use]
    pub fn subtree_height(&self, node_id: &str) -> usize {
        let mut max_h = 0usize;
        let mut stack: Vec<(&str, usize)> = vec![(node_id, 0)];
        while let Some((cur_id, h)) = stack.pop() {
            if h > max_h {
                max_h = h;
            }
            if let Some(node) = self.nodes.get(cur_id) {
                for child in &node.children {
                    stack.push((child.as_str(), h + 1));
                }
            }
        }
        max_h
    }

    /// Atomically applies a batch of [`FrameOp`]s; on any error, the surface remains unchanged.
    pub fn apply_ops(&mut self, ops: &[FrameOp]) -> Result<Option<u64>, DocumentError> {
        let mut staged = self.clone();
        let mut settled = None;
        for op in ops {
            if let FrameOp::Settle { seq } = op {
                settled = Some(*seq);
            }
            staged.apply_op(op)?;
        }
        *self = staged;
        Ok(settled)
    }

    /// Applies a single [`FrameOp`] to this surface.
    pub fn apply_op(&mut self, op: &FrameOp) -> Result<(), DocumentError> {
        match op {
            FrameOp::Add {
                id,
                parent,
                index,
                kind,
                region,
                props,
                text,
            } => {
                if id.is_empty() {
                    return Err(DocumentError::EmptyNodeId);
                }
                if self.nodes.contains_key(id) {
                    return Err(DocumentError::DuplicateNodeId(id.clone()));
                }
                if self.nodes.len() >= MAX_NODES {
                    return Err(DocumentError::TooManyNodes { limit: MAX_NODES });
                }
                if let Some(t) = text
                    && t.len() > MAX_NODE_TEXT_BYTES
                {
                    return Err(DocumentError::TextTooLarge {
                        bytes: t.len(),
                        limit: MAX_NODE_TEXT_BYTES,
                    });
                }
                if let Some(parent_id) = parent {
                    let parent_depth = self
                        .node_depth(parent_id)
                        .ok_or_else(|| DocumentError::NodeNotFound(parent_id.clone()))?;
                    let new_depth = parent_depth + 1;
                    if new_depth > MAX_DEPTH {
                        return Err(DocumentError::MaxDepthExceeded {
                            depth: new_depth,
                            limit: MAX_DEPTH,
                        });
                    }
                    let parent_node = self
                        .nodes
                        .get_mut(parent_id)
                        .expect("parent verified present");
                    let pos = index.map_or(parent_node.children.len(), |i| {
                        i.min(parent_node.children.len())
                    });
                    parent_node.children.insert(pos, id.clone());
                } else {
                    let pos = index.map_or(self.roots.len(), |i| i.min(self.roots.len()));
                    self.roots.insert(pos, id.clone());
                }
                self.nodes.insert(
                    id.clone(),
                    SurfaceNode {
                        id: id.clone(),
                        kind: *kind,
                        parent: parent.clone(),
                        children: Vec::new(),
                        region: *region,
                        props: props.clone(),
                        text: text.clone().unwrap_or_default(),
                    },
                );
                Ok(())
            }
            FrameOp::Set { id, props } => {
                let node = self
                    .nodes
                    .get_mut(id)
                    .ok_or_else(|| DocumentError::NodeNotFound(id.clone()))?;
                for (k, v) in props {
                    if v.is_null() {
                        node.props.remove(k);
                    } else {
                        node.props.insert(k.clone(), v.clone());
                    }
                }
                Ok(())
            }
            FrameOp::Text { id, mode, text } => {
                let node = self
                    .nodes
                    .get_mut(id)
                    .ok_or_else(|| DocumentError::NodeNotFound(id.clone()))?;
                match mode {
                    TextMode::Replace => {
                        if text.len() > MAX_NODE_TEXT_BYTES {
                            return Err(DocumentError::TextTooLarge {
                                bytes: text.len(),
                                limit: MAX_NODE_TEXT_BYTES,
                            });
                        }
                        node.text.clear();
                        node.text.push_str(text);
                    }
                    TextMode::Append => {
                        let new_len = node.text.len().saturating_add(text.len());
                        if new_len > MAX_NODE_TEXT_BYTES {
                            return Err(DocumentError::TextTooLarge {
                                bytes: new_len,
                                limit: MAX_NODE_TEXT_BYTES,
                            });
                        }
                        node.text.push_str(text);
                    }
                    TextMode::Prepend => {
                        let new_len = node.text.len().saturating_add(text.len());
                        if new_len > MAX_NODE_TEXT_BYTES {
                            return Err(DocumentError::TextTooLarge {
                                bytes: new_len,
                                limit: MAX_NODE_TEXT_BYTES,
                            });
                        }
                        node.text.insert_str(0, text);
                    }
                }
                Ok(())
            }
            FrameOp::Splice {
                id,
                start,
                delete,
                insert,
            } => {
                let node = self
                    .nodes
                    .get_mut(id)
                    .ok_or_else(|| DocumentError::NodeNotFound(id.clone()))?;
                let char_count = node.text.chars().count();
                let start_char = (*start).min(char_count);
                let end_char = start_char.saturating_add(*delete).min(char_count);
                let start_byte = char_to_byte_index(&node.text, start_char);
                let end_byte = char_to_byte_index(&node.text, end_char);
                let removed = end_byte.saturating_sub(start_byte);
                let new_len = node
                    .text
                    .len()
                    .saturating_sub(removed)
                    .saturating_add(insert.len());
                if new_len > MAX_NODE_TEXT_BYTES {
                    return Err(DocumentError::TextTooLarge {
                        bytes: new_len,
                        limit: MAX_NODE_TEXT_BYTES,
                    });
                }
                node.text.replace_range(start_byte..end_byte, insert);
                Ok(())
            }
            FrameOp::Move { id, parent, index } => {
                if !self.nodes.contains_key(id) {
                    return Err(DocumentError::NodeNotFound(id.clone()));
                }
                if let Some(new_parent) = parent {
                    if !self.nodes.contains_key(new_parent) {
                        return Err(DocumentError::NodeNotFound(new_parent.clone()));
                    }
                    if new_parent == id || self.is_ancestor(id, new_parent) {
                        return Err(DocumentError::CycleDetected {
                            node_id: id.clone(),
                            target_parent: new_parent.clone(),
                        });
                    }
                    let new_parent_depth = self
                        .node_depth(new_parent)
                        .expect("new_parent verified present");
                    let height = self.subtree_height(id);
                    let max_resulting_depth = new_parent_depth + 1 + height;
                    if max_resulting_depth > MAX_DEPTH {
                        return Err(DocumentError::MaxDepthExceeded {
                            depth: max_resulting_depth,
                            limit: MAX_DEPTH,
                        });
                    }
                }

                // Detach from current parent or roots.
                let old_parent = self.nodes.get(id).and_then(|n| n.parent.clone());
                if let Some(old_p) = old_parent {
                    if let Some(p_node) = self.nodes.get_mut(&old_p) {
                        p_node.children.retain(|c| c != id);
                    }
                } else {
                    self.roots.retain(|r| r != id);
                }

                // Attach to new parent or roots.
                if let Some(new_p) = parent {
                    let p_node = self
                        .nodes
                        .get_mut(new_p)
                        .expect("new_parent verified present");
                    let pos = index.map_or(p_node.children.len(), |i| i.min(p_node.children.len()));
                    p_node.children.insert(pos, id.clone());
                } else {
                    let pos = index.map_or(self.roots.len(), |i| i.min(self.roots.len()));
                    self.roots.insert(pos, id.clone());
                }
                if let Some(node) = self.nodes.get_mut(id) {
                    node.parent = parent.clone();
                }
                Ok(())
            }
            FrameOp::Del { id } => {
                let old_parent = self
                    .nodes
                    .get(id)
                    .ok_or_else(|| DocumentError::NodeNotFound(id.clone()))?
                    .parent
                    .clone();
                if let Some(old_p) = old_parent {
                    if let Some(p_node) = self.nodes.get_mut(&old_p) {
                        p_node.children.retain(|c| c != id);
                    }
                } else {
                    self.roots.retain(|r| r != id);
                }

                let mut to_remove = vec![id.clone()];
                let mut removed = BTreeSet::new();
                while let Some(cur) = to_remove.pop() {
                    if let Some(node) = self.nodes.remove(&cur) {
                        removed.insert(cur);
                        to_remove.extend(node.children);
                    }
                }
                if let Some(focused) = &self.focused
                    && removed.contains(focused)
                {
                    self.focused = None;
                }
                Ok(())
            }
            FrameOp::Settle { seq } => {
                self.settled_seq = *seq;
                self.credits_in_flight = self.credits_in_flight.saturating_sub(1);
                Ok(())
            }
            FrameOp::Focus { id } => {
                if let Some(target) = id
                    && !self.nodes.contains_key(target)
                {
                    return Err(DocumentError::NodeNotFound(target.clone()));
                }
                self.focused = id.clone();
                Ok(())
            }
            FrameOp::Reveal { id, align } => {
                if !self.nodes.contains_key(id) {
                    return Err(DocumentError::NodeNotFound(id.clone()));
                }
                self.last_revealed = Some((id.clone(), *align));
                Ok(())
            }
            FrameOp::Scroll { id, step } => {
                if !self.nodes.contains_key(id) {
                    return Err(DocumentError::NodeNotFound(id.clone()));
                }
                self.last_scroll = Some((id.clone(), *step));
                Ok(())
            }
            FrameOp::Suspend => {
                self.suspended = true;
                Ok(())
            }
            FrameOp::Resume => {
                self.suspended = false;
                Ok(())
            }
        }
    }

    /// Returns `true` if `ancestor_id` appears in `descendant_id`'s parent chain.
    fn is_ancestor(&self, ancestor_id: &str, descendant_id: &str) -> bool {
        let mut cur = self
            .nodes
            .get(descendant_id)
            .and_then(|n| n.parent.as_deref());
        let mut steps = 0usize;
        while let Some(id) = cur {
            if id == ancestor_id {
                return true;
            }
            steps += 1;
            if steps > MAX_NODES {
                break;
            }
            cur = self.nodes.get(id).and_then(|n| n.parent.as_deref());
        }
        false
    }
}

/// Top-level TSP v1 session state holding open surfaces, blobs, and stylesheets.
#[derive(Clone, Debug)]
pub struct TspDocument {
    /// Open surfaces keyed by surface identifier.
    pub surfaces: BTreeMap<String, Surface>,
    /// Verified binary blob store.
    pub blobs: BlobStore,
    /// Session stylesheet store.
    pub stylesheets: StyleSheetStore,
    /// Default viewport width advertised in `hello` replies.
    pub default_cols: u16,
    /// Default viewport height advertised in `hello` replies.
    pub default_rows: u16,
}

impl Default for TspDocument {
    fn default() -> Self {
        Self::new(80, 24)
    }
}

impl TspDocument {
    /// Creates a new [`TspDocument`] with the given host cell dimensions.
    #[must_use]
    pub fn new(cols: u16, rows: u16) -> Self {
        Self {
            surfaces: BTreeMap::new(),
            blobs: BlobStore::new(),
            stylesheets: StyleSheetStore::new(),
            default_cols: cols.max(1),
            default_rows: rows.max(1),
        }
    }

    /// Applies a decoded [`RawMessage`] to the document and returns outbound APC replies.
    pub fn apply_message(&mut self, msg: &RawMessage) -> Result<Vec<Vec<u8>>, DocumentError> {
        let verb = msg
            .parsed_verb()
            .ok_or_else(|| DocumentError::UnknownVerb(msg.verb.clone()))?;

        match verb {
            TspVerb::Query => {
                let hello = HelloPayload::default_v1(self.default_cols, self.default_rows);
                Ok(vec![encode_hello(&hello)])
            }
            TspVerb::Open => {
                let val: Value = if msg.body.is_empty() {
                    Value::Object(serde_json::Map::new())
                } else {
                    serde_json::from_slice(&msg.body)
                        .map_err(|e| ProtocolError(format!("invalid open JSON: {e}")))?
                };
                let open = OpenSurface::from_json(&val, msg.param("s"))?;
                if !self.surfaces.contains_key(&open.id) && self.surfaces.len() >= MAX_SURFACES {
                    return Err(DocumentError::TooManySurfaces {
                        limit: MAX_SURFACES,
                    });
                }
                let surface_id = open.id.clone();
                if let Some(existing) = self.surfaces.get_mut(&surface_id) {
                    existing.mode = open.mode;
                    existing.region = open.region;
                    existing.title = open.title;
                    existing.cols = open.cols;
                    existing.rows = open.rows;
                } else {
                    self.surfaces.insert(surface_id, Surface::new(open));
                }
                Ok(Vec::new())
            }
            TspVerb::Frame => {
                let surface_id = msg.param("s").unwrap_or("default");
                let surface = self
                    .surfaces
                    .get_mut(surface_id)
                    .ok_or_else(|| DocumentError::SurfaceNotFound(surface_id.to_string()))?;
                let val: Value = serde_json::from_slice(&msg.body)
                    .map_err(|e| ProtocolError(format!("invalid frame JSON: {e}")))?;
                let batch = FrameBatch::from_json(&val)?;

                surface.consume_credit()?;
                match surface.apply_ops(&batch.ops) {
                    Ok(Some(settled_seq)) => {
                        let reply = encode_event(
                            surface_id,
                            &WireEvent::Credit {
                                granted: 1,
                                settled_seq,
                            },
                        );
                        Ok(vec![reply])
                    }
                    Ok(None) => Ok(Vec::new()),
                    Err(err) => {
                        // Roll back the credit consumed by a rejected atomic frame.
                        surface.credits_in_flight = surface.credits_in_flight.saturating_sub(1);
                        Err(err)
                    }
                }
            }
            TspVerb::StyleSheet => {
                let id = msg.param("id").unwrap_or("default");
                let source = std::str::from_utf8(&msg.body)
                    .map_err(|_| ProtocolError("stylesheet body must be valid UTF-8".to_string()))?
                    .to_string();
                self.stylesheets.upsert(id, source)?;
                Ok(Vec::new())
            }
            TspVerb::Blob => {
                let sha = msg
                    .param("sha256")
                    .or_else(|| msg.param("id"))
                    .ok_or_else(|| {
                        DocumentError::InvalidBlobDigest("missing sha256 param".to_string())
                    })?;
                let mime = msg.param("mime").unwrap_or("application/octet-stream");
                self.blobs.insert_base64(sha, mime, &msg.body)?;
                Ok(Vec::new())
            }
            TspVerb::Close => {
                let surface_id = msg.param("s").unwrap_or("default");
                self.surfaces.remove(surface_id);
                Ok(Vec::new())
            }
        }
    }
}

fn char_to_byte_index(s: &str, char_idx: usize) -> usize {
    if char_idx == 0 {
        return 0;
    }
    s.char_indices()
        .nth(char_idx)
        .map_or(s.len(), |(byte_idx, _)| byte_idx)
}
