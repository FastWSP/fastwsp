//! The memory a worker holds, read by the reader `Options::memory` takes: this binary's own global
//! allocator counts the bytes in use, as a caller's can. A fold of D5 held by a worker keeps what
//! its first call grew through the next, and gives it all back when the worker ends. One test,
//! alone in its binary, so no other test's bytes are counted.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Duration;

use fastwsp::ground::seed::Seed;
use fastwsp::law::table::{Keep, Role};
use fastwsp::make::data::{from_rule, ObservedFold, Points};
use fastwsp_host::worker::{start_worker, Options};

struct Counting;

static IN_USE: AtomicU64 = AtomicU64::new(0);

// SAFETY: each call passes its arguments to the system allocator unchanged and only counts.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let p = unsafe { System.alloc(layout) };
        if !p.is_null() {
            IN_USE.fetch_add(layout.size() as u64, Relaxed);
        }
        p
    }

    unsafe fn dealloc(&self, p: *mut u8, layout: Layout) {
        unsafe { System.dealloc(p, layout) };
        IN_USE.fetch_sub(layout.size() as u64, Relaxed);
    }
}

#[global_allocator]
static COUNTING: Counting = Counting;

#[test]
fn a_fold_held_by_a_worker_stays_until_it_ends() {
    let before = IN_USE.load(Relaxed);
    let worker = start_worker(
        |_| {
            let table = from_rule("D5", Some(Seed(20261204))).unwrap();
            let Points::Classes(points) = table.points else {
                unreachable!("D5 is a table of classes")
            };
            let fold = ObservedFold::new(&table.domain, &table.classes, Keep::All).unwrap();
            (points, fold)
        },
        // Only each call's first and last sample: the samples a call has taken are held when its end
        // is read, and how many it takes before then follows its time, so a slow first call would
        // end some bytes above a quicker second.
        Options::new()
            .every(Duration::MAX)
            .memory(|| IN_USE.load(Relaxed)),
    )
    .unwrap();
    let start = worker.measure().memory;
    assert!(start.grew.unwrap() > 0, "the job made its table: {start:?}");
    let mut held = Vec::new();
    for _ in 0..2 {
        let answer = worker
            .call(|(points, fold), tools| {
                for _ in 0..20 {
                    tools.core(|| fold.add_all(points, Role::Aim)).unwrap();
                }
            })
            .unwrap();
        let memory = answer.measure.memory;
        assert_eq!(
            memory.grew,
            Some(memory.end.unwrap() as i64 - memory.start.unwrap() as i64)
        );
        held.push(memory.end.unwrap());
    }
    // The first call's fold holds its 512 distinct inputs, about 190 KB, and keeps them through the
    // second, which adds the same points again and so grows it by only a few bytes.
    let first = held[0] - start.end.unwrap();
    assert!(first > 64 * 1024, "the first call's fold is held: {held:?}");
    assert!(
        held[1] >= held[0] && held[1] - held[0] < 4096,
        "the second call's keeps it: {held:?}"
    );
    worker.end();
    drop(worker);
    let after = IN_USE.load(Relaxed);
    // What std keeps of a thread once it has ended is a few hundred bytes at most.
    assert!(
        after.saturating_sub(before) < 4096,
        "given back: {before} before, {held:?} held, {after} after"
    );
}
