// measure-memory.js 전용: WASM export 호출마다 planet 메모리 증가를 기록하고 WebGL 객체를 센다
module.exports=function(c,WA){
  const H=c.__hpMeasure={mems:[],grow:[],planet:null},Inner=WA.Instance;
  H.stages=[];
  WA.Instance=function(m,i){let x;if(i&&i.env&&i.env.mark)i={env:{mark:n=>{if(x.hp_memstat)H.stages.push(['mark('+n+')',x.hp_memstat(0),x.hp_memstat(1)])}}};x=Inner(m,i).exports;const o={};if(x.memory)H.mems.push(x.memory);
    const planet=!!x.hp_run_terrain;if(planet)H.planet=x.memory;
    for(const[k,v]of Object.entries(x))o[k]=!planet||typeof v!=='function'?v:(...a)=>{const b=x.memory.buffer.byteLength,r=v(...a),e=x.memory.buffer.byteLength;if(x.hp_memstat&&/^hp_(grid_prep|world_plates|run_terrain|rg_split|tile_pack|mesh_buffers|climate_compute|maps|coast_run)$/.test(k))H.stages.push([k,x.hp_memstat(0),x.hp_memstat(1)]);if(e>b)H.grow.push([k,e-b,e]);return r};
    return{exports:o}};
  const live={Buffer:new Map(),Texture:new Map(),Program:new Map()};let id=0,bound={};
  const gl=new Proxy({},{get(_,k){
    let m=/^create(Buffer|Texture|Program)$/.exec(k);if(m)return()=>{const o={id:++id};live[m[1]].set(o,0);return o};
    m=/^delete(Buffer|Texture|Program)$/.exec(k);if(m)return o=>{live[m[1]].delete(o)};
    if(k==='bindBuffer')return(t,o)=>{bound[t]=o};
    if(k==='bufferData')return(t,d)=>{const o=bound[t];if(o)live.Buffer.set(o,d.byteLength||+d||0)};
    if(k==='getShaderParameter'||k==='getProgramParameter')return()=>true;
    if(/^[A-Z0-9_]+$/.test(k))return k;
    return()=>({})}});
  H.gpu=()=>{let n=0;for(const v of live.Buffer.values())n+=v;return`buffers ${live.Buffer.size} (${(n/1048576).toFixed(1)}MB) textures ${live.Texture.size} programs ${live.Program.size}`};
  const doc=c.document,mk=()=>{const s={style:{},width:300,height:150};const el=new Proxy(s,{get(t,k){if(k in t)return t[k];if(k==='getContext')return type=>type==='webgl2'?gl:doc.createElement2('canvas').getContext(type);return doc.createElement2('x')[k]},set(t,k,v){t[k]=v;return true}});return el};
  const orig=doc.createElement;doc.createElement2=orig;
  doc.createElement=tag=>tag==='canvas'?mk():orig(tag);
};
