// 사용법: node tools/test.js [quick|full|all|검사 이름]
// 인자 없음 = standard(hash, legends, tileinfo). full = standard + colors(1~2분). all = full + 나머지 전부(3분 안팎). 첫 실패에서 멈춤
// 빌드는 하지 않음. Rust 를 고쳤으면 먼저 node tools/build-wasm.js
const fs=require('fs'),path=require('path'),{spawnSync}=require('child_process');
const root=path.join(__dirname,'..');
const run=args=>{const r=spawnSync(process.execPath,args,{cwd:root,encoding:'utf8',maxBuffer:1<<26});return {ok:r.status===0,out:(r.stdout||'')+(r.stderr||'')}};
const check=name=>()=>run([path.join('tools','check-'+name+'.js')]);
const EXTRA=['config','contracts','mesh','pick-map','view','scenarios'];
const TESTS={
  hash(){   // gen-node 는 비교를 하지 않고 실패해도 0 으로 끝나므로 여기서 baseline.txt 와 대조
    const r=run([path.join('tools','gen-node.js'),'.']),have=r.out.split('\n').map(s=>s.trim());
    const want=fs.readFileSync(path.join(__dirname,'baseline.txt'),'utf8').split('\n').map(s=>s.trim()).filter(s=>s.startsWith('hash'));
    const bad=want.filter(l=>!have.includes(l));
    return {ok:r.ok&&want.length>0&&!bad.length,out:bad.length?'기준과 다름:\n'+bad.join('\n')+'\n--- 실제 출력 ---\n'+r.out:r.out}},
  legends:check('legends'),tileinfo:check('tileinfo'),colors:check('colors'),
  ...Object.fromEntries(EXTRA.map(n=>[n,check(n)]))
};
const STD=['hash','legends','tileinfo'],MODES={quick:['hash'],standard:STD,full:[...STD,'colors'],all:[...STD,'colors',...EXTRA]};
const arg=process.argv[2]||'standard',list=MODES[arg]||(TESTS[arg]&&[arg]);
if(!list){console.error('알 수 없는 인자: '+arg);process.exit(2)}
const t0=Date.now(),sec=t=>((Date.now()-t)/1000).toFixed(1)+'s';
for(const name of list){
  const t=Date.now(),r=TESTS[name]();
  console.log((r.ok?'[PASS] ':'[FAIL] ')+name+'  '+sec(t));
  if(!r.ok){console.log(r.out.trim().split('\n').slice(-30).join('\n'));console.log('\nFAIL · 다시 실행: node tools/test.js '+name);process.exit(1)}
}
console.log('PASS · '+sec(t0));
