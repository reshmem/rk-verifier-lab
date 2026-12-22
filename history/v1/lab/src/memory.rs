use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
static CURRENT: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
static REQUESTED: AtomicUsize = AtomicUsize::new(0);
pub fn begin() -> usize {
    let c = CURRENT.load(Relaxed);
    PEAK.store(c, Relaxed);
    REQUESTED.store(0, Relaxed);
    c
}
pub fn end(base: usize) -> (usize, usize) {
    (PEAK.load(Relaxed) - base, REQUESTED.load(Relaxed))
}
struct Meter;
fn record(n: usize) {
    let live = CURRENT.fetch_add(n, Relaxed) + n;
    PEAK.fetch_max(live, Relaxed);
    REQUESTED.fetch_add(n, Relaxed);
}
unsafe impl GlobalAlloc for Meter {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let p = unsafe { System.alloc(l) };
        if !p.is_null() {
            record(l.size())
        };
        p
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        let p = unsafe { System.alloc_zeroed(l) };
        if !p.is_null() {
            record(l.size())
        };
        p
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        CURRENT.fetch_sub(l.size(), Relaxed);
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        let r = unsafe { System.realloc(p, l, n) };
        if !r.is_null() {
            CURRENT.fetch_sub(l.size(), Relaxed);
            record(n)
        }
        r
    }
}
#[global_allocator]
static M: Meter = Meter;
