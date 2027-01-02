use crate::constant_names as k;
use crate::core_defs::{b, fd_exp, fw, sst, take, v8_hypot3, FieldWorld, Mulberry, C};
use crate::grid::vn;

pub(crate) fn wp(p: [f64; 3], s: u32) -> [f64; 3] {
    let (x, y, z) = (p[0], p[1], p[2]);
    let a0 = x
        + C[k::WP_X_AMP] * (vn(x * C[k::WP_X_FX] + 5.0, y * C[k::WP_X_FY], z * C[k::WP_X_FZ], s) - C[k::WP_X_MID])
        + C[k::WP_X_FINE_AMP] * (vn(x * 8.0 + 13.0, y * 8.0 + 5.0, z * 8.0, s) - C[k::WP_X_FINE_MID]);
    let a1 = y
        + C[k::WP_Y_AMP] * (vn(x * C[k::WP_Y_FX], y * C[k::WP_Y_FY] + 9.0, z * C[k::WP_Y_FZ], s) - C[k::WP_Y_MID])
        + C[k::WP_Y_FINE_AMP] * (vn(x * 8.0, y * 8.0 + 5.0, z * 8.0 + 9.0, s) - C[k::WP_Y_FINE_MID]);
    let a2 = z
        + C[k::WP_Z_AMP] * (vn(x * C[k::WP_Z_FX], y * C[k::WP_Z_FY], z * C[k::WP_Z_FZ] + 13.0, s) - C[k::WP_Z_MID])
        + C[k::WP_Z_FINE_AMP] * (vn(x * 8.0 + 5.0, y * 8.0, z * 8.0 + 5.0, s) - C[k::WP_Z_FINE_MID]);
    let l = v8_hypot3(a0, a1, a2);
    [a0 / l, a1 / l, a2 / l]
}

pub(crate) fn rg(p: [f64; 3], mut f: f64, s: u32) -> f64 {
    let mut sum = 0.0;
    let mut a = C[k::RG_AMP0];
    for _ in 0..3 {
        let n = 1.0 - (2.0 * vn(p[0] * f, p[1] * f, p[2] * f, s) - 1.0).abs();
        sum += a * n * n;
        a *= C[k::RG_FALLOFF];
        f *= 2.0;
    }
    sum / C[k::RG_NORM]
}

#[inline]
pub(crate) fn gs(x: f64) -> f64 {
    fd_exp(-x * x)
}

pub(crate) fn crust_z(q: [f64; 3], s: u32) -> f64 {
    let a0 = q[0]
        + C[k::CZ_X_AMP]
            * (vn(q[0] * C[k::CZ_X_FX] + 3.0, q[1] * C[k::CZ_X_FY], q[2] * C[k::CZ_X_FZ], s) - C[k::CZ_X_MID]);
    let a1 = q[1]
        + C[k::CZ_Y_AMP]
            * (vn(q[0] * C[k::CZ_Y_FX], q[1] * C[k::CZ_Y_FY] + 8.0, q[2] * C[k::CZ_Y_FZ], s) - C[k::CZ_Y_MID]);
    let a2 = q[2]
        + C[k::CZ_Z_AMP]
            * (vn(q[0] * C[k::CZ_Z_FX], q[1] * C[k::CZ_Z_FY], q[2] * C[k::CZ_Z_FZ] + 14.0, s) - C[k::CZ_Z_MID]);
    (C[k::CZ_O1_W] * vn(a0 * C[k::CZ_O1_FX] + 1.0, a1 * C[k::CZ_O1_FY], a2 * C[k::CZ_O1_FZ] + 2.0, s)
        + C[k::CZ_O2_W] * vn(a0 * C[k::CZ_O2_FX] + 5.0, a1 * C[k::CZ_O2_FY], a2 * C[k::CZ_O2_FZ], s)
        + C[k::CZ_O3_W] * vn(a0 * C[k::CZ_O3_FX], a1 * C[k::CZ_O3_FY] + 3.0, a2 * C[k::CZ_O3_FZ], s)
        - C[k::CZ_MID])
        / C[k::CZ_SCALE]
}

pub(crate) fn fbm_split3(x: f64, y: f64, z: f64, first_high: usize, s: u32) -> (f64, f64) {
    let (mut sum, mut h, mut a, mut f, mut t) = (0.0f64, 0.0f64, 0.5f64, 1.5f64, 0.0f64);
    for i in 0..6 {
        let n = vn(x * f, y * f, z * f, s);
        sum += a * n;
        if i >= first_high {
            h += a * n;
        }
        t += a;
        a *= 0.5;
        f *= 2.0;
    }
    (sum / t, h / t)
}

impl FieldWorld {
    pub(crate) fn new() -> Self {
        FieldWorld {
            grid_off: vec![0; 262145],
            grid_idx: vec![],
            rp: vec![],
            pl: vec![],
            np: 0,
            src: vec![],
            dd: vec![],
            cv: vec![],
            sh: vec![],
            op: vec![],
            crust: vec![],
            crust_margin: vec![],
            other: vec![],
            stress: vec![],
            crust_cell: vec![],
            crust_core: vec![],
            tv: vec![],
            to: vec![],
            cand: vec![0; 4096],
            cw: vec![0.0; 4096],
            td: vec![0.0; 4096],
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Tec {
    pub(crate) q: [f64; 3],
    pub(crate) i: usize,
    pub(crate) pid: usize,
    pub(crate) opid: usize,
    pub(crate) src: usize,
    pub(crate) d: f64,
    pub(crate) cv: f64,
    pub(crate) m: f64,
    pub(crate) wn: f64,
    pub(crate) sh: f64,
    pub(crate) ac: bool,
    pub(crate) oc: bool,
    pub(crate) crust: f64,
    pub(crate) crust_margin: f64,
    pub(crate) crust_cell: f64,
    pub(crate) crust_core: f64,
    pub(crate) kd: f64,
}

#[inline]
pub(crate) fn truthy(v: f64) -> bool {
    v != 0.0 && !v.is_nan()
}
#[inline]
pub(crate) fn truthy_gt0(v: Option<&f64>) -> bool {
    matches!(v, Some(x) if *x > 0.0)
}

pub(crate) fn tec(w: &mut FieldWorld, p: [f64; 3], seed: u32, qopt: Option<[f64; 3]>) -> Tec {
    let q = match qopt {
        Some(v) => v,
        None => wp(p, seed),
    };
    let cs = C[k::TEC_CELL];
    let ix = ((q[0] + 1.0) / cs).floor() as i64;
    let iy = ((q[1] + 1.0) / cs).floor() as i64;
    let iz = ((q[2] + 1.0) / cs).floor() as i64;
    let r2 = C[k::TEC_RADIUS_SQ];
    let np = w.np;
    let (mut nc, mut nbest, mut nbd) = (0usize, -1i64, 9.0f64);
    for x in ix - 1..=ix + 1 {
        for y in iy - 1..=iy + 1 {
            for z in iz - 1..=iz + 1 {
                let key = x * 4096 + y * 64 + z;
                if key < 0 || key >= 262144 {
                    continue;
                }
                let (a, b) = (w.grid_off[key as usize] as usize, w.grid_off[key as usize + 1] as usize);
                for k in a..b {
                    let j = w.grid_idx[k] as usize;
                    let dx = w.rp[3 * j] - q[0];
                    let dy = w.rp[3 * j + 1] - q[1];
                    let dz = w.rp[3 * j + 2] - q[2];
                    let d2 = dx * dx + dy * dy + dz * dz;
                    if d2 < nbd {
                        nbd = d2;
                        nbest = j as i64;
                    }
                    if d2 < r2 && nc < 4096 {
                        w.cand[nc] = j;
                        w.cw[nc] = fd_exp(-d2 / C[k::TEC_WEIGHT_FALLOFF]);
                        w.td[nc] = d2;
                        nc += 1;
                    }
                }
            }
        }
    }
    if nc == 0 {
        w.cand[0] = nbest as usize;
        w.cw[0] = 1.0;
        nc = 1;
    }
    w.tv.resize(np, 0.0);
    w.to.resize(np, 0.0);
    for k in 0..np {
        w.tv[k] = 0.0;
    }
    for k in 0..nc {
        let pl = w.pl[w.cand[k]] as usize;
        w.tv[pl] += w.cw[k];
    }
    let (mut pk, mut bv) = (0usize, -1.0f64);
    for k in 0..np {
        if w.tv[k] > bv {
            bv = w.tv[k];
            pk = k;
        }
    }
    let (mut i, mut bd, mut sw, mut sd, mut scv, mut ssh) = (-1i64, 9.0f64, 0.0f64, 0.0f64, 0.0f64, 0.0f64);
    for k in 0..np {
        w.to[k] = 0.0;
    }
    for k in 0..nc {
        let j = w.cand[k];
        if w.pl[j] as usize != pk {
            continue;
        }
        let wt = w.cw[k];
        let sj = w.src[j] as usize;
        sw += wt;
        sd += wt * w.dd[j] as f64;
        scv += wt * w.cv[sj] as f64;
        ssh += wt * w.sh[sj] as f64;
        w.to[w.op[sj] as usize] += wt;
        let e2 = w.td[k];
        if e2 < bd {
            bd = e2;
            i = j as i64;
        }
    }
    if i < 0 {
        i = nbest;
        let iu = nbest as usize;
        let sj = w.src[iu] as usize;
        sw = 1.0;
        sd = w.dd[iu] as f64;
        scv = w.cv[sj] as f64;
        ssh = w.sh[sj] as f64;
        w.to[w.op[sj] as usize] = 1.0;
    }
    let iu = i as usize;
    let nbu = nbest as usize;
    let (mut ok, mut bv2) = (0usize, -1.0f64);
    for k in 0..np {
        if w.to[k] > bv2 {
            bv2 = w.to[k];
            ok = k;
        }
    }
    let crust_field = if truthy(w.crust[nbu] as f64) { 1.0 } else { -1.0 };
    let crust_margin = w.crust_margin[nbu] as f64;
    let ac = crust_field > 0.0;
    let s = w.src[iu] as usize;
    let other = w.other[s];
    let oc = if other >= 0 {
        truthy_gt0(w.crust.get(other as usize).map(|&v| v as f64).as_ref())
    } else {
        truthy_gt0(w.crust.get(s).map(|&v| v as f64).as_ref())
    };
    let d = sd / sw;
    let cv = scv / sw;
    let sh = ssh / sw;
    let m = (cv.abs() / C[k::CONV_FULL]).min(1.0);
    let wn = C[k::WIDTH_BASE] + C[k::WIDTH_VARY] * vn(q[0] * 5.0 + 1.0, q[1] * 5.0, q[2] * 5.0 + 2.0, seed);
    let kd = if cv > 0.0 {
        if ac {
            if oc {
                1.0
            } else {
                2.0
            }
        } else if oc || pk < ok {
            3.0
        } else {
            4.0
        }
    } else if cv < 0.0 {
        if ac && oc {
            5.0
        } else {
            6.0
        }
    } else {
        0.0
    };
    let crust_cell = w.crust_cell.get(nbu).map(|&v| v as f64).unwrap_or(f64::NAN);
    let crust_core = w.crust_core.get(nbu).map(|&v| v as f64).unwrap_or(f64::NAN);
    Tec {
        q,
        i: iu,
        pid: pk,
        opid: ok,
        src: s,
        d,
        cv,
        m,
        wn,
        sh,
        ac,
        oc,
        crust: crust_field,
        crust_margin,
        crust_cell,
        crust_core,
        kd,
    }
}

// 26 slots: 0-2 q, 3 i, 4 pid, 5 opid, 6 d, 7 cv, 8 m, 9 wn, 10 sh, 11 ac, 12 oc, 13 crust,
// 14 crustMargin, 15 crustCell, 16 crustCore, 17 kd, 18 h, 19 s, 20 c, 21 shore, 22 core,
// 23 detail, 24 pl, 25 src
pub(crate) fn tec_out(t: &Tec) -> [f64; 26] {
    let mut o = [0.0f64; 26];
    o[0] = t.q[0];
    o[1] = t.q[1];
    o[2] = t.q[2];
    o[3] = t.i as f64;
    o[4] = t.pid as f64;
    o[5] = t.opid as f64;
    o[6] = t.d;
    o[7] = t.cv;
    o[8] = t.m;
    o[9] = t.wn;
    o[10] = t.sh;
    o[11] = b(t.ac);
    o[12] = b(t.oc);
    o[13] = t.crust;
    o[14] = t.crust_margin;
    o[15] = t.crust_cell;
    o[16] = t.crust_core;
    o[17] = t.kd;
    o[25] = t.src as f64;
    o
}

pub(crate) fn field(
    w: &mut FieldWorld,
    p: [f64; 3],
    seed: u32,
    msf: f64,
    rift_d: f64,
    rift_w: f64,
    qopt: Option<[f64; 3]>,
) -> [f64; 26] {
    let t = tec(w, p, seed, qopt);
    let q = t.q;
    let (d, cv, m, wn) = (t.d, t.cv, t.m, t.wn);
    let (ac2, oc) = (t.ac, t.oc);
    let crust = t.crust;
    let zc = crust_z(q, seed);
    let shore = t.crust_margin;
    let core = sst(C[k::CORE_LO], C[k::CORE_HI], shore.max(0.0));
    let inner = sst(0.0, C[k::INNER_HI], shore.max(0.0));
    let offshore = sst(0.0, C[k::OFFSHORE_HI], (-shore).max(0.0));
    let mut h: f64;
    let rd = rg(q, 5.0, seed);
    let mut mt = 0.0f64;
    if shore >= 0.0 {
        h = -C[k::LAND_BASE] + C[k::LAND_RISE] * inner.powf(C[k::LAND_EXP]);
    } else {
        h = -C[k::SEA_BASE] - C[k::SEA_DEPTH] * offshore;
    }
    let (b0, b1) =
        fbm_split3(q[0] * C[k::BROAD_FX] + 21.0, q[1] * C[k::BROAD_FY] + 4.0, q[2] * C[k::BROAD_FZ] + 17.0, 4, seed);
    let (r0, r1) =
        fbm_split3(q[0] * C[k::REGION_FX] + 6.0, q[1] * C[k::REGION_FY] + 19.0, q[2] * C[k::REGION_FZ] + 2.0, 2, seed);
    let broad = b0 - C[k::BROAD_MID];
    let regional = r0 - C[k::REGION_MID];
    let fine = vn(q[0] * 15.0 + 9.0, q[1] * 15.0 + 3.0, q[2] * 15.0 + 12.0, seed) - C[k::FINE_MID];
    let detail = b1 * (C[k::DET_BROAD] + C[k::DET_BROAD_CORE] * core)
        + r1 * (C[k::DET_REGION] + C[k::DET_REGION_CORE] * core)
        + fine * C[k::DET_FINE];
    h += broad * (C[k::H_BROAD] + C[k::H_BROAD_CORE] * core)
        + regional * (C[k::H_REGION] + C[k::H_REGION_CORE] * core)
        + fine * C[k::H_FINE];
    h += C[k::CORE_LIFT] * core * (C[k::CORE_LIFT_BASE] + C[k::CORE_LIFT_VARY] * zc);

    let g = gs(d / (C[k::BAND_WIDTH] * wn));
    let st = (w.stress[t.i] as f64 * C[k::STRESS_GAIN]).max(-1.0).min(1.0);
    if cv > 0.0 {
        if ac2 && oc {
            mt = m * gs(d / (C[k::COLLIDE_WIDTH] * wn)) * (C[k::COLLIDE_BASE] + C[k::COLLIDE_RIFT] * rd);
            h += C[k::COLLIDE_H] * msf * mt;
        } else if ac2 {
            mt = m * gs(d / (C[k::CONT_WIDTH] * wn)) * (C[k::CONT_BASE] + rd);
            h += C[k::CONT_H] * msf * mt;
        } else if oc || t.pid < t.opid {
            h -= C[k::TRENCH_DEPTH] * m * gs(d / (C[k::TRENCH_WIDTH] * wn));
        } else {
            let ar = gs((d - C[k::ARC_OFFSET]) / (C[k::ARC_WIDTH] * wn));
            mt = m * ar * (rd * C[k::ARC_GAIN] - C[k::ARC_CUT]).max(0.0);
            h += C[k::ARC_H] * msf * mt;
        }
    } else if cv < 0.0 {
        if ac2 && oc {
            h += m
                * (-C[k::RIFT_DEPTH] * gs(d / (C[k::RIFT_WIDTH] * wn))
                    + C[k::SHOULDER_H] * gs((d - C[k::SHOULDER_OFFSET]) / (C[k::SHOULDER_WIDTH] * wn)));
        } else if ac2 {
            h += m
                * ((-rift_d) * (((-cv - 0.15) / 0.45).max(0.0).min(1.0)) * gs(d / (rift_w * wn))
                    + C[k::FLANK_H] * gs((d - C[k::FLANK_OFFSET]) / (C[k::FLANK_WIDTH] * wn)));
        } else if !oc {
            h += m
                * (C[k::OCEAN_ARC_H] * fd_exp(-d / (0.07 * wn)) + 0.035 * gs((d - 0.018) / (0.012 * wn))
                    - 0.045 * gs(d / (0.009 * wn)));
        }
    }
    h += C[k::SHEAR_H] * t.sh.min(1.0) * g * rd;

    let mut rng = 0.0f64;
    if ac2 && core > C[k::RANGE_CORE_MIN] {
        let r0x = q[0]
            + C[k::RANGE_X_AMP]
                * (vn(q[0] * C[k::RANGE_X_FX] + 2.0, q[1] * C[k::RANGE_X_FY], q[2] * C[k::RANGE_X_FZ], seed)
                    - C[k::RANGE_X_MID]);
        let r1x = q[1]
            + C[k::RANGE_Y_AMP]
                * (vn(q[0] * C[k::RANGE_Y_FX], q[1] * C[k::RANGE_Y_FY] + 5.0, q[2] * C[k::RANGE_Y_FZ], seed)
                    - C[k::RANGE_Y_MID]);
        let r2x = q[2]
            + C[k::RANGE_Z_AMP]
                * (vn(q[0] * C[k::RANGE_Z_FX], q[1] * C[k::RANGE_Z_FY], q[2] * C[k::RANGE_Z_FZ] + 9.0, seed)
                    - C[k::RANGE_Z_MID]);
        let rdg = 1.0
            - (2.0 * vn(r0x * C[k::RIDGE_FX] + 7.0, r1x * C[k::RIDGE_FY], r2x * C[k::RIDGE_FZ] + 3.0, seed) - 1.0)
                .abs();
        let gate = sst(C[k::GATE_STRESS_LO], C[k::GATE_STRESS_HI], st).max(
            C[k::GATE_NOISE_W]
                * sst(
                    C[k::GATE_NOISE_LO],
                    C[k::GATE_NOISE_HI],
                    vn(q[0] * C[k::GATE_FX] + 13.0, q[1] * C[k::GATE_FY] + 4.0, q[2] * C[k::GATE_FZ], seed),
                ),
        );
        rng = sst(C[k::RIDGE_LO], C[k::RIDGE_HI], rdg) * gate;
        if rng > 0.0 {
            h += C[k::RANGE_H] * msf * rng * (C[k::RANGE_BASE] + C[k::RANGE_RIFT] * rd);
            mt = mt.max(C[k::RANGE_MT] * rng);
        }
        let bsn = sst(
            C[k::BASIN_LO],
            C[k::BASIN_HI],
            vn(q[0] * C[k::BASIN_FX] + 5.0, q[1] * C[k::BASIN_FY] + 11.0, q[2] * C[k::BASIN_FZ], seed),
        );
        let hgl = sst(
            C[k::HIGH_LO],
            C[k::HIGH_HI],
            vn(q[0] * C[k::HIGH_FX] + 17.0, q[1] * C[k::HIGH_FY], q[2] * C[k::HIGH_FZ] + 6.0, seed),
        );
        h += (C[k::HIGH_H] * msf * hgl - C[k::BASIN_DEPTH] * bsn * (1.0 - C[k::BASIN_CORE_DAMP] * core))
            * sst(C[k::INTERIOR_LO], C[k::INTERIOR_HI], core);
        h += C[k::STRESS_H]
            * msf
            * sst(C[k::STRESS_LO], C[k::STRESS_HI], st)
            * sst(C[k::STRESS_CORE_LO], C[k::STRESS_CORE_HI], core);
    }
    if crust > C[k::SHELF_MIN] {
        h = h.max(C[k::SHELF_BASE] + C[k::SHELF_RISE] * sst(C[k::SHELF_LO], C[k::SHELF_HI], crust));
    }
    let s = ((if cv > 0.0 { 1.0 } else { -1.0 }) * m * g).max(rng * C[k::RANGE_S]);
    let _ = mt;
    let mut o = tec_out(&t);
    o[18] = h;
    o[19] = s;
    o[20] = b(ac2);
    o[21] = shore;
    o[22] = core;
    o[23] = detail;
    o[24] = w.pl[t.i] as f64;
    o
}

// id: 0 grid_off(u32) 1 grid_idx(u32) 2 rp(f64) 3 pl(i32) 4 src(i32) 5 dd(f64) 6 cv(f64)
//     7 sh(f64) 8 op(i32) 9 crust(f64) 10 crust_margin(f64) 11 other(i32) 12 stress(f64)
//     13 crust_cell(f64) 14 crust_core(f64)
#[no_mangle]
pub extern "C" fn hp_fw_set(id: u32, p: usize, n: usize) {
    let mut w = fw();
    unsafe {
        match id {
            0 => w.grid_off = take::<u32>(p, n),
            1 => w.grid_idx = take::<u32>(p, n),
            2 => w.rp = take::<f64>(p, n),
            3 => w.pl = take::<i32>(p, n),
            4 => w.src = take::<i32>(p, n),
            5 => w.dd = take::<f64>(p, n).iter().map(|&x| x as f32).collect(),
            6 => w.cv = take::<f64>(p, n).iter().map(|&x| x as f32).collect(),
            7 => w.sh = take::<f64>(p, n).iter().map(|&x| x as f32).collect(),
            8 => w.op = take::<i32>(p, n),
            9 => w.crust = take::<f64>(p, n).iter().map(|&x| x as u8).collect(),
            10 => w.crust_margin = take::<f64>(p, n).iter().map(|&x| x as f32).collect(),
            11 => w.other = take::<i32>(p, n),
            12 => w.stress = take::<f64>(p, n).iter().map(|&x| x as f32).collect(),
            13 => w.crust_cell = take::<f64>(p, n).iter().map(|&x| x as i16).collect(),
            14 => w.crust_core = take::<f64>(p, n).iter().map(|&x| x as u8).collect(),
            _ => {}
        }
    }
}
#[no_mangle]
pub extern "C" fn hp_fw_nplate(n: usize) {
    fw().np = n;
}

// batch: old 10-value layout [h, s, c, shore, core, i, pl, d, cv, detail]

#[inline]
pub(crate) unsafe fn opt_q(q: *const f64) -> Option<[f64; 3]> {
    if q.is_null() {
        None
    } else {
        Some([*q, *q.add(1), *q.add(2)])
    }
}

// full results, 26 slots (see tec_out). q may be null -> wp(p) is computed in Rust.
#[no_mangle]
pub extern "C" fn hp_tec_point(p: *const f64, q: *const f64, seed: u32, out: *mut f64) {
    let mut w = fw();
    unsafe {
        let pv = [*p, *p.add(1), *p.add(2)];
        let t = tec(&mut w, pv, seed, opt_q(q));
        let o = tec_out(&t);
        for j in 0..26 {
            *out.add(j) = o[j];
        }
    }
}
#[no_mangle]
pub extern "C" fn hp_field_point(
    p: *const f64,
    q: *const f64,
    seed: u32,
    msf: f64,
    rift_d: f64,
    rift_w: f64,
    out: *mut f64,
) {
    let mut w = fw();
    unsafe {
        let pv = [*p, *p.add(1), *p.add(2)];
        let r = field(&mut w, pv, seed, msf, rift_d, rift_w, opt_q(q));
        for j in 0..26 {
            *out.add(j) = r[j];
        }
    }
}

// batch over many points: writes 26 values per point (same slots as hp_field_point)

// batch over many points: writes 26 tec slots per point (same layout as hp_tec_point)
pub(crate) extern "C" fn hp_tec_many(pts: *const f64, n: usize, out: *mut f64, seed: u32) {
    let mut w = fw();
    unsafe {
        for k in 0..n {
            let p = [*pts.add(3 * k), *pts.add(3 * k + 1), *pts.add(3 * k + 2)];
            let t = tec(&mut w, p, seed, None);
            let o = tec_out(&t);
            for j in 0..26 {
                *out.add(26 * k + j) = o[j];
            }
        }
    }
}

// ===== makeCrustMap port, stage 1 =====
// eligibility (continental plates), seeds (plate centre first, then random), and
// frontier growth + defensive completion that build the region partition (owner[]).
// Mirrors the JS line by line, including the order of mulberry() draws.
// Not yet ported: adjacency maps, margin/convergence classification, Dijkstra, core selection, fill.

pub struct CrustPart {
    pub rng_state: u32,
    pub region_count: usize,
    pub owner: Vec<i32>,
    pub region_plate: Vec<i32>,
    pub seed_ids: Vec<i32>,
    pub eligible: Vec<u32>,
}

#[inline]
pub(crate) fn norm3(p: [f64; 3]) -> [f64; 3] {
    let l = v8_hypot3(p[0], p[1], p[2]);
    [p[0] / l, p[1] / l, p[2] / l]
}

// rp: 3 per region; nb_off/nb_adj: CSR neighbour lists; pl: region -> plate;
// pa_c: plate is continental; crust_cells = CRUST_CELLS; seed = map seed (R = mulberry(seed+1))
pub(crate) fn crust_stage1(
    n: usize,
    rp: &[f64],
    nb_off: &[u32],
    nb_adj: &[u32],
    pl: &[i32],
    pa_c: &[bool],
    crust_cells: usize,
    seed: u32,
) -> CrustPart {
    let _ = seed;
    let mut rng = Mulberry(0, true);
    let mut elig_flag = vec![false; n];
    let mut eligible: Vec<u32> = vec![];
    for i in 0..n {
        if pa_c[pl[i] as usize] {
            eligible.push(i as u32);
            elig_flag[i] = true;
        }
    }
    if eligible.is_empty() {
        return CrustPart {
            rng_state: rng.0,
            region_count: 0,
            owner: vec![-1; n],
            region_plate: vec![],
            seed_ids: vec![],
            eligible,
        };
    }
    let np = pa_c.len();
    let n_cont = pa_c.iter().filter(|&&c| c).count();
    let mut region_count = eligible.len().min(crust_cells.max(1).max(n_cont));
    let mut seed_ids = vec![0i32; region_count];
    let mut region_plate = vec![-1i32; region_count];
    let mut seeded = vec![false; n];
    let mut owner = vec![-1i32; n];
    let mut seed_count = 0usize;

    // per-plate tiles and spherical centre (normalised)
    let plate_ids: Vec<usize> = (0..np).filter(|&i| pa_c[i]).collect();
    let mut plate_tiles: Vec<Vec<usize>> = vec![vec![]; np];
    let mut plate_center = vec![[0.0f64; 3]; np];
    for &u in &eligible {
        let u = u as usize;
        let pid = pl[u] as usize;
        plate_tiles[pid].push(u);
        plate_center[pid][0] += rp[3 * u];
        plate_center[pid][1] += rp[3 * u + 1];
        plate_center[pid][2] += rp[3 * u + 2];
    }
    for &pid in &plate_ids {
        plate_center[pid] = norm3(plate_center[pid]);
    }

    // first seed on each continental plate: the tile nearest the plate centre
    for &pid in &plate_ids {
        if seed_count >= region_count {
            break;
        }
        let center = plate_center[pid];
        let mut best: i64 = -1;
        let mut best_dot = f64::NEG_INFINITY;
        for &u in &plate_tiles[pid] {
            let dot = rp[3 * u] * center[0] + rp[3 * u + 1] * center[1] + rp[3 * u + 2] * center[2];
            if dot > best_dot {
                best_dot = dot;
                best = u as i64;
            }
        }
        if best >= 0 {
            let b = best as usize;
            seed_ids[seed_count] = b as i32;
            region_plate[seed_count] = pid as i32;
            seeded[b] = true;
            seed_count += 1;
        }
    }

    // remaining seeds: random eligible tiles not yet seeded
    while seed_count < region_count {
        let candidates: Vec<usize> = eligible.iter().map(|&u| u as usize).filter(|&u| !seeded[u]).collect();
        if candidates.is_empty() {
            region_count = seed_count;
            break;
        }
        let idx = (rng.next() * candidates.len() as f64) as usize;
        let b = candidates[idx];
        seed_ids[seed_count] = b as i32;
        region_plate[seed_count] = pl[b];
        seeded[b] = true;
        seed_count += 1;
    }
    seed_ids.truncate(region_count);
    region_plate.truncate(region_count);
    let rc = region_count;

    // grow: each region takes frontier tiles of its own plate
    let mut frontiers: Vec<Vec<usize>> = vec![vec![]; rc];
    for c in 0..rc {
        owner[seed_ids[c] as usize] = c as i32;
    }
    for c in 0..rc {
        let u = seed_ids[c] as usize;
        for k in nb_off[u] as usize..nb_off[u + 1] as usize {
            let v = nb_adj[k] as usize;
            if elig_flag[v] && pl[v] == region_plate[c] && owner[v] < 0 {
                frontiers[c].push(v);
            }
        }
    }
    let mut remaining: i64 = eligible.len() as i64 - rc as i64;
    while remaining > 0 {
        let mut progressed = false;
        let mut c = 0usize;
        while c < rc && remaining > 0 {
            let mut pick: i64 = -1;
            while !frontiers[c].is_empty() {
                let len = frontiers[c].len();
                let ri = (rng.next() * len as f64) as usize;
                let cand = frontiers[c][ri];
                frontiers[c][ri] = frontiers[c][len - 1];
                frontiers[c].pop();
                if owner[cand] < 0 {
                    pick = cand as i64;
                    break;
                }
            }
            if pick < 0 {
                c += 1;
                continue;
            }
            let pk = pick as usize;
            owner[pk] = c as i32;
            remaining -= 1;
            progressed = true;
            for k in nb_off[pk] as usize..nb_off[pk + 1] as usize {
                let v = nb_adj[k] as usize;
                if elig_flag[v] && pl[v] == region_plate[c] && owner[v] < 0 {
                    frontiers[c].push(v);
                }
            }
            c += 1;
        }
        if !progressed {
            break;
        }
    }

    // defensive completion, still inside the same plate
    while remaining > 0 {
        let pending: Vec<usize> = eligible.iter().map(|&u| u as usize).filter(|&u| owner[u] < 0).collect();
        if pending.is_empty() {
            break;
        }
        let mut changed = false;
        for &u in &pending {
            let mut opts: Vec<i32> = vec![];
            for k in nb_off[u] as usize..nb_off[u + 1] as usize {
                let v = nb_adj[k] as usize;
                if elig_flag[v] && pl[v] == pl[u] && owner[v] >= 0 {
                    opts.push(owner[v]);
                }
            }
            if !opts.is_empty() {
                let idx = (rng.next() * opts.len() as f64) as usize;
                owner[u] = opts[idx];
                remaining -= 1;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }

    CrustPart { rng_state: rng.0, region_count: rc, owner, region_plate, seed_ids, eligible }
}
