  // ---------- rainfall view: yearly precipitation in mm, classic rain-map palette (brown desert -> yellow steppe -> green -> teal -> blue -> indigo) ----------
  var RAINS=[[0,0x7a4a24],[60, __C[30]],[150,0xd49a4a],[300, __C[31]],[500, __C[32]],[750,0x8fcf7a],[1000,0x4fb88a],[1500,0x2aa3b0],[2000,0x2a7fc4],[3000,0x2b4fa8],[4500,0x4a2f8c]].map(function(q){return [q[0],hex(q[1])]});
  function rainCol(mm){return rampOne(Math.max(0,Math.min(4500,mm)),RAINS,true)}
  function rainClass(mm){return mm<100?'극건조':mm<250?'건조':mm<500?'반건조':mm<1000?'온화':mm<1600?'습윤':mm<2500?'다우':'극다우'}
  // open-ocean rain: no land to rain out over the sea, so use the zonal pattern - wet ITCZ at the equator, dry subtropical highs, stormy mid-latitudes, dry poles
  
  // per-tile yearly rain in mm. LAND: the simulated rain itself (climateFinal's pr, before it is ranked), times ONE global factor chosen so the land average
  // equals Earth's (~715 mm/yr, x the wetness setting). The shape of the field (windward / leeward, belts, recycling) is simulated; only its overall size is calibrated.
  // SEA: the model has no sea rain, so this is a zonal empirical estimate (ITCZ / dry subtropics / storm tracks), pulled a little toward the neighbouring coast.
  /*dv*/
  var OKLAT= __C[37];   // basins draining to a pole were never allowed to carry a river; 2 = no latitude cut
  var SUBS_MODE=1;   // 0: sinking air scales all rain of the tile; 1: only the baseline (frontal/convective) rain, windward slopes still squeeze their water out
     // Hadley descending branch: sinking air at 20-35 deg suppresses condensation, which is what makes the subtropical deserts
  // wavy climate belts: shift the latitude used by the rain bands with large-scale noise (about +-10 deg)
  
  
     // tuned at level 96 on random seeds: land rain p10/p50/p90 = 135/625/1480 mm (Earth ~140/650/1900), desert ~13-15% of land on average (Koppen BW ~14%; 0.8 gave 8-12%). 1.0 was tuned at level 32 and gave 18-25% desert at 96: the raw field is wider at higher resolution. Power applied to the raw rain before scaling to mm; <1 squeezes dry and wet tiles together
  // rain -> 0..1 through ONE fixed curve (Earth's land rainfall distribution), not through the rank inside this world: a dry world stays dry, a wet one stays wet
  
  // the simulated dry tail is too wet (10th land percentile ~270 mm, Earth ~140): below the median the curve is stretched by ONE fixed exponent, the same in every world
  
  function rainField(cfg,T){var v=T.vv,n=v.length,key=cfg.G.wet+'|'+n;if(T.rmK===key&&T.rm)return T.rm;
    var x=window.__hpRust,i;tileStore(T,v,T.nbr);
    var hu=T.hu&&!T.huS?T.hu:null,P=[cfg.G.wet,cfg.DV.contrast,Math.max(2,Math.round(cfg.level/24)),cfg.DV.landMM,cfg.DV.dryLift,cfg.DV.subsLat,cfg.DV.subsW,cfg.DV.subs,cfg.DV.itcz,cfg.DV.storm,cfg.DV.seaBase,cfg.seed>>>0].concat(cfg.C.slice(33,37),cfg.C.slice(49,60));
    var R=rustF64('hp_rain_field',[[],T.kind,[],[],T.rr||T.pr,hu||[],P],2*n+6,function(fn,p,o){p[0]=x.hp_store_ptr(28);p[2]=x.hp_store_ptr(7);p[3]=x.hp_store_ptr(8);fn.apply(null,p.concat([n,hu?1:0,P.length,o]))});
    if(hu)T.huS=window.__hpOwn(new Float32Array(R.subarray(n,2*n)));
    var q=R.subarray(2*n);T.rs=q[0]?{mean:cfg.DV.landMM*cfg.G.wet,p10:q[1],p50:q[2],p90:q[3],max:q[4]}:null;
    T.rm=window.__hpOwn(new Float32Array(R.subarray(0,n)));T.rmK=key;return T.rm}

  function rainMapCol(cfg,T,i){var mm=rainField(cfg,T)[i];if(T.lk[i])return P.lake;var c=rampTile(T,'rain',i,function(k){return Math.max(0,Math.min(4500,rainField(cfg,T)[k]))},RAINS,true);
    if(T.kind[i]<2)return mx(mx(c,[.42,.5,.56],.25),hex(0x0b1c2e),.62);   // sea: same scale but muted and dark, so the land stays the focus and dry sea belts never pass for desert
    return c}
  // ---------- humidity view: water vapour the air carries (NOT rain). Relative units: 1.0 = air over a warm tropical sea ----------
  var HUMS=[[0, __C[60]],[ __C[61], __C[62]],[ __C[63],0x8fd0c4],[ __C[64],0x4aa9d6],[ __C[65],0x2f6fc0],[1,0x2a3f9a],[ __C[66], __C[67]]].map(function(q){return [q[0],hex(q[1])]});
  // ---------- temperature overlay: annual mean temperature on land and lakes, sea surface temperature in the ocean ----------
  var TLO=-35,THI=40,TMPS=[[-35,hex( __C[68])],[-22,hex(0x86d2f6)],[-10,hex(0x56b4d6)],[0,hex(0x4fc2b0)],[8,hex(0x5cc65a)],[16,hex(0x4fb84a)],[22,hex(0xa6d64a)],[27,hex(0xf0dc4a)],[31,hex(0xf19a33)],[36,hex(0xd9422a)],[40,hex(0x8a1a2c)]];
  function tempColOf(x){return rampOne(x,TMPS,true)}
  function tempSea(T,i){return T.kind[i]<2&&!T.lk[i]}
  function tempOf(cfg,T,i,p){var c=null;if(T.clm&&i in T.clm){var O=clmRow(cfg,T,i);c=O?{t:O[1]}:T.clm[i]}if(tempSea(T,i)&&T.sst&&T.sst[i]>-50)return T.sst[i];if(c&&c.t!==undefined)return c.t;if(T.lk[i])return lakeTemp(cfg,T,i,p);return p?zonalT(cfg,p[1]):0}
  // a lake has no climate record of its own: take the land climate around it (searching outward through neighbouring lake tiles), moved to the lake's own water level with the same lapse rate, so a mountain lake is cold and a lowland lake matches its shore
  function lakeTemp(cfg,T,i,p){if(!T.lkT||T.lkT.length!==T.kind.length)T.lkT=window.__hpOwn(new Float32Array(T.kind.length).fill(NaN));if(T.lkT[i]===T.lkT[i])return T.lkT[i];
    // 주변 육지 기후는 Rust 가 기후 저장소에서 직접 읽고, 결과 채우기까지 처리
    var nb=T.nbr||T.bnb,n=T.kind.length,off=[0],adj=[],k;
    for(k=0;k<n;k++){if(nb)adj.push.apply(adj,nb[k]);off.push(adj.length)}
    if(T.clm&&!window.__hpRust.hp_climate_select(T.clm.hpId))climateRust(cfg,T);
    var R=rustF64('hp_lake_fill',[off,adj,T.ht,Uint8Array.from({length:n},function(_,q){return T.lk[q]?1:0}),T.lkT,[T.world.sea,cfg.DV.lapse,cfg.C[96],cfg.C[97],cfg.C[98]],cfg.C],n,function(f,a,o){f(a[0],a[1],a[2],a[3],a[4],a[5],a[6],adj.length,n,i,T.clm?1:0,p?p[1]:NaN,cfg.G.tmp,o)});
    T.lkT.set(R);return T.lkT[i]}
  function tempCol(cfg,T,i,p){var c=rampTile(T,'temp',i,function(k){return tempOf(cfg,T,k,T.vv[k])},TMPS,true);return tempSea(T,i)?mx(c,hex(0x0b1c2e),.1):c}
  function tempInfo(T,i,t){var sea=tempSea(T,i);return '<b>🌡 '+(sea?'해수면 수온 약 ':'연평균 기온 약 ')+Math.round(t.value)+'°C</b>'+(!sea&&t.warmest!==null?' · 가장 따뜻한 달 '+Math.round(t.warmest)+'° / 가장 추운 달 '+Math.round(t.coldest)+'°':'')}
  // 색 눈금 범례의 표본 위치. planet 쪽이 이 위치의 색을 계산해 LayerData.info.ramp 로 넘긴다
  var LEGEND_STOPS={temp:['tempColOf',TMPS.map(function(q){return q[0]})],wet:['humColOf',[0,.2,.4,.6,.8,1,1.25]],rain:['rainCol',[0,60,150,300,500,750,1000,1500,2000,3000,4500]]};
  function tempLegend(cols){var st=[-30,-15,0,15,30],ps=TMPS.map(function(q){return q[0]}),R=THI-TLO,g='linear-gradient(90deg,'+ps.map(function(m,i){var c=cols[i];return 'rgb('+Math.round(c[0]*255)+','+Math.round(c[1]*255)+','+Math.round(c[2]*255)+') '+((m-TLO)/R*100).toFixed(1)+'%'}).join(',')+')';
    return '<div style="margin-top:5px;width:250px"><div style="height:9px;border-radius:5px;background:'+g+'"></div><div style="position:relative;height:14px;font-size:10px;opacity:.8">'+st.map(function(m){return '<span style="position:absolute;left:'+((m-TLO)/R*100).toFixed(1)+'%;transform:translateX(-50%)">'+m+'°</span>'}).join('')+'</div><div style="font-size:11px">연평균 기온(육지·호수) · 해수면 수온(바다) · 초록 = 살기 좋은 기후(약 5~22°C) · 하늘색 = 극저온</div></div>'}
  function humColOf(x){return rampOne(Math.max(0,Math.min(1.25,x)),HUMS,true)}
  function humField(T){return T.huS||T.hu||T.pr}
  function humCol(T,i){if(T.lk[i])return P.lake;var c=rampTile(T,'hum',i,function(k){return Math.max(0,Math.min(1.25,humField(T)[k]))},HUMS,true);return T.kind[i]<2?mx(c,hex(0x0b1c2e),.4):c}
  function humInfo(T,i,h){var x=h.value,r=h.recycled,o='<b>💧 대기 수증기 '+x.toFixed(2)+'</b> · '+(x< __C[69]?'매우 건조한 공기':x< __C[70]?'건조한 공기':x< __C[71]?'습한 공기':'매우 습한 공기');
    if(T.kind[i]>1)o+=' · 해양 기원 '+Math.round((1-r)*100)+'% · 육지 재순환 '+Math.round(r*100)+'%';return o}
  function humLegend(cols){var st=[0,.25,.5,.75,1,1.25],g='linear-gradient(90deg,'+LEGEND_STOPS.wet[1].map(function(m,i){var c=cols[i];return 'rgb('+Math.round(c[0]*255)+','+Math.round(c[1]*255)+','+Math.round(c[2]*255)+') '+(m/1.25*100).toFixed(1)+'%'}).join(',')+')';
    return '<div style="margin-top:5px;width:250px"><div style="height:9px;border-radius:5px;background:'+g+'"></div><div style="position:relative;height:14px;font-size:10px;opacity:.8">'+st.map(function(m){return '<span style="position:absolute;left:'+(m/1.25*100).toFixed(1)+'%;transform:translateX(-50%)">'+m+'</span>'}).join('')+'</div><div style="font-size:11px">대기 수증기량 (상대값) · 비와는 별개: 공기가 머금은 물</div></div>'}
  function rainInfo(T,i,mm){var r=Math.round(mm/10)*10;return '<b>🌧 연 강수량 약 '+(r>=1000?r.toLocaleString('ko-KR'):r)+'mm</b> · '+rainClass(mm)+(T.kind[i]<2?' · 바다는 위도대 경험식 추정':'')}
  function rainLegend(cols){var st=[0,100,250,500,1000,1500,2500,4000],g='linear-gradient(90deg,'+LEGEND_STOPS.rain[1].map(function(m,i){var c=cols[i];return 'rgb('+Math.round(c[0]*255)+','+Math.round(c[1]*255)+','+Math.round(c[2]*255)+') '+(100*Math.sqrt(m/4500)).toFixed(1)+'%'}).join(',')+')';
    return '<div style="margin-top:5px;width:250px"><div style="height:9px;border-radius:5px;background:'+g+'"></div><div style="position:relative;height:14px;font-size:10px;opacity:.8">'+st.map(function(m){return '<span style="position:absolute;left:'+(100*Math.sqrt(m/4500)).toFixed(1)+'%;transform:translateX(-50%)">'+(m>=1000?m/1000+'k':m)+'</span>'}).join('')+'</div><div style="font-size:11px">연 강수량 (mm/년) · 육지: 시뮬레이션 강수를 지구 육지 평균(715mm)에 맞춰 보정, 극값은 5,000mm 부근에서 완만히 제한 · 바다: 위도대 경험식 추정</div></div>'}
  // ---------- prettier land: colour straight from the biome model (+ the climate numbers behind it), painted with noise, rock, snow and sandy shores ----------
  var BC=[ __C[72], __C[73], __C[74], __C[75],0x5b8a42,0x2d6f47,0xbcc56c,0x929f58,0x35804a,0xcbc2a4, __C[76], __C[77],0x4a8540,0x23603a,0x5f9d7c,0x3b7c57].map(hex),
      BV=[ __C[78],0xb4b79c,0x77746b,0x244b3a, __C[79],0x235c3b,0xa5b55a,0xa8a063,0x3f8a4f,0xb5ad92,0xd6a96b,0xb09a48,0x5f9548,0x2f6f42,0x4a8a68,0x2f6a4a].map(hex);
  // sea colour by depth (m): turquoise shallows -> blue -> deep navy, interpolated on sqrt(depth) so the shelf break and the abyss both fade gradually
  var SEAD=[[0,0x5cc9c8],[50,0x45b3c6],[200,0x2f93c0],[800,0x2575b0],[2500,0x1d5596],[5000,0x123a74],[8000,0x0a2a58]].map(function(q){return [Math.sqrt(q[0]),hex(q[1])]});
  
  // glacier: polar sea ice sheet (hard, slightly ragged edge) and the land ice field share one colour and name
  function glacCol(cfg,p){var x=window.__hpX,at=x.hp_glac_col(p[0],p[1],p[2],cfg.seed),c=new Float64Array(x.memory.buffer,at,3);return [c[0],c[1],c[2]]}
  function glacSea(cfg,T,i,p){return T.kind[i]<2&&!T.lk[i]&&!(T.dl&&T.dl[i])&&Math.abs(p[1])>window.__hpX.hp_glac_lat(p[0],p[1],p[2],cfg.seed)}
  // 타일 색은 Rust(hp_terrain_color)가 한 번에 계산하고, 같은 그리기 안에서는 결과를 같이 씀
  function holdClimate(cfg,T){var v=T.vv,n=v.length,i,k;climate(cfg,T,0,v[0]);   // Rust에 보관된 기후가 다른 월드 것이면 다시 올림
    if(T.clm.hpId&&window.__hpRust.hp_climate_held()===T.clm.hpId)return;
    var O=new Float64Array(48*n),names='m t p A Tw Tc pet ai mi dry g10 s fl rl sun tx wl fire fuel q sf rc gs sw dS ov sup run aet dr gw cst res flm'.split(' ');
    for(i=0;i<n;i++){var c=T.clm[i];for(k=0;k<34;k++)O[48*i+k]=+c[names[k]];for(k=0;k<12;k++)O[48*i+34+k]=c.qm[k];O[48*i+46]=c.bio}
    T.clm.hpId=++CLIM_ID;rustF64('hp_climate_store',[O],1,function(f,q){f(q[0],n,CLIM_ID)})}
  function terrainColors(cfg,T){var v=T.vv,n=v.length,nb=T.bnb||[],off=[0],adj=[],I=new Float64Array(13*n),i,k,hasBio=false;
    for(i=0;i<n;i++){var l=nb[i]||[];for(k=0;k<l.length;k++)adj.push(l[k]);off.push(adj.length);var b=T.bio&&T.bio[i]>=0?T.bio[i]:-1;if(b>0&&T.kind[i]>1)hasBio=true;
      I.set([T.ht[i],T.kind[i],T.lk[i]?1:0,T.vo&&T.vo[i]?1:0,T.vs?T.vs[i]:0,T.dl&&T.dl[i]?1:0,b,T.pr?T.pr[i]:0,T.gw?T.gw[i]:0,T.rw?T.rw[i]:0,v[i][0],v[i][1],v[i][2]],13*i)}
    var api=window.__hpRust;
    if(hasBio)holdClimate(cfg,T);
    var t=T.t||[0,0,0],K=[T.world.sea,T.world.depthK,TMPO(cfg),WETO(cfg),t[0],t[1],t[2],cfg.seed>>>0],add=function(c){K.push(c[0],c[1],c[2])};
    [P.lake,hex(0x77706a),hex(0x6e2614),hex(0x7f9d58),hex(0xc4b57c),hex(0x1f6da3),hex(0xeaf4fa),hex(0xc9e0ee),P.dsc,P.des,P.dsh,P.stc,P.sav,P.gra,P.gtr,P.frs,P.jun,P.tai,P.tun,P.hil,P.rock,P.snow]
      .concat([0xcdb978,0x6f9a45,0xc4885a,0xb9b8a2,0x8da07c,0x8a857b,0x6f6a62,0xf6f9fb,0xdfeaf3,0xe9dcb1].map(hex),BC,BV,BIO.map(function(q){return q[1]})).forEach(add);
    K.push(SEAD.length);SEAD.forEach(function(q){K.push(q[0],q[1][0],q[1][1],q[1][2])});
    return rustF64('hp_terrain_color',[off,adj.length?adj:[0],I,K],3*n,function(f,q,o){f(q[2],q[0],q[1],adj.length,q[3],K.length,n,o)})}
  function tileCol(cfg,T,i){if(!T.tcol){T.tcol=window.__hpOwn(terrainColors(cfg,T));Promise.resolve().then(function(){T.tcol=null})}var c=T.tcol;return [c[3*i],c[3*i+1],c[3*i+2]]}
