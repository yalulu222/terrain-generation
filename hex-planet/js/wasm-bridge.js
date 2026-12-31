try{(function(){var x=new WebAssembly.Instance(new WebAssembly.Module(Uint8Array.from(atob(window.__HP_WASM_B64.planet),function(c){return c.charCodeAt(0)})),{env:{mark:function(){}}}).exports;
window.__hpX=x;
window.__hpSyncC=function(){var a=window.__hpX;new Float64Array(a.memory.buffer,a.hp_c_ptr(),a.hp_c_len()).set(__C)};
__C0=Array.from(new Float64Array(x.memory.buffer,x.hp_c_ptr(),x.hp_c_len()));__C=__C0.slice();for(var ci in CHG)__C[ci]=CHG[ci];
__M=JSON.parse(new TextDecoder().decode(new Uint8Array(x.memory.buffer,x.hp_m_ptr(),x.hp_m_len())));window.__hpSyncC();
__M.forEach(function(m,i){if(!m)delete __M[i]});
function put(parts){var n=0;parts.forEach(function(p){n+=p.length});var A=view(Int32Array,x.ints,n),o=0;parts.forEach(function(p){A.set(p,o);o+=p.length})}
function get(n,at){return Array.from(new Int32Array(x.memory.buffer,x.out_ints()+4*(at||0),n))}
function csr(nb){var off=[0],adj=[],i,k;for(i=0;i<nb.length;i++){for(k=0;k<nb[i].length;k++)adj.push(nb[i][k]);off.push(adj.length)}return[off,adj]}
function flat(f){var a=new Int32Array(f.length*3);for(var i=0;i<f.length;i++)a.set(f[i],i*3);return a}
window.__hpTileGraph=function(n,f){put([flat(f)]);x.tile_graph(n,f.length);var off=get(n+1),adj=get(off[n],n+1),nb=new Array(n);for(var i=0;i<n;i++)nb[i]=adj.slice(off[i],off[i+1]);return nb};
window.__hpCornerGraph=function(f,n){var K=f.length;put([flat(f)]);x.corner_graph(n,K);var a=get(3*K),cn=new Array(K);for(var k=0;k<K;k++)cn[k]=a.slice(3*k,3*k+3).filter(function(v){return v>=0});return cn};
window.__hpLand=function(nb,kind){var g=csr(nb);put([g[0],g[1],kind]);x.land_comps(nb.length,g[1].length);var o=get(x.out_len()),m=o[0],res=[],p=1,i;for(i=1+m;i<o.length;i++){res.push(o.slice(p,p+o[i]));p+=o[i]}return res};
window.__hpBasins=function(nb,kind,H){var g=csr(nb),n=nb.length;put([g[0],g[1],kind]);x.sea_basins(n,g[1].length,H);return{sr:get(n),d:get(n,n),sizes:get(x.out_len()-2*n,2*n)}};
function rings(nv,rs,tp,f,cls){var r=0,i,k;for(i=0;i<nv;i++)r=Math.max(r,rs[i]+tp[i].length);var n=2*nv+r+3*f.length+nv,A=view(Int32Array,x.ints,n);
for(i=0;i<nv;i++){A[i]=rs[i];A[nv+i]=tp[i].length;for(k=0;k<tp[i].length;k++)A[2*nv+rs[i]+k]=tp[i][k].id;A[2*nv+r+3*f.length+i]=cls(i)}for(i=0;i<f.length;i++)A.set(f[i],2*nv+r+3*i);return r}
window.__hpRing=function(col,nv,rs,tp,f,cls,shore){var r=rings(nv,rs,tp,f,cls),i,K=[];for(i=1908;i<=1916;i++)K.push(__C[i]);var D=view(Float64Array,x.pos,3*nv+9);for(i=0;i<3*nv;i++)D[i]=col[i];D.set(K,3*nv);
x.smooth_ring(nv,r,f.length,shore?1:0);var o=new Float64Array(x.memory.buffer,x.out_pos(),3*r);for(i=0;i<3*r;i++)col[3*nv+i]=o[i]};
window.__hpNorm=function(na,nv,rs,tp,f,wet,pos){var r=rings(nv,rs,tp,f,function(i){return wet(i)?0:1}),L=3*(nv+r),i,D=view(Float64Array,x.pos,2*L+6);
for(i=0;i<L;i++){D[i]=na[i];D[L+i]=pos[i]}for(i=0;i<6;i++)D[2*L+i]=__C[1917+i];x.smooth_norm(nv,r,f.length);var o=new Float64Array(x.memory.buffer,x.out_pos(),L);for(i=0;i<L;i++)na[i]=o[i]};
function view(T,alloc,n){var p=alloc(n);return new T(x.memory.buffer,p,n)}
})()}catch(e){console.warn(e)}
