use crate::core_defs::{fd_cos, fd_exp, fd_sin, fw, hf, v8_hypot3, Mulberry, C};
use crate::grid::vn;
use crate::terrain_field::{crust_stage1, fbm_split3, field, gs, norm3, tec, wp};
use std::collections::BTreeMap;
// ===== makeCrustMap port, chunk A: adjacency, centres, edge/seam/active classification, cdist, spacing, cdijk =====
// JS Float32Array storage (convSum, dist) is emulated by rounding to f32 at each store.
// JS for-in over integer keys is ascending, so adjacency uses BTreeMap (ascending).
// Math.acos is f64::acos here; V8's fdlibm acos is NOT ported yet (possible last-bit differences).

// JS heap(): binary min-heap on f64 priorities, i32 ids; pop returns the id
pub struct Heap {
    pub(crate) p: Vec<f64>,
    pub(crate) id: Vec<i32>,
    pub(crate) n: usize,
}
impl Heap {
    pub fn new() -> Self {
        Heap { p: vec![0.0; 1 << 16], id: vec![0; 1 << 16], n: 0 }
    }
    pub fn push(&mut self, p: f64, id: i32) {
        if self.n == self.p.len() {
            let m = self.n * 2;
            self.p.resize(m, 0.0);
            self.id.resize(m, 0);
        }
        let mut i = self.n;
        self.n += 1;
        while i > 0 {
            let q = (i - 1) >> 1;
            if self.p[q] <= p {
                break;
            }
            self.p[i] = self.p[q];
            self.id[i] = self.id[q];
            i = q;
        }
        self.p[i] = p;
        self.id[i] = id;
    }
    pub fn pop(&mut self) -> i32 {
        let top = self.id[0];
        self.n -= 1;
        if self.n > 0 {
            let p = self.p[self.n];
            let id = self.id[self.n];
            let mut i = 0usize;
            loop {
                let mut c = 2 * i + 1;
                if c >= self.n {
                    break;
                }
                if c + 1 < self.n && self.p[c + 1] < self.p[c] {
                    c += 1;
                }
                if p <= self.p[c] {
                    break;
                }
                self.p[i] = self.p[c];
                self.id[i] = self.id[c];
                i = c;
            }
            self.p[i] = p;
            self.id[i] = id;
        }
        top
    }
}

// JS cdist(a,b): angular distance between two region centres
#[inline]
pub fn cdist(centers: &[[f64; 3]], a: usize, b: usize) -> f64 {
    let d1 = centers[a][0] * centers[b][0] + centers[a][1] * centers[b][1] + centers[a][2] * centers[b][2];
    d1.max(-1.0).min(1.0).acos()
}

// JS cdijk(srcs, speed, own). use_own=false means speed/own are null in JS.
pub(crate) fn cdijk(
    rc: usize,
    adj: &[Vec<(usize, u32)>],
    centers: &[[f64; 3]],
    srcs: &[usize],
    speed: &[f64],
    own: &mut [i32],
    use_own: bool,
) -> Vec<f64> {
    let mut dist = vec![f64::INFINITY; rc];
    let mut done = vec![0u8; rc];
    let mut h = Heap::new();
    for s1 in 0..srcs.len() {
        dist[srcs[s1]] = 0.0;
        if use_own {
            own[srcs[s1]] = s1 as i32;
        }
        h.push(0.0, srcs[s1] as i32);
    }
    while h.n > 0 {
        let x = h.pop() as usize;
        if done[x] != 0 {
            continue;
        }
        done[x] = 1;
        let sp = if use_own { speed[own[x] as usize] } else { 1.0 };
        for &(y, _) in &adj[x] {
            if done[y] != 0 {
                continue;
            }
            let nd2 = dist[x] + cdist(centers, x, y) / sp;
            if nd2 < dist[y] {
                dist[y] = nd2 as f32 as f64;
                if use_own {
                    own[y] = own[x];
                }
                h.push(nd2, y as i32);
            }
        }
    }
    dist
}

pub struct ChunkA {
    pub areas: Vec<i32>,
    pub centers: Vec<[f64; 3]>,
    pub adj: Vec<Vec<(usize, u32)>>,
    pub edge_touch: Vec<u8>,
    pub seam_touch: Vec<u8>,
    pub active_cell: Vec<u8>,
    pub spacing: f64,
}

// pa_w: 3 per plate (w axis), pa_s: speed per plate, both from JS pa[]
pub(crate) fn crust_chunk_a(
    n: usize,
    rp: &[f64],
    nb_off: &[u32],
    nb_adj: &[u32],
    pl: &[i32],
    pa_w: &[[f64; 3]],
    pa_s: &[f64],
    elig_flag: &[bool],
    eligible: &[u32],
    owner: &[i32],
    rc: usize,
    conv_thr: f64,
    spacing_min: f64,
) -> ChunkA {
    let _ = n;
    let mut areas = vec![0i32; rc];
    let mut sx = vec![0f64; rc];
    let mut sy = vec![0f64; rc];
    let mut sz = vec![0f64; rc];
    let mut maps: Vec<BTreeMap<usize, u32>> = vec![BTreeMap::new(); rc];
    for &uu in eligible {
        let u = uu as usize;
        if owner[u] < 0 {
            continue;
        }
        let c = owner[u] as usize;
        areas[c] += 1;
        sx[c] += rp[3 * u];
        sy[c] += rp[3 * u + 1];
        sz[c] += rp[3 * u + 2];
        for k in nb_off[u] as usize..nb_off[u + 1] as usize {
            let j = nb_adj[k] as usize;
            if j <= u || !elig_flag[j] {
                continue;
            }
            let d = owner[j];
            if d < 0 || d as usize == c {
                continue;
            }
            let d = d as usize;
            *maps[c].entry(d).or_insert(0) += 1;
            *maps[d].entry(c).or_insert(0) += 1;
        }
    }
    let centers: Vec<[f64; 3]> = (0..rc).map(|c| norm3([sx[c], sy[c], sz[c]])).collect();
    let adj: Vec<Vec<(usize, u32)>> = maps.iter().map(|m| m.iter().map(|(&id, &e)| (id, e)).collect()).collect();

    // velocity of a region from its plate's rotation axis w and speed s
    let vel_of = |t: usize| -> [f64; 3] {
        let w = pa_w[pl[t] as usize];
        let sp = pa_s[pl[t] as usize];
        let p = [rp[3 * t], rp[3 * t + 1], rp[3 * t + 2]];
        [(w[1] * p[2] - w[2] * p[1]) * sp, (w[2] * p[0] - w[0] * p[2]) * sp, (w[0] * p[1] - w[1] * p[0]) * sp]
    };

    let mut conv_sum = vec![0f64; rc]; // f32 storage
    let mut conv_n = vec![0i32; rc];
    let mut edge_touch = vec![0u8; rc];
    let mut seam_touch = vec![0u8; rc];
    for &uu in eligible {
        let u = uu as usize;
        if owner[u] < 0 {
            continue;
        }
        let c = owner[u] as usize;
        for k in nb_off[u] as usize..nb_off[u + 1] as usize {
            let v = nb_adj[k] as usize;
            if !elig_flag[v] {
                edge_touch[c] = 1;
                let dv = norm3([rp[3 * v] - rp[3 * u], rp[3 * v + 1] - rp[3 * u + 1], rp[3 * v + 2] - rp[3 * u + 2]]);
                let va = vel_of(u);
                let vb = vel_of(v);
                let x = (va[0] - vb[0]) * dv[0] + (va[1] - vb[1]) * dv[1] + (va[2] - vb[2]) * dv[2];
                conv_sum[c] = ((conv_sum[c] + x) as f32) as f64;
                conv_n[c] += 1;
            } else if pl[v] != pl[u] {
                seam_touch[c] = 1;
            }
        }
    }
    let active_cell: Vec<u8> =
        (0..rc).map(|c| if conv_n[c] > 0 && conv_sum[c] / conv_n[c] as f64 > conv_thr { 1 } else { 0 }).collect();

    // mean neighbour spacing = unit of every distance
    let mut spacing = 0.0f64;
    let mut sp_n = 0i64;
    for c in 0..rc {
        for &(id, _) in &adj[c] {
            spacing += cdist(&centers, c, id);
            sp_n += 1;
        }
    }
    spacing = spacing_min.max(spacing / (1i64.max(sp_n) as f64));

    ChunkA { areas, centers, adj, edge_touch, seam_touch, active_cell, spacing }
}

#[inline]
pub fn norm3_pub(p: [f64; 3]) -> [f64; 3] {
    norm3(p)
}

// ===== makeCrustMap port, chunk B: cores, shares, scoring, quotas, fill, speck removal, enclosed-sea fill, margin =====
// Continues the same mulberry stream as stage 1 (rng state is handed over in CrustPart.rng_state).
// Float32Array stores are emulated with f32r(). Math.exp -> fd_exp, Math.acos -> f64::acos (not fdlibm yet),
// Math.pow -> powf (not fdlibm yet), Math.hypot -> v8_hypot3.
pub struct MtParams {
    pub core_mul: f64,
    pub pure: f64,
    pub plate_w: f64,
    pub alpha: f64,
    pub jit: f64,
    pub seam_pen: f64,
    pub seam_r: f64,
    pub terr_pen: f64,
    pub terr_r: f64,
    pub act_b: f64,
    pub edge_w: f64,
    pub noise: f64,
}

pub struct ChunkB {
    pub value: Vec<u8>,
    pub cell: Vec<i32>,
    pub core: Vec<u8>,
    pub margin: Vec<f64>,
    pub cores: usize,
    pub regions: usize,
    pub coverage: f64,
}

#[inline]
pub(crate) fn f32r(x: f64) -> f64 {
    (x as f32) as f64
}

#[inline]
pub(crate) fn vel_of(rp: &[f64], pl: &[i32], pa_w: &[[f64; 3]], pa_s: &[f64], t: usize) -> [f64; 3] {
    let w = pa_w[pl[t] as usize];
    let sp = pa_s[pl[t] as usize];
    let p = [rp[3 * t], rp[3 * t + 1], rp[3 * t + 2]];
    [(w[1] * p[2] - w[2] * p[1]) * sp, (w[2] * p[0] - w[0] * p[2]) * sp, (w[0] * p[1] - w[1] * p[0]) * sp]
}

pub(crate) fn crust_chunk_b(
    n: usize,
    rp: &[f64],
    nb_off: &[u32],
    nb_adj: &[u32],
    pl: &[i32],
    pa_c: &[bool],
    pa_w: &[[f64; 3]],
    pa_s: &[f64],
    elig_flag: &[bool],
    eligible: &[u32],
    owner: &[i32],
    a: &ChunkA,
    rc: usize,
    region_plate: &[i32],
    seed_ids: &[i32],
    rng: &mut Mulberry,
    mt: &MtParams,
    crust_cores: f64,
    crust_shape: f64,
    coverage: f64,
    vnf: &dyn Fn(f64, f64, f64) -> f64,
) -> ChunkB {
    let np = pa_c.len();
    let areas = &a.areas;
    let centers = &a.centers;
    let adj = &a.adj;
    let edge_touch = &a.edge_touch;
    let seam_touch = &a.seam_touch;
    let active_cell = &a.active_cell;
    let spacing = a.spacing;
    let empty = ChunkB {
        value: vec![0; n],
        cell: vec![-1; n],
        core: vec![0; n],
        margin: vec![-1.0; n],
        cores: 0,
        regions: rc,
        coverage: 0.0,
    };

    // plate lists
    let plate_ids_c: Vec<usize> = (0..np).filter(|&i| pa_c[i]).collect();
    let mut plate_tiles: Vec<Vec<usize>> = vec![vec![]; np];
    for &u in eligible {
        let u = u as usize;
        plate_tiles[pl[u] as usize].push(u);
    }
    let mut plate_regions: Vec<Vec<usize>> = vec![vec![]; np];
    for c in 0..rc {
        if region_plate[c] >= 0 {
            plate_regions[region_plate[c] as usize].push(c);
        }
    }

    // candidate cores: regions not touching an oceanic plate (fallback: all)
    let mut cand: Vec<usize> = vec![];
    for c in 0..rc {
        if region_plate[c] >= 0 && edge_touch[c] == 0 {
            cand.push(c);
        }
    }
    if cand.is_empty() {
        for c in 0..rc {
            if region_plate[c] >= 0 {
                cand.push(c);
            }
        }
    }
    let n_core = (1i64).max(((crust_cores * mt.core_mul) + 0.5).floor() as i64) as usize;

    // per-plate bias; largest continental plate
    let mut dom_plate: i64 = -1;
    let mut dom_area: i64 = -1;
    let mut pbias = vec![0f64; np];
    for &pp in &plate_ids_c {
        if !plate_regions[pp].is_empty() && plate_tiles[pp].len() as i64 > dom_area {
            dom_area = plate_tiles[pp].len() as i64;
            dom_plate = pp as i64;
        }
        let sgn = if rng.next() < mt.pure { 1.0 } else { -1.0 };
        pbias[pp] = f32r(sgn * mt.plate_w);
    }
    if dom_plate < 0 || plate_regions[dom_plate as usize].is_empty() {
        return empty;
    }
    let mut chosen: Vec<usize> = vec![plate_regions[dom_plate as usize][0]];
    let mut seam_b: i64 = -1;

    // start the largest continent on the most convergent seam
    {
        let mut entries: Vec<(usize, usize, f64, f64)> = vec![]; // (a, b, n, s) in insertion order
        let mut index: std::collections::HashMap<(usize, usize), usize> = std::collections::HashMap::new();
        for &uu in eligible {
            let u = uu as usize;
            if owner[u] < 0 {
                continue;
            }
            let c = owner[u] as usize;
            for k in nb_off[u] as usize..nb_off[u + 1] as usize {
                let v = nb_adj[k] as usize;
                let d9 = owner[v];
                if !elig_flag[v] || d9 < 0 || pl[v] == pl[u] || d9 as usize == c {
                    continue;
                }
                let d9 = d9 as usize;
                let dn = norm3([rp[3 * v] - rp[3 * u], rp[3 * v + 1] - rp[3 * u + 1], rp[3 * v + 2] - rp[3 * u + 2]]);
                let va9 = vel_of(rp, pl, pa_w, pa_s, u);
                let vb9 = vel_of(rp, pl, pa_w, pa_s, v);
                let idx = match index.get(&(c, d9)) {
                    Some(&i) => i,
                    None => {
                        entries.push((c, d9, 0.0, 0.0));
                        index.insert((c, d9), entries.len() - 1);
                        entries.len() - 1
                    }
                };
                entries[idx].2 += 1.0;
                entries[idx].3 += (va9[0] - vb9[0]) * dn[0] + (va9[1] - vb9[1]) * dn[1] + (va9[2] - vb9[2]) * dn[2];
            }
        }
        let mut best9: Option<(usize, usize, f64)> = None;
        for &(ea, eb, nn, ss) in &entries {
            let sc9 = ss / nn * nn.sqrt()
                - (if edge_touch[ea] != 0 { 0.5 } else { 0.0 })
                - (if edge_touch[eb] != 0 { 0.5 } else { 0.0 });
            match best9 {
                None => best9 = Some((ea, eb, sc9)),
                Some((_, _, bs)) if sc9 > bs => best9 = Some((ea, eb, sc9)),
                _ => {}
            }
        }
        if let Some((ba, bb, _)) = best9 {
            chosen = vec![ba];
            seam_b = bb as i64;
        }
    }

    // further cores: farthest-first among candidates, with a random jitter draw each
    while chosen.len() < n_core && chosen.len() < cand.len() {
        let mut pick3: i64 = -1;
        let mut pd3 = -1.0f64;
        for i in 0..cand.len() {
            if chosen.contains(&cand[i]) {
                continue;
            }
            let mut mn = f64::INFINITY;
            for cq in 0..chosen.len() {
                let d3 = cdist(centers, cand[i], chosen[cq]);
                if d3 < mn {
                    mn = d3;
                }
            }
            mn *= C[1295] + C[1296] * rng.next();
            if mn > pd3 {
                pd3 = mn;
                pick3 = cand[i] as i64;
            }
        }
        if pick3 < 0 {
            break;
        }
        chosen.push(pick3 as usize);
    }

    let mut is_core = vec![0u8; rc];
    let mut core_cells: Vec<usize> = vec![];
    let mut core_speed: Vec<f64> = vec![];
    let mut core_share: Vec<f64> = vec![];
    for ci in 0..chosen.len() {
        core_cells.push(chosen[ci]);
        is_core[chosen[ci]] = 1;
        let shr = ((ci + 1) as f64).powf(-mt.alpha) * (1.0 - mt.jit + 2.0 * mt.jit * rng.next());
        core_share.push(shr);
        core_speed.push(shr.sqrt());
    }
    if seam_b >= 0 {
        is_core[seam_b as usize] = 1;
        let mx = core_share.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
        core_share[0] = mx * 1.2;
        core_speed[0] = core_share[0].sqrt();
    }

    // distance from the cores (owner = nearest core)
    let mut own_core = vec![-1i32; rc];
    let mut acost = cdijk(rc, adj, centers, &core_cells, &core_speed, &mut own_core, true);
    if seam_b >= 0 {
        own_core[seam_b as usize] = 0;
        acost[seam_b as usize] = 0.0;
    }

    // sources for the auxiliary distance fields
    let mut e_src: Vec<usize> = vec![];
    let mut a_src: Vec<usize> = vec![];
    let mut s_src: Vec<usize> = vec![];
    let mut t_src: Vec<usize> = vec![];
    for c in 0..rc {
        if edge_touch[c] != 0 && active_cell[c] == 0 {
            e_src.push(c);
        }
        if active_cell[c] != 0 {
            a_src.push(c);
        }
        if seam_touch[c] != 0 {
            s_src.push(c);
        }
        for &(id, _) in &adj[c] {
            if own_core[id] != own_core[c] {
                t_src.push(c);
                break;
            }
        }
    }
    let d_e = if !e_src.is_empty() { Some(cdijk(rc, adj, centers, &e_src, &[], &mut [], false)) } else { None };
    let d_a = if !a_src.is_empty() { Some(cdijk(rc, adj, centers, &a_src, &[], &mut [], false)) } else { None };
    let d_s = if mt.seam_pen > 0.0 && !s_src.is_empty() {
        Some(cdijk(rc, adj, centers, &s_src, &[], &mut [], false))
    } else {
        None
    };
    let d_t = if mt.terr_pen > 0.0 && !t_src.is_empty() {
        Some(cdijk(rc, adj, centers, &t_src, &[], &mut [], false))
    } else {
        None
    };

    // scale of the distance field
    let mut as_: Vec<f64> = (0..rc).filter(|&c| acost[c].is_finite()).map(|c| acost[c]).collect();
    as_.sort_by(|x, y| x.partial_cmp(y).unwrap_or(std::cmp::Ordering::Equal));
    let a_scale = C[1297].max(if as_.is_empty() {
        1.0
    } else {
        as_[(as_.len() - 1).min(((as_.len() as f64) * C[1298]).floor() as usize)]
    });

    // shape: pull towards the core vs noise
    let aw = if crust_shape <= 50.0 {
        C[1300] - C[1301] * crust_shape / 50.0
    } else {
        1.0 - C[1302] * (crust_shape - 50.0) / 50.0
    };
    let irr = crust_shape / 50.0;
    let axis: Vec<[f64; 3]> = core_cells
        .iter()
        .map(|_| {
            let a0 = rng.next() - 0.5;
            let a1 = rng.next() - 0.5;
            let a2 = rng.next() - 0.5;
            norm3([a0, a1, a2])
        })
        .collect();
    let strs: Vec<f64> = core_cells.iter().map(|_| 1.0 + irr * (0.5 + 0.7 * rng.next())).collect();

    // stretch the distance field along each core's axis
    for c in 0..rc {
        let o1 = own_core[c];
        if o1 < 0 || !acost[c].is_finite() {
            continue;
        }
        let o1 = o1 as usize;
        let a1 = centers[core_cells[o1]];
        let b1 = centers[c];
        let dv = [b1[0] - a1[0], b1[1] - a1[1], b1[2] - a1[2]];
        let l1h = v8_hypot3(dv[0], dv[1], dv[2]);
        let l1 = if l1h == 0.0 || l1h.is_nan() { 1.0 } else { l1h };
        let cs = (dv[0] * axis[o1][0] + dv[1] * axis[o1][1] + dv[2] * axis[o1][2]) / l1;
        let e1 = strs[o1];
        let f = (cs * cs / (e1 * e1) + (1.0 - cs * cs) * e1 * e1).sqrt()
            * (0.4f64).max(1.0 + irr * (rng.next() - 0.5) * 0.8);
        acost[c] = f32r(acost[c] * f);
    }

    // score per region
    let shape_fac = if crust_shape <= 50.0 { crust_shape / 50.0 } else { 1.0 + (crust_shape - 50.0) / 50.0 * 3.0 };
    let mut sc = vec![f32r(-C[1299]); rc];
    for c in 0..rc {
        if region_plate[c] < 0 {
            continue;
        }
        let q0 = centers[c];
        let e0 = match &d_e {
            Some(d) if d[c].is_finite() => 1.0 - fd_exp(-d[c] / (C[1303] * spacing)),
            _ => 1.0,
        };
        let nz = C[1304] * (vnf(q0[0] * C[1305] + 11.0, q0[1] * C[1306], q0[2] * C[1307] + 5.0) - C[1308])
            + C[1309] * (vnf(q0[0] * C[1310] + 3.0, q0[1] * C[1311] + 9.0, q0[2] * C[1312]) - C[1313]);
        let a_term = if acost[c].is_finite() { acost[c] / a_scale } else { 3.0 };
        let da_term = match &d_a {
            Some(d) if d[c].is_finite() => fd_exp(-d[c] / (C[1314] * spacing)),
            _ => 0.0,
        };
        let ds_term = match &d_s {
            Some(d) if own_core[c] != 0 && d[c].is_finite() => mt.seam_pen * fd_exp(-d[c] / (mt.seam_r * spacing)),
            _ => 0.0,
        };
        let dt_term = match &d_t {
            Some(d) if d[c].is_finite() => mt.terr_pen * fd_exp(-d[c] / (mt.terr_r * spacing)),
            _ => 0.0,
        };
        let v = -aw * a_term
            + mt.edge_w * e0
            + mt.act_b * da_term
            + mt.noise * shape_fac * nz
            + pbias[region_plate[c] as usize]
            - ds_term
            - dt_term;
        sc[c] = f32r(v);
        if is_core[c] != 0 {
            sc[c] = f32r(C[1315]);
        }
    }

    // quotas per continent (share of the crust), redistributed when a territory is too small
    let t_total = (((coverage * n as f64) + 0.5).floor()).min(((eligible.len() as f64) * C[1316]).floor());
    let nc = core_cells.len();
    let mut terr: Vec<Vec<usize>> = vec![vec![]; nc];
    let mut cap = vec![0f64; nc];
    let mut quota = vec![0f64; nc];
    let mut sh_sum = 0f64;
    for ci in 0..nc {
        sh_sum += core_share[ci];
    }
    for c in 0..rc {
        if region_plate[c] >= 0 && own_core[c] >= 0 {
            let oc = own_core[c] as usize;
            terr[oc].push(c);
            cap[oc] += areas[c] as f64;
        }
    }
    for ci in 0..nc {
        quota[ci] = t_total * core_share[ci] / sh_sum;
    }
    for _it in 0..6 {
        let mut spare = 0.0f64;
        let mut w_open = 0.0f64;
        for ci in 0..nc {
            if quota[ci] > cap[ci] * C[1317] {
                spare += quota[ci] - cap[ci] * C[1318];
                quota[ci] = cap[ci] * C[1319];
            } else {
                w_open += core_share[ci];
            }
        }
        if spare < 1.0 || w_open <= 0.0 {
            break;
        }
        for ci in 0..nc {
            if quota[ci] < cap[ci] * C[1320] {
                quota[ci] += spare * core_share[ci] / w_open;
            }
        }
    }

    // fill continents in turns (the one furthest below its quota), refusing cells that touch another continent
    let mut ord_l: Vec<Vec<usize>> = vec![];
    for ci in 0..nc {
        let mut o2 = terr[ci].clone();
        o2.sort_by(|&p1, &p2| {
            let d = sc[p2] - sc[p1];
            d.partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal)
        });
        ord_l.push(o2);
    }
    let mut ptr = vec![0usize; nc];
    let mut acc_a = vec![0f64; nc];
    let mut selected = vec![-1i32; rc];
    loop {
        let mut bc2: i64 = -1;
        let mut bf = f64::INFINITY;
        for ci in 0..nc {
            if ptr[ci] >= ord_l[ci].len() || acc_a[ci] >= quota[ci] {
                continue;
            }
            let fr = acc_a[ci] / quota[ci].max(1.0);
            if fr < bf {
                bf = fr;
                bc2 = ci as i64;
            }
        }
        if bc2 < 0 {
            break;
        }
        let b = bc2 as usize;
        let c = ord_l[b][ptr[b]];
        ptr[b] += 1;
        if is_core[c] == 0 && acc_a[b] + areas[c] as f64 * C[1321] > quota[b] {
            continue;
        }
        let mut clash = false;
        for &(id, _) in &adj[c] {
            let pc2 = selected[id];
            if pc2 >= 0 && pc2 as i64 != bc2 {
                clash = true;
                break;
            }
        }
        if clash && is_core[c] == 0 {
            continue;
        }
        selected[c] = bc2 as i32;
        acc_a[b] += areas[c] as f64;
    }

    // drop core-less specks
    let mut seen_c = vec![-1i64; rc];
    for c in 0..rc {
        if selected[c] < 0 || seen_c[c] >= 0 {
            continue;
        }
        let mut stk = vec![c];
        seen_c[c] = c as i64;
        let mut mem: Vec<usize> = vec![];
        let mut has_core = false;
        let mut m_area = 0f64;
        while let Some(x) = stk.pop() {
            mem.push(x);
            m_area += areas[x] as f64;
            if is_core[x] != 0 {
                has_core = true;
            }
            for &(y, _) in &adj[x] {
                if selected[y] >= 0 && seen_c[y] < 0 {
                    seen_c[y] = c as i64;
                    stk.push(y);
                }
            }
        }
        if !has_core && m_area < (4.0f64).max(C[1322] * n as f64) {
            for &m in &mem {
                selected[m] = -1;
            }
        }
    }

    // fill enclosed gaps that touch only one continent (inland seas); straits between continents stay sea
    let mut seen_h = vec![0u8; rc];
    for c in 0..rc {
        if selected[c] >= 0 || seen_h[c] != 0 || region_plate[c] < 0 {
            continue;
        }
        let mut stk = vec![c];
        seen_h[c] = 1;
        let mut mem: Vec<usize> = vec![];
        let mut open = false;
        let mut owners: std::collections::HashSet<i32> = std::collections::HashSet::new();
        let mut n_own = 0usize;
        let mut own_id: i32 = -1;
        while let Some(x) = stk.pop() {
            mem.push(x);
            if edge_touch[x] != 0 {
                open = true;
            }
            for &(y, _) in &adj[x] {
                if selected[y] < 0 {
                    if seen_h[y] == 0 {
                        seen_h[y] = 1;
                        stk.push(y);
                    }
                } else if !owners.contains(&selected[y]) {
                    owners.insert(selected[y]);
                    n_own += 1;
                    own_id = selected[y];
                }
            }
        }
        if !open && n_own == 1 {
            for &m in &mem {
                selected[m] = own_id;
            }
        }
    }

    // per-tile outputs
    let mut is_crust = vec![0u8; n];
    let mut cell_view = vec![-1i32; n];
    let mut core_view = vec![0u8; n];
    let mut crust_count = 0usize;
    for &uu in eligible {
        let u = uu as usize;
        if owner[u] < 0 {
            continue;
        }
        let c = owner[u] as usize;
        if selected[c] >= 0 {
            is_crust[u] = 1;
            cell_view[u] = c as i32;
            crust_count += 1;
            if is_core[c] != 0 && u as i32 == seed_ids[c] {
                core_view[u] = 1;
            }
        }
    }

    // signed distance to the crust edge, inside the continental mask
    let mut edge_dist = vec![f64::INFINITY; n];
    let mut edge_done = vec![0u8; n];
    let mut scl_t = vec![f32r(C[1323]); n];
    let mut eh = Heap::new();
    for &uu in eligible {
        let u = uu as usize;
        let mut boundary = false;
        for k in nb_off[u] as usize..nb_off[u + 1] as usize {
            let v = nb_adj[k] as usize;
            if !elig_flag[v] || is_crust[u] != is_crust[v] {
                boundary = true;
                break;
            }
        }
        if boundary {
            edge_dist[u] = 0.0;
            eh.push(0.0, u as i32);
            let mut on_plate = false;
            for k in nb_off[u] as usize..nb_off[u + 1] as usize {
                if !elig_flag[nb_adj[k] as usize] {
                    on_plate = true;
                }
            }
            scl_t[u] = if on_plate && owner[u] >= 0 && active_cell[owner[u] as usize] != 0 {
                f32r(C[1324])
            } else {
                f32r(C[1325])
            };
        }
    }
    while eh.n > 0 {
        let u = eh.pop() as usize;
        if edge_done[u] != 0 {
            continue;
        }
        edge_done[u] = 1;
        for k in nb_off[u] as usize..nb_off[u + 1] as usize {
            let v = nb_adj[k] as usize;
            if !elig_flag[v] || edge_done[v] != 0 || is_crust[v] != is_crust[u] {
                continue;
            }
            let dot = rp[3 * u] * rp[3 * v] + rp[3 * u + 1] * rp[3 * v + 1] + rp[3 * u + 2] * rp[3 * v + 2];
            let edge = dot.max(-1.0).min(1.0).acos();
            let nd = edge_dist[u] + edge;
            if nd < edge_dist[v] {
                edge_dist[v] = f32r(nd);
                scl_t[v] = scl_t[u];
                eh.push(nd, v as i32);
            }
        }
    }
    let mut margin = vec![0f64; n];
    for i in 0..n {
        if !elig_flag[i] {
            margin[i] = -1.0;
            continue;
        }
        let sd = if edge_dist[i].is_finite() { (edge_dist[i] / scl_t[i]).min(1.0) } else { 1.0 };
        let sign = if is_crust[i] != 0 { 1.0 } else { -1.0 };
        margin[i] = f32r(sign * sd);
    }

    ChunkB {
        value: is_crust,
        cell: cell_view,
        core: core_view,
        margin,
        cores: nc,
        regions: rc,
        coverage: crust_count as f64 / n as f64,
    }
}

// ===== makeCrustMap 연결: 입력/출력은 f64 버퍼 =====
pub(crate) static CR_OUT: std::sync::Mutex<Vec<f64>> = std::sync::Mutex::new(Vec::new());
// d = rp[3n], pa(w.x,w.y,w.z,speed,cont)[5np], mt[12], crust_cells, cores, shape, coverage, conv_thr, spacing_min
// a = off[n+1], adj[m], pl[n]
pub(crate) extern "C" fn hp_crust_map(
    d: *const f64,
    a: *const i32,
    n: usize,
    m: usize,
    np: usize,
    seed: u32,
) -> *const f64 {
    let d = unsafe { std::slice::from_raw_parts(d, 3 * n + 5 * np + 18) };
    let a = unsafe { std::slice::from_raw_parts(a, 2 * n + 1 + m) };
    let rp = &d[..3 * n];
    let q = &d[3 * n..3 * n + 5 * np];
    let k = &d[3 * n + 5 * np..];
    let off: Vec<u32> = a[..n + 1].iter().map(|&v| v as u32).collect();
    let adj: Vec<u32> = a[n + 1..n + 1 + m].iter().map(|&v| v as u32).collect();
    let pl = &a[n + 1 + m..];
    let pa_w: Vec<[f64; 3]> = (0..np).map(|i| [q[5 * i], q[5 * i + 1], q[5 * i + 2]]).collect();
    let pa_s: Vec<f64> = (0..np).map(|i| q[5 * i + 3]).collect();
    let pa_c: Vec<bool> = (0..np).map(|i| q[5 * i + 4] != 0.0).collect();
    let mt = MtParams {
        core_mul: k[0],
        pure: k[1],
        plate_w: k[2],
        alpha: k[3],
        jit: k[4],
        seam_pen: k[5],
        seam_r: k[6],
        terr_pen: k[7],
        terr_r: k[8],
        act_b: k[9],
        edge_w: k[10],
        noise: k[11],
    };
    let mut p = crust_stage1(n, rp, &off, &adj, pl, &pa_c, k[12] as usize, seed);
    let mut flag = vec![false; n];
    for &u in &p.eligible {
        flag[u as usize] = true;
    }
    let rc = p.region_count;
    let ca = crust_chunk_a(n, rp, &off, &adj, pl, &pa_w, &pa_s, &flag, &p.eligible, &p.owner, rc, k[16], k[17]);
    let mut rng = Mulberry(p.rng_state, true);
    p.rng_state = 0;
    let b = crust_chunk_b(
        n,
        rp,
        &off,
        &adj,
        pl,
        &pa_c,
        &pa_w,
        &pa_s,
        &flag,
        &p.eligible,
        &p.owner,
        &ca,
        rc,
        &p.region_plate,
        &p.seed_ids,
        &mut rng,
        &mt,
        k[13],
        k[14],
        k[15],
        &|x, y, z| vn(x, y, z, seed),
    );
    let mut out = CR_OUT.lock().expect("crust output mutex poisoned");
    out.clear();
    out.extend(b.value.iter().map(|&v| v as f64));
    out.extend(b.cell.iter().map(|&v| v as f64));
    out.extend(b.core.iter().map(|&v| v as f64));
    out.extend_from_slice(&b.margin);
    out.extend_from_slice(&[b.cores as f64, b.regions as f64, b.coverage]);
    out.as_ptr()
}

// ===== volcanoList 포팅. k = __C[951..=1002], d = [volMin,volN,hot,hsLen,hsIsle,hsPeak,hsWander,hsStep,msf,riftD,riftW,level,np]
pub(crate) static VO_OUT: std::sync::Mutex<Vec<f64>> = std::sync::Mutex::new(Vec::new());
pub(crate) extern "C" fn hp_volcano_list(
    k: *const f64,
    d: *const f64,
    cont: *const u8,
    omega: *const f64,
    seed: u32,
) -> usize {
    let k = unsafe { std::slice::from_raw_parts(k, 52) };
    let c = |i: usize| k[i - 951];
    let d = unsafe { std::slice::from_raw_parts(d, 13) };
    let np = d[12] as usize;
    let cont = unsafe { std::slice::from_raw_parts(cont, np) };
    let om = unsafe { std::slice::from_raw_parts(omega, 3 * np) };
    let mut w = fw();
    let mut r = Mulberry::new((seed as u64 * 7919 + 101) as u32);
    let cross =
        |a: [f64; 3], b: [f64; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let km = c(951);
    let mut l: Vec<[f64; 19]> = Vec::new();
    let mut add =
        |l: &mut Vec<[f64; 19]>, r: &mut Mulberry, p: [f64; 3], h: f64, rr: f64, t: i32, o: bool, sep: f64| {
            let e1 = norm3(cross(if p[1].abs() < c(952) { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] }, p));
            let e2 = cross(p, e1);
            let f = [6.28 * r.next(), 6.28 * r.next(), 6.28 * r.next()];
            l.push([
                p[0],
                p[1],
                p[2],
                e1[0],
                e1[1],
                e1[2],
                e2[0],
                e2[1],
                e2[2],
                h,
                rr,
                fd_cos(c(953) * rr),
                f[0],
                f[1],
                f[2],
                t as f64,
                if o { 1.0 } else { 0.0 },
                sep,
                f64::NAN,
            ]);
        };
    let u01 = |i: u32, z: u32| hf((i + 1).wrapping_mul(2654435761) ^ z.wrapping_mul(40503) ^ seed.wrapping_mul(97));
    struct Cand {
        p: [f64; 3],
        m: f64,
        t: i32,
        w: f64,
        u: f64,
    }
    let mut cs: Vec<Cand> = Vec::new();
    for i in 0..20000u32 {
        let y = 1.0 - 2.0 * (i as f64 + c(954)) / 20000.0;
        let q = (1.0 - y * y).sqrt();
        let a = i as f64 * c(955);
        let p = [q * fd_cos(a), y, q * fd_sin(a)];
        let tc = tec(&mut w, p, seed, None);
        let (mut lam, mut t) = (0.0, 0);
        if (tc.kd == 2.0 as _ || tc.kd == 4.0 as _) && tc.cv > c(956) {
            lam = tc.m * gs((tc.d - c(957)) / (c(958) * tc.wn));
            t = 1;
        } else if tc.kd == 5.0 as _ && tc.cv < -c(959) {
            lam = tc.m * gs(tc.d / (c(960) * tc.wn));
            t = 2;
        }
        if lam > d[0] {
            cs.push(Cand { p, m: tc.m, t, w: lam * (c(961) + c(962) * u01(i, 1)), u: u01(i, 2) });
        }
    }
    cs.sort_by(|a, b| b.w.partial_cmp(&a.w).unwrap_or(std::cmp::Ordering::Equal));
    let level = d[11];
    let ks = level / 96.0;
    let q2 = (10.0 * level * level + 2.0) / 92162.0 * d[1];
    let fit = |g: f64| {
        let mut a: Vec<(usize, f64)> = Vec::new();
        'n: for (i, x) in cs.iter().enumerate() {
            let sp =
                (if x.t == 1 { c(963) } else { c(964) }) * (c(965) + c(966) * (c(967) + c(968) * x.u.powf(c(969)))) * g;
            for &(j, s) in &a {
                if dot(cs[j].p, x.p) > fd_cos(sp.max(s)) {
                    continue 'n;
                }
            }
            a.push((i, sp));
        }
        a
    };
    let want = (fit(1.0).len() as f64 * q2 + 0.5).floor() as usize;
    let mut g = 1.0 / q2.sqrt().max(c(970));
    let mut pick = fit(g);
    for _ in 0..6 {
        if pick.len() >= want {
            break;
        }
        g *= c(971);
        pick = fit(g);
    }
    for &(i, sep) in pick.iter().take(want) {
        let x = &cs[i];
        let arc = x.t == 1;
        let size = c(972) + c(973) * x.u.powf(c(974));
        let act = x.m + c(975) * (x.u - c(976));
        let height = (if arc { c(977) } else { c(978) } + if arc { c(979) } else { c(980) } * x.m) * km * size;
        let radius = (if arc { c(981) } else { c(982) }) * size.powf(c(983)) * (c(984) + c(985) * r.next())
            / c(986).max(ks.min(2.0));
        add(&mut l, &mut r, x.p, height, radius, x.t, act < c(987), sep);
    }
    let nh = ((1.0 + (np as f64 / 14.0 + 0.5).floor()) * q2 * d[2] + 0.5).floor();
    let (mut hs, mut tr) = (0.0, 0.0);
    while hs < nh && tr < nh * 1500.0 {
        tr += 1.0;
        let z = 2.0 * r.next() - 1.0;
        let an = 6.2832 * r.next();
        let q = (1.0 - z * z).sqrt();
        let p0 = [q * fd_cos(an), z, q * fd_sin(an)];
        let f = field(&mut w, p0, seed, d[8], d[9], d[10], None);
        let tp = tec(&mut w, p0, seed, None);
        let pp = f[24] as usize;
        if f[20] > 0.0 || cont[pp] != 0 || f[19].abs() >= c(988) || tp.d <= c(989) {
            continue;
        }
        hs += 1.0;
        let wv = [om[3 * pp], om[3 * pp + 1], om[3 * pp + 2]];
        let fx = c(990) + c(991) * r.next();
        let mut cur = p0;
        add(&mut l, &mut r, p0, fx * c(992) * km, c(993), 0, true, 0.0);
        let mut j = 0.0;
        while j < d[3] {
            let isle = j < d[4];
            let hj = fx * 7.0 * km * c(994).max(1.0 - c(995) * j);
            let rad = (c(996) + c(997) * r.next()) * c(998).max(1.0 - c(999) * j);
            add(&mut l, &mut r, cur, hj, rad, if j < 2.0 { 3 } else { 0 }, j > 0.0, 0.0);
            if isle {
                let n = l.len() - 1;
                l[n][18] = d[5] * fx * c(1000).max(1.0 - j / d[4]);
            }
            let t1 = norm3(cross(wv, cur));
            let t2 = norm3(cross(cur, t1));
            let th = (r.next() - c(1001)) * 2.0 * d[6] * std::f64::consts::PI / 180.0;
            let st = d[7] * std::f64::consts::PI / 180.0 * (c(1002) + r.next());
            let mut nx = [0.0; 3];
            for a in 0..3 {
                nx[a] = cur[a] * fd_cos(st) + (t1[a] * fd_cos(th) + t2[a] * fd_sin(th)) * fd_sin(st);
            }
            cur = norm3(nx);
            let fj = field(&mut w, cur, seed, d[8], d[9], d[10], None);
            if fj[24] as usize != pp || fj[20] > 0.0 {
                break;
            }
            j += 1.0;
        }
    }
    let mut out = VO_OUT.lock().expect("volcano output mutex poisoned");
    out.clear();
    for v in &l {
        out.extend_from_slice(v);
    }
    out.push(l.len() as f64);
    l.len()
}

// ===== 누락됐던 batch 커널 재작성: 지형 세부 노이즈, 화산 고도 =====

// flags: 1 오래된 화산, 2 젊은 화산, 4 칼데라
pub(crate) extern "C" fn hp_terrain_volcano_batch(
    pts: *const f64,
    h: *const f64,
    n: usize,
    nv: usize,
    center: *const f64,
    b1: *const f64,
    b2: *const f64,
    phase: *const f64,
    cutoff: *const f64,
    radius: *const f64,
    height: *const f64,
    flags: *const u32,
    grid_off: *const u32,
    grid_ids: *const u32,
    gi: usize,
    lo: f64,
    hi: f64,
    out_ch: *mut f32,
    out_vh: *mut f32,
) {
    use std::slice::from_raw_parts as sl;
    unsafe {
        let (p, h) = (sl(pts, 3 * n), sl(h, n));
        let (ce, e1, e2, ph) = (sl(center, 3 * nv), sl(b1, 3 * nv), sl(b2, 3 * nv), sl(phase, 3 * nv));
        let (cut, rad, ht, fl) = (sl(cutoff, nv), sl(radius, nv), sl(height, nv), sl(flags, nv));
        let (off, ids) = (sl(grid_off, 8001), sl(grid_ids, gi));
        let dot = |a: &[f64], b: &[f64]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let cs = C[1017];
        for i in 0..n {
            let q = &p[3 * i..3 * i + 3];
            let ix = |v: f64| ((v + 1.0) / cs).floor().clamp(0.0, 19.0) as usize;
            let key = (ix(q[0]) * 20 + ix(q[1])) * 20 + ix(q[2]);
            let (mut old, mut young, mut cal) = (0.0, 0.0, 0.0);
            for &u in &ids[off[key] as usize..off[key + 1] as usize] {
                let u = u as usize;
                let e = dot(q, &ce[3 * u..3 * u + 3]);
                if e < cut[u] {
                    continue;
                }
                let az = dot(q, &e2[3 * u..3 * u + 3]).atan2(dot(q, &e1[3 * u..3 * u + 3]));
                let f = &ph[3 * u..3 * u + 3];
                let t = e.min(1.0).acos()
                    / (rad[u]
                        * (1.0
                            + C[1020] * fd_sin(2.0 * az + f[0])
                            + C[1021] * fd_sin(3.0 * az + f[1])
                            + C[1022] * fd_sin(5.0 * az + f[2])));
                if t >= 1.0 {
                    continue;
                }
                if fl[u] & 4 != 0 && t < C[1023] {
                    cal += C[1024] * ht[u] * (1.0 - (t / C[1025]).powf(4.0));
                }
                let mut pr = (C[1026] * (1.0 - t).powf(C[1027]) + C[1028] * fd_exp(-t * t / C[1029]))
                    * (1.0 + C[1030] * t * fd_sin(7.0 * az + 3.0 * f[0]));
                if fl[u] & 2 != 0 && fl[u] & 8 != 0 && t < C[1031] {
                    pr -= C[1032] * (1.0 - t / C[1033]);
                }
                if fl[u] & 1 != 0 {
                    old += ht[u] * pr;
                } else {
                    young += ht[u] * pr;
                }
            }
            *out_ch.add(i) = ((h[i] - lo) / (hi - lo) + old) as f32;
            *out_vh.add(i) = (young - cal) as f32;
        }
    }
}

// ===== 지형 field batch. 월드는 hp_fw_set으로 미리 올려 둔다 =====
pub(crate) extern "C" fn hp_terrain_field_batch(
    pts: *const f64,
    n: usize,
    seed: u32,
    msf: f64,
    rd: f64,
    rw: f64,
    map: u32,
    faces: *const u32,
    weights: *const u16,
    lf: *const u32,
    low: *const f32,
    ls: *const f32,
    lcont: *const f32,
    ld: *const f32,
    lshore: *const f32,
    lcore: *const f32,
    oh: *mut f64,
    os: *mut f64,
    oc: *mut u8,
    ou: *mut f32,
    ojt: *mut f32,
    od: *mut f32,
    oshore: *mut f32,
    ocore: *mut f32,
    odet: *mut f64,
) {
    let mut w = fw();
    let sm = |a: f64, b: f64, x: f64| {
        let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    for i in 0..n {
        unsafe {
            let p = [*pts.add(3 * i), *pts.add(3 * i + 1), *pts.add(3 * i + 2)];
            if map == 0 {
                let r = field(&mut w, p, seed, msf, rd, rw, None);
                *oh.add(i) = r[18];
                *os.add(i) = r[19];
                *oc.add(i) = (r[20] > 0.0) as u8;
                *od.add(i) = r[6] as f32;
                *oshore.add(i) = r[21] as f32;
                *ocore.add(i) = r[22] as f32;
                *odet.add(i) = r[23];
                continue;
            }
            *ou.add(i) = 0.0; // JS가 슬라이더 값으로 다시 계산
            *ojt.add(i) =
                (C[1487] * (vn(p[0] * 6.0 + 11.0, p[1] * 6.0 + 11.0, p[2] * 6.0 + 11.0, seed) - C[1488])) as f32;
            let f = *faces.add(i) as usize * 3;
            let wa = *weights.add(2 * i) as f64;
            let wb = *weights.add(2 * i + 1) as f64;
            let wt = [wa / 65535.0, wb / 65535.0, (65535.0 - wa - wb) / 65535.0];
            let v = [*lf.add(f) as usize, *lf.add(f + 1) as usize, *lf.add(f + 2) as usize];
            let mix =
                |a: *const f32| *a.add(v[0]) as f64 * wt[0] + *a.add(v[1]) as f64 * wt[1] + *a.add(v[2]) as f64 * wt[2];
            let (dist, shore) = (mix(ld), mix(lshore));
            let q = wp(p, seed);
            let bt = 1.0 - sm(C[1198], C[1199], dist);
            let bc = 1.0 - sm(C[1200], C[1201], shore.abs());
            let k = 1.0 - (1.0 - bt) * (1.0 - bc);
            if k == 1.0 {
                *oh.add(i) = field(&mut w, p, seed, msf, rd, rw, Some(q))[18];
                continue;
            }
            let core = mix(lcore);
            let b = fbm_split3(q[0] * C[1186] + 21.0, q[1] * C[1187] + 4.0, q[2] * C[1188] + 17.0, 4, seed).1;
            let r = fbm_split3(q[0] * C[1189] + 6.0, q[1] * C[1190] + 19.0, q[2] * C[1191] + 2.0, 2, seed).1;
            let fine = b * (C[1193] + C[1194] * core)
                + r * (C[1195] + C[1196] * core)
                + (vn(q[0] * 15.0 + 9.0, q[1] * 15.0 + 3.0, q[2] * 15.0 + 12.0, seed) - C[1192]) * C[1197];
            let mut h = mix(low) + fine;
            if k > C[1203] {
                let e = field(&mut w, p, seed, msf, rd, rw, Some(q));
                h += (e[18] - h) * k;
            }
            *oh.add(i) = h;
        }
    }
}
