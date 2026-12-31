  // ---- sea-level annual-mean surface temperature by latitude: Budyko-Sellers / North energy balance, solved once ----
  // absorbed sunlight Q*S(x)*(1-albedo(T)) = outgoing infrared (A+B*T) + heat carried poleward by air and ocean (diffusion, D).  x = sin(latitude).
  // S(x) = 1 - 0.477*P2(x): the annual sunlight falls from equator to pole.  Albedo jumps from 0.30 to 0.62 once the surface is colder than about -10C (ice, snow), so the cold gets colder.
  // A, B are the satellite fit (North & Coakley); D is tuned until the result matches Earth's observed zonal means (equator ~27, 30deg ~19, 60deg ~-2, 80deg ~-17, global ~14.3C).
  var EBM=null;
  // Rust 커널 공용 호출: 입력들을 f64로 복사하고 결과 f64 배열을 돌려준다
  // 블록 묶기: 숫자는 Rust 저장소 번호, 배열은 [길이, 값...]
  function packBlocks(blocks){var total=0,at=0;blocks.forEach(function(b){total+=typeof b==='number'?1:1+b.length});
    var I=new Float64Array(total);blocks.forEach(function(b){if(typeof b==='number')I[at++]=-(b+1);else{I[at++]=b.length;I.set(b,at);at+=b.length}});return I}
  function rustF64(name,inputs,outLen,call){
    var api=window.__hpRust;if(!api||!api[name])throw new Error(name+': Rust 커널을 쓸 수 없음');
    var ps=inputs.map(function(a){return api.hp_alloc_f64(a.length||1)}),o=api.hp_alloc_f64(outLen||1);
    try{inputs.forEach(function(a,i){new Float64Array(api.memory.buffer,ps[i],a.length).set(a)});
      call(api[name],ps,o);return new Float64Array(api.memory.buffer,o,outLen).slice();
    }finally{ps.forEach(function(p,i){api.hp_free_f64(p,inputs[i].length||1)});api.hp_free_f64(o,outLen||1)}
  }
  function ebmSolve(){
    var r=rustF64('hp_ebm_solve',[__C.slice(1437,1447)],120,function(f,p,o){f(p[0],o)});
    return {xs:r.subarray(0,60),T:r.subarray(60)}}
  function zonalT(y){if(!EBM)EBM=ebmSolve();var x=Math.min(1,Math.abs(y)),X=EBM.xs,T=EBM.T,M=X.length,j,u;
    if(x<=X[0])return T[0]+G.tmp;if(x>=X[M-1])return T[M-1]+G.tmp;j=Math.min(M-1,Math.max(1,Math.ceil(x*M- __C[1447])));u=(x-X[j-1])/(X[j]-X[j-1]);return T[j-1]+(T[j]-T[j-1])*u+G.tmp}
  // sea surface: the zonal mean, shifted by what the currents carry (a western boundary current brings several K of warmth poleward, an eastern one cold water equatorward).
  // Ice-free sea cannot be colder than its freezing point (-1.8C), and the tropical sea saturates just under 30C (evaporation and cloud brake any further warming).
  
  // Per-vertex climate basis is independent of terrain height and is reused by both climate passes.
  // Cache by the exact vertex-array identity; a newly generated globe receives a new cache.
  var CLIMATE_GEOMETRY_CACHE=null;
  
  
  // Wind: the zonal belts get slow large-scale meanders, then high ground acts as a soft barrier (conductance falls with height): the air is
  // slowed over a range, piles up on the windward side and flows AROUND it / through passes, closing up again on the lee side.
  // Only the obstacle effect is added, the divergence of the belts themselves (Hadley convergence at the equator) is kept.
  var WIND_STATIC_CACHE=null;
  
  
  
  
  
  


  function terrain(v,f,cent,vf){
    var W=world(),n=v.length,K=f.length,i;
    sea=W.sea;
    RF.W=null;
    var cn,nb;
    // 메시는 한 번만 Rust에 올린다: 0 V 1 F 2 cent 3 cnOff 4 cnAdj 5 vfOff 6 vfAdj 7 nbOff 8 nbAdj
    (function(){var V3=new Float64Array(3*n),F3=new Float64Array(3*K),q,api=window.__hpRust;
      for(q=0;q<K;q++)F3.set(f[q],3*q);
      for(q=0;q<n;q++)V3.set(v[q],3*q);
      [[0,V3],[1,F3]].forEach(function(e){var a=e[1],p=api.hp_alloc_f64(a.length);new Float64Array(api.memory.buffer,p,a.length).set(a);api.hp_store_set(e[0],p,a.length);api.hp_free_f64(p,a.length)});
      api.hp_mesh_derive(n,K);api.hp_gen_topology(n,K);
      function lists(o,a){var O=new Uint32Array(api.memory.buffer,api.hp_store_ptr(o),api.hp_store_len(o)),A=new Uint32Array(api.memory.buffer,api.hp_store_ptr(a),api.hp_store_len(a)),out=new Array(O.length-1),i,j,r;
        for(i=0;i<out.length;i++){r=out[i]=[];for(j=O[i];j<O[i+1];j++)r.push(A[j])}return out}
      cn=lists(3,4);nb=window.__hpOwnLists(new Uint32Array(api.memory.buffer,api.hp_store_ptr(7),api.hp_store_len(7)),new Uint32Array(api.memory.buffer,api.hp_store_ptr(8),api.hp_store_len(8)))})();
    // 주소에 oldclim 이 있으면 침식용 1차 기후를 기존 방식으로 (비교용)
    window.__hpRust.hp_set_old_climate(/oldclim/.test(location.href)?1:0);
    // 지형 → 침식 → 기후·타일 → 강: 순서와 중간 배열은 Rust hp_world_run 이 맡는다. 여기서는 설정값을 한 번 넘기고 결과만 받는다
    var pl,stv,gtv,crustv,CI,CS,VT,VS,CK,CR,AC,obt,lcnt,SEA=1.5e300,CUT=2.5e300,RUNMM=3.5e300,LCNT=4.5e300;
    var HN=[DV.tHill,DV.tMt,DV.tPeak],cl=new Uint8Array(K),dl=new Uint8Array(n),ch,h0,wd,cur,cuv,so,pr,prn,huC,rcC,sstC,rrC,rainMM,RT={},q0,ht2,land,dist,kind,H,rw,T0,rv=new Int32Array(K),RG,lk,riv=[],tr,wv,rvw,prA;
    (function(){
      var L=W.coarse,q,sut=DV.sutN>0&&DV.sutH>0;
var HM=Math.max(3,Math.round( __C[86]*level/ __C[87])),HA=Math.max(1,Math.round((Math.round( __C[88]*level/ __C[89])+1)*DV.curReach));HM=Math.max(HM,HA);
var tail=OKLAT;
      // 설정값과 데이터만 넘기면 묶음 조립과 생성은 Rust hp_generate_terrain 이 맡는다
      var S=[DV.upOcean,DV.upBase,DV.upPress,DV.upColl,DV.upW,DV.upFine,DV.upReg,sea,DV.swell,DV.hill,seed>>>0,DV.sutH,DV.sutW,cn[0][0],DV.shelfA,DV.shelfD,DV.shelfF,DV.inSea,DV.coast,sut?1:0,G.sea,L.F,level,MSF,DV.riftD,DV.riftW,W.lo,W.hi,SEA,DV.hadley,DV.mtBlock,DV.curHeat,DV.humLat,DV.curRain,G.tmp,DV.landMM,G.wet,erode?1:0,DV.pitFill,__C[1565]/level,DV.cap,DV.mtCap,DV.latBase,DV.latAmp,SUBS_MODE,DV.subsLat,DV.subsW,DV.subs,0,DV.oro,DV.slope,DV.recycle,DV.ispN,DV.ispK,DV.eroM,DV.volRes,DV.ispU,seed,DV.upSm,DV.vRough,DV.creepN,DV.vDepth,DV.vMin,DV.talusN,DV.talusR,DV.plainT,DV.plainF,G.eqh,DV.flat,DV.windCarry,DV.humRain,HM,HA,DV.curWind,DV.curAir,DV.windT,DV.contrast,Math.max(2,Math.round(level/24)),DV.dryLift,DV.itcz,DV.storm,DV.seaBase,DV.lapse,DV.season,DV.sunT,DV.soil,DV.river,CUT,HN[0],HN[1],HN[2],Math.pow(MSF,__C[1647]),Math.max(1,Math.round( __C[1642]*Math.sqrt(n/10))),tail,DV.lakeMax,DV.evap,DV.lakeSize,DV.rivDry,DV.rivMid,DV.rivWet,DV.rivIce,RUNMM,Math.max(2,Math.round(level* __C[1707])),LCNT,OKLAT],D=packBlocks([L.faces,[],[],[],[],[],[],bioKey().split(',').map(Number),cl,dl]),api=window.__hpRust,prev,out;
      prev=api.hp_rng_swap((seed*173+5)>>>0);
      try{out=rustF64('hp_generate_terrain',[S,D,__C,[DV.volMin,DV.volN,DV.hot,DV.hsLen,DV.hsIsle,DV.hsPeak,DV.hsWander,DV.hsStep,MSF,DV.riftD,DV.riftW,level],[n,K,W.m,W.pa.length,seed>>>0,sut?1:0]],4,function(fn,p,o){fn(p[0],S.length,p[1],D.length,p[2],__C.length,p[3],p[4],o)})}finally{api.hp_rng_swap(prev)}
      sea=out[2];lcnt=out[3];
      // 결과는 Rust World 저장소가 보관. 여기서는 렌더링에 쓸 배열만 읽어 옴
      var IDS="pl stv gtv crust CI CS VT VS CK CR AC obt h0 wd cur cuv so sstC pr huC rcC prn rrC rainMM huS q0 rw land dist ch rv acc dl ht2 kind lk prA wv rvw tr gtopo gouts riv T0 recv order".split(' ');
      var AT={};IDS.forEach(function(k,i){AT[k]=i});
      function get(k){var i=AT[k];var T=[Uint8Array,Int32Array,Float32Array,Float64Array][api.hp_world_kind(i)];return new T(api.memory.buffer,api.hp_world_col(i),api.hp_world_len(i)).slice()}
      function typed(T,k){var a=get(k);return a instanceof T?a:T.from(a)}
      var R=new Float64Array(api.memory.buffer,api.hp_river_stage_ptr(),4),jlen=R[0],glen=R[1],has=R[2],nr=R[3];
      pl=typed(Int32Array,"pl");CI=typed(Int32Array,"CI");AC=typed(Int32Array,"AC");rv=typed(Int32Array,"rv");dist=typed(Int32Array,"dist");stv=typed(Float32Array,"stv");gtv=typed(Float32Array,"gtv");obt=typed(Float32Array,"obt");h0=typed(Float32Array,"h0");cur=typed(Float32Array,"cur");so=typed(Float32Array,"so");sstC=typed(Float32Array,"sstC");pr=typed(Float32Array,"pr");huC=typed(Float32Array,"huC");rcC=typed(Float32Array,"rcC");prn=typed(Float32Array,"prn");rrC=typed(Float32Array,"rrC");rainMM=typed(Float32Array,"rainMM");q0=typed(Float32Array,"q0");rw=typed(Float32Array,"rw");wv=typed(Float32Array,"wv");rvw=typed(Float32Array,"rvw");crustv=typed(Uint8Array,"crust");CS=typed(Uint8Array,"CS");VT=typed(Uint8Array,"VT");VS=typed(Uint8Array,"VS");CK=typed(Uint8Array,"CK");CR=typed(Uint8Array,"CR");land=typed(Uint8Array,"land");lk=typed(Uint8Array,"lk");
      RT.huS=typed(Float32Array,"huS");wd=window.__hpOwn3(typed(Float64Array,"wd"),n);cuv=window.__hpOwn3(typed(Float64Array,"cuv"),n);
      dl.set(get("dl"));ht2=typed(Float32Array,"ht2");kind=typed(Uint8Array,"kind");
      H={recv:typed(Int32Array,"recv"),acc:typed(Float32Array,"acc"),order:Array.from(get("order"))};
      var GTOPO=has?typed(Int32Array,"gtopo"):null,GOUTS=has?get("gouts").slice():null;
      
      T0=get("T0")[0];
      var J=JSON.parse(new TextDecoder().decode(new Uint8Array(api.memory.buffer,api.hp_rg_json(),jlen).slice())),B=new Float64Array(api.memory.buffer,api.hp_rg_ptr(),glen).slice(),tr2=B.subarray(5*K,glen-1);
      function part(T,j){return new T(B.subarray(j*K,(j+1)*K))}
      function col(j){return tr2.subarray(j*n+4,(j+1)*n+4)}
      RG=new RiverNetwork({basins:window.__hpRecords(J.basins),nodes:window.__hpRecords(J.nodes),segs:window.__hpRecords(J.segs),systems:window.__hpRecords(J.systems),stems:window.__hpRecords(J.stems),cornerSeg:window.__hpOwn(part(Int32Array,0)),cornerBasin:window.__hpOwn(part(Int32Array,1)),cornerOrder:window.__hpOwn(part(Uint8Array,2)),catchment:window.__hpOwn(part(Float32Array,3)),faceArea:window.__hpOwn(part(Float32Array,4)),
        order:window.__hpOwn(Int32Array.from(H.order)),recv:window.__hpOwn(H.recv),runoff:window.__hpOwn(Float32Array.from(rw)),lcnt:lcnt,basinCount:J.basinRoot.length,basinRoot:J.basinRoot,hopRad:B[glen-1],v:v,
        tile:{segStart:window.__hpOwn(Int32Array.from(tr2.subarray(3,n+4))),segIds:window.__hpOwn(Int32Array.from(tr2.subarray(8*n+4,8*n+4+tr2[2]))),mainSeg:window.__hpOwn(Int32Array.from(col(1))),flow:window.__hpOwn(Float32Array.from(col(2))),flowNear:window.__hpOwn(Float32Array.from(col(3))),hops:window.__hpOwn(Uint8Array.from(col(4))),nearest:window.__hpOwn(Int32Array.from(col(5))),basin:window.__hpOwn(Int32Array.from(col(6))),coastal:window.__hpOwn(Uint8Array.from(col(7)))},flowRange:[tr2[0],tr2[1]]});
      RG.topo=GTOPO&&window.__hpOwn(GTOPO);RG.outs=GOUTS&&window.__hpOwn(GOUTS);
    })();
    WORLD.sea=sea;WORLD.sr=sea;
    DEPTHK=11000/Math.max( __C[1643],sea);var t1=sea+HN[0]*(1-sea),t2=sea+HN[1]*(1-sea),t3=sea+HN[2]*(1-sea);
    // floodplain: 큰 강 옆 낮고 평평한 땅. 조립과 계산은 Rust hp_rg_floodplain
    var fpl=Float32Array.from(rustF64('hp_rg_floodplain',[__C.slice(1417,1427)],n,function(f,p,o){f(n,K,p[0],level,o)}));
    // Native terrain heights are kept as generated: no global rank sort or Earth-hypsometry remap.
    // Lake surfaces were set to their priority-flood spill levels while tile heights were assembled.
    // 타일 배열의 원본을 Rust 보관소(#hp-tile-wasm)로 옮김. 할당을 모두 끝낸 뒤 뷰를 만든다
    (function(){var tm=window.__hpTileMod||(window.__hpTileMod=new WebAssembly.Module(Uint8Array.from(atob(window.__HP_WASM_B64.tile),function(c){return c.charCodeAt(0)}))),x=new WebAssembly.Instance(tm,{}).exports;
      var src=[obt,dl,VT,VS,CK,CR,CI,CS,AC,cur,prn,lk,stv,ht2,pl,rvw,fpl,wv,rrC,rainMM,q0,sstC,huC,rcC,kind,RT.huS],at=src.map(function(a){return x.tile_alloc(a.byteLength)});
      var out=src.map(function(a,i){var v=new a.constructor(x.memory.buffer,at[i],a.length);v.set(a);return v});
      obt=out[0];dl=out[1];VT=out[2];VS=out[3];CK=out[4];CR=out[5];CI=out[6];CS=out[7];AC=out[8];cur=out[9];prn=out[10];lk=out[11];stv=out[12];ht2=out[13];pl=out[14];rvw=out[15];fpl=out[16];wv=out[17];rrC=out[18];rainMM=out[19];q0=out[20];sstC=out[21];huC=out[22];rcC=out[23];kind=out[24];RT.huS=out[25];})();
     window.__hpStat={ht:ht2,st:stv,sea:sea,nb:nb,ob:obt};
     var result={ob:obt,nbr:nb,dl:dl,vo:VT,vs:VS,ck:CK,cr:CR,cc:CI,cs:CS,ac:AC,cu:cur,cuv:cuv,wd:wd,pr:prn,lk:lk,t:[t1,t2,t3],st:stv,ht:ht2,pl:pl,rw:rvw,rch:RG.stems,river:RG,fp:fpl,gw:wv,rr:rrC,rm:rainMM,q0:q0,rmK:G.wet+'|'+v.length,huS:RT.huS,sst:sstC,   // final ocean solve already used the final land/sea mask; no mismatch cleanup is needed
      hu:huC,rc:rcC,T:T0,kind:kind,};
     // 한 칸씩만 읽는 배열은 복사하지 않고 Rust World 저장소를 바로 읽음
     (function(M){var x=window.__hpRust,I="pl stv gtv crust CI CS VT VS CK CR AC obt h0 wd cur cuv so sstC pr huC rcC prn rrC rainMM huS q0 rw land dist ch rv acc dl ht2 kind lk prA wv rvw tr gtopo gouts riv T0 recv order".split(" ");Object.keys(M).forEach(function(k){var n=I.indexOf(M[k]);Object.defineProperty(result,k,{enumerable:true,configurable:true,get:function(){var T=[Uint8Array,Int32Array,Float32Array,Float64Array][x.hp_world_kind(n)];return Float64Array.from(new T(x.memory.buffer,x.hp_world_col(n),x.hp_world_len(n)))}})})})({tr:"tr"});
    if(/[?&#]fp\b/.test(location.href))fingerprint(result);return result;
  }


  // tiny badge: how long the last generation took
  var calcMs=0;
  // option changes wait for the apply button (pending) instead of rebuilding the world on every tap
  function markPending(on){pending=on!==false;try{var sn=document.getElementById('seednum');if(sn)sn.textContent='맵 번호 '+seed;var b=document.getElementById('genb');if(b){b.textContent=pending?'생성 ●':'생성';b.classList.toggle('on',pending)}var a=document.getElementById('genb2');if(a){a.textContent=pending?'생성 ●':'생성';a.style.background=pending?'#e8edf5':'#1c2636';a.style.color=pending?'#10151f':'inherit'}}catch(x){console.warn('[hp L3399]',x)}}
  function calcBadge(t,ms){try{if(ms!==undefined)calcMs=ms;var e=document.getElementById('calcBadge');if(!e){e=document.createElement('div');e.id='calcBadge';e.style.cssText='position:fixed;left:50%;transform:translateX(-50%);top:calc(env(safe-area-inset-top, 0px) + 2px);white-space:nowrap;pointer-events:none;z-index:5;padding:2px 7px;border-radius:9px;font:11px sans-serif;color:#fff;background:rgba(0,0,0,.45);pointer-events:none';document.body.appendChild(e)}var r=window.__hpRustMetrics||{calls:{},totalMs:0},calls=0;Object.keys(r.calls||{}).forEach(function(k){calls+=r.calls[k]});e.textContent=calcMs?'생성 '+(calcMs/1000).toFixed(1)+'초 · '+(window.__hpRustStatus||'Rust 상태 미확인')+' · Rust '+Math.round(r.totalMs||0)+'ms/'+calls+'회':'생성 중 · '+(window.__hpRustStatus||'Rust 준비 중');
  }catch(x){console.warn('[hp L3400]',x)}}
  
  // 포팅 비교용 지문: 주소에 fp 가 있을 때만 결과 배열의 해시를 화면에 보여 줌
  function fingerprint(T){var out=['seed='+seed+' level='+level];Object.keys(T||{}).sort().forEach(function(k){var a=T[k];if(!a||typeof a!=='object')return;
    var str;try{str=ArrayBuffer.isView(a)?Array.prototype.join.call(a,','):JSON.stringify(a,function(q,v){return v instanceof Float64Array&&v.length===3||/^(nbr|bnb)$/.test(k)&&ArrayBuffer.isView(v)?Array.from(v):v})}catch(e){return}
    var h=2166136261,i;for(i=0;i<str.length;i++)h=Math.imul(h^str.charCodeAt(i),16777619);out.push(k+' '+(a.length===undefined?'-':a.length)+' '+(h>>>0).toString(16))});
    var el=document.getElementById('hp-fp');if(!el){el=document.createElement('textarea');el.id='hp-fp';el.readOnly=true;el.style.cssText='position:fixed;left:8px;right:8px;bottom:8px;height:40vh;z-index:99999;font:12px monospace';el.onclick=function(){el.select()};document.body.appendChild(el)}
    el.value=out.join('\n')}
