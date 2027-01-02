// 지형 기복: 융기 계산과 지형 다듬기 단계
use crate::core_defs::{fw, rng_state, set_rng_state};
use crate::erosion_rivers::{hp_interior_relief, hp_old_belts, hp_rift_islands, hp_shape_land};
use crate::grid::hp_face_noise;
use crate::river_graph_finish::{field_stage, F64BlockReader};
use crate::terrain_field::hp_tec_many;
// t = hp_tec_many(cent) 결과 (26 x k). 호출한 쪽이 한 번 계산해 같이 쓴다
pub(crate) unsafe extern "C" fn hp_uplift(
    t: *const f64,
    cent: *const f64,
    tri: *const f64,
    stv: *const f64,
    p: *const f64,
    c: *const f64,
    seed: u32,
    ns: usize,
    k: usize,
    out: *mut f64,
) {
    use std::slice::from_raw_parts as sl;
    let (tri, stv, p) = (sl(tri, 3 * k), sl(stv, ns), sl(p, 7));
    let t = sl(t, 26 * k);
    let (mut fb, mut un, mut jt) = (vec![0.0; k], vec![0.0; k], vec![0.0; k]);
    hp_face_noise(cent, fb.as_mut_ptr(), un.as_mut_ptr(), jt.as_mut_ptr(), k, seed as i32);
    let o = std::slice::from_raw_parts_mut(out, k);
    for i in 0..k {
        let s = (stv[tri[3 * i] as usize] + stv[tri[3 * i + 1] as usize] + stv[tri[3 * i + 2] as usize]) / 3.0;
        let (d, cv, ac) = (t[26 * i + 6], t[26 * i + 7], t[26 * i + 11] > 0.0);
        let x = ((un[i] - *c.add(1485)) / (*c.add(1486) - *c.add(1485))).max(0.0).min(1.0);
        let sm = x * x * (3.0 - 2.0 * x);
        let coll = if cv > 0.0 { p[3] * cv.min(1.0) * (-(d / p[4]).powf(2.0)).exp() } else { 0.0 };
        o[i] = (if ac { 1.0 } else { p[0] })
            * (p[1] + p[2] * s.max(0.0) + coll)
            * (1.0 + p[5] * (2.0 * fb[i] - 1.0))
            * (1.0 + p[6] * (2.0 * sm - 1.0));
    }
}

// ===== 지형 다듬기 지휘부: 융기 → 내륙 기복 → 옛 산맥 → 열곡·섬 → 해안선 → 해수면 =====
pub(crate) static RL_OUT: std::sync::Mutex<Vec<f64>> = std::sync::Mutex::new(Vec::new());
// 블록: cent f cnOff cnAdj vfOff vfAdj ch stv VH c pUp pInt coreIds pSut volc pRift pShape pm
// pm = [seed>>>0, 옛 산맥 사용, 요청 물 비율]  출력 = ch U VH OB (k) sea. 옛 산맥의 난수는 env.rnd
// Dirty field: 지형 기복 단계의 입력(블록, 판 데이터, 난수 상태)이 지난번과 같으면 RL_OUT 을 그대로 쓴다
thread_local! {
    static RL_KEY: std::cell::Cell<Option<([u64; 2], u32)>> = const { std::cell::Cell::new(None) };
}
pub(crate) unsafe fn mix_in<T: Copy>(h: &mut [u64; 2], v: &[T]) {
    let b = std::slice::from_raw_parts(v.as_ptr() as *const u8, std::mem::size_of_val(v));
    for x in (v.len() as u64).to_le_bytes().iter().chain(b) {
        h[0] = (h[0] ^ *x as u64).wrapping_mul(0x100000001b3);
        h[1] = (h[1].rotate_left(5) ^ *x as u64).wrapping_mul(0x9E3779B97F4A7C15);
    }
}
pub(crate) unsafe fn relief_key(input: &[f64]) -> [u64; 2] {
    let mut blocks = F64BlockReader::new(input);
    let mut h = [0xcbf29ce484222325u64, 0];
    while blocks.has_remaining() {
        let block = blocks.read();
        mix_in(&mut h, &block);
    }
    let w = fw();
    mix_in(&mut h, &w.pl);
    mix_in(&mut h, &w.src);
    mix_in(&mut h, &w.dd);
    mix_in(&mut h, &w.cv);
    mix_in(&mut h, &w.sh);
    mix_in(&mut h, &w.op);
    mix_in(&mut h, &w.crust);
    mix_in(&mut h, &w.crust_margin);
    mix_in(&mut h, &w.other);
    mix_in(&mut h, &w.stress);
    mix_in(&mut h, &w.crust_cell);
    mix_in(&mut h, &w.crust_core);
    mix_in(&mut h, &[w.np]);
    mix_in(&mut h, &w.grid_off);
    mix_in(&mut h, &w.grid_idx);
    mix_in(&mut h, &w.rp);
    mix_in(&mut h, &[rng_state()]);
    h
}
pub(crate) unsafe fn hp_relief_stage(input: &[f64]) -> usize {
    let key = relief_key(input);
    let len = RL_OUT.lock().expect("relief output mutex poisoned").len();
    if let Some((k, after)) = RL_KEY.with(std::cell::Cell::get) {
        if k == key && len > 0 {
            set_rng_state(after);
            return len;
        }
    }
    let len = relief_compute(input);
    RL_KEY.with(|cache| cache.set(Some((key, rng_state()))));
    len
}
pub(crate) unsafe fn relief_compute(input: &[f64]) -> usize {
    let mut blocks = F64BlockReader::new(input);
    let mut next = || blocks.read();
    let (cent, f, cno, cnv, vfo, vfv, _, stv, _, c) =
        (next(), next(), next(), next(), next(), next(), next(), next(), next(), next());
    let (pu, pi, ids, ps, vl, prf, psh, pm) = (next(), next(), next(), next(), next(), next(), next(), next());
    let lfaces = next();
    let lat = [next(), next(), next(), next(), next(), next()];
    let (vol, pf) = (next(), next());
    let k = cent.len() / 3;
    let n = stv.len();
    let seed = pm[0] as i64 as u32;
    let (mut ch, mut vh, jt) = field_stage(&cent, &lfaces, &lat, &vol, &c, &pf, seed);
    let r32 = |x: f64| x as f32 as f64;
    let mut u = vec![0.0; k];
    let mut t = vec![0.0; 26 * k];
    hp_tec_many(cent.as_ptr(), k, t.as_mut_ptr(), seed);
    hp_uplift(t.as_ptr(), cent.as_ptr(), f.as_ptr(), stv.as_ptr(), pu.as_ptr(), c.as_ptr(), seed, n, k, u.as_mut_ptr());
    for x in &mut u {
        *x = r32(*x)
    }
    let mut o = vec![0.0; k];
    hp_interior_relief(
        ch.as_ptr(),
        cent.as_ptr(),
        f.as_ptr(),
        stv.as_ptr(),
        n,
        pi.as_ptr(),
        pi.len(),
        k,
        o.as_mut_ptr(),
    );
    for i in 0..k {
        ch[i] = r32(o[i])
    }
    let mut ob = vec![0.0; k];
    if pm[1] != 0.0 {
        let cell: Vec<f64> = (0..k).map(|i| if t[26 * i + 11] > 0.0 { t[26 * i + 15] } else { -1.0 }).collect();
        let mut r = vec![0.0; 3 * k];
        hp_old_belts(
            ch.as_ptr(),
            u.as_ptr(),
            cent.as_ptr(),
            cno.as_ptr(),
            cnv.as_ptr(),
            cell.as_ptr(),
            ids.as_ptr(),
            ids.len(),
            ps.as_ptr(),
            k,
            r.as_mut_ptr(),
        );
        for i in 0..k {
            ch[i] = r32(r[i]);
            u[i] = r32(r[k + i]);
            ob[i] = r32(r[2 * k + i])
        }
    }
    {
        let tr: Vec<f64> = (0..k).flat_map(|i| [t[26 * i + 17], t[26 * i + 8], t[26 * i + 6], t[26 * i + 9]]).collect();
        let mut r = vec![0.0; 2 * k];
        hp_rift_islands(
            ch.as_ptr(),
            vh.as_ptr(),
            cent.as_ptr(),
            tr.as_ptr(),
            vl.as_ptr(),
            vl.len() / 5,
            prf.as_ptr(),
            k,
            r.as_mut_ptr(),
        );
        for i in 0..k {
            ch[i] = r32(r[i]);
            vh[i] = r32(r[k + i])
        }
    }
    let mut o = vec![0.0; k];
    hp_shape_land(
        ch.as_ptr(),
        vh.as_ptr(),
        cent.as_ptr(),
        cno.as_ptr(),
        cnv.as_ptr(),
        psh.as_ptr(),
        k,
        psh.len(),
        o.as_mut_ptr(),
    );
    for i in 0..k {
        ch[i] = r32(o[i])
    }
    let mut th: Vec<f64> = (0..vfo.len() - 1)
        .map(|t| {
            let a = &vfv[vfo[t] as usize..vfo[t + 1] as usize];
            a.iter().fold(0.0, |s, &q| s + ch[q as usize]) / a.len() as f64
        })
        .collect();
    let m = th.len();
    let at = ((pm[2] * (m - 1) as f64).floor().max(0.0) as usize).min(m - 1);
    let sea = *th.select_nth_unstable_by(at, |a, b| a.total_cmp(b)).1;
    let mut out = RL_OUT.lock().expect("relief output mutex poisoned");
    out.clear();
    for a in [&ch, &u, &vh, &ob, &jt] {
        out.extend_from_slice(a)
    }
    out.push(sea);
    out.len()
}
pub(crate) unsafe extern "C" fn hp_relief_stage_ptr() -> *const f64 {
    RL_OUT.lock().expect("relief output mutex poisoned").as_ptr()
}
