// 지형 결과의 타일 배열을 화면이 쓸 형식으로 바꿔 한 덩어리로 묶는다. JS 는 한 번 복사하고 뷰만 만든다
use crate::color_maps::WORLD_STORE;
use crate::core_defs::Col;
use std::sync::Mutex;

static PACK: Mutex<(Vec<u64>, Vec<u32>)> = Mutex::new((Vec::new(), Vec::new()));
// (World 열 번호, 형식 0 u8 · 1 i32 · 2 f32). 열 번호 usize::MAX 는 범람원.
const FP: usize = usize::MAX;
const COLS: [(usize, u32); 26] = [
    (11, 2),
    (32, 0),
    (6, 0),
    (7, 0),
    (8, 0),
    (9, 0),
    (4, 1),
    (5, 0),
    (10, 1),
    (14, 2),
    (21, 2),
    (35, 0),
    (1, 2),
    (33, 2),
    (0, 1),
    (38, 2),
    (FP, 2),
    (37, 2),
    (22, 2),
    (23, 2),
    (25, 2),
    (17, 2),
    (19, 2),
    (20, 2),
    (34, 0),
    (24, 2),
];
/// 범람원까지 계산해 묶는다. 돌려주는 값은 바이트 수. hp_rg_split 뒤에 부른다
#[no_mangle]
pub unsafe extern "C" fn hp_tile_pack(n: usize, k: usize, level: f64) -> usize {
    let mut fp = vec![0f64; n];
    crate::color_maps::hp_floodplain_run(n, k, level, fp.as_mut_ptr());
    let store = WORLD_STORE.lock().expect("world store mutex poisoned");
    let mut pack = PACK.lock().expect("tile pack store poisoned");
    pack.0.clear();
    pack.1.clear();
    for &(id, kind) in COLS.iter() {
        // JS 형식 배열 변환과 같게: 정수는 버림 후 하위 비트
        let v: Vec<f64> = if id == FP {
            fp.clone()
        } else {
            match &store[id] {
                Col::U8(a) => a.iter().map(|&x| x as f64).collect(),
                Col::I32(a) => a.iter().map(|&x| x as f64).collect(),
                Col::F32(a) => a.iter().map(|&x| x as f64).collect(),
                Col::F64(a) => a.clone(),
            }
        };
        let at = pack.0.len();
        let size = if kind == 0 { 1 } else { 4 };
        pack.0.resize(at + (v.len() * size + 7) / 8, 0);
        let p = pack.0.as_mut_ptr().add(at);
        for (i, &x) in v.iter().enumerate() {
            match kind {
                0 => *(p as *mut u8).add(i) = x as i64 as u8,
                1 => *(p as *mut i32).add(i) = x as i64 as i32,
                _ => *(p as *mut f32).add(i) = x as f32,
            }
        }
        pack.1.extend_from_slice(&[(at * 8) as u32, v.len() as u32, kind]);
    }
    pack.0.len() * 8
}
#[no_mangle]
pub unsafe extern "C" fn hp_tile_pack_ptr() -> *const u64 {
    PACK.lock().expect("tile pack store poisoned").0.as_ptr()
}
#[no_mangle]
pub unsafe extern "C" fn hp_tile_pack_table() -> *const u32 {
    PACK.lock().expect("tile pack store poisoned").1.as_ptr()
}
