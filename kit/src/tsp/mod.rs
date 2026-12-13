//! Terminal Surface Protocol v1 host renderer, state model, and allowlisted `el`/CSS adapter.
//!
//! Provides:
//! - [`TspHostModel`] and [`TspNodeState`] coordinating [`weft_tsp::ApcParser`],
//!   [`weft_tsp::TspDocument`], [`crate::AnsiTerminalModel`], bounded local widget state pruned
//!   on `Close`/`Del`, and a bounded outbound PTY event queue.
//! - [`TerminalSurfaces`] and [`TerminalSurfacesLabels`] mapping all 77 [`weft_tsp::NodeKind`]
//!   variants onto native `weft-core`, `weft-md`, and `weft-kit` widgets across
//!   [`weft_tsp::SurfaceMode::Inline`], [`weft_tsp::SurfaceMode::Screen`] (`main`, `dock`,
//!   `aside`, `layer`), and [`weft_tsp::SurfaceMode::Flow`].
//! - Allowlisted safe HTML (`el`) and scoped CSS parsers ([`parse_el_tree`], [`parse_el_json`],
//!   [`parse_scoped_css`], [`parse_inline_style`], [`resolve_el_css`]) with strict pre-allocation
//!   bounds suitable for untrusted terminal payloads and fuzzing.

mod el;
mod host;
mod view;

pub use el::{
    CssDecl, CssDisplay, CssParseError, CssRule, CssSelector, ElNode, ElParseError, ElTag,
    MAX_CSS_BYTES, MAX_CSS_DECLS_PER_RULE, MAX_CSS_RULES, MAX_EL_ATTRS, MAX_EL_BYTES,
    MAX_EL_CHILDREN, MAX_EL_DEPTH, MAX_EL_NODES, ResolvedCss, ScopedStyleSheet, parse_css_color,
    parse_el_json, parse_el_tree, parse_inline_style, parse_scoped_css, resolve_el_css,
};
pub use host::{
    MAX_CACHED_PICTURES, MAX_CACHED_SUBMODELS, MAX_OUTBOUND_EVENTS, MAX_UI_STATE_ENTRIES,
    TspHostModel, TspNodeState,
};
pub use view::{
    BlockSlotFn, MAX_RENDER_DEPTH, MAX_RENDER_NODES, TerminalSurfaces, TerminalSurfacesLabels,
};
