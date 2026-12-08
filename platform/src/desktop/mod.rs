//! What the window library does not give, on the systems other than macOS: the pasteboard,
//! file panels, links, the reduce-motion setting, where the pointer is, the screens, and on
//! Windows the window's menu bar. Each answers as `system`, `files`, `panel` and `menu` ask.
//!
//! What a system does not have answers with nothing (`None`, an empty list, `false`) or, where
//! a call can fail for a reason the caller may show, with a message.

pub(crate) mod clipboard;
pub(crate) mod files;
pub(crate) mod motion;
pub(crate) mod screens;
#[cfg(target_os = "windows")]
pub(crate) mod win_drop;
#[cfg(target_os = "windows")]
pub(crate) mod win_menu;
