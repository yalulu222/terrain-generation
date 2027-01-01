// 비기본 설정의 생성 해시를 tools/scenario-baseline.json 과 비교. 사용법: node tools/check-scenarios.js [--all] [--update]
// --all 은 192단계(1분 이상, 메모리 2GB 안팎)도 포함
const fs=require('fs'),path=require('path'),{spawnSync}=require('child_process');
const root=path.join(__dirname,'..'),base=path.join(__dirname,'scenario-baseline.json');
const S={
  s1:'#s=1',
  small:'#s=777&l=48&sea=0.62&np=19&tmp=6&wet=1.6&cm=2&cc=300',
  super:'#s=42&l=64&cm=0&cn=5&cx=90&eq=0.8&sea=0.8&tmp=-6',
  dv:'#s=5&l=48&dv='+encodeURIComponent('{"landMM":900,"oro":0.5}'),
  max:'#s=1&l=192',
};
const names=Object.keys(S).filter(n=>n!=='max'||process.argv.includes('--all'));
const want=fs.existsSync(base)?JSON.parse(fs.readFileSync(base,'utf8')):{},got={};let bad=0;
for(const n of names){
  const r=spawnSync(process.execPath,['tools/gen-node.js','.'],{cwd:root,encoding:'utf8',maxBuffer:1<<26,env:{...process.env,HP_HASH:S[n]}});
  got[n]=(r.stdout||'').split('\n').filter(l=>l.startsWith('hash'));
  const ok=got[n].length===6&&(process.argv.includes('--update')||JSON.stringify(got[n])===JSON.stringify(want[n]));
  if(!ok)bad++;console.log((ok?'[PASS] ':'[FAIL] ')+n);
}
if(process.argv.includes('--update')&&!bad)fs.writeFileSync(base,JSON.stringify({...want,...got},null,1)+'\n');
process.exit(bad?1:0);
