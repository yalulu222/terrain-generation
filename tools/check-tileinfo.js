// 사용법: node tools/check-tileinfo.js [--update]
// 1) 타일 정보창 HTML(5개 화면)을 tools/tileinfo-baseline.txt 와 비교
// 2) getTileInfo() 반환값이 WASM 메모리를 참조하지 않는 독립 값인지 검사
const fs=require('fs'),path=require('path'),crypto=require('crypto');
const root=path.join(__dirname,'..'),base=path.join(__dirname,'tileinfo-baseline.txt'),update=process.argv.includes('--update');
process.argv=[process.argv[0],path.join(__dirname,'gen-node.js'),root];
const c=require('./gen-node.js');

// 버퍼를 통째로 소유하지 않는 typed array 는 WASM 메모리 뷰일 수 있음
function views(o,at,bad){
  if(!o||typeof o!=='object')return bad;
  if(Object.prototype.toString.call(o.buffer)==='[object ArrayBuffer]'){if(o.byteOffset||o.byteLength!==o.buffer.byteLength)bad.push(at);return bad}
  for(const k of Object.keys(o))views(o[k],at+'.'+k,bad);
  return bad;
}
const snap=o=>JSON.stringify(o,(k,v)=>ArrayBuffer.isView(v)?Array.from(v):v);

process.once('beforeExit',()=>{
  const els={},stub=c.document;
  c.document={getElementById:id=>els[id]||(els[id]=stub.createElement()),querySelector:()=>stub.createElement(),querySelectorAll:()=>[],createElement:()=>stub.createElement(),body:stub.createElement()};
  const ev=c.__ev,T=ev('LAST.T'),n=T.kind.length,set=new Set();
  for(let i=0;i<n;i+=97)set.add(i);
  const take=(f,m)=>{for(let i=0,k=0;i<n&&k<m;i++)if(f(i)){set.add(i);k++}};
  take(i=>T.lk[i],60);take(i=>T.tr[i],60);take(i=>T.vo&&T.vo[i],30);take(i=>T.dl&&T.dl[i],20);
  take(i=>T.bio&&T.bio[i]===0&&T.kind[i]>1,20);take(i=>T.kind[i]<2&&Math.abs(ev('LAST.v['+i+']')[1])>.93,30);

  const res={};
  for(const m of ['','viewTemp','viewWet','viewRain','viewCur']){
    ev("UI.view='"+(m?m.slice(4).toLowerCase():'terr')+"'");
    for(const i of set){ev('pick('+i+')');res[m+':'+i]=els.sel.innerHTML}
  }
  const got=crypto.createHash('md5').update(JSON.stringify(res)).digest('hex')+' panels '+Object.keys(res).length;

  const held=[],bad=[];
  for(const i of set){
    const info=ev('planetService.getTileInfo(planetService.getWorldId(),'+i+')');
    views(info,'tile '+i,bad);
    held.push([i,info,snap(info),snap(structuredClone(info))]);
  }
  const changed=held.filter(([,info,s,cl])=>snap(info)!==s||cl!==s).map(h=>h[0]);

  const w=ev('planetService.getWorldSnapshot(planetService.getWorldId())');views(w,'snapshot',bad);structuredClone(w);
  console.log('tileinfo',got);
  console.log('독립성 검사: 타일',held.length,'· 뷰 참조',bad.length,'· 값 변화',changed.length);
  if(bad.length||changed.length){console.error(bad.slice(0,5),changed.slice(0,5));process.exitCode=1}
  if(update)fs.writeFileSync(base,got+'\n');
  else if(fs.readFileSync(base,'utf8').trim()!==got){console.error('정보창이 기준과 다름');process.exitCode=1}
  else console.log('정보창 기준 일치');
});
