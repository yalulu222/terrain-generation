// 사용법: node tools/gen-node.js <프로젝트 폴더>  (렌더 없이 생성만 실행, 시간과 결과 해시 출력)
const fs=require('fs'),vm=require('vm'),dir=process.argv[2];
const stub=()=>{const s={};const f=function(){};const p=new Proxy(f,{get(_,k){if(k===Symbol.toPrimitive)return()=>0;if(k==='then'||k===Symbol.iterator)return undefined;if(k==='length')return 0;return k in s?s[k]:(s[k]=stub())},set(_,k,v){s[k]=v;return true},apply:()=>stub(),construct:()=>stub()});return p};
const T={};const WA={...{Module:WebAssembly.Module},Instance:function(m,i){const x=new WebAssembly.Instance(m,i).exports,o={};for(const[k,v]of Object.entries(x))o[k]=typeof v!=='function'?v:(...a)=>{const t=performance.now(),r=v(...a);T[k]=(T[k]||0)+performance.now()-t;return r};return{exports:o}}};
let raf=0;const c={URLSearchParams,URL,console,performance,TextDecoder,TextEncoder,atob,btoa,WebAssembly:WA,document:stub(),localStorage:{getItem:()=>null,setItem(){}},location:{href:'http://x/',hash:process.env.HP_HASH||'',search:''},history:stub(),navigator:{userAgent:'n'},setTimeout:(f)=>setImmediate(()=>f()),setInterval:()=>0,clearTimeout(){},requestAnimationFrame:(f)=>{if(raf++<(+process.env.HP_FRAMES||200))setImmediate(()=>f(performance.now()))},cancelAnimationFrame(){},addEventListener(){},matchMedia:()=>stub(),innerWidth:1000,innerHeight:800,devicePixelRatio:1,getComputedStyle:()=>stub(),Image:function(){return stub()},ResizeObserver:function(){return stub()}};
c.window=c.self=c;vm.createContext(c);
vm.runInContext("(function(){var s=12345;Math.random=function(){return(s=(s*16807)%2147483647)/2147483647}})()",c);
if(process.env.HP_HOOK)require(require('path').resolve(process.env.HP_HOOK))(c,WA);
const html=fs.readFileSync(dir+'/index.html','utf8');
const src=[...html.matchAll(/<script[^>]*src="([^"?]+)/g)].map(m=>m[1]).filter(s=>!/ui\//.test(s));
const parts=JSON.parse(fs.readFileSync(dir+'/js/app.js','utf8').match(/parts=(\[[^\]]+\])/)[1]);
const t0=performance.now();let cur;
try{for(const s of src){cur=s;const code=s==='js/app.js'?parts.map(n=>fs.readFileSync(`${dir}/js/app/${n}.js`,'utf8')).join('').replace('var W=generateWorld(cfg);','var W=generateWorld(cfg);window.__T=W.T;window.__ev=function(c){return eval(c)};window.__rl=function(T,i){return riverText(T,i,readRiver(T,i))};'):fs.readFileSync(dir+'/'+s,'utf8');vm.runInContext(code,c,{filename:s})}}catch(e){console.log('stop at',cur,String(e.stack).slice(0,600))}
process.on('exit',()=>{
console.log('total',(performance.now()-t0).toFixed(0),'ms; wasm',Object.values(T).reduce((a,b)=>a+b,0).toFixed(0));
const S=c.__hpStat;console.log(S?'hash '+require('crypto').createHash('md5').update(Buffer.from(S.ht.buffer,S.ht.byteOffset,S.ht.byteLength)).update(Buffer.from(S.st.buffer,S.st.byteOffset,S.st.byteLength)).update(Buffer.from(S.ob.buffer,S.ob.byteOffset,S.ob.byteLength)).update(String(S.sea)).digest('hex'):'생성 실패');
console.log(Object.entries(T).sort((a,b)=>b[1]-a[1]).slice(0,8).map(([k,v])=>k+' '+v.toFixed(0)).join('\n'));const t=c.__T,h=x=>require('crypto').createHash('md5').update(x).digest('hex');
const J=o=>JSON.stringify(o,(k,v)=>k==='v'||k==='topo_'?undefined:ArrayBuffer.isView(v)?Array.from(v):v);
if(t){console.log('hash-bio',h(J(Array.from(t.bio))));console.log('hash-river',h(J([t.rch,Array.from({length:t.ht.length},(_,i)=>c.__rl(t,i))])),'stems',t.rch.length);
const g=c.__rsGeo,y=a=>Buffer.from(a.buffer,a.byteOffset,a.byteLength);
console.log('hash-mesh',g?h(Buffer.concat([y(g.p),y(g.c),y(g.n),y(g.i)])):'없음');console.log('hash-coast',h(Buffer.concat([t.cd,t.ca,t.fp].map(a=>Buffer.from(a.buffer,a.byteOffset,a.byteLength)))));}
});
process.on('exit',()=>{const L=c.__rsL;if(L)console.log('hash-line',require('crypto').createHash('md5').update(L.map(l=>Array.from(l.userData.rs.i).join()).join('|')).digest('hex'))});
module.exports=c;
