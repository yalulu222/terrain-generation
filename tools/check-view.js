// ViewState 경계 검사: (1) 생성·색·메시 함수가 UI(화면 상태)를 읽지 않음 (2) presentWorld 가 PlanetService 밖에서 planet WASM 을 건드리지 않음
const path=require('path'),root=path.join(__dirname,'..');
process.env.HP_HASH=process.env.HP_HASH||'#s=1&l=48';process.env.HP_FRAMES='100000';
process.argv=[process.argv[0],path.join(__dirname,'gen-node.js'),root];
const c=require('./gen-node.js');process.removeAllListeners('exit');
const wait=ms=>new Promise(r=>setTimeout(r,ms));
const PURE='generateWorld terrain world bioMap meshBuffers buildMeshData fillColors computeLayer rampView colOf envCol riverTris riverRibbon riverRibbonRust txOn smoothView mapShadeOn'.split(' ');
setTimeout(async()=>{
  const ev=c.__ev,bad=PURE.filter(n=>/\bUI\.|__env\b/.test(ev(n+'.toString()')));
  let inPresent=0,inService=0;const direct={},viaService={};
  const hit=k=>{if(inPresent){const m=inService?viaService:direct;m[k]=(m[k]||0)+1}};
  const X=c.__hpRust,mem=X.memory;
  for(const k of Object.keys(X)){const f=X[k];if(typeof f==='function')X[k]=(...a)=>{hit(k);return f(...a)}}
  X.memory={get buffer(){hit('memory');return mem.buffer}};
  const br=ev('planetBridge');
  for(const k of Object.keys(br)){const f=br[k];br[k]=function(...a){inService++;try{return f.apply(this,a)}finally{inService--}}}
  c.__flag=v=>{inPresent=v};
  ev('(function(){var p=presentWorld;presentWorld=function(){__flag(1);try{return p.apply(this,arguments)}finally{__flag(0)}}})()');
  const views=ev('VB');
  for(const v of views){ev("UI.view='"+v+"';UI.showFlow=true;build()");await wait(100);while(ev('bq'))await wait(100);await wait(100)}
  console.log('presentWorld 직접 접근:',JSON.stringify(direct));
  console.log('presentWorld → PlanetService 경유:',JSON.stringify(viaService));
  if(bad.length)console.log('UI 를 읽는 계산 함수:',bad.join(' '));
  const ok=!bad.length&&!Object.keys(direct).length;console.log(ok?'PASS view':'FAIL view');process.exit(ok?0:1)},500);
