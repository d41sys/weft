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

/// Process-level physical memory reported by the operating system (bytes).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ProcessMemory {
    /// Current physical footprint (dirty + compressed + GPU graphics footprint on macOS; RSS on Linux).
    pub footprint: u64,
    /// Lifetime peak physical footprint (peak RSS/HWM on Linux).
    pub footprint_peak: u64,
    /// Current resident set size (RSS).
    pub resident: u64,
    /// Graphics / GPU memory accounted in the process footprint (macOS; 0 elsewhere).
    pub graphics: u64,
}

/// Queries the current process's OS-reported physical memory footprint.
pub fn process_memory() -> Option<ProcessMemory> {
    #[cfg(any(target_os = "macos", target_os = "ios"))]
    {
        #[repr(C)]
        #[derive(Default)]
        struct TaskVmInfo {
            virtual_size: u64,
            region_count: i32,
            page_size: i32,
            resident_size: u64,
            resident_size_peak: u64,
            device: u64,
            device_peak: u64,
            internal: u64,
            internal_peak: u64,
            external: u64,
            external_peak: u64,
            reusable: u64,
            reusable_peak: u64,
            purgeable_volatile_pmap: u64,
            purgeable_volatile_resident: u64,
            purgeable_volatile_virtual: u64,
            compressed: u64,
            compressed_peak: u64,
            compressed_lifetime: u64,
            phys_footprint: u64,
            min_address: u64,
            max_address: u64,
            ledger_phys_footprint_peak: i64,
            ledger_purgeable_nonvolatile: i64,
            ledger_purgeable_nonvolatile_compressed: i64,
            ledger_purgeable_volatile: i64,
            ledger_purgeable_volatile_compressed: i64,
            ledger_tag_network_nonvolatile: i64,
            ledger_tag_network_nonvolatile_compressed: i64,
            ledger_tag_network_volatile: i64,
            ledger_tag_network_volatile_compressed: i64,
            ledger_tag_media_footprint: i64,
            ledger_tag_media_footprint_compressed: i64,
            ledger_tag_media_nofootprint: i64,
            ledger_tag_media_nofootprint_compressed: i64,
            ledger_tag_graphics_footprint: i64,
            ledger_tag_graphics_footprint_compressed: i64,
            ledger_tag_graphics_nofootprint: i64,
            ledger_tag_graphics_nofootprint_compressed: i64,
            ledger_tag_neural_footprint: i64,
            ledger_tag_neural_footprint_compressed: i64,
            ledger_tag_neural_nofootprint: i64,
            ledger_tag_neural_nofootprint_compressed: i64,
            limit_bytes_remaining: u64,
            decompressions: i32,
            _pad: i32,
            ledger_swapins: i64,
            ledger_tag_neural_nofootprint_total: i64,
            ledger_tag_neural_nofootprint_peak: i64,
        }

        const TASK_VM_INFO: u32 = 22;
        const KERN_SUCCESS: i32 = 0;

        unsafe extern "C" {
            static mach_task_self_: u32;
            fn task_info(
                target_task: u32,
                flavor: u32,
                task_info_out: *mut u32,
                task_info_outcnt: *mut u32,
            ) -> i32;
        }

        let mut info = TaskVmInfo::default();
        let mut count = (size_of::<TaskVmInfo>() / size_of::<u32>()) as u32;
        // SAFETY: `info` is a valid, zero-initialized `TaskVmInfo` matching XNU's `task_vm_info`
        // ABI, `count` passes its exact `natural_t` word count, and `mach_task_self_` is the
        // current task port.
        let kr = unsafe {
            task_info(
                mach_task_self_,
                TASK_VM_INFO,
                (&raw mut info).cast::<u32>(),
                &raw mut count,
            )
        };
        if kr != KERN_SUCCESS {
            return None;
        }
        let peak = if info.ledger_phys_footprint_peak > 0 {
            info.ledger_phys_footprint_peak as u64
        } else {
            info.phys_footprint
        };
        let graphics = info.ledger_tag_graphics_footprint.max(0) as u64;
        Some(ProcessMemory {
            footprint: info.phys_footprint,
            footprint_peak: peak.max(info.phys_footprint),
            resident: info.resident_size,
            graphics,
        })
    }
    #[cfg(target_os = "linux")]
    {
        let status = std::fs::read_to_string("/proc/self/status").ok()?;
        let mut rss_kb = 0u64;
        let mut hwm_kb = 0u64;
        for line in status.lines() {
            if let Some(rest) = line.strip_prefix("VmRSS:") {
                rss_kb = rest
                    .split_whitespace()
                    .next()
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(0);
            } else if let Some(rest) = line.strip_prefix("VmHWM:") {
                hwm_kb = rest
                    .split_whitespace()
                    .next()
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(0);
            }
        }
        let rss = rss_kb * 1024;
        let peak = (hwm_kb * 1024).max(rss);
        Some(ProcessMemory {
            footprint: rss,
            footprint_peak: peak,
            resident: rss,
            graphics: 0,
        })
    }
    #[cfg(not(any(target_os = "macos", target_os = "ios", target_os = "linux")))]
    {
        None
    }
}
