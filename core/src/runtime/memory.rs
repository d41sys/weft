//! What a runtime holds, by who owns it: the shaped text, the pictures, the glyph atlas, the
//! layer textures, the buffers the draw commands are uploaded in, and the heap as a whole when
//! the program has installed the counting allocator (`CountingAlloc`).
//!
//! The text and the pictures are the runtime's own and are known at any time. What is on the
//! GPU is known only to the window that draws: it tells the runtime after each frame
//! (`weft_platform::DrawReport`), so a run with no window has none of it (`gpu` is `None`).

use std::collections::HashSet;
use std::mem::size_of;

use serde_json::{Value, json};
use weft_gfx::GpuUse;
use weft_platform::HeapUse;
use weft_text::{GlyphPos, LineInfo, TextLayout};

use super::RuntimeCore;

/// The bytes a shaped layout takes: the layout itself, its lines and its glyphs.
fn layout_bytes(l: &TextLayout) -> u64 {
    (size_of::<TextLayout>()
        + l.lines.capacity() * size_of::<LineInfo>()
        + l.glyphs.capacity() * size_of::<GlyphPos>()) as u64
}

/// What the runtime holds, by owner (see the module). Sizes are bytes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Memory {
    /// Number of unique shaped text layouts retained by elements.
    pub text_layouts: u64,
    /// Estimated memory usage in bytes of retained shaped text layouts.
    pub text_bytes: u64,
    /// Number of decoded pictures retained in memory.
    pub pictures: u64,
    /// Memory usage in bytes of decoded pictures, including mip levels and frames.
    pub picture_bytes: u64,
    /// Elements in the kept tree.
    pub elements: u64,
    /// What the renderer holds on the GPU (atlas, layers, pictures, buffers), as of the last
    /// frame a window drew; `None` when none has.
    pub gpu: Option<GpuUse>,
    /// The heap of the whole process; `None` when the counting allocator is not installed.
    pub heap: Option<HeapUse>,
}

impl Memory {
    /// The report as JSON, by owner: `text`, `pictures`, `atlas`, `layers`, `buffers` (the last
    /// three, and the textures of `pictures`, `null` until a window has drawn), `elements` and
    /// `heap`.
    pub fn to_json(&self) -> Value {
        let gpu = self.gpu.as_ref();
        json!({
            "text": { "layouts": self.text_layouts, "bytes": self.text_bytes },
            "pictures": {
                "decoded": self.pictures,
                "bytes": self.picture_bytes,
                "gpu_textures": gpu.map(|g| g.image_textures),
                "gpu_bytes": gpu.map(|g| g.image_bytes),
            },
            "atlas": gpu.map(|g| json!({ "pages": g.atlas_pages, "bytes": g.atlas_bytes })),
            "layers": gpu.map(|g| json!({ "textures": g.pool_textures, "bytes": g.pool_bytes })),
            "buffers": gpu.map(|g| json!({ "bytes": g.buffer_bytes })),
            "elements": self.elements,
            "heap": self.heap.map(|h| json!({
                "live": h.live,
                "peak": h.peak,
                "allocations": h.allocations,
            })),
        })
    }
}

impl RuntimeCore {
    /// What the runtime holds, by owner (see [`Memory`]). It walks the elements: ask for it
    /// when a person looks, not every frame.
    pub fn memory(&self) -> Memory {
        let mut seen = HashSet::new();
        let mut text_bytes = 0;
        for l in self
            .nodes
            .iter()
            .flat_map(|n| n.cache.layouts())
            .filter(|l| seen.insert(std::sync::Arc::as_ptr(l)))
        {
            text_bytes += layout_bytes(l);
        }
        Memory {
            text_layouts: seen.len() as u64,
            text_bytes,
            pictures: self.pictures_decoded() as u64,
            picture_bytes: self.picture_cache_bytes() as u64,
            elements: self.nodes.len() as u64,
            gpu: self.gpu_use,
            heap: weft_platform::heap_use(),
        }
    }
}
