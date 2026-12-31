// 배열 하나를 Rust 보관소의 전용 인스턴스에 옮기고 그 뷰를 돌려줌 (이후 할당이 없어 뷰가 끊기지 않음)
window.__hpOwn=function(a){if(Array.isArray(a))a=Float64Array.from(a);var m=window.__hpTileMod||(window.__hpTileMod=new WebAssembly.Module(Uint8Array.from(atob(window.__HP_WASM_B64.tile),function(c){return c.charCodeAt(0)}))),x=new WebAssembly.Instance(m,{}).exports,at=x.tile_alloc(a.byteLength),v=new a.constructor(x.memory.buffer,at,a.length);v.set(a);return v};
// [x,y,z] 묶음: 원본은 Rust 메모리 한 덩어리, 칸마다 그 3칸짜리 뷰
window.__hpOwnLists=function(off,val){var v=window.__hpOwn(Int32Array.from(val)),o=new Array(off.length-1),i;for(i=0;i<o.length;i++)o[i]=v.subarray(off[i],off[i+1]);return o};
// 객체 목록: 원본은 Rust 메모리의 JSON 바이트. 읽을 때마다 새로 만들고 JS에 보관하지 않음 (읽기 전용)
window.__hpRecords=function(a){if(!a)return a;var enc=new TextEncoder(),dec=new TextDecoder(),parts=a.map(function(q){return enc.encode(JSON.stringify(q===undefined?null:q))}),at=[0],i;for(i=0;i<parts.length;i++)at.push(at[i]+parts[i].length);var all=new Uint8Array(at[parts.length]);parts.forEach(function(b,k){all.set(b,at[k])});var own=window.__hpOwn(all),out=new Array(parts.length);
parts.forEach(function(_,k){Object.defineProperty(out,k,{enumerable:true,configurable:true,get:function(){return JSON.parse(dec.decode(own.subarray(at[k],at[k+1])))}})});return out};
window.__hpPts=function(v){if(!v.length||ArrayBuffer.isView(v[0]))return v;var f=new Float64Array(3*v.length),i;for(i=0;i<v.length;i++)f.set(v[i],3*i);return window.__hpOwn3(f,v.length)};
window.__hpOwn3=function(a,n){var v=window.__hpOwn(a),o=new Array(n),k;for(k=0;k<n;k++)o[k]=v.subarray(3*k,3*k+3);return o};
