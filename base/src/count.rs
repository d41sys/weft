//! A global allocator that counts: install it in the binary to have the heap in a frame
//! record (`--trace`) and in `Runtime::memory`.
//!
//! ```ignore
//! #[global_allocator]
//! static ALLOC: weft_base::CountingAlloc = weft_base::CountingAlloc;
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

// SAFETY: every call is the system allocator's own, with the same arguments; the counters
// only observe.
unsafe impl GlobalAlloc for CountingAlloc {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let p = unsafe { System.alloc(layout) };
        if !p.is_null() {
            grew(layout.size());
        }
        p
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        let p = unsafe { System.alloc_zeroed(layout) };
        if !p.is_null() {
            grew(layout.size());
        }
        p
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) };
        LIVE.fetch_sub(layout.size(), Relaxed);
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[global_allocator]
    static ALLOC: CountingAlloc = CountingAlloc;

    const BIG: usize = 64 << 20;

    /// The two tests hold 64 MiB each and read process-wide counts: one at a time.
    static ONE_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());

    /// What is held is counted while it is held, the peak remembers it, and freeing it gives
    /// the bytes back. Other threads of the test run allocate a little, hence the slack.
    #[test]
    fn counts_what_is_held_and_gives_it_back() {
        let _one = ONE_AT_A_TIME
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let before = heap_use().expect("the allocator counts in this test run");
        let held = vec![1u8; BIG];
        let during = heap_use().unwrap();
        assert!(during.live >= before.live.saturating_sub(1 << 20) + BIG as u64 - (1 << 20));
        assert!(during.peak >= BIG as u64);
        assert!(during.allocations > before.allocations);
        drop(held);
        let after = heap_use().unwrap();
        assert!(
            during.live.saturating_sub(after.live) >= BIG as u64 - (1 << 20),
            "the bytes come back: {during:?} then {after:?}"
        );
        assert!(after.peak >= BIG as u64, "the peak stays");
    }

    /// A buffer that grows is counted at its new size, one that shrinks at its new size.
    #[test]
    fn a_reallocation_changes_the_count_by_the_difference() {
        let _one = ONE_AT_A_TIME
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut v: Vec<u8> = Vec::with_capacity(1 << 10);
        let a = heap_use().unwrap().live;
        v.reserve_exact(BIG);
        let b = heap_use().unwrap().live;
        assert!(b.saturating_sub(a) >= BIG as u64 - (1 << 20), "{a} -> {b}");
        v.shrink_to(1 << 10);
        let c = heap_use().unwrap().live;
        assert!(b.saturating_sub(c) >= BIG as u64 - (1 << 20), "{b} -> {c}");
    }
}
