//! Tests for `CountingAlloc` in an isolated test binary so concurrent GPU/clipboard tests do
//! not perturb process-wide heap counters.

use weft_platform::{CountingAlloc, heap_use};

#[global_allocator]
static ALLOC: CountingAlloc = CountingAlloc;

const BIG: usize = 64 << 20;

static ONE_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());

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
