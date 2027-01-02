// 지형 그리기(1단계): 메시 보관, 카메라 행렬 계산, 그리기 순서는 Rust. GL 호출만 JS 연결을 거침
use std::cell::RefCell;

#[link(wasm_import_module = "env")]
extern "C" {
    fn gl_mesh(p: *const f32, np: usize, c: *const u8, nc: usize, i: *const u32, ni: usize);
    fn gl_frame(m: *const f32, g: *const f32, count: usize);
    fn gl_lmesh(s: usize, p: *const f32, np: usize, i: *const u32, ni: usize);
    fn gl_line(s: usize, n: usize, a: f32, b: f32);
    fn gl_rmesh(p: *const f32, n: usize);
    fn gl_river(m: *const f32, n: usize);
}
thread_local! {
    static R: RefCell<Vec<f32>> = const { RefCell::new(Vec::new()) };
    static L: RefCell<[(Vec<f32>, Vec<u32>, u32, f32); 5]> =
        const { RefCell::new([const { (Vec::new(), Vec::new(), 0, 1.0) }; 5]) };
    static P: RefCell<Vec<f32>> = const { RefCell::new(Vec::new()) };
    static C: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static I: RefCell<Vec<u32>> = const { RefCell::new(Vec::new()) };
    static IN: RefCell<[f32; 48]> = const { RefCell::new([0.0; 48]) };
    static MVP: RefCell<[f32; 16]> = const { RefCell::new([0.0; 16]) };
    static RAY: RefCell<[f32; 6]> = const { RefCell::new([0.0; 6]) };
}
#[no_mangle]
pub unsafe extern "C" fn rs_ralloc(n: usize) -> *mut f32 {
    R.with_borrow_mut(|r| {
        *r = vec![0.0; n * 5];
        r.as_mut_ptr()
    })
}
#[no_mangle]
pub unsafe extern "C" fn rs_rup() {
    R.with_borrow(|r| gl_rmesh(r.as_ptr(), r.len()));
}
#[no_mangle]
pub unsafe extern "C" fn rs_rdraw() {
    R.with_borrow(|r| IN.with_borrow(|input| gl_river(input.as_ptr(), r.len() / 5)));
}
#[no_mangle]
pub unsafe extern "C" fn rs_lalloc(s: usize, np: usize, ni: usize, rgb: u32, a: f32) {
    L.with_borrow_mut(|l| l[s] = (vec![0.0; np], vec![0; ni], rgb, a));
}
#[no_mangle]
pub unsafe extern "C" fn rs_lp(s: usize) -> *mut f32 {
    L.with_borrow_mut(|l| l[s].0.as_mut_ptr())
}
#[no_mangle]
pub unsafe extern "C" fn rs_li(s: usize) -> *mut u32 {
    L.with_borrow_mut(|l| l[s].1.as_mut_ptr())
}
#[no_mangle]
pub unsafe extern "C" fn rs_lup(s: usize) {
    L.with_borrow(|l| gl_lmesh(s, l[s].0.as_ptr(), l[s].0.len(), l[s].1.as_ptr(), l[s].1.len()));
}
#[no_mangle]
pub unsafe extern "C" fn rs_alloc(np: usize, nc: usize, ni: usize) {
    P.with_borrow_mut(|p| *p = vec![0.0; np]);
    C.with_borrow_mut(|c| *c = vec![0; nc]);
    I.with_borrow_mut(|i| *i = vec![0; ni]);
}
#[no_mangle]
pub unsafe extern "C" fn rs_p() -> *mut f32 {
    P.with_borrow_mut(|p| p.as_mut_ptr())
}
#[no_mangle]
pub unsafe extern "C" fn rs_c() -> *mut u8 {
    C.with_borrow_mut(|c| c.as_mut_ptr())
}
#[no_mangle]
pub unsafe extern "C" fn rs_i() -> *mut u32 {
    I.with_borrow_mut(|i| i.as_mut_ptr())
}
#[no_mangle]
pub unsafe extern "C" fn rs_in() -> *mut f32 {
    IN.with_borrow_mut(|input| input.as_mut_ptr())
}
#[no_mangle]
pub unsafe extern "C" fn rs_upload() {
    P.with_borrow(|p| {
        C.with_borrow(|c| I.with_borrow(|i| gl_mesh(p.as_ptr(), p.len(), c.as_ptr(), c.len(), i.as_ptr(), i.len())))
    });
}
fn mul(a: &[f32], b: &[f32]) -> [f32; 16] {
    let mut o = [0.0; 16];
    for c in 0..4 {
        for r in 0..4 {
            for k in 0..4 {
                o[c * 4 + r] += a[k * 4 + r] * b[c * 4 + k];
            }
        }
    }
    o
}
// IN = 투영, 시점, 지구 회전 행렬
// 순번 색인 채우기
#[no_mangle]
pub unsafe extern "C" fn rs_lseq(s: usize) {
    L.with_borrow_mut(|l| {
        for (i, v) in l[s].1.iter_mut().enumerate() {
            *v = i as u32;
        }
    });
}
// 강: 앞에서부터 위치 3n, t n개, s n개를 받아 정점당 5개로 섞음
#[no_mangle]
pub unsafe extern "C" fn rs_rpack() {
    R.with_borrow_mut(|r| {
        let n = r.len() / 5;
        let a = r.clone();
        for i in 0..n {
            r[i * 5..i * 5 + 3].copy_from_slice(&a[i * 3..i * 3 + 3]);
            r[i * 5 + 3] = a[3 * n + i];
            r[i * 5 + 4] = a[4 * n + i];
        }
    });
}
#[no_mangle]
pub unsafe extern "C" fn rs_ray(x: f32, y: f32) -> *const f32 {
    IN.with_borrow(|input| {
        RAY.with_borrow_mut(|ray| {
            let v = [x / input[0], y / input[5], -1.0];
            for k in 0..3 {
                let b = 16 + k * 4;
                ray[k] = -(0..3).map(|r| input[b + r] * input[28 + r]).sum::<f32>();
                ray[3 + k] = (0..3).map(|r| input[b + r] * v[r]).sum::<f32>();
            }
            let l = (ray[3] * ray[3] + ray[4] * ray[4] + ray[5] * ray[5]).sqrt();
            for k in 3..6 {
                ray[k] /= l;
            }
            ray.as_ptr()
        })
    })
}
#[no_mangle]
pub unsafe extern "C" fn rs_cam(d: f32, th: f32, fov: f32, asp: f32, n: f32, f: f32, rx: f32, ry: f32) {
    let t = 1.0 / (fov.to_radians() * 0.5).tan();
    let (s, c) = th.sin_cos();
    let (sx, cx) = rx.sin_cos();
    let (sy, cy) = ry.sin_cos();
    IN.with_borrow_mut(|input| {
        *input = [
            t / asp,
            0.,
            0.,
            0.,
            0.,
            t,
            0.,
            0.,
            0.,
            0.,
            -(f + n) / (f - n),
            -1.,
            0.,
            0.,
            -2. * f * n / (f - n),
            0.,
            1.,
            0.,
            0.,
            0.,
            0.,
            c,
            -s,
            0.,
            0.,
            s,
            c,
            0.,
            0.,
            -s,
            -(d + c),
            1.,
            cy,
            sx * sy,
            -cx * sy,
            0.,
            0.,
            cx,
            sx,
            0.,
            sy,
            -sx * cy,
            cx * cy,
            0.,
            0.,
            0.,
            0.,
            1.,
        ]
    });
}
#[no_mangle]
pub unsafe extern "C" fn rs_draw(mask: u32) {
    IN.with_borrow(|input| {
        let v = mul(&input[0..16], &input[16..32]);
        let mvp = mul(&v, &input[32..48]);
        MVP.with_borrow_mut(|state| *state = mvp);
        MVP.with_borrow(|state| I.with_borrow(|i| gl_frame(state.as_ptr(), input[32..].as_ptr(), i.len())));
    });
    L.with_borrow(|l| {
        for s in 0..5 {
            if mask >> s & 1 == 1 && !l[s].1.is_empty() {
                gl_line(s, l[s].1.len(), f32::from_bits(l[s].2), l[s].3);
            }
        }
    });
}
