// 사용법: node tools/check-colors.js [--update] [--dir 프로젝트] [--dump 폴더]
// 화면별 색 배열(WASM 출력 원본, GPU 업로드 직전)을 tools/color-baseline.json 과 바이트 단위로 비교
const fs=require('fs'),path=require('path'),crypto=require('crypto'),{execFileSync}=require('child_process');
const argv=process.argv.slice(2),opt=k=>{const i=argv.indexOf(k);return i<0?null:argv[i+1]};
const root=path.resolve(opt('--dir')||path.join(__dirname,'..')),dump=opt('--dump'),child=opt('--child');
const base=path.join(__dirname,'color-baseline.json');
const VIEWS={temp:'기온',wet:'수증기',rain:'강수',cur:'해류'};

if(!child){
  const states={};
  for(const v of [...Object.keys(VIEWS),'chain','norivers']){
    const out=execFileSync(process.execPath,[__filename,'--child',v,'--dir',root,...(dump?['--dump',path.resolve(dump)]:[])],{encoding:'utf8',maxBuffer:1<<26});
    const r=JSON.parse(out.split('\n').find(l=>l.startsWith('@@')).slice(2));
    for(const[k,s]of Object.entries(r.states)){
      // 기본 생성 상태는 4번 반복해서 뽑으므로 서로 같아야 함
      if(states[k]&&JSON.stringify(states[k])!==JSON.stringify(s))throw new Error('실행마다 결과가 다름: '+k);
      states[k]=s;
    }
    states.world=states.world||r.world;
    if(JSON.stringify(states.world)!==JSON.stringify(r.world))throw new Error('월드 상태가 다름: '+v);
  }
  const {world,...rest}=states;
  console.log(Object.entries(rest).map(([k,s])=>k.padEnd(14)+s.path.padEnd(16)+s.gpu.length+' '+s.gpu.sha256.slice(0,12)).join('\n'));
  if(argv.includes('--update')){
    fs.writeFileSync(base,JSON.stringify({capturedAt:new Date().toISOString(),
      extraction:{raw:'색 계산 WASM 함수가 반환한 직후 복사 (build: planet hp_vert_colors, recolor: extra paint)',
        gpu:'setView/buildNow 가 끝난 직후 window.__rsGeo.c (테두리 혼합까지 적용, 렌더러 업로드 원본)'},
      world,states:rest},null,1)+'\n');
    console.log('기준 저장:',path.relative(process.cwd(),base));
  }else{
    const want=JSON.parse(fs.readFileSync(base,'utf8'));
    const bad=Object.keys({...want.states,...rest}).filter(k=>JSON.stringify(want.states[k])!==JSON.stringify(rest[k]));
    if(JSON.stringify(want.world)!==JSON.stringify(world))bad.unshift('world');
    if(bad.length){console.error('색상 기준과 다름:',bad.join(', '));process.exit(1)}
    console.log('색상 기준 일치:',Object.keys(rest).length,'상태');
  }
}else{
  process.argv=[process.argv[0],path.join(__dirname,'gen-node.js'),root];
  const c=require('./gen-node.js');
  process.removeAllListeners('exit');
  const sha=b=>crypto.createHash('sha256').update(b).digest('hex');
  const pack=a=>({type:a.constructor.name,length:a.length,sha256:sha(Buffer.from(a.buffer,a.byteOffset,a.byteLength))});
  let raw=null,via=null,rsAt=0;
  const X=c.__hpRust,E=c.__hpE,vert=X.hp_vert_colors,paint=E.paint,paintRs=E.paint_rs;
  X.hp_vert_colors=(...a)=>{const r=vert(...a),n=a[3],ring=new Float64Array(X.memory.buffer,a[2]+8*n,1)[0];
    raw=new Float64Array(X.memory.buffer,a[6],3*(n+ring)).slice();via='build';return r};
  E.paint_rs=n=>(rsAt=paintRs(n));
  E.paint=(mode,n)=>{const at=paint(mode,n),ring=new Uint32Array(E.memory.buffer,rsAt+4*n,1)[0];
    raw=new Uint8Array(E.memory.buffer,at,3*(n+ring)).slice();via='recolor mode '+mode;return at};

  process.once('beforeExit',()=>{
    const ev=c.__ev,states={},queue=[];
    c.requestAnimationFrame=f=>queue.push(f);
    const grab=name=>{
      const gpu=c.__rsGeo.c;
      if(Buffer.compare(Buffer.from(gpu.buffer),Buffer.from(ev('globe.children[0].geometry.attributes.color.array').buffer)))throw new Error(name+': 두 색 버퍼가 다름');
      states[name]={path:via||'화면 캐시',raw:raw?pack(raw):null,gpu:pack(gpu)};
      if(dump){fs.mkdirSync(dump,{recursive:true});fs.writeFileSync(path.join(dump,name+'.gpu.bin'),gpu);if(raw)fs.writeFileSync(path.join(dump,name+'.raw.bin'),Buffer.from(raw.buffer))}
    };
    const go=(name,view)=>{
      const hit=ev("!!(LAST&&LAST.colorCache&&LAST.colorCache['"+view+"|null|'+UI.showPent])");
      raw=via=null;ev("setView('"+view+"')");
      for(let k=0;ev('bq')&&k<100;k++)queue.splice(0).forEach(f=>f(performance.now()));
      if(ev('bq'))throw new Error(name+': build 가 끝나지 않음');
      if(hit&&via&&via.startsWith('recolor')){via='recolor 캐시';raw=null}   // 캐시 적중 때의 paint 출력은 덮어써짐
      grab(name);
    };
    const v=child;
    grab('기본:생성');
    if(v==='chain'){   // 강이 안 보이는 화면끼리: 색 전용 경로
      go('연속1:기온','temp');go('연속2:수증기','wet');go('연속3:강수','rain');go('연속4:기온','temp');go('연속5:수증기','wet');
    }else if(v==='norivers'){   // 강 끔: 기본 화면을 오갈 때도 색 전용 경로
      ev('UI.showRiv=false');go('강끔0:기본','terr');
      go('강끔1:기온','temp');go('강끔2:수증기','wet');go('강끔3:강수','rain');go('강끔4:기본','terr');
    }else{go(VIEWS[v]+':첫방문',v);go('기본:'+VIEWS[v]+'후',"terr");go(VIEWS[v]+':재방문',v)}
    if(v==='chain'){   // getLayer() 반환 배열이 자기 버퍼를 가지며 화면 버퍼와 분리돼 있는지
      const l=ev("planetService.getLayer(planetService.getWorldId(),makeViewState())").colors,gpu=c.__rsGeo.c,live=ev('globe.children[0].geometry.attributes.color.array');
      if(l.byteOffset||l.byteLength!==l.buffer.byteLength||l.buffer===live.buffer||l.buffer===gpu.buffer||sha(l)!==sha(gpu))throw new Error('getLayer 배열 검사 실패');
    }
    const S=c.__hpStat,T=ev('LAST.T');
    const world={seed:ev('seed'),level:ev('level'),tiles:T.kind.length,
      terrain:sha(Buffer.concat([S.ht,S.st,S.ob].map(a=>Buffer.from(a.buffer,a.byteOffset,a.byteLength)))),sea:S.sea};
    process.stdout.write('@@'+JSON.stringify({world,states})+'\n');
  });
}
