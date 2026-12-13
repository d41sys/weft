//! Generative UI standard library, streaming session, and native [`GenUiView`] renderer.
//!
//! Bridges [`weft_genui`] (streaming DSL parser, schema registry, reactive [`weft_genui::StateStore`],
//! form validation, and JSON surface wire interop) onto `weft-kit` widgets without modifying any
//! underlying chart or control module.
//!
//! Every user-visible string (validation copy, default button labels, fallback messages, and
//! studio headings) is supplied by the caller through [`GenUiLabels`].

#![forbid(unsafe_code)]

mod library;
mod view;

pub use library::{chat_kit_library, is_bound_component, standard_kit_library};
pub use view::{
    GenUiActionEvent, GenUiLabels, GenUiSession, GenUiView, MAX_ACTION_LOG, MAX_RENDER_DEPTH,
    MAX_RENDER_NODES,
};
