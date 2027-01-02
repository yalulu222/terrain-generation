use crate::color_maps::{
    hp_fw_from_plates, hp_gen_relief_inputs, hp_gen_topology, hp_grid_store, hp_ico, hp_plate_grid,
    hp_plate_grid_apply, hp_world_run,
};
use crate::core_defs::CLIM;
use crate::crust_map::{hp_terrain_field_batch, hp_volcano_list};
use crate::fire_biome::{hp_climate_cells, hp_climate_inputs};
use crate::grid::{hp_rng_swap, F, V};
use crate::rain_names::{hp_plates, hp_plates_ptr};
use crate::river_graph_finish::{hp_climate_store, hp_mesh_derive, NB};
use crate::terrain_field::hp_fw_nplate;
use crate::water_flow::hp_c_ptr;
// ===== 판 생성 지휘: 인접 그래프 → 판·지각·응력 → 격자를 Rust 호출 한 번으로 =====
pub(crate) static PLATE_NB: std::sync::Mutex<(Vec<f64>, Vec<f64>)> = std::sync::Mutex::new((Vec::new(), Vec::new()));

#[no_mangle]
pub unsafe extern "C" fn hp_generate_plates(
    rp: *const f64,
    m: usize,
    faces: *const f64,
    nf: usize,
    cp: *const f64,
    nc: usize,
    pp: *const f64,
    cell: *const f64,
    out: *mut f64,
) {
    let f = std::slice::from_raw_parts(faces, 3 * nf);
    let mut nb: Vec<Vec<usize>> = vec![Vec::with_capacity(6); m];
    for t in f.chunks_exact(3) {
        for e in 0..3 {
            let (a, b) = (t[e] as usize, t[(e + 1) % 3] as usize);
            if !nb[a].contains(&b) {
                nb[a].push(b);
                nb[b].push(a);
            }
        }
    }
    let mut off = vec![0.0f64];
    let mut adj = Vec::with_capacity(6 * m);
    for l in &nb {
        adj.extend(l.iter().map(|&x| x as f64));
        off.push(adj.len() as f64);
    }
    let len = hp_plates(rp, off.as_ptr(), adj.as_ptr(), cp, pp, m, adj.len(), nc);
    let mut tmp = 0.0;
    hp_plate_grid(rp, 3 * m, cell, &mut tmp);
    *out = len as f64;
    *out.add(1) = adj.len() as f64;
    *PLATE_NB.lock().expect("plate adjacency mutex poisoned") = (off, adj);
}

// 판 격자(분할 수 freq)를 Rust 안에서 만들고 판 생성까지 한 번에
#[no_mangle]
pub unsafe extern "C" fn hp_world_plates(
    freq: u32,
    cp: *const f64,
    nc: usize,
    pp: *const f64,
    cell: *const f64,
    out: *mut f64,
) {
    hp_ico(freq as _);
    let v = V.lock().expect("icosahedron vertices mutex poisoned").clone();
    let f: Vec<f64> = F.lock().expect("icosahedron faces mutex poisoned").iter().map(|&x| x as f64).collect();
    hp_generate_plates(v.as_ptr(), v.len() / 3, f.as_ptr(), f.len() / 3, cp, nc, pp, cell, out)
}

// 기후 한 번에: 입력 조립 → 타일 계산 → (id!=0 이면) 저장
#[no_mangle]
pub unsafe extern "C" fn hp_climate_compute(
    n: usize,
    v: *const f64,
    ht: *const f64,
    ca: *const f64,
    cd: *const f64,
    rain: *const f64,
    hum: *const f64,
    fp: *const f64,
    gw: *const f64,
    rw: *const f64,
    sea: f64,
    tmp: f64,
    d: *const f64,
    bk: *const f64,
    off: *const u32,
    adj: *const u32,
    m: usize,
    nm: *const f64,
    has_nm: u32,
    seed: u32,
    id: u32,
    out: *mut f64,
) {
    let c = hp_c_ptr() as *const f64;
    let mut inp = vec![0.0; 12 * n];
    hp_climate_inputs(v, ht, ca, cd, rain, hum, fp, gw, rw, c, sea, tmp, n, inp.as_mut_ptr());
    let mut a: Vec<i32> = std::slice::from_raw_parts(off, n + 1).iter().map(|&x| x as i32).collect();
    a.extend(std::slice::from_raw_parts(adj, m).iter().map(|&x| x as i32));
    let mut b = std::slice::from_raw_parts(bk, 12).to_vec();
    b.extend_from_slice(std::slice::from_raw_parts(c.add(141), 10));
    let none = [0.0f64];
    hp_climate_cells(
        n,
        c.add(99),
        d,
        inp.as_ptr(),
        a.as_ptr(),
        m,
        if has_nm != 0 { nm } else { none.as_ptr() },
        seed,
        out,
        b.as_ptr(),
    );
    if id != 0 {
        hp_climate_store(out as _, n as _, id as _);
    }
}

// 월별 대기 한 번에: 타일 기본값 → 비교용 기온 → 대기 순환 → 기존 값과 비교

// 타일 선택: 정점·이웃을 Rust가 보관하고 가장 가까운 타일을 찾아감
pub(crate) static PICK: std::sync::Mutex<(Vec<f64>, Vec<usize>, Vec<usize>)> =
    std::sync::Mutex::new((Vec::new(), Vec::new(), Vec::new()));
#[no_mangle]
pub unsafe extern "C" fn hp_pick_set(v: *const f64, off: *const u32, adj: *const u32, n: usize, m: usize) {
    let mut p = PICK.lock().expect("tile picker mutex poisoned");
    p.0 = std::slice::from_raw_parts(v, 3 * n).to_vec();
    p.1 = std::slice::from_raw_parts(off, n + 1).iter().map(|&x| x as usize).collect();
    p.2 = std::slice::from_raw_parts(adj, m).iter().map(|&x| x as usize).collect();
}
#[no_mangle]
pub unsafe extern "C" fn hp_pick_walk(x: f64, y: f64, z: f64, start: i32) -> i32 {
    let picker = PICK.lock().expect("tile picker mutex poisoned");
    let (v, off, adj) = (&picker.0, &picker.1, &picker.2);
    let n = v.len() / 3;
    let dot = |i: usize| v[3 * i] * x + v[3 * i + 1] * y + v[3 * i + 2] * z;
    let (mut best, mut bd) = (0usize, -2.0f64);
    if start < 0 {
        let st = (n >> 8).max(1);
        let mut i = 0;
        while i < n {
            let e = dot(i);
            if e > bd {
                bd = e;
                best = i
            }
            i += st;
        }
    } else {
        best = start as usize;
        bd = dot(best);
    }
    for _ in 0..n {
        let mut nx = best;
        for &j in &adj[off[best]..off[best + 1]] {
            let e = dot(j);
            if e > bd {
                bd = e;
                nx = j
            }
        }
        if nx == best {
            break;
        }
        best = nx;
    }
    best as i32
}

// 바이옴 범례: 종류별 타일 수와 합계
#[no_mangle]
pub unsafe extern "C" fn hp_bio_count(b: *const f64, n: usize, kinds: usize, out: *mut f64) {
    let o = std::slice::from_raw_parts_mut(out, kinds + 1);
    o.fill(0.0);
    for &x in std::slice::from_raw_parts(b, n) {
        if x >= 0.0 && (x as usize) < kinds {
            o[x as usize] += 1.0;
            o[kinds] += 1.0;
        }
    }
}

// ===== 지형 생성 지휘: 설정값(s)·데이터(d)를 받아 단계별 입력 묶음을 Rust 에서 조립 (JS 소스에서 자동 변환) =====
#[no_mangle]
pub unsafe extern "C" fn hp_generate_terrain(
    sp: *const f64,
    ns: usize,
    dp: *const f64,
    nd: usize,
    cp: *const f64,
    nc: usize,
    vp: *const f64,
    mp: *const f64,
    out: *mut f64,
) {
    use std::slice::from_raw_parts as sl;
    let (s, raw, c, m0) = (sl(sp, ns), sl(dp, nd), sl(cp, nc), sl(mp, 6));
    // 판 데이터를 지형 쪽에 적용하고 화산 목록을 만든다 (m0[3] = 판 개수)
    hp_plate_grid_apply();
    hp_fw_from_plates(m0[2] as usize);
    hp_fw_nplate(m0[3] as usize);
    let mut m = [0.0; 6];
    m.copy_from_slice(m0);
    m[3] = hp_volcanoes(cp, vp, m0[2] as usize, m0[4] as u32) as f64;
    let mut d: Vec<&[f64]> = Vec::new();
    let mut at = 0;
    while at < raw.len() {
        let l = raw[at] as usize;
        d.push(&raw[at + 1..at + 1 + l]);
        at += 1 + l;
    }
    let coarse = COARSE.lock().expect("coarse terrain mutex poisoned");
    for (i, v) in coarse.iter().enumerate() {
        d[1 + i] = v;
    }
    fn slot(b: &mut Vec<f64>, i: f64) {
        b.push(-(i + 1.0));
    }
    fn put(b: &mut Vec<f64>, p: &[&[f64]]) {
        b.push(p.iter().map(|x| x.len()).sum::<usize>() as f64);
        for x in p {
            b.extend_from_slice(x);
        }
    }
    let mut b1 = Vec::new();
    slot(&mut b1, 2.0);
    slot(&mut b1, 1.0);
    slot(&mut b1, 3.0);
    slot(&mut b1, 4.0);
    slot(&mut b1, 5.0);
    slot(&mut b1, 6.0);
    put(&mut b1, &[]);
    slot(&mut b1, 25.0);
    put(&mut b1, &[]);
    put(&mut b1, &[c]);
    put(&mut b1, &[&[s[0]], &[s[1]], &[s[2]], &[s[3]], &[s[4]], &[s[5]], &[s[6]]]);
    put(&mut b1, &[&[s[7]], &[s[8]], &[s[9]], &[s[10]], &c[1489..1520]]);
    slot(&mut b1, 47.0);
    put(&mut b1, &[&[s[7]], &[s[11]], &[s[12]], &[s[10]]]);
    slot(&mut b1, 45.0);
    put(&mut b1, &[&[s[7]], &[s[10]], &[s[13]], &c[1533..1538]]);
    put(
        &mut b1,
        &[&[s[7]], &[s[14]], &[s[15]], &[s[16]], &[s[17]], &[s[18]], &[s[10]], &c[1538..1547], &c[1548..1564]],
    );
    put(&mut b1, &[&[s[10]], &[s[19]], &[s[20]]]);
    put(&mut b1, &[d[0]]);
    put(&mut b1, &[d[1]]);
    put(&mut b1, &[d[2]]);
    put(&mut b1, &[d[3]]);
    put(&mut b1, &[d[4]]);
    put(&mut b1, &[d[5]]);
    put(&mut b1, &[d[6]]);
    slot(&mut b1, 46.0);
    put(&mut b1, &[&[s[21]], &[s[22]], &[s[23]], &[s[24]], &[s[25]], &[s[26]], &[s[27]]]);
    let mut b2 = Vec::new();
    slot(&mut b2, 0.0);
    slot(&mut b2, 7.0);
    slot(&mut b2, 8.0);
    slot(&mut b2, 5.0);
    slot(&mut b2, 6.0);
    slot(&mut b2, 1.0);
    slot(&mut b2, 3.0);
    slot(&mut b2, 4.0);
    slot(&mut b2, 2.0);
    slot(&mut b2, 10.0);
    slot(&mut b2, 11.0);
    slot(&mut b2, 25.0);
    slot(&mut b2, 14.0);
    slot(&mut b2, 12.0);
    slot(&mut b2, 13.0);
    put(&mut b2, &[c]);
    put(
        &mut b2,
        &[
            &[s[28]],
            &[s[22]],
            &[s[10]],
            &[s[29]],
            &[s[30]],
            &[s[31]],
            &[s[32]],
            &[s[33]],
            &[s[34]],
            &[s[35]],
            &[s[36]],
            &[s[37]],
            &[s[38]],
        ],
    );
    put(
        &mut b2,
        &[
            &[s[28]],
            &[c[1567]],
            &[c[1569]],
            &[c[1570]],
            &[s[22]],
            &[s[39]],
            &[s[40]],
            &[s[41]],
            &[s[42]],
            &[s[43]],
            &[s[44]],
            &[s[45]],
            &[s[46]],
            &[s[47]],
            &[s[48]],
            &[s[49]],
            &[s[50]],
            &[c[1618]],
            &[c[1619]],
            &[c[1620]],
            &[c[1621]],
            &[c[1622]],
            &[s[51]],
        ],
    );
    put(&mut b2, &[&[s[28]], &[c[1634]], &[c[1635]], &[c[1636]], &[c[1637]], &[c[1638]], &[c[1639]]]);
    put(
        &mut b2,
        &[
            &[s[28]],
            &[c[1588]],
            &[s[52]],
            &[s[53]],
            &[s[54]],
            &[s[55]],
            &[s[56]],
            &[s[57]],
            &[s[58]],
            &[s[59]],
            &[s[60]],
            &[s[61]],
            &[s[62]],
            &[c[1589]],
            &[c[1590]],
            &[c[1591]],
            &[c[1592]],
            &[c[1602]],
            &[c[1603]],
            &[c[1604]],
            &[c[1605]],
            &[c[1606]],
            &[c[1607]],
        ],
    );
    put(
        &mut b2,
        &[
            &[s[28]],
            &[c[1577]],
            &[s[63]],
            &[s[64]],
            &[c[1578]],
            &[c[1579]],
            &[c[1580]],
            &[c[1581]],
            &[c[1582]],
            &[c[1583]],
            &[c[1584]],
            &[c[1585]],
            &[s[65]],
            &[s[37]],
            &[s[66]],
        ],
    );
    let mut b3 = Vec::new();
    slot(&mut b3, 0.0);
    slot(&mut b3, 7.0);
    slot(&mut b3, 8.0);
    slot(&mut b3, 5.0);
    slot(&mut b3, 6.0);
    slot(&mut b3, 1.0);
    slot(&mut b3, 3.0);
    slot(&mut b3, 4.0);
    slot(&mut b3, 10.0);
    slot(&mut b3, 11.0);
    slot(&mut b3, 15.0);
    slot(&mut b3, 25.0);
    put(&mut b3, &[c]);
    put(
        &mut b3,
        &[
            &[s[28]],
            &[s[22]],
            &[s[10]],
            &[s[29]],
            &[s[30]],
            &[s[67]],
            &[s[31]],
            &[s[32]],
            &[s[33]],
            &[s[34]],
            &[s[44]],
            &[s[68]],
            &[s[69]],
            &[s[40]],
            &[s[41]],
            &[s[42]],
            &[s[43]],
            &[s[45]],
            &[s[46]],
            &[s[47]],
            &[s[49]],
            &[s[50]],
            &[s[51]],
            &[s[35]],
            &[s[36]],
        ],
    );
    put(&mut b3, &[&[s[28]], &[s[70]], &[s[34]]]);
    put(&mut b3, &[&[s[71]], &[s[72]], &[c[90]], &[s[22]], &[s[73]], &[s[74]], &[s[75]]]);
    put(
        &mut b3,
        &[
            &[s[36]],
            &[s[76]],
            &[s[77]],
            &[s[35]],
            &[s[78]],
            &[s[45]],
            &[s[46]],
            &[s[47]],
            &[s[79]],
            &[s[80]],
            &[s[81]],
            &[s[10]],
            &c[33..37],
            &c[49..60],
        ],
    );
    put(&mut b3, &[&[s[82]], &[s[83]], &[s[84]], &[s[85]], &[s[86]], &[s[22]], &[s[48]], d[7], &c[141..151]]);
    put(&mut b3, &[&[s[28]], &[c[1634]], &[c[1635]], &[c[1636]], &[c[1637]], &[c[1638]], &[c[1639]]]);
    put(
        &mut b3,
        &[
            &[s[28]],
            &[s[87]],
            &[s[88]],
            &[s[89]],
            &[s[90]],
            &[c[1645]],
            &[c[1646]],
            &[c[1644]],
            &[s[91]],
            &[c[1648]],
            &[c[1649]],
            &[s[22]],
            &[s[92]],
        ],
    );
    let mut b4 = Vec::new();
    slot(&mut b4, 3.0);
    slot(&mut b4, 4.0);
    slot(&mut b4, 1.0);
    slot(&mut b4, 2.0);
    slot(&mut b4, 0.0);
    slot(&mut b4, 5.0);
    slot(&mut b4, 6.0);
    slot(&mut b4, 7.0);
    slot(&mut b4, 8.0);
    slot(&mut b4, 10.0);
    slot(&mut b4, 11.0);
    slot(&mut b4, 20.0);
    slot(&mut b4, 12.0);
    put(&mut b4, &[]);
    slot(&mut b4, 16.0);
    slot(&mut b4, 17.0);
    slot(&mut b4, 18.0);
    put(&mut b4, &[]);
    slot(&mut b4, 19.0);
    slot(&mut b4, 23.0);
    put(&mut b4, &[]);
    put(&mut b4, &[d[8]]);
    slot(&mut b4, 27.0);
    slot(&mut b4, 26.0);
    put(&mut b4, &[d[9]]);
    slot(&mut b4, 22.0);
    slot(&mut b4, 24.0);
    slot(&mut b4, 21.0);
    put(&mut b4, &[&[s[28]], &c[1675..1683], &[s[93]]]);
    put(&mut b4, &[&[s[28]], &c[1683..1695], &[s[93]]]);
    put(
        &mut b4,
        &[
            &[c[1695]],
            &[s[28]],
            &[c[1696]],
            &[c[1697]],
            &[c[1698]],
            &[c[1699]],
            &[c[1700]],
            &[c[1701]],
            &[s[94]],
            &[s[95]],
            &[s[96]],
        ],
    );
    put(&mut b4, &[&[s[28]], &[c[1702]], &[c[1703]], &[c[1704]], &[c[1705]], &[s[97]], &[s[98]], &[s[99]], &[s[100]]]);
    put(&mut b4, &[&[c[1712]], &[s[101]], &[s[102]], &[c[1708]], &[c[1709]], &[c[1710]], &[c[1711]]]);
    put(&mut b4, &[&[s[28]], &[s[103]], &[c[1713]], &[c[1714]], &[c[1715]], &[c[1706]]]);
    put(&mut b4, &[&[s[28]], &[s[22]], &[s[104]], &c[1670..1675], &[c[1654]]]);
    hp_gen_relief_inputs(m[3] as _, m[2] as _, m[5] as _);
    hp_world_run(
        b1.as_ptr(),
        b1.len(),
        b2.as_ptr(),
        b2.len(),
        b3.as_ptr(),
        b3.len(),
        b4.as_ptr(),
        b4.len(),
        m[0] as usize,
        m[1] as usize,
        c[1643],
        m[2] as usize,
        m[3] as usize,
        cp,
        nc,
        m[4] as u32,
        out,
    );
}

// ===== 대기 계산용 타일 기본값: 육지 여부·해발(m)·위도 =====

#[no_mangle]
pub unsafe extern "C" fn hp_climate_ptr() -> *const f64 {
    CLIM.lock().expect("climate store mutex poisoned").1.as_ptr()
}
#[no_mangle]
pub unsafe extern "C" fn hp_climate_select(id: u32) -> u32 {
    (CLIM.lock().expect("climate store mutex poisoned").0 == id) as u32
}

// ===== 화산 목록: 판 버퍼에서 바로 읽어 생성 (JS 객체 없음). 판 정보 = 타일 23칸 뒤에 판마다 [w3,sp,c,t,area,k,이웃k] =====
pub(crate) unsafe extern "C" fn hp_volcanoes(c: *const f64, d: *const f64, m: usize, seed: u32) -> usize {
    let b = hp_plates_ptr();
    let np = *b as usize;
    let mut at = 3 + 23 * m;
    let mut cont = vec![0u8; np];
    let mut w = vec![0.0f64; 3 * np];
    for q in 0..np {
        for j in 0..3 {
            w[3 * q + j] = *b.add(at + j);
        }
        cont[q] = (*b.add(at + 4) != 0.0) as u8;
        at += 8 + *b.add(at + 7) as usize;
    }
    let mut dp = [0.0f64; 13];
    std::ptr::copy_nonoverlapping(d, dp.as_mut_ptr(), 12);
    dp[12] = np as f64;
    hp_volcano_list(c.add(951), dp.as_ptr(), cont.as_ptr(), w.as_ptr(), seed) as usize
}

// ===== 저해상도 지형: low, stress, continent, dist, shore, core 는 Rust 가 보관. out = sea, sr, lo, hi =====
pub(crate) static COARSE: std::sync::Mutex<Vec<Vec<f64>>> = std::sync::Mutex::new(Vec::new());
#[no_mangle]
pub unsafe extern "C" fn hp_coarse_lattice(p: *const f64, n: usize, seed: u32, k: *const f64, out: *mut f64) {
    let k = std::slice::from_raw_parts(k, 6);
    let (mut h, mut s, mut det) = (vec![0.0f64; n], vec![0.0f64; n], vec![0.0f64; n]);
    let mut cc = vec![0u8; n];
    let (mut u, mut jt, mut di, mut sh, mut co) =
        (vec![0.0f32; n], vec![0.0f32; n], vec![0.0f32; n], vec![0.0f32; n], vec![0.0f32; n]);
    let z = std::ptr::null;
    hp_terrain_field_batch(
        p,
        n as _,
        seed as _,
        k[0] as _,
        k[1] as _,
        k[2] as _,
        0 as _,
        z() as _,
        z() as _,
        z() as _,
        z() as _,
        z() as _,
        z() as _,
        z() as _,
        z() as _,
        z() as _,
        h.as_mut_ptr(),
        s.as_mut_ptr(),
        cc.as_mut_ptr(),
        u.as_mut_ptr(),
        jt.as_mut_ptr(),
        di.as_mut_ptr(),
        sh.as_mut_ptr(),
        co.as_mut_ptr(),
        det.as_mut_ptr(),
    );
    let f = |x: f64| x as f32 as f64;
    let w = |a: &[f32]| a.iter().map(|&x| x as f64).collect::<Vec<f64>>();
    *COARSE.lock().expect("coarse terrain mutex poisoned") = vec![
        (0..n).map(|i| f(h[i] - det[i])).collect(),
        s.iter().map(|&x| f(x)).collect(),
        cc.iter().map(|&x| (x != 0) as u8 as f64).collect(),
        w(&di),
        w(&sh),
        w(&co),
    ];
    let mut q = |t: f64| {
        *h.select_nth_unstable_by((t * (n - 1) as f64).floor() as usize, |a, b| {
            a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal)
        })
        .1
    };
    let (sr, lo, hi) = (q(k[3]), q(k[4]), q(k[5]));
    let o = std::slice::from_raw_parts_mut(out, 4);
    o[0] = (sr - lo) / if hi - lo != 0.0 { hi - lo } else { 1.0 };
    o[1] = sr;
    o[2] = lo;
    o[3] = hi;
}

// ===== 지형 생성 지휘: 격자 저장 → 위상 → 설정 조립 → 생성. JS 는 설정값 원본만 넘긴다 =====
// dv: DVS 순서의 설정값, ep: level, seed, sea, G.sea, W.coarse.F, W.lo, W.hi, G.tmp, G.wet, erode?1:0, MSF, SUBS_MODE, G.eqh, OKLAT, W.m, W.pa.length, Math.pow(MSF,__C[1647]), n, K
// 생성 중 WASM 메모리가 여러 번 나뉘어 늘어나면 느리다. 첫 생성 때 한 번에 늘려 두고 바로 반납한다.
// 크기는 타일 수에 비례(92,162개에서 약 308MB, 실제 최대 사용량은 약 400MB). 큰 맵은 상한까지만. 확보에 실패해도 그대로 진행
unsafe fn reserve_heap(n: usize) {
    static DONE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if DONE.swap(true, std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    let mut v: Vec<u8> = Vec::new();
    let _ = v.try_reserve_exact(n.saturating_mul(3500).min(320 << 20));
    std::hint::black_box(&v);
}
#[no_mangle]
pub unsafe extern "C" fn hp_run_terrain(dv: *const f64, nv: usize, ep: *const f64, out: *mut f64) {
    let d = std::slice::from_raw_parts(dv, nv);
    let e = std::slice::from_raw_parts(ep, 19);
    let c = std::slice::from_raw_parts(hp_c_ptr() as *const f64, 2030);
    let round = |x: f64| (x + 0.5).floor();
    let (level, n, k) = (e[0], e[17] as usize, e[18] as usize);
    reserve_heap(n);
    let seed_u = e[1] as i64 as u32;
    hp_grid_store();
    hp_mesh_derive(n as _, k as _);
    hp_gen_topology(n as _, k as _);
    let cn0 = NB.lock().expect("neighbor store mutex poisoned")[1][0] as f64;
    let sut = if d[113] > 0.0 && d[115] > 0.0 { 1.0 } else { 0.0 };
    let ha = round((round(c[88] * level / c[89]) + 1.0) * d[122]).max(1.0);
    let hm = round(c[86] * level / c[87]).max(3.0).max(ha);
    let s = [
        d[99],
        d[100],
        d[101],
        d[102],
        d[103],
        d[104],
        d[105],
        e[2],
        d[55],
        d[56],
        (seed_u as f64),
        d[115],
        d[116],
        cn0,
        d[85],
        d[86],
        d[87],
        d[58],
        d[57],
        sut,
        e[3],
        e[4],
        level,
        e[10],
        d[111],
        d[112],
        e[5],
        e[6],
        1.5e300,
        d[60],
        d[61],
        d[120],
        d[128],
        d[124],
        e[7],
        d[0],
        e[8],
        e[9],
        d[106],
        c[1565] / level,
        d[4],
        d[129],
        d[5],
        d[6],
        e[11],
        d[11],
        d[12],
        d[10],
        0.0,
        d[2],
        d[3],
        d[7],
        d[107],
        d[108],
        d[96],
        d[110],
        d[109],
        e[1],
        d[97],
        d[119],
        d[98],
        d[117],
        d[118],
        d[21],
        d[22],
        d[95],
        d[94],
        e[12],
        d[1],
        d[125],
        d[127],
        hm,
        ha,
        d[123],
        d[121],
        d[126],
        d[8],
        round(level / 24.0).max(2.0),
        d[9],
        d[13],
        d[14],
        d[15],
        d[16],
        d[81],
        d[80],
        d[82],
        d[83],
        2.5e300,
        d[69],
        d[70],
        d[71],
        e[16],
        round(c[1642] * (n as f64 / 10.0).sqrt()).max(1.0),
        e[13],
        d[66],
        d[68],
        d[67],
        d[62],
        d[63],
        d[64],
        d[65],
        3.5e300,
        round(level * c[1707]).max(2.0),
        4.5e300,
        e[13],
    ];
    let bio = [d[72], d[73], d[77], d[78], d[17], d[75], d[74], d[18], d[19], d[76], d[20], d[79]];
    let (cl, dl) = (vec![0.0; k], vec![0.0; n]);
    let mut raw = Vec::new();
    let coarse_f = COARSE_F.lock().expect("coarse face mutex poisoned");
    let blocks: [&[f64]; 10] = [&coarse_f, &[], &[], &[], &[], &[], &[], &bio, &cl, &dl];
    for b in blocks {
        raw.push(b.len() as f64);
        raw.extend_from_slice(b);
    }
    let vp = [d[59], d[84], d[88], d[89], d[90], d[91], d[93], d[92], e[10], d[111], d[112], level];
    let mp = [n as f64, k as f64, e[14], e[15], seed_u as f64, sut];
    let prev = hp_rng_swap((e[1] * 173.0 + 5.0) as i64 as u32);
    hp_generate_terrain(
        s.as_ptr(),
        s.len(),
        raw.as_ptr(),
        raw.len(),
        c.as_ptr(),
        c.len(),
        vp.as_ptr(),
        mp.as_ptr(),
        out,
    );
    hp_rng_swap(prev);
}

// coarse 격자와 높이 분포: 격자 생성, 판 데이터 적용, 해수면 계산. 면은 지형 생성용으로 보관
static COARSE_F: std::sync::Mutex<Vec<f64>> = std::sync::Mutex::new(Vec::new());
#[no_mangle]
pub unsafe extern "C" fn hp_world_lattice(freq: usize, m: usize, np: usize, seed: u32, k: *const f64, out: *mut f64) {
    hp_ico(freq as _);
    let v = V.lock().expect("icosahedron vertices mutex poisoned").clone();
    *COARSE_F.lock().expect("coarse face mutex poisoned") =
        F.lock().expect("icosahedron faces mutex poisoned").iter().map(|&x| x as f64).collect();
    hp_plate_grid_apply();
    hp_fw_from_plates(m as _);
    hp_fw_nplate(np as _);
    hp_coarse_lattice(v.as_ptr(), v.len() / 3, seed, k, out);
}
