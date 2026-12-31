// 화면 계산: 지도 투영 표, 타일 집기, 선택 표시 메시
static mut B:[f64;256]=[0.0;256];
static mut T:[f32;2049]=[0.0;2049];
#[no_mangle] pub unsafe extern "C" fn buf()->*mut f64{std::ptr::addr_of_mut!(B) as *mut f64}
#[no_mangle] pub unsafe extern "C" fn th_table()->*const f32{
 use std::f64::consts::{FRAC_PI_2 as H,PI};
 let t=&mut *std::ptr::addr_of_mut!(T);
 for j in 0..=2048{let k=PI*(-H+j as f64/2048.0*PI).sin();let(mut lo,mut hi)=(-H,H);
  for _ in 0..30{let m=(lo+hi)/2.0;if 2.0*m+(2.0*m).sin()<k{lo=m}else{hi=m}}
  t[j]=((lo+hi)/2.0) as f32;}
 t.as_ptr()}
type V=[f64;3];
fn sub(a:V,b:V)->V{[a[0]-b[0],a[1]-b[1],a[2]-b[2]]}
fn dot(a:V,b:V)->f64{a[0]*b[0]+a[1]*b[1]+a[2]*b[2]}
fn cross(a:V,b:V)->V{[a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0]]}
// buf: 원점, 방향, 타일 중심, 둘레 점 m개. best 보다 가까운 교차 거리를 돌려준다
#[no_mangle] pub unsafe extern "C" fn ray_fan(m:usize,eps:f64,mut best:f64)->f64{
 let b=&*std::ptr::addr_of!(B);let p=|i:usize|->V{[b[3*i],b[3*i+1],b[3*i+2]]};
 let(o,d,a)=(p(0),p(1),p(2));
 for k in 0..m{
  let(e1,e2)=(sub(p(3+k),a),sub(p(3+(k+1)%m),a));
  let pv=cross(d,e2);let det=dot(e1,pv);if det.abs()<eps{continue}
  let iv=1.0/det;let tv=sub(o,a);let u=dot(tv,pv)*iv;if u<0.0||u>1.0{continue}
  let q=cross(tv,e1);let w=dot(d,q)*iv;if w<0.0||u+w>1.0{continue}
  let t=dot(e2,q)*iv;if t>0.0&&t<best{best=t}}
 best}
// buf: 중심, 둘레 점 m개 -> buf[128..] 에 부채꼴 삼각형
#[no_mangle] pub unsafe extern "C" fn sel_fan(m:usize){
 let b=&mut *std::ptr::addr_of_mut!(B);
 for k in 0..m{for(j,s) in [0,1+k,1+(k+1)%m].iter().enumerate(){for c in 0..3{b[128+9*k+3*j+c]=b[3*s+c];}}}}
