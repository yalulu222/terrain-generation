use crate::core_defs::{climate_geometry, grid, hp_wind_rotate, hyp3, mix, Col, Rgb, CLIM};
use crate::crust_map::{hp_terrain_field_batch, hp_terrain_volcano_batch};
use crate::erosion_rivers::{
    hp_anabranch, hp_calm, hp_chains, hp_coast_current, hp_dampness, hp_delta, hp_drain_ends, hp_hydro_lakes,
    hp_moist_prep, hp_pit_fill, hp_river_basins, hp_river_cleanup, hp_river_tiles, hp_settle, hp_tile_finish,
};
use crate::fire_biome::{hp_carve, hp_climate_cells, hp_ebm_solve, hp_fu_runoff, hp_space_rivers};
use crate::grid::{fbm3, hp_climate_firstpass, hp_wind_static_batch, vn};
use crate::rain_names::{
    hp_climate_final, hp_climate_init, hp_land_rank, hp_rain_field, hp_sample_map, hp_vol_grid, hp_vol_grid_ptr,
    ocean_solve, wind_apply,
};
use crate::relief::mix_in;
use crate::terrain_field::hp_tec_many;
use crate::water_flow::{hp_c_ptr, hp_river_channel_select, hp_tree_kernel};
// ===== 강 그래프 (JS RG): 마디·구간·줄기·수계 =====
pub(crate) static SEGQ: std::sync::Mutex<Vec<[i32; 2]>> = std::sync::Mutex::new(Vec::new()); // 구간별 [차수, 수계]
pub(crate) static RG_JSON: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
pub(crate) static RG_OUT: std::sync::Mutex<Vec<f64>> = std::sync::Mutex::new(Vec::new());
pub(crate) static RG_SLOPE: std::sync::Mutex<Vec<f64>> = std::sync::Mutex::new(Vec::new());
pub(crate) fn jn(x: f64) -> String {
    if x.is_finite() {
        format!("{x}")
    } else {
        "null".into()
    }
}
pub(crate) fn jl<T: std::fmt::Display>(v: &[T]) -> String {
    let mut s = String::from("[");
    for (i, x) in v.iter().enumerate() {
        if i > 0 {
            s.push(',')
        }
        s.push_str(&x.to_string())
    }
    s.push(']');
    s
}
pub(crate) struct Node {
    pub(crate) corner: usize,
    pub(crate) kind: &'static str,
    pub(crate) ins: Vec<usize>,
    pub(crate) outs: Vec<usize>,
    pub(crate) order: u8,
}
pub(crate) struct Seg {
    pub(crate) from: usize,
    pub(crate) to: usize,
    pub(crate) corners: Vec<usize>,
    pub(crate) river: usize,
    pub(crate) len: f64,
    pub(crate) d: f64,
    pub(crate) din: f64,
    pub(crate) width: f64,
    pub(crate) order: u8,
    pub(crate) basin: f64,
    pub(crate) drop: f64,
    pub(crate) slope: f64,
    pub(crate) system: i64,
    pub(crate) dist: bool,
    pub(crate) share: f64,
    pub(crate) rejoin: bool,
}
pub(crate) struct Stem {
    pub(crate) p: Vec<usize>,
    pub(crate) a: Vec<f64>,
    pub(crate) s: Vec<f64>,
    pub(crate) sea: bool,
    pub(crate) segs: Vec<usize>,
    pub(crate) dist: bool,
}
// p = [sea, lcnt, C1713, C1714, C1715, C1706], ex = 분류수로마다 [길이, share, 합류여부, 꼭짓점...]
// hp_rg_ptr: cornerSeg k | basin k | order k | catchment k | faceArea k | tiles(8n+4+6k+2*ex) | hopRad
pub(crate) unsafe extern "C" fn hp_river_graph(
    f: *const f64,
    v: *const f64,
    off: *const f64,
    adj: *const f64,
    ch: *const f64,
    rv: *const f64,
    recv: *const f64,
    order: *const f64,
    acc: *const f64,
    cent: *const f64,
    apex: *const f64,
    join: *const f64,
    ex: *const f64,
    vo: *const f64,
    vi: *const f64,
    no: *const f64,
    ni: *const f64,
    p: *const f64,
    m_adj: usize,
    n_order: usize,
    ex_len: usize,
    m_v: usize,
    m_n: usize,
    n: usize,
    k: usize,
) -> usize {
    use std::slice::from_raw_parts as sl;
    let (vv, chs, rvs, accs, cen, apx, jo, exs, p) = (
        sl(v, 3 * n),
        sl(ch, k),
        sl(rv, k),
        sl(acc, k),
        sl(cent, 3 * k),
        sl(apex, k),
        sl(join, k),
        sl(ex, ex_len),
        sl(p, 6),
    );
    let (nos, nis) = (sl(no, n + 1), sl(ni, m_n));
    let (sea, lcnt) = (p[0], p[1]);
    let mut b9 = vec![0.0; 7 * k + 1];
    hp_river_basins(f, v, off, adj, ch, rv, recv, order, sea, p[2], m_adj, n_order, n, k, b9.as_mut_ptr());
    let ca: Vec<f64> = b9[..k].iter().map(|&x| x as f32 as f64).collect();
    let up: Vec<f64> = b9[k..2 * k].iter().map(|&x| x as f32 as f64).collect();
    let bsn = &b9[2 * k..3 * k];
    let cst = &b9[3 * k..4 * k];
    let nin = &b9[4 * k..5 * k];
    let ord = &b9[5 * k..6 * k];
    let nbas = b9[6 * k] as usize;
    let broot: Vec<usize> = b9[6 * k + 1..6 * k + 1 + nbas].iter().map(|&x| x as usize).collect();
    let pt = |a: &[f64], i: usize| [a[3 * i], a[3 * i + 1], a[3 * i + 2]];
    let chord = |a: [f64; 3], b: [f64; 3]| hyp3([a[0] - b[0], a[1] - b[1], a[2] - b[2]]);
    let arc = |a: [f64; 3], b: [f64; 3]| 2.0 * (chord(a, b) / 2.0).min(1.0).asin();
    let slope_of = |a: usize, b: usize| {
        let l = chord(pt(cen, a), pt(cen, b));
        (chs[a] - chs[b]).max(0.0) / if l == 0.0 { 1.0 } else { l }
    };
    let mut sls: Vec<f64> = (0..k).filter(|&i| rvs[i] >= 0.0).map(|i| slope_of(i, rvs[i] as usize)).collect();
    sls.sort_by(|a, b| a.total_cmp(b));
    let mut med = if sls.is_empty() { 0.0 } else { sls[sls.len() >> 1] };
    if med == 0.0 {
        med = p[5]
    }
    let mut mc = vec![-1.0f64; k];
    for a in 0..k {
        if rvs[a] >= 0.0 {
            let q = rvs[a] as usize;
            if mc[q] < 0.0 || accs[a] > accs[mc[q] as usize] {
                mc[q] = a as f64
            }
        }
    }
    let mut cho = vec![0.0; 3 * k + 2];
    hp_chains(rv, mc.as_ptr(), k, cho.as_mut_ptr());
    let mut nodes: Vec<Node> = Vec::new();
    let mut nid = vec![usize::MAX; k];
    let mut segs: Vec<Seg> = Vec::new();
    let mut stems: Vec<Stem> = Vec::new();
    let mut seg_out = vec![-1i64; k];
    let mut node = |c: usize, nodes: &mut Vec<Node>| -> usize {
        if nid[c] == usize::MAX {
            nid[c] = nodes.len();
            let kind = if rvs[c] < 0.0 {
                "mouth"
            } else if apx[c] != 0.0 {
                "bifurcation"
            } else if jo[c] != 0.0 || nin[c] >= 2.0 {
                "confluence"
            } else {
                "source"
            };
            nodes.push(Node { corner: c, kind, ins: vec![], outs: vec![], order: ord[c] as u8 })
        }
        nid[c]
    };
    let mut make =
        |cs: Vec<usize>, rid: usize, nodes: &mut Vec<Node>, segs: &mut Vec<Seg>, seg_out: &mut Vec<i64>| -> usize {
            let id = segs.len();
            let last = cs[cs.len() - 1];
            let a = node(cs[0], nodes);
            let b = node(last, nodes);
            let pen = cs[cs.len().saturating_sub(2)];
            let drop = (chs[cs[0]] - chs[last]).max(0.0);
            let mut len = 0.0;
            for j in 0..cs.len() - 1 {
                seg_out[cs[j]] = id as i64;
                len += arc(pt(cen, cs[j]), pt(cen, cs[j + 1]))
            }
            let d = accs[pen] / lcnt;
            nodes[a].outs.push(id);
            nodes[b].ins.push(id);
            segs.push(Seg {
                from: a,
                to: b,
                river: rid,
                len,
                d,
                din: accs[cs[0]] / lcnt,
                width: p[3] * d.sqrt(),
                order: ord[cs[0]] as u8,
                basin: up[pen],
                drop,
                slope: drop / if len == 0.0 { 1.0 } else { len },
                system: -1,
                dist: false,
                share: 0.0,
                rejoin: false,
                corners: cs,
            });
            id
        };
    let cnt = cho[0] as usize;
    let base = k + 2;
    for ci in 0..cnt {
        let pts: Vec<usize> =
            cho[base + cho[1 + ci] as usize..base + cho[2 + ci] as usize].iter().map(|&x| x as usize).collect();
        let m = pts.len();
        let last = pts[m - 1];
        let mut st = Stem {
            a: pts.iter().map(|&c| accs[c]).collect(),
            s: Vec::with_capacity(m),
            sea: rvs[last] < 0.0 && chs[last] < sea,
            segs: vec![],
            dist: false,
            p: vec![],
        };
        for ix in 0..m {
            let s2 = if ix < m - 1 {
                slope_of(pts[ix], pts[ix + 1])
            } else if ix > 0 {
                st.s[ix - 1] * med
            } else {
                0.0
            };
            st.s.push(s2 / med)
        }
        let mut cut = 0;
        for j in 1..m {
            let c = pts[j];
            if j == m - 1 || nin[c] >= 2.0 || apx[c] != 0.0 || jo[c] != 0.0 {
                let id = make(pts[cut..=j].to_vec(), ci, &mut nodes, &mut segs, &mut seg_out);
                st.segs.push(id);
                cut = j
            }
        }
        st.p = pts;
        stems.push(st);
    }
    let mut tex: Vec<f64> = Vec::new();
    let mut at = 0;
    while at < ex_len {
        let len = exs[at] as usize;
        let (share, jn_) = (exs[at + 1], exs[at + 2] != 0.0);
        let pts: Vec<usize> = exs[at + 3..at + 3 + len].iter().map(|&x| x as usize).collect();
        at += 3 + len;
        let sv = seg_out[pts[0]];
        let sid = stems.len();
        let id = make(pts.clone(), sid, &mut nodes, &mut segs, &mut seg_out);
        seg_out[pts[0]] = sv;
        segs[id].dist = true;
        segs[id].share = share;
        segs[id].rejoin = jn_;
        tex.push(id as f64);
        tex.push(len as f64);
        tex.extend(pts.iter().map(|&x| x as f64));
        stems.push(Stem {
            a: pts.iter().map(|&c| accs[c]).collect(),
            s: vec![1.0; len],
            sea: !jn_,
            segs: vec![id],
            dist: true,
            p: pts,
        });
    }
    let next: Vec<i64> = segs.iter().map(|g| nodes[g.to].outs.first().map_or(-1, |&x| x as i64)).collect();
    // 수계: 같은 하구에 닿는 구간
    struct Sys {
        mouth: usize,
        mseg: usize,
        basin: f64,
        area: f64,
        d: f64,
        max: u8,
        sea: bool,
        segs: Vec<usize>,
    }
    let mut sys: Vec<Sys> = Vec::new();
    let mut seen = vec![false; segs.len()];
    for i in 0..segs.len() {
        if segs[i].dist {
            continue;
        }
        let mut path = Vec::new();
        let mut x = i as i64;
        while x >= 0 && segs[x as usize].system < 0 && !seen[x as usize] {
            seen[x as usize] = true;
            path.push(x as usize);
            x = next[x as usize]
        }
        let sy = if x >= 0 && segs[x as usize].system >= 0 {
            segs[x as usize].system
        } else if let Some(&l) = path.last() {
            let g = &segs[l];
            let mo = nodes[g.to].corner;
            sys.push(Sys {
                mouth: mo,
                mseg: l,
                basin: bsn[g.corners[g.corners.len().saturating_sub(2)]],
                area: g.basin,
                d: g.d,
                max: 0,
                sea: chs[mo] < sea,
                segs: vec![],
            });
            sys.len() as i64 - 1
        } else {
            segs[i].system
        };
        for &q in &path {
            segs[q].system = sy
        }
        let s = &mut sys[sy as usize];
        s.segs.push(i);
        if segs[i].order > s.max {
            s.max = segs[i].order
        }
    }
    for i in 0..segs.len() {
        if !segs[i].dist {
            continue;
        }
        let sy = nodes[segs[i].from].outs.first().map_or(-1, |&m| segs[m].system);
        segs[i].system = sy;
        if sy >= 0 {
            sys[sy as usize].segs.push(i)
        }
    }
    // 타일 대응
    let so: Vec<f64> = seg_out.iter().map(|&x| x as f64).collect();
    let tlen = 8 * n + 4 + 6 * k + 2 * tex.len();
    let mut tr = vec![0.0; tlen];
    hp_river_tiles(
        f,
        rv,
        so.as_ptr(),
        acc,
        tex.as_ptr(),
        vo,
        vi,
        no,
        ni,
        bsn.as_ptr(),
        cst.as_ptr(),
        lcnt,
        p[4],
        tex.len(),
        m_v,
        m_n,
        n,
        k,
        tr.as_mut_ptr(),
        tlen,
    );
    let (mut hr, mut hc) = (0.0, 0.0);
    let mut t = 0;
    while t < n {
        hr += arc(pt(vv, t), pt(vv, nis[nos[t] as usize] as usize));
        hc += 1.0;
        t += 7
    }
    // JSON
    let mut has = vec![false; nbas];
    for s in &sys {
        if s.basin >= 0.0 && (s.basin as usize) < nbas {
            has[s.basin as usize] = true
        }
    }
    let mut j = format!("{{\"basinRoot\":{},\"basins\":[", jl(&broot));
    for (i, &r) in broot.iter().enumerate() {
        if i > 0 {
            j.push(',')
        }
        j.push_str(&format!("{{\"id\":{i},\"root\":{r},\"area\":{},\"hasRiver\":{}}}", jn(up[r]), has[i]))
    }
    j.push_str("],\"nodes\":[");
    for (i, x) in nodes.iter().enumerate() {
        if i > 0 {
            j.push(',')
        }
        j.push_str(&format!("{{\"id\":{i},\"corner\":{},\"kind\":\"{}\",\"inSegs\":{},\"outSeg\":{},\"outSegs\":{},\"streamOrder\":{}}}",x.corner,x.kind,jl(&x.ins),x.outs.first().map_or(-1,|&q|q as i64),jl(&x.outs),x.order))
    }
    j.push_str("],\"segs\":[");
    unsafe {
        let mut segment_queue = SEGQ.lock().expect("segment queue mutex poisoned");
        segment_queue.clear();
        segment_queue.extend(segs.iter().map(|g| [g.order as i32, g.system as i32]));
    }
    for (i, g) in segs.iter().enumerate() {
        if i > 0 {
            j.push(',')
        }
        j.push_str(&format!("{{\"id\":{i},\"from\":{},\"to\":{},\"corners\":{},\"river\":{},\"length\":{},\"discharge\":{},\"dischargeIn\":{},\"width\":{},\"streamOrder\":{},\"basinArea\":{},\"drop\":{},\"slope\":{},\"slopeNorm\":{},\"system\":{},\"next\":{},\"nexts\":{}",g.from,g.to,jl(&g.corners),g.river,jn(g.len),jn(g.d),jn(g.din),jn(g.width),g.order,jn(g.basin),jn(g.drop),jn(g.slope),jn(g.slope/med),g.system,next[i],jl(&nodes[g.to].outs)));
        if g.dist {
            j.push_str(&format!(",\"dist\":true,\"share\":{}", jn(g.share)));
            if g.rejoin {
                j.push_str(",\"rejoins\":true")
            }
        }
        j.push('}')
    }
    j.push_str("],\"systems\":[");
    for (i, s) in sys.iter().enumerate() {
        if i > 0 {
            j.push(',')
        }
        j.push_str(&format!("{{\"id\":{i},\"mouth\":{},\"mouthSeg\":{},\"basin\":{},\"basinArea\":{},\"discharge\":{},\"maxOrder\":{},\"sea\":{},\"segs\":{}}}",s.mouth,s.mseg,s.basin,jn(s.area),jn(s.d),s.max,s.sea,jl(&s.segs)))
    }
    j.push_str("],\"stems\":[");
    for (i, s) in stems.iter().enumerate() {
        if i > 0 {
            j.push(',')
        }
        let a: Vec<String> = s.a.iter().map(|&x| jn(x)).collect();
        let sv: Vec<String> = s.s.iter().map(|&x| jn(x)).collect();
        j.push_str(&format!(
            "{{\"id\":{i},\"p\":{},\"a\":{},\"s\":{},\"sea\":{},\"segs\":{}{}}}",
            jl(&s.p),
            jl(&a),
            jl(&sv),
            s.sea,
            jl(&s.segs),
            if s.dist { ",\"dist\":true" } else { "" }
        ))
    }
    j.push_str("]}");
    *RG_SLOPE.lock().expect("river slope mutex poisoned") = segs
        .iter()
        .map(|g| {
            let x = g.slope / med;
            if x.is_finite() {
                x
            } else {
                0.0
            }
        })
        .collect();
    let mut o = RG_OUT.lock().expect("river graph output mutex poisoned");
    o.clear();
    o.extend_from_slice(&so);
    o.extend_from_slice(bsn);
    o.extend_from_slice(ord);
    o.extend_from_slice(&up);
    o.extend_from_slice(&ca);
    o.extend_from_slice(&tr);
    o.push(hr / hc);
    let l = j.len();
    *RG_JSON.lock().expect("river graph JSON mutex poisoned") = j;
    l
}
#[no_mangle]
pub unsafe extern "C" fn hp_rg_json() -> *const u8 {
    RG_JSON.lock().expect("river graph JSON mutex poisoned").as_ptr()
}

// ===== 강 단계 지휘부: 삼각주 → 분류 → 호수 → 끊긴 강 → 정리 → 습기 → 강 그래프. 데이터는 Rust 안에서만 오간다 =====
pub(crate) static RS_OUT: std::sync::Mutex<Vec<f64>> = std::sync::Mutex::new(Vec::new());
// 입력 = [길이, 값...] 블록이 순서대로: cnOff cnAdj f cent v vfOff vfAdj nbOff nbAdj ch ch0 pri U rv recv order acc mc rw land lk0 cl CK VT dl ht kind prn pDelta pAna pLake pClean pDamp pGraph
pub(crate) unsafe fn hp_river_stage(input: &[f64]) -> usize {
    let mut blocks = F64BlockReader::new(input);
    let mut next = || blocks.read();
    let (cno, cnv, f, cent, v, vfo, vfv, nbo, nbv) =
        (next(), next(), next(), next(), next(), next(), next(), next(), next());
    let (mut ch, ch0, pri, u, _, mut recv, mut order, mut acc, _, rw, land) =
        (next(), next(), next(), next(), next(), next(), next(), next(), next(), next(), next());
    let (_, cl, ck, vt, mut dl, mut ht, mut kind, mut prn) =
        (next(), next(), next(), next(), next(), next(), next(), next());
    let (pd, pa, pl, pc, pm, pg, ps) = (next(), next(), next(), next(), next(), next(), next());
    let k = ch.len();
    let n = land.len();
    let m = cnv.len();
    let sea = pd[0];
    let r32 = |x: f64| x as f32 as f64;
    let tiles = |c: usize| [f[3 * c] as usize, f[3 * c + 1] as usize, f[3 * c + 2] as usize];
    let mut apex = vec![0.0; k];
    let mut join = vec![0.0; k];
    let mut blocked = vec![0.0; k];
    let mut chan: Vec<(Vec<usize>, f64, bool)> = Vec::new();
    // 수로 선택 → 간격 정리 → 하구 마무리
    let (level, oklat) = (ps[1], ps[2]);
    let vfl = |i: usize| &vfv[vfo[i] as usize..vfo[i + 1] as usize];
    let lk0: Vec<f64> = (0..n)
        .map(|i| {
            if land[i] != 0.0 && vfl(i).iter().map(|&c| cl[c as usize]).sum::<f64>() >= vfl(i).len() as f64 * ps[8] {
                1.0
            } else {
                0.0
            }
        })
        .collect();
    let chf: Vec<f32> = ch.iter().map(|&x| x as f32).collect();
    let accf: Vec<f32> = acc.iter().map(|&x| x as f32).collect();
    let mut rci: Vec<i32> = recv.iter().map(|&x| x as i32).collect();
    let mut ordu: Vec<u32> = order.iter().map(|&x| x as u32).collect();
    let cy: Vec<f64> = (0..k).map(|c| cent[3 * c + 1]).collect();
    let (mut okp, mut sel, mut spaced, mut thr) = (vec![0u8; k], vec![0u8; k], vec![0u8; k], [0.0f64]);
    hp_river_channel_select(&chf, &rci, &accf, &ordu, &cy, sea, level, oklat, &mut okp, &mut sel, &mut thr[0]);
    let ok_edge = |a: usize, b: usize| {
        if cent[3 * a + 1].abs().max(cent[3 * b + 1].abs()) > oklat {
            return false;
        }
        let fb = tiles(b);
        tiles(a).iter().all(|&t| !fb.contains(&t) || (land[t] != 0.0 && lk0[t] == 0.0))
    };
    {
        let mut a: Vec<i32> = cno.iter().map(|&x| x as i32).collect();
        a.extend(cnv.iter().map(|&x| x as i32));
        let ok0: Vec<u8> = (0..k)
            .map(|q| {
                let r = rci[q];
                (r >= 0 && okp[q] != 0 && ok_edge(q, r as usize)) as u8
            })
            .collect();
        hp_space_rivers(
            k,
            a.as_ptr(),
            cnv.len(),
            sel.as_ptr(),
            ch.as_ptr(),
            ok0.as_ptr(),
            rci.as_mut_ptr(),
            ordu.as_mut_ptr(),
            ordu.len(),
            acc.as_mut_ptr(),
            ps[3..7].as_ptr(),
            sea,
            spaced.as_mut_ptr(),
        );
    }
    for x in &mut acc {
        *x = r32(*x)
    }
    recv = rci.iter().map(|&x| x as f64).collect();
    order = ordu.iter().map(|&x| x as f64).collect();
    let mut rv = vec![-1.0f64; k];
    for c in 0..k {
        let r = rci[c];
        if spaced[c] != 0 && ch[c] >= sea && r >= 0 && okp[c] != 0 && ok_edge(c, r as usize) {
            rv[c] = r as f64
        }
    }
    {
        let mut hin = vec![false; k];
        for c in 0..k {
            if rv[c] >= 0.0 {
                hin[rv[c] as usize] = true
            }
        }
        for c in 0..k {
            if hin[c] && rv[c] < 0.0 && ch[c] >= sea && cl[c] == 0.0 {
                let r = rci[c];
                if r < 0 {
                    continue;
                }
                let r = r as usize;
                if ok_edge(c, r)
                    && cent[3 * c + 1].abs().max(cent[3 * r + 1].abs()) <= ps[7]
                    && (ch[r] < sea || cl[r] != 0.0 || tiles(r).iter().any(|&t| land[t] == 0.0 || lk0[t] != 0.0))
                {
                    rv[c] = r as f64
                }
            }
        }
    }
    let mut mc = vec![-1.0f64; k];
    for a in 0..k {
        if rv[a] >= 0.0 {
            let q = rv[a] as usize;
            if mc[q] < 0.0 || acc[a] > acc[mc[q] as usize] {
                mc[q] = a as f64
            }
        }
    }
    let mut topo: Vec<f64> = Vec::new();
    let mut outs: Vec<f64> = Vec::new();
    // 삼각주
    let len = 16 * k + n + 16;
    let mut r = vec![0.0; len];
    hp_delta(
        cno.as_ptr(),
        cnv.as_ptr(),
        f.as_ptr(),
        cent.as_ptr(),
        ch.as_ptr(),
        u.as_ptr(),
        rv.as_ptr(),
        recv.as_ptr(),
        order.as_ptr(),
        acc.as_ptr(),
        mc.as_ptr(),
        rw.as_ptr(),
        land.as_ptr(),
        lk0.as_ptr(),
        pd.as_ptr(),
        m,
        order.len(),
        n,
        k,
        r.as_mut_ptr(),
        len,
    );
    let mut q = 8 * k + n;
    let ng = r[q] as usize;
    q += 1;
    if ng > 0 {
        let mut rd = |cnt: usize| {
            let a = r[q..q + cnt].to_vec();
            q += cnt;
            a
        };
        for _ in 0..ng {
            let l = rd(1)[0] as usize;
            let main = rd(l);
            rd(1);
            let nf = rd(1)[0] as usize;
            for &c in &main {
                blocked[c as usize] = 1.0
            }
            for _ in 0..nf {
                let h = rd(3);
                let l = rd(1)[0] as usize;
                let path: Vec<usize> = rd(l).iter().map(|&x| x as usize).collect();
                apex[main[h[0] as usize] as usize] = 1.0;
                for &c in &path {
                    blocked[c] = 1.0
                }
                chan.push((path, h[1], false));
            }
        }
        for c in 0..k {
            ch[c] = r32(r[c]);
            acc[c] = r32(r[k + c]);
        }
        topo = r[2 * k..3 * k].to_vec();
        outs = r[3 * k..8 * k].to_vec();
        for t in 0..n {
            if r[8 * k + t] != 0.0 {
                dl[t] = 1.0;
                ht[t] = r32(sea + pd[8]);
                kind[t] = 2.0
            }
        }
    }
    // 분류수로(섬을 끼고 갈라졌다 다시 합류)
    let len = 12 * k + 16;
    let mut r = vec![0.0; len];
    let has = !topo.is_empty();
    let oin = if has { outs.clone() } else { vec![0.0] };
    hp_anabranch(
        cno.as_ptr(),
        cnv.as_ptr(),
        f.as_ptr(),
        cent.as_ptr(),
        ch.as_ptr(),
        rv.as_ptr(),
        recv.as_ptr(),
        acc.as_ptr(),
        rw.as_ptr(),
        land.as_ptr(),
        lk0.as_ptr(),
        apex.as_ptr(),
        blocked.as_ptr(),
        oin.as_ptr(),
        pa.as_ptr(),
        m,
        has as usize,
        n,
        k,
        r.as_mut_ptr(),
        len,
    );
    let mut q = 8 * k;
    let nl = r[q] as usize;
    q += 1;
    if nl > 0 {
        for c in 0..k {
            ch[c] = r32(r[c]);
            acc[c] = r32(r[k + c]);
        }
        topo = r[2 * k..3 * k].to_vec();
        outs = r[3 * k..8 * k].to_vec();
        for _ in 0..nl {
            let (join_at, share) = (r[q] as usize, r[q + 1]);
            q += 2;
            let l = r[q] as usize;
            q += 1;
            let alt: Vec<usize> = r[q..q + l].iter().map(|&x| x as usize).collect();
            q += l;
            apex[alt[0]] = 1.0;
            join[join_at] = 1.0;
            chan.push((alt, share, true));
        }
    }
    // 호수
    let vf = |i: usize| &vfv[vfo[i] as usize..vfo[i + 1] as usize];
    let mut lk = vec![0.0; n];
    for i in 0..n {
        if land[i] != 0.0 {
            let c5: f64 = vf(i).iter().map(|&c| cl[c as usize]).sum();
            if c5 >= vf(i).len() as f64 * pl[0] || ck[i] != 0.0 {
                lk[i] = 1.0
            }
        }
    }
    let fo: Vec<f64> = (0..=k).map(|i| (3 * i) as f64).collect();
    let y: Vec<f64> = (0..n).map(|i| v[3 * i + 1]).collect();
    let mut o = vec![0.0; 2 * n + k];
    hp_hydro_lakes(
        ch0.as_ptr(),
        pri.as_ptr(),
        acc.as_ptr(),
        prn.as_ptr(),
        cno.as_ptr(),
        cnv.as_ptr(),
        fo.as_ptr(),
        f.as_ptr(),
        vfo.as_ptr(),
        vfv.as_ptr(),
        nbo.as_ptr(),
        nbv.as_ptr(),
        y.as_ptr(),
        land.as_ptr(),
        dl.as_ptr(),
        vt.as_ptr(),
        lk.as_ptr(),
        ht.as_ptr(),
        rv.as_ptr(),
        pl[1..].as_ptr(),
        n,
        k,
        n,
        o.as_mut_ptr(),
    );
    for i in 0..n {
        lk[i] = (o[i] as i64 as u8) as f64;
        ht[i] = r32(o[n + i])
    }
    for c in 0..k {
        rv[c] = o[2 * n + c] as i32 as f64
    }
    let mut o = vec![0.0; k];
    hp_drain_ends(
        rv.as_ptr(),
        cno.as_ptr(),
        cnv.as_ptr(),
        fo.as_ptr(),
        f.as_ptr(),
        land.as_ptr(),
        lk.as_ptr(),
        recv.as_ptr(),
        n,
        k,
        o.as_mut_ptr(),
    );
    for c in 0..k {
        rv[c] = o[c] as i32 as f64
    }
    let cy: Vec<f64> = (0..k).map(|c| cent[3 * c + 1]).collect();
    hp_river_cleanup(
        rv.as_ptr(),
        cno.as_ptr(),
        cnv.as_ptr(),
        fo.as_ptr(),
        f.as_ptr(),
        land.as_ptr(),
        lk.as_ptr(),
        ch.as_ptr(),
        prn.as_ptr(),
        recv.as_ptr(),
        cy.as_ptr(),
        pc.as_ptr(),
        n,
        k,
        n,
        o.as_mut_ptr(),
    );
    for c in 0..k {
        rv[c] = o[c] as i32 as f64
    }
    // 살아남은 분류수로와 강 변
    let mut on = vec![false; k];
    for c in 0..k {
        if rv[c] >= 0.0 {
            on[c] = true;
            on[rv[c] as usize] = true
        }
    }
    let live: Vec<&(Vec<usize>, f64, bool)> = chan.iter().filter(|x| on[x.0[0]]).collect();
    let mut riv: Vec<f64> = Vec::new();
    let mut tr = vec![0u8; n];
    {
        let mut edge = |a: usize, b: usize| {
            riv.extend_from_slice(&[a as f64, b as f64, acc[a]]);
            let fb = tiles(b);
            for t in tiles(a) {
                if land[t] != 0.0 && fb.contains(&t) {
                    tr[t] = tr[t].wrapping_add(1)
                }
            }
        };
        for c in 0..k {
            if rv[c] >= 0.0 {
                edge(c, rv[c] as usize)
            }
        }
        for x in &live {
            for w in x.0.windows(2) {
                edge(w[0], w[1])
            }
        }
    }
    // 습기: pm = [C1712, runMM, RR, C1708..C1711]
    let prn_a = prn.clone();
    let dp = [pm[1], k as f64, pm[2], pm[3], pm[4], pm[5], pm[6]];
    let mut wet = vec![0.0; 2 * n];
    hp_dampness(
        riv.as_ptr(),
        riv.len() / 3,
        fo.as_ptr(),
        k,
        f.as_ptr(),
        nbo.as_ptr(),
        nbv.as_ptr(),
        land.as_ptr(),
        lk.as_ptr(),
        dp.as_ptr(),
        n,
        wet.as_mut_ptr(),
    );
    for x in &mut wet {
        *x = r32(*x)
    }
    for i in 0..n {
        if land[i] != 0.0 {
            prn[i] = r32(1.0 - (1.0 - prn[i]) * (1.0 - pm[0] * wet[i]))
        }
    }
    // 강 그래프: pg = [sea, lcnt, C1713, C1714, C1715, C1706]
    let mut ex: Vec<f64> = Vec::new();
    for x in &live {
        ex.extend_from_slice(&[x.0.len() as f64, x.1, if x.2 { 1.0 } else { 0.0 }]);
        ex.extend(x.0.iter().map(|&c| c as f64))
    }
    let jlen = hp_river_graph(
        f.as_ptr(),
        v.as_ptr(),
        cno.as_ptr(),
        cnv.as_ptr(),
        ch.as_ptr(),
        rv.as_ptr(),
        recv.as_ptr(),
        order.as_ptr(),
        acc.as_ptr(),
        cent.as_ptr(),
        apex.as_ptr(),
        join.as_ptr(),
        ex.as_ptr(),
        vfo.as_ptr(),
        vfv.as_ptr(),
        nbo.as_ptr(),
        nbv.as_ptr(),
        pg.as_ptr(),
        m,
        order.len(),
        ex.len(),
        vfv.len(),
        nbv.len(),
        n,
        k,
    );
    let mut out = RS_OUT.lock().expect("river stage output mutex poisoned");
    out.clear();
    out.extend_from_slice(&[
        jlen as f64,
        RG_OUT.lock().expect("river graph output mutex poisoned").len() as f64,
        if topo.is_empty() { 0.0 } else { 1.0 },
        (riv.len() / 3) as f64,
    ]);
    for a in [&ch, &rv, &acc, &dl, &ht, &kind, &lk, &prn, &prn_a] {
        out.extend_from_slice(a)
    }
    out.extend_from_slice(&wet);
    out.extend(tr.iter().map(|&x| x as f64));
    out.extend_from_slice(&topo);
    out.extend_from_slice(&outs);
    out.extend_from_slice(&riv);
    out.push(thr[0]);
    out.extend_from_slice(&recv);
    out.extend_from_slice(&order);
    out.len()
}
#[no_mangle]
pub unsafe extern "C" fn hp_river_stage_ptr() -> *const f64 {
    RS_OUT.lock().expect("river stage output mutex poisoned").as_ptr()
}

// ===== 지형 마무리 지휘부: 최종 기후 → 강수량 → 유출 → 수계 → 타일 마무리 =====
pub(crate) static TS_OUT: std::sync::Mutex<Vec<f64>> = std::sync::Mutex::new(Vec::new());
// 입력 = [길이, 값...] 블록: v nbOff nbAdj vfOff vfAdj f cnOff cnAdj ch ch0 rw stv c pClim pMisc pCoast pRain pCell pFu pTile
// pMisc = [sea, humRain, gTmp, hasEbm용 0]  출력 = h0 wd cur cuv so sst pr hu rcy prn rr rm huS q0 (타일) | rw runMM | recv acc order(k) orderN pri0 | ht land dist kind
pub(crate) unsafe fn hp_tile_stage(input: &[f64]) -> usize {
    let mut blocks = F64BlockReader::new(input);
    let mut next = || blocks.read();
    let (v, nbo, nbv, vfo, vfv, f, cno, cnv) = (next(), next(), next(), next(), next(), next(), next(), next());
    let (ch, ch0, rw0, stv, c, pc, pm, pco, pr_, pcl, pfu, pt) =
        (next(), next(), next(), next(), next(), next(), next(), next(), next(), next(), next(), next());
    let k = ch.len();
    let n = v.len() / 3;
    let m = nbv.len();
    let sea = pm[0];
    let seed = pc[2] as i64 as u32;
    let r32 = |x: f64| x as f32 as f64;
    let mut cf = vec![0.0; 14 * n];
    hp_climate_final(
        v.as_ptr(),
        nbo.as_ptr(),
        nbv.as_ptr(),
        vfo.as_ptr(),
        vfv.as_ptr(),
        ch.as_ptr(),
        c.as_ptr(),
        pc.as_ptr(),
        m,
        vfv.len(),
        k,
        c.len(),
        n,
        cf.as_mut_ptr(),
    );
    let col = |j: usize| cf[j * n..(j + 1) * n].iter().map(|&x| r32(x)).collect::<Vec<f64>>();
    let h0 = col(0);
    let wd = cf[n..4 * n].to_vec();
    let cur = col(4);
    let hu = col(11);
    let pr = col(10);
    let mut rr = pr.clone();
    let hr = pm[1];
    if hr > 0.0 {
        let (mut hm, mut hc, mut a, mut b) = (0.0, 0usize, 0.0, 0.0);
        for i in 0..n {
            if h0[i] >= sea {
                hm += hu[i];
                hc += 1
            }
        }
        hm /= (hc.max(1)) as f64;
        if hm == 0.0 {
            hm = 1.0
        }
        for i in 0..n {
            if h0[i] >= sea {
                a += rr[i];
                rr[i] = r32(rr[i] * (hu[i].max(0.05) / hm).powf(hr));
                b += rr[i]
            }
        }
        if b > 0.0 {
            for i in 0..n {
                if h0[i] >= sea {
                    rr[i] = r32(rr[i] * (a / b))
                }
            }
        }
    }
    // 강수량(mm)
    let kind: Vec<f64> = h0.iter().map(|&h| if h >= sea { 2.0 } else { 0.0 }).collect();
    let mut rf = vec![0.0; 2 * n + 6];
    let (no32, nv32): (Vec<u32>, Vec<u32>) =
        (nbo.iter().map(|&x| x as u32).collect(), nbv.iter().map(|&x| x as u32).collect());
    hp_rain_field(
        v.as_ptr(),
        kind.as_ptr(),
        no32.as_ptr(),
        nv32.as_ptr(),
        rr.as_ptr(),
        hu.as_ptr(),
        pr_.as_ptr(),
        n,
        1,
        pr_.len(),
        rf.as_mut_ptr(),
    );
    let rm: Vec<f64> = rf[..n].iter().map(|&x| r32(x)).collect();
    let hus: Vec<f64> = rf[n..2 * n].iter().map(|&x| r32(x)).collect();
    // 유출량 q0
    let mut q0 = vec![0.0; n];
    if kind.iter().any(|&x| x > 1.0) {
        let lk = vec![0.0; n];
        let mut w4 = vec![0.0; 4 * n];
        for i in 0..n {
            w4[4 * i] = 1.0;
            w4[4 * i + 1..4 * i + 4].copy_from_slice(&wd[3 * i..3 * i + 3])
        }
        let mut cc = vec![0.0; 2 * n];
        hp_coast_current(
            nbo.as_ptr(),
            nbv.as_ptr(),
            v.as_ptr(),
            kind.as_ptr(),
            lk.as_ptr(),
            w4.as_ptr(),
            cur.as_ptr(),
            pco.as_ptr(),
            m,
            n,
            cc.as_mut_ptr(),
        );
        let mut ebm = vec![0.0; 120];
        hp_ebm_solve(c[1437..1447].as_ptr(), ebm.as_mut_ptr());
        let (xs, tt) = (&ebm[..60], &ebm[60..]);
        let tmp = pm[2];
        let zonal = |y: f64| {
            let x = y.abs().min(1.0);
            if x <= xs[0] {
                return tt[0] + tmp;
            }
            if x >= xs[59] {
                return tt[59] + tmp;
            }
            let j = ((x * 60.0 - c[1447]).ceil().max(1.0) as usize).min(59);
            let u = (x - xs[j - 1]) / (xs[j] - xs[j - 1]);
            tt[j - 1] + (tt[j] - tt[j - 1]) * u + tmp
        };
        let elev = |h: f64| {
            if h <= sea + c[96] {
                return 0.0;
            }
            let r = ((h - sea - c[97]) / (1.0 - sea - c[98])).min(1.0);
            7500.0 * r * r
        };
        let mut inp = vec![0.0; 12 * n];
        for i in 0..n {
            inp[12 * i..12 * i + 12].copy_from_slice(&[
                elev(h0[i]),
                v[3 * i],
                v[3 * i + 1],
                v[3 * i + 2],
                zonal(v[3 * i + 1]),
                r32(cc[n + i]),
                r32(cc[i]),
                rm[i],
                hus[i],
                0.0,
                0.0,
                0.0,
            ]);
        }
        let mut a: Vec<i32> = nbo.iter().map(|&x| x as i32).collect();
        a.extend(nbv.iter().map(|&x| x as i32));
        let nm = [0.0];
        let mut cells = vec![0.0; 48 * n];
        hp_climate_cells(
            n,
            c[99..141].as_ptr(),
            pcl[..7].as_ptr(),
            inp.as_ptr(),
            a.as_ptr(),
            m,
            nm.as_ptr(),
            seed,
            cells.as_mut_ptr(),
            pcl[7..].as_ptr(),
        );
        for i in 0..n {
            q0[i] = r32(cells[48 * i + 19])
        }
    }
    let mut fu = vec![0.0; k + 1];
    hp_fu_runoff(q0.as_ptr(), h0.as_ptr(), f.as_ptr(), ch.as_ptr(), pfu.as_ptr(), n, k, fu.as_mut_ptr());
    // 수계: 최종 높이(recv, acc, pri)와 침식 전 높이(pri0)
    let off: Vec<u32> = cno.iter().map(|&x| x as u32).collect();
    let edges: Vec<u32> = cnv.iter().map(|&x| x as u32).collect();
    let rwf: Vec<f32> = fu[..k].iter().map(|&x| x as f32).collect();
    let _ = rw0;
    let run = |base: &[f64]| {
        let b: Vec<f32> = base.iter().map(|&x| x as f32).collect();
        let (mut och, mut recv, mut acc, mut pri, mut ord) =
            (vec![0f32; k], vec![0i32; k], vec![0f32; k], vec![0f32; k], vec![0i32; k]);
        let z = vec![0f32; 1];
        let cz = [0.0f64];
        let cnt = hp_tree_kernel(
            off.as_ptr(),
            edges.as_ptr(),
            b.as_ptr(),
            rwf.as_ptr(),
            z.as_ptr(),
            z.as_ptr(),
            z.as_ptr(),
            cz.as_ptr(),
            k,
            sea,
            seed as i32,
            0,
            och.as_mut_ptr(),
            recv.as_mut_ptr(),
            acc.as_mut_ptr(),
            pri.as_mut_ptr(),
            ord.as_mut_ptr(),
        );
        ord.truncate((cnt as usize).min(k));
        (recv, acc, pri, ord)
    };
    let (recv, acc, pri, order) = run(&ch);
    let (_, _, pri0, _) = run(&ch0);
    // 타일 마무리
    let cl = vec![0.0; k];
    let prif: Vec<f64> = pri.iter().map(|&x| x as f64).collect();
    let mut tf = vec![0.0; 4 * n];
    hp_tile_finish(
        ch.as_ptr(),
        cl.as_ptr(),
        prif.as_ptr(),
        k,
        vfo.as_ptr(),
        vfv.as_ptr(),
        vfv.len(),
        nbo.as_ptr(),
        nbv.as_ptr(),
        m,
        stv.as_ptr(),
        pt.as_ptr(),
        n,
        tf.as_mut_ptr(),
    );
    let mut out = TS_OUT.lock().expect("terrain stage output mutex poisoned");
    out.clear();
    out.extend_from_slice(&h0);
    out.extend_from_slice(&wd);
    out.extend_from_slice(&cur);
    out.extend_from_slice(&cf[5 * n..8 * n]);
    for j in 8..14 {
        out.extend(col(j))
    }
    out.extend_from_slice(&rr);
    out.extend_from_slice(&rm);
    out.extend_from_slice(&hus);
    out.extend_from_slice(&q0);
    out.extend_from_slice(&fu);
    out.extend(recv.iter().map(|&x| x as f64));
    out.extend(acc.iter().map(|&x| x as f64));
    out.push(order.len() as f64);
    out.extend(order.iter().map(|&x| x as f64));
    out.extend(pri0.iter().map(|&x| x as f64));
    out.extend_from_slice(&tf);
    out.len()
}
pub(crate) unsafe extern "C" fn hp_tile_stage_ptr() -> *const f64 {
    TS_OUT.lock().expect("terrain stage output mutex poisoned").as_ptr()
}

// ===== 화산 표시 (화구·해양 지각·호상열도 묶음·칼데라호) =====
// vl = 화산마다 [x,y,z,R,t,o], out = VT VS CK CR AC (각 n)
pub(crate) unsafe extern "C" fn hp_vent_marks(
    v: *const f64,
    cr0: *const f64,
    vl: *const f64,
    c: *const f64,
    nv: usize,
    nc: usize,
    n: usize,
    out: *mut f64,
) {
    use std::slice::from_raw_parts as sl;
    let (v, cr0, vl, c) = (sl(v, 3 * n), sl(cr0, n), sl(vl, 6 * nv), sl(c, nc));
    let o = std::slice::from_raw_parts_mut(out, 5 * n);
    o.fill(0.0);
    o[3 * n..4 * n].copy_from_slice(cr0);
    o[4 * n..].fill(-1.0);
    let cs = c[1524];
    let dim = (2.0 / cs).ceil() as i64;
    let cell = |x: f64| ((x + 1.0) / cs).floor().max(0.0).min((dim - 1) as f64) as i64;
    let mut grid = vec![Vec::<usize>::new(); (dim * dim * dim) as usize];
    for i in 0..n {
        let k = (cell(v[3 * i]) * dim + cell(v[3 * i + 1])) * dim + cell(v[3 * i + 2]);
        grid[k as usize].push(i)
    }
    let mut cid: Vec<usize> = (0..nv).collect();
    fn find(c: &mut [usize], mut z: usize) -> usize {
        while c[z] != z {
            c[z] = c[c[z]];
            z = c[z]
        }
        z
    }
    for a in 0..nv {
        for b in a + 1..nv {
            let (p, q) = (&vl[6 * a..6 * a + 6], &vl[6 * b..6 * b + 6]);
            if p[3] >= c[1520] || q[3] >= c[1521] || (p[4] == 1.0) != (q[4] == 1.0) {
                continue;
            }
            if p[0] * q[0] + p[1] * q[1] + p[2] * q[2] > (if p[4] == 1.0 { c[1522] } else { c[1523] }).cos() {
                let x = find(&mut cid, a);
                let y = find(&mut cid, b);
                cid[x] = y
            }
        }
    }
    for u in 0..nv {
        let w = &vl[6 * u..6 * u + 6];
        let (p, r, t, old) = ([w[0], w[1], w[2]], w[3], w[4], w[5] != 0.0);
        let dot = |x: usize| v[3 * x] * p[0] + v[3 * x + 1] * p[1] + v[3 * x + 2] * p[2];
        let (mut best, mut bd) = (0usize, f64::NEG_INFINITY);
        let at = [cell(p[0]), cell(p[1]), cell(p[2])];
        let rg = |q: i64| (q - 2).max(0)..=(q + 2).min(dim - 1);
        for x in rg(at[0]) {
            for y in rg(at[1]) {
                for z in rg(at[2]) {
                    for &j in &grid[((x * dim + y) * dim + z) as usize] {
                        let d = dot(j);
                        if d > bd {
                            bd = d;
                            best = j
                        }
                    }
                }
            }
        }
        let (cc, ca) = ((c[1525] * r).cos(), (c[1526] * r).cos());
        let ch2: i64 = if r < c[1527] { find(&mut cid, u) as i64 } else { -1 };
        let (k15, k35) = ((c[1528] * r).cos(), (c[1529] * r).cos());
        let rad = 2.0 * (c[1530] * r / 2.0).sin() + c[1531];
        let lo = |q: f64| ((q - rad + 1.0) / cs).floor().max(0.0) as i64;
        let hi = |q: f64| ((q + rad + 1.0) / cs).floor().min((dim - 1) as f64) as i64;
        for x in lo(p[0])..=hi(p[0]) {
            for y in lo(p[1])..=hi(p[1]) {
                for z in lo(p[2])..=hi(p[2]) {
                    for &j in &grid[((x * dim + y) * dim + z) as usize] {
                        let e = dot(j);
                        if e > cc && o[3 * n + j] != 1.0 && r < c[1532] {
                            o[3 * n + j] = 2.0
                        }
                        if ch2 >= 0 && e > ca {
                            o[4 * n + j] = ch2 as f64
                        }
                        if t != 0.0 && old {
                            if e > k15 {
                                o[2 * n + j] = 1.0
                            } else if e > k35 {
                                o[j] = t;
                                o[n + j] = 2.0
                            }
                        }
                    }
                }
            }
        }
        if t != 0.0 {
            o[best] = t;
            o[n + best] = if old { 2.0 } else { 1.0 };
            if old {
                o[2 * n + best] = 1.0
            }
        }
    }
}
// ===== 침식 지휘부: 1차 기후 → 유출 → 구덩이 메움 → 평탄 정리 → 침식 → 퇴적 =====
pub(crate) static ES_OUT: std::sync::Mutex<Vec<f64>> = std::sync::Mutex::new(Vec::new());
// 블록: v nbOff nbAdj vfOff vfAdj f cnOff cnAdj cent ch ch0 stv jt U VH c pm pMoist pFu pCarve pSettle
// pm = [sea,level,seed>>>0,hadley,mtBlock,curHeat,humLat,curRain,gTmp,landMM,gWet,erode,pitFill]
// 출력 = h0 wd cur cuv mo (타일) it | ch ch0 rw U | orderN order
// 1차 기후(침식용) 간이 방식: 해류·바람장 보정 생략, 수증기 계산 1회. 1 이면 기존 방식
thread_local! {
    static OLD_CLIMATE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}
fn old_climate_enabled() -> bool {
    OLD_CLIMATE.with(std::cell::Cell::get)
}
#[no_mangle]
pub unsafe extern "C" fn hp_set_old_climate(on: u32) {
    OLD_CLIMATE.with(|old| old.set(on != 0));
}
// 침식 입력(블록, 상수표, 1차 기후 방식)이 지난번과 같으면 ES_OUT 을 그대로 쓴다. 이 단계는 난수를 쓰지 않음
thread_local! {
    static ES_KEY: std::cell::Cell<Option<[u64; 2]>> = const { std::cell::Cell::new(None) };
}
pub(crate) unsafe fn hp_erosion_stage(input: &[f64]) -> usize {
    let mut blocks = F64BlockReader::new(input);
    let mut h = [0xcbf29ce484222325u64, 0];
    while blocks.has_remaining() {
        let block = blocks.read();
        mix_in(&mut h, &block);
    }
    mix_in(&mut h, std::slice::from_raw_parts(hp_c_ptr() as *const f64, 2030));
    mix_in(&mut h, &[old_climate_enabled() as u8]);
    let len = ES_OUT.lock().expect("erosion output mutex poisoned").len();
    if ES_KEY.with(std::cell::Cell::get) == Some(h) && len > 0 {
        return len;
    }
    let len = erosion_compute(input);
    ES_KEY.with(|key| key.set(Some(h)));
    len
}
pub(crate) unsafe fn erosion_compute(input: &[f64]) -> usize {
    let mut blocks = F64BlockReader::new(input);
    let mut next = || blocks.read();
    let (v, nbo, nbv, vfo, vfv, f, cno, cnv, cent) =
        (next(), next(), next(), next(), next(), next(), next(), next(), next());
    let (mut ch, mut ch0, stv, jt, mut u, vh, c, pm, pmo, pfu, pcv, pst) =
        (next(), next(), next(), next(), next(), next(), next(), next(), next(), next(), next(), next());
    let k = ch.len();
    let n = v.len() / 3;
    let nm = nbv.len();
    let cm_ = cnv.len();
    let (sea, level) = (pm[0], pm[1]);
    let r32 = |x: f64| x as f32 as f64;
    let g = grid(&v, &nbo, &nbv);
    let mut geo = vec![0.0; 7 * n];
    climate_geometry(&v, c[1455], &mut geo);
    let (ew, north, lf) = (&geo[..3 * n], &geo[3 * n..6 * n], &geo[6 * n..]);
    let y: Vec<f64> = (0..n).map(|i| v[3 * i + 1]).collect();
    let mut ci = vec![0.0; 4 * n];
    hp_climate_init(
        ch.as_ptr(),
        vfo.as_ptr(),
        vfv.as_ptr(),
        y.as_ptr(),
        ew.as_ptr(),
        north.as_ptr(),
        pm[3..4].as_ptr(),
        k,
        n,
        ci.as_mut_ptr(),
    );
    let h0: Vec<f64> = ci[..n].iter().map(|&x| r32(x)).collect();
    let old = old_climate_enabled();
    let wd = if old {
        wind_apply(&g, &ci[n..], &h0, &c, &[sea, level, pm[2], pm[4]])
    } else {
        let (mut cs, mut sn, mut sp) = (vec![0.0; n], vec![0.0; n], vec![0.0; n]);
        hp_wind_static_batch(g.v.as_ptr(), cs.as_mut_ptr(), sn.as_mut_ptr(), sp.as_mut_ptr(), n, pm[2] as i64 as i32);
        let mut r = vec![0.0; 4 * n];
        hp_wind_rotate(
            g.v.as_ptr(),
            ci[n..].as_ptr(),
            cs.as_ptr(),
            sn.as_ptr(),
            sp.as_ptr(),
            h0.as_ptr(),
            sea,
            pm[4],
            c[1480],
            c[1481],
            n,
            r.as_mut_ptr(),
        );
        r.truncate(3 * n);
        r
    };
    // 해류를 빼면 바다 증발원은 ocean_finish 의 해류 0 식과 같음
    let oc = if old {
        ocean_solve(&g, &h0, ew, north, lf, &c, &[sea, level, 0.0, pm[5], pm[6], pm[7], pm[8]])
    } else {
        let mut o = vec![0.0; 6 * n];
        for i in 0..n {
            if h0[i] < sea {
                o[4 * n + i] = c[1466].max(c[1467] + c[1468] * lf[i]);
            }
        }
        o
    };
    let cur: Vec<f64> = oc[3 * n..4 * n].iter().map(|&x| r32(x)).collect();
    let sof: Vec<f32> = oc[4 * n..5 * n].iter().map(|&x| x as f32).collect();
    let hf: Vec<f32> = h0.iter().map(|&x| x as f32).collect();
    // 1차 강수
    let mut mp = vec![0.0; 3 + 11 * n + 2 * nm];
    hp_moist_prep(
        nbo.as_ptr(),
        nbv.as_ptr(),
        v.as_ptr(),
        h0.as_ptr(),
        wd.as_ptr(),
        pmo.as_ptr(),
        pm[2] as i64 as u32,
        nm,
        n,
        mp.as_mut_ptr(),
    );
    let tot = mp[0] as usize;
    let nl = mp[1] as usize;
    let base = n + 3;
    let off: Vec<u32> = mp[2..n + 3].iter().map(|&x| x as u32).collect();
    let nbj: Vec<u32> = mp[base + 10 * n..base + 10 * n + tot].iter().map(|&x| x as u32).collect();
    let nba = &mp[base + 10 * n + nm..base + 10 * n + nm + tot];
    let col = |j: usize| &mp[base + j * n..base + (j + 1) * n];
    let mut order = vec![0i32; nl * 4];
    for q in 0..2 {
        let l = &mp[base + (8 + q) * n..base + (8 + q) * n + nl];
        for i in 0..nl {
            order[2 * q * nl + i] = l[i] as i32;
            order[(2 * q + 1) * nl + i] = l[nl - 1 - i] as i32
        }
    }
    let mx = if old { (c[1571] * level + 12.0).min(64.0) as usize } else { 1 };
    let (mut mo, mut pr) = (vec![0f32; n], vec![0f32; n]);
    let it = hp_climate_firstpass(
        off.as_ptr(),
        nbj.as_ptr(),
        nba.as_ptr(),
        col(0).as_ptr(),
        col(1).as_ptr(),
        col(2).as_ptr(),
        col(3).as_ptr(),
        col(4).as_ptr(),
        sof.as_ptr(),
        hf.as_ptr(),
        order.as_ptr(),
        n,
        nl,
        mx,
        sea,
        mo.as_mut_ptr(),
        pr.as_mut_ptr(),
    );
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
    let lp = [sea, pm[9], pm[10], c[48]];
    let mut prn = vec![0.0; n];
    hp_land_rank(h0.as_ptr(), prf.as_ptr(), t.as_ptr(), 10, lp.as_ptr(), n, prn.as_mut_ptr());
    let q0: Vec<f64> = prn.iter().map(|&x| r32(x)).collect();
    let h1: Vec<f64> = (0..n)
        .map(|i| {
            let a = &vfv[vfo[i] as usize..vfo[i + 1] as usize];
            let mut s = 0.0;
            for &q in a {
                s += ch0[q as usize]
            }
            r32(s / a.len() as f64)
        })
        .collect();
    let mut fu = vec![0.0; k + 1];
    hp_fu_runoff(q0.as_ptr(), h1.as_ptr(), f.as_ptr(), ch.as_ptr(), pfu.as_ptr(), n, k, fu.as_mut_ptr());
    let rw: Vec<f64> = fu[..k].iter().map(|&x| r32(x)).collect();
    let erode = pm[11] != 0.0;
    if !erode && pm[12] > 0.0 {
        let mut p = vec![0.0; k];
        hp_pit_fill(cno.as_ptr(), cnv.as_ptr(), ch.as_ptr(), sea, pm[12], cm_, k, p.as_mut_ptr());
        for i in 0..k {
            if !p[i].is_nan() {
                ch[i] = r32(p[i]);
                ch0[i] = ch[i]
            }
        }
    }
    {
        let was = ch0.clone();
        let mut cm = vec![0.0; k];
        hp_calm(cno.as_ptr(), cnv.as_ptr(), f.as_ptr(), stv.as_ptr(), was.as_ptr(), sea, n, k, cm_, cm.as_mut_ptr());
        for i in 0..k {
            if cm[i] != was[i] {
                ch[i] = r32(cm[i]);
                ch0[i] = ch[i]
            }
        }
    }
    let (mut recv, mut acc, mut ord) = (Vec::<f64>::new(), Vec::<f64>::new(), Vec::<f64>::new());
    if erode {
        let mut r = vec![0.0; 6 * k + 1];
        hp_carve(
            cno.as_ptr(),
            cnv.as_ptr(),
            ch.as_ptr(),
            ch0.as_ptr(),
            jt.as_ptr(),
            rw.as_ptr(),
            u.as_ptr(),
            vh.as_ptr(),
            cent.as_ptr(),
            pcv.as_ptr(),
            cm_,
            k,
            r.as_mut_ptr(),
        );
        for i in 0..k {
            ch[i] = r32(r[i]);
            u[i] = r32(r[5 * k + i]);
        }
        recv = r[k..2 * k].to_vec();
        acc = r[2 * k..3 * k].iter().map(|&x| r32(x)).collect();
        ord = r[4 * k..4 * k + r[6 * k] as usize].to_vec();
    }
    {
        let z = [0.0];
        let p = |a: &Vec<f64>| if a.is_empty() { z.as_ptr() } else { a.as_ptr() };
        let mut st = vec![0.0; k];
        hp_settle(
            cno.as_ptr(),
            cnv.as_ptr(),
            ch.as_ptr(),
            p(&recv),
            p(&acc),
            p(&ord),
            vh.as_ptr(),
            pst.as_ptr(),
            cm_,
            ord.len(),
            k,
            st.as_mut_ptr(),
        );
        for i in 0..k {
            ch[i] = r32(st[i])
        }
    }
    let mut out = ES_OUT.lock().expect("erosion output mutex poisoned");
    out.clear();
    out.extend_from_slice(&h0);
    out.extend_from_slice(&wd);
    out.extend_from_slice(&cur);
    out.extend_from_slice(&oc[..3 * n]);
    out.extend(mo.iter().map(|&x| x as f64));
    out.push(it as f64);
    for a in [&ch, &ch0, &rw, &u] {
        out.extend_from_slice(a)
    }
    out.push(ord.len() as f64);
    out.extend_from_slice(&ord);
    out.len()
}
pub(crate) unsafe extern "C" fn hp_erosion_stage_ptr() -> *const f64 {
    ES_OUT.lock().expect("erosion output mutex poisoned").as_ptr()
}

// ===== 격자 저장소: 한 번 올린 메시는 Rust에 두고 각 단계가 가져다 쓴다 =====
pub(crate) static STORE: std::sync::Mutex<Vec<Col>> = std::sync::Mutex::new(Vec::new());
pub(crate) static STORE_SCRATCH: std::sync::Mutex<Vec<f64>> = std::sync::Mutex::new(Vec::new());
pub(crate) static NB: std::sync::Mutex<[Vec<u32>; 6]> =
    std::sync::Mutex::new([Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new()]); // 슬롯 3~8: cnOff cnAdj vfOff vfAdj nbOff nbAdj
pub(crate) unsafe fn nb_f64(i: usize) -> Vec<f64> {
    NB.lock().expect("neighbor store mutex poisoned")[i].iter().map(|&x| x as f64).collect()
}
pub(crate) static TILE: std::sync::Mutex<Vec<Col>> = std::sync::Mutex::new(Vec::new()); // kind lk ht dl pl cc
                                                                                        // 저장된 V(0)·F(1)에서 면 중심(2)과 꼭짓점→면 목록(5,6)을 Rust가 만든다
#[no_mangle]
pub unsafe extern "C" fn hp_mesh_derive(n: usize, k: usize) {
    let mut s = STORE.lock().expect("mesh store mutex poisoned");
    if s.len() < 7 {
        s.resize_with(7, Col::empty)
    }
    let mut c = vec![0.0; 3 * k];
    let mut vf: Vec<Vec<f64>> = vec![Vec::with_capacity(6); n];
    for q in 0..k {
        let t = [s[1].at(3 * q) as usize, s[1].at(3 * q + 1) as usize, s[1].at(3 * q + 2) as usize];
        let mut p = [0.0f64; 3];
        for d in 0..3 {
            p[d] = (s[0].at(3 * t[0] + d) + s[0].at(3 * t[1] + d) + s[0].at(3 * t[2] + d)) / 3.0;
        }
        // JS Math.hypot 과 같은 계산 순서
        let mx = p[0].abs().max(p[1].abs()).max(p[2].abs());
        let (mut sum, mut comp) = (0.0f64, 0.0f64);
        for d in 0..3 {
            let r = p[d] / mx;
            let a = r * r - comp;
            let z = sum + a;
            comp = (z - sum) - a;
            sum = z;
        }
        let l = sum.sqrt() * mx;
        for d in 0..3 {
            c[3 * q + d] = p[d] / l;
        }
        for &i in &t {
            vf[i].push(q as f64);
        }
    }
    let mut off = vec![0.0];
    let mut adj = Vec::with_capacity(3 * k);
    for x in vf {
        adj.extend(x);
        off.push(adj.len() as f64);
    }
    s[2] = Col::pack(c);
    let mut nb = NB.lock().expect("neighbor store mutex poisoned");
    nb[2] = off.iter().map(|&x| x as u32).collect();
    nb[3] = adj.iter().map(|&x| x as u32).collect();
}
#[no_mangle]
pub unsafe extern "C" fn hp_store_set(slot: usize, p: *const f64, n: usize) {
    let mut s = STORE.lock().expect("mesh store mutex poisoned");
    if s.len() <= slot {
        s.resize_with(slot + 1, Col::empty)
    }
    s[slot] = Col::pack(std::slice::from_raw_parts(p, n));
}
// 블록 읽기: 길이가 음수면 저장소 slot(-길이-1)
enum F64BlockSource {
    Inline(usize),
    StoredColumn(usize),
    NeighborList(usize),
}

const NEIGHBOR_LIST_SENTINEL_MIN: f64 = -9.0;
const NEIGHBOR_LIST_SENTINEL_MAX: f64 = -4.0;

pub(crate) struct F64BlockReader<'a> {
    input: &'a [f64],
    offset: usize,
}

impl<'a> F64BlockReader<'a> {
    pub(crate) fn new(input: &'a [f64]) -> Self {
        Self { input, offset: 0 }
    }

    pub(crate) fn has_remaining(&self) -> bool {
        self.offset < self.input.len()
    }

    pub(crate) unsafe fn read(&mut self) -> Vec<f64> {
        let length = self.input[self.offset];
        self.offset += 1;
        let source = if (NEIGHBOR_LIST_SENTINEL_MIN..=NEIGHBOR_LIST_SENTINEL_MAX).contains(&length) {
            F64BlockSource::NeighborList((-length) as usize - 4)
        } else if length < 0.0 {
            F64BlockSource::StoredColumn((-length) as usize - 1)
        } else {
            F64BlockSource::Inline(length as usize)
        };
        match source {
            F64BlockSource::Inline(length) => {
                let values = self.input[self.offset..self.offset + length].to_vec();
                self.offset += length;
                values
            }
            F64BlockSource::StoredColumn(index) => STORE.lock().expect("mesh store mutex poisoned")[index].wide(),
            F64BlockSource::NeighborList(index) => {
                NB.lock().expect("neighbor store mutex poisoned")[index].iter().map(|&value| value as f64).collect()
            }
        }
    }
}
// 타일별 판 정보: out = pl stress gt ac crustCell crustCore
pub(crate) unsafe extern "C" fn hp_tile_labels(
    v: *const f64,
    pl: *const f64,
    st: *const f64,
    gt: *const f64,
    m: usize,
    seed: u32,
    n: usize,
    out: *mut f64,
) {
    let (pl, st, gt) =
        (std::slice::from_raw_parts(pl, m), std::slice::from_raw_parts(st, m), std::slice::from_raw_parts(gt, m));
    let mut t = vec![0.0; 26 * n];
    hp_tec_many(v, n, t.as_mut_ptr(), seed);
    let o = std::slice::from_raw_parts_mut(out, 6 * n);
    for k in 0..n {
        let i = t[26 * k + 3] as usize;
        o[k] = pl[i];
        o[n + k] = st[i];
        o[2 * n + k] = gt[i];
        o[3 * n + k] = if t[26 * k + 11] > 0.0 { 1.0 } else { 0.0 };
        o[4 * n + k] = t[26 * k + 15];
        o[5 * n + k] = if t[26 * k + 16] > 0.0 { 1.0 } else { 0.0 }
    }
}
// 지형장 + 화산 고도. pf = [coarseF, fineF, msf, riftD, riftW, lo, hi], vol = 화산마다 p e1 e2 f c R H flags (16)
pub(crate) unsafe fn field_stage(
    cent: &[f64],
    lfaces: &[f64],
    lat: &[Vec<f64>; 6],
    vol: &[f64],
    c: &[f64],
    pf: &[f64],
    seed: u32,
) -> (Vec<f64>, Vec<f64>, Vec<f64>) {
    let k = cent.len() / 3;
    let (cf, fine) = (pf[0] as usize, pf[1] as usize);
    let mut sm = vec![0.0; 3 * k];
    hp_sample_map(fine, cf, sm.as_mut_ptr());
    let faces: Vec<u32> = sm[..k].iter().map(|&x| x as u32).collect();
    let wts: Vec<u16> = sm[k..].iter().map(|&x| x as u16).collect();
    let lf: Vec<u32> = lfaces.iter().map(|&x| x as u32).collect();
    let l: Vec<Vec<f32>> = lat.iter().map(|a| a.iter().map(|&x| x as f32).collect()).collect();
    let (mut h, mut s, mut det) = (vec![0.0f64; k], vec![0.0f64; k], vec![0.0f64; k]);
    let mut cc = vec![0u8; k];
    let (mut u, mut jt, mut d, mut sh, mut co) =
        (vec![0f32; k], vec![0f32; k], vec![0f32; k], vec![0f32; k], vec![0f32; k]);
    hp_terrain_field_batch(
        cent.as_ptr(),
        k,
        seed,
        pf[2],
        pf[3],
        pf[4],
        1,
        faces.as_ptr(),
        wts.as_ptr(),
        lf.as_ptr(),
        l[0].as_ptr(),
        l[1].as_ptr(),
        l[2].as_ptr(),
        l[3].as_ptr(),
        l[4].as_ptr(),
        l[5].as_ptr(),
        h.as_mut_ptr(),
        s.as_mut_ptr(),
        cc.as_mut_ptr(),
        u.as_mut_ptr(),
        jt.as_mut_ptr(),
        d.as_mut_ptr(),
        sh.as_mut_ptr(),
        co.as_mut_ptr(),
        det.as_mut_ptr(),
    );
    let nv = vol.len() / 16;
    let part = |a: usize| (0..nv).flat_map(|i| vol[16 * i + a..16 * i + a + 3].to_vec()).collect::<Vec<f64>>();
    let one = |a: usize| (0..nv).map(|i| vol[16 * i + a]).collect::<Vec<f64>>();
    let (ce, e1, e2, ph) = (part(0), part(3), part(6), part(9));
    let (cut, rad, ht) = (one(12), one(13), one(14));
    let flags: Vec<u32> = (0..nv).map(|i| vol[16 * i + 15] as u32).collect();
    let pr: Vec<f64> =
        (0..nv).flat_map(|i| [vol[16 * i], vol[16 * i + 1], vol[16 * i + 2], vol[16 * i + 13]]).collect();
    let len = hp_vol_grid(pr.as_ptr(), nv, c.as_ptr());
    let g = std::slice::from_raw_parts(hp_vol_grid_ptr(), len);
    let off: Vec<u32> = g[..8001].iter().map(|&x| x as u32).collect();
    let ids: Vec<u32> = g[8001..].iter().map(|&x| x as u32).collect();
    let (mut ch, mut vh) = (vec![0f32; k], vec![0f32; k]);
    hp_terrain_volcano_batch(
        cent.as_ptr(),
        h.as_ptr(),
        k,
        nv,
        ce.as_ptr(),
        e1.as_ptr(),
        e2.as_ptr(),
        ph.as_ptr(),
        cut.as_ptr(),
        rad.as_ptr(),
        ht.as_ptr(),
        flags.as_ptr(),
        off.as_ptr(),
        ids.as_ptr(),
        ids.len(),
        pf[5],
        pf[6],
        ch.as_mut_ptr(),
        vh.as_mut_ptr(),
    );
    let f = |a: Vec<f32>| a.into_iter().map(|x| x as f64).collect::<Vec<f64>>();
    (f(ch), f(vh), f(jt))
}

// ===== 화면용: 질감 분류와 계절(월별) 계산 =====
pub(crate) fn view_ss(a: f64, b: f64, x: f64) -> f64 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
// inp: 타일당 [bio,lk,kind,dl,vo,기후있음,Tw,m,rl] · k: [5개 상수, biome->질감 16개]
#[no_mangle]
pub unsafe extern "C" fn hp_tex_class(inp: *const f64, k: *const f64, n: usize, out: *mut f64) {
    let a = std::slice::from_raw_parts(inp, 9 * n);
    let k = std::slice::from_raw_parts(k, 21);
    let o = std::slice::from_raw_parts_mut(out, n);
    for i in 0..n {
        let v = &a[9 * i..9 * i + 9];
        let b = v[0];
        o[i] = if v[1] != 0.0 {
            9.0
        } else if b < 0.0 || v[2] < 2.0 || v[3] != 0.0 {
            0.0
        } else if v[4] != 0.0 {
            3.0
        } else if b == 0.0 {
            1.0
        } else {
            let (tw, m, rl) = (v[6], v[7], v[8]);
            let has = v[5] != 0.0;
            if has
                && (view_ss(3.0, -2.0, tw) * (k[0] + k[1] * view_ss(900.0, 3000.0, m))).max(view_ss(4300.0, 5400.0, m))
                    > k[2]
            {
                1.0
            } else if has
                && view_ss(220.0, 1300.0, rl)
                    * view_ss(300.0, 2200.0, m)
                    * (if b == 13.0 || b == 12.0 { k[3] } else { 1.0 })
                    > k[4]
            {
                3.0
            } else {
                k[5 + b as usize]
            }
        };
    }
}
// 월별 수온(호수). p: [t,A,sun,남북(-1/1),타일 수,증발 상수 2개] · out: 12개월 수온 + 연 증발
#[no_mangle]
pub unsafe extern "C" fn hp_lake_season(p: *const f64, out: *mut f64) {
    let p = std::slice::from_raw_parts(p, 7);
    let o = std::slice::from_raw_parts_mut(out, 13);
    let big = view_ss(1.0, 40.0, p[4]);
    let damp = 0.85 - 0.45 * big;
    let lag = 1.0 + 1.5 * big;
    let mut ev = 0.0;
    for k in 0..12 {
        let w = (p[0] + p[1] * damp * p[3] * ((k as f64 - 6.0 - lag) / 12.0 * 6.2832).cos()).max(0.0);
        o[k] = w;
        ev += p[5] * w * (1.0 + p[6] * p[2]);
    }
    o[12] = ev;
}
// 호수 정보: 이어진 호수 칸을 세고 월별 수온까지 계산
// p: [t,A,sun,남북, 가중치 상수 2개] · off/adj: 이웃 · out: 수온 12, 증발, 칸 수, 식생 등급(0~3)
#[no_mangle]
pub unsafe extern "C" fn hp_lake_info(
    p: *const f64,
    off: *const f64,
    adj: *const f64,
    m_adj: usize,
    lk: *const f64,
    n: usize,
    i: usize,
    out: *mut f64,
) {
    let p = std::slice::from_raw_parts(p, 6);
    let off = std::slice::from_raw_parts(off, n + 1);
    let adj = std::slice::from_raw_parts(adj, m_adj);
    let lk = std::slice::from_raw_parts(lk, n);
    let o = std::slice::from_raw_parts_mut(out, 15);
    let mut seen = vec![false; n];
    let mut q = vec![i];
    seen[i] = true;
    let mut h = 0;
    while h < q.len() {
        let x = q[h];
        h += 1;
        for &y in &adj[off[x] as usize..off[x + 1] as usize] {
            let y = y as usize;
            if lk[y] != 0.0 && !seen[y] {
                seen[y] = true;
                q.push(y);
            }
        }
    }
    let size = q.len();
    let s = [p[0], p[1], p[2], p[3], size as f64, p[4], p[5]];
    hp_lake_season(s.as_ptr(), o.as_mut_ptr());
    let mean = o[..12].iter().fold(0.0, |a, &b| a + b) / 12.0;
    o[13] = size as f64;
    o[14] = if mean < 3.0 {
        0.0
    } else if size < 6 && mean > 12.0 {
        1.0
    } else if size < 30 {
        2.0
    } else {
        3.0
    };
}
// 타일 정보창의 월별 강수·기온. p: [s,p,t,A,남북,가중치 상수 2개] · out: 강수 12 + 기온 12
#[no_mangle]
pub unsafe extern "C" fn hp_tile_season(p: *const f64, out: *mut f64) {
    let p = std::slice::from_raw_parts(p, 7);
    let o = std::slice::from_raw_parts_mut(out, 24);
    let mut wt = [0.0f64; 12];
    let mut ws = 0.0;
    for k in 0..12 {
        let c = ((k as f64 - 6.0) / 12.0 * 6.2832).cos();
        wt[k] = p[5].max(1.0 + p[6] * p[0] * p[4] * c);
        ws += wt[k];
        o[12 + k] = p[2] + p[3] * p[4] * c;
    }
    for k in 0..12 {
        o[k] = p[1] * wt[k] / ws;
    }
}
#[no_mangle]
pub unsafe extern "C" fn hp_climate_store(p: *const f64, n: usize, id: u32) {
    let mut c = CLIM.lock().expect("climate store mutex poisoned");
    c.0 = id;
    c.1.clear();
    c.1.extend_from_slice(std::slice::from_raw_parts(p, 48 * n));
}
#[no_mangle]
pub unsafe extern "C" fn hp_climate_held() -> u32 {
    CLIM.lock().expect("climate store mutex poisoned").0
}
// inp: 타일당 [ht,kind,lk,vo,vs,dl,bio,pr,gw,rw,x,y,z] · off/adj: 이웃 · k: [sea,DEPTHK,tmpo,weto,t0,t1,t2,seed] 뒤에 색 목록
#[no_mangle]
pub unsafe extern "C" fn hp_terrain_color(
    inp: *const f64,
    off: *const f64,
    adj: *const f64,
    m_adj: usize,
    k: *const f64,
    nk: usize,
    n: usize,
    out: *mut f64,
) {
    let a = std::slice::from_raw_parts(inp, 13 * n);
    let off = std::slice::from_raw_parts(off, n + 1);
    let adj = std::slice::from_raw_parts(adj, m_adj);
    let k = std::slice::from_raw_parts(k, nk);
    let o = std::slice::from_raw_parts_mut(out, 3 * n);
    let climate = CLIM.lock().expect("climate store mutex poisoned");
    let cl = &climate.1;
    let (sea, dk, tmpo, weto, t0, t1, t2, seed) = (k[0], k[1], k[2], k[3], k[4], k[5], k[6], k[7] as u32);
    let col = |i: usize| -> Rgb { [k[8 + 3 * i], k[9 + 3 * i], k[10 + 3 * i]] };
    // 색 번호: 0 호수 1 휴면화산 2 분화구 3,4 삼각주 5 바다무늬 6,7 빙하 8..21 기본 지형 22..31 바이옴 덧칠 32.. BC, BV, BIO (16개씩), 수심 단계
    let p_ = |i: usize| col(8 + i);
    let extra = |i: usize| col(22 + i);
    let sd = 8 + 3 * (32 + 48);
    let ns = k[sd] as usize;
    for i in 0..n {
        let v = &a[13 * i..13 * i + 13];
        let (h, kind, lk, bio) = (v[0], v[1], v[2] != 0.0, v[6]);
        let p = [v[10], v[11], v[12]];
        let ay = p[1].abs();
        let f = |x: f64, y: f64, z: f64| fbm3(x, y, z, seed);
        let glac = || mix(col(6), col(7), view_ss(0.45, 0.7, f(p[0] * 9.0 + 2.0, p[1] * 9.0, p[2] * 9.0 + 5.0)));
        let c: Rgb = if lk {
            col(0)
        } else if v[3] != 0.0 && kind > 1.0 {
            if v[4] == 2.0 {
                col(1)
            } else {
                col(2)
            }
        } else if v[5] != 0.0 {
            mix(col(3), col(4), view_ss(0.3, 0.7, f(p[0] * 30.0 + 2.0, p[1] * 30.0, p[2] * 30.0)))
        } else if kind < 2.0 {
            let dm = ((sea - h) * dk).max(0.0);
            let x = dm.sqrt();
            let e = |j: usize| {
                let b = sd + 1 + 4 * j;
                (k[b], [k[b + 1], k[b + 2], k[b + 3]])
            };
            let mut c = if x >= e(ns - 1).0 {
                e(ns - 1).1
            } else {
                let mut r = e(0).1;
                for j in 1..ns {
                    if x <= e(j).0 {
                        let (q0, q1) = (e(j - 1), e(j));
                        let u = (x - q0.0) / (q1.0 - q0.0);
                        r = mix(q0.1, q1.1, u * u * (3.0 - 2.0 * u));
                        break;
                    }
                }
                r
            };
            c = mix(
                c,
                col(5),
                0.06 * view_ss(0.6, 0.85, f(p[0] * 7.0 + 8.0, p[1] * 7.0, p[2] * 7.0 + 1.0))
                    * view_ss(600.0, 2500.0, dm),
            );
            if ay > 0.945 + (f(p[0] * 3.0 + 4.0, p[1] * 3.0, p[2] * 3.0) - 0.5) * 0.2 {
                glac()
            } else {
                c
            }
        } else if bio == 0.0 {
            glac()
        } else if bio > 0.0 {
            let b = bio as usize;
            let q = &cl[48 * i..48 * i + 48];
            let (m, tw, tc, mi, rl, sun, tx, cst) = (q[0], q[4], q[5], q[8], q[13], q[14], q[15], q[31] != 0.0);
            let n1 = f(p[0] * 12.0 + 3.0, p[1] * 12.0, p[2] * 12.0 + 9.0);
            let n2 = vn(p[0] * 55.0, p[1] * 55.0, p[2] * 55.0, seed);
            let n3 = f(p[0] * 30.0 + 7.0, p[1] * 30.0, p[2] * 30.0);
            let mut c = mix(col(32 + b), col(48 + b), view_ss(0.25, 0.75, n1 * 0.7 + n3 * 0.3));
            if b == 6 {
                c = mix(extra(0), c, view_ss(0.18, 0.5, mi));
            } else if b == 11 {
                c = mix(c, extra(1), view_ss(0.55, 0.75, n3) * 0.55 * view_ss(0.3, 0.7, mi));
            } else if b == 10 {
                c = mix(c, extra(2), view_ss(0.45, 0.8, tx) * 0.55 * (0.5 + n1) * 0.9);
            } else if b == 1 || b == 9 {
                c = mix(c, extra(3), view_ss(0.5, 0.8, n3) * 0.35);
            } else if b == 2 {
                c = mix(c, extra(4), view_ss(0.5, 0.85, n3) * 0.45 * view_ss(0.2, 0.6, mi));
            }
            let rk =
                view_ss(220.0, 1300.0, rl) * view_ss(300.0, 2200.0, m) * (if b == 13 || b == 12 { 0.35 } else { 1.0 });
            c = mix(c, mix(extra(5), extra(6), n3), rk * 0.7);
            let sn =
                (view_ss(3.0, -2.0, tw) * (0.55 + 0.45 * view_ss(900.0, 3000.0, m))).max(view_ss(4300.0, 5400.0, m));
            c = mix(c, mix(extra(7), extra(8), n3), sn * 0.92);
            if cst && rl < 160.0 && b != 14 && b != 15 && sn < 0.3 {
                c = mix(
                    c,
                    extra(9),
                    (0.18 + 0.22 * (1.0 - view_ss(0.4, 0.9, mi))) * (if tc > 5.0 { 1.0 } else { 0.4 }),
                );
            }
            let (s, e) = (off[i] as usize, off[i + 1] as usize);
            let mut av = 0.0;
            if e > s {
                for &u in &adj[s..e] {
                    av += a[13 * u as usize];
                }
                av = h - av / (e - s) as f64;
            }
            let sh = 1.0 + 0.06 * sun + 0.05 * (m / 3500.0).min(1.0) + (av * 5.0).min(0.14).max(-0.14);
            let j = 0.93 + 0.14 * n2;
            [(c[0] * sh * j).min(1.0), (c[1] * sh * j).min(1.0), (c[2] * sh * j).min(1.0)]
        } else {
            let rel = ((h - sea) / (1.0 - sea)).min(1.0).max(0.0);
            let nz = f(p[0] * 3.0 + 1.0, p[1] * 3.0 + 6.0, p[2] * 3.0);
            let tp = 1.0 - ay.powf(3.0) * 1.15 - rel * 0.5 + (nz - 0.5) * 0.25 + tmpo;
            let ml = (0.3
                + 0.55 * (v[7] + 0.15 * v[8]).min(1.0)
                + weto
                + (f(p[0] * 5.0 + 9.0, p[1] * 5.0, p[2] * 5.0 + 4.0) - 0.5) * 0.12)
                .min(1.0)
                .max(0.0);
            let hot = view_ss(0.45, 0.85, tp);
            let cold = 1.0 - view_ss(0.28, 0.5, tp);
            // p_: 0 dsc 1 des 2 dsh 3 stc 4 sav 5 gra 6 gtr 7 frs 8 jun 9 tai 10 tun 11 hil 12 rock 13 snow
            let dry = mix(mix(p_(0), p_(1), view_ss(0.3, 0.6, tp)), p_(2), hot * hot);
            let stp = mix(p_(3), p_(4), view_ss(0.35, 0.7, tp));
            let grs = mix(p_(5), p_(6), hot);
            let frs = mix(mix(p_(7), p_(8), hot * view_ss(0.6, 1.0, ml)), p_(9), cold);
            let mut c = mix(dry, stp, view_ss(0.26, 0.4, ml));
            c = mix(c, grs, view_ss(0.4, 0.52, ml));
            c = mix(c, frs, view_ss(0.54, 0.72, ml));
            c = mix(c, mix(p_(10), p_(9), view_ss(0.35, 0.6, ml)), cold * cold * (3.0 - 2.0 * cold));
            c = mix(c, mix(grs, frs, 0.4), (0.55 * v[9]).min(0.55) * (1.0 - cold) * (1.0 - view_ss(0.5, 0.9, rel)));
            let sh = 0.9 + 0.14 * (rel * 1.6).min(1.0);
            c = [c[0] * sh, c[1] * sh, c[2] * sh];
            c = mix(c, p_(11), view_ss(t0 - 0.02, t1, h) * 0.35 * (1.0 - view_ss(t1, t2, h)));
            let sl = t2 - 0.1 * cold;
            c = mix(c, p_(12), view_ss(t0 + (t1 - t0) * 0.6, t2, h) * 0.85 * (1.0 - 0.25 * ml));
            c = mix(c, p_(13), view_ss(sl, sl + 0.07, h).max(1.0 - view_ss(0.0, 0.12, tp)));
            let j = 0.96 + 0.08 * vn(p[0] * 60.0, p[1] * 60.0, p[2] * 60.0, seed);
            [(c[0] * j).min(1.0), (c[1] * j).min(1.0), (c[2] * j).min(1.0)]
        };
        o[3 * i..3 * i + 3].copy_from_slice(&c);
    }
}

// 강 그래프 결과를 화면이 쓰는 형식의 배열로 나눠 둠
// 0~4: cornerSeg cornerBasin cornerOrder catchment faceArea, 5~13: segStart segIds mainSeg flow flowNear hops nearest basin coastal
static RGT: std::sync::Mutex<(Vec<Vec<i32>>, Vec<Vec<f32>>, Vec<Vec<u8>>, Vec<(u8, usize)>)> =
    std::sync::Mutex::new((Vec::new(), Vec::new(), Vec::new(), Vec::new()));
#[no_mangle]
pub unsafe extern "C" fn hp_rg_split(n: usize, k: usize, len: usize) {
    let rg = RG_OUT.lock().expect("river graph output mutex poisoned");
    let b = &rg[..len];
    let tr = &b[5 * k..len - 1];
    let mut t = RGT.lock().expect("river graph split mutex poisoned");
    t.0.clear();
    t.1.clear();
    t.2.clear();
    t.3.clear();
    // 종류: 0 i32, 1 f32, 2 u8 (JS 형식 배열 변환과 같게: 정수는 버림, 무한대·NaN 은 0)
    let col = |j: usize| &tr[j * n + 4..(j + 1) * n + 4];
    let ids = tr[2] as usize;
    let parts: [(u8, &[f64]); 14] = [
        (0, &b[..k]),
        (0, &b[k..2 * k]),
        (2, &b[2 * k..3 * k]),
        (1, &b[3 * k..4 * k]),
        (1, &b[4 * k..5 * k]),
        (0, &tr[3..n + 4]),
        (0, &tr[8 * n + 4..8 * n + 4 + ids]),
        (0, col(1)),
        (1, col(2)),
        (1, col(3)),
        (2, col(4)),
        (0, col(5)),
        (0, col(6)),
        (2, col(7)),
    ];
    let int = |x: f64| if x.is_finite() { x as i64 } else { 0 };
    for (kind, s) in parts {
        let at = match kind {
            0 => {
                t.0.push(s.iter().map(|&x| int(x) as i32).collect());
                t.0.len() - 1
            }
            1 => {
                t.1.push(s.iter().map(|&x| x as f32).collect());
                t.1.len() - 1
            }
            _ => {
                t.2.push(s.iter().map(|&x| int(x) as u8).collect());
                t.2.len() - 1
            }
        };
        t.3.push((kind, at));
    }
}
#[no_mangle]
pub unsafe extern "C" fn hp_rg_col(i: usize) -> *const u8 {
    let t = RGT.lock().expect("river graph split mutex poisoned");
    let (k, a) = t.3[i];
    match k {
        0 => t.0[a].as_ptr() as *const u8,
        1 => t.1[a].as_ptr() as *const u8,
        _ => t.2[a].as_ptr(),
    }
}
