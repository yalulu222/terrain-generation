// 단계별 메모리 측정. 사용법: [HP_HASH='#s=1&l=192'] node tools/measure-memory.js [재생성횟수]
// Rust 힙 단계값은 `cargo build ... --features memstat` 로 만든 planet WASM 을 넣었을 때만 나온다
// GPU 는 가짜 WebGL 로 버퍼·텍스처·프로그램의 개수와 바이트를 센 값이며 실제 드라이버 메모리는 아님
const path=require('path'),MB=n=>(n/1048576).toFixed(1);
const regen=+process.argv[2]||0;
process.env.HP_FRAMES='100000';process.env.HP_HOOK=path.join(__dirname,'measure-hook.js');
process.argv=[process.argv[0],path.join(__dirname,'gen-node.js'),path.join(__dirname,'..')];
const c=require('./gen-node.js');process.removeAllListeners('exit');
const H=c.__hpMeasure;
setTimeout(async()=>{
  const report=tag=>{const m=process.memoryUsage();console.log(tag,'| wasm',H.mems.map(x=>x.buffer.byteLength).reduce((a,b)=>a+b,0)/1048576|0,'MB | planet',MB(H.planet.buffer.byteLength),'| instances(누적)',H.mems.length,'| JS arrayBuffers',MB(m.arrayBuffers),'| GPU',H.gpu())};
  console.log('planet 메모리 증가 단계(첫 생성):');for(const g of H.grow)console.log('  +'+MB(g[1])+'MB  '+g[0]+'  -> '+MB(g[2]));
  if(H.stages.length){console.log('Rust 힙(직전 지점 이후 최고치 / 지점의 살아 있는 양):');for(const s of H.stages)console.log('  '+s[0]+'  peak '+MB(s[2])+'MB  live '+MB(s[1])+'MB')}
  report('생성 1회');
  for(let i=1;i<=regen;i++){c.__ev('seed='+(100+i)+';build()');await new Promise(r=>setTimeout(r,300));while(c.__ev('bq'))await new Promise(r=>setTimeout(r,100));await new Promise(r=>setTimeout(r,300));report('재생성 '+i)}
  process.exit(0)},500);
