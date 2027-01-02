use crate::color_maps::{elevation_m, hp_lake_temp, WORLD_STORE};
use crate::core_defs::{fd_cos, fd_exp, fd_sin, hyp3, Col, CLIM};
use crate::grid::{fbm3, vn};
use crate::rain_names::hp_biome;
use crate::river_graph_finish::{RG_OUT, RG_SLOPE};
// ===== fireSim: 100년 산불 반복. f/max/cov/cnt: n, a = off[n+1] + adj
pub(crate) extern "C" fn hp_fire_sim(
    n: usize,
    f: *const f32,
    max: *const f32,
    a: *const i32,
    m: usize,
    cov: *mut f32,
    cnt: *mut f32,
) {
    unsafe {
        let f = std::slice::from_raw_parts(f, n);
        let max = std::slice::from_raw_parts(max, n);
        let a = std::slice::from_raw_parts(a, n + 1 + m);
        let cov = std::slice::from_raw_parts_mut(cov, n);
        let cnt = std::slice::from_raw_parts_mut(cnt, n);
        let rnd1 = |i: usize, y: f64| {
            let x = fd_sin(i as f64 * 12.9898 + y * 78.233) * 43758.5453;
            x - x.floor()
        };
        cov.copy_from_slice(max);
        cnt.fill(0.0);
        let mut q: Vec<usize> = Vec::with_capacity(n);
        let mut hit = vec![false; n];
        for y in 0..100 {
            let y = y as f64;
            q.clear();
            hit.fill(false);
            for i in 0..n {
                if f[i] > 0.0 && rnd1(i, y) < 0.04 * f[i] as f64 * cov[i] as f64 {
                    q.push(i);
                    hit[i] = true;
                }
            }
            let mut h = 0;
            while h < q.len() {
                let c = q[h];
                for &b in &a[n + 1 + a[c] as usize..n + 1 + a[c + 1] as usize] {
                    let b = b as usize;
                    if !hit[b] && f[b] > 0.0 && rnd1(b, y + 0.5) < 0.35 * f[b] as f64 * cov[b] as f64 {
                        hit[b] = true;
                        q.push(b);
                    }
                }
                h += 1;
            }
            for &i in &q {
                cnt[i] += 1.0;
                cov[i] = (cov[i] as f64 * 0.3) as f32;
            }
            for i in 0..n {
                cov[i] = (cov[i] as f64 + (max[i] as f64 - cov[i] as f64) * 0.15) as f32;
            }
        }
    }
}

// ===== climate(): 칸별 월간 물수지. k = __C[99..=140], d = [lapse,season,sunT,soil,river,level,hasNew]
// inp = 칸마다 [m,p.x,p.y,p.z,zonal,ca,cd,rain,hum,fl,gw,riv], a = off[n+1]+adj, nm = t[12n]+p[12n]
#[no_mangle]
pub extern "C" fn hp_climate_cells(
    n: usize,
    k: *const f64,
    d: *const f64,
    inp: *const f64,
    a: *const i32,
    m: usize,
    nm: *const f64,
    seed: u32,
    out: *mut f64,
    bp: *const f64,
) {
    use std::slice::from_raw_parts as sl;
    unsafe {
        let k = sl(k, 42);
        let c = |i: usize| k[i - 99];
        let bp = sl(bp, 22);
        let d = sl(d, 7);
        let inp = sl(inp, 12 * n);
        let a = sl(a, n + 1 + m);
        let nm = if d[6] != 0.0 { Some(sl(nm, 24 * n)) } else { None };
        let out = std::slice::from_raw_parts_mut(out, 48 * n);
        let ss = |a: f64, b: f64, x: f64| {
            let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        };
        for i in 0..n {
            let x = &inp[12 * i..12 * i + 12];
            let (h, px, py, pz, ca, cd, fl, gw, riv) = (x[0], x[1], x[2], x[3], x[5], x[6], x[9], x[10], x[11]);
            let al = py.clamp(-1.0, 1.0).asin().abs() * c(99);
            let n2 = fbm3(px * 6.0 + 13.0, py * 6.0 + 5.0, pz * 6.0, seed);
            let mut t = x[4] - d[0] * h / 1000.0 + ca;
            let cont = ss(0.0, c(100), cd);
            let mut amp = (2.0 + d[1] * fd_sin(al / c(101)).powf(c(102)))
                * (c(103) + c(104) * cont.max(c(105) * ss(55.0, 75.0, al)))
                * (1.0 - c(106) * ca.abs().min(3.0));
            let mut rain = x[7];
            let s = (c(107) * ss(3.0, 13.0, al) * (1.0 - ss(22.0, 32.0, al))
                - c(108)
                    * fd_exp(-((al - 36.0) / 7.0).powi(2))
                    * (-ca / c(109) + c(110)).max(0.0).min(1.0)
                    * (1.0 - c(111) * cont)
                + c(112) * cont * ss(30.0, 45.0, al) * (1.0 - ss(62.0, 72.0, al))
                + (n2 - c(113)) * c(114))
            .clamp(-1.0, 1.0);
            let qv = [-px * py, 1.0 - py * py, -pz * py];
            let mut ql = (qv[0] * qv[0] + qv[1] * qv[1] + qv[2] * qv[2]).sqrt();
            if ql == 0.0 {
                ql = 1.0;
            }
            let sg = if py < 0.0 { -1.0 } else { 1.0 };
            let (mut gn, mut gd, mut rl) = (0.0, 0.0, 0.0f64);
            for &j in &a[n + 1 + a[i] as usize..n + 1 + a[i + 1] as usize] {
                let u = &inp[12 * j as usize..];
                let dm = u[0] - h;
                rl = rl.max(dm.abs());
                let dd = sg * ((u[1] - px) * qv[0] + (u[2] - py) * qv[1] + (u[3] - pz) * qv[2]) / ql;
                gn += dm * dd;
                gd += dd * dd;
            }
            let sun = (if gd > 0.0 { gn / gd / c(115) * 40.0 } else { 0.0 }).clamp(-1.0, 1.0) * ss(12.0, 30.0, al);
            t += d[2] * sun;
            let dep = 1.0 - c(116) * ss(250.0, 1800.0, rl);
            let tx = (c(117) + c(118) * n2 + c(119) * fl).min(1.0);
            let dr = ((1.0 - tx) * c(120) + c(121) * ss(80.0, 600.0, rl)).min(1.0);
            let w = 30.0 + d[3] * dep * (c(122) + c(123) * tx) + 60.0 * gw;
            let hk = 1.0 + c(124) * (1.0 - (x[8] / c(125)).min(1.0));
            let hs = if py < 0.0 { -1.0 } else { 1.0 };
            if let Some(nm) = nm {
                let (mut mn, mut mx, mut sm, mut sp) = (99.0f64, -99.0f64, 0.0, 0.0);
                for q in 0..12 {
                    let y = nm[q * n + i];
                    sm += y;
                    mn = mn.min(y);
                    mx = mx.max(y);
                    sp += nm[12 * n + q * n + i];
                }
                t = sm / 12.0 + d[2] * sun;
                amp = (mx - mn) / 2.0;
                rain = sp;
            }
            let mut wt = [0.0; 12];
            let mut ws = 0.0;
            for q in 0..12 {
                wt[q] = c(127).max(1.0 + c(128) * s * hs * fd_cos((q as f64 - 6.0) / 12.0 * 6.2832));
                ws += wt[q];
            }
            let mut sw = w * c(126);
            let (mut sn, mut pet, mut aet, mut ov, mut sn0, mut sw0, mut g, mut g0) =
                (0.0f64, 0.0, 0.0, 0.0, 0.0f64, 0.0, 0.0, 0.0);
            let (mut sf, mut rc, mut bf, mut q, mut a1, mut p1, mut kc, mut sup) =
                (0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0);
            let (mut dry, mut g10, mut tw, mut tc) = (0.0f64, 0.0, -99.0f64, 99.0f64);
            let mut qm = [0.0; 12];
            let mut df = [false; 12];
            for q2 in 0..24 {
                let mo = q2 % 12;
                let cs = hs * fd_cos((mo as f64 - 6.0) / 12.0 * 6.2832);
                let (tm, pm) = match nm {
                    Some(nm) => (nm[mo * n + i] + d[2] * sun, nm[12 * n + mo * n + i]),
                    None => (t + amp * cs, rain * wt[mo] / ws),
                };
                let e = if tm > 0.0 { c(129) * tm * (1.0 + c(130) * sun) * hk } else { 0.0 };
                if q2 == 12 {
                    sn0 = sn;
                    sw0 = sw;
                    g0 = g;
                    kc = 0.9 + 0.15 * ss(0.2, 0.7, if p1 > 0.0 { a1 / p1 } else { 1.0 });
                }
                let inflow;
                if tm < 0.0 {
                    sn += pm;
                    inflow = 0.0;
                } else {
                    let ml = sn.min(25.0 * tm);
                    sn -= ml;
                    inflow = pm + ml;
                }
                let extra = (riv * d[4] + fl * c(131)) * e;
                sw += inflow + extra;
                let (mut su, mut re) = (0.0, 0.0);
                let ex = sw - w;
                if ex > 0.0 {
                    if q2 >= 12 {
                        ov += ex;
                    }
                    su = ex * (1.0 - dr);
                    re = ex * dr;
                    sw = w;
                }
                let av = (e * kc).min(sw);
                sw -= av;
                if q2 < 12 {
                    a1 += av;
                    p1 += e;
                }
                let pc = (sw - 0.85 * w).max(0.0) * dr * 0.3;
                sw -= pc;
                re += pc;
                g += re;
                let b = g * 0.2;
                g -= b;
                if q2 >= 12 {
                    sf += su;
                    rc += re;
                    bf += b;
                    qm[mo] = su + b;
                    q += su + b;
                    sup += extra;
                    pet += e;
                    aet += av;
                    if e > 15.0 && av < c(132) * e {
                        dry += 1.0;
                        df[mo] = true;
                    }
                    if tm > 10.0 {
                        g10 += 1.0;
                    }
                    tw = tw.max(tm);
                    tc = tc.min(tm);
                }
            }
            let (mut run, mut cur) = (0.0f64, 0.0f64);
            for q2 in 0..24 {
                cur = if df[q2 % 12] { cur + 1.0 } else { 0.0 };
                run = run.max(cur.min(12.0));
            }
            let mi = if pet > 0.0 { aet / pet } else { 1.0 };
            let fuel = ss(0.12, 0.45, mi) * ss(0.0, 3.0, g10);
            let wl = ov / rain.max(50.0) * (1.0 - dr) * (c(133) + gw);
            let fire = ss(c(134), c(135), mi)
                * fuel
                * ss(1.0, 6.0, run)
                * (c(136) + c(137) * (1.0 - tx))
                * (1.0 - c(138) * riv)
                * (1.0 - c(139) * ss(150.0, 700.0, rl));
            let qt = q + (sn - sn0).max(0.0);
            let ds = sw - sw0 + g - g0 + (sn - sn0).min(0.0);
            let mq = qt / 12.0;
            let hi = qm.iter().filter(|&&v| v > 1.5 * mq && v > 5.0).count() as f64;
            let o = &mut out[48 * i..48 * i + 48];
            let v = [
                h,
                t,
                rain,
                amp,
                tw,
                tc,
                pet,
                rain / pet.max(1.0),
                mi,
                dry,
                g10,
                s,
                fl,
                rl,
                sun,
                tx,
                wl,
                fire,
                fuel,
                qt,
                sf,
                rc,
                g,
                sw,
                ds,
                ov,
                sup,
                run,
                aet,
                dr,
                gw,
                if cd <= c(140) / d[5] { 1.0 } else { 0.0 },
                rain + sup - aet - qt - ds,
                if fl > 0.05 { hi } else { 0.0 },
            ];
            o[..34].copy_from_slice(&v);
            o[34..46].copy_from_slice(&qm);
            o[46] = biome_of(&v, &bp[..12], &bp[12..]) as f64;
            let _ = bf;
        }
    }
}

// ===== spaceRivers. a = off[n+1]+adj, ok0 = 칸마다 okp && okEdge(c,recv), k = __C[1670..=1673], recv/order/acc는 제자리 수정
pub(crate) fn child_csr(recv: &[i32]) -> (Vec<usize>, Vec<usize>) {
    let n = recv.len();
    let mut off = vec![0usize; n + 1];
    for &r in recv {
        if r >= 0 {
            off[r as usize + 1] += 1
        }
    }
    for i in 0..n {
        off[i + 1] += off[i]
    }
    let mut at = off.clone();
    let mut list = vec![0usize; off[n]];
    for c in 0..n {
        let r = recv[c];
        if r >= 0 {
            let r = r as usize;
            list[at[r]] = c;
            at[r] += 1
        }
    }
    (off, list)
}
pub(crate) extern "C" fn hp_space_rivers(
    n: usize,
    a: *const i32,
    m: usize,
    old: *const u8,
    ch: *const f64,
    ok0: *const u8,
    recv: *mut i32,
    order: *mut u32,
    ol: usize,
    acc: *mut f64,
    k: *const f64,
    sea: f64,
    sel: *mut u8,
) {
    use std::slice::{from_raw_parts as sl, from_raw_parts_mut as slm};
    unsafe {
        let (a, old, ch, ok0, k) = (sl(a, n + 1 + m), sl(old, n), sl(ch, n), sl(ok0, n), sl(k, 4));
        let (recv, order, acc, s) = (slm(recv, n), slm(order, ol), slm(acc, n), slm(sel, n));
        let cn = |c: usize| &a[n + 1 + a[c] as usize..n + 1 + a[c + 1] as usize];
        s.fill(0);
        let budget: usize = old.iter().map(|&v| v as usize).sum();
        let mut own = acc.to_vec();
        let (mut koff, mut kids) = child_csr(recv);
        let mut al = Vec::new();
        for c in 0..n {
            if recv[c] >= 0 {
                let r = recv[c] as usize;
                own[r] -= acc[c];
            }
            if old[c] != 0 {
                al.push(acc[c]);
            }
        }
        if al.is_empty() {
            s.copy_from_slice(old);
            return;
        }
        let at = ((al.len() as f64 * k[1]) as usize).min(al.len() - 1);
        let lo0 = k[0] * *al.select_nth_unstable_by(at, |x, y| x.total_cmp(y)).1;
        let mut near = vec![false; n];
        let mut used = 0;
        let (mut mark, mut gen) = (vec![0u32; n], 0u32);
        let (mut onpath, mut pid) = (vec![0u32; n], 0u32);
        let mut home: Vec<usize> = Vec::new();
        let mut around: Vec<usize> = Vec::new();
        let mut path: Vec<usize> = Vec::new();
        let disc = |c: usize, out: &mut Vec<usize>, mark: &mut Vec<u32>, gen: &mut u32| {
            *gen += 1;
            out.clear();
            out.push(c);
            mark[c] = *gen;
            let mut a0 = 0;
            for _ in 0..2 {
                let a1 = out.len();
                for q in a0..a1 {
                    for &y in cn(out[q]) {
                        let y = y as usize;
                        if mark[y] != *gen {
                            mark[y] = *gen;
                            out.push(y);
                        }
                    }
                }
                a0 = a1;
            }
        };
        for rnd in 0..5 {
            if used >= budget {
                break;
            }
            let lo = lo0 * k[2].powi(rnd);
            let ok: Vec<bool> = (0..n).map(|c| ch[c] >= sea && ok0[c] != 0 && recv[c] >= 0 && acc[c] >= lo).collect();
            let mut h: Vec<usize> = Vec::new();
            let push = |h: &mut Vec<usize>, c: usize| {
                let mut i = h.len();
                h.push(c);
                while i > 0 {
                    let p = (i - 1) / 2;
                    if acc[h[p]] >= acc[c] {
                        break;
                    }
                    h[i] = h[p];
                    i = p;
                }
                h[i] = c;
            };
            for c in 0..n {
                if s[c] == 0 && ok[c] {
                    let r = recv[c] as usize;
                    if s[r] != 0 || recv[r] < 0 || ch[r] < sea {
                        push(&mut h, c);
                    }
                }
            }
            while !h.is_empty() && used < budget {
                let head = h[0];
                let x = h.pop().unwrap();
                let len = h.len();
                if len > 0 {
                    let mut i = 0;
                    loop {
                        let mut j = 2 * i + 1;
                        if j >= len {
                            break;
                        }
                        if j + 1 < len && acc[h[j + 1]] > acc[h[j]] {
                            j += 1;
                        }
                        if acc[h[j]] <= acc[x] {
                            break;
                        }
                        h[i] = h[j];
                        i = j;
                    }
                    h[i] = x;
                }
                disc(recv[head] as usize, &mut home, &mut mark, &mut gen);
                path.clear();
                pid += 1;
                let mut c = head as isize;
                while c >= 0 {
                    let cu = c as usize;
                    if near[cu] && (path.len() >= 2 || mark[cu] != gen) {
                        break;
                    }
                    path.push(cu);
                    onpath[cu] = pid;
                    let mut best: isize = -1;
                    for &w in &kids[koff[cu]..koff[cu + 1]] {
                        if ok[w] && (best < 0 || acc[w] > acc[best as usize]) {
                            best = w as isize;
                        }
                    }
                    c = best;
                }
                if path.len() < 5 || near[path[path.len() - 1]] {
                    continue;
                }
                used += path.len();
                for &p in &path {
                    s[p] = 1;
                    disc(p, &mut around, &mut mark, &mut gen);
                    for &y in &around {
                        near[y] = true;
                    }
                }
                for &p in &path {
                    for &w in &kids[koff[p]..koff[p + 1]] {
                        if s[w] == 0 && onpath[w] != pid && ok[w] {
                            push(&mut h, w);
                        }
                    }
                }
            }
        }
        // 빠진 수로를 3칸 안의 남은 강으로 연결
        let mut lost: Vec<usize> = (0..n).filter(|&c| old[c] != 0 && s[c] == 0 && ch[c] >= sea).collect();
        lost.sort_by(|&x, &y| acc[y].total_cmp(&acc[x]));
        let mut moved = vec![false; n];
        let mut par = vec![-2isize; n];
        for &s0 in &lost {
            if moved[s0] {
                continue;
            }
            par[s0] = -1;
            let mut seen = vec![s0];
            let mut q = vec![s0];
            let mut found: Option<(usize, usize)> = None;
            for _ in 0..3 {
                if found.is_some() {
                    break;
                }
                let mut nx = Vec::new();
                for &x in &q {
                    for &y in cn(x) {
                        let y = y as usize;
                        if found.is_some() || par[y] != -2 || ch[y] < sea || ch[y] > ch[s0] + k[3] {
                            continue;
                        }
                        if s[y] != 0 {
                            found = Some((y, x));
                        } else if !moved[y] {
                            par[y] = x as isize;
                            seen.push(y);
                            nx.push(y);
                        }
                    }
                }
                q = nx;
            }
            if let Some((hit, from)) = found {
                let mut path = Vec::new();
                let mut x = from as isize;
                while x >= 0 {
                    path.push(x as usize);
                    x = par[x as usize];
                }
                path.reverse();
                let mut z = hit as isize;
                let mut cyc = false;
                pid += 1;
                for &v in &path {
                    onpath[v] = pid;
                }
                while z >= 0 {
                    if onpath[z as usize] == pid {
                        cyc = true;
                        break;
                    }
                    z = recv[z as usize] as isize;
                }
                if !cyc {
                    for j in 0..path.len() {
                        recv[path[j]] = if j + 1 < path.len() { path[j + 1] } else { hit } as i32;
                        moved[path[j]] = true;
                    }
                }
            }
            for y in seen {
                par[y] = -2;
            }
        }
        // 배수 순서와 유량 다시 계산
        (koff, kids) = child_csr(recv);
        let mut ord = Vec::with_capacity(n);
        for c in 0..n {
            if recv[c] < 0 {
                ord.push(c);
            }
        }
        let mut i = 0;
        while i < ord.len() {
            let c = ord[i];
            ord.extend_from_slice(&kids[koff[c]..koff[c + 1]]);
            i += 1;
        }
        if ord.len() == ol {
            for i in 0..ol {
                order[i] = ord[i] as u32;
            }
            acc.copy_from_slice(&own);
            for i in (0..ol).rev() {
                let c = ord[i];
                if recv[c] >= 0 {
                    acc[recv[c] as usize] += acc[c];
                }
            }
        }
    }
}

// biomeOf 분류. v = climate 출력 34개, b = [tundra,alpine,wetFl,wetWl,desert,coldDes,hotT,steppe,rainforest,boreal,forest,rainF], c = __C[141..=150]
pub(crate) fn biome_of(v: &[f64], b: &[f64], c: &[f64]) -> u32 {
    let (m, t, p, amp, tw, tc, ai, mi) = (v[0], v[1], v[2], v[3], v[4], v[5], v[7], v[8]);
    let (g10, s, fl, rl, wl, f, run, cst) = (v[10], v[11], v[12], v[13], v[16], v[17], v[27], v[31] != 0.0);
    let k = |i: usize| c[i - 141];
    if tw < 0.0 {
        return 0;
    }
    if tw < b[0] {
        return if m > 1500.0 { 2 } else { 1 };
    }
    if m > b[1] && tw < 14.0 {
        return 2;
    }
    if cst && tc >= 18.0 && m < 80.0 && rl < 80.0 && ai > k(141) {
        return 15;
    }
    if tw > 8.0 && ((fl > b[2] && ai > k(142)) || (wl > b[3] && rl < 120.0)) {
        return 14;
    }
    if ai < b[4] {
        return if t < b[5] || tc < 0.0 { 9 } else { 10 };
    }
    if s < -k(143) && run >= 2.0 && tc > 0.0 && tc < 17.0 {
        return 7;
    }
    let hot = tc >= b[6];
    if mi < b[7] {
        return if hot || t >= 21.0 { 11 } else { 6 };
    }
    if hot {
        return if run <= 1.0 && mi > b[8] && f < k(144) {
            13
        } else if mi > k(145) && f < k(146) {
            12
        } else {
            11
        };
    }
    if s < -k(147) && run >= 3.0 && tc > 0.0 {
        return 7;
    }
    if tc < b[9] && (g10 < 4.0 || (tc < -12.0 && g10 < 5.0)) {
        return if mi < k(148) { 6 } else { 3 };
    }
    if mi < b[10] || (mi < k(149) && f > k(150)) {
        return 6;
    }
    if p > b[11] && amp < 14.0 && tc > -2.0 && tw < 23.0 && run == 0.0 {
        return 5;
    }
    if tc >= 5.0 && tw >= 21.0 {
        8
    } else {
        4
    }
}
// k = __C[1437..=1446]; out = xs(60), T(60)
#[no_mangle]
pub unsafe extern "C" fn hp_ebm_solve(k: *const f64, out: *mut f64) {
    const M: usize = 60;
    let k = std::slice::from_raw_parts(k, 10);
    let q = 340.0;
    let (a0, bb, dd) = (k[0], k[1], k[2]);
    let dx = 1.0 / M as f64;
    let mut xs = [0.0; M];
    let mut t = [0.0; M];
    for i in 0..M {
        xs[i] = (i as f64 + k[7]) * dx;
        t[i] = 15.0 - 48.0 * xs[i].powf(4.0);
    }
    for _ in 0..200 {
        let (mut a, mut b, mut c, mut d, mut cp, mut dp, mut nt) =
            ([0.0; M], [0.0; M], [0.0; M], [0.0; M], [0.0; M], [0.0; M], [0.0; M]);
        for i in 0..M {
            let xl = i as f64 * dx;
            let xr = (i + 1) as f64 * dx;
            let wl = if i > 0 { dd * (1.0 - xl * xl) / (dx * dx) } else { 0.0 };
            let wr = if i < M - 1 { dd * (1.0 - xr * xr) / (dx * dx) } else { 0.0 };
            let u = ((-10.0 - t[i]) / 2.0 + k[4]).min(1.0).max(0.0);
            let al = k[5] + k[6] * u * u * (3.0 - 2.0 * u);
            let sun = 1.0 - k[3] * (3.0 * xs[i] * xs[i] - 1.0) / 2.0;
            a[i] = -wl;
            c[i] = -wr;
            b[i] = bb + wl + wr;
            d[i] = q * sun * (1.0 - al) - a0;
        }
        cp[0] = c[0] / b[0];
        dp[0] = d[0] / b[0];
        for i in 1..M {
            let m = b[i] - a[i] * cp[i - 1];
            cp[i] = c[i] / m;
            dp[i] = (d[i] - a[i] * dp[i - 1]) / m;
        }
        nt[M - 1] = dp[M - 1];
        for i in (0..M - 1).rev() {
            nt[i] = dp[i] - cp[i] * nt[i + 1];
        }
        let mut df = 0.0f64;
        for i in 0..M {
            df = df.max((nt[i] - t[i]).abs());
            t[i] += k[8] * (nt[i] - t[i]);
        }
        if df < k[9] {
            break;
        }
    }
    for i in 0..M {
        *out.add(i) = xs[i];
        *out.add(M + i) = t[i];
    }
}
// k = __C[1417..=1426]; input = [hops, flow, slope, h, riverH] * count
pub(crate) unsafe extern "C" fn hp_floodplain(
    input: *const f64,
    count: usize,
    k: *const f64,
    qmin: f64,
    qmax: f64,
    level: f64,
    out: *mut f64,
) {
    let k = std::slice::from_raw_parts(k, 10);
    let lq = (qmax / qmin.max(k[0])).max(2.0).ln();
    let ss = |a: f64, b: f64, x: f64| {
        let t = ((x - a) / (b - a)).min(1.0).max(0.0);
        t * t * (3.0 - 2.0 * t)
    };
    for i in 0..count {
        let r = std::slice::from_raw_parts(input.add(i * 5), 5);
        let prx = [1.0, k[1], k[2]][r[0] as usize];
        let qf = ((r[1].max(qmin) / qmin).ln() / lq).min(1.0).max(0.0);
        let dh = (r[3] - r[4]).max(0.0) * level;
        let flat = 1.0 - ss(k[3], 3.0, dh);
        let slf = 1.0 - ss(k[4], k[5], r[2]);
        *out.add(i) = prx * (k[6] + k[7] * qf) * flat * (k[8] + k[9] * slf);
    }
}

// 범람원: 강 그래프(RG_OUT, RG_SLOPE)와 생성 결과(WORLD_STORE)에서 바로 계산
#[no_mangle]
pub unsafe extern "C" fn hp_rg_floodplain(n: usize, nc: usize, cst: *const f64, level: f64, out: *mut f64) {
    let rg = RG_OUT.lock().expect("river graph output mutex poisoned");
    let slope = RG_SLOPE.lock().expect("river slope mutex poisoned");
    let w: Vec<Vec<f64>> = WORLD_STORE.lock().expect("world store mutex poisoned").iter().map(Col::wide).collect();
    let (land, ht, lk) = (&w[27], &w[33], &w[35]);
    let t = &rg[5 * nc..rg.len() - 1];
    let col = |j: usize, i: usize| t[j * n + 4 + i];
    let h = |i: usize| ht[i] as f32 as f64;
    let mut ids = Vec::new();
    let mut rows: Vec<f64> = Vec::new();
    for i in 0..n {
        let hops = col(4, i) as u8;
        if land[i] == 0.0 || lk[i] != 0.0 || hops > 2 {
            continue;
        }
        let rt = col(5, i) as i32;
        if rt < 0 {
            continue;
        }
        let rt = rt as usize;
        let ms = col(1, rt) as i32;
        if ms < 0 || ms as usize >= slope.len() {
            continue;
        }
        ids.push(i);
        rows.extend_from_slice(&[hops as f64, col(2, rt) as f32 as f64, slope[ms as usize], h(i), h(rt)]);
    }
    let mut r = vec![0.0; ids.len()];
    hp_floodplain(rows.as_ptr(), ids.len(), cst, t[0], t[1], level, r.as_mut_ptr());
    let out = std::slice::from_raw_parts_mut(out, n);
    out.fill(0.0);
    for (j, &i) in ids.iter().enumerate() {
        out[i] = r[j] as f32 as f64
    }
}

// 월별 대기: 인접 반대 방향·평균 칸 거리·수송 시간을 만든 뒤 hp_atmos_all 실행 (k[0]=수송속도, 결과 끝 = 평균 칸 거리 km)

// 기후 v3 타일 입력 12칸 조립 (해발 m, 좌표, 위도 평균 기온, ca, cd, 비, 습도, 범람, 지하수, 유출)
pub(crate) unsafe extern "C" fn hp_climate_inputs(
    v: *const f64,
    ht: *const f64,
    ca: *const f64,
    cd: *const f64,
    rain: *const f64,
    hum: *const f64,
    fp: *const f64,
    gw: *const f64,
    rw: *const f64,
    c: *const f64,
    sea: f64,
    tmp: f64,
    n: usize,
    out: *mut f64,
) {
    let c = std::slice::from_raw_parts(c, 2030);
    let zonal = zonal_fn(c, tmp);
    let o = std::slice::from_raw_parts_mut(out, 12 * n);
    for i in 0..n {
        let h = *ht.add(i);
        let m = elevation_m(h, sea, c);
        let p = [*v.add(3 * i), *v.add(3 * i + 1), *v.add(3 * i + 2)];
        o[12 * i..12 * i + 12].copy_from_slice(&[
            m,
            p[0],
            p[1],
            p[2],
            zonal(p[1]),
            *ca.add(i),
            *cd.add(i),
            *rain.add(i),
            *hum.add(i),
            *fp.add(i),
            *gw.add(i),
            *rw.add(i),
        ]);
    }
}

// 바이옴 분류: 기후 저장소(타일당 48칸)에서 분류에 쓰는 16칸을 골라 hp_biome 에 넘김
#[no_mangle]
pub unsafe extern "C" fn hp_bio_stored(ids: *const f64, m: usize, p: *const f64, out: *mut f64) {
    let c = CLIM.lock().expect("climate store mutex poisoned");
    let mut f = Vec::with_capacity(16 * m);
    for j in 0..m {
        let i = *ids.add(j) as usize;
        let r = &c.1[48 * i..48 * i + 48];
        for q in [4, 5, 1, 0, 7, 8, 17, 31, 13, 12, 16, 11, 27, 10, 3, 2] {
            f.push(if q == 31 {
                if r[q] != 0.0 && !r[q].is_nan() {
                    1.0
                } else {
                    0.0
                }
            } else {
                r[q]
            });
        }
    }
    hp_biome(f.as_ptr(), p, m, out);
}

// 위도별 평균 기온 (JS zonalT 와 같은 식)
pub(crate) fn zonal_fn(c: &[f64], tmp: f64) -> impl Fn(f64) -> f64 {
    let mut e = [0.0f64; 120];
    unsafe { hp_ebm_solve(c[1437..].as_ptr(), e.as_mut_ptr()) };
    let off = c[1447];
    move |y: f64| {
        let (xs, t) = e.split_at(60);
        let x = y.abs().min(1.0);
        if x <= xs[0] {
            return t[0] + tmp;
        }
        if x >= xs[59] {
            return t[59] + tmp;
        }
        let j = ((x * 60.0 - off).ceil().max(1.0) as usize).min(59);
        let u = (x - xs[j - 1]) / (xs[j] - xs[j - 1]);
        t[j - 1] + (t[j] - t[j - 1]) * u + tmp
    }
}
// 타일 기온(ref)과 바다 칸의 위도 평균 대비 편차(oc)

// 화재 모의: 기후 저장소의 mi(8), g10(10), fire(17)로 입력을 만들어 hp_fire_sim 실행
#[no_mangle]
pub unsafe extern "C" fn hp_fire_run(
    kind: *const f64,
    lk: *const f64,
    oa: *const f64,
    m: usize,
    n: usize,
    out: *mut f64,
) {
    let c = CLIM.lock().expect("climate store mutex poisoned");
    let ss = |a: f64, b: f64, x: f64| {
        let t = ((x - a) / (b - a)).max(0.0).min(1.0);
        t * t * (3.0 - 2.0 * t)
    };
    let mut f = vec![0.0f32; n];
    let mut mx = vec![0.0f32; n];
    let mut cov = vec![0.0f32; n];
    let mut cnt = vec![0.0f32; n];
    for i in 0..n {
        if *kind.add(i) > 1.0 && *lk.add(i) == 0.0 {
            let r = &c.1[48 * i..48 * i + 48];
            mx[i] = (ss(0.12, 0.8, r[8]) * ss(0.0, 4.0, r[10])) as f32;
            f[i] = r[17] as f32;
        }
    }
    let mut a: Vec<i32> = (0..n + 1 + m).map(|i| *oa.add(i) as i32).collect();
    hp_fire_sim(n, f.as_mut_ptr(), mx.as_mut_ptr(), a.as_mut_ptr(), m, cov.as_mut_ptr(), cnt.as_mut_ptr());
    for i in 0..n {
        *out.add(i) = cov[i] as f64;
        *out.add(n + i) = cnt[i] as f64;
    }
}

// 호수 수온: 아직 계산 안 된 호수 칸 전부를 한 번에 채움 (y 가 NaN 이면 위도 대체값 없음)
#[no_mangle]
pub unsafe extern "C" fn hp_lake_fill(
    off: *const f64,
    adj: *const f64,
    ht: *const f64,
    lk: *const f64,
    held: *const f64,
    p: *const f64,
    c: *const f64,
    m: usize,
    n: usize,
    i: usize,
    has: u32,
    y: f64,
    tmp: f64,
    out: *mut f64,
) {
    let c = std::slice::from_raw_parts(c, 2030);
    let s = CLIM.lock().expect("climate store mutex poisoned");
    let mut ct = vec![f64::NAN; n];
    let mut cm = vec![f64::NAN; n];
    if has != 0 {
        for k in 0..n {
            ct[k] = s.1[48 * k + 1];
            cm[k] = s.1[48 * k];
        }
    }
    let o = std::slice::from_raw_parts_mut(out, n);
    o.copy_from_slice(std::slice::from_raw_parts(held, n));
    let mut want = vec![i as f64];
    for k in 0..n {
        if *lk.add(k) != 0.0 && k != i && o[k].is_nan() {
            want.push(k as f64);
        }
    }
    let mut r = vec![0.0; want.len()];
    hp_lake_temp(off, adj, ht, ct.as_ptr(), cm.as_ptr(), lk, want.as_ptr(), p, m, n, want.len(), r.as_mut_ptr());
    for (q, &u) in want.iter().enumerate() {
        let u = u as usize;
        let mut v = r[q];
        if u == i {
            if v.is_nan() && !y.is_nan() {
                let (sea, lapse, h) = (*p, *p.add(1), *ht.add(i));
                let ml = if h <= sea + *p.add(2) {
                    0.0
                } else {
                    let t = ((h - sea - *p.add(3)) / (1.0 - sea - *p.add(4))).min(1.0);
                    7500.0 * t * t
                };
                v = zonal_fn(c, tmp)(y) - lapse * ml / 1000.0;
            }
            if v.is_nan() {
                v = 0.0;
            }
        }
        o[u] = v as f32 as f64;
    }
}

// ===== heatBalance port: 36-band energy balance + tile downscaling. out = t[12n], z[2*12*36], err =====

// ===== monthlyAtmos port: one year (12 months) of steady-state vapour transport. out = t,w,rh,p,e[60n], O,W,P[3n], res[12], iters[12] =====

// ===== soil water, snow, vegetation, fire: one year. Values kept at f32 precision like the former Float32Array state =====

// ===== routeWater: depression-filled drainage + monthly discharge. out = flow[12n], lake[12n], persist, flood, wet[n], riverErr =====

// ===== tree(carve): uplift smoothing, channel seeding, stream power, creep, valley dissection. out = ch,recv,acc,pri,order,U[6k], count =====
pub(crate) unsafe extern "C" fn hp_carve(
    off: *const f64,
    adj: *const f64,
    ch_in: *const f64,
    ch_0: *const f64,
    jt: *const f64,
    rw: *const f64,
    u_in: *const f64,
    vh: *const f64,
    cent: *const f64,
    p: *const f64,
    m_adj: usize,
    k: usize,
    out: *mut f64,
) {
    use std::slice::from_raw_parts as sl;
    let (off, adj, ch_0, jt, rw, vh, cent, p) =
        (sl(off, k + 1), sl(adj, m_adj), sl(ch_0, k), sl(jt, k), sl(rw, k), sl(vh, k), sl(cent, 3 * k), sl(p, 23));
    let (sea, eps, iters, isp_k, ero_m, vol_res, isp_u) = (p[0], p[1], p[2] as usize, p[3], p[4], p[5], p[6]);
    let seed = p[7] as i64 as u32;
    let (up_sm, v_rough, creep_n, v_depth, v_min) = (p[8] as usize, p[9], p[10] as usize, p[11], p[12]);
    let c = &p[13..];
    let mut ch: Vec<f32> = sl(ch_in, k).iter().map(|&x| x as f32).collect();
    let mut u: Vec<f64> = sl(u_in, k).to_vec();
    let kc: Vec<f64> = (0..k)
        .map(|i| {
            (c[0]
                + c[1] * vn(cent[3 * i] * 3.0 + 21.0, cent[3 * i + 1] * 3.0 + 21.0, cent[3 * i + 2] * 3.0 + 21.0, seed))
                as f32 as f64
        })
        .collect();
    // 힙 항목은 (f32,u32) 8바이트. 넣는 값은 전부 f32 로 정확히 표현되므로 비교 결과가 f64 때와 같다.
    // pop 은 바닥까지 내린 뒤 올리는 방식. 표준 sift-down 과 배열 배치가 완전히 같아 동점 처리 순서도 그대로다.
    // (FIFO 를 섞으면 동점 순서가 바뀌어 지형이 달라지므로 쓰지 않는다)
    fn push(h: &mut Vec<(f32, u32)>, p: f32, id: usize) {
        let mut i = h.len();
        h.push((p, id as u32));
        while i > 0 {
            let q = (i - 1) >> 1;
            if h[q].0 <= p {
                break;
            }
            h[i] = h[q];
            i = q
        }
        h[i] = (p, id as u32);
    }
    fn pop(h: &mut Vec<(f32, u32)>) -> usize {
        let top = h[0].1;
        let last = h.pop().unwrap();
        let n = h.len();
        if n > 0 {
            let mut i = 0;
            let mut c = 1;
            while c + 1 < n {
                c += (h[c + 1].0 < h[c].0) as usize;
                h[i] = h[c];
                i = c;
                c = 2 * i + 1;
            }
            if c < n {
                h[i] = h[c];
                i = c;
            }
            while i > 0 {
                let q = (i - 1) >> 1;
                if h[q].0 < last.0 {
                    break;
                }
                h[i] = h[q];
                i = q
            }
            h[i] = last
        }
        top as usize
    }
    // f64 로 넘어온 인접 목록은 한 번만 정수로 바꿔 둔다
    let adj: Vec<u32> = adj.iter().map(|&x| x as u32).collect();
    let off: Vec<u32> = off.iter().map(|&x| x as u32).collect();
    let nb = |i: usize| off[i] as usize..off[i + 1] as usize;
    for _ in 0..up_sm {
        let u2 = u.clone();
        for i in 0..k {
            let mut s = 0.0;
            for e in nb(i) {
                s += u2[adj[e] as usize];
            }
            let len = nb(i).len().max(1) as f64;
            u[i] = (c[2] * u2[i] + c[3] * s / len) as f32 as f64;
        }
    }
    for i in 0..k {
        let hr = (ch[i] as f64 - sea) / (1.0 - sea);
        if hr > 0.12 {
            let q = [cent[3 * i], cent[3 * i + 1], cent[3 * i + 2]];
            ch[i] = (ch[i] as f64
                + v_rough
                    * (1.0 - sea)
                    * ((hr - 0.12) * 3.0).min(1.0)
                    * (fbm3(q[0] * 45.0 + 7.0, q[1] * 45.0 + 3.0, q[2] * 45.0 + 9.0, seed) - 0.5))
                as f32;
        }
    }
    let (mut recv, mut acc, mut pri, mut order) =
        (vec![-1i32; k], vec![0f32; k], vec![0f32; k], Vec::<usize>::with_capacity(k));
    let mut hp = Vec::new();
    let mut drain = |base: &[f32],
                     key: Option<&[f32]>,
                     recv: &mut Vec<i32>,
                     acc: &mut Vec<f32>,
                     pri: &mut Vec<f32>,
                     order: &mut Vec<usize>| {
        let mut vis = vec![false; k];
        order.clear();
        for i in 0..k {
            recv[i] = -1;
            pri[i] = 0.0;
            acc[i] = rw[i] as f32;
            if (base[i] as f64) < sea {
                vis[i] = true;
                pri[i] = base[i];
                push(&mut hp, base[i], i);
            }
        }
        while !hp.is_empty() {
            let c = pop(&mut hp);
            order.push(c);
            for s in nb(c) {
                let m = adj[s] as usize;
                if !vis[m] {
                    vis[m] = true;
                    recv[m] = c as i32;
                    pri[m] = match key {
                        Some(q) => q[m],
                        None => (base[m] as f64).max(pri[c] as f64 + eps) as f32,
                    };
                    push(&mut hp, pri[m], m);
                }
            }
        }
        for &c in order.iter().rev() {
            let r = recv[c];
            if r >= 0 {
                let r = r as usize;
                acc[r] = (acc[r] as f64 + acc[c] as f64) as f32;
            }
        }
    };
    if iters == 0 {
        let base: Vec<f32> = ch_0.iter().map(|&x| x as f32).collect();
        let key: Vec<f32> = (0..k).map(|i| (ch_0[i] + jt[i]) as f32).collect();
        drain(&base, Some(&key), &mut recv, &mut acc, &mut pri, &mut order);
    }
    for _ in 0..iters {
        let base = ch.clone();
        drain(&base, None, &mut recv, &mut acc, &mut pri, &mut order);
        for &c in &order {
            let r = recv[c];
            if r < 0 || ch[c] as f64 <= sea {
                continue;
            }
            let r = r as usize;
            let len =
                hyp3([cent[3 * c] - cent[3 * r], cent[3 * c + 1] - cent[3 * r + 1], cent[3 * c + 2] - cent[3 * r + 2]])
                    .max(1e-6);
            let f = isp_k * kc[c] * (acc[c] as f64 / k as f64).powf(ero_m)
                / len
                / (1.0 + vol_res * (vh[c].max(0.0) * 20.0).min(1.0));
            let hh = ch[c] as f64 + isp_u * u[c];
            let hr = (ch[r] as f64).max(sea);
            ch[c] = (if hh > hr { (hh + f * hr) / (1.0 + f) } else { hh }) as f32;
        }
    }
    for _ in 0..creep_n {
        let er = ch.clone();
        for i in 0..k {
            let r = recv[i];
            if r < 0 {
                continue;
            }
            let e = er[i] as f64;
            let (mut avg, mut slope) = (0.0f64, 0.0f64);
            for s in nb(i) {
                let h = er[adj[s] as usize] as f64;
                avg += h;
                slope = slope.max((e - h).abs());
            }
            avg /= nb(i).len().max(1) as f64;
            let creep = c[4].min(c[5] + c[6] * (slope * 8.0).min(1.0));
            let qn = (acc[i] as f64 / (k as f64 * c[7]).max(1.0)).sqrt().min(1.0);
            let low = 1.0 - ((e - er[r as usize] as f64).max(0.0) * 18.0).min(1.0);
            ch[i] = (sea + c[8]).max(e + creep * (avg - e) + c[9] * qn * low) as f32;
        }
    }
    if v_depth > 0.0 {
        let base = ch.clone();
        drain(&base, None, &mut recv, &mut acc, &mut pri, &mut order);
        let mut v = vec![0f32; k];
        for i in 0..k {
            let a = acc[i] as f64;
            if a < v_min {
                continue;
            }
            let h = ch[i] as f64;
            let hv = (h - sea) / (1.0 - sea);
            if hv <= 0.12 {
                continue;
            }
            let d = v_depth
                * (h - sea)
                * ((hv - 0.12) * 4.0).min(1.0)
                * (0.45 + 0.55 * (a / v_min).ln() / 40f64.ln()).min(1.0);
            v[i] = (v[i] as f64).max(d) as f32;
            for s in nb(i) {
                let w = adj[s] as usize;
                v[w] = (v[w] as f64).max(0.4 * d) as f32;
            }
        }
        for i in 0..k {
            if v[i] > 0.0 {
                ch[i] = (sea + 0.002).max(ch[i] as f64 - v[i] as f64) as f32;
            }
        }
    }
    let o = std::slice::from_raw_parts_mut(out, 6 * k + 1);
    for i in 0..k {
        o[i] = ch[i] as f64;
        o[k + i] = recv[i] as f64;
        o[2 * k + i] = acc[i] as f64;
        o[3 * k + i] = pri[i] as f64;
        o[4 * k + i] = if i < order.len() { order[i] as f64 } else { 0.0 };
        o[5 * k + i] = u[i];
    }
    o[6 * k] = order.len() as f64;
}

// ===== fuRunoff: runoff per corner. out = rw[k], mean =====
pub(crate) unsafe extern "C" fn hp_fu_runoff(
    q: *const f64,
    h: *const f64,
    f: *const f64,
    ch: *const f64,
    p: *const f64,
    n: usize,
    k: usize,
    out: *mut f64,
) {
    use std::slice::from_raw_parts as sl;
    let (q, h, f, ch, p) = (sl(q, n), sl(h, n), sl(f, 3 * k), sl(ch, k), sl(p, 7));
    let o = std::slice::from_raw_parts_mut(out, k + 1);
    let sea = p[0];
    let mut ro = vec![0f32; n];
    let (mut c, mut s) = (0usize, 0.0f64);
    for i in 0..n {
        if h[i] >= sea {
            c += 1;
            ro[i] = q[i] as f32;
            s += ro[i] as f64;
        }
    }
    let mut mean = s / if c > 0 { c as f64 } else { 1.0 };
    if mean == 0.0 || mean.is_nan() {
        mean = 1.0;
    }
    for i in 0..n {
        ro[i] = (p[1] * (ro[i] as f64 / mean).powf(p[2])) as f32;
    }
    let (mut sr, mut cn) = (0.0f64, 0usize);
    for i in 0..k {
        let a = f[3 * i] as usize;
        let b = f[3 * i + 1] as usize;
        let d = f[3 * i + 2] as usize;
        let v = (p[3]
            + (ro[a] as f64 + ro[b] as f64 + ro[d] as f64) / 3.0
            + p[4] * ((ch[i] - sea) / (1.0 - sea) / p[5]).min(1.0).max(0.0).powf(p[6])) as f32;
        o[i] = v as f64;
        if ch[i] >= sea {
            sr += v as f64;
            cn += 1;
        }
    }
    let sc = cn as f64 / if sr != 0.0 { sr } else { 1.0 };
    for i in 0..k {
        o[i] = (o[i] * sc) as f32 as f64;
    }
    o[k] = mean;
}
