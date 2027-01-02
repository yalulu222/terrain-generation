  // ---------- biomes: Whittaker-style, from temperature (latitude + altitude lapse rate) and yearly precipitation ----------
  var BIO=[['빙하', __C[80]],['툰드라',0xa9b8a0],['고산',0x8d867a],['타이가',0x3f6f58],['온대 낙엽수림',0x4f9a4a],['온대 우림',0x2f7f5c],['초원·스텝',0xb6c26a],['지중해 관목',0xb0a05a],['상록 활엽수림', __C[81]],['한랭 사막',0xc9c0a2],['사막', __C[82]],['사바나',0xc9b45a],['열대 계절림',0x4c9a3a],['열대 우림',0x1f7a3f],['습지',0x5b8f7b],['맹그로브',0x4f7a3a]].map(function(b){return [b[0],hex(b[1]),b[1]]});
  // palette v2: three families so biomes read at a glance - cold = pale blue-grey, dry = sand to gold, wet = greens separated by lightness (forest greens never touch lime grass in hue)
  [0xf2f7fa,0xa3b5ad,0x8a8378,0x3d5a47,0x5da04a,0x12806b, __C[83],0xa8905a,0x3f9b6a,0xd6c7a1, __C[84],0xd9a441,0x9bbf3f, __C[85],0x4f8a8b,0x5f7d34].forEach(function(c,i){BIO[i][1]=hex(c);BIO[i][2]=c});
  // biome per tile + majority filter: a tile whose neighbours mostly agree on another biome joins them (removes single-tile speckle; wetland / ice / alpine are kept)
  // spread a per-tile field over its land neighbourhood (box blur, land only)
  
  // Each tile receives one direct climate/soil/hydrology classification; no neighbor voting or morphological cleanup.
  // tile data that no longer changes after generation is kept in the Rust store (slots 28-36); re-sent only for another world
  var tileOwner=0,tileAdj=0;
  function tileStore(T,v,nb){if(tileOwner===T.world.id)return tileAdj;var api=window.__hpRust,n=v.length,v3=new Float64Array(3*n),i;
    for(i=0;i<n;i++){v3.set(v[i],3*i)}
    var p=api.hp_alloc_f64(3*n);new Float64Array(api.memory.buffer,p,3*n).set(v3);api.hp_store_set(28,p,3*n);api.hp_free_f64(p,3*n);
    tileOwner=T.world.id;return tileAdj=api.hp_store_len(8)}
  function bioMap(cfg,T,v,f,vf){var n=v.length,b=new Int8Array(n).fill(-1),nb=[],i;
    if(T.nbr)nb=T.nbr;else for(i=0;i<n;i++){var o={};vf[i].forEach(function(q){f[q].forEach(function(j){if(j!==i)o[j]=1})});nb.push(Object.keys(o).map(Number))}
    T.bnb=nb;if(!T.nbr)T.nbr=nb;T.clm=new Array(n);T.ca=window.__hpOwn(new Float32Array(n));T.cd=window.__hpOwn(new Float32Array(n).fill(9));
    // T.rw / T.gw / T.fp already carry their own flow-based falloff: no further spreading
    // 바다까지 거리·해류 영향: 바람·해류는 Rust World 저장소에서 직접 읽음 (Rust hp_coast_run)
    {tileStore(T,v,nb);
      var cc9=rustF64('hp_coast_run',[],2*n,function(fn,p,o){fn(n,cfg.level,cfg.DV.curReach,cfg.DV.curWind,cfg.DV.curAir,cfg.DV.windT,o)});
      T.cd.set(cc9.subarray(0,n));T.ca.set(cc9.subarray(n))}
    {var ids=[],F=[],sid=[],key=bioKey(cfg),first=-1;
      var P=[cfg.DV.tundra,cfg.DV.alpine,cfg.DV.wetFl,cfg.DV.wetWl,cfg.DV.desert,cfg.DV.coldDes,cfg.DV.hotT,cfg.DV.steppe,cfg.DV.rainforest,cfg.DV.boreal,cfg.DV.forest,cfg.DV.rainF].concat(cfg.C.slice(141,151));
      // A fresh climate cache already contains every biome result. Select it once,
      // then read/classify all land tiles in one WASM call instead of selecting a row per tile.
      for(i=0;i<n;i++)if(T.kind[i]>1&&!T.lk[i]){first=i;break}
      if(first>=0&&!(first in T.clm))climateRust(cfg,T);
      var stored=first>=0&&T.clm.hpId&&T.clm.bk===key&&window.__hpRust.hp_climate_select(T.clm.hpId);
      if(stored){
        for(i=0;i<n;i++)if(T.kind[i]>1&&!T.lk[i])ids.push(i);
        var SB=rustF64('hp_bio_stored',[ids,P],ids.length,function(fn,p,o){fn(p[0],ids.length,p[1],o)});
        for(i=0;i<ids.length;i++)b[ids[i]]=SB[i];
      }else{
        for(i=0;i<n;i++)if(T.kind[i]>1&&!T.lk[i]){var O=clmRow(cfg,T,i);if(O&&T.clm.bk===key){b[i]=O[46];continue}
          if(O){sid.push(i);continue}
          var c=climate(cfg,T,i,v[i]);if(c.bk&&c.bk===key){b[i]=c.bio;continue}
          ids.push(i);F.push(c.Tw,c.Tc,c.t,c.m,c.ai,c.mi,c.fire,c.cst?1:0,c.rl,c.fl,c.wl,c.s,c.run,c.g10,c.A,c.p)}
        var B=rustF64('hp_biome',[F,P],ids.length,function(fn,p,o){fn(p[0],p[1],ids.length,o)});
        for(i=0;i<ids.length;i++)b[ids[i]]=B[i];
        // 저장소에 있는 타일은 Rust 가 기후 저장소에서 바로 읽어 분류
        if(sid.length){clmRow(cfg,T,sid[0]);var SB=rustF64('hp_bio_stored',[sid,P],sid.length,function(fn,p,o){fn(p[0],sid.length,p[1],o)});
          for(i=0;i<sid.length;i++)b[sid[i]]=SB[i];}}}
    // No post-classification rewrites: climatic transitions are represented by the source fields above.
    if(!T.sr)nameMaps(cfg,T);
    return b}
  function flowColorRun(T,wind){var n=T.vv.length,key=wind?'wd':'cuv',F=flowTex(T,key),I=new Float64Array(11*n),i,w,p;
    for(i=0;i<n;i++){w=(wind&&T.wd[i])||[0,0,0];p=T.vp[i];I.set([T.kind[i],T.lk[i]?1:0,wind?0:T.cu[i],w[0],w[1],w[2],p[0],p[1],p[2],F.m[i],F.tex[i]],11*i)}
    return rustF64('hp_flow_color',[I],3*n,function(f,q,o){f(q[0],n,F.top,wind?1:0,o)})}
  function flowTile(T,i,wind){var C=T.rampC;if(!C){C=T.rampC={};Promise.resolve().then(function(){T.rampC=null})}
    var k=wind?'fw':'fc',r=C[k]||(C[k]=window.__hpOwn(flowColorRun(T,wind)));return [r[3*i],r[3*i+1],r[3*i+2]]}
  function curBase(T,i){if(!T.cuv||!T.vp)return hex(T.kind[i]>1?0x77776f:0x24506b);return flowTile(T,i,false)}
  // height above the sea (0-1) -> metres. Knots calibrated on 16 seeds so the AVERAGE land hypsometry matches Earth's (25% < 200 m, 45% < 500 m, 65% < 1 km, 88% < 2 km, 98.5% < 4.5 km); single worlds still differ
  function elevM(cfg,T,h){var sea=T.world.sea;if(h<=sea+ cfg.C[96])return 0;var r=Math.min(1,(h-sea- cfg.C[97])/(1-sea- cfg.C[98]));return 7500*r*r}   // continuous conversion of native normalized relief; no per-world elevation histogram remap
  // ---------- climate v3, following the biome-factor notes: 1 climate (temperature, rain, both seasonalities, snow) -> 2 terrain (relief, slope aspect) -> 3 soil (depth, texture, drainage) -> 4 hydrology (groundwater, rivers, flooding, salt coast) -> 5 disturbance (fire) ----------
     // K per km: annual-mean surface stations on mountains (Quito, La Paz, Bogota, Alps) cool ~4-5.5 K/km, less than the 6.5 K/km of free air (sun-heated slopes, massif effect)
  function bioKey(cfg){return [cfg.DV.tundra,cfg.DV.alpine,cfg.DV.wetFl,cfg.DV.wetWl,cfg.DV.desert,cfg.DV.coldDes,cfg.DV.hotT,cfg.DV.steppe,cfg.DV.rainforest,cfg.DV.boreal,cfg.DV.forest,cfg.DV.rainF].join()}
  var CLIM_ID=0;
  function climateRust(cfg,T){
    var api=window.__hpRust;if(!api||!api.hp_climate_cells)throw new Error('climate: Rust 커널을 쓸 수 없음');
    var mem=[];
    try{
      var n=T.vv.length,nb=T.nbr||[],off=[0],adj=[],i,j,rain=rainField(cfg,T),hum=humField(T),NM=T.newM;
      tileStore(T,T.vv,T.nbr);
      var bk=bioKey(cfg),x=api;
      var fill=function(a,d){return a?a:new Float64Array(n).fill(d)},N=new Float64Array(NM?24*n:1);
      if(NM)for(i=0;i<12*n;i++){N[i]=NM.t[i];N[12*n+i]=NM.p[i]}
      var fresh=!T.clm.some(Boolean),cid=0;if(fresh)cid=CLIM_ID=CLIM_ID+1;
      var O=rustF64('hp_climate_compute',[[],T.ht,fill(T.ca,0),fill(T.cd,9),rain,hum,fill(T.fp,0),fill(T.gw,0),fill(T.rw,0),[cfg.DV.lapse,cfg.DV.season,cfg.DV.sunT,cfg.DV.soil,cfg.DV.river,cfg.level,NM?1:0],bk.split(",").map(Number),[],[],N],48*n,function(f,q,o){f(n,x.hp_store_ptr(28),q[1],q[2],q[3],q[4],q[5],q[6],q[7],q[8],T.world.sea,cfg.G.tmp,q[9],q[10],x.hp_store_ptr(7),x.hp_store_ptr(8),x.hp_store_len(8),q[13],NM?1:0,cfg.seed>>>0,cid,o)});
      if(fresh)T.clm.hpId=cid;
      var K='m t p A Tw Tc pet ai mi dry g10 s fl rl sun tx wl fire fuel q sf rc gs sw dS ov sup run aet dr gw cst res flm'.split(' ');
      // 원본은 Rust 저장소. JS 객체는 그 타일을 실제로 읽을 때만 만든다
      var C=T.clm,id=C.hpId,lazy=fresh;if(fresh)C.bk=bk;
      function make(O,o){var r={},j;for(j=0;j<34;j++)r[K[j]]=O[o+j];r.cst=!!r.cst;r.qm=Array.from(O.subarray(o+34,o+46));r.bio=O[o+46];r.bk=bk;window.__clmMade=(window.__clmMade||0)+1;return r}
      function def(i){function put(v){C.allLazy=false;Object.defineProperty(C,i,{value:v,writable:true,enumerable:true,configurable:true})}
        Object.defineProperty(C,i,{configurable:true,enumerable:true,set:put,get:function(){if(!api.hp_climate_select(id))throw new Error('climate: Rust 저장소에 없음');return make(new Float64Array(api.memory.buffer,api.hp_climate_ptr()+384*i,48),0)}})}
      var all=lazy;for(i=0;i<n;i++){if(i in C){all=false;continue}if(lazy)def(i);else C[i]=make(O,48*i)}
      C.allLazy=all; // 모든 칸이 접근자면 읽는 쪽이 칸마다 확인하지 않는다
    }catch(e){console.warn('Rust 기후 실패',e);throw e}
    finally{mem.forEach(function(x){api.hp_free_f64(x[0],x[1])})}
  }
// 객체를 만들지 않고 Rust 저장소의 48칸을 그대로 읽음. 이미 객체가 있으면 null
  function clmRow(cfg,T,i){if(!T.clm)T.clm=new Array(T.vv.length);if(!(i in T.clm))climateRust(cfg,T);var d=Object.getOwnPropertyDescriptor(T.clm,i);if(!d.get)return null;var api=window.__hpRust;if(!api.hp_climate_select(T.clm.hpId))return null;return new Float64Array(api.memory.buffer,api.hp_climate_ptr()+384*i,48)}
  function climate(cfg,T,i,p){if(!T.clm)T.clm=new Array(T.vv.length);if(!T.clm[i])climateRust(cfg,T);return T.clm[i]}
  // classification: climate sets what is possible, soil and water limit it, fire and salt give the final shape
  // w (optional array): receives the reasons of the rule that decided the biome
  function biomeOf(cfg,T,i,p,w){var c=climate(cfg,T,i,p);if(!w&&c.bk&&c.bk===bioKey(cfg))return c.bio;var mi=c.mi,ai=c.ai,m=c.m,f=c.fire,P=function(x){return Math.round(x*100)+'%'},D=function(x){return x.toFixed(1)+'°C'},N=function(x){return x.toFixed(2)};
    var F=[c.Tw,c.Tc,c.t,c.m,c.ai,c.mi,c.fire,c.cst?1:0,c.rl,c.fl,c.wl,c.s,c.run,c.g10,c.A,c.p],V=[cfg.DV.tundra,cfg.DV.alpine,cfg.DV.wetFl,cfg.DV.wetWl,cfg.DV.desert,cfg.DV.coldDes,cfg.DV.hotT,cfg.DV.steppe,cfg.DV.rainforest,cfg.DV.boreal,cfg.DV.forest,cfg.DV.rainF].concat(cfg.C.slice(141,151));
    // 판정 규칙은 Rust hp_biome_rule 하나. 여기서는 설명 문장만 만든다
    var R=rustF64('hp_biome_rule',[F,V],1,function(fn,q,o){fn(q[0],q[1],o)})[0],b=R%100,k=(R-b)/100;if(!w)return b;
    w.push.apply(w,[
      function(){return['최난월 '+D(c.Tw)+' < 0°C: 영상인 달이 없음']},
      function(){return['최난월 '+D(c.Tw)+' < '+cfg.DV.tundra+'°C: 여름이 너무 서늘함','해발 '+Math.round(m)+'m (1500m 넘으면 고산, 아니면 툰드라)']},
      function(){return['해발 '+Math.round(m)+'m > '+cfg.DV.alpine+'m','최난월 '+D(c.Tw)+' < 14°C']},
      function(){return['낮고 평평한 해안','최한월 '+D(c.Tc)+' ≥ 18°C','강수÷증발요구 '+N(ai)+' > '+N(cfg.C[141])]},
      function(){return[c.fl>cfg.DV.wetFl&&ai> cfg.C[142]?'범람원 지수 '+N(c.fl)+' > '+N(cfg.DV.wetFl)+', 강수÷증발요구 '+N(ai):'침수 지수 '+N(c.wl)+' > '+N(cfg.DV.wetWl)+', 평탄한 지형','최난월 '+D(c.Tw)+' > 8°C']},
      function(){return['강수÷증발요구 '+N(ai)+' < '+N(cfg.DV.desert)+': 사막 기준',b===9?'추운 겨울이 있어 한랭 사막':'겨울이 춥지 않음']},
      function(){return['겨울에 비가 몰림','연속 건기 '+c.run+'개월 ≥ 2','온화한 겨울 (최한월 '+D(c.Tc)+')']},
      function(){return['수분충족 '+P(mi)+' < '+P(cfg.DV.steppe)+': 숲이 자라기 부족',b===11?'더운 기후라 사바나':'덥지 않아 초원']},
      function(){return['최한월 '+D(c.Tc)+' ≥ '+cfg.DV.hotT+'°C: 열대',b===13?'연속 건기 '+c.run+'개월, 수분충족 '+P(mi)+', 산불 지수 '+N(f)+' 낮음':b===12?'우림 조건은 미달, 수분충족 '+P(mi)+' > '+P(cfg.C[145])+', 산불 지수 '+N(f)+' < '+N(cfg.C[146]):'수분충족 '+P(mi)+' / 산불 지수 '+N(f)+': 숲 유지 조건 미달']},
      function(){return['겨울에 비가 몰림','연속 건기 '+c.run+'개월 ≥ 3']},
      function(){return['최한월 '+D(c.Tc)+' < '+cfg.DV.boreal+'°C','10°C 넘는 달 '+c.g10+'개월로 짧음',b===6?'수분충족 '+P(mi)+'로 부족해 초원':'숲이 자랄 만큼 수분 있음']},
      function(){return[mi<cfg.DV.forest?'수분충족 '+P(mi)+' < 숲 기준 '+P(cfg.DV.forest):'수분충족 '+P(mi)+'이고 산불 지수 '+N(f)+'가 높아 숲이 밀림']},
      function(){return['연 강수 '+Math.round(c.p)+'mm > '+cfg.DV.rainF+'mm','계절 변화가 작고 여름이 서늘함','건기 없음']},
      function(){return['숲이 자랄 수분 (수분충족 '+P(mi)+')',b===8?'따뜻한 겨울과 여름: 상록 활엽수림':'최한월 '+D(c.Tc)+', 최난월 '+D(c.Tw)+': 낙엽수림']}
    ][k]());return b}
  function readBiome(cfg,T,i,p){var c=climate(cfg,T,i,p),w=[];biomeOf(cfg,T,i,p,w);
    var S=rustF64('hp_tile_season',[[c.s,c.p,c.t,c.A,p[1]<0?-1:1,cfg.C[127],cfg.C[128]]],24,function(f,q,z){f(q[0],z)}),F=fireSim(T);
    return {climate:c,reasons:w,season:S,fireCount:F.cnt[i],cover:F.cov[i],south:p[1]<0,soilCuts:[cfg.C[178],cfg.C[179]]}}
  function bioDetail(T,i,b){var c=b.climate,w=b.reasons,S=b.season,k,j,pm=0,o='',g='';
    for(k=0;k<12;k++)pm=Math.max(pm,S[k]);
    var lo=Math.min(-10,c.Tc),hi=Math.max(30,c.Tw),y=function(t){return 4+52*(hi-t)/(hi-lo)};
    for(j=0;j<12;j++){k=j;var h=52*S[k]/Math.max(1,pm);o+='<rect x="'+(j*20+4)+'" y="'+(56-h)+'" width="12" height="'+h+'" fill="#4a9bd9" opacity=".6"/>';g+=(j*20+10)+','+y(S[12+k])+' '}
    ['1월','4월','7월','10월'].forEach(function(n,q){o+='<text x="'+(q*60+10)+'" y="68" font-size="9" text-anchor="middle" fill="currentColor">'+n+'</text>'});
    var v=[['최한월 / 최난월',Math.round(c.Tc)+' / '+Math.round(c.Tw)+'°C'],['건기 (전체 / 최장 연속)',c.dry+' / '+c.run+'개월'],['식생 연료',Math.round(c.fuel*100)+'%'],['하천 범람',c.fl.toFixed(2)],['지표 유출 / 지하수 보충',Math.round(c.sf)+' / '+Math.round(c.rc)+'mm'],['지하수 저장',Math.round(c.gs)+'mm'],['범람 가능 개월',c.flm+'개월'],['100년 화재 / 식생 피복',b.fireCount+'회 / '+Math.round(b.cover*100)+'%'],['강으로 가는 물(연간)',Math.round(T.q0?T.q0[i]:c.q)+'mm'],['하천·범람 보정(경험값)','+'+Math.round(c.sup)+'mm'],['수분충족',c.pet<150?'추워서 판단 안 함':Math.round(c.mi*100)+'%'],['토양',c.tx<b.soilCuts[0]?'사질':c.tx<b.soilCuts[1]?'양토':'점토'],['계절 기온차',(2*c.A).toFixed(1)+'°C'],['비가 몰리는 때',c.s>.15?'여름':c.s<-.15?'겨울':'고른 편'],['강수÷증발요구',c.pet<150?'추워서 판단 안 함':c.ai.toFixed(2)+' (낮을수록 건조)'],['토양 과습',c.wl.toFixed(2)],['산불 지수',c.fire.toFixed(2)]];
    return '<div><b>'+BIO[T.bio[i]][0]+'</b> · '+Math.round(c.t)+'°C · '+Math.round(c.p/10)*10+'mm</div><button id="selx" type="button" aria-label="닫기" style="position:sticky;top:0;float:right;width:32px;height:32px">×</button><div><ul style="margin:4px 0;padding-left:18px">'+w.map(function(x){return '<li>'+x.replace(/</g,'&lt;')+'</li>'}).join('')+'</ul>'
      +v.map(function(x){return '<div style="display:flex;justify-content:space-between;gap:10px;max-width:330px"><span>'+x[0]+'</span><b>'+x[1]+'</b></div>'}).join('')
      +'<svg viewBox="0 0 244 72" style="width:100%;max-width:330px;display:block" role="img" aria-label="월별 기온과 강수">'+o+'<polyline points="'+g+'" fill="none" stroke="#ff8a3d" stroke-width="2"/></svg><div style="font-size:10px;opacity:.8">선: 월 기온 ('+Math.round(c.Tc)+'~'+Math.round(c.Tw)+'°C) · 막대: 월 강수 (최대 '+Math.round(pm)+'mm) · '+(b.south?'남반구':'북반구')+'</div></div>'}
  
  function fireSim(T){if(T.fs)return T.fs;var n=T.vv.length,off=[0],adj=[],i,j;
    for(i=0;i<n;i++){var nl=T.nbr[i];for(j=0;j<nl.length;j++)adj.push(nl[j]);off.push(adj.length)}
    // 피복·연료 입력과 화재 모의는 Rust 가 기후 저장소에서 바로 계산
    if(!T.clm||!window.__hpRust.hp_climate_select(T.clm.hpId))climateRust(LAST.config,T);
    var R=rustF64('hp_fire_run',[T.kind,Uint8Array.from({length:n},function(_,q){return T.lk[q]?1:0}),off.concat(adj)],2*n,function(f,p,o){f(p[0],p[1],p[2],adj.length,n,o)});
    return T.fs={cov:window.__hpOwn(Float32Array.from(R.subarray(0,n))),cnt:window.__hpOwn(Float32Array.from(R.subarray(n)))}}
  function lakeSim(cfg,T,i){var n=T.kind.length,off=[0],adj=[],lk=new Float64Array(n),k;
    for(k=0;k<n;k++){adj.push.apply(adj,T.nbr[k]);off.push(adj.length);lk[k]=T.lk[k]?1:0}
    var c=climate(cfg,T,i,T.vv[i]),R=rustF64('hp_lake_info',[[c.t,c.A,c.sun,T.vv[i][1]<0?-1:1,cfg.C[129],cfg.C[130]],off,adj,lk],15,function(f,p,o){f(p[0],p[1],p[2],adj.length,p[3],n,i,o)});
    return {n:R[13],m:Array.from(R.subarray(0,12)),ev:R[12],p:c.p,veg:['거의 없음','수초·갈대 무성','가장자리 수초대','얕은 연안에만'][R[14]]}}
  function lakeInfo(l){return '<div>호수 '+l.n+'칸 · 수온 '+Math.round(Math.min.apply(0,l.m))+'~'+Math.round(Math.max.apply(0,l.m))+'°C</div><div>월별 수온 '+l.m.map(Math.round).join(' ')+'</div><div>연 증발 '+Math.round(l.ev)+'mm · 강수 '+Math.round(l.p)+'mm</div><div>수생 식생: '+l.veg+'</div>'}
  function eco(T,i,col){if(T.kind[i]<2||T.lk[i]||!T.bio)return col;
    var r=T.ecoC;if(!r){var n=T.kind.length,off=[0],adj=[],bc=[],k;for(k=0;k<n;k++){adj.push.apply(adj,T.nbr[k]);off.push(adj.length)}BC.forEach(function(c){bc.push(c[0],c[1],c[2])});
      r=T.ecoC=window.__hpOwn(rustF64('hp_eco',[off,adj,T.bio,bc],4*n,function(f,p,o){f.apply(null,p.concat([adj.length,n,BC.length,o]))}));Promise.resolve().then(function(){T.ecoC=null})}
    return r[4*i+3]>0?mx(col,[r[4*i],r[4*i+1],r[4*i+2]],r[4*i+3]):col}
  function report(T){holdClimate(LAST.config,T);var n0=T.vv.length,land=new Float64Array(n0),i;for(i=0;i<n0;i++)land[i]=T.kind[i]>1&&!T.lk[i]?1:0;
    var R=rustF64('hp_report',[land],30,function(f,p,o){f(p[0],n0,o)}),n=R[0]||1,key='p aet pet sw q sf rc mi run wl fl res dS'.split(' '),S={},g=function(k){return Math.round(S[k]/n)};
    key.forEach(function(k,j){S[k]=R[5+j]});
    return {p:g('p'),p10:Math.round(R[1]),p50:Math.round(R[2]),p90:Math.round(R[3]),aet:g('aet'),pet:g('pet'),sw:g('sw'),q:g('q'),sf:g('sf'),rc:g('rc'),dS:g('dS'),mi:Math.round(100*S.mi/n),run:(S.run/n).toFixed(1),wl:(S.wl/n).toFixed(2),fl:(S.fl/n).toFixed(2),res:R[4].toFixed(2),mq:Array.from(R.subarray(18,30),function(x){return Math.round(x/n)})}}
  function reportHtml(r){return '<div style="font-size:11px;max-width:300px">전 지구 육지 평균 강수 '+r.p+'mm (p10 '+r.p10+' · p50 '+r.p50+' · p90 '+r.p90+')<br>증발산 실제 '+r.aet+' / 잠재 '+r.pet+'mm<br>토양 저장 '+r.sw+'mm · 저장 변화 '+r.dS+'mm<br>유출 '+r.q+'mm (지표 '+r.sf+') · 지하수 보충 '+r.rc+'mm<br>월별 유출 '+r.mq.join(' ')+'<br>수분충족 '+r.mi+'% · 연속 건기 '+r.run+'개월<br>과습 '+r.wl+' · 범람 '+r.fl+'<br>최대 물수지 잔차 '+r.res+'mm</div>'}
  var ENV={mi:['수분충족',0,1,function(c){return c.mi},'부족','충분'],ai:['강수÷증발',0,2,function(c){return c.ai},'건조','습윤'],A:['계절 기온차',0,60,function(c){return 2*c.A},'0°C','60°C'],s:['비 시기',-1,1,function(c){return c.s},'겨울 집중','여름 집중'],dry:['연속 건기',0,12,function(c){return c.run},'0개월','12개월'],fire:['산불',0,1,function(c){return c.fire},'낮음','높음'],res:['물수지 잔차',0,5,function(c){return Math.abs(c.res)},'0mm','5mm'],burn:['화재 이력(100년)',0,12,function(c,T,i){return fireSim(T).cnt[i]},'0회','12회+'],cover:['식생 피복',0,1,function(c,T,i){return fireSim(T).cov[i]},'적음','많음'],gs:['지하수 저장',0,200,function(c){return c.gs},'0mm','200mm'],q:['연 유출',0,800,function(c){return c.q},'0mm','800mm'],fl:['하천 범람',0,1,function(c){return c.fl},'낮음','높음'],fuel:['식생 연료',0,1,function(c){return c.fuel},'적음','많음'],wl:['토양 과습',0,.5,function(c){return c.wl},'낮음','높음'],tx:['토양 입도',0,1,function(c){return c.tx},'모래','점토'],Tc:['최한월',-40,30,function(c){return c.Tc},'-40°C','30°C'],Tw:['최난월',-10,40,function(c){return c.Tw},'-10°C','40°C']},ENVC=[0x2c3e8f,0x2fa4a9,0xe8e27a,0xd9482b];
  function envCol(cfg,env,T,i,p){if(T.kind[i]<2||T.lk[i])return bioCol(cfg,T,i,p);var k0=env,wet=k0==='mi'||k0==='ai',c0=climate(cfg,T,i,p);if(wet&&c0.pet<150)return hex(0x8c9199);var q=ENV[k0],x=Math.max(0,Math.min(.999,(q[3](climate(cfg,T,i,p),T,i)-q[1])/(q[2]-q[1])));if(wet)x=.999-x;return rampTile(T,'env_'+k0,i,function(t){if(T.kind[t]<2||T.lk[t])return 0;var y=Math.max(0,Math.min(.999,(q[3](climate(cfg,T,t,T.vv[t]),T,t)-q[1])/(q[2]-q[1])));return (wet?.999-y:y)*3},envPal(k0).map(function(c,j){return [j,hex(c)]}),false)}
  function envPal(k){return k==='s'?[0x2c6fbf,0xbfd3e0,0xe8d3b0,0xd9682b]:ENVC}
  function envLegend(env,report){var q=ENV[env];return '<div style="width:250px"><b>'+q[0]+'</b><div style="height:9px;border-radius:5px;background:linear-gradient(90deg,'+(env==='mi'||env==='ai'?envPal(0).slice().reverse():envPal(env)).map(function(n){return '#'+('00000'+n.toString(16)).slice(-6)}).join()+')"></div><div style="display:flex;justify-content:space-between;font-size:11px"><span>'+q[4]+'</span><span>'+q[5]+'</span></div>'+(env==='res'?reportHtml(report):'')+(env==='mi'||env==='ai'?'<div style="font-size:11px">회색: 너무 추워 증발이 거의 없는 곳</div>':'')+'</div>'}
  (function(){var bio=document.getElementById('bio'),last=bio,made={};
    Object.keys(ENV).forEach(function(k){var b=document.createElement('button');b.id='env_'+k;b.type='button';b.textContent=ENV[k][0];last.parentNode.insertBefore(b,last.nextSibling);last=b;made[k]=b;
      b.addEventListener('click',function(){setView('bio',k)})});
    window.__envSync=function(){Object.keys(made).forEach(function(k){made[k].classList.toggle('on',UI.env===k)})}})();
  
  function bioCol(cfg,T,i,p){var c,g;if(glacSea(cfg,T,i,p)||(T.kind[i]>1&&!T.lk[i]&&T.bio[i]===0))return glacCol(cfg,p);
    // biome view: the sea is pushed back to a dark, nearly colourless slate (depth still reads as a slightly lighter shelf) so the land colours stand out
    if(T.kind[i]<2&&!T.lk[i]&&!(T.dl&&T.dl[i])){c=tileCol(cfg,T,i,p);g=.3*c[0]+.59*c[1]+.11*c[2];return mx(mx(c,[g,g,g],.82),[.10,.115,.14],.5)}
    if(T.dl&&T.dl[i]||T.kind[i]<2||T.lk[i])return tileCol(cfg,T,i,p);c=BIO[T.bio[i]][1];g=.3*c[0]+.59*c[1]+.11*c[2];return mx(c,[g,g,g],.3)}

