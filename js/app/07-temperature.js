  // ---- sea-level annual-mean surface temperature by latitude: Budyko-Sellers / North energy balance, solved once ----
  // absorbed sunlight Q*S(x)*(1-albedo(T)) = outgoing infrared (A+B*T) + heat carried poleward by air and ocean (diffusion, D).  x = sin(latitude).
  // S(x) = 1 - 0.477*P2(x): the annual sunlight falls from equator to pole.  Albedo jumps from 0.30 to 0.62 once the surface is colder than about -10C (ice, snow), so the cold gets colder.
  // A, B are the satellite fit (North & Coakley); D is tuned until the result matches Earth's observed zonal means (equator ~27, 30deg ~19, 60deg ~-2, 80deg ~-17, global ~14.3C).
  var EBM=null;
  // Rust 커널 공용 호출: 입력들을 f64로 복사하고 결과 f64 배열을 돌려준다
  // 블록 묶기: 숫자는 Rust 저장소 번호, 배열은 [길이, 값...]
  
  function rustF64(name,inputs,outLen,call){
    var api=window.__hpRust;if(!api||!api[name])throw new Error(name+': Rust 커널을 쓸 수 없음');
    var ps=inputs.map(function(a){return api.hp_alloc_f64(a.length||1)}),o=api.hp_alloc_f64(outLen||1);
    try{inputs.forEach(function(a,i){new Float64Array(api.memory.buffer,ps[i],a.length).set(a)});
      call(api[name],ps,o);return new Float64Array(api.memory.buffer,o,outLen).slice();
    }finally{ps.forEach(function(p,i){api.hp_free_f64(p,inputs[i].length||1)});api.hp_free_f64(o,outLen||1)}
  }
  function rustBuffers(name,inputs,call){
    var api=window.__hpRust;if(!api||!api[name])throw new Error(name+': Rust 커널을 쓸 수 없음');
    var types={f64:[Float64Array,'hp_alloc_f64','hp_free_f64'],f32:[Float32Array,'hp_alloc_f32','hp_free_f32'],u32:[Uint32Array,'hp_alloc_u32','hp_free_u32'],u8:[Uint8Array,'hp_alloc_u8','hp_free_u8']};
    inputs.forEach(function(input){var t=types[input[0]];if(!t)throw new Error(name+': 알 수 없는 WASM 버퍼 형식 '+input[0]);if(!api[t[1]]||!api[t[2]])throw new Error(name+': WASM 버퍼 할당기를 사용할 수 없음 ('+input[0]+')')});
    var ps=[];
    try{inputs.forEach(function(input){var t=types[input[0]];ps.push(api[t[1]](input[1].length||1))});
      inputs.forEach(function(input,i){var t=types[input[0]];new t[0](api.memory.buffer,ps[i],input[1].length).set(input[1])});
      call(api[name],ps);
    }finally{inputs.slice(0,ps.length).forEach(function(input,i){api[types[input[0]][2]](ps[i],input[1].length||1)})}
  }
  function ebmSolve(cfg){
    var r=rustF64('hp_ebm_solve',[cfg.C.slice(1437,1447)],120,function(f,p,o){f(p[0],o)});
    return {xs:r.subarray(0,60),T:r.subarray(60)}}
  function zonalT(cfg,y){if(!EBM)EBM=ebmSolve(cfg);var x=Math.min(1,Math.abs(y)),X=EBM.xs,T=EBM.T,M=X.length,j,u;
    if(x<=X[0])return T[0]+cfg.G.tmp;if(x>=X[M-1])return T[M-1]+cfg.G.tmp;j=Math.min(M-1,Math.max(1,Math.ceil(x*M- cfg.C[1447])));u=(x-X[j-1])/(X[j]-X[j-1]);return T[j-1]+(T[j]-T[j-1])*u+cfg.G.tmp}
  // sea surface: the zonal mean, shifted by what the currents carry (a western boundary current brings several K of warmth poleward, an eastern one cold water equatorward).
  // Ice-free sea cannot be colder than its freezing point (-1.8C), and the tropical sea saturates just under 30C (evaporation and cloud brake any further warming).
  
  // Per-vertex climate basis is independent of terrain height and is reused by both climate passes.
  // Cache by the exact vertex-array identity; a newly generated globe receives a new cache.
  
  
  
  // Wind: the zonal belts get slow large-scale meanders, then high ground acts as a soft barrier (conductance falls with height): the air is
  // slowed over a range, piles up on the windward side and flows AROUND it / through passes, closing up again on the lee side.
  // Only the obstacle effect is added, the divergence of the belts themselves (Hadley convergence at the equator) is kept.
  
  
  
  
  
  
  





  // tiny badge: how long the last generation took
  var calcMs=0;
  // option changes wait for the apply button (pending) instead of rebuilding the world on every tap
  function markPending(on){pending=on!==false;try{var sn=document.getElementById('seednum');if(sn)sn.textContent='맵 번호 '+seed;var b=document.getElementById('genb');if(b){b.textContent=pending?'생성 ●':'생성';b.classList.toggle('on',pending)}var a=document.getElementById('genb2');if(a){a.textContent=pending?'생성 ●':'생성';a.style.background=pending?'#e8edf5':'#1c2636';a.style.color=pending?'#10151f':'inherit'}}catch(x){console.warn('[hp L3399]',x)}}
  function calcBadge(t,ms){try{if(ms!==undefined)calcMs=ms;var e=document.getElementById('calcBadge');if(!e){e=document.createElement('div');e.id='calcBadge';e.style.cssText='position:fixed;left:50%;transform:translateX(-50%);top:calc(env(safe-area-inset-top, 0px) + 2px);white-space:nowrap;pointer-events:none;z-index:5;padding:2px 7px;border-radius:9px;font:11px sans-serif;color:#fff;background:rgba(0,0,0,.45);pointer-events:none';document.body.appendChild(e)}var r=window.__hpRustMetrics||{calls:{},totalMs:0},calls=0;Object.keys(r.calls||{}).forEach(function(k){calls+=r.calls[k]});e.textContent=calcMs?'생성 '+(calcMs/1000).toFixed(1)+'초 · '+(window.__hpRustStatus||'Rust 상태 미확인')+' · Rust '+Math.round(r.totalMs||0)+'ms/'+calls+'회':'생성 중 · '+(window.__hpRustStatus||'Rust 준비 중');
  }catch(x){console.warn('[hp L3400]',x)}}
  
  // 포팅 비교용 지문: 주소에 fp 가 있을 때만 결과 배열의 해시를 화면에 보여 줌
  function fingerprint(cfg,T){var out=['seed='+cfg.seed+' level='+cfg.level];Object.keys(T||{}).sort().forEach(function(k){var a=T[k];if(!a||typeof a!=='object')return;
    var str;try{str=ArrayBuffer.isView(a)?Array.prototype.join.call(a,','):JSON.stringify(a,function(q,v){return v instanceof Float64Array&&v.length===3||/^(nbr|bnb)$/.test(k)&&ArrayBuffer.isView(v)?Array.from(v):v})}catch(e){return}
    var h=2166136261,i;for(i=0;i<str.length;i++)h=Math.imul(h^str.charCodeAt(i),16777619);out.push(k+' '+(a.length===undefined?'-':a.length)+' '+(h>>>0).toString(16))});
    return out.join('\n')}
  function showFingerprint(text){
    var el=document.getElementById('hp-fp');if(!el){el=document.createElement('textarea');el.id='hp-fp';el.readOnly=true;el.style.cssText='position:fixed;left:8px;right:8px;bottom:8px;height:40vh;z-index:99999;font:12px monospace';el.onclick=function(){el.select()};document.body.appendChild(el)}
    el.value=text}
