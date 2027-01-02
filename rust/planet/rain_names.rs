use crate::core_defs::{climate_geometry, grid, hp_wind_rotate, norm, rnd, Grid, Mulberry};
use crate::crust_map::hp_crust_map;
use crate::erosion_rivers::{hp_moist_prep, hp_wind_smooth};
use crate::fire_biome::hp_ebm_solve;
use crate::grid::{
    fbm3, hp_climate_vapor, hp_wind_static_batch, ib, land_comps, merge_leaves, pick, roughen, sea_basins, shape, BUF,
};
use crate::water_flow::{hp_flow_vector_project, hp_stress_kernel};
// 연 강수량 (육지는 시뮬레이션 값 보정, 바다는 위도대 추정)
#[no_mangle]
pub unsafe extern "C" fn hp_rain_field(
    c: *const f64,
    kind: *const f64,
    no: *const u32,
    nv: *const u32,
    rr: *const f64,
    hu: *const f64,
    p: *const f64,
    n: usize,
    has_hu: u32,
    np: usize,
    out: *mut f64,
) {
    let s = std::slice::from_raw_parts::<f64>;
    let (c, kind, no, rr, p) = (s(c, 3 * n), s(kind, n), std::slice::from_raw_parts(no, n + 1), s(rr, n), s(p, np));
    let nv = std::slice::from_raw_parts(nv, no[n] as usize);
    // p[12..16] = __C[33..37], p[16..27] = __C[49..60]
    let a = |i: usize| p[12 + i - 33];
    let b = |i: usize| p[16 + i - 49];
    let seed = p[11] as u32;
    let wet = p[0];
    let land = |i: usize| kind[i] > 1.0;
    let nb = |i: usize| &nv[no[i] as usize..no[i + 1] as usize];
    let mix = |src: Vec<f32>| {
        let mut o = src;
        for _ in 0..p[2] as usize {
            let q = o.clone();
            for i in 0..n {
                if !land(i) {
                    continue;
                }
                let (mut sm, mut cn) = (0.0, 0.0);
                for &j in nb(i) {
                    let j = j as usize;
                    if land(j) {
                        sm += q[j] as f64;
                        cn += 1.0;
                    }
                }
                if cn > 0.0 {
                    o[i] = (b(49) * q[i] as f64 + b(50) * sm / cn) as f32;
                }
            }
        }
        o
    };
    let r = mix(rr.iter().map(|&x| x.max(0.0).powf(p[1]) as f32).collect());
    let o = std::slice::from_raw_parts_mut(out, 2 * n + 6);
    for x in o.iter_mut() {
        *x = 0.0;
    }
    if has_hu != 0 {
        let h = mix(s(hu, n).iter().map(|&x| x as f32).collect());
        for i in 0..n {
            o[n + i] = if land(i) { (b(51) + b(52) * h[i] as f64) as f32 as f64 } else { h[i] as f64 };
        }
    }
    let soft = |x: f32| {
        let x = (x as f64).max(0.0);
        x / (1.0 + x / 5000.0)
    };
    let (mut sum, mut cnt) = (0.0, 0.0);
    for i in 0..n {
        if land(i) {
            sum += soft(r[i]);
            cnt += 1.0;
        }
    }
    let mean = if cnt > 0.0 { sum / cnt } else { 1.0 };
    let tgt = p[3] * wet;
    let scale = tgt / b(53).max(mean);
    let mut rm = vec![0f32; n];
    let mut after = 0.0;
    for i in 0..n {
        if land(i) {
            rm[i] = (soft(r[i]) * scale) as f32;
        }
    }
    let clamp = |x: f64| x.min(1.0).max(-1.0);
    for i in 0..n {
        if !land(i) {
            continue;
        }
        let q = &c[3 * i..3 * i + 3];
        let y = (clamp(q[1]).asin() + (fbm3(q[0] * 2.3 + 17.0, q[1] * 2.3 + 3.0, q[2] * 2.3 + 11.0, seed) - 0.5) * 0.7)
            .sin();
        let d = (clamp(y.abs()).asin() * 57.2958 - p[5]) / p[6];
        let f = 40.0 + 62.0 * (1.0 - p[7] * (-d * d / 2.0).exp());
        let mut v = rm[i] as f64;
        if v < tgt {
            v = tgt * (v / tgt).powf(p[4]);
        }
        rm[i] = (v + f * (-v / f).exp()) as f32;
        after += rm[i] as f64;
    }
    let k = tgt * cnt / b(54).max(after);
    for i in 0..n {
        if land(i) {
            rm[i] = (rm[i] as f64 * k) as f32;
        }
    }
    for i in 0..n {
        if land(i) {
            continue;
        }
        let q = &c[3 * i..3 * i + 3];
        let la = clamp(q[1]).asin() * 57.2958
            + (fbm3(q[0] * 2.0 + 11.0, q[1] * 2.0 + 3.0, q[2] * 2.0 + 7.0, seed) - a(33)) * 18.0;
        let al = la.abs();
        let ay = (al.min(90.0) / 57.2958).sin();
        let itcz = p[8] * (-((la - 4.0) / a(34)).powi(2) / 2.0).exp();
        let storm = p[9] * (-((al - 50.0) / 10.0).powi(2) / 2.0).exp();
        let sea = (p[10] + 170.0 * (1.0 - ay * ay) + itcz + storm)
            * (a(35) + a(36) * fbm3(q[0] * 3.0 + 5.0, q[1] * 3.0, q[2] * 3.0 + 2.0, seed));
        let z = (sea * wet.sqrt()).ln();
        let (mut sm, mut cn) = (0.0, 0.0);
        for &j in nb(i) {
            let j = j as usize;
            if land(j) {
                sm += (rm[j] as f64).max(20.0).ln();
                cn += 1.0;
            }
        }
        rm[i] = (if cn > 0.0 { b(55) * z + b(56) * sm / cn } else { z }).exp() as f32;
    }
    for i in 0..n {
        o[i] = rm[i] as f64;
    }
    let mut l: Vec<f32> = (0..n).filter(|&i| land(i)).map(|i| rm[i]).collect();
    l.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    if !l.is_empty() {
        let at = |q: f64| l[(q * l.len() as f64).floor() as usize] as f64;
        let t = 2 * n;
        o[t] = 1.0;
        o[t + 1] = at(b(57));
        o[t + 2] = at(b(58));
        o[t + 3] = at(b(59));
        o[t + 4] = l[l.len() - 1] as f64;
    }
}

pub(crate) unsafe extern "C" fn hp_ocean_finish(
    u: *const f64,
    h0: *const f64,
    no: *const f64,
    nv: *const f64,
    north: *const f64,
    y: *const f64,
    lf: *const f64,
    p: *const f64,
    n: usize,
    np: usize,
    out: *mut f64,
) {
    let s = std::slice::from_raw_parts::<f64>;
    let (u, h0, no, north, y, lf, p) =
        (s(u, 3 * n), s(h0, n), s(no, n + 1), s(north, 3 * n), s(y, n), s(lf, n), s(p, np));
    let nv = s(nv, no[n] as usize);
    let (sea, smooth, heat, humlat, currain, tmp) = (p[0], p[1] != 0.0, p[2], p[3], p[4], p[5]);
    let a = |i: usize| p[6 + i - 1447];
    let b = |i: usize| p[14 + i - 1458];
    let m = (np - 26) / 2;
    let (ex, et) = (&p[26..26 + m], &p[26 + m..26 + 2 * m]);
    let cond = |i: usize| h0[i] < sea;
    let o = std::slice::from_raw_parts_mut(out, 6 * n);
    let (cuv, rest) = o.split_at_mut(3 * n);
    for i in 0..n {
        if !cond(i) {
            cuv[3 * i..3 * i + 3].copy_from_slice(&u[3 * i..3 * i + 3]);
            continue;
        }
        let mut t = [2.0 * u[3 * i], 2.0 * u[3 * i + 1], 2.0 * u[3 * i + 2]];
        let mut c = 2.0;
        for &j in &nv[no[i] as usize..no[i + 1] as usize] {
            let j = j as usize;
            if cond(j) {
                for d in 0..3 {
                    t[d] += u[3 * j + d];
                }
                c += 1.0;
            }
        }
        for d in 0..3 {
            cuv[3 * i + d] = t[d] / c;
        }
    }
    let hs = |v: f64| {
        if smooth {
            v / (v * v + b(1458)).sqrt()
        } else if v >= 0.0 {
            1.0
        } else {
            -1.0
        }
    };
    let mut vn = vec![0.0; n];
    let mut pm = Vec::new();
    for i in 0..n {
        if cond(i) {
            vn[i] = (cuv[3 * i] * north[3 * i] + cuv[3 * i + 1] * north[3 * i + 1] + cuv[3 * i + 2] * north[3 * i + 2])
                * hs(y[i]);
            pm.push(vn[i].abs());
        }
    }
    pm.sort_by(|x, z| x.partial_cmp(z).unwrap_or(std::cmp::Ordering::Equal));
    let p97 = if pm.is_empty() { 0.0 } else { pm[(b(1459) * (pm.len() - 1) as f64).floor() as usize] };
    let gain = if p97 > b(1460) { b(1461) / p97 } else { 0.0 };
    let zonal = |v: f64| {
        let x = v.abs().min(1.0);
        if x <= ex[0] {
            return et[0] + tmp;
        }
        if x >= ex[m - 1] {
            return et[m - 1] + tmp;
        }
        let j = (x * m as f64 - a(1447)).ceil().max(1.0).min((m - 1) as f64) as usize;
        et[j - 1] + (et[j] - et[j - 1]) * ((x - ex[j - 1]) / (ex[j] - ex[j - 1])) + tmp
    };
    for i in 0..n {
        let (mut cur, mut so, mut sst) = (0.0f32, 0.0f32, -99.0f32);
        if !cond(i) {
            for d in 0..3 {
                cuv[3 * i + d] = 0.0;
            }
        } else {
            cur = (-b(1462)).max(b(1463).min(gain * vn[i])) as f32;
            let c = cur as f64;
            if smooth {
                let lat = y[i].min(1.0).max(-1.0).asin().abs() * 57.2958;
                let mut t = zonal(y[i])
                    + a(1448)
                        * c
                        * heat
                        * (a(1449) + a(1450) * (lat.min(55.0) / 55.0 * std::f64::consts::PI / 2.0).sin())
                        * (1.0 - a(1451) * ((lat - 62.0) / 20.0).min(1.0).max(0.0));
                if t > 27.0 {
                    t = 27.0 + a(1452) * (1.0 - (-(t - 27.0) / a(1453)).exp());
                }
                sst = (-a(1454)).max(t) as f32;
                so = (b(1464).max((humlat * (sst as f64 - 28.0)).exp()) * (1.0 + currain * c).max(0.2)) as f32;
            } else {
                so = b(1466).max((b(1467) + b(1468) * lf[i]) * (1.0 + b(1469) * c)) as f32;
            }
        }
        rest[i] = cur as f64;
        rest[n + i] = so as f64;
        rest[2 * n + i] = sst as f64;
    }
}
pub(crate) unsafe extern "C" fn hp_climate_init(
    ch: *const f64,
    vo: *const f64,
    vd: *const f64,
    y: *const f64,
    e: *const f64,
    no: *const f64,
    p: *const f64,
    k: usize,
    n: usize,
    out: *mut f64,
) {
    let s = std::slice::from_raw_parts::<f64>;
    let (ch, vo, y, e, no, p) = (s(ch, k), s(vo, n + 1), s(y, n), s(e, 3 * n), s(no, 3 * n), s(p, 1));
    let vd = s(vd, vo[n] as usize);
    let o = std::slice::from_raw_parts_mut(out, 4 * n);
    for i in 0..n {
        let r = &vd[vo[i] as usize..vo[i + 1] as usize];
        let mut t = 0.0;
        for &c in r {
            t += ch[c as usize];
        }
        o[i] = (t / r.len() as f64) as f32 as f64;
        let la = y[i].asin();
        let u = -(4.0 * la).cos();
        let mm = -p[0] * (6.0 * la).sin();
        for d in 0..3 {
            o[n + 3 * i + d] = e[3 * i + d] * u + no[3 * i + d] * mm;
        }
    }
}
pub(crate) unsafe extern "C" fn hp_land_rank(
    h0: *const f64,
    pr: *const f64,
    t: *const f64,
    nt: usize,
    p: *const f64,
    n: usize,
    out: *mut f64,
) {
    let s = std::slice::from_raw_parts::<f64>;
    let (h0, pr, t, p) = (s(h0, n), s(pr, n), s(t, 2 * nt), s(p, 4));
    let (mut sum, mut c) = (0.0, 0.0);
    for i in 0..n {
        if h0[i] >= p[0] {
            sum += pr[i];
            c += 1.0;
        }
    }
    let mut mean = sum / if c > 0.0 { c } else { 1.0 };
    if mean == 0.0 || mean.is_nan() {
        mean = 1.0;
    }
    let o = std::slice::from_raw_parts_mut(out, n);
    for i in 0..n {
        o[i] = 0.0;
        if !(h0[i] >= p[0]) {
            continue;
        }
        let mut mm = p[1] * p[2] * pr[i] / mean;
        if mm < 650.0 {
            mm = 650.0 * (mm / 650.0).powf(p[3]);
        }
        let mut j = 1;
        while j < nt - 1 && t[2 * j] < mm {
            j += 1;
        }
        let (x0, y0, x1, y1) = (t[2 * j - 2], t[2 * j - 1], t[2 * j], t[2 * j + 1]);
        o[i] = (y0 + (y1 - y0) * ((mm - x0) / (x1 - x0)).min(1.0).max(0.0)) as f32 as f64;
    }
}
pub(crate) unsafe extern "C" fn hp_equator_humidity(
    so: *const f64,
    y: *const f64,
    p: *const f64,
    n: usize,
    out: *mut f64,
) {
    let s = std::slice::from_raw_parts::<f64>;
    let (so, y, eq) = (s(so, n), s(y, n), *p);
    for (i, o) in std::slice::from_raw_parts_mut(out, n).iter_mut().enumerate() {
        let l = y[i].min(1.0).max(-1.0).asin() * 57.2958 / 15.0;
        *o = (so[i] * (1.0 - (1.0 - eq) * (-l * l).exp())) as f32 as f64;
    }
}
// 생물군계 분류 (필드 16개/타일)
#[no_mangle]
pub unsafe extern "C" fn hp_biome(f: *const f64, p: *const f64, n: usize, out: *mut f64) {
    let s = std::slice::from_raw_parts::<f64>;
    let (f, p) = (s(f, 16 * n), s(p, 22));
    let a = |i: usize| p[12 + i - 141];
    for (q, o) in f.chunks(16).zip(std::slice::from_raw_parts_mut(out, n).iter_mut()) {
        *o = biome_rule(q, p).0;
    }
}
pub(crate) fn biome_rule(q: &[f64], p: &[f64]) -> (f64, u32) {
    let a = |i: usize| p[12 + i - 141];
    let (tw, tc, t, m, ai, mi, fire, cst, rl, fl, wl, sn, run, g10, am, pr) =
        (q[0], q[1], q[2], q[3], q[4], q[5], q[6], q[7] != 0.0, q[8], q[9], q[10], q[11], q[12], q[13], q[14], q[15]);
    let cold = t < p[5] || tc < 0.0;
    let hot = tc >= p[6];
    if tw < 0.0 {
        (0.0, 0)
    } else if tw < p[0] {
        if m > 1500.0 {
            (2.0, 1)
        } else {
            (1.0, 1)
        }
    } else if m > p[1] && tw < 14.0 {
        (2.0, 2)
    } else if cst && tc >= 18.0 && m < 80.0 && rl < 80.0 && ai > a(141) {
        (15.0, 3)
    } else if tw > 8.0 && (fl > p[2] && ai > a(142) || wl > p[3] && rl < 120.0) {
        (14.0, 4)
    } else if ai < p[4] {
        if cold {
            (9.0, 5)
        } else {
            (10.0, 5)
        }
    } else if sn < -a(143) && run >= 2.0 && tc > 0.0 && tc < 17.0 {
        (7.0, 6)
    } else if mi < p[7] {
        if hot || t >= 21.0 {
            (11.0, 7)
        } else {
            (6.0, 7)
        }
    } else if hot {
        if run <= 1.0 && mi > p[8] && fire < a(144) {
            (13.0, 8)
        } else if mi > a(145) && fire < a(146) {
            (12.0, 8)
        } else {
            (11.0, 8)
        }
    } else if sn < -a(147) && run >= 3.0 && tc > 0.0 {
        (7.0, 9)
    } else if tc < p[9] && (g10 < 4.0 || tc < -12.0 && g10 < 5.0) {
        if mi < a(148) {
            (6.0, 10)
        } else {
            (3.0, 10)
        }
    } else if mi < p[10] || mi < a(149) && fire > a(150) {
        (6.0, 11)
    } else if pr > p[11] && am < 14.0 && tc > -2.0 && tw < 23.0 && run == 0.0 {
        (5.0, 12)
    } else if tc >= 5.0 && tw >= 21.0 {
        (8.0, 13)
    } else {
        (4.0, 13)
    }
}
// 한 타일의 바이옴과 걸린 규칙 번호 (바이옴 + 100*규칙)
#[no_mangle]
pub unsafe extern "C" fn hp_biome_rule(f: *const f64, p: *const f64, out: *mut f64) {
    let (b, k) = biome_rule(std::slice::from_raw_parts(f, 16), std::slice::from_raw_parts(p, 22));
    *out = b + 100.0 * k as f64;
}
pub(crate) fn flow_project(g: &Grid, base: &[f64], cond: &[f32], keep: f64, iters: f64) -> Vec<f64> {
    let mut out = vec![0.0; g.n * 3];
    hp_flow_vector_project(
        g.off.as_ptr(),
        g.adj.as_ptr(),
        g.dir.as_ptr(),
        base.as_ptr(),
        cond.as_ptr(),
        g.n,
        keep,
        iters as i32,
        out.as_mut_ptr(),
    );
    out
}
// p = [sea, level, seed, mtBlock]
pub(crate) unsafe fn wind_apply(g: &Grid, w: &[f64], h0: &[f64], c: &[f64], p: &[f64]) -> Vec<f64> {
    let n = g.n;
    let (mut cs, mut sn, mut sp) = (vec![0.0; n], vec![0.0; n], vec![0.0; n]);
    hp_wind_static_batch(g.v.as_ptr(), cs.as_mut_ptr(), sn.as_mut_ptr(), sp.as_mut_ptr(), n, p[2] as i64 as i32);
    let mut r = vec![0.0; 4 * n];
    hp_wind_rotate(
        g.v.as_ptr(),
        w.as_ptr(),
        cs.as_ptr(),
        sn.as_ptr(),
        sp.as_ptr(),
        h0.as_ptr(),
        p[0],
        p[3],
        c[1480],
        c[1481],
        n,
        r.as_mut_ptr(),
    );
    let cond: Vec<f32> = r[3 * n..].iter().map(|&x| x as f32).collect();
    let fv = flow_project(g, &r[..3 * n], &cond, 1.0, (48.0 + 2.0 * p[1] + 0.5).floor());
    let mut o = vec![0.0; 3 * n];
    hp_wind_smooth(g.offf.as_ptr(), g.adjf.as_ptr(), fv.as_ptr(), g.adjf.len(), n, o.as_mut_ptr());
    o
}
// p = [sea, level, smooth, curHeat, humLat, curRain, tmp]; 반환: cuv(3n), cur(n), so(n), sst(n)
pub(crate) unsafe fn ocean_solve(
    g: &Grid,
    h0: &[f64],
    ew: &[f64],
    north: &[f64],
    lf: &[f64],
    c: &[f64],
    p: &[f64],
) -> Vec<f64> {
    let n = g.n;
    let mut u0 = vec![0.0; 3 * n];
    let mut cond = vec![0f32; n];
    let mut y = vec![0.0; n];
    for i in 0..n {
        y[i] = g.v[3 * i + 1];
        if h0[i] < p[0] {
            cond[i] = 1.0;
            let zu = -(4.0 * y[i].asin()).cos() * c[1456];
            for k in 0..3 {
                u0[3 * i + k] = ew[3 * i + k] * zu
            }
        }
    }
    let u = flow_project(g, &u0, &cond, 0.0, (64.0 + c[1457] * p[1] + 0.5).floor());
    let mut ebm = vec![0.0; 120];
    hp_ebm_solve(c[1437..1447].as_ptr(), ebm.as_mut_ptr());
    let mut q = vec![p[0], p[2], p[3], p[4], p[5], p[6]];
    q.extend_from_slice(&c[1447..1455]);
    q.extend_from_slice(&c[1458..1470]);
    q.extend_from_slice(&ebm);
    let mut o = vec![0.0; 6 * n];
    hp_ocean_finish(
        u.as_ptr(),
        h0.as_ptr(),
        g.offf.as_ptr(),
        g.adjf.as_ptr(),
        north.as_ptr(),
        y.as_ptr(),
        lf.as_ptr(),
        q.as_ptr(),
        n,
        q.len(),
        o.as_mut_ptr(),
    );
    o
}

// p = [sea,level,seed,hadley,mtBlock,eqh,curHeat,humLat,curRain,tmp,subsMode,flat,windCarry,cap,mtCap,latBase,latAmp,subsLat,subsW,subs,oro,slope,recycle,landMM,wet]
// out = h0(n) wd(3n) cur(n) cuv(3n) so(n) sst(n) pr(n) hu(n) rcy(n) prn(n)
pub(crate) unsafe extern "C" fn hp_climate_final(
    v: *const f64,
    nbo: *const f64,
    nbd: *const f64,
    vfo: *const f64,
    vfd: *const f64,
    ch: *const f64,
    c: *const f64,
    p: *const f64,
    m: usize,
    mv: usize,
    k: usize,
    nc: usize,
    n: usize,
    out: *mut f64,
) {
    use std::slice::from_raw_parts as s;
    let (c, p) = (s(c, nc), s(p, 25));
    let (sea, level) = (p[0], p[1]);
    let g = grid(s(v, 3 * n), s(nbo, n + 1), s(nbd, m));
    let _ = mv;
    let mut geo = vec![0.0; 7 * n];
    climate_geometry(s(v, 3 * n), c[1455], &mut geo);
    let (ew, north, lf) = (&geo[..3 * n], &geo[3 * n..6 * n], &geo[6 * n..]);
    let y: Vec<f64> = (0..n).map(|i| g.v[3 * i + 1]).collect();
    let mut ci = vec![0.0; 4 * n];
    hp_climate_init(ch, vfo, vfd, y.as_ptr(), ew.as_ptr(), north.as_ptr(), p[3..4].as_ptr(), k, n, ci.as_mut_ptr());
    let h0: Vec<f64> = ci[..n].iter().map(|&x| x as f32 as f64).collect();
    let wd = wind_apply(&g, &ci[n..], &h0, c, &[sea, level, p[2], p[4]]);
    let oc = ocean_solve(&g, &h0, ew, north, lf, c, &[sea, level, 1.0, p[6], p[7], p[8], p[9]]);
    let so: Vec<f64> = oc[4 * n..5 * n].iter().map(|&x| x as f32 as f64).collect();
    let mut soq = vec![0.0; n];
    hp_equator_humidity(so.as_ptr(), y.as_ptr(), p[5..6].as_ptr(), n, soq.as_mut_ptr());
    // 수분 준비
    let flat = p[11] / level / p[12];
    let full = 1.0;
    let par = [
        sea, c[1614], c[1616], c[1617], level, flat, p[13], p[14], p[15], p[16], p[10], p[17], p[18], p[19], full,
        p[20], p[21], c[1618], c[1619], c[1620], c[1621], c[1622], p[22],
    ];
    let mut r = vec![0.0; 3 + 11 * n + 2 * m];
    hp_moist_prep(nbo, nbd, v, h0.as_ptr(), wd.as_ptr(), par.as_ptr(), p[2] as i64 as u32, m, n, r.as_mut_ptr());
    let tot = r[0] as usize;
    let nl = r[1] as usize;
    let base = n + 3;
    let off: Vec<u32> = r[2..n + 3].iter().map(|&x| x as u32).collect();
    let nbj: Vec<u32> = r[base + 10 * n..base + 10 * n + tot].iter().map(|&x| x as u32).collect();
    let nba = &r[base + 10 * n + m..base + 10 * n + m + tot];
    let col = |j: usize| &r[base + j * n..base + (j + 1) * n];
    let tw: Vec<f64> = col(6).iter().map(|&x| x as f32 as f64).collect();
    let rho: Vec<f64> = col(7).iter().map(|&x| x as f32 as f64).collect();
    let mut order = vec![0i32; nl * 4];
    for q in 0..2 {
        let l = &r[base + (8 + q) * n..base + (8 + q) * n + nl];
        for i in 0..nl {
            order[2 * q * nl + i] = l[i] as i32;
            order[(2 * q + 1) * nl + i] = l[nl - 1 - i] as i32
        }
    }
    let mx = (c[1623] * level + 12.0).min(64.0) as usize;
    let sof: Vec<f32> = soq.iter().map(|&x| x as f32).collect();
    let lff: Vec<f32> = lf.iter().map(|&x| x as f32).collect();
    let hf: Vec<f32> = h0.iter().map(|&x| x as f32).collect();
    let (mut pr, mut hu, mut rcy) = (vec![0f32; n], vec![0f32; n], vec![0f32; n]);
    hp_climate_vapor(
        off.as_ptr(),
        nbj.as_ptr(),
        nba.as_ptr(),
        col(0).as_ptr(),
        col(1).as_ptr(),
        col(2).as_ptr(),
        col(3).as_ptr(),
        col(4).as_ptr(),
        col(5).as_ptr(),
        tw.as_ptr(),
        rho.as_ptr(),
        sof.as_ptr(),
        lff.as_ptr(),
        hf.as_ptr(),
        order.as_ptr(),
        n,
        nl,
        mx,
        sea,
        if p[10] != 0.0 { 1 } else { 0 },
        pr.as_mut_ptr(),
        hu.as_mut_ptr(),
        rcy.as_mut_ptr(),
    );
    // 육지 강수 순위
    let mut t = Vec::with_capacity(20);
    for (i, x) in [0.0, 100.0, 250.0, 450.0, 650.0, 1000.0, 1500.0, 2200.0, 3500.0, 6000.0].iter().enumerate() {
        t.push(*x);
        t.push(match i {
            0 => 0.0,
            9 => 1.0,
            _ => c[39 + i],
        })
    }
    let prf: Vec<f64> = pr.iter().map(|&x| x as f64).collect();
    let lp = [sea, p[23], p[24], c[48]];
    let mut prn = vec![0.0; n];
    hp_land_rank(h0.as_ptr(), prf.as_ptr(), t.as_ptr(), 10, lp.as_ptr(), n, prn.as_mut_ptr());
    let o = std::slice::from_raw_parts_mut(out, 14 * n);
    o[..n].copy_from_slice(&h0);
    o[n..4 * n].copy_from_slice(&wd);
    o[4 * n..5 * n].copy_from_slice(&oc[3 * n..4 * n]);
    o[5 * n..8 * n].copy_from_slice(&oc[..3 * n]);
    o[8 * n..10 * n].copy_from_slice(&oc[4 * n..6 * n]);
    o[10 * n..11 * n].copy_from_slice(&prf);
    for i in 0..n {
        o[11 * n + i] = hu[i] as f64;
        o[12 * n + i] = rcy[i] as f64;
        o[13 * n + i] = prn[i]
    }
}

// ===== 바다·대륙 이름 붙이기 (JS seaMap / landMap) =====
pub(crate) static MAPS_JSON: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
pub(crate) fn word(rr: &mut Mulberry, sy: &[&str], p: f64) -> String {
    let ln = 2 + if rr.next() < p { 1 } else { 0 };
    (0..ln).map(|_| sy[(rr.next() * sy.len() as f64).floor() as usize]).collect()
}
pub(crate) fn put_name(o: &mut String, nm: &str, cls: &str) {
    if !o.ends_with('[') {
        o.push(',')
    }
    o.push_str("{\"name\":\"");
    o.push_str(nm);
    o.push_str("\",\"cls\":\"");
    o.push_str(cls);
    o.push_str("\",");
}
// I = off(n+1) | adj | kind, ac(n) | out = sr(n) sd(n) ln(n) | 문자열은 hp_maps_ptr
#[no_mangle]
pub unsafe extern "C" fn hp_maps(
    off: *const f64,
    adj: *const f64,
    kind: *const f64,
    ac: *const f64,
    c: *const f64,
    nc: usize,
    seed: f64,
    level: f64,
    m: usize,
    n: usize,
    out: *mut f64,
) -> usize {
    use std::slice::from_raw_parts as s;
    let (off, adj, kind, ac, c) = (s(off, n + 1), s(adj, m), s(kind, n), s(ac, n), s(c, nc));
    let nb = |i: usize| adj[off[i] as usize..off[i + 1] as usize].iter().map(|&x| x as usize);
    let fill = || {
        let mut b = ib();
        b.clear();
        b.extend(off.iter().map(|&x| x as i32));
        b.extend(adj.iter().map(|&x| x as i32));
        b.extend(kind.iter().map(|&x| x as i32));
    };
    let o = std::slice::from_raw_parts_mut(out, 3 * n);
    o[2 * n..].fill(-1.0);
    fill();
    sea_basins(n, m, (level * c[164] + 0.5).floor().max(2.0) as i32);
    let b = ib().clone();
    let sr: Vec<i32> = b[..n].to_vec();
    let d = &b[n..2 * n];
    let sizes = &b[2 * n..];
    for i in 0..n {
        o[i] = sr[i] as f64;
        o[n + i] = d[i] as f64
    }
    fill();
    land_comps(n, m);
    let lb = ib().clone();
    let mut comps: Vec<Vec<usize>> = Vec::new();
    {
        let cnt = lb[0] as usize;
        let mut p = 1 + cnt;
        for &len in &lb[1 + cnt..] {
            let st = p - cnt;
            comps.push(lb[st..st + len as usize].iter().map(|&x| x as usize).collect());
            p += len as usize
        }
    }
    let water = kind.iter().filter(|&&k| k < 2.0).count();
    let mut js = String::from("{\"sinfo\":[");
    if water == n && n > 0 {
        js.push_str(&format!("{{\"id\":0,\"name\":\"원초의 대양\",\"cls\":\"대양\",\"n\":{n},\"wshare\":1,\"share\":1,\"center\":0,\"hue\":210}}"));
    } else if water > 0 {
        const SY: [&str; 20] = [
            "아", "벨", "카", "소", "미", "란", "도", "실", "테", "누", "하", "리", "오", "바", "세", "다", "룬", "자",
            "엘", "마",
        ];
        let k = sizes.len();
        let mut lcl = vec![-1i32; n];
        let mut lt = 0usize;
        for (lid, cm) in comps.iter().enumerate() {
            lt += cm.len();
            for &t in cm {
                lcl[t] = lid as i32
            }
        }
        let (mut land_n, mut open_n, mut touch, mut ctr) =
            (vec![0u32; k], vec![0u32; k], vec![false; k], vec![usize::MAX; k]);
        let mut lcs = vec![std::collections::BTreeMap::<i32, u32>::new(); k];
        for i in 0..n {
            if sr[i] < 0 {
                continue;
            }
            let q = sr[i] as usize;
            if ctr[q] == usize::MAX || d[i] > d[ctr[q]] {
                ctr[q] = i
            }
            for w in nb(i) {
                if sr[w] >= 0 && sr[w] as usize != q {
                    touch[q] = true;
                    open_n[q] += 1
                } else if kind[w] > 1.0 {
                    land_n[q] += 1;
                    *lcs[q].entry(lcl[w]).or_insert(0) += 1
                }
            }
        }
        let mut used = std::collections::HashSet::new();
        for q in 0..k {
            let sh = sizes[q] as f64 / water as f64;
            let enc = land_n[q] as f64 / ((land_n[q] + open_n[q]) as f64).max(1.0);
            let cls = if sh >= c[165] {
                "대양"
            } else if !touch[q] {
                if sh >= c[166] {
                    "내해"
                } else {
                    "만"
                }
            } else if enc >= c[167] && sh >= c[168] {
                let cc = lcs[q]
                    .iter()
                    .filter(|(&key, &v)| key >= 0 && comps[key as usize].len() as f64 >= lt as f64 * c[169] && v >= 3)
                    .count();
                if cc >= 2 {
                    "지중해"
                } else {
                    "내해"
                }
            } else if sh >= c[170] {
                "바다"
            } else {
                "만"
            };
            let mut rr = Mulberry::new((seed * 131.0 + (q * 17 + 5) as f64) as i64 as u32);
            let mut t = 0;
            let nm = loop {
                let b = word(&mut rr, &SY, c[171]);
                let nm = match cls {
                    "대양" => b + " 대양",
                    "바다" => b + "해",
                    "만" => b + "만",
                    "지중해" => b + " 지중해",
                    _ => b + " 내해",
                };
                if !used.contains(&nm) {
                    break nm;
                }
                t += 1;
                if t >= 8 {
                    break nm;
                }
            };
            used.insert(nm.clone());
            let base = match cls {
                "대양" => 215.0,
                "바다" => 195.0,
                "지중해" => 165.0,
                "내해" => 265.0,
                _ => 182.0,
            };
            put_name(&mut js, &nm, cls);
            js.push_str(&format!(
                "\"id\":{q},\"n\":{},\"wshare\":{sh},\"share\":{},\"center\":{},\"hue\":{}}}",
                sizes[q],
                sizes[q] as f64 / n as f64,
                if ctr[q] == usize::MAX { -1 } else { ctr[q] as i64 },
                base + ((q as f64 * c[172]) % 1.0) * 12.0
            ));
        }
    }
    js.push_str("],\"linfo\":[");
    // 물이 없으면 JS seaMap은 여기서 끝나고 landMap은 계속 진행한다
    const LS: [&str; 18] =
        ["카", "르", "베", "안", "토", "실", "로", "네", "마", "자", "드", "이", "울", "파", "룸", "센", "타", "오"];
    let land = kind.iter().filter(|&&k| k > 1.0).count().max(1) as f64;
    comps.sort_by(|a, b| b.len().cmp(&a.len()));
    let mut used = std::collections::HashSet::new();
    let mut skip = vec![false; comps.len()];
    let mut count = 0usize;
    let mut arcs = std::collections::BTreeMap::<i64, Vec<usize>>::new();
    for (k, cm) in comps.iter().enumerate() {
        if cm.len() as f64 / land >= c[173] {
            continue;
        }
        if let Some(&t) = cm.iter().find(|&&t| ac[t] >= 0.0) {
            arcs.entry(ac[t] as i64).or_default().push(k)
        }
    }
    for (cid, ks) in &arcs {
        if ks.len() < 2 {
            continue;
        }
        let mut rr = Mulberry::new((seed * 131.0 + (*cid * 17 + 5) as f64) as i64 as u32);
        let b = word(&mut rr, &LS, c[174]);
        let mut nm = format!("{b} 열도");
        if used.contains(&nm) {
            nm = format!("{b}제 열도")
        }
        used.insert(nm.clone());
        let big = &comps[ks[0]];
        let mut tot = 0;
        for &k in ks {
            skip[k] = true;
            tot += comps[k].len();
            for &t in &comps[k] {
                o[2 * n + t] = count as f64
            }
        }
        put_name(&mut js, &nm, "열도");
        js.push_str(&format!("\"n\":{tot},\"center\":{}}}", big[big.len() / 2]));
        count += 1;
    }
    let mut dist = vec![-1i32; n];
    for (k, cm) in comps.iter().enumerate() {
        if skip[k] {
            continue;
        }
        let sh = cm.len() as f64 / land;
        if sh < c[175] {
            continue;
        }
        let cls = if sh >= c[176] { "대륙" } else { "섬" };
        let mut qu = Vec::new();
        for &t in cm {
            if nb(t).any(|w| kind[w] < 2.0) {
                dist[t] = 0;
                qu.push(t)
            }
        }
        let mut h = 0;
        while h < qu.len() {
            let u = qu[h];
            h += 1;
            for w in nb(u) {
                if kind[w] > 1.0 && dist[w] < 0 {
                    dist[w] = dist[u] + 1;
                    qu.push(w)
                }
            }
        }
        let mut best = cm[0];
        let mut bd = -1;
        for &t in cm {
            let v = dist[t].max(0);
            if v > bd {
                bd = v;
                best = t
            }
        }
        let mut rr = Mulberry::new((seed * 97.0 + (k * 31 + 11) as f64) as i64 as u32);
        let mut t2 = 0;
        let nm = loop {
            let nm = word(&mut rr, &LS, c[177]) + if cls == "대륙" { " 대륙" } else { " 섬" };
            if !used.contains(&nm) {
                break nm;
            }
            t2 += 1;
            if t2 >= 8 {
                break nm;
            }
        };
        used.insert(nm.clone());
        put_name(&mut js, &nm, cls);
        js.push_str(&format!("\"n\":{},\"center\":{best}}}", cm.len()));
        for &t in cm {
            o[2 * n + t] = count as f64
        }
        count += 1;
    }
    js.push_str("]}");
    let l = js.len();
    *MAPS_JSON.lock().expect("maps JSON mutex poisoned") = js;
    l
}
#[no_mangle]
pub unsafe extern "C" fn hp_maps_ptr() -> *const u8 {
    MAPS_JSON.lock().expect("maps JSON mutex poisoned").as_ptr()
}

// ===== 판 생성 지휘부 (JS world). 난수는 Rust rnd() (시작할 때 hp_rng_swap(seed+1)) =====
pub(crate) static PL_OUT: std::sync::Mutex<Vec<f64>> = std::sync::Mutex::new(Vec::new());
// p = [seed, NP, mode, plateWob, share, cells, cores, shape, mt 12개]
// out = [NP, hasCrust, cores, pl, gt, op, cv, sh, stress, shear, src, dd, other (각 m), vel 3m, tensor 6m, crust 4m, 판마다 wx wy wz s c t area 인접수 인접...]
pub(crate) unsafe extern "C" fn hp_plates(
    rpp: *const f64,
    nbo: *const f64,
    nbd: *const f64,
    cp: *const f64,
    pp: *const f64,
    m: usize,
    e: usize,
    nc: usize,
) -> usize {
    use std::slice::from_raw_parts as sl;
    let (rp, c, p) = (sl(rpp, 3 * m), sl(cp, nc), sl(pp, 20));
    let off: Vec<i32> = sl(nbo, m + 1).iter().map(|&x| x as i32).collect();
    let adj: Vec<i32> = sl(nbd, e).iter().map(|&x| x as i32).collect();
    let set_i = |parts: &[&[i32]]| {
        let mut b = ib();
        b.clear();
        for q in parts {
            b.extend_from_slice(q)
        }
    };
    let set_b = |parts: &[&[f64]]| {
        let mut b = BUF.lock().expect("grid buffer mutex poisoned");
        b.clear();
        for q in parts {
            b.extend_from_slice(q)
        }
    };
    let seed = p[0];
    let np0 = p[1] as usize;
    let nm = (p[1] * c[1381] + 0.5).floor();
    let nn = (p[1] * c[1382] + 0.5).floor();
    let (mut wt, mut w, mut sp, mut tt) = (vec![0.0; np0], Vec::new(), Vec::new(), Vec::new());
    for q in 0..np0 {
        let f = q as f64;
        wt[q] = if np0 == 19 {
            if q < 7 {
                c[1383] + c[1384] * rnd()
            } else if q < 15 {
                c[1385] + c[1386] * rnd()
            } else {
                c[1387] + c[1388] * rnd()
            }
        } else if f < nm {
            (c[1389] / nm) * (c[1390] + c[1391] * rnd())
        } else if f < nn {
            (c[1392] / (nn - nm)) * (c[1393] + c[1394] * rnd())
        } else {
            (c[1395] / (p[1] - nn)) * (c[1396] + c[1397] * rnd())
        };
        let a = rnd() - c[1398];
        let b = rnd() - c[1399];
        let d = rnd() - c[1400];
        w.push(norm([a, b, d]));
        sp.push(c[1401] + rnd() * c[1402]);
        tt.push(c[1403] + c[1404] * Mulberry::new((seed * 131.0 + f + 7.0) as i64 as u32).next());
    }
    let wsum = wt.iter().fold(0.0, |a, b| a + b);
    let mut target: Vec<i32> = wt.iter().map(|&x| (x / wsum * m as f64 + 0.5).floor().max(1.0) as i32).collect();
    let ts: i64 = target.iter().map(|&x| x as i64).sum();
    target[0] += (m as i64 - ts) as i32;
    let dot =
        |i: usize, j: usize| rp[3 * i] * rp[3 * j] + rp[3 * i + 1] * rp[3 * j + 1] + rp[3 * i + 2] * rp[3 * j + 2];
    let mut pl = vec![-1i32; m];
    let mut md = vec![1f32; m];
    let mut ids = vec![0i32; np0];
    let mut t = (rnd() * m as f64) as usize;
    ids[0] = t as i32;
    pl[t] = 0;
    for i in 0..m {
        md[i] = dot(i, t) as f32
    }
    for q in 1..np0 {
        let mut best = usize::MAX;
        let mut gap = f64::INFINITY;
        for i in 0..m {
            if pl[i] < 0 {
                let g = md[i] as f64 + rnd() * c[1405];
                if g < gap {
                    gap = g;
                    best = i
                }
            }
        }
        t = if best == usize::MAX { (rnd() * m as f64) as usize } else { best };
        ids[q] = t as i32;
        pl[t] = q as i32;
        for i in 0..m {
            let d = dot(i, t);
            if d > md[i] as f64 {
                md[i] = d as f32
            }
        }
    }
    // 모양 잡기
    let st: Vec<f64> = (0..np0 * 6).map(|_| rnd()).collect();
    set_b(&[rp, &st]);
    set_i(&[&off, &adj, &ids, &target]);
    shape(m, e, np0, seed as i64 as u32);
    let mut pl: Vec<i32> = ib()[..m].to_vec();
    let gt: Vec<f64> = BUF.lock().expect("grid buffer mutex poisoned")[..m].iter().map(|&x| x as f32 as f64).collect();
    if p[3] > 0.0 {
        set_b(&[rp]);
        set_i(&[&off, &adj, &pl, &ids]);
        let o = roughen(m, e, np0, np0, p[3], seed as i64 as u32);
        pl = sl(o, m).to_vec();
    }
    set_i(&[&off, &adj, &pl]);
    merge_leaves(m, e, np0);
    let mut np = np0;
    {
        let b = ib();
        pl.copy_from_slice(&b[..m]);
        for &l in &b[m..] {
            let l = l as usize;
            w.remove(l);
            sp.remove(l);
            tt.remove(l);
            np -= 1;
        }
    }
    let mut ac = vec![0i32; np];
    for &q in &pl {
        ac[q as usize] += 1
    }
    // 대륙 판 고르기
    let mut order: Vec<(usize, f64)> = (0..np).map(|q| (q, rnd())).collect();
    order.sort_by(|a, b| a.1.total_cmp(&b.1));
    set_b(&[rp, &c[1365..1381]]);
    set_i(&[&off, &adj, &pl, &ac, &[order[0].0 as i32]]);
    pick(p[2] as u32, m, e, np, p[4]);
    let cont: Vec<bool> = ib()[..np].iter().map(|&x| x != 0).collect();
    // 지각
    let has = cont.iter().any(|&x| x);
    let mut crust = vec![0.0; 4 * m];
    let mut cores = 0.0;
    if has {
        let mut d = rp.to_vec();
        for q in 0..np {
            d.extend_from_slice(&[w[q][0], w[q][1], w[q][2], sp[q], if cont[q] { 1.0 } else { 0.0 }]);
        }
        d.extend_from_slice(&p[8..20]);
        d.extend_from_slice(&[p[5], p[6], p[7], c[1406], c[1293], c[1294]]);
        let mut a = off.clone();
        a.extend_from_slice(&adj);
        a.extend_from_slice(&pl);
        let o = hp_crust_map(d.as_ptr(), a.as_ptr(), m, e, np, seed as i64 as u32);
        let o = sl(o, 4 * m + 3);
        crust.copy_from_slice(&o[..4 * m]);
        cores = o[4 * m];
        for x in &mut crust[3 * m..] {
            *x = *x as f32 as f64
        }
    }
    // 응력
    let uoff: Vec<u32> = off.iter().map(|&x| x as u32).collect();
    let uadj: Vec<u32> = adj.iter().map(|&x| x as u32).collect();
    let om: Vec<f64> = (0..np)
        .flat_map(|q| {
            let s = sp[q];
            w[q].map(|x| x * s)
        })
        .collect();
    let mut vel = vec![0.0; 3 * m];
    let (mut op, mut src) = (vec![0i32; m], vec![0i32; m]);
    let (mut cv, mut sh, mut stress, mut shear, mut ten) =
        (vec![0f32; m], vec![0f32; m], vec![0f32; m], vec![0f32; m], vec![0f32; 6 * m]);
    hp_stress_kernel(
        rpp,
        uoff.as_ptr(),
        uadj.as_ptr(),
        pl.as_ptr(),
        om.as_ptr(),
        m,
        np,
        vel.as_mut_ptr(),
        op.as_mut_ptr(),
        cv.as_mut_ptr(),
        sh.as_mut_ptr(),
        stress.as_mut_ptr(),
        shear.as_mut_ptr(),
        ten.as_mut_ptr(),
        src.as_mut_ptr(),
    );
    let mut out = PL_OUT.lock().expect("plates output mutex poisoned");
    out.clear();
    out.extend_from_slice(&[np as f64, if has { 1.0 } else { 0.0 }, cores]);
    out.extend(pl.iter().map(|&x| x as f64));
    out.extend_from_slice(&gt);
    out.extend(op.iter().map(|&x| x as f64));
    for a in [&cv, &sh, &stress, &shear] {
        out.extend(a.iter().map(|&x| x as f64))
    }
    out.extend(src.iter().map(|&x| x as f64));
    for i in 0..m {
        out.push(dot(i, src[i] as usize).min(1.0).acos() as f32 as f64)
    }
    for i in 0..m {
        let mut o = -1;
        if op[i] >= 0 {
            for &j in &adj[off[i] as usize..off[i + 1] as usize] {
                if pl[j as usize] == op[i] {
                    o = j;
                    break;
                }
            }
        }
        out.push(o as f64)
    }
    out.extend_from_slice(&vel);
    out.extend(ten.iter().map(|&x| x as f64));
    out.extend_from_slice(&crust);
    let mut pa = vec![std::collections::BTreeSet::<i32>::new(); np];
    for i in 0..m {
        for &j in &adj[off[i] as usize..off[i + 1] as usize] {
            let (a, b) = (pl[i], pl[j as usize]);
            if a != b {
                pa[a as usize].insert(b);
            }
        }
    }
    for q in 0..np {
        out.extend_from_slice(&[
            w[q][0],
            w[q][1],
            w[q][2],
            sp[q],
            if cont[q] { 1.0 } else { 0.0 },
            tt[q],
            ac[q] as f64,
            pa[q].len() as f64,
        ]);
        out.extend(pa[q].iter().map(|&x| x as f64));
    }
    out.len()
}
#[no_mangle]
pub unsafe extern "C" fn hp_plates_ptr() -> *const f64 {
    PL_OUT.lock().expect("plates output mutex poisoned").as_ptr()
}

// ===== 샘플 격자 · 화산 격자 · 융기 (JS buildFieldSampleMap / volcanoIndex / U 계산) =====
// out = faces K, weights 2K
pub(crate) unsafe extern "C" fn hp_sample_map(fine: usize, cf: usize, out: *mut f64) {
    let k = 20 * fine * fine;
    let o = std::slice::from_raw_parts_mut(out, 3 * k);
    let (cff, ff) = (cf as f64, fine as f64);
    let mut n = 0;
    for base in 0..20 {
        for i in 0..fine {
            for j in 0..fine - i {
                for up in 0..2 {
                    if up == 1 && i + j >= fine - 1 {
                        break;
                    }
                    let a = if up == 0 { 1.0 / 3.0 } else { 2.0 / 3.0 };
                    let (x, y) = ((i as f64 + a) * cff / ff, (j as f64 + a) * cff / ff);
                    let (ci, cj) = (x.floor(), y.floor());
                    let (dx, dy) = (x - ci, y - cj);
                    let row = ci as usize * (2 * cf - ci as usize) + 2 * cj as usize;
                    let (face, wa, wb) =
                        if dx + dy <= 1.0 { (row, 1.0 - dx - dy, dx) } else { (row + 1, 1.0 - dy, dx + dy - 1.0) };
                    let w0 = (wa * 65535.0 + 0.5).floor();
                    o[n] = (base * cf * cf + face) as f64;
                    o[k + 2 * n] = w0;
                    o[k + 2 * n + 1] = (wb * 65535.0 + 0.5).floor().min(65535.0 - w0);
                    n += 1;
                }
            }
        }
    }
}
pub(crate) static VG_OUT: std::sync::Mutex<Vec<f64>> = std::sync::Mutex::new(Vec::new());
// v = 화산마다 (x,y,z,R). 반환: [gridOff 8001, gridIds...]
pub(crate) unsafe extern "C" fn hp_vol_grid(v: *const f64, nv: usize, c: *const f64) -> usize {
    let v = std::slice::from_raw_parts(v, 4 * nv);
    let (cs, a, b) = (*c.add(1017), *c.add(1018), *c.add(1019));
    let mut g = vec![Vec::<usize>::new(); 8000];
    for u in 0..nv {
        let r = 2.0 * (a * v[4 * u + 3] / 2.0).sin() + b;
        let lo = |p: f64| ((p - r + 1.0) / cs).floor().max(0.0) as i64;
        let hi = |p: f64| ((p + r + 1.0) / cs).floor().min(19.0) as i64;
        let p = [v[4 * u], v[4 * u + 1], v[4 * u + 2]];
        for x in lo(p[0])..=hi(p[0]) {
            for y in lo(p[1])..=hi(p[1]) {
                for z in lo(p[2])..=hi(p[2]) {
                    g[((x * 20 + y) * 20 + z) as usize].push(u)
                }
            }
        }
    }
    let mut o = VG_OUT.lock().expect("volcano grid mutex poisoned");
    o.clear();
    let mut t = 0;
    for l in &g {
        o.push(t as f64);
        t += l.len()
    }
    o.push(t as f64);
    for l in &g {
        o.extend(l.iter().map(|&x| x as f64))
    }
    o.len()
}
pub(crate) unsafe extern "C" fn hp_vol_grid_ptr() -> *const f64 {
    VG_OUT.lock().expect("volcano grid mutex poisoned").as_ptr()
}
// p = [upOcean, upBase, upPress, upColl, upW, upFine, upReg]
