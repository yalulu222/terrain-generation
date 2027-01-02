// 지형 메시의 GPU 버퍼 전부를 한 번에 만든다. JS 는 완성된 형식 배열을 복사만 한다
use crate::color_maps::hp_mesh_run;
use crate::grid::hp_mesh_normals;
use std::sync::Mutex;
// 0 ringStart, 1 hs, 2 rt, 3 타일 반지름, 4 order, 5 pos, 6 centPos, 7 idx, 8 개수, 9 grid, 10 border, 11 crust, 12 normal
static OUT: Mutex<Vec<(Vec<u32>, usize)>> = Mutex::new(Vec::new()); // f32 는 비트 그대로 보관
#[no_mangle]
pub unsafe extern "C" fn hp_mesh_buffers(
    n: usize,
    m: usize,
    rlx: u32,
    sea: f64,
    seed: f64,
    cc: u32,
    faces: *const u32,
    wet: *const u8,
    q: *const f64,
) {
    let cn = 3 * m;
    let lens = [n + 1, n, n, m, cn, 3 * (n + cn), 3 * m, 3 * cn, 3, cn, cn, cn];
    let mut raw = vec![0f64; lens.iter().sum()];
    hp_mesh_run(n, m, rlx, sea, seed, cc, raw.as_mut_ptr());
    let mut out = OUT.lock().expect("mesh buffer store poisoned");
    out.clear();
    let mut at = 0;
    for (j, &len) in lens.iter().enumerate() {
        let float = matches!(j, 1 | 2 | 3 | 5 | 6);
        out.push((
            raw[at..at + len].iter().map(|&x| if float { (x as f32).to_bits() } else { x as i64 as u32 }).collect(),
            len,
        ));
        at += len;
    }
    let mut na = Vec::new();
    if rlx != 0 {
        na = vec![0f32; lens[5]];
        hp_mesh_normals(
            out[5].0.as_ptr() as *const f32,
            n + cn,
            out[7].0.as_ptr(),
            3 * cn,
            out[0].0.as_ptr(),
            n,
            out[4].0.as_ptr(),
            faces,
            m,
            wet,
            q,
            na.as_mut_ptr(),
        );
    }
    let len = na.len();
    out.push((na.iter().map(|x| x.to_bits()).collect(), len));
}
#[no_mangle]
pub unsafe extern "C" fn hp_mesh_buf(i: usize) -> *const u32 {
    OUT.lock().expect("mesh buffer store poisoned")[i].0.as_ptr()
}
#[no_mangle]
pub unsafe extern "C" fn hp_mesh_len(i: usize) -> usize {
    OUT.lock().expect("mesh buffer store poisoned")[i].1
}
