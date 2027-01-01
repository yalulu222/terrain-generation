try{(function(){var x=new WebAssembly.Instance(new WebAssembly.Module(Uint8Array.from(atob(window.__HP_WASM_B64.planet),function(c){return c.charCodeAt(0)})),{env:{mark:function(){}}}).exports;
window.__hpX=x;
window.__hpSyncC=function(c){var a=window.__hpX;new Float64Array(a.memory.buffer,a.hp_c_ptr(),a.hp_c_len()).set(c||__C)};
__C0=Array.from(new Float64Array(x.memory.buffer,x.hp_c_ptr(),x.hp_c_len()));__C=__C0.slice();for(var ci in CHG)__C[ci]=CHG[ci];
__M=JSON.parse(new TextDecoder().decode(new Uint8Array(x.memory.buffer,x.hp_m_ptr(),x.hp_m_len())));window.__hpSyncC();
__M.forEach(function(m,i){if(!m)delete __M[i]});
function put(parts){var n=0;parts.forEach(function(p){n+=p.length});var A=view(Int32Array,x.ints,n),o=0;parts.forEach(function(p){A.set(p,o);o+=p.length})}
function get(n,at){return Array.from(new Int32Array(x.memory.buffer,x.out_ints()+4*(at||0),n))}
function csr(nb){var off=[0],adj=[],i,k;for(i=0;i<nb.length;i++){for(k=0;k<nb[i].length;k++)adj.push(nb[i][k]);off.push(adj.length)}return[off,adj]}
function flat(f){var a=new Int32Array(f.length*3);for(var i=0;i<f.length;i++)a.set(f[i],i*3);return a}
function rings(nv,rs,tp,f,cls){var r=0,i,k;for(i=0;i<nv;i++)r=Math.max(r,rs[i]+tp[i].length);var n=2*nv+r+3*f.length+nv,A=view(Int32Array,x.ints,n);
for(i=0;i<nv;i++){A[i]=rs[i];A[nv+i]=tp[i].length;for(k=0;k<tp[i].length;k++)A[2*nv+rs[i]+k]=tp[i][k].id;A[2*nv+r+3*f.length+i]=cls(i)}for(i=0;i<f.length;i++)A.set(f[i],2*nv+r+3*i);return r}
window.__hpRing=function(col,nv,rs,tp,f,cls,shore){var r=rings(nv,rs,tp,f,cls),i,K=[];for(i=1908;i<=1916;i++)K.push(__C[i]);var D=view(Float64Array,x.pos,3*nv+9);for(i=0;i<3*nv;i++)D[i]=col[i];D.set(K,3*nv);
x.smooth_ring(nv,r,f.length,shore?1:0);var o=new Float64Array(x.memory.buffer,x.out_pos(),3*r);for(i=0;i<3*r;i++)col[3*nv+i]=o[i]};
function view(T,alloc,n){var p=alloc(n);return new T(x.memory.buffer,p,n)}
})()}catch(e){console.warn(e)}
