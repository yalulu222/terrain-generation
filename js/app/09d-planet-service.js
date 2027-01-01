  // ---------- PlanetService: 화면 코드가 planet 데이터를 조회하는 창구 ----------
  // 지금은 동기 호출. Worker 로 옮길 때는 서비스 구현만 바꾸는 것이 목표
  class PlanetService{
    constructor(wasmBridge){this.wasm=wasmBridge}
    generate(cfg){return this.wasm.generate(cfg)}
    getMesh(worldId,vs){return this.wasm.getMesh(worldId,vs)}
    getTilePosition(worldId,tileId){return this.wasm.getTilePosition(worldId,tileId)}
    getTileInfo(worldId,tileId){return this.wasm.getTileInfo(worldId,tileId)}
    getLayer(worldId,vs){return this.wasm.getLayer(worldId,vs)}
    getWorldSnapshot(worldId){return this.wasm.getWorldSnapshot(worldId)}
    getBiomeStats(worldId){return this.wasm.getBiomeStats(worldId)}
    getClimateReport(worldId){return this.wasm.getClimateReport(worldId)}
    getLandStats(worldId){return this.wasm.getLandStats(worldId)}
    getDensity(worldId,key,range){return this.wasm.getDensity(worldId,key,range)}
    getMapTiles(worldId,vs){return this.wasm.getMapTiles(worldId,vs)}
    getPlateCounts(worldId){return this.wasm.getPlateCounts(worldId)}
    pickTile(worldId,origin,dir){return this.wasm.pickTile(worldId,origin,dir)}
    getTileMesh(worldId,tileId,lift){return this.wasm.getTileMesh(worldId,tileId,lift)}
    renderMap(worldId,opt){return this.wasm.renderMap(worldId,opt)}
    getMapRivers(worldId,wScale,thin){return this.wasm.getMapRivers(worldId,wScale,thin)}
    preparePick(worldId){return this.wasm.preparePick(worldId)}
    getWorldId(){return this.wasm.getWorldId()}
    getNeighbors(worldId,tileId){return this.wasm.getNeighbors(worldId,tileId)}
    getRampColor(kind,value){return this.wasm.getRampColor(kind,value)}
  }
  // 상주 월드는 하나. 다른(이전) worldId 조회는 STALE_WORLD 로 거부
  function activeWorld(worldId){if(!LAST||LAST.worldId!==worldId){var e=new Error('STALE_WORLD: '+worldId);e.code='STALE_WORLD';throw e}return LAST}
  // 기존 WASM 조회를 모아 TileInfo(HTML 이 아닌 일반 값)로 돌려준다
  var planetBridge={
    // 새 월드를 만들어 활성 월드로 둔다
    generate:function(cfg){var keys=worldKeys(cfg);
      // Drop stale CPU-side terrain caches before allocating the next world.
      if(CK!==keys.key){CT=null;CK=''}if(PC&&PC.k!==keys.topoKey)PC=null;
      var W=generateWorld(cfg);
      LAST={worldId:W.worldId,config:W.config,f:W.f,vf:W.vf,v:W.v,cent:W.cent,T:W.T,topoKey:W.topoKey};
      return {worldId:W.worldId,fingerprint:W.T.fpText||''}},
    // 활성 월드의 MeshBuffers 와 그 색(LayerData). 선택·재색칠에 쓰는 값은 여기(planet 쪽)에 남긴다
    getMesh:function(worldId,vs){activeWorld(worldId);var D=buildMeshData(LAST.config,LAST,vs),M=D.buffers;
      Object.assign(LAST,{ringStart:M.ringStart,tp:D.retained.tp,carve:M.carve,RT:D.retained.RT,CSf:D.retained.CS,nt:LAST.v.length,pe:M.pents,colorCache:null});
      PC={k:LAST.topoKey,tp:LAST.tp};
      return {buffers:M,layer:{view:vs.view,colors:M.colors,info:layerInfo(worldId,vs)}}},
    getTilePosition:function(worldId,i){activeWorld(worldId);return LAST.v[i].slice()},
    getPlateCounts:function(worldId){activeWorld(worldId);var pa=LAST.T.world.plates,land=pa.filter(function(p){return p.c}).length;return {land:land,ocean:pa.length-land}},
    // 바이옴별 타일 수. 월드가 없으면 total 0
    getBiomeStats:function(worldId){if(LAST||worldId)activeWorld(worldId);var b=LAST&&LAST.T&&LAST.T.bio,C=rustF64('hp_bio_count',[b||[]],BIO.length+1,function(f,p,q){f(p[0],b?b.length:0,BIO.length,q)});
      return {counts:Array.from(C.subarray(0,BIO.length)),total:C[BIO.length]}},
    getClimateReport:function(worldId){activeWorld(worldId);return report(LAST.T)},
    getLandStats:function(worldId){if(LAST||worldId)activeWorld(worldId);return LAST&&LAST.T&&LAST.T.vv?landDist(LAST.T):null},
    // 화면이 읽는 타일 값의 복사본. 월드마다 한 번 만들고 LAST 와 함께 버려짐. 정보창·지도 이름·지도 강이 쓰는 필드만 담음
    getWorldSnapshot:function(worldId){activeWorld(worldId);if(LAST.snapshot)return LAST.snapshot;
      var T=LAST.T,s={world:{id:T.world.id,sea:T.world.sea,depthK:T.world.depthK,level:LAST.config.level,seed:LAST.config.seed},pent:Uint8Array.from(LAST.vf,function(f){return f.length===5?1:0}),
        plates:T.world.plates.map(function(p){return {c:!!p.c}}),
        sinfo:(T.sinfo||[]).map(function(q){return {name:q.name,cls:q.cls,wshare:q.wshare,center:q.center,pos:LAST.v[q.center].slice()}}),
        linfo:(T.linfo||[]).map(function(q){return {name:q.name,cls:q.cls,center:q.center,pos:LAST.v[q.center].slice()}}),
        riverT:T.T,rivers:(T.rch||[]).map(function(c){return {p:c.p.slice(),a:c.a.slice(),s:c.s.slice()}})};
      'kind lk ck vo vs dl bio ln ht pl cr tr sst sr sd q0'.split(' ').forEach(function(k){if(T[k])s[k]=T[k].slice()});
      // 장면을 만들 때 쓰는 설정 상수
      var C=LAST.config.C;s.screen={lineAlpha:C.slice(1895,1902),txDiv:C[1923],riverHead:C[1951]};
      return LAST.snapshot=s},
    // 색 전용 갱신용. vs 는 ViewState
    getLayer:function(worldId,vs){activeWorld(worldId);return {view:vs.view,colors:computeLayer(vs,LAST.T),info:layerInfo(worldId,vs)}},
    // 분포 그래프의 수치(곡선·중앙값·평균). 그릴 값이 없으면 null. range={lo,hi,sqrt}
    getDensity:function(worldId,key,range){if(LAST||worldId)activeWorld(worldId);var T=LAST&&LAST.T;if(!T||!T.vv)return null;if(key==='ss'&&!T.sst)return null;
      T.kd=T.kd||{};var ck=key+'|'+LAST.config.G.wet+'|'+LAST.config.G.tmp;return T.kd[ck]||(T.kd[ck]=densityStats(LAST.config,T,key,range))},
    // 지도 한 장에 필요한 타일 값. 색은 vs 를 따르므로 그릴 때마다 새로 만듦
    getMapTiles:function(worldId,vs){activeWorld(worldId);var T=LAST.T,v=LAST.v,vf=LAST.vf,n=v.length,i,col=new Float64Array(3*n),lk=new Float64Array(n),off=[0],adj=[];
      for(i=0;i<n;i++){var c=colOf(LAST.config,vs,T,i,v[i],vf[i]);col[3*i]=c[0];col[3*i+1]=c[1];col[3*i+2]=c[2];lk[i]=T.lk[i]?1:0;adj.push.apply(adj,T.bnb[i]);off.push(adj.length)}
      return {col:col,kind:T.kind.slice(),lk:lk,ht:T.ht.slice(),off:off,adj:adj}},
    // 광선(globe 좌표)이 닿는 타일. 구에 먼저 맞춘 뒤 실제 지형 삼각형으로 다시 고름. 없으면 -1
    pickTile:function(worldId,o,d){activeWorld(worldId);this.preparePick(worldId);
      var x=window.__hpRust,RT=LAST.RT,b=o[0]*d[0]+o[1]*d[1]+o[2]*d[2],oo=o[0]*o[0]+o[1]*o[1]+o[2]*o[2],r2=LAST.config.C[1963],best=-1,it;
      // 구에 맞춘 타일의 높이로 반지름을 고쳐 다시 맞춤 (확대한 산에서 중요)
      for(it=0;it<3;it++){var ds=b*b-oo+r2;if(ds<0)break;var t=-b-Math.sqrt(ds),px=o[0]+d[0]*t,py=o[1]+d[1]*t,pz=o[2]+d[2]*t,len=Math.hypot(px,py,pz);
        best=x.hp_pick_walk(px/len,py/len,pz/len,best);
        if(!RT)break;var rr=RT[best]*RT[best];if(Math.abs(rr-r2)<LAST.config.C[1964])break;r2=rr}
      if(best<0||!LAST.CSf)return best;
      var seen={},q=[best],cand=[best],h,hit=-1,bt=LAST.config.C[1966],E=window.__hpE,self=this;seen[best]=1;
      for(h=0;h<2;h++){var nq=[];q.forEach(function(a){self.getNeighbors(worldId,a).forEach(function(y){if(!seen[y]){seen[y]=1;nq.push(y);cand.push(y)}})});q=nq}
      cand.forEach(function(id){var m=LAST.tp[id].length,mesh=self.getTileMesh(worldId,id,0),B=new Float64Array(E.memory.buffer,E.buf(),256),th;
        B.set(o.concat(d,mesh.center,mesh.ring));th=E.ray_fan(m,LAST.config.C[1965],bt);if(th<bt){bt=th;hit=id}});
      return hit>=0?hit:best},
    // 타일 하나의 중심과 둘레 꼭짓점(지형 높이 반영). lift 는 표면 위로 띄우는 양
    getTileMesh:function(worldId,i,lift){activeWorld(worldId);var L=LAST,tp=L.tp[i],ring=[],k,r,d;if(lift===undefined)lift=.0005;
      for(k=0;k<tp.length;k++){d=tp[k];r=(L.CSf?L.CSf(d.id):1)+lift;ring.push(d[0]*r,d[1]*r,d[2]*r)}
      var rc=(L.RT?L.RT[i]:1)+lift,p=L.v[i];return {center:[p[0]*rc,p[1]*rc,p[2]*rc],ring:ring}},
    // 지도 한 장의 픽셀(RGBA 복사본). opt={width,height,equirect,shade,view(ViewState)}
    renderMap:function(worldId,opt){activeWorld(worldId);var api=window.__hpRust,v=LAST.v,n=v.length,W=opt.width,H=opt.height,v3=new Float64Array(3*n),i,m=this.getMapTiles(worldId,opt.view);
      if(!api||!api.hp_map_image)throw new Error('hp_map_image: Rust 커널을 쓸 수 없음');
      for(i=0;i<n;i++)v3.set(v[i],3*i);
      var ins=[v3,m.col,m.kind,m.lk,m.ht,m.off,m.adj,LAST.config.C.slice(1979,2005)],ps=ins.map(function(a){return api.hp_alloc_f64(a.length||1)}),po=api.hp_alloc_u8(4*W*H);
      ins.forEach(function(a,k){new Float64Array(api.memory.buffer,ps[k],a.length).set(a)});
      api.hp_map_image.apply(null,ps.concat([opt.shade?1:0,opt.equirect?1:0,W,H,LAST.config.seed>>>0,m.adj.length,n,po]));
      var rgba=new Uint8ClampedArray(api.memory.buffer,po,4*W*H).slice();
      ins.forEach(function(a,k){api.hp_free_f64(ps[k],a.length||1)});api.hp_free_u8(po,4*W*H);
      return rgba},
    // 지도에 그릴 강 곡선. points 는 [경도,위도,굵기] 반복, lengths 는 강별 점 수. 강이 없으면 null
    getMapRivers:function(worldId,wScale,thin){activeWorld(worldId);var S=this.getWorldSnapshot(worldId),cent=LAST.cent,chains=S.rivers.filter(function(c){return c.p.length>=2}),start=[0],ids=[],acc=[],sz=[],q=0,i,n=cent.length,c3=new Float64Array(3*n);
      if(!chains.length)return null;
      chains.forEach(function(c){for(var j=0;j<c.p.length;j++){ids.push(c.p[j]);acc.push(c.a[j]);sz.push(c.s[j])}start.push(ids.length);q+=(c.p.length-1)*5+1});
      for(i=0;i<n;i++)c3.set(cent[i],3*i);
      var R=rustF64('hp_map_rivers',[c3,start,ids,acc,sz],3*q,function(fn,p,o){fn.apply(null,p.concat([S.riverT,LAST.config.level,thin?0:1,wScale,LAST.config.seed>>>0,n,chains.length,ids.length,q,o]))});
      return {points:R,lengths:chains.map(function(c){return (c.p.length-1)*5+1})}},
    // 타일 선택용 데이터를 WASM 에 올림 (월드마다 한 번)
    preparePick:function(worldId){activeWorld(worldId);var x=window.__hpRust,v=LAST.v;if(x.pickV===v&&x.pickId===LAST.worldId)return;
      tileStore(LAST.T,v,LAST.T.bnb);x.hp_pick_set(x.hp_store_ptr(28),x.hp_store_ptr(7),x.hp_store_ptr(8),v.length,x.hp_store_len(8));x.pickV=v;x.pickId=LAST.worldId},
    // 범례의 색 눈금 한 점. kind='tempColOf'|'humColOf'|'rainCol'
    getRampColor:function(kind,x){return {tempColOf:tempColOf,humColOf:humColOf,rainCol:rainCol}[kind](x)},
    // 현재 표시 중인 월드 데이터의 식별자. 같은 데이터를 다시 그리면 그대로, 새로 생성하면 바뀜. 없으면 0
    getWorldId:function(){return LAST?LAST.worldId:0},
    getNeighbors:function(worldId,i){activeWorld(worldId);return Array.from(LAST.T.bnb[i])},
    getTileInfo:function(worldId,i){activeWorld(worldId);var T=LAST.T,p=LAST.v[i],land=T.kind[i]>1&&!T.lk[i];
      var c=T.clm&&T.clm[i];
      return {tileId:i,
        landClass:T.kind[i]>1?lc5(T,i):null,
        glacier:glacSea(LAST.config,T,i,p),
        river:T.kind[i]>1||T.lk[i]?readRiver(T,i):null,
        lake:T.lk[i]?lakeSim(LAST.config,T,i):null,
        temperature:{value:tempOf(LAST.config,T,i,p),warmest:c&&c.Tw>-90?c.Tw:null,coldest:c&&c.Tw>-90?c.Tc:null},
        humidity:{value:humField(T)[i],recycled:T.rc?T.rc[i]:0},
        rain:rainField(LAST.config,T)[i],
        biome:land&&T.bio?readBiome(LAST.config,T,i,p):null}}
  };
  var planetService=new PlanetService(planetBridge);
  // 분포 그래프가 있는 화면과 그 항목, 항목별 범위
  var DENSITY_VIEWS={heat:['hh','hm'],stress:['st'],wind:['wd'],cur:['cu','ss'],wet:['hu'],rain:['rn'],bio:['bt','bm']},
    DENSITY_RANGE={hm:{lo:0},rn:{lo:0,sqrt:true},bm:{lo:0,hi:100}};
  // planet 쪽: vs 화면의 범례·분포 그래프가 쓰는 값만 계산 (LayerData.info)
  function layerInfo(worldId,vs){var view=vs.view,env=vs.env,I={},br=planetBridge;
    if(view==='plateType')I.plates=br.getPlateCounts(worldId);
    var ramp=LEGEND_STOPS[view];if(ramp)I.ramp=ramp[1].map(function(x){return br.getRampColor(ramp[0],x)});
    if(view==='bio'&&!env)I.biomes=br.getBiomeStats(worldId);
    if(env==='res')I.report=br.getClimateReport(worldId);
    var keys=view==='bio'&&env?null:DENSITY_VIEWS[view];
    // 그래프 계산이 실패하면 그래프만 빠진다
    if(keys)try{
      if(view==='heat'){I.land=br.getLandStats(worldId);I.sea=LAST.T.world.sea}
      var D={};keys.forEach(function(k){D[k]=br.getDensity(worldId,k,DENSITY_RANGE[k]||{})});
      I.density=D;I.binOffset=LAST.config.C[1927];
    }catch(e){delete I.density}
    return I}
  // planet 쪽: 분포 그래프에 넣을 값 묶음
  function densityValues(T,key){
    function land(fn){return kdeVals(T,kL(T),fn)}function sea_(fn){return kdeVals(T,kS(T),fn)}function both(fn){return [land(fn),sea_(fn)]}
    var h,r;
    switch(key){
      case 'hh':return both(function(i){return T.ht[i]});
      case 'hm':return [land(function(i){return elevM(LAST.config,T,T.ht[i])})];
      case 'st':return both(function(i){return Math.abs(T.st[i])>=.01?T.st[i]:NaN});
      case 'wd':return both(function(i){var w=T.wd[i];return w?Math.hypot(w[0],w[1],w[2]):NaN});
      case 'cu':return [sea_(function(i){return T.cu[i]})];
      case 'ss':return [sea_(function(i){return T.sst[i]>-50?T.sst[i]:NaN})];
      case 'hu':h=humField(T);return both(function(i){return h[i]});
      case 'rn':r=rainField(LAST.config,T);return both(function(i){return r[i]});
      case 'bt':return [land(function(i){return climate(LAST.config,T,i,T.vv[i]).t})];
      case 'bm':return [land(function(i){return climate(LAST.config,T,i,T.vv[i]).mi*100})];
    }
    throw new Error('알 수 없는 분포: '+key)}
  // 범위·밀도 계산은 Rust(hp_density). 여기서는 값만 모아 넘긴다
  function densityStats(cfg,T,key,o){var f=o.sqrt?Math.sqrt:function(x){return x},t=[],v=[],off=[0],ks=[];
    densityValues(T,key).forEach(function(a,k){if(!a.length)return;a.forEach(function(x){v.push(x);t.push(f(x))});off.push(v.length);ks.push(k)});
    if(!ks.length)return null;
    var R=rustF64('hp_density',[t,v,off],4+162*ks.length,function(fn,p,out){fn(p[0],p[1],p[2],ks.length,o.lo!=null?f(o.lo):NaN,o.hi!=null?f(o.hi):NaN,cfg.C[1924],cfg.C[1925],cfg.C[1926],out)});
    return {lo:R[0],hi:R[1],bw:R[2],ym:R[3],sets:ks.map(function(k,n){var at=4+162*n;return {k:k,d:R.slice(at,at+160),med:R[at+160],mean:R[at+161]}})}}
