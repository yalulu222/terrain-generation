// ViewState 경계 검사: (1) 생성·색·메시 함수가 UI(화면 상태)를 읽지 않음 (2) present 가 PlanetService·planet WASM 을 부르지 않고 LAST·WC·CT·__C 없이 동작
const path=require('path'),root=path.join(__dirname,'..');
process.env.HP_HASH=process.env.HP_HASH||'#s=1&l=48';process.env.HP_FRAMES='100000';
process.argv=[process.argv[0],path.join(__dirname,'gen-node.js'),root];
const c=require('./gen-node.js');process.removeAllListeners('exit');
const wait=ms=>new Promise(r=>setTimeout(r,ms));
const PURE='generate generateWorld terrain world bioMap meshBuffers buildMeshData fillColors computeLayer rampView colOf envCol riverTris riverRibbon riverRibbonRust txOn smoothView mapShadeOn'.split(' ');
setTimeout(async()=>{
  const ev=c.__ev,bad=PURE.filter(n=>/\bUI\.|__env\b/.test(ev(n+'.toString()')));
  let inPresent=0,done=0,builds=0;const direct={},service={};
  const hit=(k,m=direct)=>{if(inPresent)m[k]=(m[k]||0)+1};
  const X=c.__hpRust,mem=X.memory;
  for(const k of Object.keys(X)){const f=X[k];if(typeof f==='function')X[k]=(...a)=>{hit(k);return f(...a)}}
  X.memory={get buffer(){hit('memory');return mem.buffer}};
  const br=ev('planetBridge');
  for(const k of Object.keys(br)){const f=br[k];br[k]=function(...a){hit(k,service);return f.apply(this,a)}}
  c.__flag=v=>{inPresent=v};c.__done=()=>done++;
  ev('(function(){var p=present;present=function(){var k=[LAST,__C,WC,CT];LAST=__C=WC=CT=null;__flag(1);try{p.apply(this,arguments);__done()}finally{__flag(0);LAST=k[0];__C=k[1];WC=k[2];CT=k[3]}}})()');
  const views=ev('VB');
  const states=[...views.map(v=>[v,null]),...ev('Object.keys(ENV)').map(e=>['bio',e])];
  for(const[v,e]of states){ev("UI.view='"+v+"';UI.env="+JSON.stringify(e)+";UI.showFlow=true;build()");builds++;await wait(100);while(ev('bq'))await wait(100);await wait(100)}
  console.log('present 직접 접근:',JSON.stringify(direct));
  console.log('present 의 PlanetService 호출:',JSON.stringify(service));
  console.log('present 완료:',done+'/'+builds);
  if(bad.length)console.log('UI 를 읽는 계산 함수:',bad.join(' '));
  const ok=!bad.length&&!Object.keys(direct).length&&!Object.keys(service).length&&done===builds;console.log(ok?'PASS view':'FAIL view');process.exit(ok?0:1)},500);
