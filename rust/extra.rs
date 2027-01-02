// 화면 계산: 지도 투영 표, 타일 집기, 선택 표시 메시
use std::sync::Mutex;

static B: Mutex<[f64; 256]> = Mutex::new([0.0; 256]);
static T: Mutex<[f32; 2049]> = Mutex::new([0.0; 2049]);
#[no_mangle]
pub unsafe extern "C" fn buf() -> *mut f64 {
    B.lock().expect("extra buffer poisoned").as_mut_ptr()
}
#[no_mangle]
pub unsafe extern "C" fn th_table() -> *const f32 {
    use std::f64::consts::{FRAC_PI_2 as H, PI};
    let mut t = T.lock().expect("latitude table poisoned");
    for j in 0..=2048 {
        let k = PI * (-H + j as f64 / 2048.0 * PI).sin();
        let (mut lo, mut hi) = (-H, H);
        for _ in 0..30 {
            let m = (lo + hi) / 2.0;
            if 2.0 * m + (2.0 * m).sin() < k {
                lo = m
            } else {
                hi = m
            }
        }
        t[j] = ((lo + hi) / 2.0) as f32;
    }
    t.as_ptr()
}
type V = [f64; 3];
fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V, b: V) -> V {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
// buf: 원점, 방향, 타일 중심, 둘레 점 m개. best 보다 가까운 교차 거리를 돌려준다
#[no_mangle]
pub unsafe extern "C" fn ray_fan(m: usize, eps: f64, mut best: f64) -> f64 {
    let b = B.lock().expect("extra buffer poisoned");
    let p = |i: usize| -> V { [b[3 * i], b[3 * i + 1], b[3 * i + 2]] };
    let (o, d, a) = (p(0), p(1), p(2));
    for k in 0..m {
        let (e1, e2) = (sub(p(3 + k), a), sub(p(3 + (k + 1) % m), a));
        let pv = cross(d, e2);
        let det = dot(e1, pv);
        if det.abs() < eps {
            continue;
        }
        let iv = 1.0 / det;
        let tv = sub(o, a);
        let u = dot(tv, pv) * iv;
        if u < 0.0 || u > 1.0 {
            continue;
        }
        let q = cross(tv, e1);
        let w = dot(d, q) * iv;
        if w < 0.0 || u + w > 1.0 {
            continue;
        }
        let t = dot(e2, q) * iv;
        if t > 0.0 && t < best {
            best = t
        }
    }
    best
}
// buf: 중심, 둘레 점 m개 -> buf[128..] 에 부채꼴 삼각형
#[no_mangle]
pub unsafe extern "C" fn sel_fan(m: usize) {
    let mut b = B.lock().expect("extra buffer poisoned");
    for k in 0..m {
        for (j, s) in [0, 1 + k, 1 + (k + 1) % m].iter().enumerate() {
            for c in 0..3 {
                b[128 + 9 * k + 3 * j + c] = b[3 * s + c];
            }
        }
    }
}

// ---- 타일 색칠: JS 는 결과 바이트를 GPU 버퍼에 복사만 한다 ----
static P: Mutex<Vec<f32>> = Mutex::new(Vec::new()); // 타일별 입력
static R: Mutex<Vec<u32>> = Mutex::new(Vec::new()); // ringStart (n+1)
static O: Mutex<Vec<u8>> = Mutex::new(Vec::new()); // 꼭짓점 색
#[no_mangle]
pub unsafe extern "C" fn paint_in(n: usize, w: usize) -> *mut f32 {
    let mut p = P.lock().expect("paint input poisoned");
    p.clear();
    p.resize(n * w, 0.0);
    p.as_mut_ptr()
}
#[no_mangle]
pub unsafe extern "C" fn paint_rs(n: usize) -> *mut u32 {
    let mut r = R.lock().expect("paint ring starts poisoned");
    r.clear();
    r.resize(n + 1, 0);
    r.as_mut_ptr()
}
fn hex(h: u32) -> [f64; 3] {
    [(h >> 16 & 255) as f64 / 255.0, (h >> 8 & 255) as f64 / 255.0, (h & 255) as f64 / 255.0]
}
fn hsl(h: f64, s: f64, l: f64) -> [f64; 3] {
    let q = if l <= 0.5 { l * (1.0 + s) } else { l + s - l * s };
    let p = 2.0 * l - q;
    let f = |mut t: f64| {
        t = t.rem_euclid(1.0);
        if t < 1.0 / 6.0 {
            p + (q - p) * 6.0 * t
        } else if t < 0.5 {
            q
        } else if t < 2.0 / 3.0 {
            p + (q - p) * 6.0 * (2.0 / 3.0 - t)
        } else {
            p
        }
    };
    [f(h + 1.0 / 3.0), f(h), f(h - 1.0 / 3.0)]
}
// mode 0: 입력=rgb, 1: 조산대(ob,kind), 2: 판(번호), 3: 판 종류(대륙=1)
#[no_mangle]
pub unsafe extern "C" fn paint(mode: u32, n: usize) -> *const u8 {
    let p = P.lock().expect("paint input poisoned");
    let r = R.lock().expect("paint ring starts poisoned");
    let mut o = O.lock().expect("paint output poisoned");
    o.clear();
    o.resize(3 * (n + r[n] as usize), 0);
    for i in 0..n {
        let c: [f64; 3] = match mode {
            1 => {
                let (ob, kind) = (p[2 * i] as f64, p[2 * i + 1]);
                if ob > 0.008 {
                    let (a, b, t) = (hex(0xffe08a), hex(0xd9381e), (ob / 0.09).min(1.0));
                    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
                } else {
                    hex(if kind < 2.0 { 0x1f3f57 } else { 0x77776f })
                }
            }
            2 => hsl((p[i] as f64 * 0.618) % 1.0, 0.55, 0.55),
            3 => hex(if p[i] > 0.0 { 0xd6a84b } else { 0x287fb8 }),
            4 => ramp_tile(&p[4 * i..4 * i + 4]),
            _ => [p[3 * i] as f64, p[3 * i + 1] as f64, p[3 * i + 2] as f64],
        };
        let mut b = [0u8; 3];
        for k in 0..3 {
            b[k] = (c[k] * 255.0 + 0.5).min(255.0) as u8
        }
        o[3 * i..3 * i + 3].copy_from_slice(&b);
        for j in r[i] as usize..r[i + 1] as usize {
            let q = 3 * (n + j);
            o[q..q + 3].copy_from_slice(&b)
        }
    }
    o.as_ptr()
}

// ---- 단계색 화면(강수·습도·기온·응력·열) ----
static S: Mutex<[f64; 163]> = Mutex::new([0.0; 163]); // [단계수0, 단계수1, 부드럽게, 눈금0(값,r,g,b)…, 눈금1…]
#[no_mangle]
pub unsafe extern "C" fn ramp_stops() -> *mut f64 {
    S.lock().expect("ramp stops poisoned").as_mut_ptr()
}
fn mix(a: [f64; 3], b: [f64; 3], t: f64) -> [f64; 3] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}
// 타일: [값, 눈금번호(2=고정색, 값이 0xRRGGBB), 회청색 섞기, 남색 섞기]
pub(crate) unsafe fn ramp_tile(t: &[f32]) -> [f64; 3] {
    if t[1] == 2.0 {
        return hex(t[0] as u32);
    }
    let s = S.lock().expect("ramp stops poisoned");
    let (m0, m1) = (s[0] as usize, s[1] as usize);
    let st = if t[1] == 0.0 { &s[3..3 + 4 * m0] } else { &s[3 + 4 * m0..3 + 4 * (m0 + m1)] };
    let (v, m) = (t[0] as f64, st.len() / 4);
    let (mut j, mut u) = (0, 0.0);
    if v > st[0] {
        j = m - 1;
        for q in 1..m {
            if v <= st[4 * q] {
                j = q - 1;
                u = (v - st[4 * j]) / (st[4 * q] - st[4 * j]);
                if s[2] != 0.0 {
                    u = u * u * (3.0 - 2.0 * u)
                }
                break;
            }
        }
    }
    let mut c = [0.0; 3];
    for k in 0..3 {
        let a = st[4 * j + 1 + k];
        c[k] = if u == 0.0 { a } else { a + (st[4 * j + 5 + k] - a) * u }
    }
    if t[2] > 0.0 {
        c = mix(c, [0.42, 0.5, 0.56], t[2] as f64)
    }
    if t[3] > 0.0 {
        c = mix(c, hex(0x0b1c2e), t[3] as f64)
    }
    c
}
