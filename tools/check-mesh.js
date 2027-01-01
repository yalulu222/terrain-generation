// 여러 화면 상태의 장면 geometry(위치·색·가중치·선·강)를 tools/mesh-baseline.json 과 비교. 사용법: node tools/check-mesh.js [--update]
const path=require('path'),fs=require('fs'),crypto=require('crypto'),base=path.join(__dirname,'mesh-baseline.json');
process.env.HP_HASH=process.env.HP_HASH||'#s=1&l=48';process.env.HP_FRAMES='100000';
const update=process.argv.includes('--update');
process.argv=[process.argv[0],path.join(__dirname,'gen-node.js'),path.join(__dirname,'..')];
const c=require('./gen-node.js');process.removeAllListeners('exit');
const states={base:'',flow:'UI.showFlow=true',flat:'UI.relief=false',temp:"UI.view='temp'",bio:"UI.view='bio';UI.showFlow=true",crust:"UI.view='crust'",plate:"UI.view='plate';UI.showPent=true",wind:"UI.view='wind'",noriver:'UI.showRiv=false'};
const dump=`(function(){var out=[];function add(a){if(a)out.push(a.constructor.name+a.length,new Uint8Array(a.buffer,a.byteOffset,a.byteLength))}
  globe.children.forEach(function(o){var g=o.geometry;if(!g)return;out.push(o.type,String(o.visible),o.material.opacity);Object.keys(g.attributes).sort().forEach(function(k){out.push(k);add(g.attributes[k].array)});if(g.index)add(g.index.array);var r=o.userData.rs;if(r){add(r.p);add(r.i);add(r.t);add(r.s)}});
  out.push([LAST.carve,LAST.pe,LAST.nt,hasVec].join(),JSON.stringify(LAST.tp.slice(0,50)));return out})()`;
const wait=ms=>new Promise(r=>setTimeout(r,ms));
setTimeout(async()=>{
  const got={};
  for(const[k,s]of Object.entries(states)){
    c.__ev("UI.view='terr';UI.showPent=UI.showFlow=false;UI.relief=UI.showRiv=true;"+s+';build()');
    await wait(100);while(c.__ev('bq'))await wait(100);await wait(100);
    const h=crypto.createHash('sha256');for(const p of c.__ev(dump))h.update(typeof p!=='object'?p+'|':Buffer.from(p.buffer,p.byteOffset,p.byteLength));got[k]=h.digest('hex').slice(0,16);if(process.env.V)console.log(k)}
  if(update){fs.writeFileSync(base,JSON.stringify(got,null,1)+'\n');console.log('저장',JSON.stringify(got));process.exit(0)}
  const want=JSON.parse(fs.readFileSync(base,'utf8')),bad=Object.keys(want).filter(k=>want[k]!==got[k]);
  console.log(bad.length?'FAIL '+bad.join(' '):'PASS mesh');process.exit(bad.length?1:0)},500);
