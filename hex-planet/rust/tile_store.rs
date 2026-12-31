// 타일 배열 보관소: 생성 결과의 타일 배열은 이 모듈 메모리가 원본이고 JS는 뷰로 읽고 쓴다.
// 세계를 만들 때마다 새 인스턴스를 쓴다. 뷰는 모든 할당이 끝난 뒤에 만들므로 끊기지 않는다.
#![allow(static_mut_refs)]
static mut KEEP: Vec<Vec<u64>> = Vec::new();
#[no_mangle]
pub extern "C" fn tile_alloc(bytes: usize) -> *mut u8 {
    unsafe {
        let mut v = vec![0u64; (bytes + 7) / 8];
        let p = v.as_mut_ptr() as *mut u8;
        KEEP.push(v);
        p
    }
}
