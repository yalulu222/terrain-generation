// 데이터 계약 6종이 순수 데이터인지, 생성·메시 경로가 전역 WC·__C 없이 같은 결과를 내는지 검사
const path=require('path'),assert=require('assert'),root=path.join(__dirname,'..');
process.env.HP_HASH=process.env.HP_HASH||'#s=1&l=48';
process.argv=[process.argv[0],path.join(__dirname,'gen-node.js'),root];
const c=require('./gen-node.js');process.removeAllListeners('exit');

// 함수, getter, 클래스 객체, 버퍼 일부만 보는 뷰가 있으면 위치를 모은다
function impure(x,at,bad){
  if(typeof x==='function'){bad.push(at+' 함수');return bad}
  if(!x||typeof x!=='object')return bad;
  const kind=Object.prototype.toString.call(x).slice(8,-1);
  if(x.buffer){if(x.byteOffset||x.byteLength!==x.buffer.byteLength)bad.push(at+' 부분 뷰');return bad}
  if(kind!=='Object'&&kind!=='Array'){bad.push(at+' '+kind);return bad}
  if(kind==='Object'){const p=Object.getPrototypeOf(x);if(p&&Object.getPrototypeOf(p))bad.push(at+' 클래스 객체')}
  for(const k of Object.keys(x)){const d=Object.getOwnPropertyDescriptor(x,k);if(d.get||d.set)bad.push(at+'.'+k+' getter');else impure(d.value,at+'.'+k,bad)}
  return bad;
}
const run=`(function(){
  var cfg=LAST.config,vs=makeViewState(),id=LAST.worldId,views=VB.slice();
  function reset(){CT=null;CK='';PC=null;GCH=null;BASE_TOPO_CACHE=null;PLATES=null;PlateStageCache={seed:null}}
  function build(W){return views.map(function(k){UI.view=k;var s=makeViewState();return buildMeshData(cfg,W,s).buffers})}
  var snapshot=planetService.getWorldSnapshot(id),layer=planetService.getLayer(id,vs),info=planetService.getTileInfo(id,1234);
  UI.view='heat';var heat=planetService.getLayer(id,makeViewState());UI.view=vs.view;
  reset();var A=generateWorld(cfg),a=build(A),ha=[A.T.ht,A.T.st,A.T.ob,A.T.bio].map(function(x){return Array.from(x).join()});
  var keepWC=WC,keepC=__C,B,b,err=null;WC=null;__C=null;
  try{reset();B=generateWorld(cfg);b=build(B)}catch(e){err=String(e.stack)}finally{WC=keepWC;__C=keepC}
  var hb=B&&[B.T.ht,B.T.st,B.T.ob,B.T.bio].map(function(x){return Array.from(x).join()});
  var fp=Object.assign({},cfg,{fingerprint:true});reset();var F=generateWorld(fp);
  var hsl=[];for(var p=0;p<200;p++){[[(p*.618)%1,.55,.55],[(p*.618+.05)%1,.62,.34+.26*(((p+1)*.7548776662)%1)]].forEach(function(q){
    var t=new THREE.Color().setHSL(q[0],q[1],q[2]),m=hslRgb(q[0],q[1],q[2]);if(t.r!==m[0]||t.g!==m[1]||t.b!==m[2])hsl.push(p)})}
  // 조회(타일 고르기·지도·분포)도 전역 __C 없이 같은 결과
  function query(){var i=planetService.getWorldId(),T=LAST.T,out=[];T.kd=null;window.__hpRust.pickV=null;
    for(var k=0;k<200;k++){var y=1-2*(k+.5)/200,r=Math.sqrt(1-y*y),g=k*2.399963,d=[Math.cos(g)*r,y,Math.sin(g)*r];out.push(planetService.pickTile(i,d.map(function(x){return 2.5*x}),d.map(function(x){return -x})))}
    out.push(Array.from(planetService.renderMap(i,{width:256,height:128,equirect:true,shade:true,view:vs})).join());
    for(var n=0;n<T.kind.length;n+=37)out.push(JSON.stringify(planetService.getTileInfo(i,n)));out.push(JSON.stringify(planetService.getLandStats(i)));
    ['hh','hm','st','wd','cu','ss','hu','rn','bt','bm'].forEach(function(key){out.push(JSON.stringify(planetService.getDensity(i,key,{}),function(n,v){return ArrayBuffer.isView(v)?Array.from(v):v}))});return out}
  UI.view='terr';vs=makeViewState();reset();var g=generate(cfg,vs);present(g.snapshot,g.mesh,g.layer,vs);
  var qa=query(),qb=null;WC=null;__C=null;try{qb=query()}catch(e){err=err||String(e.stack)}finally{WC=keepWC;__C=keepC}
  return {qa:qa,qb:qb,contracts:{WorldConfig:cfg,ViewState:vs,WorldSnapshot:snapshot,LayerData:layer,LayerDataHeat:heat,TileInfo:info,MeshBuffers:a},
    err:err,ha:ha,hb:hb,a:a,b:b,fp:F.T.fpText,hsl:hsl.length}})()`;
setTimeout(()=>{
  const r=c.__ev(run);let ok=true;
  const fail=m=>{console.log(m);ok=false};
  for(const[name,o]of Object.entries(r.contracts)){
    const bad=impure(o,name,[]);if(bad.length)fail(bad.slice(0,5).join('\n'));
    try{assert.deepStrictEqual(structuredClone(o),structuredClone(structuredClone(o)))}catch(e){fail(name+' 복제 실패: '+e.message.slice(0,200))}
  }
  if(r.err)fail('전역 없이 생성 실패: '+r.err.slice(0,600));
  else{
    try{assert.deepStrictEqual(r.hb,r.ha)}catch(e){fail('전역 없이 만든 지형이 다름')}
    const bytes=m=>JSON.stringify(m,(k,v)=>ArrayBuffer.isView(v)?require('crypto').createHash('md5').update(Buffer.from(v.buffer,v.byteOffset,v.byteLength)).digest('hex'):v);
    r.a.forEach((m,i)=>{if(bytes(m)!==bytes(r.b[i]))fail('전역 없이 만든 메시가 다름: 화면 '+i)});
  }
  try{assert.deepStrictEqual(r.qb,r.qa)}catch(e){fail('전역 __C 없이 조회 결과가 다름')}
  if(!/^seed=/.test(r.fp||''))fail('fingerprint 문자열 없음');
  if(r.hsl)fail('hslRgb 가 THREE.Color 와 다름: '+r.hsl);
  console.log(ok?'PASS contracts':'FAIL contracts');process.exit(ok?0:1)},500);
