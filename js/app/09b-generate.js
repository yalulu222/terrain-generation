  // ---------- 생성 지휘: 세계 만들기 → 지형 → 화면에 올리기 ----------
  function world(cfg){
    // Plate morphology is a global, low-frequency structure. Build it on the same
    // half-resolution source used by the coarse terrain field, capped at the old
    // 64 grid so high-output maps do not become more expensive than v0.1.7.
    var plateF=Math.min(64,terrainCoarseLevel(cfg));
    var wk=cfg.seed+'|'+gkey(cfg)+'|plate-grid-'+plateF+'|leaf-merge-plate-velocity-continental-crust-v68-normal-alpha65-bio-sea-muted';if(PlateStageCache.key===wk){refreshFieldLattice(cfg,PlateStageCache);return PlateStageCache;}
    var top=WORLD_TOPO&&WORLD_TOPO.F===plateF?WORLD_TOPO:(WORLD_TOPO=(function(F){return {F:F,g:ico2(F)}})(plateF)),g0=top.g,rp=g0.v,m=rp.length,i,q;
    // 인접 그래프·판·지각·응력·격자는 Rust hp_generate_plates 가 한 번에 생성
    var mtm=CM_T[cfg.CRUST_MODE]?cfg.CRUST_MODE:1,mtp=Object.assign({},CM_T[mtm]);for(var mtk in mtp){var mdk='m'+mtm+'_'+mtk;if(mdk in cfg.DV)mtp[mtk]=cfg.DV[mdk]}
    var P=[cfg.seed,cfg.G.np,cfg.CRUST_MODE,cfg.DV.plateWob,CM_T[cfg.CRUST_MODE].share,cfg.CRUST_CELLS,cfg.CRUST_CORES,cfg.CRUST_SHAPE].concat(['coreMul','pure','plateW','alpha','jit','seamPen','seamR','terrPen','terrR','actB','edgeW','noise'].map(function(k){return mtp[k]}));
    // 판 계산에 들어가는 값이 지난번과 같으면(기온·강수·바다 비율 등만 변경) Rust 의 판 버퍼를 그대로 씀. 난수 상태는 계산 직후 값으로 맞춤
    var pkey=JSON.stringify([cfg.seed,plateF,P,cfg.CHG]),pa;
    if(PLATES&&PLATES.key===pkey){pa=PLATES.pa;window.__hpRust.hp_rng_swap(PLATES.rng)}
    else{
    PLATES=null;
    window.__hpRust.hp_rng_swap((cfg.seed+1)>>>0);
    var gr=rustF64('hp_world_plates',[cfg.C,P,[cfg.C[1414],cfg.C[1415],cfg.C[1416]]],2,function(f,p,o){f(plateF,p[0],cfg.C.length,p[1],p[2],o)}),len=gr[0];
    var api=window.__hpRust,B=new Float64Array(api.memory.buffer,api.hp_plates_ptr(),len).slice(),NP=B[0],has=!!B[1],at=3;
    // 타일별 판 데이터는 Rust 버퍼에만 둔다. JS 는 화면·정보창이 읽는 판 목록(수십 개)만 만든다
    pa=[];at=3+23*m;
    for(q=0;q<NP;q++){var w=[B[at],B[at+1],B[at+2]],sp=B[at+3],o={w:w,s:sp,c:!!B[at+4],t:B[at+5],omega:[w[0]*sp,w[1]*sp,w[2]*sp],area:B[at+6],adjacent:[]},k=B[at+7];at+=8;
      for(i=0;i<k;i++)o.adjacent.push(B[at++]);pa.push(o)}
    var after=api.hp_rng_swap(0);api.hp_rng_swap(after);PLATES={key:pkey,pa:pa,rng:after};
    }
    PlateStageCache={seed:cfg.seed,key:wk,pa:pa,rp:rp,m:m};
    // The coarse lattice is shared by hypsometry calibration and fine terrain generation.
    // This replaces a second 12,000-point field() sweep with one reusable low-resolution field.
    refreshFieldLattice(cfg,PlateStageCache);
    return PlateStageCache;
  }
  function terrain(cfg,v,f,cent,vf){
    var W=world(cfg),n=v.length,K=f.length,i;
    var sea=W.sea;
    RF.W=null;
    var nb;
    // WorldConfig.oldClimate(주소의 oldclim) 이면 침식용 1차 기후를 기존 방식으로 (비교용)
    window.__hpRust.hp_set_old_climate(cfg.oldClimate?1:0);
    // 지형 → 침식 → 기후·타일 → 강: 순서와 중간 배열은 Rust hp_world_run 이 맡는다. 여기서는 설정값을 한 번 넘기고 결과만 받는다
    var pl,stv,CI,CS,VT,VS,CK,CR,AC,obt,lcnt,SEA=1.5e300,CUT=2.5e300,RUNMM=3.5e300,LCNT=4.5e300;
    var HN=[cfg.DV.tHill,cfg.DV.tMt,cfg.DV.tPeak],dl,wd,cur,cuv,prn,huC,rcC,sstC,rrC,rainMM,RT={},q0,ht2,kind,T0,stems,lk,riv=[],tr,wv,rvw,prA;
    (function(){
      var L=W.coarse,q,sut=cfg.DV.sutN>0&&cfg.DV.sutH>0;
      var api=window.__hpRust,out;
      // 설정값 원본만 넘기면 격자 저장부터 지형 생성까지 Rust hp_run_terrain 이 맡는다
      var dv=DVS.map(function(x){return cfg.DV[x[1]]}),env=[cfg.level,cfg.seed,sea,cfg.G.sea,W.coarse.F,W.lo,W.hi,cfg.G.tmp,cfg.G.wet,cfg.erode?1:0,cfg.G.mt,SUBS_MODE,cfg.G.eqh,OKLAT,W.m,W.pa.length,Math.pow(cfg.G.mt,cfg.C[1647]),n,K];
      out=rustF64('hp_run_terrain',[dv,env],4,function(fn,p,o){fn(p[0],dv.length,p[1],o)});
      nb=window.__hpOwnLists(new Uint32Array(api.memory.buffer,api.hp_store_ptr(7),api.hp_store_len(7)),new Uint32Array(api.memory.buffer,api.hp_store_ptr(8),api.hp_store_len(8)));
      sea=out[2];lcnt=out[3];
      // 결과는 Rust World 저장소가 보관. 여기서는 렌더링에 쓸 배열만 읽어 옴
      var IDS="pl stv gtv crust CI CS VT VS CK CR AC obt h0 wd cur cuv so sstC pr huC rcC prn rrC rainMM huS q0 rw land dist ch rv acc dl ht2 kind lk prA wv rvw tr gtopo gouts riv T0 recv order".split(' ');
      var AT={};IDS.forEach(function(k,i){AT[k]=i});
      function get(k){var i=AT[k];var T=[Uint8Array,Int32Array,Float32Array,Float64Array][api.hp_world_kind(i)];return new T(api.memory.buffer,api.hp_world_col(i),api.hp_world_len(i)).slice()}
      function typed(T,k){var a=get(k);return a instanceof T?a:T.from(a)}
      var jlen=new Float64Array(api.memory.buffer,api.hp_river_stage_ptr(),1)[0],glen=new Float64Array(api.memory.buffer,api.hp_river_stage_ptr(),4)[1];
      wd=window.__hpOwn3(typed(Float64Array,"wd"),n);cuv=window.__hpOwn3(typed(Float64Array,"cuv"),n);
      T0=get("T0")[0];
      // 화면이 그리는 강 줄기만 받는다. 타일별 강 정보는 Rust hp_river_at 으로 조회
      stems=window.__hpRecords(JSON.parse(new TextDecoder().decode(new Uint8Array(api.memory.buffer,api.hp_rg_json(),jlen).slice())).stems);
      api.hp_rg_split(n,K,glen);
    })();
    PlateStageCache.sea=sea;PlateStageCache.sr=sea;
    var depthK=11000/Math.max( cfg.C[1643],sea);var t1=sea+HN[0]*(1-sea),t2=sea+HN[1]*(1-sea),t3=sea+HN[2]*(1-sea);
    // 범람원 계산과 타일 배열 형 변환·묶기는 Rust hp_tile_pack. 묶음을 타일 보관소로 한 번 복사하고 뷰만 만든다
    var fpl;
    (function(){var api=window.__hpRust,tm=window.__hpTileMod||(window.__hpTileMod=new WebAssembly.Module(Uint8Array.from(atob(window.__HP_WASM_B64.tile),function(c){return c.charCodeAt(0)}))),x=new WebAssembly.Instance(tm,{}).exports;
      var size=api.hp_tile_pack(n,K,cfg.level),at=x.tile_alloc(size);
      new Uint8Array(x.memory.buffer,at,size).set(new Uint8Array(api.memory.buffer,api.hp_tile_pack_ptr(),size));
      var NAMES="obt dl VT VS CK CR CI CS AC cur prn lk stv ht2 pl rvw fpl wv rrC rainMM q0 sstC huC rcC kind huS".split(" "),tb=new Uint32Array(api.memory.buffer,api.hp_tile_pack_table(),3*NAMES.length),A={};
      NAMES.forEach(function(k,i){var T=[Uint8Array,Int32Array,Float32Array][tb[3*i+2]];A[k]=new T(x.memory.buffer,at+tb[3*i],tb[3*i+1])});
      obt=A.obt;dl=A.dl;VT=A.VT;VS=A.VS;CK=A.CK;CR=A.CR;CI=A.CI;CS=A.CS;AC=A.AC;cur=A.cur;prn=A.prn;lk=A.lk;stv=A.stv;ht2=A.ht2;pl=A.pl;rvw=A.rvw;fpl=A.fpl;wv=A.wv;rrC=A.rrC;rainMM=A.rainMM;q0=A.q0;sstC=A.sstC;huC=A.huC;rcC=A.rcC;kind=A.kind;RT.huS=A.huS;})();
     window.__hpStat={ht:ht2,st:stv,sea:sea,nb:nb,ob:obt};
     var result={ob:obt,nbr:nb,dl:dl,vo:VT,vs:VS,ck:CK,cr:CR,cc:CI,cs:CS,ac:AC,cu:cur,cuv:cuv,wd:wd,pr:prn,lk:lk,t:[t1,t2,t3],st:stv,ht:ht2,pl:pl,rw:rvw,rch:stems,fp:fpl,gw:wv,rr:rrC,rm:rainMM,q0:q0,rmK:cfg.G.wet+'|'+v.length,huS:RT.huS,sst:sstC,   // final ocean solve already used the final land/sea mask; no mismatch cleanup is needed
      hu:huC,rc:rcC,T:T0,kind:kind,};
     // 한 칸씩만 읽는 배열은 복사하지 않고 Rust World 저장소를 바로 읽음
     (function(M){var x=window.__hpRust,I="pl stv gtv crust CI CS VT VS CK CR AC obt h0 wd cur cuv so sstC pr huC rcC prn rrC rainMM huS q0 rw land dist ch rv acc dl ht2 kind lk prA wv rvw tr gtopo gouts riv T0 recv order".split(" ");Object.keys(M).forEach(function(k){var n=I.indexOf(M[k]);Object.defineProperty(result,k,{enumerable:true,configurable:true,get:function(){var T=[Uint8Array,Int32Array,Float32Array,Float64Array][x.hp_world_kind(n)];return Float64Array.from(new T(x.memory.buffer,x.hp_world_col(n),x.hp_world_len(n)))}})})})({tr:"tr"});
    result.world={id:++WORLD_SEQ,sea:sea,depthK:depthK,plates:W.pa};
    if(cfg.fingerprint)result.fpText=fingerprint(cfg,result);return result;
  }
  // 색 선택과 꼭짓점 색 채우기는 Rust hp_vert_colors. 아직 옮기지 않은 화면만 colOf 색을 넘긴다
  function fillColors(cfg,col,T,v,vf,ringStart,vs){
    var k=vs.view,n=v.length,mode=k==='belt'?1:k==='crust'?2:k==='plate'?3:k==='plateType'?4:0,I=new Float64Array(7*n),rgb=new Float64Array(3*n),i;
    // 기본 지형 화면은 Rust 가 만든 타일 색 배열을 통째로 넘긴다 (타일마다 colOf 를 부르지 않음)
    var plain=k==='terr';
    if(plain){tileCol(cfg,T,0);rgb.set(T.tcol.subarray?T.tcol.subarray(0,3*n):T.tcol.slice(0,3*n))}
    for(i=0;i<n;i++){I.set([T.pl[i],T.ob?T.ob[i]:0,T.kind[i],T.cs?T.cs[i]:0,T.cc?T.cc[i]:-1,mode===4&&T.world.plates[T.pl[i]].c?1:0,vf[i].length===5?1:0],7*i);
      if(!plain&&!mode&&!(vs.showPent&&vf[i].length===5))rgb.set(colOf(cfg,vs,T,i,v[i],vf[i]),3*i)}
    col.set(rustF64('hp_vert_colors',[I,rgb,ringStart],3*(n+ringStart[n]),function(f,p,o){f(p[0],p[1],p[2],n,mode,vs.showPent? cfg.C[13]:0,o)}));
  }
  // 메시 위치·인덱스·선·법선은 Rust hp_mesh_buffers 한 번으로 만들고, 여기서는 완성된 배열을 복사만 한다
  function meshBuffers(cfg,T,f,n,rlx){
    var x=window.__hpRust,m=f.length,i,pf=x.hp_alloc_u32(3*m),pw=x.hp_alloc_u8(n),pq=x.hp_alloc_f64(6);
    var F=new Uint32Array(x.memory.buffer,pf,3*m),W=new Uint8Array(x.memory.buffer,pw,n);
    for(i=0;i<m;i++)F.set(f[i],3*i);for(i=0;i<n;i++)W[i]=T.kind[i]<2||T.lk[i]?1:0;new Float64Array(x.memory.buffer,pq,6).set(cfg.C.slice(1917,1923));
    x.hp_mesh_buffers(n,m,rlx?1:0,T.world.sea,cfg.seed>>>0,T.cc?1:0,pf,pw,pq);
    x.hp_free_u32(pf,3*m);x.hp_free_u8(pw,n);x.hp_free_f64(pq,6);
    var K=[Uint32Array,Float32Array,Float32Array,Float32Array,Uint32Array,Float32Array,Float32Array,Uint32Array,Uint32Array,Uint32Array,Uint32Array,Uint32Array,Float32Array];
    return K.map(function(C,j){return new C(x.memory.buffer,x.hp_mesh_buf(j),x.hp_mesh_len(j)).slice()})}
  // 이전 장면 해제. 생성 전에 불러 메모리를 먼저 돌려준다
  function releaseScene(){
    // Remove objects through Three.js APIs so parent links and GPU resources are released correctly.
    // 새 generationVersion: 렌더러가 읽는 이전 월드의 참조를 먼저 끊음
    window.__hpGen=(window.__hpGen||0)+1;window.__rsGeo=window.__rsL=window.__rsR=window.__rsA=null;
    dropSel(); // 선택 표시는 Group 이라 아래 루프가 자식 geometry 를 해제하지 못함
    fadeToken++;while(globe.children.length){var o=globe.children[globe.children.length-1];globe.remove(o);if(o.geometry)o.geometry.dispose();if(o.material){if(Array.isArray(o.material))o.material.forEach(function(m){m.dispose()});else o.material.dispose()}}
    hl=null;LAST=null;SCR=null;GL=BL=CBL=RM=AM=null;document.getElementById('sel').innerHTML='';
  }
  // WorldConfig 에서 파생하는 캐시 키
  function worldKeys(cfg){return {key:cfg.level+'|'+cfg.seed+'|'+cfg.erode+'|'+cfg.jit+'|'+gkey(cfg),topoKey:cfg.level+'|'+cfg.jit+'|'+(cfg.jit?cfg.seed:0)}}
  // 생성: 화면 객체와 DOM 을 건드리지 않고 월드 데이터만 만든다. 설정은 인자 cfg(WorldConfig)에서만 읽음
  function generateWorld(cfg){
    window.__hpSyncC(cfg.C); // Rust 상수도 이 월드의 설정값으로 맞춤
    window.__hpPhase='icosphere topology';var keys=worldKeys(cfg),gk=keys.topoKey,GH=GCH&&GCH.k===gk?GCH:null;
    if(!GH)GCH=null;
    // The index topology is independent of seed and jitter. Keep the expensive
    // icosphere face table, polar-safe base vertices and vertex-to-face incidence
    // separate from the seed-specific jittered positions and tile centroids.
    var BT=BASE_TOPO_CACHE&&BASE_TOPO_CACHE.level===cfg.level?BASE_TOPO_CACHE:null;
    // 극 보정·흔들기·타일 중심은 Rust hp_grid_prep 이 계산. JS 는 결과를 읽기만 한다
    var G0=GH||(function(){var x=window.__hpRust;x.hp_grid_prep(cfg.level,cfg.jit?1:0,cfg.seed);
      function buf(i){return new Float64Array(x.memory.buffer,x.hp_grid_ptr(i),x.hp_grid_len(i))}
      function pts(i){var a=buf(i),o=new Array(a.length/3),k;for(k=0;k<o.length;k++)o[k]=[a[3*k],a[3*k+1],a[3*k+2]];return o}
      function own(i){var a=buf(i);return window.__hpOwn3(a,a.length/3)}
      var f=BT&&BT.f;
      if(!f){var Q=new Uint32Array(x.memory.buffer,x.hp_grid_faces(),x.hp_grid_len(2));f=new Array(Q.length/3);for(var q=0;q<f.length;q++)f[q]=[Q[3*q],Q[3*q+1],Q[3*q+2]]}
      var v0=own(0),cent=pts(2),vf=BT&&BT.vf;
      if(!vf){var n=v0.length,V=new Uint32Array(x.memory.buffer,x.hp_grid_vf(),n+1+3*f.length),i,j,r;vf=new Array(n);
        for(i=0;i<n;i++){r=vf[i]=[];for(j=V[i];j<V[i+1];j++)r.push(V[n+1+j])}}
      return {k:gk,f:f,v0:v0,v:cfg.jit?pts(1):v0,cent:cent,cent0:cfg.jit?pts(3):cent,vf:vf}})();
    var f=G0.f,v0=G0.v0,v=G0.v,cent=G0.cent;
    if(!BT)BASE_TOPO_CACHE=BT={level:cfg.level,f:f,vf:G0.vf};
    var vf=G0.vf;if(!BT.vf)BT.vf=vf;
    if(!GH){cent.forEach(function(c,k){c.id=k});
    GCH=G0}
    window.__hpPhase='terrain simulation';
    // Each tile is a fan: one centre plus its unique ring vertices, shared only within that tile.
    // This avoids repeating centre/ring positions for every triangle as the old non-indexed mesh did.
    var ck=keys.key,T;
    if(PC&&PC.k!==gk)PC=null;
    if(CK===ck&&CT)T=CT;else{CT=null;CK=ck;T=CT=terrain(cfg,v0,f,G0.cent0,vf)}
      T.vp=v=window.__hpPts(v);
    T.vv=v;if(T.bioK!==cfg.G.tmp+'|'+cfg.G.wet){T.bio=window.__hpOwn(bioMap(cfg,T,v,f,vf));T.bioK=cfg.G.tmp+'|'+cfg.G.wet}
    // WorldRecord: 식별자·생성 설정·스냅샷(T, sea 는 T.world.sea)·기하
    return {worldId:T.world.id,config:cfg,f:f,vf:vf,v:v,cent:cent,T:T,topoKey:gk};
  }
  // 메시 데이터(planet 쪽): 색·텍스처 가중치·강 리본·흐름 화살표를 배열로 만든다. THREE 와 DOM 을 쓰지 않음
  // 화면 상태는 인자 vs(ViewState)로만 받는다
  function buildMeshData(cfg,W,vs){
    var f=W.f,vf=W.vf,v=W.v,cent=W.cent,T=W.T;
    window.__hpPhase='mesh buffers';
    // Smoothing is only used by raised terrain. Flat/vector views need neither copies nor neighbour passes.
    var M=meshBuffers(cfg,T,f,v.length,vs.relief),ringStart=new Uint32Array(v.length+1),tp=[],pents=0;
    ringStart.set(M[0]);var RT=vs.relief?M[2]:null,CSc=M[3],order=M[4];
    function CS(c){return CSc[c]}
    var carve=!!(vs.river&&T.rch&&T.rch.length),top={v:v,cent:cent,f:f,vf:vf,RT:RT,CS:CS,relief:vs.relief};
    // M[5..11]: 위치, 선용 중심점, 삼각형·격자·국경·지각 인덱스. M[8]: 선 인덱스 수
    var pos=M[5],centPos=M[6],idx=M[7],li=M[8][0],bi=M[8][1],cbi=M[8][2],col=new Uint8Array(pos.length),TXK=new Uint8Array(v.length);
    v.forEach(function(p,i){if(vf[i].length===5)pents++;var cs=tp[i]=[];for(var k=ringStart[i];k<ringStart[i+1];k++)cs.push(cent[order[k]])});
    fillColors(cfg,col,T,v,vf,ringStart,vs);
    window.__hpPhase='river and line buffers';
    TXK.set(txClsAll(cfg,T,v.length));
    if(txOn(vs)||smoothView(vs))smoothRing(cfg,col,v.length,ringStart,tp,f,T,txOn(vs));
    var weights=txWeights(col.length/3,v.length,TXK,ringStart,order,f);
    var arrows=vs.flow&&vs.river?riverTris(cfg,T,cent,top).arr:[];
    var river=carve?riverRibbon(cfg,T,cent,top):{pos:new Float32Array(0),t:new Float32Array(0),s:null};
    // 바이옴 화면의 강: 타일 모서리를 따르는 직선
    var lines=null;if(carve){var bri=[];T.rch.forEach(function(c){for(var j=0;j<c.p.length-1;j++)bri.push(c.p[j],c.p[j+1])});lines=new Uint32Array(bri)}
    // buffers = MeshBuffers 계약(순수 데이터). retained 는 타일 선택·재색칠용으로 계산 쪽에 남는 값
    return {buffers:{positions:pos,normals:vs.relief?M[12]:null,indices:idx,colors:col,weights:weights,centers:centPos,
      gridIndex:M[9].slice(0,li),borderIndex:M[10].slice(0,bi),crustIndex:M[11].slice(0,cbi),
      river:{pos:river.pos,t:river.t,s:river.s||new Float32Array(river.t.length)},riverLines:lines,arrows:arrows.length?new Float32Array(arrows):null,
      carve:carve,pents:pents,ringStart:ringStart},
      retained:{CS:vs.relief?CS:null,RT:RT,tp:tp}}
  }
  // 생성: WorldConfig 로 월드를 만들고 화면에 필요한 데이터를 계산한다. 화면 객체·DOM 은 건드리지 않음
  // vs 는 메시·색 계산에 필요한 ViewState
  function generate(cfg,vs){
    var g=planetService.generate(cfg),m=planetService.getMesh(g.worldId,vs);
    return {snapshot:planetService.getWorldSnapshot(g.worldId),mesh:m.buffers,layer:m.layer,fingerprint:g.fingerprint};
  }
  // 표시: WorldSnapshot, MeshBuffers, LayerData, ViewState 만으로 THREE 객체·라벨·정보 패널을 만든다
  function present(S,M,L,vs){
    var carve=M.carve,view=vs.view,level=S.world.level,alpha=S.screen.lineAlpha;
    buildSeaLabels(S,vs);
    var geo=new THREE.BufferGeometry();
    geo.setIndex(new THREE.BufferAttribute(M.indices,1));
    geo.setAttribute('position',new THREE.BufferAttribute(M.positions,3));
    if(!vs.relief)geo.setAttribute('normal',geo.attributes.position);
    if(vs.relief)geo.setAttribute('normal',new THREE.BufferAttribute(M.normals,3));
    geo.setAttribute('color',new THREE.BufferAttribute(L.colors,3,true));
    geo.setAttribute('aWa',new THREE.BufferAttribute(M.weights[0],4,true));geo.setAttribute('aWb',new THREE.BufferAttribute(M.weights[1],4,true));geo.setAttribute('aWl',new THREE.BufferAttribute(M.weights[2],1,true));
    // __rsGeo 는 복사본이 아니라 geo 의 배열 그 자체 (소유자: geo, 읽는 쪽: render.js)
    window.__rsGeo={p:geo.attributes.position.array,c:geo.attributes.color.array,n:geo.attributes.normal.array,i:geo.index.array};var gm=new THREE.Mesh(geo,txMat(vs,level,S.screen.txDiv));gm.frustumCulled=false;globe.add(gm);window.__rsGeo.m=gm;
    // GL and BL share centAttr, whose array is freed after the first upload. Frustum culling would read it again
    // (computeBoundingSphere) and throw on the first frame, so both line meshes skip culling; they cover the whole globe anyway.
    var centAttr=new THREE.BufferAttribute(M.centers,3);centAttr.onUpload(function(){this.array=null});
    var lg=new THREE.BufferGeometry();lg.setAttribute('position',centAttr);lg.setIndex(new THREE.BufferAttribute(M.gridIndex,1));lg.index.onUpload(function(){this.array=null});
    GL=new THREE.LineSegments(lg,new THREE.LineBasicMaterial({color:0x000000,transparent:true,opacity:level>=48?alpha[0]:level>=32?alpha[1]:level>=16?alpha[2]:alpha[3]}));GL.visible=vs.showGrid;GL.frustumCulled=false;globe.add(GL);
    hasVec=view==='wind'||view==='cur';
    SCR={worldId:S.world.id,carve:carve};
    var bg=new THREE.BufferGeometry();bg.setAttribute('position',centAttr);bg.setIndex(new THREE.BufferAttribute(M.borderIndex,1));bg.index.onUpload(function(){this.array=null});
    BL=new THREE.LineSegments(bg,new THREE.LineBasicMaterial({color:0x000000,transparent:true,opacity:(view==='plate'||view==='crust')?alpha[4]:alpha[5]}));BL.visible=vs.showBord||view==='crust';BL.frustumCulled=false;globe.add(BL);
    var cg2=new THREE.BufferGeometry();cg2.setAttribute('position',centAttr);cg2.setIndex(new THREE.BufferAttribute(M.crustIndex,1));cg2.index.onUpload(function(){this.array=null});
    CBL=new THREE.LineSegments(cg2,new THREE.LineBasicMaterial({color:0x000000,transparent:true,opacity:alpha[6]}));CBL.visible=view==='crust';CBL.frustumCulled=false;globe.add(CBL);
    var cpos=M.river.pos,ct=M.river.t,cSd=M.river.s;
    var rg=new THREE.BufferGeometry();rg.setAttribute('position',new THREE.BufferAttribute(cpos,3));
    rg.setAttribute('aT',new THREE.BufferAttribute(ct,1));rg.setAttribute('aS',new THREE.BufferAttribute(cSd,1));rg.attributes.position.onUpload(function(){this.array=null});rg.attributes.aT.onUpload(function(){this.array=null});var rm=new THREE.Mesh(rg,riverMat(S.screen.riverHead));
    rm.userData.rs={p:cpos,t:ct,s:cSd};window.__rsR=rm;RM=rm;rm.visible=carve&&view!=='bio';globe.add(rm);
    window.__rsL=[GL,BL,CBL];[lg,bg,cg2].forEach(function(g,k){window.__rsL[k].userData.rs={p:centAttr.array,i:g.index.array}});
    // biome view: rivers as plain straight blue lines along the tile edges (no meander ribbon)
    BRL=null;if(carve){
      var brg=new THREE.BufferGeometry();brg.setAttribute('position',centAttr);brg.setIndex(new THREE.BufferAttribute(M.riverLines,1));
      BRL=new THREE.LineSegments(brg,new THREE.LineBasicMaterial({color:0x1565ff}));BRL.userData.rs={p:centAttr.array,i:brg.index.array};window.__rsL[3]=BRL;BRL.visible=view==='bio';BRL.frustumCulled=false;globe.add(BRL)}
    AM=null;window.__rsA=null;if(M.arrows){var ag=new THREE.BufferGeometry();ag.setAttribute('position',new THREE.BufferAttribute(M.arrows,3));ag.attributes.position.onUpload(function(){this.array=null});window.__rsA=null;var ap=ag.attributes.position.array;AM=new THREE.Mesh(ag,new THREE.MeshBasicMaterial({color:0xfff1a8,side:THREE.DoubleSide}));AM.visible=vs.flow&&vs.river;AM.userData.rs={p:ap};window.__rsA=AM;globe.add(AM)}
    setInfo(vs,L.info,S.world);glLost=false;window.__hpPhase='ready';
  }
  function buildNow(){
    window.__hpPhase='release previous scene';var fade=animating;animating=false;skipFn=null;animTok++;stage.classList.remove('gen');WC=makeWorldConfig();
    try{history.replaceState(null,'','#'+hashStr())}catch(e){}
    releaseScene();
    var vs=makeViewState(),g=generate(WC,vs);
    if(g.fingerprint)showFingerprint(g.fingerprint);
    present(g.snapshot,g.mesh,g.layer,vs);
    // 지도와 물감 지구본은 화면 크기에 맞춰 그때 조회하므로 present 밖에서 갱신
    paintLater();drawMap();
    if(fade)fadeIn();
  }


