use crate::constant_names as k;
use crate::core_defs::{cross, fd_cos, fd_sin, fw, hyp3, mix, norm, Col, Rgb, C, CLIM};
use crate::crust_map::VO_OUT;
use crate::erosion_rivers::{hp_coast_current, rb_n};
use crate::fire_biome::hp_rg_floodplain;
use crate::grid::{build, fbm3, mark, vn, F, IN, V};
use crate::rain_names::hp_plates_ptr;
use crate::relief::{hp_relief_stage, hp_relief_stage_ptr};
use crate::river_graph_finish::{
    hp_erosion_stage, hp_erosion_stage_ptr, hp_river_stage, hp_river_stage_ptr, hp_store_set, hp_tile_labels,
    hp_tile_stage, hp_tile_stage_ptr, hp_vent_marks, nb_f64, NB, RS_OUT, STORE, STORE_SCRATCH, TILE, TS_OUT,
};
// ===== 색 눈금 보간 (기온·강수·습도·고도·응력) =====
#[no_mangle]
pub unsafe extern "C" fn hp_ramp(x: *const f64, n: usize, st: *const f64, m: usize, smooth: u32, out: *mut f64) {
    let x = std::slice::from_raw_parts(x, n);
    let s = std::slice::from_raw_parts(st, 4 * m);
    let o = std::slice::from_raw_parts_mut(out, 3 * n);
    for i in 0..n {
        let v = x[i];
        let mut j = 0;
        let mut t = 0.0;
        if v > s[0] {
            j = m - 1;
            for q in 1..m {
                if v <= s[4 * q] {
                    j = q - 1;
                    t = (v - s[4 * j]) / (s[4 * q] - s[4 * j]);
                    if smooth != 0 {
                        t = t * t * (3.0 - 2.0 * t);
                    }
                    break;
                }
            }
        }
        for c in 0..3 {
            let a = s[4 * j + 1 + c];
            o[3 * i + c] = if t == 0.0 { a } else { a + (s[4 * j + 5 + c] - a) * t };
        }
    }
}

// ===== 바람·해류 색 =====
pub(crate) fn rgb(h: u32) -> Rgb {
    [((h >> 16) & 255) as f64 / 255.0, ((h >> 8) & 255) as f64 / 255.0, (h & 255) as f64 / 255.0]
}
// inp: 타일당 [kind,lk,cu,wx,wy,wz,px,py,pz,m,tex]
#[no_mangle]
pub unsafe extern "C" fn hp_flow_color(inp: *const f64, n: usize, top: f64, wind: u32, out: *mut f64) {
    let a = std::slice::from_raw_parts(inp, 11 * n);
    let o = std::slice::from_raw_parts_mut(out, 3 * n);
    for i in 0..n {
        let v = &a[11 * i..11 * i + 11];
        let (kind, lk, m, tex) = (v[0], v[1] != 0.0, v[9], v[10]);
        let lit = (0.35 + 0.65 * (m / top).min(1.0)) * (0.25 + 1.05 * tex);
        let flow = |c: Rgb| [(c[0] * lit).min(1.0), (c[1] * lit).min(1.0), (c[2] * lit).min(1.0)];
        let c = if wind != 0 {
            let e = if m > 1e-6 {
                let h = v[6].hypot(v[8]);
                (v[3] * v[8] - v[5] * v[6]) / (m * if h == 0.0 { 1.0 } else { h })
            } else {
                0.0
            };
            let c = if e > 0.0 {
                mix(rgb(0xd8d8d8), rgb(0xffa23a), (e * 1.4).min(1.0))
            } else {
                mix(rgb(0xd8d8d8), rgb(0x35d0ff), (-e * 1.4).min(1.0))
            };
            let c = flow(c);
            if kind > 1.0 && !lk {
                mix(c, rgb(0x7a8a5a), 0.4)
            } else {
                c
            }
        } else if kind > 1.0 {
            rgb(0x77776f)
        } else if lk {
            rgb(0x24506b)
        } else {
            let u = v[2];
            flow(if u > 0.0 {
                mix(rgb(0xb8c4cc), rgb(0xff6a2a), (u * 2.5).min(1.0))
            } else {
                mix(rgb(0xb8c4cc), rgb(0x2a9bff), (-u * 2.5).min(1.0))
            })
        };
        o[3 * i..3 * i + 3].copy_from_slice(&c);
    }
}
// ===== 구체 메시 조립 =====
// k: [RLX,sea,seed,고도 상수 5개,중심선 배율,위쪽 축 기준,지각 있음]
// out: 차례로 ringStart(n+1), 고도(hs n), 타일 반지름(n), 모서리 반지름(m), 모서리 순서(c), pos(3(n+c)), centPos(3m), idx(3c), [선 개수 3], grid(c), border(c), crust(c)
#[no_mangle]
pub unsafe extern "C" fn hp_mesh(
    v: *const f64,
    cent: *const f64,
    f: *const f64,
    vo: *const f64,
    vl: *const f64,
    ti: *const f64,
    no: *const f64,
    na: *const f64,
    m_adj: usize,
    k: *const f64,
    n: usize,
    m: usize,
    out: *mut f64,
) {
    let v = std::slice::from_raw_parts(v, 3 * n);
    let cent = std::slice::from_raw_parts(cent, 3 * m);
    let f = std::slice::from_raw_parts(f, 3 * m);
    let vo = std::slice::from_raw_parts(vo, n + 1);
    let c = vo[n] as usize;
    let vl = std::slice::from_raw_parts(vl, c);
    let ti = std::slice::from_raw_parts(ti, 6 * n);
    let no = std::slice::from_raw_parts(no, n + 1);
    let na = std::slice::from_raw_parts(na, m_adj);
    let k = std::slice::from_raw_parts(k, 11);
    let o = std::slice::from_raw_parts_mut(out, (n + 1) + n + n + m + c + 3 * (n + c) + 3 * m + 3 * c + 3 + 3 * c);
    let (rlx, sea, seed) = (k[0] != 0.0, k[1], k[2] as u32);
    let ht = |i: usize| ti[6 * i];
    let kind = |i: usize| ti[6 * i + 1];
    let lk = |i: usize| ti[6 * i + 2] != 0.0;
    let (ring, o) = o.split_at_mut(n + 1);
    let (hs, o) = o.split_at_mut(n);
    let (rt, o) = o.split_at_mut(n);
    let (cs, o) = o.split_at_mut(m);
    let (order, o) = o.split_at_mut(c);
    let (pos, o) = o.split_at_mut(3 * (n + c));
    let (cp, o) = o.split_at_mut(3 * m);
    let (idx, o) = o.split_at_mut(3 * c);
    let (cnt, o) = o.split_at_mut(3);
    let (grid, o) = o.split_at_mut(c);
    let (bord, crust) = o.split_at_mut(c);
    // 육지 높이를 두 번 부드럽게
    let mut h: Vec<f32> = (0..n).map(|i| ht(i) as f32).collect();
    if rlx {
        for _ in 0..2 {
            let mut h2 = h.clone();
            for q in 0..n {
                if kind(q) > 1.0 {
                    let mut sa = h[q] as f64 * 2.0;
                    let mut sc = 2.0;
                    for e in no[q] as usize..no[q + 1] as usize {
                        let u = na[e] as usize;
                        if kind(u) > 1.0 {
                            sa += h[u] as f64;
                            sc += 1.0;
                        }
                    }
                    h2[q] = (sa / sc) as f32;
                }
            }
            h = h2;
        }
    }
    for i in 0..n {
        hs[i] = h[i] as f64;
        rt[i] = if !rlx || (kind(i) < 2.0 && !lk(i)) {
            1.0
        } else {
            let x = if lk(i) || ti[6 * i + 3] != 0.0 { ht(i) } else { h[i] as f64 };
            let rel = ((x - sea) / (1.0 - sea)).min(1.0).max(0.0);
            let j = if lk(i) {
                0.0
            } else {
                k[6] * (vn(v[3 * i] * 45.0, v[3 * i + 1] * 45.0, v[3 * i + 2] * 45.0, seed) - k[7])
                    * (rel * 4.0).min(1.0)
            };
            (k[3] + k[4] * rel.powf(k[5]) + j) as f32 as f64
        };
    }
    for q in 0..m {
        cs[q] = if !rlx {
            1.0
        } else {
            let (mut r, mut sn, mut nl, mut lr) = (0.0, 0, 0, 0.0);
            for e in 0..3 {
                let t = f[3 * q + e] as usize;
                r += rt[t];
                if kind(t) < 2.0 && !lk(t) {
                    sn += 1;
                } else if lk(t) {
                    nl += 1;
                    lr += rt[t];
                }
            }
            (if sn > 0 {
                1.0
            } else if nl > 0 {
                lr / nl as f64
            } else {
                r / 3.0
            }) as f32 as f64
        };
        let s = cs[q] * k[8];
        for d in 0..3 {
            cp[3 * q + d] = cent[3 * q + d] * s;
        }
    }
    let (mut ii, mut li, mut bi, mut ci) = (0, 0, 0, 0);
    let mut fan: Vec<(f64, usize)> = Vec::with_capacity(8);
    for i in 0..n {
        let p = [v[3 * i], v[3 * i + 1], v[3 * i + 2]];
        let up = if p[1].abs() < k[9] { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] };
        let b1 = norm([up[1] * p[2] - up[2] * p[1], up[2] * p[0] - up[0] * p[2], up[0] * p[1] - up[1] * p[0]]);
        let b2 = [p[1] * b1[2] - p[2] * b1[1], p[2] * b1[0] - p[0] * b1[2], p[0] * b1[1] - p[1] * b1[0]];
        let (s, e) = (vo[i] as usize, vo[i + 1] as usize);
        let len = e - s;
        ring[i] = s as f64;
        fan.clear();
        for &q in &vl[s..e] {
            let q = q as usize;
            let a = &cent[3 * q..3 * q + 3];
            fan.push((
                (a[0] * b2[0] + a[1] * b2[1] + a[2] * b2[2]).atan2(a[0] * b1[0] + a[1] * b1[1] + a[2] * b1[2]),
                q,
            ));
        }
        fan.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        for d in 0..3 {
            pos[3 * i + d] = p[d] * rt[i];
        }
        for j in 0..len {
            let (a, b) = (fan[j].1, fan[(j + 1) % len].1);
            let (va, vb) = (n + s + j, n + s + (j + 1) % len);
            order[s + j] = a as f64;
            for d in 0..3 {
                pos[3 * va + d] = cent[3 * a + d] * cs[a];
            }
            idx[ii] = i as f64;
            idx[ii + 1] = va as f64;
            idx[ii + 2] = vb as f64;
            ii += 3;
            let fa = &f[3 * a..3 * a + 3];
            let fb = &f[3 * b..3 * b + 3];
            if let Some(&x) = fa.iter().find(|&&x| x as usize != i && fb.contains(&x)) {
                let u = x as usize;
                if i < u {
                    grid[li] = a as f64;
                    grid[li + 1] = b as f64;
                    li += 2;
                    if ti[6 * u + 4] != ti[6 * i + 4] {
                        bord[bi] = a as f64;
                        bord[bi + 1] = b as f64;
                        bi += 2;
                    }
                    if k[10] != 0.0 && ti[6 * u + 5] != ti[6 * i + 5] {
                        crust[ci] = a as f64;
                        crust[ci + 1] = b as f64;
                        ci += 2;
                    }
                }
            }
        }
    }
    ring[n] = c as f64;
    cnt[0] = li as f64;
    cnt[1] = bi as f64;
    cnt[2] = ci as f64;
}
// 지형 그림자를 3배 강조
#[no_mangle]
pub unsafe extern "C" fn hp_norm_boost(na: *mut f32, pos: *const f32, n: usize) {
    let na = std::slice::from_raw_parts_mut(na, 3 * n);
    let pos = std::slice::from_raw_parts(pos, 3 * n);
    for q in 0..n {
        let p = [pos[3 * q] as f64, pos[3 * q + 1] as f64, pos[3 * q + 2] as f64];
        let l = (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt();
        let l = if l == 0.0 { 1.0 } else { l };
        let mut x = [0.0; 3];
        for d in 0..3 {
            let r = p[d] / l;
            x[d] = r + 3.0 * (na[3 * q + d] as f64 - r);
        }
        let l = (x[0] * x[0] + x[1] * x[1] + x[2] * x[2]).sqrt();
        let l = if l == 0.0 { 1.0 } else { l };
        for d in 0..3 {
            na[3 * q + d] = (x[d] / l) as f32;
        }
    }
}

// ===== 전 지구 통계 · 대륙별 분포 · 분포 그래프 =====
// land: 타일당 0/1 · out: [육지 수,p10,p50,p90,최대 잔차, 항목 합 13개, 월별 유출 합 12개]
#[no_mangle]
pub unsafe extern "C" fn hp_report(land: *const f64, n: usize, out: *mut f64) {
    let land = std::slice::from_raw_parts(land, n);
    let o = std::slice::from_raw_parts_mut(out, 30);
    let climate = CLIM.lock().expect("climate store mutex poisoned");
    let cl = &climate.1;
    for x in o.iter_mut() {
        *x = 0.0;
    }
    let mut p = Vec::new();
    let mut r = Vec::new();
    for i in 0..n {
        if land[i] == 0.0 {
            continue;
        }
        let q = &cl[48 * i..48 * i + 48];
        p.push(q[2]);
        r.push(q[32].abs());
        for (j, &c) in [2usize, 28, 6, 23, 19, 20, 21, 8, 27, 16, 12, 32, 24].iter().enumerate() {
            o[5 + j] += q[c];
        }
        for m in 0..12 {
            o[18 + m] += q[34 + m];
        }
    }
    let c = p.len();
    p.sort_by(|a, b| a.total_cmp(b));
    r.sort_by(|a, b| a.total_cmp(b));
    let d = c.max(1) as f64;
    o[0] = c as f64;
    let at = |f: f64| p.get((d * f) as usize).copied().unwrap_or(f64::NAN);
    o[1] = at(0.1);
    o[2] = at(0.5);
    o[3] = at(0.9);
    o[4] = r.last().copied().unwrap_or(0.0);
}
pub(crate) fn elevation_m(height: f64, sea: f64, c: &[f64]) -> f64 {
    if height <= sea + c[k::ELEVATION_ZERO_CUTOFF] {
        0.0
    } else {
        let raw = (height - sea - c[k::ELEVATION_OFFSET]) / (1.0 - sea - c[k::ELEVATION_SCALE]);
        let r = if raw.is_nan() { raw } else { raw.min(1.0) };
        7500.0 * r * r
    }
}

#[no_mangle]
pub unsafe extern "C" fn hp_elevation_batch(height: *const f64, n: usize, sea: f64, out: *mut f64) {
    let c = &*C.0.get();
    let height = std::slice::from_raw_parts(height, n);
    let out = std::slice::from_raw_parts_mut(out, n);
    for (out, &height) in out.iter_mut().zip(height) {
        *out = elevation_m(height, sea, c);
    }
}

#[no_mangle]
pub unsafe extern "C" fn hp_land_class(height: f64, sea: f64) -> u32 {
    let c = &*C.0.get();
    let elevation = elevation_m(height, sea, c);
    let mut class = 0;
    for boundary in [200.0, 700.0, 2000.0, 4500.0, c[k::LAND_CLASS_HIGH_CUTOFF]] {
        if elevation >= boundary {
            class += 1;
        } else {
            break;
        }
    }
    class
}

// inp: 타일당 [해발 m, 육지 0/1, 대륙 번호] · th: 등급 경계 5개 · out: (ids+1)*5, 첫 줄은 번호 없음(-1)
#[no_mangle]
pub unsafe extern "C" fn hp_land_dist(inp: *const f64, n: usize, th: *const f64, ids: usize, out: *mut f64) {
    let a = std::slice::from_raw_parts(inp, 3 * n);
    let th = std::slice::from_raw_parts(th, 5);
    let o = std::slice::from_raw_parts_mut(out, 5 * (ids + 1));
    for x in o.iter_mut() {
        *x = 0.0;
    }
    for i in 0..n {
        if a[3 * i + 1] == 0.0 {
            continue;
        }
        let mut k = 0;
        while k < 4 && a[3 * i] >= th[k] {
            k += 1;
        }
        o[5 * ((a[3 * i + 2] as i64 + 1) as usize) + k] += 1.0;
    }
}
// t: 눈금 변환한 값, v: 원래 값 · out: 밀도 160칸, 중앙값, 평균
#[no_mangle]
pub unsafe extern "C" fn hp_kde(t: *const f64, v: *const f64, n: usize, lo: f64, bw: f64, sg: f64, out: *mut f64) {
    let t = std::slice::from_raw_parts(t, n);
    let v = std::slice::from_raw_parts(v, n);
    let o = std::slice::from_raw_parts_mut(out, 162);
    let mut h = [0.0f32; 160];
    let mut d = [0.0f32; 160];
    for &x in t {
        let b = ((x - lo) / bw).floor();
        if b >= 0.0 && b < 160.0 {
            h[b as usize] += 1.0;
        }
    }
    let w: Vec<f64> = (-7..=7).map(|j: i32| (-((j * j) as f64) / (2.0 * sg * sg)).exp()).collect();
    for i in 0..160i32 {
        if h[i as usize] != 0.0 {
            for j in -7..=7i32 {
                let q = i + j;
                if q >= 0 && q < 160 {
                    let q = q as usize;
                    d[q] = (d[q] as f64 + h[i as usize] as f64 * w[(j + 7) as usize]) as f32;
                }
            }
        }
    }
    let mut sm = 0.0;
    for i in 0..160 {
        sm += d[i] as f64;
    }
    if sm == 0.0 {
        sm = 1.0;
    }
    for i in 0..160 {
        o[i] = (d[i] as f64 / sm) as f32 as f64;
    }
    let mut so = v.to_vec();
    o[160] = if n / 2 < so.len() { *so.select_nth_unstable_by(n / 2, |a, b| a.total_cmp(b)).1 } else { f64::NAN };
    o[161] = v.iter().fold(0.0, |a, &b| a + b) / n as f64;
}

// 분포 그래프 전체: 눈금 범위, 묶음별 밀도·중앙값·평균, 공통 최댓값
// t/v: 묶음을 이어 붙인 값 · off: 묶음 경계 ns+1 · lo,hi: NaN 이면 분위수 q0,q1 로 정함 · out: [lo,hi,bw,ym, 묶음별 162]
#[no_mangle]
pub unsafe extern "C" fn hp_density(
    t: *const f64,
    v: *const f64,
    off: *const f64,
    ns: usize,
    lo: f64,
    hi: f64,
    q0: f64,
    q1: f64,
    sg: f64,
    out: *mut f64,
) {
    let off = std::slice::from_raw_parts(off, ns + 1);
    let len = off[ns] as usize;
    let o = std::slice::from_raw_parts_mut(out, 4 + 162 * ns);
    let mut all = std::slice::from_raw_parts(t, len).to_vec();
    all.sort_by(|a, b| a.total_cmp(b));
    let lo = if lo.is_nan() { all[(len as f64 * q0).floor() as usize] } else { lo };
    let mut hi = if hi.is_nan() { all[((len as f64 * q1).ceil() - 1.0).max(0.0) as usize] } else { hi };
    if hi <= lo {
        hi = lo + 1.0;
    }
    let bw = (hi - lo) / 160.0;
    let mut ym = 0.0f64;
    for k in 0..ns {
        let (s, e) = (off[k] as usize, off[k + 1] as usize);
        let at = 4 + 162 * k;
        hp_kde(t.add(s), v.add(s), e - s, lo, bw, sg, o[at..at + 162].as_mut_ptr());
        for &d in &o[at..at + 160] {
            if d > ym {
                ym = d;
            }
        }
    }
    o[0] = lo;
    o[1] = hi;
    o[2] = bw;
    o[3] = ym;
}

// ===== 흐름 화살표 · 질감 가중치 =====
// k: [크기 배율,반지름,T,RLX, __C 1769..1790] · out: [수 개수, 좌표...]
#[no_mangle]
pub unsafe extern "C" fn hp_river_arrows(
    cent: *const f64,
    cs: *const f64,
    m: usize,
    start: *const f64,
    ids: *const f64,
    acc: *const f64,
    sea: *const f64,
    nc: usize,
    ni: usize,
    k: *const f64,
    out: *mut f64,
) {
    let cent = std::slice::from_raw_parts(cent, 3 * m);
    let cs = std::slice::from_raw_parts(cs, m);
    let start = std::slice::from_raw_parts(start, nc + 1);
    let ids = std::slice::from_raw_parts(ids, ni);
    let acc = std::slice::from_raw_parts(acc, ni);
    let sea = std::slice::from_raw_parts(sea, nc);
    let k = std::slice::from_raw_parts(k, 27);
    let o = std::slice::from_raw_parts_mut(out, 1 + 9 * ni);
    let (sc, r, tt, rlx) = (k[0], k[1], k[2], k[3] != 0.0);
    let c = |i: usize| k[4 + i - 1769];
    let cross =
        |a: [f64; 3], b: [f64; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let mut at = 1;
    for h in 0..nc {
        let (s, e) = (start[h] as usize, start[h + 1] as usize);
        let n = e - s;
        if n < 2 {
            continue;
        }
        let p: Vec<[f64; 3]> = (s..e)
            .map(|j| {
                let q = ids[j] as usize;
                norm([cent[3 * q], cent[3 * q + 1], cent[3 * q + 2]])
            })
            .collect();
        let w: Vec<f64> = (0..n)
            .map(|i| {
                (c(1773) + c(1774) * (acc[s + i] / tt).sqrt().min(8.0))
                    * sc
                    * (if i == 0 { c(1775) } else { 1.0 })
                    * (if sea[h] != 0.0 && i == n - 1 { c(1776) } else { 1.0 })
            })
            .collect();
        let q: Vec<[f64; 3]> = (0..n)
            .map(|i| {
                let mut x = p[i];
                if i < n - 1 {
                    x = norm([c(1777) * (2.0 * x[0]), c(1777) * (2.0 * x[1]), c(1777) * (2.0 * x[2])]);
                }
                [x[0] * r, x[1] * r, x[2] * r]
            })
            .collect();
        let step = ((c(1779) + 0.5).floor() as i64).max(2) as usize;
        let mut i = ((c(1778) + 0.5).floor() as i64).max(1) as usize;
        while i + 2 < n {
            let (a, b, v) = (q[i - 1], q[i + 1], q[i]);
            let tq = norm([b[0] - a[0], b[1] - a[1], b[2] - a[2]]);
            let s2 = norm(cross(tq, v));
            let hw = (w[i] * c(1780)).max(c(1781) * sc);
            let l = hw * c(1782);
            let z = if rlx { (cs[ids[s + i] as usize] - k[26] + c(1783)) / r } else { c(1784) };
            for d in 0..3 {
                o[at + d] = (v[d] + tq[d] * l) * z;
                o[at + 3 + d] = (v[d] - tq[d] * l * c(1785 + d) + s2[d] * hw) * z;
                o[at + 6 + d] = (v[d] - tq[d] * l * c(1788 + d) - s2[d] * hw) * z;
            }
            at += 9;
            i += step;
        }
    }
    o[0] = (at - 1) as f64;
}
#[no_mangle]
pub unsafe extern "C" fn hp_tx_weights(
    cls: *const u8,
    rs: *const u32,
    order: *const u32,
    f: *const u32,
    m: usize,
    n: usize,
    nt: usize,
    a: *mut u8,
    b: *mut u8,
    lw: *mut u8,
) {
    let cls = std::slice::from_raw_parts(cls, n);
    let rs = std::slice::from_raw_parts(rs, n + 1);
    let order = std::slice::from_raw_parts(order, rs[n] as usize);
    let f = std::slice::from_raw_parts(f, 3 * m);
    let a = std::slice::from_raw_parts_mut(a, 4 * nt);
    let b = std::slice::from_raw_parts_mut(b, 4 * nt);
    let lw = std::slice::from_raw_parts_mut(lw, nt);
    a.fill(0);
    b.fill(0);
    lw.fill(0);
    for i in 0..n {
        let k = cls[i] as usize;
        if k == 0 {
            continue;
        }
        let lake = k == 9;
        if lake {
            lw[i] = 255;
        } else if k < 5 {
            a[4 * i + k - 1] = 255;
        } else {
            b[4 * i + k - 5] = 255;
        }
        for e in rs[i] as usize..rs[i + 1] as usize {
            let v = n + e;
            if lake {
                lw[v] = 255;
                continue;
            }
            let q = order[e] as usize;
            let mut w = [0u32; 10];
            let mut cnt = 0u32;
            for d in 0..3 {
                let t = cls[f[3 * q + d] as usize] as usize;
                if t != 0 && t != 9 {
                    w[t] += 1;
                    cnt += 1;
                }
            }
            for j in 1..=8 {
                let x = (255.0 * w[j] as f64 / cnt as f64 + 0.5).floor() as u8;
                if j < 5 {
                    a[4 * v + j - 1] = x;
                } else {
                    b[4 * v + j - 5] = x;
                }
            }
        }
    }
}

// ===== biome input: keep monthly shape, match annual totals to the rain-field distribution. out = rain[n], p[12n] =====

// ===== noise entry points for JS callers =====
#[no_mangle]
pub extern "C" fn hp_vn(x: f64, y: f64, z: f64, seed: f64) -> f64 {
    vn(x, y, z, seed as i64 as u32)
}
#[no_mangle]
pub extern "C" fn hp_fbm(x: f64, y: f64, z: f64, seed: f64) -> f64 {
    fbm3(x, y, z, seed as i64 as u32)
}

// ===== reverse-edge index and summed edge length (km). out = rev[m], km =====

// ===== icosphere with the base solid defined here =====
#[no_mangle]
pub extern "C" fn hp_ico(n: usize) {
    let t = (1.0 + 5f64.sqrt()) / 2.0;
    let v: [[f64; 3]; 12] = [
        [-1.0, t, 0.0],
        [1.0, t, 0.0],
        [-1.0, -t, 0.0],
        [1.0, -t, 0.0],
        [0.0, -1.0, t],
        [0.0, 1.0, t],
        [0.0, -1.0, -t],
        [0.0, 1.0, -t],
        [t, 0.0, -1.0],
        [t, 0.0, 1.0],
        [-t, 0.0, -1.0],
        [-t, 0.0, 1.0],
    ];
    let f: [[u8; 3]; 20] = [
        [0, 11, 5],
        [0, 5, 1],
        [0, 1, 7],
        [0, 7, 10],
        [0, 10, 11],
        [1, 5, 9],
        [5, 11, 4],
        [11, 10, 2],
        [10, 7, 6],
        [7, 1, 8],
        [3, 9, 4],
        [3, 4, 2],
        [3, 2, 6],
        [3, 6, 8],
        [3, 8, 9],
        [4, 9, 5],
        [2, 4, 11],
        [6, 2, 10],
        [8, 6, 7],
        [9, 8, 1],
    ];
    unsafe {
        let mut a = IN.lock().expect("icosahedron input mutex poisoned");
        for i in 0..12 {
            let l = hyp3(v[i]);
            for d in 0..3 {
                a[i * 3 + d] = v[i][d] / l;
            }
        }
        for q in 0..20 {
            for d in 0..3 {
                a[36 + q * 3 + d] = f[q][d] as f64;
            }
        }
    }
    build(n);
}

// 격자 준비: 0 극 보정 정점, 1 흔든 정점, 2 타일 중심, 3 흔들기 전 타일 중심. 면은 GRID_F 에 보관
static GRID: std::sync::Mutex<[Vec<f64>; 4]> = std::sync::Mutex::new([Vec::new(), Vec::new(), Vec::new(), Vec::new()]);
static GRID_F: std::sync::Mutex<Vec<u32>> = std::sync::Mutex::new(Vec::new());
// 꼭짓점별 면 목록: 앞 n+1 칸은 시작 위치, 뒤는 면 번호(면 순서대로)
static GRID_VF: std::sync::Mutex<Vec<u32>> = std::sync::Mutex::new(Vec::new());
fn vertex_faces(n: usize, f: &[u32]) -> Vec<u32> {
    let mut off = vec![0u32; n + 1];
    for &v in f {
        off[v as usize + 1] += 1;
    }
    for i in 0..n {
        off[i + 1] += off[i];
    }
    let mut at = off.clone();
    let mut out = off;
    out.resize(n + 1 + f.len(), 0);
    for (i, &v) in f.iter().enumerate() {
        out[n + 1 + at[v as usize] as usize] = (i / 3) as u32;
        at[v as usize] += 1;
    }
    out
}
#[no_mangle]
pub unsafe extern "C" fn hp_grid_vf() -> *const u32 {
    GRID_VF.lock().expect("vertex-face index mutex poisoned").as_ptr()
}
fn centroids(v: &[f64], f: &[u32]) -> Vec<f64> {
    let mut out = Vec::with_capacity(f.len());
    for t in f.chunks_exact(3) {
        let mut p = [0.0; 3];
        for d in 0..3 {
            p[d] = (v[3 * t[0] as usize + d] + v[3 * t[1] as usize + d] + v[3 * t[2] as usize + d]) / 3.0;
        }
        out.extend_from_slice(&norm(p));
    }
    out
}
#[no_mangle]
pub unsafe extern "C" fn hp_grid_prep(level: usize, jit: u32, seed: f64) {
    hp_ico(level);
    let c = &*std::ptr::addr_of!(C);
    let mut v0 = V.lock().expect("icosahedron vertices mutex poisoned").clone();
    for p in v0.chunks_exact_mut(3) {
        if p[1].abs() > c[1881] {
            p.copy_from_slice(&norm([p[0] + c[1882], p[1], p[2] + c[1883]]));
        }
    }
    let f = F.lock().expect("icosahedron faces mutex poisoned").clone();
    let v = if jit != 0 {
        *JIT.lock().expect("jitter buffer mutex poisoned") = v0.clone();
        hp_jitter(level as f64, seed);
        std::mem::take(&mut *JIT.lock().expect("jitter buffer mutex poisoned"))
    } else {
        v0.clone()
    };
    let cent = centroids(&v, &f);
    let cent0 = centroids(&v0, &f);
    let v0_len = v0.len() / 3;
    *GRID.lock().expect("grid data mutex poisoned") = [v0, v, cent, cent0];
    *GRID_VF.lock().expect("vertex-face index mutex poisoned") = vertex_faces(v0_len, &f);
    *GRID_F.lock().expect("grid faces mutex poisoned") = f;
}
#[no_mangle]
pub unsafe extern "C" fn hp_grid_ptr(i: usize) -> *const f64 {
    GRID.lock().expect("grid data mutex poisoned")[i].as_ptr()
}
#[no_mangle]
pub unsafe extern "C" fn hp_grid_len(i: usize) -> usize {
    GRID.lock().expect("grid data mutex poisoned")[i].len()
}
#[no_mangle]
pub unsafe extern "C" fn hp_grid_faces() -> *const u32 {
    GRID_F.lock().expect("grid faces mutex poisoned").as_ptr()
}
// 준비해 둔 격자를 저장소 0(정점), 1(면)에 넣음
#[no_mangle]
pub unsafe extern "C" fn hp_grid_store() {
    let grid = GRID.lock().expect("grid data mutex poisoned");
    let v = &grid[0];
    let f: Vec<f64> = GRID_F.lock().expect("grid faces mutex poisoned").iter().map(|&x| x as f64).collect();
    hp_store_set(0, v.as_ptr(), v.len());
    hp_store_set(1, f.as_ptr(), f.len());
}

// ===== lake surface temperature from the nearest land with climate data (NaN if none within 5 rings) =====
pub(crate) unsafe extern "C" fn hp_lake_temp(
    off: *const f64,
    adj: *const f64,
    ht: *const f64,
    ct: *const f64,
    cm: *const f64,
    lk: *const f64,
    want: *const f64,
    p: *const f64,
    m: usize,
    n: usize,
    w: usize,
    out: *mut f64,
) {
    use std::slice::from_raw_parts as sl;
    let (off, adj, ht, ct, cm, lk, want, p) =
        (sl(off, n + 1), sl(adj, m), sl(ht, n), sl(ct, n), sl(cm, n), sl(lk, n), sl(want, w), sl(p, 5));
    let o = std::slice::from_raw_parts_mut(out, w);
    let (sea, lapse) = (p[0], p[1]);
    let mut seen = vec![usize::MAX; n];
    for (q, &start) in want.iter().enumerate() {
        let i = start as usize;
        let ml = if ht[i] <= sea + p[2] {
            0.0
        } else {
            let r = ((ht[i] - sea - p[3]) / (1.0 - sea - p[4])).min(1.0);
            7500.0 * r * r
        };
        let (mut fr, mut sum, mut cnt) = (vec![i], 0.0f64, 0usize);
        seen[i] = q;
        for _ in 0..5 {
            if cnt > 0 {
                break;
            }
            let mut nf = Vec::new();
            for &c in &fr {
                for e in off[c] as usize..off[c + 1] as usize {
                    let u = adj[e] as usize;
                    if seen[u] == q {
                        continue;
                    }
                    seen[u] = q;
                    if !ct[u].is_nan() && lk[u] == 0.0 {
                        sum += ct[u] + lapse * (cm[u] - ml) / 1000.0;
                        cnt += 1;
                    } else {
                        nf.push(u);
                    }
                }
            }
            fr = nf;
        }
        o[q] = if cnt > 0 { sum / cnt as f64 } else { f64::NAN };
    }
}

// ===== tile jitter (tangential noise displacement), in place =====
pub(crate) static JIT: std::sync::Mutex<Vec<f64>> = std::sync::Mutex::new(Vec::new());
#[no_mangle]
pub extern "C" fn hp_jitter(level: f64, seed: f64) {
    let s = seed as i64 as u32;
    let mut b = JIT.lock().expect("jitter buffer mutex poisoned");
    let k = level * C[3];
    let a = C[7] / level;
    for p in b.chunks_exact_mut(3) {
        let (x, y, z) = (p[0], p[1], p[2]);
        let t = [
            vn(x * k + 3.0, y * k, z * k, s) - C[4],
            vn(x * k, y * k + 7.0, z * k, s) - C[5],
            vn(x * k, y * k, z * k + 11.0, s) - C[6],
        ];
        let d = t[0] * x + t[1] * y + t[2] * z;
        let q = [x + a * (t[0] - d * x), y + a * (t[1] - d * y), z + a * (t[2] - d * z)];
        let l = hyp3(q);
        p[0] = q[0] / l;
        p[1] = q[1] / l;
        p[2] = q[2] / l;
    }
}

// ===== glacier colour and sea-ice latitude threshold =====
pub(crate) static GLAC: std::sync::Mutex<[f64; 3]> = std::sync::Mutex::new([0.0; 3]);
#[no_mangle]
pub extern "C" fn hp_glac_col(x: f64, y: f64, z: f64, seed: f64) -> *const f64 {
    let f = fbm3(x * 9.0 + 2.0, y * 9.0, z * 9.0 + 5.0, seed as i64 as u32);
    let t = ((f - 0.45) / (0.7 - 0.45)).min(1.0).max(0.0);
    let t = t * t * (3.0 - 2.0 * t);
    let a = [234.0 / 255.0, 244.0 / 255.0, 250.0 / 255.0];
    let b = [201.0 / 255.0, 224.0 / 255.0, 238.0 / 255.0];
    let mut o = GLAC.lock().expect("glacier color mutex poisoned");
    for i in 0..3 {
        o[i] = a[i] + (b[i] - a[i]) * t;
    }
    o.as_ptr()
}
#[no_mangle]
pub extern "C" fn hp_glac_lat(x: f64, y: f64, z: f64, seed: f64) -> f64 {
    0.945 + (fbm3(x * 3.0 + 4.0, y * 3.0, z * 3.0, seed as i64 as u32) - 0.5) * 0.2
}

// ===== ecotone blend: per tile mean neighbour biome colour and mix weight =====
#[no_mangle]
pub unsafe extern "C" fn hp_eco(
    off: *const f64,
    adj: *const f64,
    bio: *const f64,
    bc: *const f64,
    m: usize,
    n: usize,
    nb: usize,
    out: *mut f64,
) {
    use std::slice::from_raw_parts as sl;
    let (off, adj, bio, bc) = (sl(off, n + 1), sl(adj, m), sl(bio, n), sl(bc, 3 * nb));
    let o = std::slice::from_raw_parts_mut(out, 4 * n);
    o.fill(0.0);
    for i in 0..n {
        let (mut a, mut c, mut d) = ([0.0f64; 3], 0usize, 0usize);
        let (s0, s1) = (off[i] as usize, off[i + 1] as usize);
        for s in s0..s1 {
            let b = bio[adj[s] as usize];
            if b > 0.0 {
                let h = b as usize;
                for k in 0..3 {
                    a[k] += bc[3 * h + k];
                }
                c += 1;
                if b != bio[i] {
                    d += 1;
                }
            }
        }
        if d > 0 && bio[i] > 0.0 {
            for k in 0..3 {
                o[4 * i + k] = a[k] / c as f64;
            }
            o[4 * i + 3] = 0.6 * d as f64 / (s1 - s0) as f64;
        }
    }
}
// ===== flat map raster (inverse Mollweide or equirectangular -> two nearest tiles -> blended colour). c = [C1979..C2004], out = RGBA W*H
#[no_mangle]
pub unsafe extern "C" fn hp_map_image(
    v: *const f64,
    col: *const f64,
    kind: *const f64,
    lk: *const f64,
    ht: *const f64,
    off: *const f64,
    adj: *const f64,
    c: *const f64,
    shade: u32,
    eq: u32,
    w: usize,
    hh: usize,
    seed: u32,
    m_adj: usize,
    n: usize,
    out: *mut u8,
) {
    use std::f64::consts::PI;
    use std::slice::from_raw_parts as sl;
    let (v, col, kind, lk, ht, off, adj, c) =
        (sl(v, 3 * n), sl(col, 3 * n), sl(kind, n), sl(lk, n), sl(ht, n), sl(off, n + 1), sl(adj, m_adj), sl(c, 26));
    let d = std::slice::from_raw_parts_mut(out, 4 * w * hh);
    for x in d.iter_mut() {
        *x = 0;
    }
    let k = |i: usize| c[i - 1979];
    let s = (4.0 * PI / n as f64).sqrt();
    let cls: Vec<bool> = (0..n).map(|i| kind[i] > 1.0 && lk[i] == 0.0).collect();
    let mut tc = vec![0f32; 3 * n];
    for i in 0..n {
        let mut m = 1.0;
        if shade != 0 && cls[i] {
            let p = &v[3 * i..3 * i + 3];
            let lon = (-p[2]).atan2(p[0]);
            let (sl_, cl) = (fd_sin(lon), fd_cos(lon));
            let la = p[1].asin();
            let (sp, cp) = (fd_sin(la), fd_cos(la));
            let (mut sx, mut sy, mut gx, mut gy) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
            let hi = ht[i];
            for &j in &adj[off[i] as usize..off[i + 1] as usize] {
                let j = j as usize;
                let q = &v[3 * j..3 * j + 3];
                let (ox, oy, oz) = (q[0] - p[0], q[1] - p[1], q[2] - p[2]);
                let dx = -sl_ * ox - cl * oz;
                let dy = -sp * cl * ox + cp * oy + sp * sl_ * oz;
                let dh = if cls[j] || kind[j] > 1.0 { ht[j] - hi } else { 0.0 };
                sx += dx * dx;
                sy += dy * dy;
                gx += dh * dx;
                gy += dh * dy;
            }
            gx = if sx != 0.0 { gx / sx } else { 0.0 };
            gy = if sy != 0.0 { gy / sy } else { 0.0 };
            m = 1.0 + ((gx - gy) * k(1981) * s * 9.0).min(k(1980)).max(-k(1979));
        }
        for q in 0..3 {
            tc[3 * i + q] = (col[3 * i + q] * m).min(1.0) as f32;
        }
    }
    let g = (1.0 / (s * k(1982))).ceil().min(80.0).max(4.0);
    let mm = 2 * g as usize;
    let m3 = mm * mm * mm;
    let cell = |x: f64| -> usize {
        let q = ((x + 1.0) * g).floor();
        if q < 0.0 {
            0
        } else if q >= mm as f64 {
            mm - 1
        } else {
            q as usize
        }
    };
    let mut cs = vec![0usize; m3 + 1];
    let ci: Vec<usize> = (0..n).map(|i| cell(v[3 * i]) + mm * (cell(v[3 * i + 1]) + mm * cell(v[3 * i + 2]))).collect();
    for &x in &ci {
        cs[x + 1] += 1;
    }
    for i in 0..m3 {
        cs[i + 1] += cs[i];
    }
    let mut fill = cs.clone();
    let mut items = vec![0usize; n];
    for i in 0..n {
        items[fill[ci[i]]] = i;
        fill[ci[i]] += 1;
    }
    let (fq, amp, kb, ks) = (1.0 / (k(1983) * s), k(1984) * s, k(1985) * s * s, k(1986) * s * s);
    let eq = eq != 0;
    let (wf, hf) = (w as f64, hh as f64);
    for py in 0..hh {
        let yy = (hf / 2.0 - (py as f64 + k(1987))) / (hf / 2.0);
        if !eq && (yy <= -1.0 || yy >= 1.0) {
            continue;
        }
        let th = if eq { 0.0 } else { yy.asin() };
        let lat = if eq { (0.5 - (py as f64 + 0.5) / hf) * PI } else { ((2.0 * th + fd_sin(2.0 * th)) / PI).asin() };
        let (cth, cla, sla) = (fd_cos(th), fd_cos(lat), fd_sin(lat));
        for px in 0..w {
            let u = (px as f64 + k(1988) - wf / 2.0) / (wf / 2.0);
            let lo = if eq { ((px as f64 + 0.5) / wf * 2.0 - 1.0) * PI } else { PI * u / cth };
            if lo < -PI || lo > PI {
                continue;
            }
            let (x, y, z) = (cla * fd_cos(lo), sla, -cla * fd_sin(lo));
            let mut qx = x + amp * (vn(x * fq, y * fq, z * fq, seed) - k(1989));
            let mut qy = y + amp * (vn(x * fq + k(1990), y * fq + k(1991), z * fq + k(1992), seed) - k(1993));
            let mut qz = z + amp * (vn(x * fq + k(1994), y * fq + k(1995), z * fq + k(1996), seed) - k(1997));
            let ql = 1.0 / (qx * qx + qy * qy + qz * qz).sqrt();
            qx *= ql;
            qy *= ql;
            qz *= ql;
            let (ix, iy, iz) = (cell(qx), cell(qy), cell(qz));
            let (mut b1, mut b2, mut a1, mut a2) = (-2.0f64, -2.0f64, usize::MAX, usize::MAX);
            for z2 in iz.saturating_sub(1)..=(iz + 1).min(mm - 1) {
                for y2 in iy.saturating_sub(1)..=(iy + 1).min(mm - 1) {
                    for x2 in ix.saturating_sub(1)..=(ix + 1).min(mm - 1) {
                        let cc = x2 + mm * (y2 + mm * z2);
                        for &t in &items[cs[cc]..cs[cc + 1]] {
                            let dt = v[3 * t] * qx + v[3 * t + 1] * qy + v[3 * t + 2] * qz;
                            if dt > b1 {
                                b2 = b1;
                                a2 = a1;
                                b1 = dt;
                                a1 = t;
                            } else if dt > b2 {
                                b2 = dt;
                                a2 = t;
                            }
                        }
                    }
                }
            }
            if a1 == usize::MAX {
                continue;
            }
            let mut r = tc[3 * a1] as f64;
            let mut gg = tc[3 * a1 + 1] as f64;
            let mut bl = tc[3 * a1 + 2] as f64;
            if a2 != usize::MAX {
                let diff = b1 - b2;
                if cls[a1] == cls[a2] {
                    if diff < kb {
                        let q = 1.0 - diff / kb;
                        let tt = k(1998) * q * q;
                        r += (tc[3 * a2] as f64 - r) * tt;
                        gg += (tc[3 * a2 + 1] as f64 - gg) * tt;
                        bl += (tc[3 * a2 + 2] as f64 - bl) * tt;
                    }
                } else if diff < ks {
                    let mut f = 1.0 - diff / ks;
                    f = f * f * k(1999);
                    if cls[a1] {
                        r *= 1.0 - f * k(2000);
                        gg *= 1.0 - f * k(2001);
                        bl *= 1.0 - f * k(2002);
                    } else {
                        r += (k(2003) - r) * f;
                        gg += (k(2004) - gg) * f;
                        bl += (1.0 - bl) * f;
                    }
                }
            }
            let o = (py * w + px) * 4;
            let b8 = |x: f64| (x * 255.0).max(0.0).min(255.0).round_ties_even() as u8;
            d[o] = b8(r);
            d[o + 1] = b8(gg);
            d[o + 2] = b8(bl);
            d[o + 3] = 255;
        }
    }
}
// ===== river curves on the flat maps. out per point = lon, lat, line width; chains of length m give (m-1)*5+1 points =====
#[no_mangle]
pub unsafe extern "C" fn hp_map_rivers(
    cent: *const f64,
    start: *const f64,
    ids: *const f64,
    acc: *const f64,
    sz: *const f64,
    total: f64,
    level: f64,
    wobble: f64,
    wscale: f64,
    seed: u32,
    n: usize,
    nc: usize,
    ni: usize,
    q: usize,
    out: *mut f64,
) {
    use std::slice::from_raw_parts as sl;
    let (cent, start, ids, acc, sz) = (sl(cent, 3 * n), sl(start, nc + 1), sl(ids, ni), sl(acc, ni), sl(sz, ni));
    let o = std::slice::from_raw_parts_mut(out, 3 * q);
    let ff = level * 0.55;
    let mut at = 0;
    for ci in 0..nc {
        let s0 = start[ci] as usize;
        let m = start[ci + 1] as usize - s0;
        let mut p = Vec::with_capacity(m);
        let mut wd = Vec::with_capacity(m);
        for j in 0..m {
            let t = ids[s0 + j] as usize;
            let c = [cent[3 * t], cent[3 * t + 1], cent[3 * t + 2]];
            let up = if c[1].abs() < 0.9 { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] };
            let b1 = rb_n(cross(up, c));
            let b2 = cross(c, b1);
            let x = ((sz[s0 + j] - 0.6) / (2.5 - 0.6)).min(1.0).max(0.0);
            let fl = 0.3 + 0.7 * (1.0 - x * x * (3.0 - 2.0 * x));
            let n1 = vn(c[0] * ff + 3.1, c[1] * ff + 7.7, c[2] * ff + 1.3, seed) - 0.5;
            let n2 = vn(c[0] * ff + 11.3, c[1] * ff + 2.9, c[2] * ff + 8.1, seed) - 0.5;
            let a = wobble / level * fl;
            p.push(rb_n([
                c[0] + a * (n1 * b1[0] + n2 * b2[0]),
                c[1] + a * (n1 * b1[1] + n2 * b2[1]),
                c[2] + a * (n1 * b1[2] + n2 * b2[2]),
            ]));
            wd.push((0.24 + 0.2 * (acc[s0 + j] / total).sqrt().min(8.0)) * wscale * (if j == 0 { 0.55 } else { 1.0 }));
        }
        let mut put = |x: [f64; 3], w: f64| {
            let x = rb_n(x);
            o[at] = (-x[2]).atan2(x[0]);
            o[at + 1] = x[1].asin();
            o[at + 2] = w.max(0.35);
            at += 3;
        };
        for j in 0..m - 1 {
            let (a, b, c, d) = (p[j.saturating_sub(1)], p[j], p[j + 1], p[(m - 1).min(j + 2)]);
            for t in 0..5 + (if j == m - 2 { 1 } else { 0 }) {
                let u = t as f64 / 5.0;
                let (u2, u3) = (u * u, u * u * u);
                let mut x = [0.0; 3];
                for k in 0..3 {
                    x[k] = 0.5
                        * (2.0 * b[k]
                            + (-a[k] + c[k]) * u
                            + (2.0 * a[k] - 5.0 * b[k] + 4.0 * c[k] - d[k]) * u2
                            + (-a[k] + 3.0 * b[k] - 3.0 * c[k] + d[k]) * u3);
                }
                put(x, wd[j] + (wd[j + 1] - wd[j]) * u);
            }
        }
    }
}
// ===== world generation director: relief -> erosion -> climate/tiles -> rivers. Arrays between stages stay in Rust (store slots 10..).
// Packed blocks refer to those slots; the values below mark scalars that are only known after an earlier stage.
pub(crate) static WR_PRE: std::sync::Mutex<Vec<f64>> = std::sync::Mutex::new(Vec::new());

// plate / crust labels and volcano marks. WR_PRE = pl stv gtv crust crustCell crustCore VT VS CK CR AC belt (n each)
pub(crate) unsafe fn w_pre(
    wpl: *const f64,
    wst: *const f64,
    wgt: *const f64,
    nw: usize,
    vl: *const f64,
    nvl: usize,
    c: *const f64,
    nc: usize,
    seed: u32,
    n: usize,
) {
    let v = STORE.lock().expect("mesh store mutex poisoned")[0].wide();
    let mut pre = WR_PRE.lock().expect("world pre-stage mutex poisoned");
    pre.clear();
    pre.resize(12 * n, 0.0);
    hp_tile_labels(v.as_ptr(), wpl, wst, wgt, nw, seed, n, pre.as_mut_ptr());
    for i in 0..n {
        pre[i] = pre[i] as i32 as f64;
        pre[n + i] = pre[n + i] as f32 as f64;
        pre[2 * n + i] = pre[2 * n + i] as f32 as f64;
        pre[3 * n + i] = pre[3 * n + i] as u8 as f64;
        pre[4 * n + i] = pre[4 * n + i] as i16 as f64;
        pre[5 * n + i] = pre[5 * n + i] as u8 as f64;
    }
    let crust = pre[3 * n..4 * n].to_vec();
    hp_vent_marks(v.as_ptr(), crust.as_ptr(), vl, c, nvl, nc, n, pre[6 * n..11 * n].as_mut_ptr());
    for i in 6 * n..10 * n {
        pre[i] = pre[i] as u8 as f64;
    }
    for i in 10 * n..11 * n {
        pre[i] = pre[i] as i16 as f64;
    }
    let vt: Vec<f64> = pre[6 * n..7 * n].iter().map(|&x| if x != 0.0 { 1.0 } else { 0.0 }).collect();
    w_put(25, &pre[n..2 * n]);
    w_put(26, &vt);
    w_put(27, &pre[8 * n..9 * n]);
}
pub(crate) const W_SEA: f64 = 1.5e300;
pub(crate) const W_CUT: f64 = 2.5e300;
pub(crate) const W_RUNMM: f64 = 3.5e300;
pub(crate) const W_LCNT: f64 = 4.5e300;
pub(crate) unsafe fn w_put(slot: usize, a: &[f64]) {
    hp_store_set(slot, a.as_ptr(), a.len());
}
pub(crate) fn w_fill(b: &[f64], key: f64, val: f64) -> Vec<f64> {
    b.iter().map(|&x| if x == key { val } else { x }).collect()
}
pub(crate) fn w_f32(a: &[f64]) -> Vec<f64> {
    a.iter().map(|&x| x as f32 as f64).collect()
}
// out = tile output length, river output length, sea level, land corner count
#[no_mangle]
pub unsafe extern "C" fn hp_world_run(
    rel: *const f64,
    nrel: usize,
    ero: *const f64,
    nero: usize,
    til: *const f64,
    ntil: usize,
    riv: *const f64,
    nriv: usize,
    n: usize,
    k: usize,
    c1643: f64,
    nw: usize,
    nvl: usize,
    c: *const f64,
    nc: usize,
    seed: u32,
    out: *mut f64,
) {
    use std::slice::from_raw_parts as sl;
    let (rel, ero, til, riv) = (sl(rel, nrel), sl(ero, nero), sl(til, ntil), sl(riv, nriv));
    mark(0);
    // 2단계: 판 결과(pl, gt, stress)는 hp_plates 버퍼에서 직접 읽음 (JS 를 거치지 않음)
    let (wpl, wgt, wst) = {
        let b = std::slice::from_raw_parts(hp_plates_ptr(), 3 + 6 * nw);
        let f = |a: usize| b[3 + a * nw..3 + (a + 1) * nw].iter().map(|&x| x as f32 as f64).collect::<Vec<f64>>();
        (b[3..3 + nw].iter().map(|&x| x as i32 as f64).collect::<Vec<f64>>(), f(1), f(5))
    };
    // 화산 목록도 Rust 가 만든 VO_OUT 에서 직접 읽음: p, R, t, o
    let vl: Vec<f64> = {
        let vo = VO_OUT.lock().expect("volcano output mutex poisoned");
        assert!(vo.len() >= 19 * nvl);
        (0..nvl)
            .flat_map(|q| {
                let v = &vo[19 * q..19 * q + 19];
                let n0 = |x: f64| if x == x { x } else { 0.0 };
                [v[0], v[1], v[2], v[10], n0(v[15]), if n0(v[16]) != 0.0 { 1.0 } else { 0.0 }]
            })
            .collect()
    };
    w_pre(wpl.as_ptr(), wst.as_ptr(), wgt.as_ptr(), nw, vl.as_ptr(), nvl, c, nc, seed, n);
    mark(1);
    hp_relief_stage(rel);
    let r = sl(hp_relief_stage_ptr(), 5 * k + 1);
    let sea = r[5 * k];
    let ch = w_f32(&r[..k]);
    w_put(10, &ch);
    w_put(11, &ch);
    w_put(12, &w_f32(&r[k..2 * k]));
    w_put(13, &w_f32(&r[2 * k..3 * k]));
    w_put(14, &w_f32(&r[4 * k..5 * k]));
    {
        let ob = w_f32(&r[3 * k..4 * k]);
        let (vfo, vfv) = (nb_f64(2), nb_f64(3));
        let mut pre = WR_PRE.lock().expect("world pre-stage mutex poisoned");
        for t in 0..n {
            let (a, b) = (vfo[t] as usize, vfo[t + 1] as usize);
            let mut s = 0.0;
            for &q in &vfv[a..b] {
                s += ob[q as usize];
            }
            pre[11 * n + t] = (s / (b - a) as f64) as f32 as f64;
        }
    }
    mark(2);
    let e = w_fill(ero, W_SEA, sea);
    let el = hp_erosion_stage(&e);
    let r = sl(hp_erosion_stage_ptr(), el);
    let at = 9 * n + 1;
    let ch = w_f32(&r[at..at + k]);
    w_put(10, &ch);
    w_put(11, &w_f32(&r[at + k..at + 2 * k]));
    w_put(12, &w_f32(&r[at + 3 * k..at + 4 * k]));
    w_put(15, &w_f32(&r[at + 2 * k..at + 3 * k]));
    mark(3);
    let cut = sea - 200.0 / (11000.0 / c1643.max(sea));
    let t = w_fill(&w_fill(til, W_SEA, sea), W_CUT, cut);
    let tl = hp_tile_stage(&t);
    let r = sl(hp_tile_stage_ptr(), tl);
    let mut at = 18 * n;
    let mut take = |m: usize| {
        let a = &r[at..at + m];
        at += m;
        a
    };
    w_put(19, &w_f32(take(k)));
    let runmm = take(1)[0];
    w_put(16, take(k));
    w_put(18, &w_f32(take(k)));
    let on = take(1)[0] as usize;
    w_put(17, take(on));
    w_put(20, &w_f32(take(k)));
    w_put(22, &w_f32(take(n)));
    w_put(23, take(n));
    take(n);
    w_put(24, take(n));
    w_put(21, &w_f32(&r[13 * n..14 * n]));
    let lcnt = ch.iter().filter(|&&h| h >= sea).count() as f64;
    mark(4);
    let v = w_fill(&w_fill(&w_fill(riv, W_SEA, sea), W_RUNMM, runmm), W_LCNT, lcnt);
    let vl = hp_river_stage(&v);
    mark(5);
    {
        let pre = WR_PRE.lock().expect("world pre-stage mutex poisoned");
        let t = std::slice::from_raw_parts(hp_tile_stage_ptr(), tl);
        let r = std::slice::from_raw_parts(hp_river_stage_ptr(), vl);
        world_keep(&pre, t, r, n, k);
    }
    // World 저장소로 옮긴 뒤 단계별 임시 버퍼는 반납 (강 단계는 JS 가 읽는 머리값 4개만 남김)
    WR_PRE.lock().expect("world pre-stage mutex poisoned").clear();
    TS_OUT.lock().expect("terrain stage output mutex poisoned").clear();
    {
        let mut r = RS_OUT.lock().expect("river stage output mutex poisoned");
        r.truncate(4);
        r.shrink_to_fit();
    }
    let o = std::slice::from_raw_parts_mut(out, 4);
    o[0] = tl as f64;
    o[1] = vl as f64;
    o[2] = sea;
    o[3] = lcnt;
}
#[no_mangle]
pub unsafe extern "C" fn hp_coast_stored(
    wd: *const f64,
    cu: *const f64,
    p: *const f64,
    m_adj: usize,
    n: usize,
    out: *mut f64,
) {
    let tl = TILE.lock().expect("tile store mutex poisoned");
    let (kind, lk) = (tl[0].wide(), tl[1].wide());
    let (nbo, nbv) = (nb_f64(4), nb_f64(5));
    let store = STORE.lock().expect("mesh store mutex poisoned");
    let (v28, f1) = (store[28].wide(), store[1].wide());
    hp_coast_current(nbo.as_ptr(), nbv.as_ptr(), v28.as_ptr(), kind.as_ptr(), lk.as_ptr(), wd, cu, p, m_adj, n, out);
}
// mesh buffers from the stored world: V F vfOff vfAdj (slots 0-6 topology) and the tile values in slots 28-36
#[no_mangle]
pub unsafe extern "C" fn hp_mesh_stored(
    cent: *const f64,
    k9: *const f64,
    m_adj: usize,
    n: usize,
    m: usize,
    out: *mut f64,
) {
    let mut ti = vec![0.0f64; 6 * n];
    let tl = TILE.lock().expect("tile store mutex poisoned");
    for i in 0..n {
        ti[6 * i] = tl[2].at(i);
        ti[6 * i + 1] = tl[0].at(i);
        ti[6 * i + 2] = if tl[1].at(i) != 0.0 { 1.0 } else { 0.0 };
        ti[6 * i + 3] = if tl[3].at(i) != 0.0 { 1.0 } else { 0.0 };
        ti[6 * i + 4] = tl[4].at(i);
        ti[6 * i + 5] = tl[5].at(i);
    }
    let (nbo, nbv) = (nb_f64(4), nb_f64(5));
    let (vfo, vfv) = (nb_f64(2), nb_f64(3));
    let store = STORE.lock().expect("mesh store mutex poisoned");
    let (v28, f1) = (store[28].wide(), store[1].wide());
    hp_mesh(
        v28.as_ptr(),
        cent,
        f1.as_ptr(),
        vfo.as_ptr(),
        vfv.as_ptr(),
        ti.as_ptr(),
        nbo.as_ptr(),
        nbv.as_ptr(),
        m_adj,
        k9,
        n,
        m,
        out,
    );
}

// generate 1단계: 저장소의 면 목록(slot 1)에서 면 이웃(3,4)과 타일 이웃(7,8)을 만들어 Rust 에 보관
#[no_mangle]
pub unsafe extern "C" fn hp_gen_topology(n: usize, k: usize) {
    let mut st = STORE.lock().expect("mesh store mutex poisoned");
    if st.len() < 9 {
        st.resize_with(9, Col::empty)
    }
    let mut em = std::collections::HashMap::with_capacity(2 * k);
    let mut cn = vec![0usize; 3 * k];
    let mut c = vec![0usize; k];
    let mut nb = vec![[0usize; 6]; n];
    let mut d = vec![0usize; n];
    for f in 0..k {
        let q = [st[1].at(3 * f) as usize, st[1].at(3 * f + 1) as usize, st[1].at(3 * f + 2) as usize];
        for (x, y) in [(q[0], q[1]), (q[1], q[2]), (q[2], q[0])] {
            let key = if x < y { x * n + y } else { y * n + x };
            match em.get(&key) {
                None => {
                    em.insert(key, f);
                }
                Some(&o) => {
                    cn[3 * f + c[f]] = o;
                    c[f] += 1;
                    cn[3 * o + c[o]] = f;
                    c[o] += 1
                }
            }
            for (a, b) in [(x, y), (y, x)] {
                if !nb[a][..d[a]].contains(&b) {
                    nb[a][d[a]] = b;
                    d[a] += 1
                }
            }
        }
    }
    let (mut co, mut ca) = (vec![0.0], Vec::with_capacity(3 * k));
    for f in 0..k {
        ca.extend(cn[3 * f..3 * f + c[f]].iter().map(|&x| x as f64));
        co.push(ca.len() as f64)
    }
    let (mut no, mut na) = (vec![0.0], Vec::with_capacity(6 * n));
    for i in 0..n {
        nb[i][..d[i]].sort();
        na.extend(nb[i][..d[i]].iter().map(|&x| x as f64));
        no.push(na.len() as f64)
    }
    let mut nb = NB.lock().expect("neighbor store mutex poisoned");
    nb[0] = co.iter().map(|&x| x as u32).collect();
    nb[1] = ca.iter().map(|&x| x as u32).collect();
    nb[4] = no.iter().map(|&x| x as u32).collect();
    nb[5] = na.iter().map(|&x| x as u32).collect();
}
#[no_mangle]
pub unsafe extern "C" fn hp_store_ptr(i: usize) -> *const f64 {
    if i >= 3 && i <= 8 {
        return NB.lock().expect("neighbor store mutex poisoned")[i - 3].as_ptr() as *const f64;
    }
    let mut s = STORE_SCRATCH.lock().expect("mesh scratch mutex poisoned");
    *s = STORE.lock().expect("mesh store mutex poisoned")[i].wide();
    s.as_ptr()
}
#[no_mangle]
pub unsafe extern "C" fn hp_store_len(i: usize) -> usize {
    if i >= 3 && i <= 8 {
        return NB.lock().expect("neighbor store mutex poisoned")[i - 3].len();
    }
    STORE.lock().expect("mesh store mutex poisoned")[i].len()
}

// 2단계: 저해상도 지형이 읽는 판 배열을 PL_OUT 에서 바로 채움 (JS 객체를 거치지 않음)
#[no_mangle]
pub unsafe extern "C" fn hp_fw_from_plates(m: usize) {
    let b = std::slice::from_raw_parts(hp_plates_ptr(), 3 + 23 * m);
    let mut w = fw();
    let at = |k: usize| &b[3 + k * m..3 + (k + 1) * m];
    let int = |k: usize| at(k).iter().map(|&x| x as i32).collect::<Vec<i32>>();
    let f32s = |k: usize| at(k).iter().map(|&x| x as f32).collect::<Vec<f32>>();
    w.pl = int(0);
    w.src = int(7);
    w.dd = f32s(8);
    w.cv = f32s(3);
    w.sh = f32s(4);
    w.op = int(2);
    w.crust = at(19).iter().map(|&x| x as u8).collect();
    w.crust_margin = f32s(22);
    w.other = int(9);
    w.stress = f32s(5);
    w.crust_cell = at(20).iter().map(|&x| x as i16).collect();
    w.crust_core = at(21).iter().map(|&x| x as u8).collect();
}

// 3단계: 지형 기복 입력(화산 봉우리 45, 화산체 46, 충돌대 핵 47)을 Rust 가 저장소에 만듦
pub(crate) unsafe extern "C" fn hp_gen_relief_inputs(nvl: usize, m: usize, sut: u32) {
    let mut st = STORE.lock().expect("mesh store mutex poisoned");
    if st.len() < 48 {
        st.resize_with(48, Col::empty)
    }
    let vo = VO_OUT.lock().expect("volcano output mutex poisoned");
    let on = |x: f64| x == x && x != 0.0;
    let (mut pk, mut vol) = (Vec::new(), Vec::with_capacity(16 * nvl));
    for q in 0..nvl {
        let v = &vo[19 * q..19 * q + 19];
        if on(v[18]) {
            pk.extend_from_slice(&[v[0], v[1], v[2], v[10], v[18]]);
        }
        vol.extend_from_slice(&v[0..9]);
        vol.extend_from_slice(&v[12..15]);
        let (o, t) = (on(v[16]), on(v[15]));
        vol.extend_from_slice(&[
            v[11],
            v[10],
            v[9],
            ((if o { 1 } else { 2 }) | (if o && t { 4 } else { 0 }) | (if !o && t { 8 } else { 0 })) as f64,
        ]);
    }
    let b = std::slice::from_raw_parts(hp_plates_ptr(), 3 + 23 * m);
    let mut core = std::collections::BTreeSet::new();
    if sut != 0 && b[1] != 0.0 {
        for q in 0..m {
            if b[3 + 21 * m + q] as u8 != 0 {
                core.insert(b[3 + 20 * m + q] as i16);
            }
        }
    }
    st[45] = Col::pack(pk);
    st[46] = Col::pack(vol);
    st[47] = Col::pack(core.into_iter().map(|x| x as f64).collect::<Vec<f64>>());
}
impl Col {
    pub(crate) fn pack<V: AsRef<[f64]> + Into<Vec<f64>>>(src: V) -> Col {
        let v: &[f64] = src.as_ref();
        let (mut u, mut i, mut f) = (true, true, true);
        for &x in v {
            u &= (x as u8 as f64).to_bits() == x.to_bits();
            i &= (x as i32 as f64).to_bits() == x.to_bits();
            f &= !x.is_finite() || x.abs() <= f32::MAX as f64;
            if !(u || i || f) {
                break;
            }
        }
        if u {
            Col::U8(v.iter().map(|&x| x as u8).collect())
        } else if i {
            Col::I32(v.iter().map(|&x| x as i32).collect())
        } else if f {
            Col::F32(v.iter().map(|&x| x as f32).collect())
        } else {
            Col::F64(src.into())
        }
    }
    pub(crate) fn at(&self, i: usize) -> f64 {
        match self {
            Col::U8(v) => v[i] as f64,
            Col::I32(v) => v[i] as f64,
            Col::F32(v) => v[i] as f64,
            Col::F64(v) => v[i],
        }
    }
    pub(crate) fn len(&self) -> usize {
        match self {
            Col::U8(v) => v.len(),
            Col::I32(v) => v.len(),
            Col::F32(v) => v.len(),
            Col::F64(v) => v.len(),
        }
    }
    pub(crate) fn empty() -> Col {
        Col::U8(Vec::new())
    }
    pub(crate) fn wide(&self) -> Vec<f64> {
        (0..self.len()).map(|i| self.at(i)).collect()
    }
}
pub(crate) static WORLD_STORE: std::sync::Mutex<Vec<Col>> = std::sync::Mutex::new(Vec::new());
pub(crate) fn world_split<'a>(pre: &'a [f64], t: &'a [f64], r: &'a [f64], n: usize, k: usize) -> Vec<&'a [f64]> {
    struct C<'a>(&'a [f64], usize);
    impl<'a> C<'a> {
        fn t(&mut self, m: usize) -> &'a [f64] {
            let d: &'a [f64] = self.0;
            let v = &d[self.1..self.1 + m];
            self.1 += m;
            v
        }
    }
    let mut w: Vec<&'a [f64]> = (0..12).map(|j| &pre[j * n..(j + 1) * n]).collect();
    let mut c = C(t, 0);
    for m in [n, 3 * n, n, 3 * n, n, n, n, n, n, n, n, n, n, n, k] {
        w.push(c.t(m));
    }
    c.t(1 + 2 * k);
    let on = c.t(1)[0] as usize;
    c.t(on + k + n);
    let land = c.t(n);
    let dist = c.t(n);
    w.push(land);
    w.push(dist);
    let has = r[2] != 0.0;
    let nr = r[3] as usize;
    let mut c = C(r, 4);
    let ch = c.t(k);
    let rv = c.t(k);
    let acc = c.t(k);
    let dl = c.t(n);
    let ht = c.t(n);
    let kind = c.t(n);
    let lk = c.t(n);
    let prn = c.t(n);
    w[21] = prn;
    for v in [ch, rv, acc, dl, ht, kind, lk] {
        w.push(v);
    }
    for _ in 0..4 {
        w.push(c.t(n));
    }
    w.push(c.t(if has { k } else { 0 }));
    w.push(c.t(if has { 5 * k } else { 0 }));
    w.push(c.t(3 * nr));
    w.push(c.t(1));
    w.push(c.t(k));
    w.push(c.t(on));
    w
}
pub(crate) unsafe fn world_keep(pre: &[f64], t: &[f64], r: &[f64], n: usize, k: usize) {
    *WORLD_STORE.lock().expect("world store mutex poisoned") = world_split(pre, t, r, n, k)
        .into_iter()
        .enumerate()
        // 29 ch, 36 prA, 42 riv 는 생성 뒤 아무도 읽지 않으므로 버린다(순번은 유지)
        .map(|(i, c)| Col::pack(if matches!(i, 29 | 36 | 42) { &c[..0] } else { c }))
        .collect();
    // 타일 필드(kind lk ht dl pl cc)는 JS를 거치지 않고 f32 한 벌로 둔다
    let w = WORLD_STORE.lock().expect("world store mutex poisoned");
    let mut tile = TILE.lock().expect("tile store mutex poisoned");
    tile.clear();
    for (dst, src) in [34, 35, 33, 32, 0, 4].into_iter().enumerate() {
        tile.push(Col::pack(
            (0..w[src].len())
                .map(|i| w[src].at(i))
                .map(|x| match dst {
                    2 => x as f32,
                    4 | 5 => x as i32 as f32,
                    _ => x as u8 as f32,
                } as f64)
                .collect::<Vec<f64>>(),
        ));
    }
}
// 저장 자료형 그대로 읽기: kind 0 u8, 1 i32, 2 f32, 3 f64
#[no_mangle]
pub unsafe extern "C" fn hp_world_kind(id: usize) -> u32 {
    match WORLD_STORE.lock().expect("world store mutex poisoned")[id] {
        Col::U8(_) => 0,
        Col::I32(_) => 1,
        Col::F32(_) => 2,
        Col::F64(_) => 3,
    }
}
#[no_mangle]
pub unsafe extern "C" fn hp_world_col(id: usize) -> *const u8 {
    match &WORLD_STORE.lock().expect("world store mutex poisoned")[id] {
        Col::U8(v) => v.as_ptr(),
        Col::I32(v) => v.as_ptr() as *const u8,
        Col::F32(v) => v.as_ptr() as *const u8,
        Col::F64(v) => v.as_ptr() as *const u8,
    }
}
#[no_mangle]
pub unsafe extern "C" fn hp_world_len(id: usize) -> usize {
    WORLD_STORE.lock().expect("world store mutex poisoned")[id].len()
}

// ===== 판 격자(rp, 공간 해시)는 Rust 가 만들고 보관. JS 왕복 없음 =====
pub(crate) static PLATE_GRID: std::sync::Mutex<(Vec<u32>, Vec<u32>, Vec<f64>)> =
    std::sync::Mutex::new((Vec::new(), Vec::new(), Vec::new()));
pub(crate) unsafe extern "C" fn hp_plate_grid(rp: *const f64, len: usize, c: *const f64, out: *mut f64) {
    let rp = std::slice::from_raw_parts(rp, len);
    let c = std::slice::from_raw_parts(c, 3);
    let n = len / 3;
    const CELLS: usize = 262144;
    let key: Vec<i64> = (0..n)
        .map(|i| {
            ((rp[3 * i] + 1.0) / c[0]).floor() as i64 * 4096
                + ((rp[3 * i + 1] + 1.0) / c[1]).floor() as i64 * 64
                + ((rp[3 * i + 2] + 1.0) / c[2]).floor() as i64
        })
        .collect();
    let ok = |k: i64| k >= 0 && (k as usize) < CELLS;
    let mut off = vec![0u32; CELLS + 1];
    for &k in &key {
        if ok(k) {
            off[k as usize + 1] += 1;
        }
    }
    for k in 0..CELLS {
        off[k + 1] += off[k];
    }
    let mut at = off.clone();
    let mut idx = vec![0u32; off[CELLS] as usize];
    for i in 0..n {
        if ok(key[i]) {
            let k = key[i] as usize;
            idx[at[k] as usize] = i as u32;
            at[k] += 1;
        }
    }
    *out = idx.len() as f64;
    *PLATE_GRID.lock().expect("plate grid mutex poisoned") = (off, idx, rp.to_vec());
}

#[no_mangle]
pub unsafe extern "C" fn hp_plate_grid_apply() {
    let g = PLATE_GRID.lock().expect("plate grid mutex poisoned");
    let mut w = fw();
    w.grid_off = g.0.clone();
    w.grid_idx = g.1.clone();
    w.rp = g.2.clone();
}

// ===== 생성 단계의 입력 조립: 메시, 해안 거리·해류, 범람원. 필요한 배열은 Rust 안에서 읽는다 =====
#[no_mangle]
pub unsafe extern "C" fn hp_mesh_run(n: usize, m: usize, rlx: u32, sea: f64, seed: f64, cc: u32, out: *mut f64) {
    let c = &*std::ptr::addr_of!(C);
    let k9 = [rlx as f64, sea, seed, c[1876], c[1877], c[1878], c[1879], c[1880], c[1885], c[1886], cc as f64];
    let m_adj = NB.lock().expect("neighbor store mutex poisoned")[5].len();
    hp_mesh_stored(GRID.lock().expect("grid data mutex poisoned")[2].as_ptr(), k9.as_ptr(), m_adj, n, m, out);
}
#[no_mangle]
pub unsafe extern "C" fn hp_coast_run(n: usize, level: f64, reach: f64, wind: f64, air: f64, wt: f64, out: *mut f64) {
    let c = &*std::ptr::addr_of!(C);
    let round = |x: f64| (x + 0.5).floor();
    let ha = round((round(c[88] * level / c[89]) + 1.0) * reach).max(1.0);
    let hm = round(c[86] * level / c[87]).max(3.0).max(ha);
    let w = WORLD_STORE.lock().expect("world store mutex poisoned");
    let (wd, cu) = (w[13].wide(), w[14].wide());
    let mut w4 = vec![0.0; 4 * n];
    for i in 0..n {
        w4[4 * i] = 1.0;
        w4[4 * i + 1..4 * i + 4].copy_from_slice(&wd[3 * i..3 * i + 3]);
    }
    let p = [hm, ha, c[90], level, wind, air, wt];
    let m_adj = NB.lock().expect("neighbor store mutex poisoned")[5].len();
    hp_coast_stored(w4.as_ptr(), cu.as_ptr(), p.as_ptr(), m_adj, n, out);
}
#[no_mangle]
pub unsafe extern "C" fn hp_floodplain_run(n: usize, k: usize, level: f64, out: *mut f64) {
    let c = &*std::ptr::addr_of!(C);
    let p: [f64; 10] = std::array::from_fn(|i| c[1417 + i]);
    hp_rg_floodplain(n, k, p.as_ptr(), level, out);
}

#[cfg(test)]
mod tests {
    use super::hp_density;
    #[test]
    fn density_range_and_stats() {
        let t = [1.0, 2.0, 3.0, 4.0, 5.0, 10.0, 10.0];
        let off = [0.0, 5.0, 7.0];
        let mut o = [0.0; 4 + 324];
        unsafe {
            hp_density(t.as_ptr(), t.as_ptr(), off.as_ptr(), 2, f64::NAN, f64::NAN, 0.0, 1.0, 2.0, o.as_mut_ptr())
        }
        assert_eq!((o[0], o[1], o[2]), (1.0, 10.0, 9.0 / 160.0));
        assert_eq!((o[4 + 160], o[4 + 161]), (3.0, 3.0));
        assert!((o[4..164].iter().sum::<f64>() - 1.0).abs() < 1e-6);
        assert!(o[3] > 0.0);
    }
}
