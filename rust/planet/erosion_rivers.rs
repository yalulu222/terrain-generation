use crate::core_defs::{cross, fd_cos, fd_exp, fd_sin, rnd, sst, v8_hypot3};
use crate::grid::{fbm3, vn};
// ===== calm interiors before erosion: out = ch0[k] =====
pub(crate) unsafe extern "C" fn hp_calm(
    off: *const f64,
    adj: *const f64,
    f: *const f64,
    stv: *const f64,
    ch0: *const f64,
    sea: f64,
    n: usize,
    k: usize,
    m_adj: usize,
    out: *mut f64,
) {
    use std::slice::from_raw_parts as sl;
    let (off, adj, f, stv) = (sl(off, k + 1), sl(adj, m_adj), sl(f, 3 * k), sl(stv, n));
    let o = std::slice::from_raw_parts_mut(out, k);
    o.copy_from_slice(sl(ch0, k));
    for _ in 0..4 {
        let snap = o.to_vec();
        for i in 0..k {
            if snap[i] <= sea {
                continue;
            }
            let a =
                (stv[f[3 * i] as usize].abs() + stv[f[3 * i + 1] as usize].abs() + stv[f[3 * i + 2] as usize].abs())
                    / 3.0;
            let t = ((a - 0.1) / (0.35 - 0.1)).max(0.0).min(1.0);
            let calm = 1.0 - t * t * (3.0 - 2.0 * t);
            if !(calm > 0.0) {
                continue;
            }
            let (s0, s1) = (off[i] as usize, off[i + 1] as usize);
            let mut sum = 0.0;
            for e in s0..s1 {
                sum += sea.max(snap[adj[e] as usize]);
            }
            o[i] = (sea + 1e-4).max(snap[i] + 0.6 * calm * (sum / (s1 - s0) as f64 - snap[i])) as f32 as f64;
        }
    }
}

// ===== talus slumping + alluvial deposition (if a tree exists), then plain flattening. out = ch[k] =====
pub(crate) unsafe extern "C" fn hp_settle(
    off: *const f64,
    adj: *const f64,
    ch: *const f64,
    recv: *const f64,
    acc: *const f64,
    order: *const f64,
    vh: *const f64,
    p: *const f64,
    m_adj: usize,
    n_order: usize,
    k: usize,
    out: *mut f64,
) {
    use std::slice::from_raw_parts as sl;
    let (off, adj, vh, p) = (sl(off, k + 1), sl(adj, m_adj), sl(vh, k), sl(p, 15));
    let o = std::slice::from_raw_parts_mut(out, k);
    o.copy_from_slice(sl(ch, k));
    let sea = p[0];
    let r32 = |x: f64| x as f32 as f64;
    if p[13] != 0.0 {
        let (recv, acc, order) = (sl(recv, k), sl(acc, k), sl(order, n_order));
        let mut d: Vec<f64> = (0..k)
            .filter_map(|i| {
                let r = recv[i];
                if r >= 0.0 && o[i] > sea && o[r as usize] > sea {
                    Some((o[i] - o[r as usize]).abs())
                } else {
                    None
                }
            })
            .collect();
        if !d.is_empty() {
            let at = (p[1] * (d.len() - 1) as f64).floor() as usize;
            let talus = *d.select_nth_unstable_by(at, |a, b| a.total_cmp(b)).1;
            for _ in 0..p[2] as usize {
                let snap = o.to_vec();
                for i in 0..k {
                    if snap[i] <= sea || vh[i] > p[4] {
                        continue;
                    }
                    for e in off[i] as usize..off[i + 1] as usize {
                        let r = adj[e] as usize;
                        if snap[r] <= sea || vh[r] > p[5] {
                            continue;
                        }
                        let ex = snap[i] - snap[r] - talus;
                        if ex > 0.0 {
                            o[i] = r32(o[i] - p[3] * ex);
                            o[r] = r32(o[r] + p[3] * ex);
                        }
                    }
                }
            }
            let mut load = vec![0.0f64; k];
            for &c in order.iter().rev() {
                let c = c as usize;
                let r = recv[c];
                if r < 0.0 || o[c] <= sea {
                    continue;
                }
                let r = r as usize;
                let drop = (o[c] - o[r]).max(0.0);
                let cap = drop * (1.0 + 8.0 * (acc[c] / k as f64).sqrt());
                load[c] = r32(load[c] + p[6] * drop);
                if load[c] > cap && vh[c] <= p[7] {
                    let t = ((o[c] - sea - p[10]) / (p[11] - p[10])).max(0.0).min(1.0);
                    let dep = p[8].min(p[9] * (load[c] - cap)) * (1.0 - t * t * (3.0 - 2.0 * t));
                    o[c] = r32(o[c] + dep);
                    load[c] = r32(load[c] - dep);
                }
                load[r] = r32(load[r] + load[c]);
            }
        }
    }
    let (pt_max, plain_f) = (p[12], p[14]);
    for i in 0..k {
        let t = (o[i] - sea) / (1.0 - sea);
        if t > 0.0 && t < pt_max {
            o[i] = r32(sea + (1.0 - sea) * pt_max * (t / pt_max).powf(plain_f));
        }
    }
}

// ===== pit fill (erosion off). out = new height for filled corners, NaN elsewhere =====
pub(crate) unsafe extern "C" fn hp_pit_fill(
    off: *const f64,
    adj: *const f64,
    ch: *const f64,
    sea: f64,
    min: f64,
    m_adj: usize,
    k: usize,
    out: *mut f64,
) {
    use std::slice::from_raw_parts as sl;
    let (off, adj, ch) = (sl(off, k + 1), sl(adj, m_adj), sl(ch, k));
    let o = std::slice::from_raw_parts_mut(out, k);
    o.fill(f64::NAN);
    fn push(h: &mut Vec<(f64, usize)>, p: f64, id: usize) {
        let mut i = h.len();
        h.push((p, id));
        while i > 0 {
            let q = (i - 1) >> 1;
            if h[q].0 <= p {
                break;
            }
            h[i] = h[q];
            i = q
        }
        h[i] = (p, id);
    }
    fn pop(h: &mut Vec<(f64, usize)>) -> usize {
        let top = h[0].1;
        let last = h.pop().unwrap();
        let n = h.len();
        if n > 0 {
            let mut i = 0;
            loop {
                let mut c = 2 * i + 1;
                if c >= n {
                    break;
                }
                if c + 1 < n && h[c + 1].0 < h[c].0 {
                    c += 1
                }
                if last.0 <= h[c].0 {
                    break;
                }
                h[i] = h[c];
                i = c
            }
            h[i] = last
        }
        top
    }
    let comp = |start: usize, ok: &dyn Fn(usize) -> bool, mark: &mut [bool]| {
        let mut q = vec![start];
        mark[start] = true;
        let mut i = 0;
        while i < q.len() {
            let c = q[i];
            for e in off[c] as usize..off[c + 1] as usize {
                let v = adj[e] as usize;
                if !mark[v] && ok(v) {
                    mark[v] = true;
                    q.push(v);
                }
            }
            i += 1;
        }
        q
    };
    let (mut pri, mut seen, mut done, mut hp) = (vec![0f32; k], vec![false; k], vec![false; k], Vec::new());
    for i in 0..k {
        if ch[i] < sea && !done[i] {
            let s = comp(i, &|v| ch[v] < sea, &mut done);
            if s.len() as f64 >= min {
                for v in s {
                    seen[v] = true;
                    pri[v] = ch[v] as f32;
                    push(&mut hp, ch[v], v);
                }
            }
        }
    }
    while !hp.is_empty() {
        let c = pop(&mut hp);
        for e in off[c] as usize..off[c + 1] as usize {
            let v = adj[e] as usize;
            if !seen[v] {
                seen[v] = true;
                pri[v] = ch[v].max(pri[c] as f64 + 1e-6) as f32;
                push(&mut hp, pri[v] as f64, v);
            }
        }
    }
    let pit = |v: usize| seen[v] && pri[v] as f64 - ch[v] > 2e-6;
    let mut mark = vec![false; k];
    for i in 0..k {
        if pit(i) && !mark[i] {
            let s = comp(i, &pit, &mut mark);
            if (s.len() as f64) < min {
                for v in s {
                    o[v] = pri[v] as f64;
                }
            }
        }
    }
}

// ===== river chains. out = count, offsets[k+1], points[2k] =====
pub(crate) unsafe extern "C" fn hp_chains(rv: *const f64, mc: *const f64, k: usize, out: *mut f64) {
    use std::slice::from_raw_parts as sl;
    let (rv, mc) = (sl(rv, k), sl(mc, k));
    let o = std::slice::from_raw_parts_mut(out, 3 * k + 2);
    let mut has = vec![false; k];
    for i in 0..k {
        if rv[i] >= 0.0 {
            has[rv[i] as usize] = true;
        }
    }
    let (mut n, mut at) = (0usize, 0usize);
    let base = k + 2;
    o[1] = 0.0;
    for s in 0..k {
        if rv[s] < 0.0 || has[s] {
            continue;
        }
        let mut x = s;
        o[base + at] = s as f64;
        at += 1;
        loop {
            let y = rv[x] as usize;
            o[base + at] = y as f64;
            at += 1;
            if rv[y] < 0.0 || mc[y] != x as f64 {
                break;
            }
            x = y;
        }
        n += 1;
        o[1 + n] = at as f64;
    }
    o[0] = n as f64;
}
// ===== river delta distributaries. out = ch[k] | acc[k] | topo[k] | outs[5k] | delta tiles[n] | ng, groups... =====
pub(crate) unsafe extern "C" fn hp_delta(
    off: *const f64,
    adj: *const f64,
    f: *const f64,
    cent: *const f64,
    ch: *const f64,
    u: *const f64,
    rv: *const f64,
    recv: *const f64,
    order: *const f64,
    acc: *const f64,
    mc: *const f64,
    rw: *const f64,
    land: *const f64,
    lk0: *const f64,
    p: *const f64,
    m_adj: usize,
    n_order: usize,
    n: usize,
    k: usize,
    out: *mut f64,
    out_len: usize,
) {
    use std::slice::from_raw_parts as sl;
    let (off, adj, f, cent, u, rv, recv, order, acc, mc, rw) = (
        sl(off, k + 1),
        sl(adj, m_adj),
        sl(f, 3 * k),
        sl(cent, 3 * k),
        sl(u, k),
        sl(rv, k),
        sl(recv, k),
        sl(order, n_order),
        sl(acc, k),
        sl(mc, k),
        sl(rw, k),
    );
    let (land, lk0, p) = (sl(land, n), sl(lk0, n), sl(p, 10));
    let o = std::slice::from_raw_parts_mut(out, out_len);
    let (sea, smin, plain_max, shelf_max, c78, c79, c80, c81, oklat) =
        (p[0], p[1], p[2], p[3], p[4], p[5], p[6], p[7], p[9]);
    let mut ch: Vec<f32> = sl(ch, k).iter().map(|&x| x as f32).collect();
    let nb = |c: usize| &adj[off[c] as usize..off[c + 1] as usize];
    let tiles = |c: usize| [f[3 * c] as usize, f[3 * c + 1] as usize, f[3 * c + 2] as usize];
    let wet_sea = |c: usize| tiles(c).iter().any(|&t| land[t] == 0.0);
    let ok_edge = |a: usize, b: usize| {
        if cent[3 * a + 1].abs().max(cent[3 * b + 1].abs()) > oklat {
            return false;
        }
        let fb = tiles(b);
        tiles(a).iter().all(|&t| !fb.contains(&t) || (land[t] != 0.0 && lk0[t] == 0.0))
    };
    let mut sed = vec![0f32; k];
    let mut in_rv = vec![false; k];
    for c in 0..k {
        sed[c] = if ch[c] as f64 >= sea { u[c].max(0.0) as f32 } else { 0.0 };
        if rv[c] >= 0.0 {
            in_rv[c] = true;
            in_rv[rv[c] as usize] = true;
        }
    }
    for i in (0..n_order).rev() {
        let c = order[i] as usize;
        if recv[c] >= 0.0 {
            let r = recv[c] as usize;
            sed[r] += sed[c];
        }
    }
    let mut mouths = vec![];
    let mut tot = 0.0f64;
    for c in 0..k {
        if rv[c] >= 0.0 {
            let m = rv[c] as usize;
            if rv[m] < 0.0 && wet_sea(m) {
                mouths.push(c);
                tot += sed[c] as f64;
            }
        }
    }
    let ekm = {
        let (mut s, mut c) = (0.0f64, 0.0f64);
        let step = 1.max(k / 300);
        let mut i = 0;
        while i < k {
            let b = nb(i)[0] as usize;
            s += 2.0
                * (v8_hypot3(
                    cent[3 * i] - cent[3 * b],
                    cent[3 * i + 1] - cent[3 * b + 1],
                    cent[3 * i + 2] - cent[3 * b + 2],
                ) / 2.0)
                    .min(1.0)
                    .asin();
            c += 1.0;
            i += step;
        }
        6371.0 * s / c
    };
    let tot = if tot == 0.0 { 1.0 } else { tot };
    let mut seen = vec![usize::MAX; k];
    let mut cands: Vec<(usize, usize, f64, f64, f64)> = mouths
        .iter()
        .enumerate()
        .map(|(id, &s)| {
            let mut all = vec![s];
            let mut q = vec![s];
            seen[s] = id;
            for _ in 0..3 {
                let mut nx = vec![];
                for &x in &q {
                    for &y in nb(x) {
                        let y = y as usize;
                        if seen[y] != id {
                            seen[y] = id;
                            nx.push(y);
                            all.push(y);
                        }
                    }
                }
                q = nx;
            }
            let (mut pl, mut np, mut sd, mut ns) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
            for &c in &all {
                let h = ch[c] as f64;
                if h >= sea {
                    pl += (h - sea) / (1.0 - sea);
                    np += 1.0;
                } else {
                    sd += (sea - h) / sea;
                    ns += 1.0;
                }
            }
            (
                s,
                rv[s] as usize,
                sed[s] as f64 / tot,
                if np > 0.0 { pl / np } else { 1.0 },
                if ns > 0.0 { sd / ns } else { 1.0 },
            )
        })
        .collect();
    cands.sort_by(|a, b| b.2.partial_cmp(&a.2).unwrap_or(std::cmp::Ordering::Equal));
    let mut used_c = vec![false; k];
    let mut used_t = vec![false; k];
    let (mut par, mut dep, mut src) = (vec![-2i64; k], vec![0usize; k], vec![0usize; k]);
    let mut in_main = vec![false; k];
    // group: main, F0, forks(j, F, flowMain, path)
    let mut groups: Vec<(Vec<usize>, f64, Vec<(usize, f64, f64, Vec<usize>)>)> = vec![];
    for &(ck, cm, share, plain, shelf) in &cands {
        if !(share >= smin && plain <= plain_max && shelf <= shelf_max) {
            continue;
        }
        let lg = (share / smin).ln();
        let nd = (1.0 + (lg / std::f64::consts::LN_2).floor()).min(4.0).max(1.0) as usize;
        let len_km = (300.0 * (1.0 + c79 * lg / std::f64::consts::LN_2)).min(650.0);
        let mxe = ((len_km / ekm + 0.5).floor()).max(2.0) as usize;
        let mut best: Option<(Vec<usize>, Vec<(usize, Vec<usize>, usize)>)> = None;
        for st in 2..=mxe {
            let mut main = std::collections::VecDeque::from(vec![cm, ck]);
            for _ in 0..st {
                let up = mc[main[0]];
                if up < 0.0 {
                    break;
                }
                main.push_front(up as usize);
            }
            if main.len() < st + 2 {
                break;
            }
            let main: Vec<usize> = main.into();
            let l = main.len();
            let mut touched = vec![];
            let mut q = vec![];
            let mut terms = vec![];
            let h_lim = ch[main[0]] as f64 + c78;
            for &c in &main {
                in_main[c] = true;
            }
            for j in 0..l - 1 {
                let c = main[j];
                par[c] = -1;
                dep[c] = 0;
                src[c] = j;
                q.push(c);
                touched.push(c);
            }
            let mut qi = 0;
            while qi < q.len() {
                let a = q[qi];
                qi += 1;
                let du = dep[a];
                if du >= mxe {
                    continue;
                }
                for &w in nb(a) {
                    let w = w as usize;
                    if par[w] != -2 || in_main[w] || used_c[w] || !ok_edge(a, w) {
                        continue;
                    }
                    let sea_end = wet_sea(w);
                    let h = ch[w] as f64;
                    if !sea_end && (in_rv[w] || h > h_lim || h < sea) {
                        continue;
                    }
                    par[w] = a as i64;
                    dep[w] = du + 1;
                    src[w] = src[a];
                    touched.push(w);
                    if sea_end {
                        terms.push(w)
                    } else {
                        q.push(w)
                    }
                }
            }
            terms.sort_by(|&a, &b| dep[a].cmp(&dep[b]).then(src[a].cmp(&src[b])));
            let mut chosen: Vec<(usize, Vec<usize>, usize)> = vec![];
            for &t in &terms {
                if chosen.len() >= nd || used_t[t] {
                    continue;
                }
                let sj = src[t];
                if chosen.iter().any(|c| c.0 == sj) {
                    continue;
                }
                if nb(t).iter().any(|&y| {
                    let y = y as usize;
                    used_t[y] || y == cm || chosen.iter().any(|c| c.2 == y)
                }) {
                    continue;
                }
                let mut path = vec![];
                let mut x = t as i64;
                while x != -1 {
                    path.push(x as usize);
                    x = par[x as usize];
                }
                path.reverse();
                if path.len() < 2 {
                    continue;
                }
                chosen.push((sj, path, t));
            }
            for &c in &touched {
                par[c] = -2;
            }
            for &c in &main {
                in_main[c] = false;
            }
            let got = chosen.len();
            if best.as_ref().map_or(true, |b| got > b.1.len()) {
                best = Some((main, chosen));
            }
            if got >= nd {
                break;
            }
        }
        let Some((main, chosen)) = best else { continue };
        if chosen.is_empty() {
            continue;
        }
        let w0 = 1.0 / (main.len() - 1) as f64;
        let ws: Vec<f64> = chosen.iter().map(|c| 1.0 / (c.0 + c.1.len() - 1) as f64).collect();
        let sw = ws.iter().fold(0.0, |a, b| a + b);
        let f0 = c80.max(w0 / (w0 + sw));
        let fb: Vec<f64> = ws.iter().map(|x| (1.0 - f0) * x / sw).collect();
        let flow: Vec<f64> = (0..main.len() - 1)
            .map(|i| {
                let mut m = f0;
                for (q, c) in chosen.iter().enumerate() {
                    if c.0 > i {
                        m += fb[q];
                    }
                }
                m
            })
            .collect();
        let mut forks = vec![];
        for (q, (j, path, t)) in chosen.into_iter().enumerate() {
            for ix in 1..path.len() - 1 {
                used_c[path[ix]] = true;
            }
            used_t[t] = true;
            forks.push((j, fb[q], flow[j], path));
        }
        groups.push((main, f0, forks));
    }
    let mut outs: Vec<Vec<(usize, f64)>> = (0..k)
        .map(|c| {
            if rv[c] >= 0.0 {
                vec![(rv[c] as usize, 1.0)]
            } else if recv[c] >= 0.0 {
                vec![(recv[c] as usize, 1.0)]
            } else {
                vec![]
            }
        })
        .collect();
    for (main, _, forks) in &groups {
        for (j, fr, fm, path) in forks {
            let s = main[*j];
            let t = fm + fr;
            outs[s] = vec![(main[j + 1], fm / t), (path[1], fr / t)];
            for pj in 1..path.len() - 1 {
                outs[path[pj]] = vec![(path[pj + 1], 1.0)];
            }
            outs[path[path.len() - 1]] = vec![];
        }
    }
    let mut topo = vec![];
    let mut a2: Vec<f32> = acc.iter().map(|&x| x as f32).collect();
    if !groups.is_empty() {
        let mut ind = vec![0i32; k];
        for e in &outs {
            for &(t, _) in e {
                ind[t] += 1;
            }
        }
        let mut stk: Vec<usize> = (0..k).filter(|&c| ind[c] == 0).collect();
        while let Some(c) = stk.pop() {
            topo.push(c);
            for &(t, _) in &outs[c] {
                ind[t] -= 1;
                if ind[t] == 0 {
                    stk.push(t);
                }
            }
        }
        if topo.len() != k {
            groups.clear();
        }
    }
    let at_tiles = 5 * k + 3 * k;
    let mut at = at_tiles + n;
    for t in 0..n {
        o[at_tiles + t] = 0.0;
    }
    if !groups.is_empty() {
        a2 = rw.iter().map(|&x| x as f32).collect();
        for &c in &topo {
            let a = a2[c] as f64;
            for &(t, s) in &outs[c] {
                a2[t] = (a2[t] as f64 + a * s) as f32;
            }
        }
        for (main, _, forks) in &groups {
            for (_, _, _, path) in forks {
                let mut pr = path[0];
                for ix in 1..path.len() {
                    let c = path[ix];
                    let lim = ch[pr] as f64 - c81;
                    if ch[c] as f64 > lim {
                        ch[c] = lim as f32;
                    }
                    pr = c;
                }
            }
            for &c in main[..main.len() - 1].iter().chain(forks.iter().flat_map(|x| x.3.iter())) {
                for t in tiles(c) {
                    if land[t] != 0.0 && lk0[t] == 0.0 {
                        o[at_tiles + t] = 1.0;
                    }
                }
            }
        }
        for c in 0..k {
            o[2 * k + c] = topo[c] as f64;
            let b = 3 * k + 5 * c;
            o[b] = outs[c].len() as f64;
            for (i, &(t, s)) in outs[c].iter().enumerate() {
                o[b + 1 + 2 * i] = t as f64;
                o[b + 2 + 2 * i] = s;
            }
        }
    }
    for c in 0..k {
        o[c] = ch[c] as f64;
        o[k + c] = a2[c] as f64;
    }
    let mut put = |v: f64| {
        o[at] = v;
        at += 1;
    };
    put(groups.len() as f64);
    for (main, f0, forks) in &groups {
        put(main.len() as f64);
        for &c in main {
            put(c as f64);
        }
        put(*f0);
        put(forks.len() as f64);
        for (j, fr, fm, path) in forks {
            put(*j as f64);
            put(*fr);
            put(*fm);
            put(path.len() as f64);
            for &c in path {
                put(c as f64);
            }
        }
    }
}
// ===== river anabranches. out = ch[k] | acc[k] | topo[k] | outs[5k] | nloops, (join, share, len, path...) =====
pub(crate) unsafe extern "C" fn hp_anabranch(
    off: *const f64,
    adj: *const f64,
    f: *const f64,
    cent: *const f64,
    ch: *const f64,
    rv: *const f64,
    recv: *const f64,
    acc: *const f64,
    rw: *const f64,
    land: *const f64,
    lk0: *const f64,
    apex: *const f64,
    blocked: *const f64,
    outs_in: *const f64,
    p: *const f64,
    m_adj: usize,
    has_outs: usize,
    n: usize,
    k: usize,
    out: *mut f64,
    out_len: usize,
) {
    use std::slice::from_raw_parts as sl;
    let (off, adj, f, cent, rv, recv, acc, rw) =
        (sl(off, k + 1), sl(adj, m_adj), sl(f, 3 * k), sl(cent, 3 * k), sl(rv, k), sl(recv, k), sl(acc, k), sl(rw, k));
    let (land, lk0, apex, p) = (sl(land, n), sl(lk0, n), sl(apex, k), sl(p, 14));
    let o = std::slice::from_raw_parts_mut(out, out_len);
    let (sea, oklat) = (p[0], p[13]);
    let c = &p[1..13]; // c[i] = __C[1683+i]
    let mut ch: Vec<f32> = sl(ch, k).iter().map(|&x| x as f32).collect();
    let h = |ch: &Vec<f32>, i: usize| ch[i] as f64;
    let nb = |c: usize| &adj[off[c] as usize..off[c + 1] as usize];
    let ok_edge = |a: usize, b: usize| {
        if cent[3 * a + 1].abs().max(cent[3 * b + 1].abs()) > oklat {
            return false;
        }
        let fb = &f[3 * b..3 * b + 3];
        f[3 * a..3 * a + 3].iter().all(|&t| !fb.contains(&t) || (land[t as usize] != 0.0 && lk0[t as usize] == 0.0))
    };
    let mut blocked: Vec<bool> = sl(blocked, k).iter().map(|&x| x != 0.0).collect();
    let (mut n_in, mut in_rv, mut rc) = (vec![0u8; k], vec![false; k], vec![]);
    for i in 0..k {
        if rv[i] >= 0.0 {
            let r = rv[i] as usize;
            n_in[r] = n_in[r].wrapping_add(1);
            in_rv[i] = true;
            in_rv[r] = true;
            rc.push(i);
        }
    }
    let mut loops: Vec<(usize, usize, f64, Vec<usize>, usize)> = vec![]; // a, b, share, path, main[1]
    if !rc.is_empty() {
        let pick = |v: &mut Vec<f64>, q: f64| {
            let at = (q * (v.len() - 1) as f64).floor() as usize;
            *v.select_nth_unstable_by(at, |a, b| a.total_cmp(b)).1
        };
        let at_min = pick(&mut rc.iter().map(|&i| acc[i]).collect(), c[0]);
        let slt = pick(&mut rc.iter().map(|&i| (h(&ch, i) - h(&ch, rv[i] as usize)).max(0.0)).collect(), c[1]) * c[2];
        rc.sort_by(|&a, &b| acc[b].total_cmp(&acc[a]));
        let mut used = vec![false; k];
        let (mut par, mut dep) = (vec![-2i64; k], vec![0usize; k]);
        for &a in &rc {
            if acc[a] < at_min || blocked[a] || apex[a] != 0.0 {
                continue;
            }
            let mut chain = vec![a];
            let mut x = a;
            for _ in 0..3 {
                if rv[x] < 0.0 {
                    break;
                }
                x = rv[x] as usize;
                chain.push(x);
            }
            if chain.len() < 4 {
                continue;
            }
            let b = chain[3];
            if rv[b] < 0.0 || blocked[b] || apex[b] != 0.0 {
                continue;
            }
            if (1..3).any(|j| {
                let q = chain[j];
                n_in[q] != 1 || blocked[q] || apex[q] != 0.0
            }) {
                continue;
            }
            let d = h(&ch, a) - h(&ch, b);
            if d > slt || (h(&ch, a) - sea) / (1.0 - sea) > c[3] || d < c[4] * 4.0 {
                continue;
            }
            let mut q = vec![a];
            par[a] = -1;
            dep[a] = 0;
            let mut touched = vec![a];
            let (mut qi, mut found) = (0, false);
            while qi < q.len() && !found {
                let u = q[qi];
                qi += 1;
                let du = dep[u];
                if du >= 4 {
                    continue;
                }
                for &w in nb(u) {
                    let w = w as usize;
                    if par[w] != -2 || !ok_edge(u, w) {
                        continue;
                    }
                    if w == b {
                        if du + 1 >= 3 {
                            par[w] = u as i64;
                            dep[w] = du + 1;
                            touched.push(w);
                            found = true;
                            break;
                        }
                        continue;
                    }
                    if chain.contains(&w)
                        || in_rv[w]
                        || blocked[w]
                        || used[w]
                        || h(&ch, w) > h(&ch, a) + c[5]
                        || h(&ch, w) < sea
                    {
                        continue;
                    }
                    par[w] = u as i64;
                    dep[w] = du + 1;
                    touched.push(w);
                    q.push(w);
                }
            }
            let mut alt = vec![];
            if found {
                let mut y = b as i64;
                while y != -1 {
                    alt.push(y as usize);
                    y = par[y as usize];
                }
                alt.reverse();
            }
            for &t in &touched {
                par[t] = -2;
            }
            if !found {
                continue;
            }
            let share = c[6].max(c[7].min(c[8] * 3.0 / (alt.len() - 1) as f64));
            for &t in &alt {
                used[t] = true;
            }
            loops.push((a, b, share, alt, chain[1]));
            let mut dn = b;
            for _ in 0..5 {
                blocked[dn] = true;
                if rv[dn] >= 0.0 {
                    dn = rv[dn] as usize;
                }
            }
            for &t in &chain {
                blocked[t] = true;
            }
            for t in 0..k {
                if rv[t] == a as f64 {
                    blocked[t] = true;
                }
            }
        }
    }
    if !loops.is_empty() {
        let mut outs: Vec<Vec<(usize, f64)>> = if has_outs != 0 {
            let s = sl(outs_in, 5 * k);
            (0..k)
                .map(|i| {
                    (0..s[5 * i] as usize).map(|z| (s[5 * i + 1 + 2 * z] as usize, s[5 * i + 2 + 2 * z])).collect()
                })
                .collect()
        } else {
            (0..k)
                .map(|i| {
                    if rv[i] >= 0.0 {
                        vec![(rv[i] as usize, 1.0)]
                    } else if recv[i] >= 0.0 {
                        vec![(recv[i] as usize, 1.0)]
                    } else {
                        vec![]
                    }
                })
                .collect()
        };
        for (a, _, s, alt, m1) in &loops {
            outs[*a] = vec![(*m1, 1.0 - s), (alt[1], *s)];
            for j in 1..alt.len() - 1 {
                outs[alt[j]] = vec![(alt[j + 1], 1.0)];
            }
        }
        let mut ind = vec![0i32; k];
        for e in &outs {
            for &(t, _) in e {
                ind[t] += 1;
            }
        }
        let mut stk: Vec<usize> = (0..k).filter(|&i| ind[i] == 0).collect();
        let mut topo = vec![];
        while let Some(x) = stk.pop() {
            topo.push(x);
            for &(t, _) in &outs[x] {
                ind[t] -= 1;
                if ind[t] == 0 {
                    stk.push(t);
                }
            }
        }
        if topo.len() != k {
            loops.clear();
        } else {
            let mut a2: Vec<f32> = rw.iter().map(|&x| x as f32).collect();
            for &x in &topo {
                let a = a2[x] as f64;
                for &(t, s) in &outs[x] {
                    a2[t] = (a2[t] as f64 + a * s) as f32;
                }
            }
            for (a, b, _, alt, _) in &loops {
                let (a, b) = (*a, *b);
                let m = alt.len() - 1;
                let mut prev = h(&ch, a);
                for i in 1..m {
                    let x = alt[i];
                    let mut v = h(&ch, x).min(h(&ch, a) - c[9] * i as f64);
                    v = v.max(h(&ch, b) + c[10] * (m - i) as f64);
                    v = v.min(prev - c[11]);
                    ch[x] = v as f32;
                    prev = v;
                }
            }
            for i in 0..k {
                o[i] = ch[i] as f64;
                o[k + i] = a2[i] as f64;
                o[2 * k + i] = topo[i] as f64;
                let at = 3 * k + 5 * i;
                o[at] = outs[i].len() as f64;
                for (z, &(t, s)) in outs[i].iter().enumerate() {
                    o[at + 1 + 2 * z] = t as f64;
                    o[at + 2 + 2 * z] = s;
                }
            }
        }
    }
    let mut at = 8 * k;
    let mut put = |v: f64| {
        o[at] = v;
        at += 1;
    };
    put(loops.len() as f64);
    for (_, b, s, alt, _) in &loops {
        put(*b as f64);
        put(*s);
        put(alt.len() as f64);
        for &x in alt {
            put(x as f64);
        }
    }
}
// ===== river graph -> tiles. ex = (segment id, len, corners...) of extra channels
// out = qmin, qmax, nids, segStart[n+1] | mainSeg | flow | flowNear | hops | nearest | basin | coastal (n each) | segIds =====
pub(crate) unsafe extern "C" fn hp_river_tiles(
    f: *const f64,
    rv: *const f64,
    seg: *const f64,
    acc: *const f64,
    ex: *const f64,
    vo: *const f64,
    vi: *const f64,
    no: *const f64,
    ni: *const f64,
    bsn: *const f64,
    cst: *const f64,
    lcnt: f64,
    qmin0: f64,
    ex_len: usize,
    m_v: usize,
    m_n: usize,
    n: usize,
    k: usize,
    out: *mut f64,
    out_len: usize,
) {
    use std::slice::from_raw_parts as sl;
    let (f, rv, seg, acc, ex, bsn, cst) =
        (sl(f, 3 * k), sl(rv, k), sl(seg, k), sl(acc, k), sl(ex, ex_len), sl(bsn, k), sl(cst, k));
    let (vo, vi, no, ni) = (sl(vo, n + 1), sl(vi, m_v), sl(no, n + 1), sl(ni, m_n));
    let o = std::slice::from_raw_parts_mut(out, out_len);
    let mut ids: Vec<Vec<f64>> = vec![vec![]; n];
    let mut tq = vec![0f32; n];
    let mut tm = vec![-1f64; n];
    let (mut qmax, mut qmin) = (0.0f64, qmin0);
    let mut edge = |a: usize, b: usize, sid: f64| {
        let qe = acc[a] / lcnt;
        if qe > qmax {
            qmax = qe;
        }
        if qe < qmin {
            qmin = qe;
        }
        let fb = &f[3 * b..3 * b + 3];
        for &t in &f[3 * a..3 * a + 3] {
            if fb.contains(&t) {
                let t = t as usize;
                if !ids[t].contains(&sid) {
                    ids[t].push(sid);
                }
                if qe > tq[t] as f64 {
                    tq[t] = qe as f32;
                    tm[t] = sid;
                }
            }
        }
    };
    for c in 0..k {
        if rv[c] >= 0.0 {
            edge(c, rv[c] as usize, seg[c]);
        }
    }
    let mut i = 0;
    while i < ex_len {
        let (sid, len) = (ex[i], ex[i + 1] as usize);
        let p = &ex[i + 2..i + 2 + len];
        for w in p.windows(2) {
            edge(w[0] as usize, w[1] as usize, sid);
        }
        i += 2 + len;
    }
    let (a_main, a_q, a_qn, a_hp, a_nr, a_tb, a_cs, a_ids) =
        (n + 4, 2 * n + 4, 3 * n + 4, 4 * n + 4, 5 * n + 4, 6 * n + 4, 7 * n + 4, 8 * n + 4);
    let mut hp = vec![255u8; n];
    let mut nr = vec![-1i64; n];
    let mut qu = vec![];
    for t in 0..n {
        if tq[t] > 0.0 {
            hp[t] = 0;
            nr[t] = t as i64;
            qu.push(t);
        }
    }
    let nbs = |t: usize| &ni[no[t] as usize..no[t + 1] as usize];
    let mut h = 0;
    while h < qu.len() {
        let u = qu[h];
        h += 1;
        if hp[u] >= 250 {
            continue;
        }
        for &w in nbs(u) {
            let w = w as usize;
            if hp[w] == 255 {
                hp[w] = hp[u] + 1;
                nr[w] = nr[u];
                qu.push(w);
            }
        }
    }
    let mut at = 0;
    for t in 0..n {
        o[3 + t] = at as f64;
        for &s in &ids[t] {
            o[a_ids + at] = s;
            at += 1;
        }
        let cs = &vi[vo[t] as usize..vo[t + 1] as usize];
        let (mut seen, mut best, mut bn, mut coast): (Vec<(i64, u32)>, i64, u32, f64) = (vec![], -1, 0, 0.0);
        for &c in cs {
            let c = c as usize;
            coast += cst[c];
            let x = bsn[c] as i64;
            if x < 0 {
                continue;
            }
            let v = match seen.iter_mut().find(|e| e.0 == x) {
                Some(e) => {
                    e.1 += 1;
                    e.1
                }
                None => {
                    seen.push((x, 1));
                    1
                }
            };
            if v > bn {
                bn = v;
                best = x;
            }
        }
        let mut mq = tq[t];
        for &w in nbs(t) {
            if tq[w as usize] > mq {
                mq = tq[w as usize];
            }
        }
        o[a_main + t] = tm[t];
        o[a_q + t] = tq[t] as f64;
        o[a_qn + t] = mq as f64;
        o[a_hp + t] = hp[t] as f64;
        o[a_nr + t] = nr[t] as f64;
        o[a_tb + t] = best as f64;
        o[a_cs + t] = if coast * 2.0 >= cs.len() as f64 { 1.0 } else { 0.0 };
    }
    o[0] = qmin;
    o[1] = qmax;
    o[2] = at as f64;
    o[3 + n] = at as f64;
}
// ===== river basins. out = faceArea | upstream area | basin | coastal | nIn | streamOrder (k each) | nbas | basinRoot... =====
pub(crate) unsafe extern "C" fn hp_river_basins(
    f: *const f64,
    v: *const f64,
    off: *const f64,
    adj: *const f64,
    ch: *const f64,
    rv: *const f64,
    recv: *const f64,
    order: *const f64,
    sea: f64,
    share: f64,
    m_adj: usize,
    n_order: usize,
    n: usize,
    k: usize,
    out: *mut f64,
) {
    use std::slice::from_raw_parts as sl;
    let (f, v, off, adj, ch, rv, recv, order) = (
        sl(f, 3 * k),
        sl(v, 3 * n),
        sl(off, k + 1),
        sl(adj, m_adj),
        sl(ch, k),
        sl(rv, k),
        sl(recv, k),
        sl(order, n_order),
    );
    let o = std::slice::from_raw_parts_mut(out, 7 * k + 1);
    let nb = |c: usize| &adj[off[c] as usize..off[c + 1] as usize];
    let (mut ca, mut up) = (vec![0f32; k], vec![0f32; k]);
    for i in 0..k {
        let p = |j: usize| {
            let t = f[3 * i + j] as usize;
            [v[3 * t], v[3 * t + 1], v[3 * t + 2]]
        };
        let (a, b, d) = (p(0), p(1), p(2));
        let det = (a[0] * (b[1] * d[2] - b[2] * d[1]) - a[1] * (b[0] * d[2] - b[2] * d[0])
            + a[2] * (b[0] * d[1] - b[1] * d[0]))
            .abs();
        let dn = 1.0
            + a[0] * b[0]
            + a[1] * b[1]
            + a[2] * b[2]
            + b[0] * d[0]
            + b[1] * d[1]
            + b[2] * d[2]
            + d[0] * a[0]
            + d[1] * a[1]
            + d[2] * a[2];
        ca[i] = (2.0 * det.atan2(dn)) as f32;
        if ch[i] >= sea {
            up[i] = ca[i];
        }
    }
    for &c in order.iter().rev() {
        let c = c as usize;
        if recv[c] >= 0.0 {
            let r = recv[c] as usize;
            up[r] += up[c];
        }
    }
    let mut tot = 0.0f64;
    for i in 0..k {
        if ch[i] >= sea {
            tot += ca[i] as f64;
        }
    }
    let amin = tot * share;
    let mut big = vec![usize::MAX; k];
    for &c in order {
        let c = c as usize;
        if recv[c] >= 0.0 {
            let r = recv[c] as usize;
            if big[r] == usize::MAX || up[c] > up[big[r]] {
                big[r] = c;
            }
        }
    }
    let mut bsn = vec![-1i64; k];
    let mut cst = vec![false; k];
    let mut root: Vec<usize> = vec![];
    for &c in order {
        let c = c as usize;
        if recv[c] < 0.0 {
            continue;
        }
        let r = recv[c] as usize;
        let large = up[c] as f64 >= amin;
        if recv[r] < 0.0 {
            if large {
                bsn[c] = root.len() as i64;
                root.push(c);
            } else {
                bsn[c] = -2;
            }
        } else if bsn[r] >= 0 && large && big[r] != c {
            bsn[c] = root.len() as i64;
            root.push(c);
        } else {
            bsn[c] = bsn[r];
        }
    }
    let mut q: Vec<usize> = (0..k).filter(|&i| bsn[i] >= 0).collect();
    let mut i = 0;
    while i < q.len() {
        let u = q[i];
        i += 1;
        for &w in nb(u) {
            let w = w as usize;
            if bsn[w] == -2 {
                bsn[w] = bsn[u];
                cst[w] = true;
                q.push(w);
            }
        }
    }
    for s in 0..k {
        if bsn[s] == -2 {
            let id = root.len() as i64;
            root.push(s);
            bsn[s] = id;
            cst[s] = true;
            let mut st = vec![s];
            while let Some(u) = st.pop() {
                for &w in nb(u) {
                    let w = w as usize;
                    if bsn[w] == -2 {
                        bsn[w] = id;
                        cst[w] = true;
                        st.push(w);
                    }
                }
            }
        }
    }
    let (mut is_r, mut n_in) = (vec![false; k], vec![0u8; k]);
    for i in 0..k {
        if rv[i] >= 0.0 {
            let r = rv[i] as usize;
            is_r[i] = true;
            is_r[r] = true;
            n_in[r] = n_in[r].wrapping_add(1);
        }
    }
    let (mut ord, mut mo, mut cm) = (vec![0u8; k], vec![0u8; k], vec![0u8; k]);
    for &c in order.iter().rev() {
        let c = c as usize;
        if !is_r[c] {
            continue;
        }
        let oc = if mo[c] == 0 {
            1
        } else if cm[c] >= 2 {
            mo[c].wrapping_add(1)
        } else {
            mo[c]
        };
        ord[c] = oc;
        if rv[c] >= 0.0 {
            let r = rv[c] as usize;
            if oc > mo[r] {
                mo[r] = oc;
                cm[r] = 1;
            } else if oc == mo[r] {
                cm[r] = cm[r].wrapping_add(1);
            }
        }
    }
    for i in 0..k {
        o[i] = ca[i] as f64;
        o[k + i] = up[i] as f64;
        o[2 * k + i] = bsn[i] as f64;
        o[3 * k + i] = if cst[i] { 1.0 } else { 0.0 };
        o[4 * k + i] = n_in[i] as f64;
        o[5 * k + i] = ord[i] as f64;
    }
    o[6 * k] = root.len() as f64;
    for (j, &c) in root.iter().enumerate() {
        o[6 * k + 1 + j] = c as f64;
    }
}
// ===== river ribbon geometry. out = ends[nc+1] | times[q] | tiles[2q] | unit banks[6q] =====
pub(crate) fn rb_n(p: [f64; 3]) -> [f64; 3] {
    let l = v8_hypot3(p[0], p[1], p[2]);
    [p[0] / l, p[1] / l, p[2] / l]
}
pub(crate) fn rb_or1(x: f64) -> f64 {
    if x == 0.0 || x.is_nan() {
        1.0
    } else {
        x
    }
}
// c = [C1791..C1796, C1833..C1868]
#[no_mangle]
pub unsafe extern "C" fn hp_ribbon_build(
    cent: *const f64,
    cnt: *const f64,
    start: *const f64,
    ids: *const f64,
    acc: *const f64,
    seas: *const f64,
    c: *const f64,
    level: f64,
    total: f64,
    seed: u32,
    n: usize,
    nc: usize,
    ni: usize,
    q: usize,
    out: *mut f64,
) {
    use std::slice::from_raw_parts as sl;
    let (cent, cnt, start, ids, acc, seas, c) =
        (sl(cent, 3 * n), sl(cnt, n), sl(start, nc + 1), sl(ids, ni), sl(acc, ni), sl(seas, nc), sl(c, 42));
    let o = std::slice::from_raw_parts_mut(out, nc + 1 + 9 * q);
    let k = |i: usize| c[6 + i - 1833];
    let (sc, f, sm, mea, wf) = (8.0 / level, level * k(1833), 2, k(1835), k(1836));
    let (at_t, at_tile, at_bank) = (nc + 1, nc + 1 + q, nc + 1 + 3 * q);
    let mut base = 0;
    let disp = |p: [f64; 3], m: f64| -> [f64; 3] {
        let up = if p[1].abs() < k(1837) { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] };
        let b1 = rb_n(cross(up, p));
        let b2 = cross(p, b1);
        let n1 = vn(p[0] * f + k(1838), p[1] * f + k(1839), p[2] * f + k(1840), seed) - k(1841);
        let n2 = vn(p[0] * f + k(1842), p[1] * f + k(1843), p[2] * f + k(1844), seed) - k(1845);
        let n3 = vn(p[0] * f * k(1846) + k(1847), p[1] * f * k(1848) + k(1849), p[2] * f * k(1850) + k(1851), seed)
            - k(1852);
        let n4 = vn(p[0] * f * k(1853) + k(1854), p[1] * f * k(1855) + k(1856), p[2] * f * k(1857) + k(1858), seed)
            - k(1859);
        let a = k(1860) / level * m;
        let (u, w) = (n1 + k(1861) * n3, n2 + k(1862) * n4);
        rb_n([
            p[0] + a * (u * b1[0] + w * b2[0]),
            p[1] + a * (u * b1[1] + w * b2[1]),
            p[2] + a * (u * b1[2] + w * b2[2]),
        ])
    };
    for ci in 0..nc {
        o[ci] = base as f64;
        let s0 = start[ci] as usize;
        let m = start[ci + 1] as usize - s0;
        let id = |i: usize| ids[s0 + i] as usize;
        let len = (m - 1) * 6 + 1;
        let mut r: Vec<[f64; 3]> = (0..m)
            .map(|i| {
                let t = id(i);
                let p = [cent[3 * t], cent[3 * t + 1], cent[3 * t + 2]];
                let l = rb_or1(v8_hypot3(p[0], p[1], p[2]));
                [p[0] / l, p[1] / l, p[2] / l]
            })
            .collect();
        for _ in 0..sm {
            let mut nr = r.clone();
            for i in 1..m - 1 {
                if cnt[id(i)] > 1.0 {
                    continue;
                }
                let (a, b, d) = (r[i - 1], r[i], r[i + 1]);
                nr[i] = rb_n([
                    c[0] * b[0] + c[1] * (a[0] + d[0]),
                    c[2] * b[1] + c[3] * (a[1] + d[1]),
                    c[4] * b[2] + c[5] * (a[2] + d[2]),
                ]);
            }
            r = nr;
        }
        let p: Vec<[f64; 3]> = r.iter().map(|&x| disp(x, mea)).collect();
        let wd: Vec<f64> = (0..m)
            .map(|i| {
                wf * (k(1863) + k(1864) * (acc[s0 + i] / total).sqrt().min(8.0))
                    * sc
                    * (if i == 0 { k(1865) } else { 1.0 })
                    * (if seas[ci] != 0.0 && i == m - 1 { k(1866) } else { 1.0 })
            })
            .collect();
        let (mut qp, mut qw) = (Vec::with_capacity(len), Vec::with_capacity(len));
        for i in 0..m - 1 {
            let (p0, p3) = (i.saturating_sub(1), (m - 1).min(i + 2));
            for j in 0..6 {
                let t = j as f64 / 6.0;
                let t2 = t * t;
                let t3 = t2 * t;
                let mut x = [0.0; 3];
                for d in 0..3 {
                    let (aa, bb, cc, dd) = (p[p0][d], p[i][d], p[i + 1][d], p[p3][d]);
                    x[d] = k(1867)
                        * (2.0 * bb
                            + (-aa + cc) * t
                            + (2.0 * aa - 5.0 * bb + 4.0 * cc - dd) * t2
                            + (-aa + 3.0 * bb - 3.0 * cc + dd) * t3);
                }
                let l = rb_or1(v8_hypot3(x[0], x[1], x[2]));
                let g = base + qp.len();
                o[at_t + g] = i as f64 + t;
                let tile = id(if t < k(1868) { i } else { i + 1 }) as f64;
                o[at_tile + 2 * g] = tile;
                o[at_tile + 2 * g + 1] = tile;
                qp.push([x[0] / l, x[1] / l, x[2] / l]);
                qw.push(wd[i] + (wd[i + 1] - wd[i]) * t);
            }
        }
        let g = base + qp.len();
        o[at_t + g] = (m - 1) as f64;
        o[at_tile + 2 * g] = id(m - 1) as f64;
        o[at_tile + 2 * g + 1] = id(m - 1) as f64;
        qp.push(p[m - 1]);
        qw.push(wd[m - 1]);
        for i in 0..len {
            let (a, b, x, w) = (qp[i.saturating_sub(1)], qp[(len - 1).min(i + 1)], qp[i], qw[i]);
            let t = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            let s = cross(t, x);
            let sl_ = rb_or1(v8_hypot3(s[0], s[1], s[2]));
            let s = [s[0] / sl_, s[1] / sl_, s[2] / sl_];
            for (side, sign) in [1.0, -1.0].iter().enumerate() {
                let v = [x[0] + sign * s[0] * w, x[1] + sign * s[1] * w, x[2] + sign * s[2] * w];
                let l = rb_or1(v8_hypot3(v[0], v[1], v[2]));
                for d in 0..3 {
                    o[at_bank + (base + i) * 6 + side * 3 + d] = v[d] / l;
                }
            }
        }
        base += len;
    }
    o[nc] = q as f64;
}
// out = pos[18s] | t[6s] | side[6s]
#[no_mangle]
pub unsafe extern "C" fn hp_ribbon_mesh(
    ends: *const f64,
    times: *const f64,
    bank: *const f64,
    radii: *const f64,
    lift: f64,
    nc: usize,
    q: usize,
    segs: usize,
    out: *mut f64,
) {
    use std::slice::from_raw_parts as sl;
    let (ends, times, radii) = (sl(ends, nc + 1), sl(times, q), sl(radii, 2 * q));
    let mut b = sl(bank, 6 * q).to_vec();
    let o = std::slice::from_raw_parts_mut(out, 30 * segs);
    for i in 0..q {
        for side in 0..2 {
            let r = radii[2 * i + side] + lift;
            for d in 0..3 {
                b[6 * i + 3 * side + d] *= r;
            }
        }
    }
    let mut v = 0;
    for ci in 0..nc {
        for i in ends[ci] as usize..ends[ci + 1] as usize - 1 {
            let (a, n) = (6 * i, 6 * (i + 1));
            for (j, &s) in [a, a + 3, n, n, a + 3, n + 3].iter().enumerate() {
                for d in 0..3 {
                    o[18 * v + 3 * j + d] = b[s + d];
                }
            }
            let (t0, t1) = (times[i], times[i + 1]);
            for (j, &t) in [t0, t0, t1, t1, t0, t1].iter().enumerate() {
                o[18 * segs + 6 * v + j] = t;
            }
            for (j, &s) in [1.0, -1.0, 1.0, 1.0, -1.0, -1.0].iter().enumerate() {
                o[24 * segs + 6 * v + j] = s;
            }
            v += 1;
        }
    }
}
// ===== flow texture: line integral of tile noise along the field. out = tex[n] | m[n] | top =====
#[no_mangle]
pub unsafe extern "C" fn hp_flow_tex(
    p: *const f64,
    w: *const f64,
    off: *const f64,
    adj: *const f64,
    m_adj: usize,
    n: usize,
    out: *mut f64,
) {
    use std::slice::from_raw_parts as sl;
    let (p, w, off, adj) = (sl(p, 3 * n), sl(w, 3 * n), sl(off, n + 1), sl(adj, m_adj));
    let o = std::slice::from_raw_parts_mut(out, 2 * n + 1);
    let (mut nz, mut m) = (vec![0f32; n], vec![0f32; n]);
    for i in 0..n {
        let mut h = fd_sin((i + 1) as f64 * 12.9898) * 43758.5453;
        h -= h.floor();
        nz[i] = if h < 0.5 { 0.0 } else { 1.0 };
        m[i] = v8_hypot3(w[3 * i], w[3 * i + 1], w[3 * i + 2]) as f32;
    }
    let st = (((n as f64).sqrt() / 30.0 + 0.5).floor() as usize).max(5);
    for i in 0..n {
        let mut sum = nz[i] as f64;
        let mut c = 1.0;
        for d in [-1.0f64, 1.0] {
            let (mut x, mut prev) = (i, usize::MAX);
            for _ in 0..st {
                if !(m[x] as f64 > 1e-6) {
                    break;
                }
                let wx = &w[3 * x..3 * x + 3];
                let (mut best, mut bs) = (usize::MAX, 0.2f64);
                for &y in &adj[off[x] as usize..off[x + 1] as usize] {
                    let y = y as usize;
                    if y == prev {
                        continue;
                    }
                    let (dx, dy, dz) = (p[3 * y] - p[3 * x], p[3 * y + 1] - p[3 * x + 1], p[3 * y + 2] - p[3 * x + 2]);
                    let mut s =
                        d * (dx * wx[0] + dy * wx[1] + dz * wx[2]) / (rb_or1(v8_hypot3(dx, dy, dz)) * m[x] as f64);
                    s += (nz[y] as f64 - 0.5) * 0.12;
                    if s > bs {
                        bs = s;
                        best = y;
                    }
                }
                if best == usize::MAX {
                    break;
                }
                prev = x;
                x = best;
                sum += nz[x] as f64;
                c += 1.0;
            }
        }
        o[i] = (((sum / c - 0.5) * 2.4 + 0.5).min(1.0).max(0.0) as f32) as f64;
        o[n + i] = m[i] as f64;
    }
    let mut s: Vec<f64> = m.iter().map(|&v| v as f64).filter(|&v| v > 1e-6).collect();
    let top = if s.is_empty() {
        1.0
    } else {
        let at = (s.len() as f64 * 0.95).floor() as usize;
        *s.select_nth_unstable_by(at, |a, b| a.total_cmp(b)).1
    };
    o[2 * n] = rb_or1(top);
}
// ===== coastal current influence. wd = [has, x, y, z] per tile. out = coast distance[n] | current warmth[n] =====
// p = [HM, HA, C90, level, curWind, curAir, windT]
pub(crate) unsafe extern "C" fn hp_coast_current(
    off: *const f64,
    adj: *const f64,
    v: *const f64,
    kind: *const f64,
    lk: *const f64,
    wd: *const f64,
    cu: *const f64,
    p: *const f64,
    m_adj: usize,
    n: usize,
    out: *mut f64,
) {
    use std::slice::from_raw_parts as sl;
    let (off, adj, v, kind, lk, wd, cu, p) =
        (sl(off, n + 1), sl(adj, m_adj), sl(v, 3 * n), sl(kind, n), sl(lk, n), sl(wd, 4 * n), sl(cu, n), sl(p, 7));
    let o = std::slice::from_raw_parts_mut(out, 2 * n);
    let (hm, ha) = (p[0] as i64, p[1] as usize);
    let lim = (p[0] as usize).min(ha);
    // integer adjacency and a byte per tile: the search below visits tens of millions of neighbours
    let off: Vec<u32> = off.iter().map(|&x| x as u32).collect();
    let adj: Vec<u32> = adj.iter().map(|&x| x as u32).collect();
    let nb = |i: usize| &adj[off[i] as usize..off[i + 1] as usize];
    let sea: Vec<bool> = (0..n).map(|i| kind[i] < 2.0 && lk[i] == 0.0).collect();
    let mut ds = vec![-1i64; n];
    let mut q = vec![];
    for i in 0..n {
        o[i] = 9.0;
        o[n + i] = 0.0;
        if sea[i] {
            ds[i] = 0;
            q.push(i);
        }
    }
    let mut h = 0;
    while h < q.len() {
        let x = q[h];
        h += 1;
        let d = ds[x];
        if d >= hm {
            continue;
        }
        for &y in nb(x) {
            let y = y as usize;
            if ds[y] < 0 {
                ds[y] = d + 1;
                q.push(y);
            }
        }
    }
    let mut mark = vec![u32::MAX; n];
    let mut fr: Vec<u32> = Vec::with_capacity(n);
    let mut nf: Vec<u32> = Vec::with_capacity(n);
    // 해류 영향은 이웃끼리 거의 같다. 서로 R칸 넘게 떨어진 표본 타일만 정확히 계산하고 나머지는 거리 가중 보간한다.
    const R: usize = 3;
    let mut need = vec![false; n];
    let mut covered = vec![false; n];
    let mut samples: Vec<usize> = vec![];
    for i in 0..n {
        if !(kind[i] > 1.0 && lk[i] == 0.0) {
            continue;
        }
        let cd = ds[i];
        if cd <= 0 {
            continue;
        }
        o[i] = ((cd as f64 * p[2] / p[3]) as f32) as f64;
        if cd as usize <= lim {
            need[i] = true;
        }
    }
    let mut seen = vec![usize::MAX; n];
    // 반경 r 안의 타일을 (타일, 거리) 로 모은다
    let mut around = |s: usize, r: usize, tag: usize, out: &mut Vec<(usize, usize)>| {
        out.clear();
        out.push((s, 0));
        seen[s] = tag;
        let mut h = 0;
        while h < out.len() {
            let (x, d) = out[h];
            h += 1;
            if d == r {
                continue;
            }
            for &y in nb(x) {
                let y = y as usize;
                if seen[y] != tag {
                    seen[y] = tag;
                    out.push((y, d + 1));
                }
            }
        }
    };
    let mut buf = vec![];
    for i in 0..n {
        if need[i] && !covered[i] {
            samples.push(i);
            around(i, R, samples.len(), &mut buf);
            for &(y, _) in &buf {
                covered[y] = true;
            }
        }
    }
    for &i in &samples {
        let id = i as u32;
        let has = wd[4 * i] != 0.0;
        let (wx, wy, wz) = (wd[4 * i + 1], wd[4 * i + 2], wd[4 * i + 3]);
        let wl = (wx * wx + wy * wy + wz * wz).sqrt();
        let (px, py, pz) = (v[3 * i], v[3 * i + 1], v[3 * i + 2]);
        let (mut sa, mut sc, mut wa, mut wn) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
        mark[i] = id;
        fr.clear();
        fr.push(id);
        let mut hop = 0;
        while hop < lim && !fr.is_empty() {
            nf.clear();
            for &x in &fr {
                for &y in nb(x as usize) {
                    let yu = y as usize;
                    if mark[yu] == id {
                        continue;
                    }
                    mark[yu] = id;
                    nf.push(y);
                    if sea[yu] && hop < ha {
                        let mut ww = 1.0;
                        if has {
                            let (dx, dy, dz) = (px - v[3 * yu], py - v[3 * yu + 1], pz - v[3 * yu + 2]);
                            let l = (dx * dx + dy * dy + dz * dz).sqrt() * wl;
                            if l > 0.0 {
                                let al = (wx * dx + wy * dy + wz * dz) / l;
                                if al > 0.0 {
                                    ww = 1.0 + p[4] * al;
                                }
                                wa += al;
                                wn += 1.0;
                            }
                        }
                        sa += cu[yu] * ww;
                        sc += ww;
                    }
                }
            }
            std::mem::swap(&mut fr, &mut nf);
            hop += 1;
        }
        if sc != 0.0 {
            o[n + i] =
                ((p[5] * sa / sc * (1.0 + p[6] * (if wn != 0.0 { wa / wn } else { 0.0 })).max(0.15)) as f32) as f64;
        }
    }
    let mut sum = vec![0.0f64; n];
    let mut wt = vec![0.0f64; n];
    for (k, &i) in samples.iter().enumerate() {
        let val = o[n + i];
        around(i, 2 * R, samples.len() + 1 + k, &mut buf);
        for &(y, d) in &buf {
            if need[y] {
                let w = (2 * R + 1 - d) as f64;
                let w = w * w * w;
                sum[y] += w * val;
                wt[y] += w;
            }
        }
    }
    for i in 0..n {
        if need[i] && wt[i] > 0.0 {
            o[n + i] = ((sum[i] / wt[i]) as f32) as f64;
        }
    }
}
pub(crate) unsafe extern "C" fn hp_wind_smooth(
    off: *const f64,
    adj: *const f64,
    w: *const f64,
    m_adj: usize,
    n: usize,
    out: *mut f64,
) {
    use std::slice::from_raw_parts as sl;
    let (off, adj, w) = (sl(off, n + 1), sl(adj, m_adj), sl(w, 3 * n));
    let o = std::slice::from_raw_parts_mut(out, 3 * n);
    for i in 0..n {
        let l = &adj[off[i] as usize..off[i + 1] as usize];
        let mut q = [2.0 * w[3 * i], 2.0 * w[3 * i + 1], 2.0 * w[3 * i + 2]];
        for &j in l {
            for d in 0..3 {
                q[d] += w[3 * j as usize + d];
            }
        }
        for d in 0..3 {
            o[3 * i + d] = q[d] / (2 + l.len()) as f64;
        }
    }
}
// ===== moisture sweep preparation (both climate passes).
// h = tile height, w = wind[3n], p = [sea, bias, capK, rlK, level, L0, cap, mtCap, latBase, latAmp, subsMode, subsLat, subsW, subs, full, oro, slope, C1618..C1622, recycle]
// out = tot, nland, off[n+1], swc, capc, k2c, pf1, pf2, sub, tw, rho, lonOrder, latOrder (n each), nbj[m], nba[m]
pub(crate) unsafe extern "C" fn hp_moist_prep(
    off: *const f64,
    adj: *const f64,
    v: *const f64,
    h: *const f64,
    w: *const f64,
    p: *const f64,
    seed: u32,
    m: usize,
    n: usize,
    out: *mut f64,
) {
    use std::slice::from_raw_parts as sl;
    let (off, adj, v, h, w, p) = (sl(off, n + 1), sl(adj, m), sl(v, 3 * n), sl(h, n), sl(w, 3 * n), sl(p, 23));
    let o = std::slice::from_raw_parts_mut(out, 3 + 11 * n + 2 * m);
    let (sea, level, full) = (p[0], p[4], p[14] != 0.0);
    let base = n + 3;
    let (a_nbj, a_nba) = (base + 10 * n, base + 10 * n + m);
    let wob = |i: usize| {
        let q = [v[3 * i], v[3 * i + 1], v[3 * i + 2]];
        fd_sin(
            q[1].min(1.0).max(-1.0).asin()
                + (fbm3(q[0] * 2.3 + 17.0, q[1] * 2.3 + 3.0, q[2] * 2.3 + 11.0, seed) - 0.5) * 0.7,
        )
    };
    let mut tot = 0usize;
    let mut land = vec![];
    for i in 0..n {
        o[2 + i] = tot as f64;
        if h[i] >= sea {
            tot += (off[i + 1] - off[i]) as usize;
            land.push(i);
        }
    }
    o[2 + n] = tot as f64;
    let mut at = 0usize;
    for &i in &land {
        let (mut sw, mut sd) = (0.0f64, 0.0f64);
        for &j in &adj[off[i] as usize..off[i + 1] as usize] {
            let j = j as usize;
            let (dx, dy, dz) = (v[3 * i] - v[3 * j], v[3 * i + 1] - v[3 * j + 1], v[3 * i + 2] - v[3 * j + 2]);
            let mut l = v8_hypot3(dx, dy, dz);
            if l == 0.0 {
                l = 1.0;
            }
            let a = ((dx * w[3 * i] + dy * w[3 * i + 1] + dz * w[3 * i + 2]) / l).max(0.0) + p[1];
            o[a_nbj + at] = j as f64;
            o[a_nba + at] = a;
            at += 1;
            sw += a;
            sd += a * (h[i] - h[j]).max(0.0);
        }
        let rl = ((h[i] - sea) / (1.0 - sea)).min(1.0).max(0.0);
        let y = wob(i);
        let d = (y.abs().min(1.0).asin() * 57.2958 - p[11]) / p[12];
        let sy = 1.0 - p[13] * fd_exp(-d * d / 2.0);
        let slope = (sd / sw - 1.0 / level).max(0.0);
        o[base + i] = sw;
        o[base + n + i] = p[6] * (1.0 - p[7] * (rl * p[2]).min(1.0));
        o[base + 2 * n + i] = if full {
            let kx = p[15];
            1.0 - fd_exp(-p[5] - kx * (1.0 - fd_exp(-p[16] * (slope as f32 as f64) / kx)))
        } else {
            1.0 - fd_exp(-p[5] - 18.0 * slope)
        };
        o[base + 3 * n + i] = p[8] + p[9] * 0.5 * (1.0 + fd_cos(6.0 * y.min(1.0).max(-1.0).asin()));
        o[base + 4 * n + i] = (1.0 - p[3] * rl) * (if p[10] != 0.0 { 1.0 } else { sy });
        if full {
            o[base + 5 * n + i] = sy;
            let q = v[3 * i + 1];
            let tw = (1.0 - q * q).max(0.0).sqrt().powf(p[17]) as f32 as f64;
            o[base + 6 * n + i] = tw;
            o[base + 7 * n + i] = p[18].min((p[19] + p[20] * tw) * (1.0 - p[21] * rl) * p[22]) as f32 as f64;
        }
    }
    o[0] = tot as f64;
    o[1] = land.len() as f64;
    let lon: Vec<f32> = (0..n).map(|i| v[3 * i + 2].atan2(v[3 * i]) as f32).collect();
    let mut a = land.clone();
    a.sort_by(|&x, &y| (v[3 * x + 1] as f32).partial_cmp(&(v[3 * y + 1] as f32)).unwrap_or(std::cmp::Ordering::Equal));
    let mut b = land;
    b.sort_by(|&x, &y| lon[x].partial_cmp(&lon[y]).unwrap_or(std::cmp::Ordering::Equal));
    for (i, &x) in b.iter().enumerate() {
        o[base + 8 * n + i] = x as f64;
    }
    for (i, &x) in a.iter().enumerate() {
        o[base + 9 * n + i] = x as f64;
    }
}

// 지형 마무리: 타일 높이, 육지, 해안 거리, 지형 종류
pub(crate) unsafe extern "C" fn hp_tile_finish(
    ch: *const f64,
    cl: *const f64,
    pri: *const f64,
    k: usize,
    vo: *const f64,
    vf: *const f64,
    nv: usize,
    no: *const f64,
    nb: *const f64,
    nn: usize,
    stv: *const f64,
    p: *const f64,
    n: usize,
    o: *mut f64,
) {
    let s = std::slice::from_raw_parts::<f64>;
    let (ch, cl, pri) = (s(ch, k), s(cl, k), s(pri, k));
    let (vo, vf, no, nb) = (s(vo, n + 1), s(vf, nv), s(no, n + 1), s(nb, nn));
    let (stv, p) = (s(stv, n), s(p, 13));
    let o = std::slice::from_raw_parts_mut(o, 4 * n);
    let (sea, cut, level) = (p[0], p[1], p[11]);
    let corners = |i: usize| &vf[vo[i] as usize..vo[i + 1] as usize];
    let near = |i: usize| &nb[no[i] as usize..no[i + 1] as usize];
    let mut dist = vec![99i32; n];
    let mut q = Vec::with_capacity(n);
    for i in 0..n {
        let mut sum = 0.0;
        for &c in corners(i) {
            let c = c as usize;
            sum += if cl[c] != 0.0 { pri[c] } else { ch[c] };
        }
        o[i] = (sum / corners(i).len() as f64) as f32 as f64;
        let land = o[i] >= sea;
        o[n + i] = if land { 1.0 } else { 0.0 };
        if land {
            dist[i] = 0;
            q.push(i);
        }
    }
    let mut h = 0;
    while h < q.len() {
        let u = q[h];
        h += 1;
        if dist[u] >= p[12] as i32 {
            continue;
        }
        for &w in near(u) {
            let w = w as usize;
            if dist[w] > dist[u] + 1 {
                dist[w] = dist[u] + 1;
                q.push(w);
            }
        }
    }
    for i in 0..n {
        o[2 * n + i] = dist[i] as f64;
        if o[n + i] == 0.0 {
            o[3 * n + i] = if dist[i] <= 1 || o[i] >= cut { 1.0 } else { 0.0 };
            continue;
        }
        let (mut lo, mut hi) = (9.0f64, -9.0f64);
        for t in std::iter::once(i).chain(near(i).iter().map(|&x| x as usize)) {
            for &c in corners(t) {
                let v = ch[c as usize];
                if v < lo {
                    lo = v;
                }
                if v > hi {
                    hi = v;
                }
            }
        }
        let hn = ((o[i] - sea) / (1.0 - sea)).max(0.0);
        let rl = ((hi - lo) / (1.0 - sea) * level / 32.0 / p[6]).min(1.0);
        let z = p[8] * hn * (p[7] + p[5] * rl) + p[9] * (stv[i].max(0.0) * p[10]).min(1.0);
        o[3 * n + i] = if z < p[2] {
            2.0
        } else if z < p[3] {
            3.0
        } else if z < p[4] {
            4.0
        } else {
            5.0
        };
    }
}

// 수문 호수: 분지를 가장 깊은 곳부터 유입량만큼 채우고, 물 위의 강줄기를 지움
pub(crate) unsafe extern "C" fn hp_hydro_lakes(
    ch: *const f64,
    pri: *const f64,
    acc: *const f64,
    prn: *const f64,
    cno: *const f64,
    cnv: *const f64,
    fo: *const f64,
    fv: *const f64,
    vo: *const f64,
    vv: *const f64,
    no: *const f64,
    nv: *const f64,
    y: *const f64,
    land: *const f64,
    dl: *const f64,
    vt: *const f64,
    lk: *const f64,
    ht: *const f64,
    rv: *const f64,
    p: *const f64,
    n: usize,
    k: usize,
    np: usize,
    o: *mut f64,
) {
    let s = std::slice::from_raw_parts::<f64>;
    let (ch, pri, acc, prn) = (s(ch, k), s(pri, k), s(acc, k), s(prn, np));
    let (cno, fo, vo, no) = (s(cno, k + 1), s(fo, k + 1), s(vo, n + 1), s(no, n + 1));
    let (cnv, fv, vv, nv) =
        (s(cnv, cno[k] as usize), s(fv, fo[k] as usize), s(vv, vo[n] as usize), s(nv, no[n] as usize));
    let (y, land, dl, vt, p) = (s(y, n), s(land, n), s(dl, n), s(vt, n), s(p, 10));
    let o = std::slice::from_raw_parts_mut(o, 2 * n + k);
    let (lko, rest) = o.split_at_mut(n);
    let (hto, rvo) = rest.split_at_mut(n);
    lko.copy_from_slice(s(lk, n));
    hto.copy_from_slice(s(ht, n));
    rvo.copy_from_slice(s(rv, k));
    fn row<'a>(o: &[f64], v: &'a [f64], i: usize) -> &'a [f64] {
        &v[o[i] as usize..o[i + 1] as usize]
    }
    let sea = p[0];
    let deep_pt = |c: usize| ch[c] >= sea && pri[c] - ch[c] > p[1];
    let mut seen = vec![false; k];
    let mut comps: Vec<(Vec<usize>, usize, f64, f64)> = Vec::new();
    for s0 in 0..k {
        if seen[s0] || !deep_pt(s0) {
            continue;
        }
        let mut q = vec![s0];
        seen[s0] = true;
        let mut x = 0;
        while x < q.len() {
            for &w in row(cno, cnv, q[x]) {
                let w = w as usize;
                if !seen[w] && deep_pt(w) {
                    seen[w] = true;
                    q.push(w);
                }
            }
            x += 1;
        }
        if q.len() < 8 {
            continue;
        }
        let (mut inflow, mut deep, mut wet) = (0.0f64, q[0], 0.0f64);
        for &c in &q {
            if acc[c] > inflow {
                inflow = acc[c];
            }
            if ch[c] < ch[deep] {
                deep = c;
            }
            let t = row(fo, fv, c);
            wet += (prn[t[0] as usize] + prn[t[1] as usize] + prn[t[2] as usize]) / 3.0;
        }
        let w = wet / q.len() as f64;
        comps.push((q, deep, inflow, w));
    }
    comps.sort_by(|a, b| b.2.partial_cmp(&a.2).unwrap_or(std::cmp::Ordering::Equal));
    let land_n = land.iter().filter(|&&x| x != 0.0).count() as f64;
    let mut used = 0.0f64;
    let (mut inb, mut queued, mut filled) = (vec![0usize; k], vec![0usize; k], vec![0usize; k]);
    let mut tried = vec![0usize; n];
    for (bi, b) in comps.iter().enumerate() {
        if used >= p[7] * land_n {
            continue;
        }
        let id = bi + 1;
        let area = (b.0.len() as f64).min((b.2 / (p[8] + p[2] * (1.0 - b.3))).floor()).min(p[9]);
        if area < 8.0 {
            continue;
        }
        for &c in &b.0 {
            inb[c] = id;
        }
        let mut fill = Vec::new();
        let mut front = vec![b.1];
        queued[b.1] = id;
        while !front.is_empty() && (fill.len() as f64) < area {
            let mut m = 0;
            for j in 1..front.len() {
                if ch[front[j]] < ch[front[m]] {
                    m = j;
                }
            }
            let c = front.remove(m);
            fill.push(c);
            filled[c] = id;
            for &w in row(cno, cnv, c) {
                let w = w as usize;
                if inb[w] == id && queued[w] != id {
                    queued[w] = id;
                    front.push(w);
                }
            }
        }
        let mut tiles = Vec::new();
        for &c in &fill {
            for &t in row(fo, fv, c) {
                let t = t as usize;
                if tried[t] == id {
                    continue;
                }
                tried[t] = id;
                if land[t] == 0.0
                    || lko[t] != 0.0
                    || dl[t] != 0.0
                    || vt[t] != 0.0
                    || y[t].abs() > p[3]
                    || !row(no, nv, t).iter().all(|&u| land[u as usize] != 0.0)
                {
                    continue;
                }
                let cs = row(vo, vv, t);
                let w = cs.iter().filter(|&&z| filled[z as usize] == id).count();
                if w as f64 >= cs.len() as f64 * p[4] {
                    tiles.push(t);
                }
            }
        }
        if tiles.len() < 3 {
            continue;
        }
        let mut surf = p[5];
        for &t in &tiles {
            surf = surf.min(hto[t]);
        }
        for &t in &tiles {
            lko[t] = 1.0;
            hto[t] = (sea + p[6]).max(surf) as f32 as f64;
            used += 1.0;
        }
    }
    for i in 0..k {
        if rvo[i] < 0.0 {
            continue;
        }
        let a = row(fo, fv, i);
        let b = row(fo, fv, rvo[i] as usize);
        let sh: Vec<usize> = a.iter().filter(|t| b.contains(t)).map(|&t| t as usize).collect();
        if !sh.is_empty() && sh.iter().all(|&t| lko[t] != 0.0) {
            rvo[i] = -1.0;
        }
    }
}

// 강 정리 v22~v26 (JS와 같은 순회 순서)
pub(crate) unsafe extern "C" fn hp_river_cleanup(
    rvp: *const f64,
    cno: *const f64,
    cnv: *const f64,
    fo: *const f64,
    fv: *const f64,
    land: *const f64,
    lk: *const f64,
    ch: *const f64,
    prn: *const f64,
    recv: *const f64,
    cy: *const f64,
    p: *const f64,
    n: usize,
    k: usize,
    np: usize,
    out: *mut f64,
) {
    let s = std::slice::from_raw_parts::<f64>;
    let (cno, fo) = (s(cno, k + 1), s(fo, k + 1));
    let (cnv, fv) = (s(cnv, cno[k] as usize), s(fv, fo[k] as usize));
    let (land, lk, ch, prn, recv, cy, p) = (s(land, n), s(lk, n), s(ch, k), s(prn, np), s(recv, k), s(cy, k), s(p, 9));
    let mut rv: Vec<i64> = s(rvp, k).iter().map(|&x| x as i64).collect();
    let cn = |c: usize| &cnv[cno[c] as usize..cno[c + 1] as usize];
    let fc = |c: usize| &fv[fo[c] as usize..fo[c + 1] as usize];
    let wet = |c: usize| fc(c).iter().any(|&t| land[t as usize] == 0.0 || lk[t as usize] != 0.0);
    let rain = |c: usize| {
        let t = fc(c);
        (prn[t[0] as usize] + prn[t[1] as usize] + prn[t[2] as usize]) / 3.0
    };
    let sea = p[0];
    let indeg = |rv: &[i64]| {
        let mut d = vec![0i32; k];
        let mut on = vec![false; k];
        for i in 0..k {
            if rv[i] >= 0 {
                let y = rv[i] as usize;
                d[y] += 1;
                on[i] = true;
                on[y] = true;
            }
        }
        (d, on)
    };
    // v22: 작은 수계 제거
    {
        fn find(u: &mut [usize], mut x: usize) -> usize {
            while u[x] != x {
                u[x] = u[u[x]];
                x = u[x];
            }
            x
        }
        let mut up: Vec<usize> = (0..k).collect();
        let mut size = vec![0u32; k];
        for i in 0..k {
            if rv[i] >= 0 {
                let a = find(&mut up, i);
                let b = find(&mut up, rv[i] as usize);
                up[a] = b;
            }
        }
        for i in 0..k {
            if rv[i] >= 0 {
                let a = find(&mut up, i);
                size[a] += 1;
            }
        }
        for i in 0..k {
            if rv[i] >= 0 && size[find(&mut up, i)] < 10 {
                rv[i] = -1;
            }
        }
    }
    // v24: 다른 강과 나란히 흐르는 지류 제거
    {
        let (deg, mut on) = indeg(&rv);
        let mut br: Vec<(Vec<usize>, usize)> = Vec::new();
        for i in 0..k {
            if rv[i] >= 0 && deg[i] == 0 {
                let mut path = vec![i];
                let mut x = rv[i] as usize;
                let mut m = 0;
                while rv[x] >= 0 && deg[x] < 2 && m < k {
                    m += 1;
                    path.push(x);
                    x = rv[x] as usize;
                }
                br.push((path, x));
            }
        }
        br.sort_by_key(|b| b.0.len());
        let (mut own, mut skip, mut seen) = (vec![0usize; k], vec![0usize; k], vec![0usize; k]);
        let mut stamp = 0;
        for (bi, (path, end)) in br.iter().enumerate() {
            let id = bi + 1;
            for &c in path {
                own[c] = id;
            }
            own[*end] = id;
            skip[*end] = id;
            let mut q = vec![*end];
            for _ in 0..3 {
                let mut nx = Vec::new();
                for &c in &q {
                    for &y in cn(c) {
                        let y = y as usize;
                        if skip[y] != id {
                            skip[y] = id;
                            nx.push(y);
                        }
                    }
                }
                q = nx;
            }
            let (mut side, mut n2) = (0u32, 0u32);
            for &c in path {
                if skip[c] == id {
                    continue;
                }
                n2 += 1;
                stamp += 1;
                seen[c] = stamp;
                let mut a = vec![c];
                let mut hit = false;
                let mut d = 0;
                while d < 3 && !hit {
                    let mut b = Vec::new();
                    for &z in &a {
                        for &y in cn(z) {
                            let y = y as usize;
                            if seen[y] != stamp {
                                seen[y] = stamp;
                                b.push(y);
                                if on[y] && own[y] != id {
                                    hit = true;
                                }
                            }
                        }
                    }
                    a = b;
                    d += 1;
                }
                if hit {
                    side += 1;
                }
            }
            if n2 >= 3 && side as f64 > p[1] * n2 as f64 {
                for &c in path {
                    rv[c] = -1;
                    on[c] = false;
                }
            }
        }
    }
    // v25: 짧은 수계를 없애고 강 없는 넓은 땅에 긴 강 추가
    {
        const LONG: usize = 14;
        let mut up = vec![0usize; k];
        let mut best = vec![0usize; k];
        for i in 0..k {
            if rv[i] >= 0 {
                let mut w = i;
                let mut m = 0;
                while rv[w] >= 0 && m < k {
                    m += 1;
                    w = rv[w] as usize;
                }
                up[i] = w;
                best[w] = best[w].max(m);
            }
        }
        for i in 0..k {
            if rv[i] >= 0 && best[up[i]] < LONG {
                rv[i] = -1;
            }
        }
        let mut dist = vec![99i32; k];
        let spread = |dist: &mut Vec<i32>, mut src: Vec<usize>| {
            let mut j = 0;
            while j < src.len() {
                let c = src[j];
                for &y in cn(c) {
                    let y = y as usize;
                    if dist[y] > dist[c] + 1 && dist[c] < 12 {
                        dist[y] = dist[c] + 1;
                        src.push(y);
                    }
                }
                j += 1;
            }
        };
        let mut q = Vec::new();
        for i in 0..k {
            if rv[i] >= 0 {
                for c in [i, rv[i] as usize] {
                    if dist[c] != 0 {
                        dist[c] = 0;
                        q.push(c);
                    }
                }
            }
        }
        spread(&mut dist, q);
        let mut cand: Vec<usize> =
            (0..k).filter(|&c| ch[c] >= sea && !wet(c) && dist[c] >= 7 && rain(c) > p[2]).collect();
        cand.sort_by(|&a, &b| {
            dist[b].cmp(&dist[a]).then(ch[b].partial_cmp(&ch[a]).unwrap_or(std::cmp::Ordering::Equal))
        });
        let mut on = vec![0usize; k];
        for (ci, &s0) in cand.iter().enumerate() {
            if dist[s0] < 7 {
                continue;
            }
            let id = ci + 1;
            let mut path = vec![s0];
            on[s0] = id;
            let mut x = s0;
            let mut ok = false;
            while path.len() < k {
                if wet(x) || rv[x] >= 0 || dist[x] == 0 {
                    ok = true;
                    break;
                }
                let y = recv[x];
                if y < 0.0 || on[y as usize] == id {
                    break;
                }
                x = y as usize;
                path.push(x);
                on[x] = id;
            }
            if !ok || path.len() < LONG {
                continue;
            }
            if path[..path.len() - 6].iter().any(|&c| dist[c] < 4) {
                continue;
            }
            for i in 0..path.len() {
                if i + 1 < path.len() {
                    rv[path[i]] = path[i + 1] as i64;
                }
                dist[path[i]] = 0;
            }
            spread(&mut dist, path);
        }
    }
    // v26: 강수량별 강 밀도 상한, 극지 강 제거, 짧아진 강 제거
    {
        let mut band = vec![-1i8; k];
        let mut total = [0u32; 3];
        let mut used = [0u32; 3];
        let cap = [p[5], p[6], p[7]];
        for i in 0..k {
            if wet(i) {
                continue;
            }
            let w = rain(i);
            let b = if w < p[3] {
                0
            } else if w < p[4] {
                1
            } else {
                2
            };
            band[i] = b as i8;
            total[b] += 1;
        }
        let (mut deg, on) = indeg(&rv);
        for i in 0..k {
            if on[i] && band[i] >= 0 {
                used[band[i] as usize] += 1;
            }
        }
        let mut heads: Vec<usize> = (0..k).filter(|&i| rv[i] >= 0 && deg[i] == 0).collect();
        let mut round = 0;
        while round < 400 && !heads.is_empty() {
            let mut next = Vec::new();
            for &h in &heads {
                let b = band[h];
                let y = rv[h];
                if y < 0 || b < 0 {
                    continue;
                }
                let b = b as usize;
                if used[b] as f64 <= cap[b] * total[b] as f64 {
                    continue;
                }
                let y = y as usize;
                rv[h] = -1;
                used[b] -= 1;
                deg[y] -= 1;
                if deg[y] == 0 && rv[y] >= 0 {
                    next.push(y);
                }
            }
            heads = next;
            round += 1;
        }
        let ice = |c: usize| cy[c].abs() > p[8];
        let mut st: Vec<usize> = (0..k).filter(|&i| rv[i] >= 0 && deg[i] == 0 && ice(i)).collect();
        while let Some(c) = st.pop() {
            let y = rv[c];
            if y < 0 || !ice(c) {
                continue;
            }
            rv[c] = -1;
            let y = y as usize;
            deg[y] -= 1;
            if deg[y] == 0 {
                st.push(y);
            }
        }
        let mut end = vec![0usize; k];
        let mut best = vec![0usize; k];
        for i in 0..k {
            if rv[i] >= 0 {
                let mut x = i;
                let mut m = 0;
                while rv[x] >= 0 && m < k {
                    m += 1;
                    x = rv[x] as usize;
                }
                end[i] = x;
                best[x] = best[x].max(m);
            }
        }
        for i in 0..k {
            if rv[i] >= 0 && best[end[i]] < 10 {
                rv[i] = -1;
            }
        }
    }
    for (i, o) in std::slice::from_raw_parts_mut(out, k).iter_mut().enumerate() {
        *o = rv[i] as f64;
    }
}

// 지표 습기: 강은 유량에 따라 세기·범위, 겹치면 최댓값
pub(crate) unsafe extern "C" fn hp_dampness(
    rf: *const f64,
    nr: usize,
    fo: *const f64,
    k: usize,
    fv: *const f64,
    no: *const f64,
    nv: *const f64,
    land: *const f64,
    lk: *const f64,
    p: *const f64,
    n: usize,
    o: *mut f64,
) {
    let s = std::slice::from_raw_parts::<f64>;
    let (rf, fo, no, land, lk, p) = (s(rf, 3 * nr), s(fo, k + 1), s(no, n + 1), s(land, n), s(lk, n), s(p, 7));
    let (fv, nv) = (s(fv, fo[k] as usize), s(nv, no[n] as usize));
    let fc = |c: usize| &fv[fo[c] as usize..fo[c + 1] as usize];
    let nb = |t: usize| &nv[no[t] as usize..no[t + 1] as usize];
    let mut src = vec![0f32; n];
    for r in rf.chunks(3) {
        if !(r[2] > 0.0) {
            continue;
        }
        let b = fc(r[1] as usize);
        for &t in fc(r[0] as usize) {
            let i = t as usize;
            if b.contains(&t) && land[i] != 0.0 && r[2] > src[i] as f64 {
                src[i] = r[2] as f32;
            }
        }
    }
    let (runmm, kk, rr, qlo, qhi) = (p[0], p[1], p[2], p[3], 8.0f64);
    let mut rvw = vec![0f32; n];
    let mut seen = vec![0usize; n];
    for i in 0..n {
        if !(src[i] > 0.0) {
            continue;
        }
        let q = ((src[i] as f64 * runmm / kk / qlo).ln() / (qhi / qlo).ln()).min(1.0).max(0.0);
        let strength = p[4] + p[5] * q * q;
        let reach = (rr * q * q + p[6]).floor();
        let mut front = vec![i];
        seen[i] = i + 1;
        let mut d = 0.0;
        while d <= reach {
            let v = strength * (1.0 - d / (reach + 1.0));
            let mut next = Vec::new();
            for &t in &front {
                if v > rvw[t] as f64 {
                    rvw[t] = v as f32;
                }
                if d < reach {
                    for &j in nb(t) {
                        let j = j as usize;
                        if land[j] != 0.0 && seen[j] != i + 1 {
                            seen[j] = i + 1;
                            next.push(j);
                        }
                    }
                }
            }
            front = next;
            d += 1.0;
        }
    }
    let mut wv: Vec<f32> = lk.iter().map(|&x| if x != 0.0 { 1.0 } else { 0.0 }).collect();
    for _ in 0..rr as usize {
        let mut nw = wv.clone();
        for i in 0..n {
            if land[i] == 0.0 {
                continue;
            }
            for &j in nb(i) {
                let c = wv[j as usize] as f64 - 1.0 / (rr + 1.0);
                if c > nw[i] as f64 {
                    nw[i] = c as f32;
                }
            }
        }
        wv = nw;
    }
    let o = std::slice::from_raw_parts_mut(o, 2 * n);
    for i in 0..n {
        o[i] = wv[i].max(rvw[i]) as f64;
        o[n + i] = rvw[i] as f64;
    }
}

// v23: 육지에서 끊긴 강 잇기
pub(crate) unsafe extern "C" fn hp_drain_ends(
    rvp: *const f64,
    cno: *const f64,
    cnv: *const f64,
    fo: *const f64,
    fv: *const f64,
    land: *const f64,
    lk: *const f64,
    recv: *const f64,
    n: usize,
    k: usize,
    out: *mut f64,
) {
    let s = std::slice::from_raw_parts::<f64>;
    let (cno, fo, land, lk, recv) = (s(cno, k + 1), s(fo, k + 1), s(land, n), s(lk, n), s(recv, k));
    let (cnv, fv) = (s(cnv, cno[k] as usize), s(fv, fo[k] as usize));
    let rv = std::slice::from_raw_parts_mut(out, k);
    rv.copy_from_slice(s(rvp, k));
    let wet = |c: usize| {
        fv[fo[c] as usize..fo[c + 1] as usize].iter().any(|&t| land[t as usize] == 0.0 || lk[t as usize] != 0.0)
    };
    let mut hi = vec![false; k];
    for i in 0..k {
        if rv[i] >= 0.0 {
            hi[rv[i] as usize] = true;
        }
    }
    for i in 0..k {
        if !hi[i] || rv[i] >= 0.0 {
            continue;
        }
        let mut x = i;
        let mut steps = 0;
        while steps < k && rv[x] < 0.0 && !wet(x) {
            let y = recv[x];
            if y < 0.0 {
                break;
            }
            rv[x] = y;
            x = y as usize;
            steps += 1;
        }
    }
    for i in 0..k {
        if rv[i] >= 0.0 {
            hi[rv[i] as usize] = true;
        }
    }
    let mut par = vec![0usize; k];
    let mut seen = vec![0usize; k];
    for i in 0..k {
        if !hi[i] || rv[i] >= 0.0 || wet(i) {
            continue;
        }
        let id = i + 1;
        seen[i] = id;
        let mut q = vec![i];
        let mut hit = None;
        let mut h = 0;
        while h < q.len() && hit.is_none() && h < 4000 {
            let c = q[h];
            h += 1;
            for &y in &cnv[cno[c] as usize..cno[c + 1] as usize] {
                let y = y as usize;
                if seen[y] == id {
                    continue;
                }
                seen[y] = id;
                par[y] = c;
                if wet(y) {
                    hit = Some(y);
                    break;
                }
                if rv[y] >= 0.0 {
                    let mut w = y;
                    let mut m = 0;
                    while rv[w] >= 0.0 && m < k {
                        m += 1;
                        w = rv[w] as usize;
                    }
                    if w != i {
                        hit = Some(y);
                        break;
                    }
                }
                q.push(y);
            }
        }
        if let Some(mut t) = hit {
            while t != i {
                let p = par[t];
                rv[p] = t as f64;
                t = p;
            }
        }
    }
}

// 얕은 바다 거칠기, 내륙 웅덩이 메우기, 계곡 파기 (ch 는 f32 정밀도 유지)
pub(crate) unsafe extern "C" fn hp_shape_land(
    chp: *const f64,
    vh: *const f64,
    c: *const f64,
    cno: *const f64,
    cnv: *const f64,
    p: *const f64,
    k: usize,
    np: usize,
    out: *mut f64,
) {
    let s = std::slice::from_raw_parts::<f64>;
    let (vh, c, cno, p) = (s(vh, k), s(c, 3 * k), s(cno, k + 1), s(p, np));
    let cnv = s(cnv, cno[k] as usize);
    let mut ch: Vec<f32> = s(chp, k).iter().map(|&x| x as f32).collect();
    let sea = p[0];
    let seed = p[6] as u32;
    // c1538..=c1546 은 p[7..16], c1548..=c1563 은 p[16..32]
    let a = |i: usize| p[7 + i - 1538];
    let b = |i: usize| p[16 + i - 1548];
    let f = |x: f64, y: f64, z: f64| fbm3(x, y, z, seed);
    let (amp, dp, fr) = (p[1] * sea, p[2] * sea, p[3]);
    if amp > 0.0 {
        for i in 0..k {
            let d = (ch[i] as f64 - sea).abs();
            if d >= dp || vh[i] > a(1538) {
                continue;
            }
            let q = &c[3 * i..3 * i + 3];
            let w = 1.0 - sst(0.0, 1.0, d / dp);
            let wx = (f(q[0] * 5.0 + 61.0, q[1] * 5.0, q[2] * 5.0) - a(1539)) * a(1540);
            let wy = (f(q[0] * 5.0, q[1] * 5.0 + 67.0, q[2] * 5.0) - a(1541)) * a(1542);
            let wz = (f(q[0] * 5.0, q[1] * 5.0, q[2] * 5.0 + 73.0) - a(1543)) * a(1544);
            ch[i] = (ch[i] as f64
                + amp
                    * 5.0
                    * w
                    * (f((q[0] + wx) * fr + 29.0, (q[1] + wy) * fr + 31.0, (q[2] + wz) * fr + 37.0) - a(1545)))
                as f32;
        }
    }
    let mut seen = vec![false; k];
    for s0 in 0..k {
        if !((ch[s0] as f64) < sea) || seen[s0] {
            continue;
        }
        seen[s0] = true;
        let mut st = vec![s0];
        let mut m = Vec::new();
        while let Some(u) = st.pop() {
            m.push(u);
            for &w in &cnv[cno[u] as usize..cno[u + 1] as usize] {
                let w = w as usize;
                if !seen[w] && (ch[w] as f64) < sea {
                    seen[w] = true;
                    st.push(w);
                }
            }
        }
        if (m.len() as f64) < p[4] {
            for &x in &m {
                ch[x] = (sea + a(1546)) as f32;
            }
        }
    }
    for i in 0..k {
        if !(ch[i] as f64 > sea + b(1548)) || vh[i] > b(1549) {
            continue;
        }
        let q = &c[3 * i..3 * i + 3];
        let wx = (f(q[0] * 9.0 + 5.0, q[1] * 9.0, q[2] * 9.0) - b(1550)) * b(1551);
        let wy = (f(q[0] * 9.0, q[1] * 9.0 + 13.0, q[2] * 9.0) - b(1552)) * b(1553);
        let wz = (f(q[0] * 9.0, q[1] * 9.0, q[2] * 9.0 + 29.0) - b(1554)) * b(1555);
        let v1 =
            ((f((q[0] + wx) * 11.0 + 41.0, (q[1] + wy) * 11.0, (q[2] + wz) * 11.0) - b(1556)).abs() * 7.0).min(1.0);
        let v2 =
            ((f((q[0] + wx) * 25.0, (q[1] + wy) * 25.0 + 57.0, (q[2] + wz) * 25.0) - b(1557)).abs() * 7.0).min(1.0);
        let h = ch[i] as f64 - sea;
        let am = p[5] * (b(1558) + b(1559) * h);
        ch[i] = (sea + b(1560).max(h + am * (b(1561) * v1 + b(1562) * v2 - b(1563)))) as f32;
    }
    for (o, &x) in std::slice::from_raw_parts_mut(out, k).iter_mut().zip(&ch) {
        *o = x as f64;
    }
}

// 열곡과 화산섬
pub(crate) unsafe extern "C" fn hp_rift_islands(
    chp: *const f64,
    vh: *const f64,
    c: *const f64,
    t: *const f64,
    v: *const f64,
    nv: usize,
    p: *const f64,
    k: usize,
    out: *mut f64,
) {
    let s = std::slice::from_raw_parts::<f64>;
    let (c, t, v, p) = (s(c, 3 * k), s(t, 4 * k), s(v, 5 * nv), s(p, 8));
    let mut ch: Vec<f32> = s(chp, k).iter().map(|&x| x as f32).collect();
    let mut vh: Vec<f32> = s(vh, k).iter().map(|&x| x as f32).collect();
    let (sea, seed, n0) = (p[0], p[1] as u32, p[2] as usize);
    for i in 0..k {
        let q = &t[4 * i..4 * i + 4];
        if q[0] != 5.0 {
            continue;
        }
        let a = ((q[1] - 0.15) / 0.35).min(1.0).max(0.0);
        let x = q[2] / (0.022 * q[3]);
        let w = a * (-x * x * x * x).exp();
        let low = sea - 0.06;
        let h = ch[i] as f64;
        if w > 0.02 && h > low {
            ch[i] = (h + (low - h) * w) as f32;
        }
    }
    let dist = |a: &[f64], b: &[f64]| (a[0] - b[0]).hypot(a[1] - b[1]).hypot(a[2] - b[2]);
    let edge = dist(&c[0..3], &c[3 * n0..3 * n0 + 3]);
    for u in v.chunks(5) {
        let r = (u[3] * p[3]).max(3.0 * edge);
        let lim = (r * p[4]).cos();
        let mut near = Vec::new();
        let (mut top, mut base) = (-1.0f64, 0.0f64);
        for i in 0..k {
            let q = &c[3 * i..3 * i + 3];
            let d = (q[0] * u[0] + q[1] * u[1] + q[2] * u[2]) / (q[0] * q[0] + q[1] * q[1] + q[2] * q[2]).sqrt();
            if d < lim {
                continue;
            }
            near.push((i, d));
            if d > top {
                top = d;
                base = ch[i] as f64;
            }
        }
        let lift = sea + (1.0 - sea) * u[4] - base;
        if !(lift > 0.0) {
            continue;
        }
        for &(i, d) in &near {
            let q = &c[3 * i..3 * i + 3];
            let tt = d.min(1.0).acos()
                / (r * (1.0 + p[5] * (fbm3(q[0] * 40.0 + 5.0, q[1] * 40.0, q[2] * 40.0, seed) - p[6])));
            if tt < 1.0 {
                let old = ch[i] as f64;
                let nh = old.max(base + lift * (p[7] * (1.0 - tt)).min(1.0));
                vh[i] = (vh[i] as f64 + (nh - old)) as f32;
                ch[i] = nh as f32;
            }
        }
    }
    let o = std::slice::from_raw_parts_mut(out, 2 * k);
    for i in 0..k {
        o[i] = ch[i] as f64;
        o[k + i] = vh[i] as f64;
    }
}

// v29: 응력 없는 대륙 내부의 기복
pub(crate) unsafe extern "C" fn hp_interior_relief(
    ch: *const f64,
    c: *const f64,
    f: *const f64,
    st: *const f64,
    nt: usize,
    p: *const f64,
    np: usize,
    k: usize,
    out: *mut f64,
) {
    let s = std::slice::from_raw_parts::<f64>;
    let (ch, c, f, st, p) = (s(ch, k), s(c, 3 * k), s(f, 3 * k), s(st, nt), s(p, np));
    let (sea, seed) = (p[0], p[3] as u32);
    let a = |i: usize| p[4 + i - 1489];
    let n = |x: f64, y: f64, z: f64| fbm3(x, y, z, seed);
    let o = std::slice::from_raw_parts_mut(out, k);
    for i in 0..k {
        o[i] = ch[i];
        let above = ch[i] - sea;
        if above <= 0.0 {
            continue;
        }
        let ps =
            (st[f[3 * i] as usize].abs() + st[f[3 * i + 1] as usize].abs() + st[f[3 * i + 2] as usize].abs()) * a(1489);
        let calm = 1.0 - sst(a(1490), a(1491), ps);
        if calm <= 0.0 {
            continue;
        }
        let q = &c[3 * i..3 * i + 3];
        let wx = q[0] + a(1492) * (n(q[0] * 3.0 + 51.0, q[1] * 3.0, q[2] * 3.0) - a(1493));
        let wy = q[1] + a(1494) * (n(q[0] * 3.0, q[1] * 3.0 + 57.0, q[2] * 3.0) - a(1495));
        let wz = q[2] + a(1496) * (n(q[0] * 3.0, q[1] * 3.0, q[2] * 3.0 + 63.0) - a(1497));
        let swell = n(wx * a(1498) + 71.0, wy * a(1499), wz * a(1500)) - a(1501);
        let hill = n(wx * a(1502), wy * a(1503) + 83.0, wz * a(1504)) - a(1505);
        let scale = a(1518).max(a(1519).min(1.0 + p[1] * swell + p[2] * hill));
        o[i] = sea + above * (1.0 + (scale - 1.0) * calm);
    }
}
// 대륙 지각 셀 사이 옛 산맥
pub(crate) unsafe extern "C" fn hp_old_belts(
    chp: *const f64,
    up: *const f64,
    c: *const f64,
    cno: *const f64,
    cnv: *const f64,
    cell: *const f64,
    core: *const f64,
    nc: usize,
    p: *const f64,
    k: usize,
    out: *mut f64,
) {
    let s = std::slice::from_raw_parts::<f64>;
    let (c, cno, cell, core, p) = (s(c, 3 * k), s(cno, k + 1), s(cell, k), s(core, nc), s(p, 4));
    let cnv = s(cnv, cno[k] as usize);
    let mut ch: Vec<f32> = s(chp, k).iter().map(|&x| x as f32).collect();
    let mut up: Vec<f32> = s(up, k).iter().map(|&x| x as f32).collect();
    let (sea, sh, sw, seed) = (p[0], p[1], p[2], p[3] as u32);
    let nb = |i: usize| &cnv[cno[i] as usize..cno[i + 1] as usize];
    let pt = |i: usize| [c[3 * i], c[3 * i + 1], c[3 * i + 2]];
    let dist = |a: [f64; 3], b: [f64; 3]| (a[0] - b[0]).hypot(a[1] - b[1]).hypot(a[2] - b[2]);
    let unit = |v: [f64; 3]| {
        let mut l = v[0].hypot(v[1]).hypot(v[2]);
        if l == 0.0 {
            l = 1.0;
        }
        [v[0] / l, v[1] / l, v[2] / l]
    };
    let f = |x: f64, y: f64, z: f64| fbm3(x, y, z, seed);
    // JS 의 봉합선 순위 매기기는 결과에 쓰이지 않고 난수만 소비하므로 같은 횟수만 뽑는다
    let mut seams = std::collections::HashSet::new();
    for i in 0..k {
        if cell[i] < 0.0 || (ch[i] as f64) < sea {
            continue;
        }
        for &w in nb(i) {
            let x = cell[w as usize];
            if x < 0.0 || x == cell[i] {
                continue;
            }
            seams.insert((cell[i].min(x) as i64, cell[i].max(x) as i64));
        }
    }
    for _ in 0..seams.len() {
        rnd();
    }
    let edge = dist(pt(0), pt(nb(0)[0] as usize)).max(1e-4);
    let mut ob = vec![0f32; k];
    let mut d = vec![0f64; k];
    let mut from = vec![0usize; k];
    let mut lay = |src: &[usize], ch: &[f32]| {
        let mut m = [0.0; 3];
        for &i in src {
            let q = pt(i);
            for j in 0..3 {
                m[j] += q[j];
            }
        }
        let m = unit(m);
        let far = |q: [f64; 3]| {
            let (mut b, mut bd) = (src[0], -1.0);
            for &i in src {
                let x = dist(pt(i), q);
                if x > bd {
                    bd = x;
                    b = i;
                }
            }
            pt(b)
        };
        let a = far(m);
        let b = far(a);
        let nv = unit([a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]);
        let mut sp: Vec<usize> = src
            .iter()
            .cloned()
            .filter(|&i| {
                let q = pt(i);
                let bend = (f(q[0] * 9.0 + 2.0, q[1] * 9.0 + 9.0, q[2] * 9.0 + 4.0) - 0.5) * 0.22;
                (q[0] * nv[0] + q[1] * nv[1] + q[2] * nv[2] + bend).abs() < 1.8 * edge
            })
            .collect();
        if sp.is_empty() {
            sp = src.to_vec();
        }
        let age = rnd();
        let h = sh * (1.0 - 0.4 * age);
        let w = (1.5 * edge).max(sw * (1.0 + 0.6 * age) * std::f64::consts::PI / 180.0);
        for x in d.iter_mut() {
            *x = 1e9;
        }
        let mut q = Vec::new();
        for &i in &sp {
            if d[i] > 0.0 {
                d[i] = 0.0;
                from[i] = i;
                q.push(i);
            }
        }
        let mut h0 = 0;
        while h0 < q.len() {
            let c0 = q[h0];
            h0 += 1;
            for &v in nb(c0) {
                let v = v as usize;
                let x = dist(pt(v), pt(from[c0]));
                if x < d[v] && x < 2.2 * w {
                    d[v] = x;
                    from[v] = from[c0];
                    q.push(v);
                }
            }
        }
        for i in 0..k {
            if d[i] >= 1e9 || (ch[i] as f64) < sea {
                continue;
            }
            let q = pt(i);
            let t = (d[i] / w + (f(q[0] * 14.0 + 4.0, q[1] * 14.0 + 8.0, q[2] * 14.0 + 2.0) - 0.5) * 0.5).max(0.0);
            let massif = sst(0.3, 0.7, f(q[0] * 18.0 + 31.0, q[1] * 18.0 + 17.0, q[2] * 18.0 + 5.0));
            let ridge = 1.0 - (2.0 * f(q[0] * 45.0 + 7.0, q[1] * 45.0 + 3.0, q[2] * 45.0 + 11.0) - 1.0).abs();
            let g = (-t * t).exp() * (0.82 + 0.18 * massif) * (1.0 - 0.18 * (1.0 - age * 0.5) * (1.0 - ridge * ridge));
            let lift = h * (1.0 - sea) * g;
            if lift > ob[i] as f64 {
                ob[i] = lift as f32;
            }
        }
    };
    for &id in core {
        let src: Vec<usize> = (0..k).filter(|&i| cell[i] == id && ch[i] as f64 >= sea).collect();
        if !src.is_empty() {
            lay(&src, &ch);
        }
    }
    let mut land = std::collections::BTreeMap::<i64, Vec<usize>>::new();
    for i in 0..k {
        if cell[i] >= 0.0 && !core.contains(&cell[i]) && ch[i] as f64 >= sea {
            land.entry(cell[i] as i64).or_default().push(i);
        }
    }
    let mut pool: Vec<Vec<usize>> = land.into_values().filter(|v| v.len() >= 40).collect();
    let mut extra = 0;
    while extra < 4 && !pool.is_empty() {
        let j = (rnd() * pool.len() as f64) as usize;
        let src = pool.remove(j);
        lay(&src, &ch);
        extra += 1;
    }
    for i in 0..k {
        if ob[i] > 0.0 {
            ch[i] = (ch[i] as f64 + 0.3 * ob[i] as f64) as f32;
            up[i] = (up[i] as f64 + 2.5 * ob[i] as f64 / (sh * (1.0 - sea))) as f32;
            ob[i] = (ob[i] as f64 * 0.7) as f32;
        }
    }
    let o = std::slice::from_raw_parts_mut(out, 3 * k);
    for i in 0..k {
        o[i] = ch[i] as f64;
        o[k + i] = up[i] as f64;
        o[2 * k + i] = ob[i] as f64;
    }
}
