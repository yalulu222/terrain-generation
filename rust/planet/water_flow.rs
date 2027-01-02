use crate::core_defs::{Consts, C};
// ---- 물길 트리(drain, carve=false) 커널 (JS 1492 heap, 2773~2781 drain) ----
pub(crate) struct HeapP {
    pub(crate) p: Vec<f32>,
    pub(crate) i: Vec<i32>,
}
impl HeapP {
    pub(crate) fn push(&mut self, p: f32, id: i32) {
        self.p.push(0.0);
        self.i.push(0);
        let mut i = self.p.len() - 1;
        while i > 0 {
            let q = (i - 1) >> 1;
            if self.p[q] <= p {
                break;
            }
            self.p[i] = self.p[q];
            self.i[i] = self.i[q];
            i = q
        }
        self.p[i] = p;
        self.i[i] = id
    }
    pub(crate) fn pop(&mut self) -> i32 {
        let top = self.i[0];
        let n = self.p.len() - 1;
        let p = self.p[n];
        let id = self.i[n];
        self.p.truncate(n);
        self.i.truncate(n);
        if n > 0 {
            let mut i = 0usize;
            loop {
                let mut c = 2 * i + 1;
                if c >= n {
                    break;
                }
                if c + 1 < n && self.p[c + 1] < self.p[c] {
                    c += 1
                }
                if p <= self.p[c] {
                    break;
                }
                self.p[i] = self.p[c];
                self.i[i] = self.i[c];
                i = c
            }
            self.p[i] = p;
            self.i[i] = id
        }
        top
    }
}
pub(crate) extern "C" fn hp_tree_kernel(
    off: *const u32,
    edges: *const u32,
    base: *const f32,
    rw: *const f32,
    _jt: *const f32,
    _u: *const f32,
    _vh: *const f32,
    _cent: *const f64,
    k: usize,
    sea: f64,
    _seed: i32,
    carve: i32,
    och: *mut f32,
    orecv: *mut i32,
    oacc: *mut f32,
    opri: *mut f32,
    oorder: *mut i32,
) -> i32 {
    unsafe {
        let _ = (och, carve);
        let off = std::slice::from_raw_parts(off, k + 1);
        let ne = off[k] as usize;
        let edges = std::slice::from_raw_parts(edges, ne);
        let base = std::slice::from_raw_parts(base, k);
        let rw = std::slice::from_raw_parts(rw, k);
        let recv = std::slice::from_raw_parts_mut(orecv, k);
        let acc = std::slice::from_raw_parts_mut(oacc, k);
        let pri = std::slice::from_raw_parts_mut(opri, k);
        let order_out = std::slice::from_raw_parts_mut(oorder, k);
        for i in 0..k {
            recv[i] = -1;
            acc[i] = rw[i];
            pri[i] = 0.0
        }
        let mut vis = vec![false; k];
        let mut hp = HeapP { p: Vec::new(), i: Vec::new() };
        let mut order: Vec<i32> = Vec::new();
        for i in 0..k {
            if (base[i] as f64) < sea {
                vis[i] = true;
                pri[i] = base[i];
                hp.push(base[i], i as i32)
            }
        }
        while !hp.p.is_empty() {
            let c = hp.pop() as usize;
            order.push(c as i32);
            for z in off[c] as usize..off[c + 1] as usize {
                let m = edges[z] as usize;
                if !vis[m] {
                    vis[m] = true;
                    recv[m] = c as i32;
                    pri[m] = (base[m] as f64).max(pri[c] as f64 + 1e-5) as f32;
                    hp.push(pri[m], m as i32)
                }
            }
        }
        for o in (0..order.len()).rev() {
            let r = recv[order[o] as usize];
            if r >= 0 {
                let v = acc[order[o] as usize];
                let r = r as usize;
                acc[r] = (acc[r] as f64 + v as f64) as f32
            }
        }
        for (q, &v) in order.iter().enumerate() {
            order_out[q] = v
        }
        order.len() as i32
    }
}

// ---- 판 응력 커널 (JS 2267~2323행: 경계 장력, 스크린 확산, 주응력, 판 소스) ----
pub(crate) fn hypn(v: &[f64]) -> f64 {
    let mut m = 0.0f64;
    for x in v {
        let a = x.abs();
        if a > m {
            m = a
        }
    }
    if m == 0.0 {
        return 0.0;
    }
    let (mut s, mut c) = (0.0f64, 0.0f64);
    for x in v {
        let n = x.abs() / m;
        let y = n * n - c;
        let t = s + y;
        c = (t - s) - y;
        s = t
    }
    s.sqrt() * m
}
pub(crate) fn nrm(p: [f64; 3]) -> [f64; 3] {
    let l = hypn(&p);
    [p[0] / l, p[1] / l, p[2] / l]
}
pub(crate) fn crs(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
pub(crate) extern "C" fn hp_stress_kernel(
    pos: *const f64,
    off: *const u32,
    edges: *const u32,
    pl: *const i32,
    omega: *const f64,
    n: usize,
    np: usize,
    vel_o: *mut f64,
    op_o: *mut i32,
    cv_o: *mut f32,
    sh_o: *mut f32,
    st_o: *mut f32,
    sh2_o: *mut f32,
    ten_o: *mut f32,
    src_o: *mut i32,
) {
    unsafe {
        let _ = np;
        let rp: Vec<[f64; 3]> = (0..n).map(|i| [*pos.add(i * 3), *pos.add(i * 3 + 1), *pos.add(i * 3 + 2)]).collect();
        let offs = std::slice::from_raw_parts(off, n + 1);
        let flat: Vec<usize> = (0..offs[n] as usize).map(|z| *edges.add(z) as usize).collect();
        let nb = |i: usize| &flat[offs[i] as usize..offs[i + 1] as usize];
        let mut near: Vec<(usize, f64, f64, f64)> = Vec::with_capacity(8);
        let plv: Vec<usize> = (0..n).map(|i| *pl.add(i) as usize).collect();
        let om: Vec<[f64; 3]> =
            (0..np).map(|i| [*omega.add(i * 3), *omega.add(i * 3 + 1), *omega.add(i * 3 + 2)]).collect();
        let vel: Vec<[f64; 3]> = (0..n).map(|i| crs(om[plv[i]], rp[i])).collect();
        let mut op = vec![-1i32; n];
        let mut cv = vec![0f32; n];
        let mut sh = vec![0f32; n];
        let mut bd: Vec<usize> = Vec::new();
        for i in 0..n {
            let p = rp[i];
            near.clear();
            for &j in nb(i) {
                if plv[j] == plv[i] {
                    continue;
                }
                let d = nrm([rp[j][0] - p[0], rp[j][1] - p[1], rp[j][2] - p[2]]);
                let rl = [vel[i][0] - vel[j][0], vel[i][1] - vel[j][1], vel[i][2] - vel[j][2]];
                let c = rl[0] * d[0] + rl[1] * d[1] + rl[2] * d[2];
                let k = plv[j];
                let h = hypn(&[rl[0] - c * d[0], rl[1] - c * d[1], rl[2] - c * d[2]]);
                match near.iter_mut().find(|e| e.0 == k) {
                    Some(e) => {
                        e.1 += 1.0;
                        e.2 += c;
                        e.3 += h
                    }
                    None => near.push((k, 1.0, c, h)),
                }
            }
            let (mut bk, mut bn) = (-1i64, 0.0f64);
            let (mut bsc, mut bss) = (0.0, 0.0);
            for &(k, cn, a, b) in &near {
                if cn > bn || (cn == bn && (k as i64) < bk) {
                    bn = cn;
                    bk = k as i64;
                    bsc = a;
                    bss = b
                }
            }
            if bk >= 0 {
                op[i] = bk as i32;
                cv[i] = (bsc / bn) as f32;
                sh[i] = (bss / bn) as f32;
                bd.push(i)
            }
        }
        let (mut c2, mut s2) = (cv.clone(), sh.clone());
        for _ in 0..8 {
            for &i in &bd {
                let (mut a, mut b, mut nn) = (cv[i] as f64, sh[i] as f64, 1.0f64);
                for &j in nb(i) {
                    if plv[j] == plv[i] && op[j] == op[i] {
                        a += cv[j] as f64;
                        b += sh[j] as f64;
                        nn += 1.0
                    }
                }
                c2[i] = (a / nn) as f32;
                s2[i] = (b / nn) as f32
            }
            std::mem::swap(&mut cv, &mut c2);
            std::mem::swap(&mut sh, &mut s2);
        }
        let m = n;
        let mut s0: Vec<Vec<f32>> = vec![vec![0f32; m]; 6];
        let mut sset: Vec<[f32; 6]> = vec![[0f32; 6]; m];
        let mut snext = sset.clone();
        let mut stress = vec![0f32; m];
        let mut shear = vec![0f32; m];
        for &i in &bd {
            let p = rp[i];
            let other = op[i] as usize;
            let (mut nx, mut ny, mut nz, mut rx, mut ry, mut rz, mut cntn) = (0.0f64, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0f64);
            for &j in nb(i) {
                if plv[j] != other {
                    continue;
                }
                let (dx, dy, dz) = (rp[j][0] - p[0], rp[j][1] - p[1], rp[j][2] - p[2]);
                let mut dl = hypn(&[dx, dy, dz]);
                if dl == 0.0 || dl.is_nan() {
                    dl = 1.0
                }
                nx += dx / dl;
                ny += dy / dl;
                nz += dz / dl;
                rx += vel[i][0] - vel[j][0];
                ry += vel[i][1] - vel[j][1];
                rz += vel[i][2] - vel[j][2];
                cntn += 1.0;
            }
            if cntn == 0.0 {
                continue;
            }
            let fix = |x: f64| if x == 0.0 || x.is_nan() { 1.0 } else { x };
            let mut nl = fix(hypn(&[nx, ny, nz]));
            nx /= nl;
            ny /= nl;
            nz /= nl;
            let pd = nx * p[0] + ny * p[1] + nz * p[2];
            nx -= pd * p[0];
            ny -= pd * p[1];
            nz -= pd * p[2];
            nl = fix(hypn(&[nx, ny, nz]));
            nx /= nl;
            ny /= nl;
            nz /= nl;
            let (mut tx, mut ty, mut tz) = (p[1] * nz - p[2] * ny, p[2] * nx - p[0] * nz, p[0] * ny - p[1] * nx);
            let tl = fix(hypn(&[tx, ty, tz]));
            tx /= tl;
            ty /= tl;
            tz /= tl;
            rx /= cntn;
            ry /= cntn;
            rz /= cntn;
            let vnn = rx * nx + ry * ny + rz * nz;
            let vs = rx * tx + ry * ty + rz * tz;
            let a = vnn * nx * nx + 2.0 * vs * nx * tx;
            let b = vnn * ny * ny + 2.0 * vs * ny * ty;
            let c = vnn * nz * nz + 2.0 * vs * nz * tz;
            let d = vnn * nx * ny + vs * (nx * ty + tx * ny);
            let e = vnn * nx * nz + vs * (nx * tz + tx * nz);
            let f = vnn * ny * nz + vs * (ny * tz + ty * nz);
            let vmax = 0.12f64.max(hypn(&[vnn, vs]));
            s0[0][i] = (a / vmax) as f32;
            s0[1][i] = (b / vmax) as f32;
            s0[2][i] = (c / vmax) as f32;
            s0[3][i] = (d / vmax) as f32;
            s0[4][i] = (e / vmax) as f32;
            s0[5][i] = (f / vmax) as f32;
        }
        // 스크린 확산 (SO/SA: 같은 판 이웃)
        // 6성분을 타일마다 붙여 두고 한 번에 계산한다. 성분별 덧셈 순서는 그대로라 결과가 같다
        let mut so = vec![0u32; m + 1];
        let mut sa: Vec<u32> = Vec::new();
        for i in 0..m {
            so[i] = sa.len() as u32;
            for &w in nb(i) {
                if plv[w] == plv[i] {
                    sa.push(w as u32)
                }
            }
        }
        so[m] = sa.len() as u32;
        let base: Vec<[f32; 6]> = (0..m).map(|i| std::array::from_fn(|z| s0[z][i])).collect();
        let den: Vec<f32> = (0..m).map(|i| 1.0 + 0.72 * ((so[i + 1] - so[i]) as f32) + 0.22).collect();
        for _ in 0..72 {
            for i in 0..m {
                let mut sum = [0.0f32; 6];
                for &w in &sa[so[i] as usize..so[i + 1] as usize] {
                    let t = &sset[w as usize];
                    for z in 0..6 {
                        sum[z] += t[z]
                    }
                }
                for z in 0..6 {
                    snext[i][z] = (base[i][z] + 0.72 * sum[z]) / den[i];
                }
            }
            std::mem::swap(&mut sset, &mut snext);
        }

        let mut src = vec![-1i32; m];
        // 주응력
        for i in 0..m {
            let p = rp[i];
            let axis = if p[1].abs() < 0.85 { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] };
            let ex = nrm(crs(axis, p));
            let ey = crs(p, ex);
            let (xx, yy, zz, xy, xz, yz) = (
                sset[i][0] as f64,
                sset[i][1] as f64,
                sset[i][2] as f64,
                sset[i][3] as f64,
                sset[i][4] as f64,
                sset[i][5] as f64,
            );
            let quad = |u: [f64; 3], v: [f64; 3]| {
                xx * u[0] * v[0]
                    + yy * u[1] * v[1]
                    + zz * u[2] * v[2]
                    + xy * (u[0] * v[1] + u[1] * v[0])
                    + xz * (u[0] * v[2] + u[2] * v[0])
                    + yz * (u[1] * v[2] + u[2] * v[1])
            };
            let aa = quad(ex, ex);
            let bb = quad(ey, ey);
            let ab = quad(ex, ey);
            let mid = (aa + bb) * 0.5;
            let rad = hypn(&[(aa - bb) * 0.5, ab]);
            let l1 = mid + rad;
            let l2 = mid - rad;
            stress[i] = (if l1.abs() >= l2.abs() { l1 } else { l2 }) as f32;
            shear[i] = rad as f32;
        }
        // 각 타일이 속한 판의 가장 가까운 경계 타일
        let mut qu: Vec<usize> = Vec::new();
        for &i in &bd {
            src[i] = i as i32;
            qu.push(i)
        }
        let mut h = 0;
        while h < qu.len() {
            let u = qu[h];
            h += 1;
            for &w in nb(u) {
                if src[w] < 0 && plv[w] == plv[u] {
                    src[w] = src[u];
                    qu.push(w)
                }
            }
        }
        for i in 0..m {
            if src[i] < 0 {
                src[i] = i as i32;
                op[i] = plv[i] as i32
            }
        }
        // 출력
        for i in 0..n {
            *vel_o.add(i * 3) = vel[i][0];
            *vel_o.add(i * 3 + 1) = vel[i][1];
            *vel_o.add(i * 3 + 2) = vel[i][2];
            *op_o.add(i) = op[i];
            *cv_o.add(i) = cv[i];
            *sh_o.add(i) = sh[i];
            *st_o.add(i) = stress[i];
            *sh2_o.add(i) = shear[i];
            *src_o.add(i) = src[i];
            for c in 0..6 {
                *ten_o.add(c * m + i) = sset[i][c]
            }
        }
    }
}

// ---- 하천 수로 후보 선택 커널 (JS 2948~2962행, selectKth = k번째 순서통계) ----
pub(crate) extern "C" fn hp_river_channel_select(
    ch: *const f32,
    recv: *const i32,
    acc: *const f32,
    order: *const u32,
    cy: *const f64,
    n: usize,
    sea: f64,
    level: f64,
    oklat: f64,
    okp: *mut u8,
    chan: *mut u8,
    threshold: *mut f64,
    m: usize,
) -> () {
    unsafe {
        let ch = std::slice::from_raw_parts(ch, n);
        let recv = std::slice::from_raw_parts(recv, n);
        let acc = std::slice::from_raw_parts(acc, n);
        let order = std::slice::from_raw_parts(order, m);
        let cy = std::slice::from_raw_parts(cy, n);
        let okp = std::slice::from_raw_parts_mut(okp, n);
        let chan = std::slice::from_raw_parts_mut(chan, n);
        fn kth<T: Copy + PartialOrd>(a: &mut [T], k: usize) -> T {
            *a.select_nth_unstable_by(k, |x, y| x.partial_cmp(y).unwrap()).1
        }
        for x in okp.iter_mut() {
            *x = 0
        }
        for x in chan.iter_mut() {
            *x = 0
        }
        for &c in order {
            let c = c as usize;
            let r = recv[c];
            okp[c] = if r < 0 {
                1
            } else if okp[r as usize] != 0 && cy[c].abs() <= oklat {
                1
            } else {
                0
            }
        }
        let land: Vec<usize> = (0..n).filter(|&k| (ch[k] as f64) >= sea && recv[k] >= 0 && okp[k] != 0).collect();
        let mut acc_l: Vec<f32> = Vec::with_capacity(land.len());
        for &k in &land {
            {
                acc_l.push(acc[k])
            }
        }
        let acc_count = acc_l.len();
        let acc_pick = ((acc_count as f64 - 1.0).min(((0.21 * (32.0 / level).powf(0.6) * acc_count as f64).floor())));
        let tr = if acc_count > 0 {
            let kk = (acc_count as f64 - 1.0 - acc_pick) as usize;
            kth(&mut acc_l, kk) as f64
        } else {
            1000000000.0
        };
        let mut dropk = vec![0f32; n];
        let mut dls: Vec<f32> = Vec::new();
        for &k in &land {
            {
                let r = recv[k] as usize;
                let d = (ch[k] as f64 - ch[r] as f64).max(0.0);
                dropk[k] = d as f32;
                dls.push(dropk[k])
            }
        }
        let dmed = if !dls.is_empty() {
            let kk = dls.len() >> 1;
            (1e-5f64).max(kth(&mut dls, kk) as f64)
        } else {
            0.001
        };
        let mut scl: Vec<f64> = Vec::new();
        for &k in &land {
            {
                let sf = (0.5f64).max(8.0f64.min((dropk[k] as f64 / dmed).powf(1.5)));
                scl.push(acc[k] as f64 * sf)
            }
        }
        let sc_count = scl.len();
        let sc_pick = ((sc_count as f64 - 1.0).min((0.27 * (32.0 / level).powf(0.6) * sc_count as f64).floor()));
        let trs = if sc_count > 0 {
            let kk = (sc_count as f64 - 1.0 - sc_pick) as usize;
            kth(&mut scl, kk)
        } else {
            1000000000.0
        };
        for &k in &land {
            {
                let sf2 = (0.5f64).max(8.0f64.min((dropk[k] as f64 / dmed).powf(1.5)));
                if acc[k] as f64 * sf2 >= trs {
                    chan[k] = 1
                }
            }
        }
        for kq in (0..m).rev() {
            let cq = order[kq] as usize;
            if chan[cq] != 0 {
                let rq = recv[cq];
                if rq >= 0 {
                    let rq = rq as usize;
                    if (ch[rq] as f64) >= sea && okp[rq] != 0 {
                        chan[rq] = 1
                    }
                }
            }
        }
        *threshold = tr * 0.7;
    }
}

// ---- 흐름 투영: 다중격자 PCG (JS mgPcg 2380~2406행) ----
pub(crate) struct Lvl {
    pub(crate) n: usize,
    pub(crate) off: Vec<usize>,
    pub(crate) adj: Vec<usize>,
    pub(crate) w: Vec<f64>,
    pub(crate) d: Vec<f64>,
    pub(crate) x: Vec<f64>,
    pub(crate) b: Vec<f64>,
    pub(crate) ag: Vec<i32>,
}
pub(crate) fn lgs(lv: &mut Vec<Lvl>, k: usize, rev: bool) {
    let mm = lv[k].n;
    for u in 0..mm {
        let g = if rev { mm - 1 - u } else { u };
        let mut v = lv[k].b[g];
        for e in lv[k].off[g]..lv[k].off[g + 1] {
            let a = lv[k].adj[e];
            v += lv[k].w[e] * lv[k].x[a]
        }
        lv[k].x[g] = v / lv[k].d[g];
    }
}
pub(crate) fn vc(lv: &mut Vec<Lvl>, k: usize) {
    let mm = lv[k].n;
    for v in lv[k].x.iter_mut() {
        *v = 0.0
    }
    if k == lv.len() - 1 {
        let it = if mm <= 48 { 40 } else { 6 };
        for _ in 0..it {
            lgs(lv, k, false);
            lgs(lv, k, true)
        }
        return;
    }
    lgs(lv, k, false);
    let ga = std::mem::take(&mut lv[k].ag);
    for v in lv[k + 1].b.iter_mut() {
        *v = 0.0
    }
    for u in 0..mm {
        let mut v = lv[k].b[u] - lv[k].d[u] * lv[k].x[u];
        for e in lv[k].off[u]..lv[k].off[u + 1] {
            let a = lv[k].adj[e];
            v += lv[k].w[e] * lv[k].x[a]
        }
        lv[k + 1].b[ga[u] as usize] += v;
    }
    vc(lv, k + 1);
    for u in 0..mm {
        let c = lv[k + 1].x[ga[u] as usize];
        lv[k].x[u] += 1.5 * c
    }
    lv[k].ag = ga;
    lgs(lv, k, true);
}
pub(crate) fn mg_pcg(
    off: &[usize],
    adj: &[usize],
    w: &[f64],
    n: usize,
    rhs: &[f64],
    tol: f64,
    max_it: usize,
) -> Vec<f64> {
    let mut lv: Vec<Lvl> = Vec::new();
    let mut cur =
        Lvl { n, off: off.to_vec(), adj: adj.to_vec(), w: w.to_vec(), d: vec![], x: vec![], b: vec![], ag: vec![] };
    loop {
        let m = cur.n;
        let mut d = vec![0.0f64; m];
        for i in 0..m {
            let mut s = 0.0f64;
            for z in cur.off[i]..cur.off[i + 1] {
                s += cur.w[z]
            }
            d[i] = if s == 0.0 || s.is_nan() { 1.0 } else { s }
        }
        cur.d = d;
        cur.x = vec![0.0; m];
        cur.b = vec![0.0; m];
        lv.push(cur);
        if lv.last().unwrap().n <= 48 || lv.len() > 14 {
            break;
        }
        let (ag, nc) = {
            let l = lv.last().unwrap();
            let mut ag = vec![-1i32; m];
            let mut nc: usize = 0;
            for i in 0..m {
                if ag[i] >= 0 {
                    continue;
                }
                let mut mx = 0.0f64;
                let mut bj: i64 = -1;
                let mut bw = -1.0f64;
                for z in l.off[i]..l.off[i + 1] {
                    if l.w[z] > mx {
                        mx = l.w[z]
                    }
                    if l.w[z] > bw {
                        bw = l.w[z];
                        bj = l.adj[z] as i64
                    }
                }
                mx *= 0.25;
                let mut fr = 0;
                for z in l.off[i]..l.off[i + 1] {
                    if l.w[z] >= mx && ag[l.adj[z]] < 0 {
                        fr += 1
                    }
                }
                if fr == 0 {
                    ag[i] = if bj >= 0 && ag[bj as usize] >= 0 {
                        ag[bj as usize]
                    } else {
                        let v = nc as i32;
                        nc += 1;
                        v
                    };
                    continue;
                }
                ag[i] = nc as i32;
                for z in l.off[i]..l.off[i + 1] {
                    if l.w[z] >= mx && ag[l.adj[z]] < 0 {
                        ag[l.adj[z]] = nc as i32
                    }
                }
                nc += 1;
            }
            (ag, nc)
        };
        if nc as f64 > 0.85 * m as f64 {
            break;
        }
        lv.last_mut().unwrap().ag = ag.clone();
        let l = lv.last().unwrap();
        let mut cnt = vec![0usize; nc + 1];
        for i in 0..m {
            cnt[ag[i] as usize + 1] += 1
        }
        for ii in 0..nc {
            cnt[ii + 1] += cnt[ii]
        }
        let mut fi: Vec<usize> = cnt[0..nc].to_vec();
        let mut mem = vec![0usize; m];
        for i in 0..m {
            let a = ag[i] as usize;
            mem[fi[a]] = i;
            fi[a] += 1
        }
        let mut mk = vec![-1i64; nc];
        let mut pos = vec![0usize; nc];
        let mut co = vec![0usize; nc + 1];
        let mut ca: Vec<usize> = Vec::new();
        let mut cw: Vec<f64> = Vec::new();
        for ii in 0..nc {
            co[ii] = ca.len();
            for t in cnt[ii]..cnt[ii + 1] {
                let i = mem[t];
                for z in l.off[i]..l.off[i + 1] {
                    let jj = ag[l.adj[z]] as usize;
                    if jj == ii {
                        continue;
                    }
                    if mk[jj] != ii as i64 {
                        mk[jj] = ii as i64;
                        pos[jj] = ca.len();
                        ca.push(jj);
                        cw.push(l.w[z])
                    } else {
                        cw[pos[jj]] += l.w[z]
                    }
                }
            }
        }
        co[nc] = ca.len();
        cur = Lvl { n: nc, off: co, adj: ca, w: cw, d: vec![], x: vec![], b: vec![], ag: vec![] };
    }
    let n0 = n;
    let mut x = vec![0.0f64; n0];
    let mut r: Vec<f64> = rhs.to_vec();
    let mut rn0 = 0.0f64;
    for i in 0..n0 {
        rn0 += r[i] * r[i]
    }
    rn0 = rn0.sqrt();
    if !(rn0 > 0.0) {
        return x;
    }
    lv[0].b.clone_from(&r);
    vc(&mut lv, 0);
    let mut p: Vec<f64> = lv[0].x.clone();
    let mut q = vec![0.0f64; n0];
    let mut rz = 0.0f64;
    for i in 0..n0 {
        rz += r[i] * lv[0].x[i]
    }
    for _ in 0..max_it {
        let mut pq = 0.0f64;
        for i in 0..n0 {
            let mut s = lv[0].d[i] * p[i];
            for z in off[i]..off[i + 1] {
                s -= w[z] * p[adj[z]]
            }
            q[i] = s;
            pq += p[i] * s;
        }
        if !(pq > 0.0) {
            break;
        }
        let al = rz / pq;
        let mut rr = 0.0f64;
        for i in 0..n0 {
            x[i] += al * p[i];
            r[i] -= al * q[i];
            rr += r[i] * r[i]
        }
        if rr.sqrt() < tol * rn0 {
            break;
        }
        lv[0].b.clone_from(&r);
        vc(&mut lv, 0);
        let mut rz2 = 0.0f64;
        for i in 0..n0 {
            rz2 += r[i] * lv[0].x[i]
        }
        let s = rz2 / rz;
        rz = rz2;
        for i in 0..n0 {
            p[i] = lv[0].x[i] + s * p[i]
        }
    }
    x
}
// ---- FlowProjector 본체 (JS 2407~2431행) ----
pub(crate) fn flux_of(off: &[u32], adj: &[u32], dir: &[f32], u: &[[f64; 3]]) -> Vec<f32> {
    let n = u.len();
    let e = off[n] as usize;
    let mut f = vec![0f32; e];
    for i in 0..n {
        for z in off[i] as usize..off[i + 1] as usize {
            let a = u[i];
            let b = u[adj[z] as usize];
            f[z] = (0.5
                * ((a[0] + b[0]) * dir[z * 3] as f64
                    + (a[1] + b[1]) * dir[z * 3 + 1] as f64
                    + (a[2] + b[2]) * dir[z * 3 + 2] as f64)) as f32
        }
    }
    f
}
pub(crate) fn vectors_of(off: &[u32], dir: &[f32], f: &[f32]) -> Vec<[f64; 3]> {
    let n = off.len() - 1;
    let mut u = vec![[0.0f64; 3]; n];
    for i in 0..n {
        let (mut x, mut y, mut w) = (0.0f64, 0.0f64, 0.0f64);
        let deg = (off[i + 1] - off[i]) as f64;
        for z in off[i] as usize..off[i + 1] as usize {
            x += f[z] as f64 * dir[z * 3] as f64;
            y += f[z] as f64 * dir[z * 3 + 1] as f64;
            w += f[z] as f64 * dir[z * 3 + 2] as f64
        }
        u[i] = [2.0 * x / deg, 2.0 * y / deg, 2.0 * w / deg]
    }
    u
}
pub(crate) fn deflect_core(off: &[u32], adj: &[u32], f0: &[f32], cond: &[f32], n: usize, keep: f64) -> Vec<f32> {
    let e = off[n] as usize;
    let mut c = vec![0f32; e];
    let mut b = vec![0.0f64; n];
    let mut sc = vec![0.0f64; n];
    let mut chi = vec![0.0f64; n];
    for i in 0..n {
        for z in off[i] as usize..off[i + 1] as usize {
            let cc = (cond[i]).min(cond[adj[z] as usize]);
            c[z] = cc;
            sc[i] += cc as f64;
            b[i] += (cc as f64 - keep) * f0[z] as f64
        }
    }
    let mut cid = vec![-1i32; n];
    let mut act: Vec<usize> = Vec::new();
    for i in 0..n {
        if sc[i] > 1e-9 {
            cid[i] = act.len() as i32;
            act.push(i)
        }
    }
    let na = act.len();
    let mut ao = vec![0usize; na + 1];
    let mut edge_count = 0usize;
    for k in 0..na {
        let i = act[k];
        for z in off[i] as usize..off[i + 1] as usize {
            if c[z] as f64 > 1e-9 {
                edge_count += 1
            }
        }
    }
    let mut an = vec![0usize; edge_count];
    let mut aw = vec![0f64; edge_count];
    let mut ep = 0usize;
    for k in 0..na {
        let i = act[k];
        ao[k] = ep;
        for z in off[i] as usize..off[i + 1] as usize {
            if c[z] as f64 > 1e-9 {
                an[ep] = cid[adj[z] as usize] as usize;
                aw[ep] = c[z] as f64;
                ep += 1
            }
        }
    }
    ao[na] = ep;
    let mut rhs = vec![0.0f64; na];
    let mut cm = vec![-1i64; na];
    let mut nq = 0usize;
    let mut bq: Vec<f64> = Vec::new();
    for k in 0..na {
        if cm[k] >= 0 {
            continue;
        }
        cm[k] = nq as i64;
        let mut st = vec![k];
        let (mut bs, mut ss) = (0.0f64, 0.0f64);
        while let Some(j2) = st.pop() {
            bs += b[act[j2]];
            ss += sc[act[j2]];
            for z in ao[j2]..ao[j2 + 1] {
                let m2 = an[z];
                if cm[m2] < 0 {
                    cm[m2] = nq as i64;
                    st.push(m2)
                }
            }
        }
        bq.push(bs / ss);
        nq += 1;
    }
    for k in 0..na {
        let i = act[k];
        rhs[k] = -(b[i] - bq[cm[k] as usize] * sc[i])
    }
    let xs = mg_pcg(&ao, &an, &aw, na, &rhs, 0.001, 60);
    for k in 0..na {
        chi[act[k]] = xs[k]
    }
    let mut f = vec![0f32; e];
    for i in 0..n {
        for z in off[i] as usize..off[i + 1] as usize {
            f[z] = (c[z] as f64 * (f0[z] as f64 - (chi[adj[z] as usize] - chi[i]))) as f32
        }
    }
    f
}

pub(crate) extern "C" fn hp_flow_vector_project(
    off: *const u32,
    adj: *const u32,
    dir: *const f32,
    base: *const f64,
    cond: *const f32,
    n: usize,
    keep: f64,
    _iters: i32,
    out: *mut f64,
) {
    unsafe {
        let e = *off.add(n) as usize;
        let off = std::slice::from_raw_parts(off, n + 1);
        let adj = std::slice::from_raw_parts(adj, e);
        let dir = std::slice::from_raw_parts(dir, e * 3);
        let cond = std::slice::from_raw_parts(cond, n);
        let base: Vec<[f64; 3]> =
            (0..n).map(|i| [*base.add(i * 3), *base.add(i * 3 + 1), *base.add(i * 3 + 2)]).collect();
        let f0 = flux_of(off, adj, dir, &base);
        let a0 = vectors_of(off, dir, &f0);
        let f1 = deflect_core(off, adj, &f0, cond, n, keep);
        let a1 = vectors_of(off, dir, &f1);
        for i in 0..n {
            for c in 0..3 {
                *out.add(i * 3 + c) = base[i][c] + (a1[i][c] - a0[i][c])
            }
        }
    }
}

// ---- 하천 표면 교차 캐시/평가 (JS hpRiverSurfCache, surfR 3774~3786행) ----
pub(crate) struct SurfCache {
    pub(crate) v: Vec<[f64; 3]>,
    pub(crate) c: Vec<[f64; 3]>,
    pub(crate) f: Vec<Vec<usize>>,
    pub(crate) vf: Vec<Vec<usize>>,
}
pub(crate) fn ray_tri(d: [f64; 3], a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> f64 {
    let e1 = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let e2 = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
    let p = [d[1] * e2[2] - d[2] * e2[1], d[2] * e2[0] - d[0] * e2[2], d[0] * e2[1] - d[1] * e2[0]];
    let det = e1[0] * p[0] + e1[1] * p[1] + e1[2] * p[2];
    if det.abs() < 1e-14 {
        return 0.0;
    }
    let u = -(a[0] * p[0] + a[1] * p[1] + a[2] * p[2]) / det;
    if u < -0.02 || u > 1.02 {
        return 0.0;
    }
    let q = [-a[1] * e1[2] + a[2] * e1[1], -a[2] * e1[0] + a[0] * e1[2], -a[0] * e1[1] + a[1] * e1[0]];
    let w = (d[0] * q[0] + d[1] * q[1] + d[2] * q[2]) / det;
    if w < -0.02 || u + w > 1.02 {
        return 0.0;
    }
    (e2[0] * q[0] + e2[1] * q[1] + e2[2] * q[2]) / det * hypn(&d)
}
pub(crate) fn surf_r(sc: &SurfCache, pp: [f64; 3], c: usize, rt: &[f32], cs: &[f32]) -> f64 {
    let mut best = 0.0f64;
    for &t in &sc.f[c] {
        let cst = &sc.vf[t];
        let o = sc.v[t];
        let ax = if o[1].abs() < 0.9 { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] };
        let e1 = nrm(crs(ax, o));
        let e2 = crs(o, e1);
        let ang = |q: [f64; 3]| {
            (q[0] * e2[0] + q[1] * e2[1] + q[2] * e2[2]).atan2(q[0] * e1[0] + q[1] * e1[1] + q[2] * e1[2])
        };
        let ap = ang(pp);
        let mut l: Vec<(f64, usize)> = cst.iter().map(|&k| (ang(sc.c[k]), k)).collect();
        l.sort_by(|x, y| x.0.partial_cmp(&y.0).unwrap());
        let mut k1 = l[l.len() - 1].1;
        let mut k2 = l[0].1;
        for j in 0..l.len() - 1 {
            if ap >= l[j].0 && ap < l[j + 1].0 {
                k1 = l[j].1;
                k2 = l[j + 1].1;
                break;
            }
        }
        let rtt = rt[t] as f64;
        let a = [o[0] * rtt, o[1] * rtt, o[2] * rtt];
        let pk1 = surf_pt(sc, k1, cs[k1] as f64);
        let pk2 = surf_pt(sc, k2, cs[k2] as f64);
        let r = ray_tri(pp, a, pk1, pk2);
        if r > best {
            best = r
        }
    }
    if best == 0.0 || best.is_nan() {
        cs[c] as f64
    } else {
        best
    }
}
pub(crate) fn surf_pt(sc: &SurfCache, k: usize, r: f64) -> [f64; 3] {
    let c = sc.c[k];
    [c[0] * r, c[1] * r, c[2] * r]
}
#[no_mangle]
pub extern "C" fn hp_surf_cache_new(
    pv: *const f64,
    pc: *const f64,
    pfo: *const u32,
    pfi: *const u32,
    pvo: *const u32,
    pvi: *const u32,
    nv: usize,
    nt: usize,
    nf: usize,
    nvf: usize,
) -> usize {
    unsafe {
        let _ = (nf, nvf);
        let v: Vec<[f64; 3]> = (0..nv).map(|i| [*pv.add(i * 3), *pv.add(i * 3 + 1), *pv.add(i * 3 + 2)]).collect();
        let c: Vec<[f64; 3]> = (0..nt).map(|i| [*pc.add(i * 3), *pc.add(i * 3 + 1), *pc.add(i * 3 + 2)]).collect();
        let fo = std::slice::from_raw_parts(pfo, nt + 1);
        let fi = std::slice::from_raw_parts(pfi, fo[nt] as usize);
        let vo = std::slice::from_raw_parts(pvo, nv + 1);
        let vi = std::slice::from_raw_parts(pvi, vo[nv] as usize);
        let f: Vec<Vec<usize>> =
            (0..nt).map(|i| fi[fo[i] as usize..fo[i + 1] as usize].iter().map(|&x| x as usize).collect()).collect();
        let vf: Vec<Vec<usize>> =
            (0..nv).map(|i| vi[vo[i] as usize..vo[i + 1] as usize].iter().map(|&x| x as usize).collect()).collect();
        Box::into_raw(Box::new(SurfCache { v, c, f, vf })) as usize
    }
}
#[no_mangle]
pub extern "C" fn hp_surf_cache_free(p: usize) {
    if p != 0 {
        unsafe { drop(Box::from_raw(p as *mut SurfCache)) }
    }
}
#[no_mangle]
pub extern "C" fn hp_surf_eval(
    cache: usize,
    points: *const f64,
    tiles: *const u32,
    rt: *const f32,
    cs: *const f32,
    nq: usize,
    out: *mut f64,
) {
    unsafe {
        let sc = &*(cache as *const SurfCache);
        let nrt = sc.v.len();
        let ncs = sc.c.len();
        let rt = std::slice::from_raw_parts(rt, nrt);
        let cs = std::slice::from_raw_parts(cs, ncs);
        for j in 0..nq {
            let p = [*points.add(j * 3), *points.add(j * 3 + 1), *points.add(j * 3 + 2)];
            let c = *tiles.add(j) as usize;
            *out.add(j) = surf_r(sc, p, c, rt, cs);
        }
    }
}
unsafe impl Sync for Consts {}
impl std::ops::Index<usize> for Consts {
    type Output = f64;
    #[inline(always)]
    fn index(&self, i: usize) -> &f64 {
        unsafe { &(*self.0.get())[i] }
    }
}
// 조절 가능한 상수(C)마다의 설명표 [함수, 원본 코드 조각, 줄]. 설정 화면이 읽는다
pub(crate) static M_JSON: &str = include_str!("constant_notes.json");
#[no_mangle]
pub extern "C" fn hp_c_ptr() -> *mut f64 {
    C.0.get() as *mut f64
}
#[no_mangle]
pub extern "C" fn hp_c_len() -> usize {
    2030
}
#[no_mangle]
pub extern "C" fn hp_m_ptr() -> *const u8 {
    M_JSON.as_ptr()
}
#[no_mangle]
pub extern "C" fn hp_m_len() -> usize {
    M_JSON.len()
}
