// 타일 하나의 강 정보 조회. hp_rg_split 의 타일 배열과 구간 표를 직접 읽는다
use crate::river_graph_finish::{hp_rg_col, SEGQ};
/// out: [강 있음, 강까지 칸 수, 하천 차수, 유량, 수계(-1 없음)]
#[no_mangle]
pub unsafe extern "C" fn hp_river_at(i: usize, out: *mut f64) {
    let int = |c: usize, i: usize| *(hp_rg_col(c) as *const i32).add(i);
    let segs = SEGQ.lock().expect("segment queue mutex poisoned");
    let (main, near) = (int(7, i), int(11, i));
    let ms = if main >= 0 { Some(segs[main as usize]) } else { None };
    let ns = if near >= 0 && int(7, near as usize) >= 0 { Some(segs[int(7, near as usize) as usize]) } else { None };
    let o = core::slice::from_raw_parts_mut(out, 5);
    o[0] = (int(5, i + 1) > int(5, i)) as u8 as f64;
    o[1] = *hp_rg_col(10).add(i) as f64;
    o[2] = ms.map_or(0, |s| s[0]) as f64;
    o[3] = *(hp_rg_col(8) as *const f32).add(i) as f64;
    o[4] = ms.or(ns).map_or(-1, |s| s[1]) as f64;
}
