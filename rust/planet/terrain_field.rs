use crate::grid::{Mulberry, vn};
use crate::water_flow::{C, fd_exp};
// ===== terrain field kernel: Rust port of JS wp / rg / gs / sst / crustZ / tec / field =====
// Literal JS constants __C[N] are kept as C[N] so each line maps 1:1 to the JS source.

// V8 Math.hypot(a,b,c): max-scaled Kahan sum (matches V8's builtin, not libm hypot)
pub(crate) fn v8_hypot3(a: f64, b: f64, c: f64) -> f64 {
    let (x, y, z) = (a.abs(), b.abs(), c.abs());
    let mx = x.max(y).max(z);
    if mx == 0.0 { return 0.0; }
    let (mut sum, mut comp) = (0.0f64, 0.0f64);
    for v in [x, y, z] {
        let n = v / mx;
        let summand = n * n - comp;
        let pre = sum + summand;
        comp = (pre - sum) - summand;
        sum = pre;
    }
    sum.sqrt() * mx
}

pub(crate) fn wp(p: [f64; 3], s: u32) -> [f64; 3] {
    let (x, y, z) = (p[0], p[1], p[2]);
    let a0 = x + C[927] * (vn(x * C[928] + 5.0, y * C[929], z * C[930], s) - C[931])
        + C[932] * (vn(x * 8.0 + 13.0, y * 8.0 + 5.0, z * 8.0, s) - C[933]);
    let a1 = y + C[934] * (vn(x * C[935], y * C[936] + 9.0, z * C[937], s) - C[938])
        + C[939] * (vn(x * 8.0, y * 8.0 + 5.0, z * 8.0 + 9.0, s) - C[940]);
    let a2 = z + C[941] * (vn(x * C[942], y * C[943], z * C[944] + 13.0, s) - C[945])
        + C[946] * (vn(x * 8.0 + 5.0, y * 8.0, z * 8.0 + 5.0, s) - C[947]);
    let l = v8_hypot3(a0, a1, a2);
    [a0 / l, a1 / l, a2 / l]
}

pub(crate) fn rg(p: [f64; 3], mut f: f64, s: u32) -> f64 {
    let mut sum = 0.0;
    let mut a = C[948];
    for _ in 0..3 {
        let n = 1.0 - (2.0 * vn(p[0] * f, p[1] * f, p[2] * f, s) - 1.0).abs();
        sum += a * n * n;
        a *= C[949];
        f *= 2.0;
    }
    sum / C[950]
}

#[inline] pub(crate) fn gs(x: f64) -> f64 { fd_exp(-x * x) }
#[inline] pub(crate) fn sst(a: f64, b: f64, x: f64) -> f64 {
    let t = ((x - a) / (b - a)).max(0.0).min(1.0);
    t * t * (3.0 - 2.0 * t)
}

pub(crate) fn crust_z(q: [f64; 3], s: u32) -> f64 {
    let a0 = q[0] + C[1040] * (vn(q[0] * C[1041] + 3.0, q[1] * C[1042], q[2] * C[1043], s) - C[1044]);
    let a1 = q[1] + C[1045] * (vn(q[0] * C[1046], q[1] * C[1047] + 8.0, q[2] * C[1048], s) - C[1049]);
    let a2 = q[2] + C[1050] * (vn(q[0] * C[1051], q[1] * C[1052], q[2] * C[1053] + 14.0, s) - C[1054]);
    (C[1055] * vn(a0 * C[1056] + 1.0, a1 * C[1057], a2 * C[1058] + 2.0, s)
        + C[1059] * vn(a0 * C[1060] + 5.0, a1 * C[1061], a2 * C[1062], s)
        + C[1063] * vn(a0 * C[1064], a1 * C[1065] + 3.0, a2 * C[1066], s)
        - C[1067]) / C[1068]
}

pub(crate) fn fbm_split3(x: f64, y: f64, z: f64, first_high: usize, s: u32) -> (f64, f64) {
    let (mut sum, mut h, mut a, mut f, mut t) = (0.0f64, 0.0f64, 0.5f64, 1.5f64, 0.0f64);
    for i in 0..6 {
        let n = vn(x * f, y * f, z * f, s);
        sum += a * n;
        if i >= first_high { h += a * n; }
        t += a;
        a *= 0.5;
        f *= 2.0;
    }
    (sum / t, h / t)
}

// Field world: flattened copy of JS WORLD. Indices follow the JS arrays exactly.
pub(crate) struct FieldWorld {
    pub(crate) grid_off: Vec<u32>,  // len 262145: cell key -> [off[k], off[k+1]) in grid_idx
    pub(crate) grid_idx: Vec<u32>,
    pub(crate) rp: Vec<f64>,        // 3 per region
    pub(crate) pl: Vec<i32>,        // region -> plate (W.pl)
    pub(crate) np: usize,           // W.pa.length
    pub(crate) src: Vec<i32>,       // region -> source (W.src)
    pub(crate) dd: Vec<f32>,        // region (W.dd)
    pub(crate) cv: Vec<f32>,        // source (W.cv)
    pub(crate) sh: Vec<f32>,        // source (W.sh)
    pub(crate) op: Vec<i32>,        // source -> plate (W.op)
    pub(crate) crust: Vec<u8>,     // W.crust (truthy/ >0 semantics as in JS)
    pub(crate) crust_margin: Vec<f32>,
    pub(crate) other: Vec<i32>,     // W.otherTile
    pub(crate) stress: Vec<f32>,    // region (W.stress)
    pub(crate) crust_cell: Vec<i16>,
    pub(crate) crust_core: Vec<u8>,
    pub(crate) tv: Vec<f64>, pub(crate) to: Vec<f64>, pub(crate) cand: Vec<usize>, pub(crate) cw: Vec<f64>, pub(crate) td: Vec<f64>,
}

impl FieldWorld {
    pub(crate) fn new() -> Self {
        FieldWorld { grid_off: vec![0; 262145], grid_idx: vec![], rp: vec![], pl: vec![], np: 0,
            src: vec![], dd: vec![], cv: vec![], sh: vec![], op: vec![], crust: vec![],
            crust_margin: vec![], other: vec![], stress: vec![], crust_cell: vec![], crust_core: vec![],
            tv: vec![], to: vec![], cand: vec![0; 4096], cw: vec![0.0; 4096], td: vec![0.0; 4096] }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Tec { pub(crate) q: [f64; 3], pub(crate) i: usize, pub(crate) pid: usize, pub(crate) opid: usize, pub(crate) src: usize, pub(crate) d: f64, pub(crate) cv: f64, pub(crate) m: f64,
    pub(crate) wn: f64, pub(crate) sh: f64, pub(crate) ac: bool, pub(crate) oc: bool, pub(crate) crust: f64, pub(crate) crust_margin: f64, pub(crate) crust_cell: f64, pub(crate) crust_core: f64, pub(crate) kd: f64 }

#[inline] pub(crate) fn truthy(v: f64) -> bool { v != 0.0 && !v.is_nan() }
#[inline] pub(crate) fn truthy_gt0(v: Option<&f64>) -> bool { matches!(v, Some(x) if *x > 0.0) }

pub(crate) fn tec(w: &mut FieldWorld, p: [f64; 3], seed: u32, qopt: Option<[f64; 3]>) -> Tec {
    let q = match qopt { Some(v) => v, None => wp(p, seed) };
    let cs = C[1034];
    let ix = ((q[0] + 1.0) / cs).floor() as i64;
    let iy = ((q[1] + 1.0) / cs).floor() as i64;
    let iz = ((q[2] + 1.0) / cs).floor() as i64;
    let r2 = C[1035];
    let np = w.np;
    let (mut nc, mut nbest, mut nbd) = (0usize, -1i64, 9.0f64);
    for x in ix - 1..=ix + 1 {
        for y in iy - 1..=iy + 1 {
            for z in iz - 1..=iz + 1 {
                let key = x * 4096 + y * 64 + z;
                if key < 0 || key >= 262144 { continue; }
                let (a, b) = (w.grid_off[key as usize] as usize, w.grid_off[key as usize + 1] as usize);
                for k in a..b {
                    let j = w.grid_idx[k] as usize;
                    let dx = w.rp[3 * j] - q[0];
                    let dy = w.rp[3 * j + 1] - q[1];
                    let dz = w.rp[3 * j + 2] - q[2];
                    let d2 = dx * dx + dy * dy + dz * dz;
                    if d2 < nbd { nbd = d2; nbest = j as i64; }
                    if d2 < r2 && nc < 4096 {
                        w.cand[nc] = j;
                        w.cw[nc] = fd_exp(-d2 / C[1036]);
                        w.td[nc] = d2;
                        nc += 1;
                    }
                }
            }
        }
    }
    if nc == 0 { w.cand[0] = nbest as usize; w.cw[0] = 1.0; nc = 1; }
    w.tv.resize(np, 0.0); w.to.resize(np, 0.0);
    for k in 0..np { w.tv[k] = 0.0; }
    for k in 0..nc { let pl = w.pl[w.cand[k]] as usize; w.tv[pl] += w.cw[k]; }
    let (mut pk, mut bv) = (0usize, -1.0f64);
    for k in 0..np { if w.tv[k] > bv { bv = w.tv[k]; pk = k; } }
    let (mut i, mut bd, mut sw, mut sd, mut scv, mut ssh) = (-1i64, 9.0f64, 0.0f64, 0.0f64, 0.0f64, 0.0f64);
    for k in 0..np { w.to[k] = 0.0; }
    for k in 0..nc {
        let j = w.cand[k];
        if w.pl[j] as usize != pk { continue; }
        let wt = w.cw[k];
        let sj = w.src[j] as usize;
        sw += wt;
        sd += wt * w.dd[j] as f64;
        scv += wt * w.cv[sj] as f64;
        ssh += wt * w.sh[sj] as f64;
        w.to[w.op[sj] as usize] += wt;
        let e2 = w.td[k];
        if e2 < bd { bd = e2; i = j as i64; }
    }
    if i < 0 {
        i = nbest;
        let iu = nbest as usize;
        let sj = w.src[iu] as usize;
        sw = 1.0; sd = w.dd[iu] as f64; scv = w.cv[sj] as f64; ssh = w.sh[sj] as f64;
        w.to[w.op[sj] as usize] = 1.0;
    }
    let iu = i as usize;
    let nbu = nbest as usize;
    let (mut ok, mut bv2) = (0usize, -1.0f64);
    for k in 0..np { if w.to[k] > bv2 { bv2 = w.to[k]; ok = k; } }
    let crust_field = if truthy(w.crust[nbu] as f64) { 1.0 } else { -1.0 };
    let crust_margin = w.crust_margin[nbu] as f64;
    let ac = crust_field > 0.0;
    let s = w.src[iu] as usize;
    let other = w.other[s];
    let oc = if other >= 0 { truthy_gt0(w.crust.get(other as usize).map(|&v| v as f64).as_ref()) } else { truthy_gt0(w.crust.get(s).map(|&v| v as f64).as_ref()) };
    let d = sd / sw;
    let cv = scv / sw;
    let sh = ssh / sw;
    let m = (cv.abs() / C[1037]).min(1.0);
    let wn = C[1038] + C[1039] * vn(q[0] * 5.0 + 1.0, q[1] * 5.0, q[2] * 5.0 + 2.0, seed);
    let kd = if cv > 0.0 { if ac { if oc { 1.0 } else { 2.0 } } else if oc || pk < ok { 3.0 } else { 4.0 } }
        else if cv < 0.0 { if ac && oc { 5.0 } else { 6.0 } } else { 0.0 };
    let crust_cell = w.crust_cell.get(nbu).map(|&v| v as f64).unwrap_or(f64::NAN);
    let crust_core = w.crust_core.get(nbu).map(|&v| v as f64).unwrap_or(f64::NAN);
    Tec { q, i: iu, pid: pk, opid: ok, src: s, d, cv, m, wn, sh, ac, oc, crust: crust_field,
        crust_margin, crust_cell, crust_core, kd }
}

pub(crate) fn b(v: bool) -> f64 { if v { 1.0 } else { 0.0 } }

// 26 slots: 0-2 q, 3 i, 4 pid, 5 opid, 6 d, 7 cv, 8 m, 9 wn, 10 sh, 11 ac, 12 oc, 13 crust,
// 14 crustMargin, 15 crustCell, 16 crustCore, 17 kd, 18 h, 19 s, 20 c, 21 shore, 22 core,
// 23 detail, 24 pl, 25 src
pub(crate) fn tec_out(t: &Tec) -> [f64; 26] {
    let mut o = [0.0f64; 26];
    o[0] = t.q[0]; o[1] = t.q[1]; o[2] = t.q[2];
    o[3] = t.i as f64; o[4] = t.pid as f64; o[5] = t.opid as f64;
    o[6] = t.d; o[7] = t.cv; o[8] = t.m; o[9] = t.wn; o[10] = t.sh;
    o[11] = b(t.ac); o[12] = b(t.oc); o[13] = t.crust; o[14] = t.crust_margin;
    o[15] = t.crust_cell; o[16] = t.crust_core; o[17] = t.kd; o[25] = t.src as f64;
    o
}

pub(crate) fn field(w: &mut FieldWorld, p: [f64; 3], seed: u32, msf: f64, rift_d: f64, rift_w: f64, qopt: Option<[f64; 3]>) -> [f64; 26] {
    let t = tec(w, p, seed, qopt);
    let q = t.q;
    let (d, cv, m, wn) = (t.d, t.cv, t.m, t.wn);
    let (ac2, oc) = (t.ac, t.oc);
    let crust = t.crust;
    let zc = crust_z(q, seed);
    let shore = t.crust_margin;
    let core = sst(C[1069], C[1070], shore.max(0.0));
    let inner = sst(0.0, C[1071], shore.max(0.0));
    let offshore = sst(0.0, C[1072], (-shore).max(0.0));
    let mut h: f64;
    let rd = rg(q, 5.0, seed);
    let mut mt = 0.0f64;
    if shore >= 0.0 { h = -C[1073] + C[1074] * inner.powf(C[1075]); }
    else { h = -C[1076] - C[1077] * offshore; }
    let (b0, b1) = fbm_split3(q[0] * C[1078] + 21.0, q[1] * C[1079] + 4.0, q[2] * C[1080] + 17.0, 4, seed);
    let (r0, r1) = fbm_split3(q[0] * C[1081] + 6.0, q[1] * C[1082] + 19.0, q[2] * C[1083] + 2.0, 2, seed);
    let broad = b0 - C[1084];
    let regional = r0 - C[1085];
    let fine = vn(q[0] * 15.0 + 9.0, q[1] * 15.0 + 3.0, q[2] * 15.0 + 12.0, seed) - C[1086];
    let detail = b1 * (C[1087] + C[1088] * core) + r1 * (C[1089] + C[1090] * core) + fine * C[1091];
    h += broad * (C[1092] + C[1093] * core) + regional * (C[1094] + C[1095] * core) + fine * C[1096];
    h += C[1097] * core * (C[1098] + C[1099] * zc);

    let g = gs(d / (C[1100] * wn));
    let st = (w.stress[t.i] as f64 * C[1101]).max(-1.0).min(1.0);
    if cv > 0.0 {
        if ac2 && oc {
            mt = m * gs(d / (C[1102] * wn)) * (C[1103] + C[1104] * rd);
            h += C[1105] * msf * mt;
        } else if ac2 {
            mt = m * gs(d / (C[1106] * wn)) * (C[1107] + rd);
            h += C[1108] * msf * mt;
        } else if oc || t.pid < t.opid {
            h -= C[1109] * m * gs(d / (C[1110] * wn));
        } else {
            let ar = gs((d - C[1111]) / (C[1112] * wn));
            mt = m * ar * (rd * C[1113] - C[1114]).max(0.0);
            h += C[1115] * msf * mt;
        }
    } else if cv < 0.0 {
        if ac2 && oc {
            h += m * (-C[1116] * gs(d / (C[1117] * wn)) + C[1118] * gs((d - C[1119]) / (C[1120] * wn)));
        } else if ac2 {
            h += m * ((-rift_d) * (((-cv - 0.15) / 0.45).max(0.0).min(1.0)) * gs(d / (rift_w * wn))
                + C[1121] * gs((d - C[1122]) / (C[1123] * wn)));
        } else if !oc {
            h += m * (C[1124] * fd_exp(-d / (0.07 * wn)) + 0.035 * gs((d - 0.018) / (0.012 * wn))
                - 0.045 * gs(d / (0.009 * wn)));
        }
    }
    h += C[1126] * t.sh.min(1.0) * g * rd;

    let mut rng = 0.0f64;
    if ac2 && core > C[1127] {
        let r0x = q[0] + C[1128] * (vn(q[0] * C[1129] + 2.0, q[1] * C[1130], q[2] * C[1131], seed) - C[1132]);
        let r1x = q[1] + C[1133] * (vn(q[0] * C[1134], q[1] * C[1135] + 5.0, q[2] * C[1136], seed) - C[1137]);
        let r2x = q[2] + C[1138] * (vn(q[0] * C[1139], q[1] * C[1140], q[2] * C[1141] + 9.0, seed) - C[1142]);
        let rdg = 1.0 - (2.0 * vn(r0x * C[1143] + 7.0, r1x * C[1144], r2x * C[1145] + 3.0, seed) - 1.0).abs();
        let gate = sst(C[1146], C[1147], st).max(C[1148] * sst(C[1149], C[1150], vn(q[0] * C[1151] + 13.0, q[1] * C[1152] + 4.0, q[2] * C[1153], seed)));
        rng = sst(C[1154], C[1155], rdg) * gate;
        if rng > 0.0 {
            h += C[1156] * msf * rng * (C[1157] + C[1158] * rd);
            mt = mt.max(C[1159] * rng);
        }
        let bsn = sst(C[1160], C[1161], vn(q[0] * C[1162] + 5.0, q[1] * C[1163] + 11.0, q[2] * C[1164], seed));
        let hgl = sst(C[1165], C[1166], vn(q[0] * C[1167] + 17.0, q[1] * C[1168], q[2] * C[1169] + 6.0, seed));
        h += (C[1170] * msf * hgl - C[1171] * bsn * (1.0 - C[1172] * core)) * sst(C[1173], C[1174], core);
        h += C[1175] * msf * sst(C[1176], C[1177], st) * sst(C[1178], C[1179], core);
    }
    if crust > C[1180] {
        h = h.max(C[1181] + C[1182] * sst(C[1183], C[1184], crust));
    }
    let s = ((if cv > 0.0 { 1.0 } else { -1.0 }) * m * g).max(rng * C[1185]);
    let _ = mt;
    let mut o = tec_out(&t);
    o[18] = h; o[19] = s; o[20] = b(ac2); o[21] = shore; o[22] = core; o[23] = detail;
    o[24] = w.pl[t.i] as f64;
    o
}

// ---- exports ----
pub(crate) static mut FW: Option<FieldWorld> = None;
pub(crate) fn fw() -> &'static mut FieldWorld {
    unsafe { (*std::ptr::addr_of_mut!(FW)).get_or_insert_with(FieldWorld::new) }
}
pub(crate) unsafe fn take<T: Copy>(p: usize, n: usize) -> Vec<T> {
    std::slice::from_raw_parts(p as *const T, n).to_vec()
}

// id: 0 grid_off(u32) 1 grid_idx(u32) 2 rp(f64) 3 pl(i32) 4 src(i32) 5 dd(f64) 6 cv(f64)
//     7 sh(f64) 8 op(i32) 9 crust(f64) 10 crust_margin(f64) 11 other(i32) 12 stress(f64)
//     13 crust_cell(f64) 14 crust_core(f64)
#[no_mangle] pub extern "C" fn hp_fw_set(id: u32, p: usize, n: usize) {
    let w = fw();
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
#[no_mangle] pub extern "C" fn hp_fw_nplate(n: usize) { fw().np = n; }

// batch: old 10-value layout [h, s, c, shore, core, i, pl, d, cv, detail]


#[inline] pub(crate) unsafe fn opt_q(q: *const f64) -> Option<[f64; 3]> {
    if q.is_null() { None } else { Some([*q, *q.add(1), *q.add(2)]) }
}

// full results, 26 slots (see tec_out). q may be null -> wp(p) is computed in Rust.
#[no_mangle] pub extern "C" fn hp_tec_point(p: *const f64, q: *const f64, seed: u32, out: *mut f64) {
    let w = fw();
    unsafe {
        let pv = [*p, *p.add(1), *p.add(2)];
        let t = tec(w, pv, seed, opt_q(q));
        let o = tec_out(&t);
        for j in 0..26 { *out.add(j) = o[j]; }
    }
}
#[no_mangle] pub extern "C" fn hp_field_point(p: *const f64, q: *const f64, seed: u32, msf: f64, rift_d: f64, rift_w: f64, out: *mut f64) {
    let w = fw();
    unsafe {
        let pv = [*p, *p.add(1), *p.add(2)];
        let r = field(w, pv, seed, msf, rift_d, rift_w, opt_q(q));
        for j in 0..26 { *out.add(j) = r[j]; }
    }
}

// batch over many points: writes 26 values per point (same slots as hp_field_point)


// batch over many points: writes 26 tec slots per point (same layout as hp_tec_point)
pub(crate) extern "C" fn hp_tec_many(pts: *const f64, n: usize, out: *mut f64, seed: u32) {
    let w = fw();
    unsafe {
        for k in 0..n {
            let p = [*pts.add(3 * k), *pts.add(3 * k + 1), *pts.add(3 * k + 2)];
            let t = tec(w, p, seed, None);
            let o = tec_out(&t);
            for j in 0..26 { *out.add(26 * k + j) = o[j]; }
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

#[inline] pub(crate) fn norm3(p: [f64; 3]) -> [f64; 3] {
    let l = v8_hypot3(p[0], p[1], p[2]);
    [p[0] / l, p[1] / l, p[2] / l]
}

// rp: 3 per region; nb_off/nb_adj: CSR neighbour lists; pl: region -> plate;
// pa_c: plate is continental; crust_cells = CRUST_CELLS; seed = map seed (R = mulberry(seed+1))
pub(crate) fn crust_stage1(n: usize, rp: &[f64], nb_off: &[u32], nb_adj: &[u32], pl: &[i32],
                    pa_c: &[bool], crust_cells: usize, seed: u32) -> CrustPart {
    let _ = seed;
    let mut rng = Mulberry(0, true);
    let mut elig_flag = vec![false; n];
    let mut eligible: Vec<u32> = vec![];
    for i in 0..n {
        if pa_c[pl[i] as usize] { eligible.push(i as u32); elig_flag[i] = true; }
    }
    if eligible.is_empty() {
        return CrustPart { rng_state: rng.0, region_count: 0, owner: vec![-1; n], region_plate: vec![], seed_ids: vec![], eligible };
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
    for &pid in &plate_ids { plate_center[pid] = norm3(plate_center[pid]); }

    // first seed on each continental plate: the tile nearest the plate centre
    for &pid in &plate_ids {
        if seed_count >= region_count { break; }
        let center = plate_center[pid];
        let mut best: i64 = -1;
        let mut best_dot = f64::NEG_INFINITY;
        for &u in &plate_tiles[pid] {
            let dot = rp[3 * u] * center[0] + rp[3 * u + 1] * center[1] + rp[3 * u + 2] * center[2];
            if dot > best_dot { best_dot = dot; best = u as i64; }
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
        if candidates.is_empty() { region_count = seed_count; break; }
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
    for c in 0..rc { owner[seed_ids[c] as usize] = c as i32; }
    for c in 0..rc {
        let u = seed_ids[c] as usize;
        for k in nb_off[u] as usize..nb_off[u + 1] as usize {
            let v = nb_adj[k] as usize;
            if elig_flag[v] && pl[v] == region_plate[c] && owner[v] < 0 { frontiers[c].push(v); }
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
                if owner[cand] < 0 { pick = cand as i64; break; }
            }
            if pick < 0 { c += 1; continue; }
            let pk = pick as usize;
            owner[pk] = c as i32;
            remaining -= 1;
            progressed = true;
            for k in nb_off[pk] as usize..nb_off[pk + 1] as usize {
                let v = nb_adj[k] as usize;
                if elig_flag[v] && pl[v] == region_plate[c] && owner[v] < 0 { frontiers[c].push(v); }
            }
            c += 1;
        }
        if !progressed { break; }
    }

    // defensive completion, still inside the same plate
    while remaining > 0 {
        let pending: Vec<usize> = eligible.iter().map(|&u| u as usize).filter(|&u| owner[u] < 0).collect();
        if pending.is_empty() { break; }
        let mut changed = false;
        for &u in &pending {
            let mut opts: Vec<i32> = vec![];
            for k in nb_off[u] as usize..nb_off[u + 1] as usize {
                let v = nb_adj[k] as usize;
                if elig_flag[v] && pl[v] == pl[u] && owner[v] >= 0 { opts.push(owner[v]); }
            }
            if !opts.is_empty() {
                let idx = (rng.next() * opts.len() as f64) as usize;
                owner[u] = opts[idx];
                remaining -= 1;
                changed = true;
            }
        }
        if !changed { break; }
    }

    CrustPart { rng_state: rng.0, region_count: rc, owner, region_plate, seed_ids, eligible }
}

