// 측정 전용 할당 추적기. `--features memstat` 로 빌드할 때만 포함된다 (배포 WASM 에는 없음)
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
struct Count;
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
fn add(n: usize) {
    let v = LIVE.fetch_add(n, Relaxed) + n;
    PEAK.fetch_max(v, Relaxed);
}
unsafe impl GlobalAlloc for Count {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let p = System.alloc(l);
        if !p.is_null() {
            add(l.size())
        }
        p
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        System.dealloc(p, l);
        LIVE.fetch_sub(l.size(), Relaxed);
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        let q = System.realloc(p, l, n);
        if !q.is_null() {
            if n > l.size() {
                add(n - l.size())
            } else {
                LIVE.fetch_sub(l.size() - n, Relaxed);
            }
        }
        q
    }
}
#[global_allocator]
static A: Count = Count;
/// 0: 현재 살아 있는 바이트, 1: 직전 호출 이후 최고치 (읽으면 현재값으로 초기화)
#[no_mangle]
pub extern "C" fn hp_memstat(which: u32) -> usize {
    if which == 0 {
        LIVE.load(Relaxed)
    } else {
        PEAK.swap(LIVE.load(Relaxed), Relaxed)
    }
}
