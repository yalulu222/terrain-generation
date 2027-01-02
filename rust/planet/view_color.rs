// 타일 색 선택과 꼭짓점 색 버퍼. mode: 0 받은 색, 1 조산대, 2 지각, 3 판, 4 판 종류
fn hex(h: u32) -> [f64; 3] {
    [(h >> 16 & 255) as f64 / 255.0, (h >> 8 & 255) as f64 / 255.0, (h & 255) as f64 / 255.0]
}
// THREE r128 Color.setHSL 과 같은 식
fn hsl(h: f64, s: f64, l: f64) -> [f64; 3] {
    let h = h.rem_euclid(1.0);
    let p = if l <= 0.5 { l * (1.0 + s) } else { l + s - l * s };
    let q = 2.0 * l - p;
    let f = |mut t: f64| {
        if t < 0.0 {
            t += 1.0
        }
        if t > 1.0 {
            t -= 1.0
        }
        if t < 1.0 / 6.0 {
            q + (p - q) * 6.0 * t
        } else if t < 0.5 {
            p
        } else if t < 2.0 / 3.0 {
            q + (p - q) * 6.0 * (2.0 / 3.0 - t)
        } else {
            q
        }
    };
    [f(h + 1.0 / 3.0), f(h), f(h - 1.0 / 3.0)]
}
/// info: 타일당 [판, 조산, 종류, 봉합선, 지각세포, 대륙판, 오각형]. out: (n + 둘레 꼭짓점 수) * 3
#[no_mangle]
pub unsafe extern "C" fn hp_vert_colors(
    info: *const f64,
    rgb: *const f64,
    rs: *const f64,
    n: usize,
    mode: u32,
    pent: u32,
    out: *mut f64,
) {
    let (info, rgb, rs) = (
        core::slice::from_raw_parts(info, 7 * n),
        core::slice::from_raw_parts(rgb, 3 * n),
        core::slice::from_raw_parts(rs, n + 1),
    );
    let out = core::slice::from_raw_parts_mut(out, 3 * (n + rs[n] as usize));
    for i in 0..n {
        let t = &info[7 * i..7 * i + 7];
        let c = match mode {
            1 => {
                if t[1] > 0.008 {
                    let (a, b, k) = (hex(0xffe08a), hex(0xd9381e), (t[1] / 0.09).min(1.0));
                    [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k, a[2] + (b[2] - a[2]) * k]
                } else {
                    hex(if t[2] < 2.0 { 0x1f3f57 } else { 0x77776f })
                }
            }
            2 => {
                if t[3] != 0.0 {
                    hex(0xffe28a)
                } else if t[4] >= 0.0 {
                    hsl((t[0] * 0.618 + 0.05) % 1.0, 0.62, 0.34 + 0.26 * (((t[4] + 1.0) * 0.7548776662) % 1.0))
                } else {
                    hex(0x245b83)
                }
            }
            _ if pent != 0 && t[6] != 0.0 => hex(pent),
            3 => hsl((t[0] * 0.618) % 1.0, 0.55, 0.55),
            4 => hex(if t[5] != 0.0 { 0xd6a84b } else { 0x287fb8 }),
            _ => [rgb[3 * i], rgb[3 * i + 1], rgb[3 * i + 2]],
        };
        let c = c.map(|v| (v * 255.0 + 0.5).floor());
        out[3 * i..3 * i + 3].copy_from_slice(&c);
        for k in rs[i] as usize..rs[i + 1] as usize {
            out[3 * (n + k)..3 * (n + k) + 3].copy_from_slice(&c);
        }
    }
}
