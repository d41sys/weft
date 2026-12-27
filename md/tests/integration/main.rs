//! Consolidated integration tests for `md`.

#![forbid(unsafe_code)]

#[path = "../common/mod.rs"]
mod common;

mod adversarial;
mod blocks;
mod clipboard;
mod code;
mod components;
mod diagrams;
mod extended;
mod images;
mod languages;
mod math;
mod options;
mod prose;
mod repair;
mod reveal;
mod safety;
mod select;
mod selection_action;
mod streaming;
mod styles;
mod table;
