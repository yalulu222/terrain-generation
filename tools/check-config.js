// 설정을 바꾸고 재생성하지 않았을 때 조회 결과가 그대로인지, worldId 가 월드 데이터를 따라가는지 검사
const path=require('path'),root=path.join(__dirname,'..');
process.env.HP_HASH=process.env.HP_HASH||'#s=1&l=48';
process.argv=[process.argv[0],path.join(__dirname,'gen-node.js'),root];
const c=require('./gen-node.js');process.removeAllListeners('exit');
setTimeout(()=>{
  const q="JSON.stringify([0,7,99,500,1234].map(function(i){return planetService.getTileInfo(i)}))";
  const a=c.__ev(q);c.__ev("G.tmp+=8;G.wet*=1.5;G.sea=.75;seed+=1;level=96;DV.lapse+=2;DV.tundra+=3;DV.landMM+=200;__C[96]+=.05;__C[142]+=1");
  let ok=c.__ev(q)===a;
  // worldId: 같은 월드 데이터를 다시 그리면 유지, 새로 생성하면 바뀜. sea 전역은 없어야 함
  const id=()=>c.__ev('planetService.getWorldId()'),run=s=>{c.__ev(s+';buildNow()')};
  c.__ev("G.tmp-=8;G.wet/=1.5;G.sea=.7;seed-=1;level=48;DV.lapse-=2;DV.tundra-=3;DV.landMM-=200;__C[96]-=.05;__C[142]-=1");
  run('0');const i0=id();run('UI.relief=false');const i1=id();run('seed+=1');const i2=id();
  ok=ok&&i0>0&&i1===i0&&i2!==i0&&c.__ev('typeof sea+typeof DEPTHK')==='undefinedundefined';console.log(ok?'PASS config':'FAIL config');process.exit(ok?0:1)},500);
