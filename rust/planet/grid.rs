use crate::core_defs::{cross, fd_cos, fd_sin, norm, rnd, rng_state, set_rng_state, Mulberry};
use std::collections::HashMap;
// hex_planet 이식 1단계: ico2 구면 격자 (JS와 정점·면 순서 동일)
pub(crate) static IN: std::sync::Mutex<[f64; 96]> = std::sync::Mutex::new([0.0; 96]); // 정점 12개(36) + 면 20개(60)
pub(crate) static V: std::sync::Mutex<Vec<f64>> = std::sync::Mutex::new(Vec::new());
pub(crate) static F: std::sync::Mutex<Vec<u32>> = std::sync::Mutex::new(Vec::new());
#[no_mangle]
pub extern "C" fn input() -> *mut f64 {
    IN.lock().expect("icosahedron input mutex poisoned").as_mut_ptr()
}
#[no_mangle]
pub extern "C" fn build(n: usize) {
    let a = IN.lock().expect("icosahedron input mutex poisoned");
    let mut v = V.lock().expect("icosahedron vertices mutex poisoned");
    let mut f = F.lock().expect("icosahedron faces mutex poisoned");
    v.clear();
    f.clear();
    let mut map = HashMap::new();
    let mut g = vec![0u32; (n + 1) * (n + 1)];
    for q in 0..20 {
        let c = |k: usize| {
            let i = a[36 + q * 3 + k] as usize;
            [a[i * 3], a[i * 3 + 1], a[i * 3 + 2]]
        };
        let (x, y, z) = (c(0), c(1), c(2));
        for i in 0..=n {
            for j in 0..=n - i {
                let w = (n - i - j) as f64;
                let mut p = [0.0; 3];
                for d in 0..3 {
                    p[d] = x[d] * w + y[d] * i as f64 + z[d] * j as f64
                }
                let p = norm(p);
                let key = p.map(|u| (u * 100000.0 + 0.5).floor() as i64);
                g[i * (n + 1) + j] = *map.entry(key).or_insert_with(|| {
                    v.extend_from_slice(&p);
                    (v.len() / 3 - 1) as u32
                });
            }
        }
        let at = |i: usize, j: usize| g[i * (n + 1) + j];
        for i in 0..n {
            for j in 0..n - i {
                f.extend_from_slice(&[at(i, j), at(i + 1, j), at(i, j + 1)]);
                if i + j < n - 1 {
                    f.extend_from_slice(&[at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)])
                }
            }
        }
    }
}
#[no_mangle]
pub extern "C" fn verts() -> *const f64 {
    V.lock().expect("icosahedron vertices mutex poisoned").as_ptr()
}
#[no_mangle]
pub extern "C" fn faces() -> *const u32 {
    F.lock().expect("icosahedron faces mutex poisoned").as_ptr()
}
#[no_mangle]
pub extern "C" fn vlen() -> usize {
    V.lock().expect("icosahedron vertices mutex poisoned").len()
}
#[no_mangle]
pub extern "C" fn flen() -> usize {
    F.lock().expect("icosahedron faces mutex poisoned").len()
}
impl Mulberry {
    pub fn new(a: u32) -> Self {
        Self(a, false)
    }
    pub fn next(&mut self) -> f64 {
        if self.1 {
            return rnd();
        }
        self.0 = self.0.wrapping_add(0x6D2B79F5);
        let a = self.0;
        let mut t = (a ^ (a >> 15)).wrapping_mul(1 | a);
        t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
        (t ^ (t >> 14)) as f64 / 4294967296.0
    }
}
#[no_mangle]
pub extern "C" fn vn(x: f64, y: f64, z: f64, seed: u32) -> f64 {
    let (xi, yi, zi) = (x.floor(), y.floor(), z.floor());
    let s = |t: f64| t * t * (3.0 - 2.0 * t);
    let (fx, fy, fz) = (s(x - xi), s(y - yi), s(z - zi));
    let a = (xi as i64 as u32).wrapping_mul(374761393).wrapping_add(seed.wrapping_mul(144665));
    let b = (yi as i64 as u32).wrapping_mul(668265263);
    let c = (zi as i64 as u32).wrapping_mul(1274126177);
    // 격자점 8개의 해시를 SIMD 로 4개씩 계산 (스칼라 hf/lerp 와 같은 연산·순서). 순서: (i,j)=(0,0),(0,1),(1,0),(1,1)
    #[cfg(target_arch = "wasm32")]
    {
        use core::arch::wasm32::*;
        let base = i32x4_add(
            i32x4_splat(a.wrapping_add(b).wrapping_add(c) as i32),
            i32x4(0, 668265263u32 as i32, 374761393, (374761393u32 + 668265263) as i32),
        );
        let e = |h: v128| {
            let h = i32x4_mul(v128_xor(h, u32x4_shr(h, 13)), i32x4_splat(1274126177));
            let h = v128_xor(h, u32x4_shr(h, 16));
            let n = f64x2_splat(4294967295.0);
            let p = f64x2_div(f64x2_convert_low_u32x4(h), n);
            let q = f64x2_div(f64x2_convert_low_u32x4(i32x4_shuffle::<2, 3, 2, 3>(h, h)), n);
            let r = f64x2_add(p, f64x2_mul(f64x2_sub(q, p), f64x2_splat(fx)));
            let (r0, r1) = (f64x2_extract_lane::<0>(r), f64x2_extract_lane::<1>(r));
            r0 + (r1 - r0) * fy
        };
        let (e0, e1) = (e(base), e(i32x4_add(base, i32x4_splat(1274126177))));
        e0 + (e1 - e0) * fz
    }
    // 네이티브(cargo test)용 스칼라 경로: 위 SIMD 와 같은 연산·순서
    #[cfg(not(target_arch = "wasm32"))]
    {
        let base = a.wrapping_add(b).wrapping_add(c);
        let h = |o: u32| {
            let h = base.wrapping_add(o);
            let h = (h ^ (h >> 13)).wrapping_mul(1274126177);
            (h ^ (h >> 16)) as f64 / 4294967295.0
        };
        let e = |k: u32| {
            let l = |j: u32| {
                let p = h(k.wrapping_add(j));
                p + (h(k.wrapping_add(j).wrapping_add(374761393)) - p) * fx
            };
            let r0 = l(0);
            r0 + (l(668265263) - r0) * fy
        };
        let e0 = e(0);
        e0 + (e(1274126177) - e0) * fz
    }
}
pub(crate) extern "C" fn fbm3(x: f64, y: f64, z: f64, seed: u32) -> f64 {
    let (mut s, mut a, mut f, mut t) = (0.0, 0.5, 1.5, 0.0);
    for _ in 0..6 {
        s += a * vn(x * f, y * f, z * f, seed);
        t += a;
        a *= 0.5;
        f *= 2.0
    }
    s / t
}

// 3단계: 판 경계 거칠게 (JS roughenPlateBorders 대응). BUF: 좌표 3m, I: [off m+1 | adj | pl m | seeds]
pub(crate) static BUF: std::sync::Mutex<Vec<f64>> = std::sync::Mutex::new(Vec::new());
pub(crate) static I: std::sync::Mutex<Vec<i32>> = std::sync::Mutex::new(Vec::new());
#[no_mangle]
pub extern "C" fn pos(n: usize) -> *mut f64 {
    unsafe {
        let mut b = BUF.lock().expect("grid buffer mutex poisoned");
        b.resize(n, 0.0);
        b.as_mut_ptr()
    }
}
#[no_mangle]
pub extern "C" fn ints(n: usize) -> *mut i32 {
    unsafe {
        let mut b = I.lock().expect("grid integer buffer mutex poisoned");
        b.resize(n, 0);
        b.as_mut_ptr()
    }
}
pub(crate) extern "C" fn roughen(m: usize, edges: usize, ns: usize, np: usize, wob: f64, seed: u32) -> *const i32 {
    unsafe {
        let rp = BUF.lock().expect("grid buffer mutex poisoned");
        let mut a = I.lock().expect("grid integer buffer mutex poisoned");
        let base = m + 1 + edges;
        let (off, adj) = (a[..m + 1].to_vec(), a[m + 1..base].to_vec());
        let pl = a[base..base + m].to_vec();
        let seeds = a[base + m..base + m + ns].to_vec();
        let nb = |i: usize| &adj[off[i] as usize..off[i + 1] as usize];
        let at = |i: usize| [rp[i * 3], rp[i * 3 + 1], rp[i * 3 + 2]];
        let mut out = vec![0i32; m];
        for i in 0..m {
            let p = at(i);
            let mut q = [0.0; 3];
            for c in 0..3 {
                let big = (vn(
                    p[0] * 4.5 + [1.7, 9.1, 4.6][c],
                    p[1] * 4.5 + [8.3, 3.3, 7.2][c],
                    p[2] * 4.5 + [2.1, 6.4, 0.8][c],
                    seed,
                ) - 0.5)
                    * 0.34;
                let ox = [5.2, 2.4, 6.3][c];
                let oy = [1.9, 8.8, 4.4][c];
                let oz = [7.7, 3.1, 9.5][c];
                q[c] =
                    p[c] + (big + (vn(p[0] * 11.0 + ox, p[1] * 11.0 + oy, p[2] * 11.0 + oz, seed) - 0.5) * 0.16) * wob;
            }
            let q = norm(q);
            let dot = |v: usize| {
                let r = at(v);
                r[0] * q[0] + r[1] * q[1] + r[2] * q[2]
            };
            let mut cur = i;
            let mut bd = dot(i);
            for _ in 0..80 {
                let mut best = None;
                for &v in nb(cur) {
                    let d = dot(v as usize);
                    if d > bd {
                        bd = d;
                        best = Some(v as usize)
                    }
                }
                match best {
                    Some(b) => cur = b,
                    None => break,
                }
            }
            out[i] = pl[cur];
        }
        for (k, &s) in seeds.iter().enumerate() {
            out[s as usize] = k as i32
        }
        for _ in 0..6 {
            let mut comp = vec![usize::MAX; m];
            let mut pieces: Vec<(usize, Vec<usize>)> = Vec::new();
            for i in 0..m {
                if comp[i] != usize::MAX {
                    continue;
                }
                let id = pieces.len();
                let mut st = vec![i];
                comp[i] = id;
                let mut mem = Vec::new();
                while let Some(u) = st.pop() {
                    mem.push(u);
                    for &w in nb(u) {
                        let w = w as usize;
                        if comp[w] == usize::MAX && out[w] == out[i] {
                            comp[w] = id;
                            st.push(w)
                        }
                    }
                }
                pieces.push((out[i] as usize, mem));
            }
            let mut main = vec![usize::MAX; np];
            for (i, pc) in pieces.iter().enumerate() {
                if main[pc.0] == usize::MAX || pc.1.len() > pieces[main[pc.0]].1.len() {
                    main[pc.0] = i
                }
            }
            for (k, &s) in seeds.iter().enumerate() {
                let c = comp[s as usize];
                if pieces[c].0 == k {
                    main[k] = c
                }
            }
            let mut order: Vec<usize> = (0..pieces.len()).filter(|&i| main[pieces[i].0] != i).collect();
            if order.is_empty() {
                break;
            }
            order.sort_by_key(|&i| pieces[i].1.len());
            for &o in &order {
                let (plate, tiles) = &pieces[o];
                let mut cnt = vec![0u32; np];
                let (mut best, mut bc) = (-1, 0);
                for &u in tiles {
                    for &w in nb(u) {
                        let t = out[w as usize];
                        if t as usize != *plate {
                            cnt[t as usize] += 1;
                            if cnt[t as usize] > bc {
                                bc = cnt[t as usize];
                                best = t
                            }
                        }
                    }
                }
                if best >= 0 {
                    for &u in tiles {
                        out[u] = best
                    }
                }
            }
        }
        a.clear();
        a.extend_from_slice(&out);
        a.as_ptr()
    }
}
#[no_mangle]
pub extern "C" fn shape(m: usize, edges: usize, np: usize, seed: u32) {
    unsafe {
        let mut buf = BUF.lock().expect("grid buffer mutex poisoned");
        let mut ib = I.lock().expect("grid integer buffer mutex poisoned");
        let off = ib[..m + 1].to_vec();
        let adj = ib[m + 1..m + 1 + edges].to_vec();
        let base_i = m + 1 + edges;
        let sid: Vec<usize> = ib[base_i..base_i + np].iter().map(|&v| v as usize).collect();
        let tg = ib[base_i + np..base_i + 2 * np].to_vec();
        let nb = |i: usize| &adj[off[i] as usize..off[i + 1] as usize];
        let rp: Vec<[f64; 3]> = (0..m).map(|i| [buf[i * 3], buf[i * 3 + 1], buf[i * 3 + 2]]).collect();
        let r = buf[m * 3..m * 3 + 6 * np].to_vec();
        let n = |p: [f64; 3], f: f64, o: [f64; 3]| vn(p[0] * f + o[0], p[1] * f + o[1], p[2] * f + o[2], seed);
        let w: Vec<[f32; 3]> = rp
            .iter()
            .map(|&p| {
                let mut d = [0.0; 3];
                for k in 0..2 {
                    let (f, a, s) = ([1.6, 4.4][k], [0.2, 0.07][k], k as f64 * 17.0);
                    d[0] += a * (n(p, f, [5.0 + s, 0.0, 0.0]) - 0.5);
                    d[1] += a * (n(p, f, [0.0, 9.0 + s, 0.0]) - 0.5);
                    d[2] += a * (n(p, f, [0.0, 0.0, 13.0 + s]) - 0.5);
                }
                norm([p[0] + d[0], p[1] + d[1], p[2] + d[2]]).map(|v| v as f32)
            })
            .collect();
        let noise: Vec<[f32; 6]> = rp
            .iter()
            .map(|&p| {
                [
                    (3.1, [11., 0., 0.]),
                    (3.1, [0., 23., 5.]),
                    (7.4, [31., 4., 17.]),
                    (7.4, [8., 29., 2.]),
                    (15.2, [19., 3., 27.]),
                    (15.2, [5., 21., 11.]),
                ]
                .map(|(f, o)| (n(p, f, o) - 0.5) as f32)
            })
            .collect();
        let mut base = vec![0.0f32; np * m];
        for q in 0..np {
            let s = w[sid[q]].map(|v| v as f64);
            let d = &r[q * 5..q * 5 + 5];
            let a = norm(cross(s, norm([d[0] - 0.5, d[1] - 0.5, d[2] - 0.5])));
            let b = cross(s, a);
            let big = (tg[q] as f64 / (m as f64 * 0.09)).min(1.0);
            let e = 1.0 + (0.25 + d[3]) * (0.3 + 0.7 * big);
            let kk = e.sqrt();
            let cc = (d[4] - 0.5) * 1.3 * (e - 1.0) * (0.4 + 0.6 * big);
            let ph = r[5 * np + q] * 6.2832;
            let (c1, c2, c3, c4, c5, c6) =
                (ph.cos(), ph.sin(), (ph * 1.73).cos(), (ph * 1.73).sin(), (ph * 2.37).cos(), (ph * 2.37).sin());
            for i in 0..m {
                let x = w[i][0] as f64 - s[0];
                let y = w[i][1] as f64 - s[1];
                let z = w[i][2] as f64 - s[2];
                let v = noise[i].map(|t| t as f64);
                let al = x * a[0] + y * a[1] + z * a[2];
                let ac = x * b[0] + y * b[1] + z * b[2] - cc * al * al;
                let rd = x * s[0] + y * s[1] + z * s[2];
                base[q * m + i] = (((al / kk) * (al / kk) + (ac * kk) * (ac * kk) + rd * rd).sqrt()
                    + 0.13 * (v[0] * c1 + v[1] * c2)
                    + 0.047 * (v[2] * c3 + v[3] * c4)
                    + 0.014 * (v[4] * c5 + v[5] * c6)) as f32;
            }
        }
        let mut pl = vec![0i32; m];
        let mut bias = vec![0.0f32; np];
        let mut cnt = vec![0i32; np];
        let mut gain = 0.9f64;
        let mut is_seed = vec![false; m];
        for &s in &sid {
            is_seed[s] = true
        }
        let rad = |k: i32| (1.0 - 2.0 * k as f64 / m as f64).clamp(-1.0, 1.0).acos();
        let assign = |pl: &mut Vec<i32>, cnt: &mut Vec<i32>, bias: &Vec<f32>| {
            cnt.fill(0);
            for i in 0..m {
                let (mut bq, mut bv) = (0, 1e9f32);
                for q in 0..np {
                    let v = base[q * m + i] - bias[q];
                    if v < bv {
                        bv = v;
                        bq = q
                    }
                }
                pl[i] = bq as i32;
                cnt[bq] += 1
            }
            for q in 0..np {
                let s = sid[q];
                if pl[s] != q as i32 {
                    cnt[pl[s] as usize] -= 1;
                    pl[s] = q as i32;
                    cnt[q] += 1
                }
            }
        };
        for _ in 0..120 {
            assign(&mut pl, &mut cnt, &bias);
            let mut worst = 0.0f64;
            for q in 0..np {
                let er = (tg[q] - cnt[q]) as f64 / (tg[q] as f64).max(40.0);
                worst = worst.max(er.abs());
                bias[q] = (bias[q] as f64 + gain * (rad(tg[q]) - rad(cnt[q]))) as f32
            }
            if worst < 0.04 {
                break;
            }
            gain = (gain * 0.985).max(0.25)
        }
        assign(&mut pl, &mut cnt, &bias);
        let mut c = vec![0u32; np];
        let top = |c: &mut Vec<u32>| {
            let (mut bk, mut bn) = (-1i32, 0);
            for k in 0..np {
                if c[k] > bn {
                    bn = c[k];
                    bk = k as i32
                }
                c[k] = 0
            }
            (bk, bn)
        };
        for _ in 0..3 {
            let mut next = pl.clone();
            for i in 0..m {
                if sid[pl[i] as usize] == i {
                    continue;
                }
                let mut own = 0;
                for &j in nb(i) {
                    let p = pl[j as usize];
                    if p == pl[i] {
                        own += 1
                    } else {
                        c[p as usize] += 1
                    }
                }
                let (bk, bn) = top(&mut c);
                if bk >= 0 && own <= 1 && bn >= 3 {
                    next[i] = bk
                }
            }
            pl = next
        }
        let mut keep = vec![false; m];
        let mut csz = vec![0usize; np];
        let mark = |keep: &mut Vec<bool>, csz: &mut Vec<usize>, pl: &Vec<i32>| {
            keep.fill(false);
            for q in 0..np {
                let mut k = 1;
                let mut st = vec![sid[q]];
                keep[sid[q]] = true;
                while let Some(u) = st.pop() {
                    for &v in nb(u) {
                        let v = v as usize;
                        if !keep[v] && pl[v] == pl[u] {
                            keep[v] = true;
                            k += 1;
                            st.push(v)
                        }
                    }
                }
                csz[q] = k
            }
        };
        mark(&mut keep, &mut csz, &pl);
        for q in 0..np {
            if (csz[q] as f64) < 0.6 * tg[q] as f64 {
                let want = (0.85 * tg[q] as f64 + 0.5).floor() as usize;
                let mut got = csz[q];
                let mut qu = vec![sid[q]];
                let mut seen = vec![false; m];
                seen[sid[q]] = true;
                let mut h = 0;
                while h < qu.len() && got < want {
                    let u = qu[h];
                    h += 1;
                    for &v in nb(u) {
                        let v = v as usize;
                        if seen[v] {
                            continue;
                        }
                        seen[v] = true;
                        qu.push(v);
                        if pl[v] != q as i32 && !is_seed[v] && got < want {
                            pl[v] = q as i32;
                            got += 1
                        }
                    }
                }
            }
        }
        mark(&mut keep, &mut csz, &pl);
        for i in 0..m {
            if !keep[i] {
                pl[i] = -1
            }
        }
        for _ in 0..400 {
            let mut left = 0;
            let mut next = pl.clone();
            for i in 0..m {
                if pl[i] < 0 {
                    for &j in nb(i) {
                        let p = pl[j as usize];
                        if p >= 0 {
                            c[p as usize] += 1
                        }
                    }
                    let (bk, _) = top(&mut c);
                    if bk >= 0 {
                        next[i] = bk
                    } else {
                        left += 1
                    }
                }
            }
            pl = next;
            if left == 0 {
                break;
            }
        }
        let mut cs: Vec<f32> =
            (0..m).map(|i| (base[pl[i] as usize * m + i] as f64 - bias[pl[i] as usize] as f64) as f32).collect();
        for &s in &sid {
            cs[s] = -9.0
        }
        let mut ord: Vec<usize> = (0..m).collect();
        ord.sort_by(|&a, &b| cs[a].partial_cmp(&cs[b]).unwrap_or(std::cmp::Ordering::Equal));
        buf.clear();
        buf.resize(m, 0.0);
        for i in 0..m {
            buf[ord[i]] = (i + 1) as f64 / m as f64
        }
        ib.clear();
        ib.extend_from_slice(&pl);
    }
}
#[no_mangle]
pub extern "C" fn out_pos() -> *const f64 {
    BUF.lock().expect("grid buffer mutex poisoned").as_ptr()
}
#[no_mangle]
pub extern "C" fn out_ints() -> *const i32 {
    I.lock().expect("grid integer buffer mutex poisoned").as_ptr()
}

// 5단계: 대륙 판 고르기 (JS pickContinentalPlates 대응). 난수는 JS의 R()을 그대로 호출.
// I: off m+1 | adj | pl m | ac np | 첫 판, BUF: 좌표 3m | 상수 16. 결과: I = 판별 대륙 여부(0/1)
#[link(wasm_import_module = "env")]
extern "C" {
    pub(crate) fn mark(i: u32);
}
#[no_mangle]
pub unsafe extern "C" fn hp_rng_swap(s: u32) -> u32 {
    let p = rng_state();
    set_rng_state(s);
    p
}
#[no_mangle]
pub extern "C" fn pick(mode: u32, m: usize, edges: usize, np: usize, share: f64) {
    unsafe {
        let buf = BUF.lock().expect("grid buffer mutex poisoned");
        let mut ib = I.lock().expect("grid integer buffer mutex poisoned");
        let off = &ib[..m + 1];
        let adj = &ib[m + 1..m + 1 + edges];
        let b0 = m + 1 + edges;
        let pl = &ib[b0..b0 + m];
        let ac: Vec<f64> = ib[b0 + m..b0 + m + np].iter().map(|&v| v as f64).collect();
        let first = ib[b0 + m + np] as usize;
        let k = &buf[m * 3..m * 3 + 16];
        let mf = m as f64;
        let target = mf * share;
        let mut area = 0.0;
        let mut cnt = 0;
        let maxa = ac.iter().fold(0.0f64, |a, &b| a.max(b));
        let mut pa = vec![false; np];
        let mut ins = vec![false; np];
        let mut padj = vec![0u32; np * np];
        let mut pc = vec![[0.0f64; 3]; np];
        for i in 0..m {
            let a = pl[i];
            if a < 0 {
                continue;
            }
            let a = a as usize;
            for d in 0..3 {
                pc[a][d] += buf[i * 3 + d]
            }
            for &j in &adj[off[i] as usize..off[i + 1] as usize] {
                let b = pl[j as usize];
                if b >= 0 && b as usize != a {
                    padj[a * np + b as usize] += 1
                }
            }
        }
        for v in pc.iter_mut() {
            *v = norm(*v)
        }
        let row = |q: usize| &padj[q * np..(q + 1) * np];
        let perim: Vec<f64> = (0..np).map(|q| (row(q).iter().sum::<u32>() as f64).max(1.0)).collect();
        let dist = |x: usize, y: usize| {
            (pc[x][0] * pc[y][0] + pc[x][1] * pc[y][1] + pc[x][2] * pc[y][2]).min(1.0).max(-1.0).acos()
        };
        let sum =
            |q: usize, f: &dyn Fn(usize) -> bool| (0..np).filter(|&j| f(j)).map(|j| row(q)[j]).sum::<u32>() as f64;
        if mode == 0 {
            pa[first] = true;
            ins[first] = true;
            area += ac[first];
            cnt += 1;
            while area < target && cnt < np {
                let (mut bq, mut bs) = (None, f64::NEG_INFINITY);
                for q in 0..np {
                    if ins[q] {
                        continue;
                    }
                    let sh = sum(q, &|j| ins[j]);
                    if sh == 0.0 {
                        continue;
                    }
                    if (target - area - ac[q]).abs() >= target - area {
                        continue;
                    }
                    let sc = sh / perim[q] + rnd() * k[0];
                    if sc > bs {
                        bs = sc;
                        bq = Some(q)
                    }
                }
                let Some(b) = bq else { break };
                pa[b] = true;
                ins[b] = true;
                area += ac[b];
                cnt += 1
            }
        } else {
            pa.fill(true);
            let ot = mf - target;
            let mut oa = 0.0;
            let mut oc = vec![false; np];
            let nbasin = if mode == 1 { 2 } else { 1 };
            let mut by: Vec<usize> = (0..np).collect();
            by.sort_by(|&x, &y| ac[y].total_cmp(&ac[x]));
            let mut fit: Vec<usize> = by.iter().copied().filter(|&q| ac[q] <= ot * k[1]).collect();
            if fit.is_empty() {
                fit.push(by[np - 1])
            }
            let s0 = fit[(rnd() * (fit.len().min(2) as f64)) as usize];
            let mut seeds = vec![s0];
            let mut sa = ac[s0];
            while seeds.len() < nbasin {
                let (mut far, mut fd) = (None, -1.0f64);
                for &q in &by {
                    if seeds.contains(&q) || ac[q] > (ot - sa) * k[2] {
                        continue;
                    }
                    let mut mn = 9.0f64;
                    for &s in &seeds {
                        mn = mn.min(dist(q, s))
                    }
                    mn += rnd() * k[3] + k[4] * ac[q] / maxa;
                    if mn > fd {
                        fd = mn;
                        far = Some(q)
                    }
                }
                let Some(f) = far else { break };
                seeds.push(f);
                sa += ac[f]
            }
            for &q in &seeds {
                oc[q] = true;
                pa[q] = false;
                oa += ac[q]
            }
            while oa < ot {
                let (mut bq, mut bs) = (None, f64::NEG_INFINITY);
                let gap = ot - oa;
                for q in 0..np {
                    if oc[q] {
                        continue;
                    }
                    let sh = sum(q, &|j| oc[j]);
                    if sh == 0.0 {
                        continue;
                    }
                    if (gap - ac[q]).abs() >= gap {
                        continue;
                    }
                    let sc = k[5] * sh / perim[q] + k[6] * ac[q] / maxa + rnd() * k[7];
                    if sc > bs {
                        bs = sc;
                        bq = Some(q)
                    }
                }
                let Some(b) = bq else { break };
                oc[b] = true;
                pa[b] = false;
                oa += ac[b]
            }
        }
        let mut ca = 0.0;
        for q in 0..np {
            if pa[q] {
                ca += ac[q]
            }
        }
        for _ in 0..2 {
            for q in 0..np {
                if ac[q] > k[8] * mf {
                    continue;
                }
                let ct = sum(q, &|j| pa[j]);
                let o = sum(q, &|j| !pa[j]);
                let tot = o + ct;
                if tot == 0.0 {
                    continue;
                }
                if pa[q] && o / tot > k[9] && ca - ac[q] > mf * (share - k[10]) {
                    pa[q] = false;
                    ca -= ac[q]
                } else if !pa[q] && ct / tot > k[11] {
                    pa[q] = true;
                    ca += ac[q]
                }
            }
        }
        if mode != 0 {
            let want = mf - target;
            let mut got = 0.0;
            let mut sel: Vec<usize> = Vec::new();
            pa.fill(true);
            loop {
                let gap = want - got;
                let (mut pk, mut ps) = (None, f64::NEG_INFINITY);
                for q in 0..np {
                    if !pa[q] || (!sel.is_empty() && (gap - ac[q]).abs() >= gap) {
                        continue;
                    }
                    let touch = sum(q, &|j| !pa[j]);
                    let mut md = k[12];
                    for &s in &sel {
                        md = md.min(dist(q, s))
                    }
                    let sc = (if touch != 0.0 { -10.0 - touch / perim[q] } else { 0.0 })
                        + (if sel.is_empty() { 0.0 } else { md })
                        + k[13] * ac[q] / maxa
                        + rnd() * k[14]
                        - (if sel.is_empty() && ac[q] > want * k[15] { 20.0 } else { 0.0 });
                    if sc > ps {
                        ps = sc;
                        pk = Some(q)
                    }
                }
                let Some(p) = pk else { break };
                pa[p] = false;
                sel.push(p);
                got += ac[p]
            }
        }
        if !pa.contains(&true) {
            pa[first] = true
        }
        ib.clear();
        ib.extend(pa.iter().map(|&c| c as i32));
    }
}

#[no_mangle]
pub extern "C" fn out_len() -> usize {
    ib().len()
}
// 6단계: 타일·코너 인접 그래프, 잎 판 병합, 바다 분지 나누기
pub(crate) fn ib() -> std::sync::MutexGuard<'static, Vec<i32>> {
    I.lock().expect("grid integer buffer mutex poisoned")
}
// I: 면 3k. 결과: off n+1 | adj
#[no_mangle]
pub extern "C" fn tile_graph(n: usize, k: usize) {
    let mut b = ib();
    let mut s = vec![[0i32; 6]; n];
    let mut c = vec![0usize; n];
    for q in b[..3 * k].chunks(3) {
        for (x, y) in [(0, 1), (0, 2), (1, 0), (1, 2), (2, 0), (2, 1)] {
            let (a, v) = (q[x] as usize, q[y]);
            if !s[a][..c[a]].contains(&v) {
                s[a][c[a]] = v;
                c[a] += 1
            }
        }
    }
    let mut out = vec![0i32];
    for i in 0..n {
        out.push(out[i] + c[i] as i32)
    }
    for i in 0..n {
        s[i][..c[i]].sort();
        out.extend_from_slice(&s[i][..c[i]])
    }
    *b = out;
}
// I: 면 3k. 결과: 면마다 이웃 3개(닫힌 구면), 없으면 -1
#[no_mangle]
pub extern "C" fn corner_graph(n: usize, k: usize) {
    let mut b = ib();
    let mut em = std::collections::HashMap::new();
    let mut cn = vec![-1i32; 3 * k];
    let mut c = vec![0usize; k];
    for f in 0..k {
        let q = &b[f * 3..f * 3 + 3];
        for (x, y) in [(q[0], q[1]), (q[1], q[2]), (q[2], q[0])] {
            let (x, y) = (x as usize, y as usize);
            let key = if x < y { x * n + y } else { y * n + x };
            match em.get(&key) {
                None => {
                    em.insert(key, f);
                }
                Some(&o) => {
                    cn[f * 3 + c[f]] = o as i32;
                    c[f] += 1;
                    cn[o * 3 + c[o]] = f as i32;
                    c[o] += 1
                }
            }
        }
    }
    *b = cn;
}
// I: off m+1 | adj | pl m. 결과: pl m | 지운 판 번호들(순서대로)
pub(crate) extern "C" fn merge_leaves(m: usize, edges: usize, np: usize) {
    let mut b = ib();
    let off = b[..m + 1].to_vec();
    let adj = b[m + 1..m + 1 + edges].to_vec();
    let mut pl = b[m + 1 + edges..].to_vec();
    let mut n = np;
    let mut gone = Vec::new();
    let mut guard = 0;
    while guard < n * 2 {
        let mut area = vec![0usize; n];
        let mut nbrs = vec![std::collections::BTreeSet::new(); n];
        for i in 0..m {
            let p = pl[i] as usize;
            area[p] += 1;
            for &j in &adj[off[i] as usize..off[i + 1] as usize] {
                let t = pl[j as usize];
                if t != pl[i] {
                    nbrs[p].insert(t);
                }
            }
        }
        let mut leaf = None;
        let (mut best, mut to) = (usize::MAX, 0);
        for q in 0..n {
            if nbrs[q].len() == 1 && area[q] < best {
                leaf = Some(q as i32);
                best = area[q];
                to = *nbrs[q].iter().next().unwrap()
            }
        }
        let Some(l) = leaf else { break };
        let dest = if to > l { to - 1 } else { to };
        for p in pl.iter_mut() {
            if *p == l {
                *p = dest
            } else if *p > l {
                *p -= 1
            }
        }
        gone.push(l);
        n -= 1;
        guard += 1
    }
    pl.extend(gone);
    *b = pl;
}
// I: off n+1 | adj | kind n. 결과: sr n | d n | 분지별 타일 수
#[no_mangle]
pub extern "C" fn sea_basins(n: usize, edges: usize, h: i32) {
    let mut b = ib();
    let off = b[..n + 1].to_vec();
    let adj = b[n + 1..n + 1 + edges].to_vec();
    let kind = b[n + 1 + edges..].to_vec();
    let nb = |i: usize| adj[off[i] as usize..off[i + 1] as usize].iter().map(|&v| v as usize);
    let mut sr = vec![-1i32; n];
    let mut d = vec![-1i32; n];
    let mut qu: Vec<usize> = (0..n).filter(|&i| kind[i] > 1).collect();
    for &i in &qu {
        d[i] = 0
    }
    let water = n - qu.len();
    let mut sizes = Vec::new();
    if water > 0 && qu.is_empty() {
        sr.fill(0);
        d.fill(9);
        sizes.push(n as i32)
    } else if water > 0 {
        let mut k = 0;
        while k < qu.len() {
            let u = qu[k];
            k += 1;
            for w in nb(u) {
                if d[w] < 0 {
                    d[w] = d[u] + 1;
                    qu.push(w)
                }
            }
        }
        let key = |a: usize| d[a] as f64 + ((a as u32).wrapping_mul(2654435761u32) % 1000) as f64 / 1000.0;
        let mut ws: Vec<usize> = (0..n).filter(|&i| kind[i] < 2).collect();
        ws.sort_by(|&x, &y| key(y).total_cmp(&key(x)));
        let (mut par, mut pk, mut lab, mut done) =
            (Vec::<usize>::new(), Vec::<i32>::new(), vec![0usize; n], vec![false; n]);
        fn fd(p: &mut [usize], mut x: usize) -> usize {
            while p[x] != x {
                p[x] = p[p[x]];
                x = p[x]
            }
            x
        }
        for &i in &ws {
            let mut rs = Vec::new();
            for w in nb(i) {
                if done[w] {
                    let r = fd(&mut par, lab[w]);
                    if !rs.contains(&r) {
                        rs.push(r)
                    }
                }
            }
            if rs.is_empty() {
                lab[i] = par.len();
                par.push(lab[i]);
                pk.push(d[i])
            } else {
                rs.sort_by(|&x, &y| pk[y].cmp(&pk[x]));
                for &r in &rs[1..] {
                    if pk[rs[0]].min(pk[r]) - d[i] < h {
                        par[r] = rs[0]
                    }
                }
                lab[i] = rs[0]
            }
            done[i] = true
        }
        let mut mem = vec![Vec::<usize>::new(); par.len()];
        for i in 0..n {
            if done[i] {
                let r = fd(&mut par, lab[i]);
                sr[i] = r as i32;
                mem[r].push(i)
            }
        }
        let mut cnt: Vec<usize> = mem.iter().map(|v| v.len()).collect();
        let min = 3.max((n as f64 / 700.0 + 0.5).floor() as usize);
        let mut order: Vec<usize> = (0..cnt.len()).filter(|&r| cnt[r] > 0).collect();
        order.sort_by_key(|&r| cnt[r]);
        for &r in &order {
            if cnt[r] >= min {
                continue;
            }
            let mut c2 = std::collections::BTreeMap::new();
            for &t in &mem[r] {
                for w in nb(t) {
                    if sr[w] >= 0 && sr[w] as usize != r {
                        *c2.entry(sr[w] as usize).or_insert(0) += 1
                    }
                }
            }
            let (mut best, mut bn) = (None, 0);
            for (&q, &v) in &c2 {
                if v > bn {
                    bn = v;
                    best = Some(q)
                }
            }
            if let Some(q) = best {
                let moved = std::mem::take(&mut mem[r]);
                for &t in &moved {
                    sr[t] = q as i32
                }
                mem[q].extend(moved);
                cnt[q] += cnt[r];
                cnt[r] = 0
            }
        }
        let mut ids: Vec<usize> = (0..cnt.len()).filter(|&r| cnt[r] > 0).collect();
        ids.sort_by(|&x, &y| cnt[y].cmp(&cnt[x]));
        let mut map = vec![0i32; cnt.len()];
        for (k, &r) in ids.iter().enumerate() {
            map[r] = k as i32;
            sizes.push(cnt[r] as i32)
        }
        for s in sr.iter_mut() {
            if *s >= 0 {
                *s = map[*s as usize]
            }
        }
    }
    sr.extend(d);
    sr.extend(sizes);
    *b = sr;
}

// 육지 덩어리 (JS seaMap, landMap 공용). I: off n+1 | adj | kind n. 결과: 육지 수 m | 방문 순서 m | 덩어리별 크기
#[no_mangle]
pub extern "C" fn land_comps(n: usize, edges: usize) {
    let mut b = ib();
    let (mut seen, mut st, mut ord, mut sizes) = (vec![false; n], Vec::new(), Vec::new(), Vec::new());
    {
        let off = &b[..n + 1];
        let adj = &b[n + 1..n + 1 + edges];
        let kind = &b[n + 1 + edges..];
        for i in 0..n {
            if kind[i] <= 1 || seen[i] {
                continue;
            }
            let start = ord.len();
            seen[i] = true;
            st.push(i);
            while let Some(u) = st.pop() {
                ord.push(u as i32);
                for &w in &adj[off[u] as usize..off[u + 1] as usize] {
                    let w = w as usize;
                    if !seen[w] && kind[w] > 1 {
                        seen[w] = true;
                        st.push(w)
                    }
                }
            }
            sizes.push((ord.len() - start) as i32);
        }
    }
    b.clear();
    b.push(ord.len() as i32);
    b.extend(ord);
    b.extend(sizes);
}

// 7단계: 타일 꼭짓점의 색·법선 부드럽게 (JS smoothRing, smoothNorm 대응)
// I: rs nv | m nv | 면 번호(고리 순) r | 면 3k | 타일 분류 nv
pub(crate) fn hyp(p: [f64; 3]) -> f64 {
    let m = p.iter().fold(0.0f64, |m, x| m.max(x.abs()));
    if m == 0.0 {
        return 0.0;
    }
    let (mut s, mut c) = (0.0f64, 0.0f64);
    for x in p {
        let n = x.abs() / m;
        let y = n * n - c;
        let t = s + y;
        c = (t - s) - y;
        s = t
    }
    s.sqrt() * m
}
pub(crate) fn or1(v: f64) -> f64 {
    if v == 0.0 || v.is_nan() {
        1.0
    } else {
        v
    }
}
// BUF: 타일 색 3nv | 상수 9. 결과: 꼭짓점 색 3r
#[no_mangle]
pub extern "C" fn smooth_ring(nv: usize, r: usize, k: usize, shore: u32) {
    unsafe {
        let mut b = BUF.lock().expect("grid buffer mutex poisoned");
        let ib = ib();
        let ids = &ib[2 * nv..2 * nv + r];
        let f = &ib[2 * nv + r..2 * nv + r + 3 * k];
        let cls = &ib[2 * nv + r + 3 * k..];
        let q = b[3 * nv..].to_vec();
        let mut out = vec![0.0; 3 * r];
        for i in 0..nv {
            let d = cls[i] as usize;
            let (rs, m) = (ib[i] as usize, ib[nv + i] as usize);
            for s in rs..rs + m {
                let fc = ids[s] as usize;
                let mut sm = [[0.0f64; 3]; 3];
                let mut n = [0.0f64; 3];
                for &t in &f[fc * 3..fc * 3 + 3] {
                    let t = t as usize;
                    let x = cls[t] as usize;
                    for c in 0..3 {
                        sm[x][c] += b[t * 3 + c]
                    }
                    n[x] += 1.0
                }
                let mut col = [sm[d][0] / n[d], sm[d][1] / n[d], sm[d][2] / n[d]];
                if shore != 0 && n[1] > 0.0 && (n[0] > 0.0 || n[2] > 0.0) {
                    let (mut w, mut wc) = ([0.0f64; 3], 0.0);
                    for x in [0, 2] {
                        if n[x] > 0.0 {
                            for c in 0..3 {
                                w[c] += sm[x][c] / n[x]
                            }
                            wc += 1.0
                        }
                    }
                    for c in 0..3 {
                        col[c] = q[c * 2] * sm[1][c] / n[1] + q[c * 2 + 1] * w[c] / wc
                    }
                }
                for c in 0..3 {
                    out[s * 3 + c] = col[c] + q[6 + c]
                }
            }
        }
        *b = out;
    }
}
// BUF: 법선 3V | 좌표 3V | 상수 6. 결과: 법선 3V (V = nv + r)
/// 지형 메시 법선: 면 법선 누적(THREE computeVertexNormals 와 동일) → 육지 평활 → 강조. 결과는 na(f32, 정점 nt개)
#[no_mangle]
pub unsafe extern "C" fn hp_mesh_normals(
    pos: *const f32,
    nt: usize,
    idx: *const u32,
    ni: usize,
    rs: *const u32,
    nv: usize,
    ids: *const u32,
    faces: *const u32,
    k: usize,
    wet: *const u8,
    q: *const f64,
    na: *mut f32,
) {
    use core::slice::{from_raw_parts as sl, from_raw_parts_mut as slm};
    let (ps, ix, rs, f, wet, q) =
        (sl(pos, 3 * nt), sl(idx, ni), sl(rs, nv + 1), sl(faces, 3 * k), sl(wet, nv), sl(q, 6));
    let ids = sl(ids, rs[nv] as usize);
    {
        let n = slm(na, 3 * nt);
        n.fill(0.0);
        for t in ix.chunks_exact(3) {
            let p = |i: u32, d: usize| ps[i as usize * 3 + d] as f64;
            let a = [0, 1, 2].map(|d| p(t[2], d) - p(t[1], d));
            let b = [0, 1, 2].map(|d| p(t[0], d) - p(t[1], d));
            let c = [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
            for &i in t {
                for d in 0..3 {
                    let o = i as usize * 3 + d;
                    n[o] = (n[o] as f64 + c[d]) as f32
                }
            }
        }
        for v in n.chunks_exact_mut(3) {
            let x = [v[0] as f64, v[1] as f64, v[2] as f64];
            let l = (x[0] * x[0] + x[1] * x[1] + x[2] * x[2]).sqrt();
            let s = 1.0 / if l == 0.0 || l.is_nan() { 1.0 } else { l };
            for d in 0..3 {
                v[d] = (x[d] * s) as f32
            }
        }
        let unit = |a: &[f32], o: usize| {
            let p = [a[3 * o] as f64, a[3 * o + 1] as f64, a[3 * o + 2] as f64];
            let l = or1(hyp(p));
            [p[0] / l, p[1] / l, p[2] / l]
        };
        let put = |a: &mut [f32], o: usize, p: [f64; 3]| {
            for c in 0..3 {
                a[o * 3 + c] = p[c] as f32
            }
        };
        let mut acc = vec![0.0f32; 3 * k];
        for i in 0..nv {
            if wet[i] != 0 {
                continue;
            }
            for s in rs[i] as usize..rs[i + 1] as usize {
                let c = ids[s] as usize * 3;
                for d in 0..3 {
                    acc[c + d] = (acc[c + d] as f64 + n[(nv + s) * 3 + d] as f64) as f32
                }
            }
        }
        for i in 0..nv {
            let r = rs[i] as usize..rs[i + 1] as usize;
            if wet[i] != 0 {
                put(n, i, unit(ps, i));
                for s in r {
                    put(n, nv + s, unit(ps, nv + s))
                }
                continue;
            }
            for s in r {
                let o = nv + s;
                let fc = ids[s] as usize;
                put(n, o, unit(&acc, fc));
                if f[3 * fc..3 * fc + 3].iter().any(|&t| wet[t as usize] != 0) {
                    let (a, p) = ([n[3 * o] as f64, n[3 * o + 1] as f64, n[3 * o + 2] as f64], unit(ps, o));
                    put(
                        n,
                        o,
                        unit_of([q[0] * a[0] + q[1] * p[0], q[2] * a[1] + q[3] * p[1], q[4] * a[2] + q[5] * p[2]]),
                    )
                }
            }
        }
    }
    crate::color_maps::hp_norm_boost(na, pos, nt);
}
fn unit_of(p: [f64; 3]) -> [f64; 3] {
    let l = or1(hyp(p));
    [p[0] / l, p[1] / l, p[2] / l]
}

// ---- 이식 2단계: 면 노이즈 커널 (JS 2578~2584행의 fallback 식과 동일 순서) ----
#[no_mangle]
pub extern "C" fn hp_alloc_f64(n: usize) -> *mut f64 {
    let mut v = vec![0f64; n];
    let p = v.as_mut_ptr();
    std::mem::forget(v);
    p
}
#[no_mangle]
pub extern "C" fn hp_free_f64(p: *mut f64, n: usize) {
    if !p.is_null() {
        unsafe { drop(Vec::from_raw_parts(p, n, n)) }
    }
}
pub(crate) extern "C" fn hp_face_noise(pc: *const f64, pf: *mut f64, pu: *mut f64, pj: *mut f64, n: usize, seed: i32) {
    let s = seed as u32;
    unsafe {
        for i in 0..n {
            let (x, y, z) = (*pc.add(i * 3), *pc.add(i * 3 + 1), *pc.add(i * 3 + 2));
            *pf.add(i) = fbm3(x, y, z, s);
            *pu.add(i) = vn(x * 1.5 + 31.0, y * 1.5 + 7.0, z * 1.5 + 19.0, s);
            *pj.add(i) = vn(x * 6.0 + 11.0, y * 6.0 + 11.0, z * 6.0 + 11.0, s);
        }
    }
}

// ---- 바람 정적 커널 (JS windStatic 2508행) ----
pub(crate) extern "C" fn hp_wind_static_batch(
    pc: *const f64,
    pcs: *mut f64,
    psn: *mut f64,
    psp: *mut f64,
    n: usize,
    seed: i32,
) {
    let s = seed as u32;
    unsafe {
        for i in 0..n {
            let (x, y, z) = (*pc.add(i * 3), *pc.add(i * 3 + 1), *pc.add(i * 3 + 2));
            let th = (fbm3(x * 1.7 + 20.0, y * 1.7 + 5.0, z * 1.7 + 13.0, s) - 0.5) * 1.5;
            *pcs.add(i) = fd_cos(th);
            *psn.add(i) = fd_sin(th);
            *psp.add(i) = 0.85 + 0.4 * fbm3(x * 2.3 + 3.0, y * 2.3 + 17.0, z * 2.3 + 8.0, s);
        }
    }
}

// ---- 공통 할당 헬퍼 (JS의 hp_alloc_*/hp_free_*) ----
macro_rules! alloc_pair {
    ($a:ident,$f:ident,$t:ty) => {
        #[no_mangle]
        pub extern "C" fn $a(n: usize) -> *mut $t {
            let mut v = vec![<$t>::default(); n];
            let p = v.as_mut_ptr();
            std::mem::forget(v);
            p
        }
        #[no_mangle]
        pub extern "C" fn $f(p: *mut $t, n: usize) {
            if !p.is_null() {
                unsafe { drop(Vec::from_raw_parts(p, n, n)) }
            }
        }
    };
}
alloc_pair!(hp_alloc_f32, hp_free_f32, f32);
alloc_pair!(hp_alloc_i32, hp_free_i32, i32);
alloc_pair!(hp_alloc_u32, hp_free_u32, u32);
alloc_pair!(hp_alloc_u8, hp_free_u8, u8);

// ---- 초기 기후 반복 커널 (JS 2689~2723행) ----
pub(crate) extern "C" fn hp_climate_firstpass(
    off: *const u32,
    edges: *const u32,
    weights: *const f64,
    swc: *const f64,
    capc: *const f64,
    k2c: *const f64,
    pf1: *const f64,
    pf2: *const f64,
    so: *const f32,
    h0: *const f32,
    order: *const i32,
    n: usize,
    nl: usize,
    mx: usize,
    sea: f64,
    mo: *mut f32,
    pr: *mut f32,
) -> i32 {
    unsafe {
        let off = std::slice::from_raw_parts(off, n + 1);
        let nb = |k: usize| *edges.add(k) as usize;
        let wf: Vec<f32> = (0..off[n] as usize).map(|k| *weights.add(k) as f32).collect();
        let f32v = |p: *const f64| std::slice::from_raw_parts(p, n).iter().map(|&x| x as f32).collect::<Vec<f32>>();
        let (swc, capc, k2c, pf1, pf2) = (f32v(swc), f32v(capc), f32v(k2c), f32v(pf1), f32v(pf2));
        let so = std::slice::from_raw_parts(so, n);
        let h0 = std::slice::from_raw_parts(h0, n);
        let mo = std::slice::from_raw_parts_mut(mo, n);
        let pr = std::slice::from_raw_parts_mut(pr, n);
        let ord = std::slice::from_raw_parts(order, nl * 4);
        for i in 0..n {
            mo[i] = if (h0[i] as f64) < sea { so[i] } else { 0.3f32 };
            pr[i] = 0.0
        }
        let mut it = 0usize;
        while it < mx {
            let seg = (it & 3) * nl;
            let mut dm = 0.0f32;
            for oi in 0..nl {
                let i = ord[seg + oi] as usize;
                let mut sm = 0.0f32;
                for zz in off[i] as usize..off[i + 1] as usize {
                    sm += wf[zz] * mo[nb(zz)]
                }
                let up = sm / swc[i];
                let rn = up.min((0.0f32.max(up - capc[i])) * 0.9 + up * k2c[i]);
                let nm = up - 0.6 * rn;
                let d = (nm - mo[i]).abs();
                if d > dm {
                    dm = d
                }
                mo[i] = nm;
                pr[i] = rn * pf1[i] * pf2[i];
            }
            if it > 7 && dm < 0.0001 {
                break;
            }
            it += 1;
        }
        let _ = sea;
        it as i32
    }
}

// ---- 수증기 수송 반복 커널 (JS 2833~2863행, MoistureShaper.rainFrom 포함) ----
pub(crate) extern "C" fn hp_climate_vapor(
    off: *const u32,
    edges: *const u32,
    weights: *const f64,
    swc: *const f64,
    capc: *const f64,
    k2c: *const f64,
    pf1: *const f64,
    pf2: *const f64,
    suby: *const f64,
    tw: *const f64,
    rho: *const f64,
    so: *const f32,
    lf: *const f32,
    h0: *const f32,
    order: *const i32,
    n: usize,
    nl: usize,
    mx: usize,
    sea: f64,
    subs_flag: i32,
    pr: *mut f32,
    hu: *mut f32,
    rcy: *mut f32,
) -> i32 {
    unsafe {
        let off = std::slice::from_raw_parts(off, n + 1);
        let nbj = |k: usize| *edges.add(k) as usize;
        let wf: Vec<f32> = (0..off[n] as usize).map(|k| *weights.add(k) as f32).collect();
        let ld = |p: *const f64| std::slice::from_raw_parts(p, n);
        let f32v = |p: *const f64| ld(p).iter().map(|&x| x as f32).collect::<Vec<f32>>();
        let (swc, capc, k2c, pf1, pf2, suby, tw, rho) =
            (f32v(swc), f32v(capc), f32v(k2c), f32v(pf1), f32v(pf2), f32v(suby), f32v(tw), f32v(rho));
        let so = std::slice::from_raw_parts(so, n);
        let lf = std::slice::from_raw_parts(lf, n);
        let h0 = std::slice::from_raw_parts(h0, n);
        let pr = std::slice::from_raw_parts_mut(pr, n);
        let hu = std::slice::from_raw_parts_mut(hu, n);
        let rcy = std::slice::from_raw_parts_mut(rcy, n);
        let ord = std::slice::from_raw_parts(order, nl * 4);
        let subs = subs_flag != 0;
        let mut ms = vec![0f32; n];
        let mut ml = vec![0f32; n];
        let mut mo = vec![0f32; n];
        for i in 0..n {
            if (h0[i] as f64) < sea {
                ms[i] = so[i];
                mo[i] = so[i];
                hu[i] = so[i];
            } else {
                ms[i] = (0.45 * (0.55 + 0.45 * (lf[i] as f64))) as f32;
                mo[i] = ms[i];
                hu[i] = 0.0;
            }
            pr[i] = 0.0;
            rcy[i] = 0.0;
        }
        let mut it = 0usize;
        while it < mx {
            let seg = (it & 3) * nl;
            let mut dm = 0.0f32;
            for oi in 0..nl {
                let i = ord[seg + oi] as usize;
                let (mut s0, mut l0) = (0.0f32, 0.0f32);
                for zz in off[i] as usize..off[i + 1] as usize {
                    let j = nbj(zz);
                    s0 += wf[zz] * ms[j];
                    l0 += wf[zz] * ml[j]
                }

                let (ss, sl) = (s0 / swc[i], l0 / swc[i]);
                let up = ss + sl;
                let rn = up.min((0.0f32.max(up - capc[i])) * 0.9 + up * k2c[i]);
                let fr = if up > 1e-9 { rn / up } else { 0.0 };
                let ns = ss * (1.0 - fr);
                let nl_ = sl * (1.0 - fr)
                    + rho[i] * rn
                    + 0.05 * tw[i] * (1.0 - 0.25 * (1.0 - pf2[i]) * 5.0) * (1.0f32).min(rn * 15.0);
                let nm = ns + nl_;
                let d = (nm - mo[i]).abs();
                if d > dm {
                    dm = d
                }
                mo[i] = nm;
                ms[i] = ns;
                ml[i] = nl_;
                let upv = up * (if subs { suby[i] } else { 1.0 });
                pr[i] = (0.08 * upv + rn) * pf1[i] * pf2[i];
                hu[i] = 0.5 * (up + nm);
                rcy[i] = if up > 1e-9 { sl / up } else { 0.0 };
            }
            if it > 7 && dm < 0.0001 {
                break;
            }
            it += 1;
        }
        it as i32
    }
}

#[cfg(test)]
mod tests {
    // 기대값은 WASM(SIMD) 빌드의 출력. 네이티브 경로가 비트까지 같아야 함
    #[test]
    fn vn_matches_wasm() {
        for ((x, y, z, s), w) in [
            ((0.30, 1.70, -2.20, 1), 0.6356950014746109f64),
            ((-5.50, 0.25, 9.75, 12345), 0.5878585110751753f64),
            ((123.40, -56.70, 8.90, 99999), 0.43120200782849116f64),
        ] {
            assert_eq!(super::vn(x, y, z, s), w);
        }
    }
}
