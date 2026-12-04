//! A global allocator that counts: install it in the binary to have the heap in a frame
//! record (`--trace`) and in `Runtime::memory`.
//!
//! ```ignore
//! #[global_allocator]
//! static ALLOC: weft::CountingAlloc = weft::CountingAlloc;
//! ```
//!
//! It passes every call to the system's allocator and adds two atomic operations to it, so it
//! is cheap enough to leave in. The counts are the process's, for every thread.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
static CALLS: AtomicU64 = AtomicU64::new(0);

/// The system's allocator that counts the bytes it hands out.
pub struct CountingAlloc;

fn grew(by: usize) {
    CALLS.fetch_add(1, Relaxed);
    let now = LIVE.fetch_add(by, Relaxed) + by;
    PEAK.fetch_max(now, Relaxed);
}

// SAFETY: every call delegates directly to `std::alloc::System` with identical arguments; the
// atomic counters only observe allocation sizes and never alter memory safety invariants.
unsafe impl GlobalAlloc for CountingAlloc {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // SAFETY: caller upholds `GlobalAlloc::alloc` preconditions for `layout`.
        let p = unsafe { System.alloc(layout) };
        if !p.is_null() {
            grew(layout.size());
        }
        p
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        // SAFETY: caller upholds `GlobalAlloc::alloc_zeroed` preconditions for `layout`.
        let p = unsafe { System.alloc_zeroed(layout) };
        if !p.is_null() {
            grew(layout.size());
        }
        p
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: caller guarantees `ptr` was allocated by this allocator with `layout`.
        unsafe { System.dealloc(ptr, layout) };
        LIVE.fetch_sub(layout.size(), Relaxed);
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        // SAFETY: caller guarantees `ptr` was allocated by this allocator with `layout` and
        // `new_size` satisfies `GlobalAlloc::realloc` preconditions.
        let p = unsafe { System.realloc(ptr, layout, new_size) };
        if !p.is_null() {
            if new_size >= layout.size() {
                grew(new_size - layout.size());
            } else {
                LIVE.fetch_sub(layout.size() - new_size, Relaxed);
            }
        }
        p
    }
}

/// What the counting allocator has seen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HeapUse {
    /// Bytes allocated and not yet freed.
    pub live: u64,
    /// The most `live` has been.
    pub peak: u64,
    /// Allocations made (and reallocations that grew).
    pub allocations: u64,
}

/// The heap now, or `None` when `CountingAlloc` is not the program's allocator.
pub fn heap_use() -> Option<HeapUse> {
    let allocations = CALLS.load(Relaxed);
    (allocations > 0).then(|| HeapUse {
        live: LIVE.load(Relaxed) as u64,
        peak: PEAK.load(Relaxed) as u64,
        allocations,
    })
}
