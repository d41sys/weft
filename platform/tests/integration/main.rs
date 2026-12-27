//! Consolidated integration tests for `platform`.

#![forbid(unsafe_code)]

mod first_frame;
#[cfg(not(target_family = "wasm"))]
mod gpu_memory;
#[cfg(target_os = "macos")]
mod metal_native;
#[cfg(not(target_family = "wasm"))]
mod paths_gpu;
mod video_frames;
#[cfg(not(target_family = "wasm"))]
mod wide_color;
