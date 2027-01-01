  // ---------- 생성 지휘: 세계 만들기 → 지형 → 화면에 올리기 ----------
  function world(){
    // Plate morphology is a global, low-frequency structure. Build it on the same
    // half-resolution source used by the coarse terrain field, capped at the old
    // 64 grid so high-output maps do not become more expensive than v0.1.7.
    var plateF=Math.min(64,terrainCoarseLevel());
    var wk=seed+'|'+gkey()+'|plate-grid-'+plateF+'|leaf-merge-plate-velocity-continental-crust-v68-normal-alpha65-bio-sea-muted';MSF=G.mt;if(WORLD.key===wk){refreshFieldLattice(WORLD);return WORLD;}
    var top=WORLD_TOPO&&WORLD_TOPO.F===plateF?WORLD_TOPO:(WORLD_TOPO=(function(F){return {F:F,g:ico2(F)}})(plateF)),g0=top.g,rp=g0.v,m=rp.length,i,q;
    // 인접 그래프·판·지각·응력·격자는 Rust hp_generate_plates 가 한 번에 생성
    var mtm=CM_T[CRUST_MODE]?CRUST_MODE:1,mtp=Object.assign({},CM_T[mtm]);for(var mtk in mtp){var mdk='m'+mtm+'_'+mtk;if(mdk in DV)mtp[mtk]=DV[mdk]}
    var P=[seed,G.np,CRUST_MODE,DV.plateWob,CM_T[CRUST_MODE].share,CRUST_CELLS,CRUST_CORES,CRUST_SHAPE].concat(['coreMul','pure','plateW','alpha','jit','seamPen','seamR','terrPen','terrR','actB','edgeW','noise'].map(function(k){return mtp[k]}));
    // 판 계산에 들어가는 값이 지난번과 같으면(기온·강수·바다 비율 등만 변경) Rust 의 판 버퍼를 그대로 씀. 난수 상태는 계산 직후 값으로 맞춤
    var pkey=JSON.stringify([seed,plateF,P,CHG]),pa;
    if(PLATES&&PLATES.key===pkey){pa=PLATES.pa;window.__hpRust.hp_rng_swap(PLATES.rng)}
    else{
    PLATES=null;
    window.__hpRust.hp_rng_swap((seed+1)>>>0);
    var gr=rustF64('hp_world_plates',[__C,P,[__C[1414],__C[1415],__C[1416]]],2,function(f,p,o){f(plateF,p[0],__C.length,p[1],p[2],o)}),len=gr[0];
    var api=window.__hpRust,B=new Float64Array(api.memory.buffer,api.hp_plates_ptr(),len).slice(),NP=B[0],has=!!B[1],at=3;
    // 타일별 판 데이터는 Rust 버퍼에만 둔다. JS 는 화면·정보창이 읽는 판 목록(수십 개)만 만든다
    pa=[];at=3+23*m;
    for(q=0;q<NP;q++){var w=[B[at],B[at+1],B[at+2]],sp=B[at+3],o={w:w,s:sp,c:!!B[at+4],t:B[at+5],omega:[w[0]*sp,w[1]*sp,w[2]*sp],area:B[at+6],adjacent:[]},k=B[at+7];at+=8;
      for(i=0;i<k;i++)o.adjacent.push(B[at++]);pa.push(o)}
    var after=api.hp_rng_swap(0);api.hp_rng_swap(after);PLATES={key:pkey,pa:pa,rng:after};
    }
    WORLD={seed:seed,key:wk,pa:pa,rp:rp,m:m};
    // The coarse lattice is shared by hypsometry calibration and fine terrain generation.
    // This replaces a second 12,000-point field() sweep with one reusable low-resolution field.
    refreshFieldLattice(WORLD);
    return WORLD;
  }
  function terrain(v,f,cent,vf){
    var W=world(),n=v.length,K=f.length,i;
    sea=W.sea;
    RF.W=null;
    var nb;
    // 주소에 oldclim 이 있으면 침식용 1차 기후를 기존 방식으로 (비교용)
    window.__hpRust.hp_set_old_climate(/oldclim/.test(location.href)?1:0);
    // 지형 → 침식 → 기후·타일 → 강: 순서와 중간 배열은 Rust hp_world_run 이 맡는다. 여기서는 설정값을 한 번 넘기고 결과만 받는다
    var pl,stv,CI,CS,VT,VS,CK,CR,AC,obt,lcnt,SEA=1.5e300,CUT=2.5e300,RUNMM=3.5e300,LCNT=4.5e300;
    var HN=[DV.tHill,DV.tMt,DV.tPeak],dl,wd,cur,cuv,prn,huC,rcC,sstC,rrC,rainMM,RT={},q0,ht2,kind,T0,stems,lk,riv=[],tr,wv,rvw,prA;
    (function(){
      var L=W.coarse,q,sut=DV.sutN>0&&DV.sutH>0;
      var api=window.__hpRust,out;
      // 설정값 원본만 넘기면 격자 저장부터 지형 생성까지 Rust hp_run_terrain 이 맡는다
      var dv=DVS.map(function(x){return DV[x[1]]}),env=[level,seed,sea,G.sea,W.coarse.F,W.lo,W.hi,G.tmp,G.wet,erode?1:0,MSF,SUBS_MODE,G.eqh,OKLAT,W.m,W.pa.length,Math.pow(MSF,__C[1647]),n,K];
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
    WORLD.sea=sea;WORLD.sr=sea;
    DEPTHK=11000/Math.max( __C[1643],sea);var t1=sea+HN[0]*(1-sea),t2=sea+HN[1]*(1-sea),t3=sea+HN[2]*(1-sea);
    // 범람원 계산과 타일 배열 형 변환·묶기는 Rust hp_tile_pack. 묶음을 타일 보관소로 한 번 복사하고 뷰만 만든다
    var fpl;
    (function(){var api=window.__hpRust,tm=window.__hpTileMod||(window.__hpTileMod=new WebAssembly.Module(Uint8Array.from(atob(window.__HP_WASM_B64.tile),function(c){return c.charCodeAt(0)}))),x=new WebAssembly.Instance(tm,{}).exports;
      var size=api.hp_tile_pack(n,K,level),at=x.tile_alloc(size);
      new Uint8Array(x.memory.buffer,at,size).set(new Uint8Array(api.memory.buffer,api.hp_tile_pack_ptr(),size));
      var NAMES="obt dl VT VS CK CR CI CS AC cur prn lk stv ht2 pl rvw fpl wv rrC rainMM q0 sstC huC rcC kind huS".split(" "),tb=new Uint32Array(api.memory.buffer,api.hp_tile_pack_table(),3*NAMES.length),A={};
      NAMES.forEach(function(k,i){var T=[Uint8Array,Int32Array,Float32Array][tb[3*i+2]];A[k]=new T(x.memory.buffer,at+tb[3*i],tb[3*i+1])});
      obt=A.obt;dl=A.dl;VT=A.VT;VS=A.VS;CK=A.CK;CR=A.CR;CI=A.CI;CS=A.CS;AC=A.AC;cur=A.cur;prn=A.prn;lk=A.lk;stv=A.stv;ht2=A.ht2;pl=A.pl;rvw=A.rvw;fpl=A.fpl;wv=A.wv;rrC=A.rrC;rainMM=A.rainMM;q0=A.q0;sstC=A.sstC;huC=A.huC;rcC=A.rcC;kind=A.kind;RT.huS=A.huS;})();
     window.__hpStat={ht:ht2,st:stv,sea:sea,nb:nb,ob:obt};
     var result={ob:obt,nbr:nb,dl:dl,vo:VT,vs:VS,ck:CK,cr:CR,cc:CI,cs:CS,ac:AC,cu:cur,cuv:cuv,wd:wd,pr:prn,lk:lk,t:[t1,t2,t3],st:stv,ht:ht2,pl:pl,rw:rvw,rch:stems,fp:fpl,gw:wv,rr:rrC,rm:rainMM,q0:q0,rmK:G.wet+'|'+v.length,huS:RT.huS,sst:sstC,   // final ocean solve already used the final land/sea mask; no mismatch cleanup is needed
      hu:huC,rc:rcC,T:T0,kind:kind,};
     // 한 칸씩만 읽는 배열은 복사하지 않고 Rust World 저장소를 바로 읽음
     (function(M){var x=window.__hpRust,I="pl stv gtv crust CI CS VT VS CK CR AC obt h0 wd cur cuv so sstC pr huC rcC prn rrC rainMM huS q0 rw land dist ch rv acc dl ht2 kind lk prA wv rvw tr gtopo gouts riv T0 recv order".split(" ");Object.keys(M).forEach(function(k){var n=I.indexOf(M[k]);Object.defineProperty(result,k,{enumerable:true,configurable:true,get:function(){var T=[Uint8Array,Int32Array,Float32Array,Float64Array][x.hp_world_kind(n)];return Float64Array.from(new T(x.memory.buffer,x.hp_world_col(n),x.hp_world_len(n)))}})})})({tr:"tr"});
    if(/[?&#]fp\b/.test(location.href))fingerprint(result);return result;
  }
  // 색 선택과 꼭짓점 색 채우기는 Rust hp_vert_colors. 아직 옮기지 않은 화면만 colOf 색을 넘긴다
  function fillColors(col,T,v,vf,ringStart){
    var n=v.length,mode=viewBelt?1:viewCrust?2:viewPlate?3:viewPlateType?4:0,I=new Float64Array(7*n),rgb=new Float64Array(3*n),i;
    // 기본 지형 화면은 Rust 가 만든 타일 색 배열을 통째로 넘긴다 (타일마다 colOf 를 부르지 않음)
    var plain=!mode&&!(viewWet||viewRain||viewCur||viewWind||viewBio||viewStress||viewTemp||viewHeat);
    if(plain){tileCol(T,0);rgb.set(T.tcol.subarray?T.tcol.subarray(0,3*n):T.tcol.slice(0,3*n))}
    for(i=0;i<n;i++){I.set([T.pl[i],T.ob?T.ob[i]:0,T.kind[i],T.cs?T.cs[i]:0,T.cc?T.cc[i]:-1,mode===4&&WORLD.pa[T.pl[i]].c?1:0,vf[i].length===5?1:0],7*i);
      if(!plain&&!mode&&!(showPent&&vf[i].length===5))rgb.set(colOf(T,i,v[i],vf[i]),3*i)}
    col.set(rustF64('hp_vert_colors',[I,rgb,ringStart],3*(n+ringStart[n]),function(f,p,o){f(p[0],p[1],p[2],n,mode,showPent? __C[13]:0,o)}));
  }
  // 메시 위치·인덱스·선·법선은 Rust hp_mesh_buffers 한 번으로 만들고, 여기서는 완성된 배열을 복사만 한다
  function meshBuffers(T,f,n,rlx){
    var x=window.__hpRust,m=f.length,i,pf=x.hp_alloc_u32(3*m),pw=x.hp_alloc_u8(n),pq=x.hp_alloc_f64(6);
    var F=new Uint32Array(x.memory.buffer,pf,3*m),W=new Uint8Array(x.memory.buffer,pw,n);
    for(i=0;i<m;i++)F.set(f[i],3*i);for(i=0;i<n;i++)W[i]=T.kind[i]<2||T.lk[i]?1:0;new Float64Array(x.memory.buffer,pq,6).set(__C.slice(1917,1923));
    x.hp_mesh_buffers(n,m,rlx?1:0,sea,seed>>>0,T.cc?1:0,pf,pw,pq);
    x.hp_free_u32(pf,3*m);x.hp_free_u8(pw,n);x.hp_free_f64(pq,6);
    var K=[Uint32Array,Float32Array,Float32Array,Float32Array,Uint32Array,Float32Array,Float32Array,Uint32Array,Uint32Array,Uint32Array,Uint32Array,Uint32Array,Float32Array];
    return K.map(function(C,j){return new C(x.memory.buffer,x.hp_mesh_buf(j),x.hp_mesh_len(j)).slice()})}
  function buildNow(){
    window.__hpPhase='release previous scene';var fade=animating;animating=false;skipFn=null;animTok++;stage.classList.remove('gen');var ck0=level+'|'+seed+'|'+erode+'|'+jit+'|'+gkey(),gk0=level+'|'+jit+'|'+(jit?seed:0);
    // Drop stale CPU-side terrain caches before allocating the next world.
    if(CK!==ck0){CT=null;CK=''}if(PC&&PC.k!==gk0)PC=null;
    try{history.replaceState(null,'','#'+hashStr())}catch(e){}
    // Remove objects through Three.js APIs so parent links and GPU resources are released correctly.
    fadeToken++;while(globe.children.length){var o=globe.children[globe.children.length-1];globe.remove(o);if(o.geometry)o.geometry.dispose();if(o.material){if(Array.isArray(o.material))o.material.forEach(function(m){m.dispose()});else o.material.dispose()}}
    hl=null;LAST=null;GL=BL=CBL=RM=AM=null;document.getElementById('sel').innerHTML='';
    window.__hpPhase='icosphere topology';var gk=gk0,GH=GCH&&GCH.k===gk?GCH:null;
    if(!GH)GCH=null;
    // The index topology is independent of seed and jitter. Keep the expensive
    // icosphere face table, polar-safe base vertices and vertex-to-face incidence
    // separate from the seed-specific jittered positions and tile centroids.
    var BT=BASE_TOPO_CACHE&&BASE_TOPO_CACHE.level===level?BASE_TOPO_CACHE:null;
    // 극 보정·흔들기·타일 중심은 Rust hp_grid_prep 이 계산. JS 는 결과를 읽기만 한다
    var G0=GH||(function(){var x=window.__hpRust;x.hp_grid_prep(level,jit?1:0,seed);
      function buf(i){return new Float64Array(x.memory.buffer,x.hp_grid_ptr(i),x.hp_grid_len(i))}
      function pts(i){var a=buf(i),o=new Array(a.length/3),k;for(k=0;k<o.length;k++)o[k]=[a[3*k],a[3*k+1],a[3*k+2]];return o}
      function own(i){var a=buf(i);return window.__hpOwn3(a,a.length/3)}
      var f=BT&&BT.f;
      if(!f){var Q=new Uint32Array(x.memory.buffer,x.hp_grid_faces(),x.hp_grid_len(2));f=new Array(Q.length/3);for(var q=0;q<f.length;q++)f[q]=[Q[3*q],Q[3*q+1],Q[3*q+2]]}
      var v0=own(0),cent=pts(2),vf=BT&&BT.vf;
      if(!vf){var n=v0.length,V=new Uint32Array(x.memory.buffer,x.hp_grid_vf(),n+1+3*f.length),i,j,r;vf=new Array(n);
        for(i=0;i<n;i++){r=vf[i]=[];for(j=V[i];j<V[i+1];j++)r.push(V[n+1+j])}}
      return {k:gk,f:f,v0:v0,v:jit?pts(1):v0,cent:cent,cent0:jit?pts(3):cent,vf:vf}})();
    var f=G0.f,v0=G0.v0,v=G0.v,cent=G0.cent;
    if(!BT)BASE_TOPO_CACHE=BT={level:level,f:f,vf:G0.vf};
    var vf=G0.vf;if(!BT.vf)BT.vf=vf;
    if(!GH){cent.forEach(function(c,k){c.id=k});
    GCH=G0}
    window.__hpPhase='terrain simulation';
    // Each tile is a fan: one centre plus its unique ring vertices, shared only within that tile.
    // This avoids repeating centre/ring positions for every triangle as the old non-indexed mesh did.
    var NT=3*f.length,pos=new Float32Array((v.length+NT)*3),col=new Uint8Array((v.length+NT)*3),TXK=new Uint8Array(v.length),idx=new Uint32Array(NT*3),
      gridIdx=new Uint32Array(NT),borderIdx=new Uint32Array(NT),crustIdx=new Uint32Array(NT),centPos=new Float32Array(f.length*3),
      tp=[],ringStart=new Uint32Array(v.length+1),ri=0,ii=0,li=0,bi=0,cbi=0,pents=0,ck=ck0,T;
    if(PC&&PC.k!==gk)PC=null;
    if(CK===ck&&CT)T=CT;else{CT=null;CK=ck;T=CT=terrain(v0,f,G0.cent0,vf)}
      T.vp=v=window.__hpPts(v);
    T.vv=v;if(T.bioK!==G.tmp+'|'+G.wet){T.bio=window.__hpOwn(bioMap(T,v,f,vf));T.bioK=G.tmp+'|'+G.wet}buildSeaLabels(T,v);
    window.__hpPhase='mesh buffers';RLX=relief&&!viewWind&&!viewCur&&!viewCrust;
    // Smoothing is only used by raised terrain. Flat/vector views need neither copies nor neighbour passes.
    var n9=v.length;
    var M=meshBuffers(T,f,n9,RLX);
    ringStart.set(M[0]);T.hs=RLX?window.__hpOwn(M[1]):null;var RT=RLX?M[2]:null,CSc=M[3],order=M[4];
    function CS(c){return CSc[c]}
    CORR=function(c){return RLX?CS(c)- __C[1884]:1};
    pos.set(M[5]);centPos.set(M[6]);idx.set(M[7]);li=M[8][0];bi=M[8][1];cbi=M[8][2];gridIdx.set(M[9]);borderIdx.set(M[10]);crustIdx.set(M[11]);
    var carve=!!(riverVisible()&&T.rch&&T.rch.length);
    v.forEach(function(p,i){if(vf[i].length===5)pents++;var cs=tp[i]=[];for(var k=ringStart[i];k<ringStart[i+1];k++)cs.push(cent[order[k]])});
    fillColors(col,T,v,vf,ringStart);
    window.__hpPhase='river and line buffers';
    var cpos=new Float32Array(0),ct=new Float32Array(0),cSd=null;
    // Keep the main tile buffers in place: avoid allocating/copying full-size P9/C9/T9 arrays.
    
    var geo=new THREE.BufferGeometry();
    geo.setIndex(new THREE.BufferAttribute(idx,1));
    geo.setAttribute('position',new THREE.BufferAttribute(pos,3));
    if(!RLX)geo.setAttribute('normal',geo.attributes.position);
    if(RLX)geo.setAttribute('normal',new THREE.BufferAttribute(M[12],3));
    TXK.set(txClsAll(T,v.length));
    if(txOn()||smoothView())smoothRing(col,v.length,ringStart,tp,f,T,txOn());geo.setAttribute('color',new THREE.BufferAttribute(col,3,true));txWeights(geo,col.length/3,v.length,TXK,ringStart,order,f);
    geo.attributes.position.onUpload(function(){this.array=null});if(geo.attributes.normal&&geo.attributes.normal!==geo.attributes.position)geo.attributes.normal.onUpload(function(){this.array=null});geo.index.onUpload(function(){this.array=null});
    window.__rsGeo={p:geo.attributes.position.array.slice(),c:geo.attributes.color.array.slice(),n:geo.attributes.normal.array.slice(),i:geo.index.array.slice()};var gm=new THREE.Mesh(geo,txMat());gm.frustumCulled=false;globe.add(gm);window.__rsGeo.m=gm;
    // GL and BL share centAttr, whose array is freed after the first upload. Frustum culling would read it again
    // (computeBoundingSphere) and throw on the first frame, so both line meshes skip culling; they cover the whole globe anyway.
    var centAttr=new THREE.BufferAttribute(centPos,3);centAttr.onUpload(function(){this.array=null});
    var lg=new THREE.BufferGeometry();lg.setAttribute('position',centAttr);lg.setIndex(new THREE.BufferAttribute(gridIdx.subarray(0,li),1));lg.index.onUpload(function(){this.array=null});
    GL=new THREE.LineSegments(lg,new THREE.LineBasicMaterial({color:0x000000,transparent:true,opacity:level>=48? __C[1895]:level>=32? __C[1896]:level>=16? __C[1897]: __C[1898]}));GL.visible=showGrid;GL.frustumCulled=false;globe.add(GL);
    var rp=(showFlow&&riverVisible())?riverTris(T,cent):{arr:[]};
    hasVec=!!(viewWind||viewCur);
    paintLater();LAST={ringStart:ringStart,tp:tp,f:f,T:T,vf:vf,v:v,cent:cent,carve:carve,RT:RT,CSf:RLX?CS:null,tw:null};
    var bg=new THREE.BufferGeometry();bg.setAttribute('position',centAttr);bg.setIndex(new THREE.BufferAttribute(borderIdx.subarray(0,bi),1));bg.index.onUpload(function(){this.array=null});
    BL=new THREE.LineSegments(bg,new THREE.LineBasicMaterial({color:0x000000,transparent:true,opacity:(viewPlate||viewCrust)? __C[1899]: __C[1900]}));BL.visible=showBord||viewCrust;BL.frustumCulled=false;globe.add(BL);
    var cg2=new THREE.BufferGeometry();cg2.setAttribute('position',centAttr);cg2.setIndex(new THREE.BufferAttribute(crustIdx.subarray(0,cbi),1));cg2.index.onUpload(function(){this.array=null});
    CBL=new THREE.LineSegments(cg2,new THREE.LineBasicMaterial({color:0x000000,transparent:true,opacity: __C[1901]}));CBL.visible=viewCrust;CBL.frustumCulled=false;globe.add(CBL);
    if(carve){var RB=riverRibbon(T,cent,{v:v,cent:cent,f:f,vf:vf,RT:RT,CS:CS});cpos=RB.pos;ct=RB.t;cSd=RB.s}
    var rg=new THREE.BufferGeometry();rg.setAttribute('position',new THREE.BufferAttribute(cpos,3));
    rg.setAttribute('aT',new THREE.BufferAttribute(ct,1));rg.setAttribute('aS',new THREE.BufferAttribute(cSd||new Float32Array(ct.length),1));rg.attributes.position.onUpload(function(){this.array=null});rg.attributes.aT.onUpload(function(){this.array=null});var rm=new THREE.Mesh(rg,riverMat());
    rm.userData.rs={p:cpos,t:ct,s:cSd||new Float32Array(ct.length)};window.__rsR=rm;RM=rm;rm.visible=carve&&!viewBio;globe.add(rm);
    window.__rsL=[GL,BL,CBL];[lg,bg,cg2].forEach(function(g,k){window.__rsL[k].userData.rs={p:centAttr.array,i:g.index.array}});
    // biome view: rivers as plain straight blue lines along the tile edges (no meander ribbon)
    BRL=null;if(carve){var bri=[];T.rch.forEach(function(c){for(var j=0;j<c.p.length-1;j++)bri.push(c.p[j],c.p[j+1])});
      var brg=new THREE.BufferGeometry();brg.setAttribute('position',centAttr);brg.setIndex(new THREE.BufferAttribute(new Uint32Array(bri),1));
      BRL=new THREE.LineSegments(brg,new THREE.LineBasicMaterial({color:0x1565ff}));BRL.userData.rs={p:centAttr.array,i:brg.index.array};window.__rsL[3]=BRL;BRL.visible=viewBio;BRL.frustumCulled=false;globe.add(BRL)}
    AM=null;window.__rsA=null;if(rp.arr.length){var ag=new THREE.BufferGeometry();ag.setAttribute('position',new THREE.BufferAttribute(new Float32Array(rp.arr),3));ag.attributes.position.onUpload(function(){this.array=null});window.__rsA=null;var ap=ag.attributes.position.array;AM=new THREE.Mesh(ag,new THREE.MeshBasicMaterial({color:0xfff1a8,side:THREE.DoubleSide}));AM.visible=showFlow&&riverVisible();AM.userData.rs={p:ap};window.__rsA=AM;globe.add(AM)}
    PC={k:gk,tp:tp};LAST.nt=v.length;LAST.pe=pents;setInfo();glLost=false;window.__hpPhase='ready';
    if(fade)fadeIn();
  }
