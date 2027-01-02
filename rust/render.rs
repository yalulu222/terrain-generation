// 지형 그리기(1단계): 메시 보관, 카메라 행렬 계산, 그리기 순서는 Rust. GL 호출만 JS 연결을 거침
#![allow(static_mut_refs)]
#[link(wasm_import_module = "env")]
extern "C" {
    fn gl_mesh(p: *const f32, np: usize, c: *const u8, nc: usize, i: *const u32, ni: usize);
    fn gl_frame(m: *const f32, g: *const f32, count: usize);
    fn gl_lmesh(s: usize, p: *const f32, np: usize, i: *const u32, ni: usize);
    fn gl_line(s: usize, n: usize, a: f32, b: f32);
    fn gl_rmesh(p: *const f32, n: usize);
    fn gl_river(m: *const f32, n: usize);
}
static mut R: Vec<f32> = Vec::new();
#[no_mangle]
pub unsafe extern "C" fn rs_ralloc(n: usize) -> *mut f32 {
    R = vec![0.0; n * 5];
    R.as_mut_ptr()
}
#[no_mangle]
pub unsafe extern "C" fn rs_rup() {
    gl_rmesh(R.as_ptr(), R.len());
}
#[no_mangle]
pub unsafe extern "C" fn rs_rdraw() {
    gl_river(IN.as_ptr(), R.len() / 5);
}
static mut L: [(Vec<f32>, Vec<u32>, u32, f32); 5] = [const { (Vec::new(), Vec::new(), 0, 1.0) }; 5];
#[no_mangle]
pub unsafe extern "C" fn rs_lalloc(s: usize, np: usize, ni: usize, rgb: u32, a: f32) {
    L[s] = (vec![0.0; np], vec![0; ni], rgb, a);
}
#[no_mangle]
pub unsafe extern "C" fn rs_lp(s: usize) -> *mut f32 {
    L[s].0.as_mut_ptr()
}
#[no_mangle]
pub unsafe extern "C" fn rs_li(s: usize) -> *mut u32 {
    L[s].1.as_mut_ptr()
}
#[no_mangle]
pub unsafe extern "C" fn rs_lup(s: usize) {
    gl_lmesh(s, L[s].0.as_ptr(), L[s].0.len(), L[s].1.as_ptr(), L[s].1.len());
}
static mut P: Vec<f32> = Vec::new();
static mut C: Vec<u8> = Vec::new();
static mut I: Vec<u32> = Vec::new();
static mut IN: [f32; 48] = [0.0; 48];
static mut MVP: [f32; 16] = [0.0; 16];
#[no_mangle]
pub unsafe extern "C" fn rs_alloc(np: usize, nc: usize, ni: usize) {
    P = vec![0.0; np];
    C = vec![0; nc];
    I = vec![0; ni];
}
#[no_mangle]
pub unsafe extern "C" fn rs_p() -> *mut f32 {
    P.as_mut_ptr()
}
#[no_mangle]
pub unsafe extern "C" fn rs_c() -> *mut u8 {
    C.as_mut_ptr()
}
#[no_mangle]
pub unsafe extern "C" fn rs_i() -> *mut u32 {
    I.as_mut_ptr()
}
#[no_mangle]
pub unsafe extern "C" fn rs_in() -> *mut f32 {
    IN.as_mut_ptr()
}
#[no_mangle]
pub unsafe extern "C" fn rs_upload() {
    gl_mesh(P.as_ptr(), P.len(), C.as_ptr(), C.len(), I.as_ptr(), I.len());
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
    for (i, v) in L[s].1.iter_mut().enumerate() {
        *v = i as u32;
    }
}
// 강: 앞에서부터 위치 3n, t n개, s n개를 받아 정점당 5개로 섞음
#[no_mangle]
pub unsafe extern "C" fn rs_rpack() {
    let n = R.len() / 5;
    let a = R.clone();
    for i in 0..n {
        R[i * 5..i * 5 + 3].copy_from_slice(&a[i * 3..i * 3 + 3]);
        R[i * 5 + 3] = a[3 * n + i];
        R[i * 5 + 4] = a[4 * n + i];
    }
}
static mut RAY: [f32; 6] = [0.0; 6];
#[no_mangle]
pub unsafe extern "C" fn rs_ray(x: f32, y: f32) -> *const f32 {
    let v = [x / IN[0], y / IN[5], -1.0];
    for k in 0..3 {
        let b = 16 + k * 4;
        RAY[k] = -(0..3).map(|r| IN[b + r] * IN[28 + r]).sum::<f32>();
        RAY[3 + k] = (0..3).map(|r| IN[b + r] * v[r]).sum::<f32>();
    }
    let l = (RAY[3] * RAY[3] + RAY[4] * RAY[4] + RAY[5] * RAY[5]).sqrt();
    for k in 3..6 {
        RAY[k] /= l;
    }
    RAY.as_ptr()
}
#[no_mangle]
pub unsafe extern "C" fn rs_cam(d: f32, th: f32, fov: f32, asp: f32, n: f32, f: f32, rx: f32, ry: f32) {
    let t = 1.0 / (fov.to_radians() * 0.5).tan();
    let (s, c) = th.sin_cos();
    let (sx, cx) = rx.sin_cos();
    let (sy, cy) = ry.sin_cos();
    IN = [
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
    ];
}
#[no_mangle]
pub unsafe extern "C" fn rs_draw(mask: u32) {
    let v = mul(&IN[0..16], &IN[16..32]);
    MVP = mul(&v, &IN[32..48]);
    gl_frame(MVP.as_ptr(), IN[32..].as_ptr(), I.len());
    for s in 0..5 {
        if mask >> s & 1 == 1 && !L[s].1.is_empty() {
            gl_line(s, L[s].1.len(), f32::from_bits(L[s].2), L[s].3);
        }
    }
}
