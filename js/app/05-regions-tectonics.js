  // ---------- sea regions: oceans / seas / gulfs ----------
  // distance-from-coast watershed: every sea tile floods downhill from the open-water peaks; basins whose divide is shallow are merged, so narrow straits and necks stay as borders
  // 바다·대륙 분류와 이름은 Rust hp_maps 가 계산
  function nameMaps(cfg,T){var nb=T.bnb,n=nb.length,off=[0],adj=[],ac=new Float64Array(n),i,len=0;
    for(i=0;i<n;i++){adj.push.apply(adj,nb[i]);off.push(adj.length);ac[i]=T.ac&&T.ac[i]>=0?T.ac[i]:-1}
    var R=rustF64('hp_maps',[off,adj,T.kind,ac,cfg.C],3*n,function(fn,p,o){len=fn(p[0],p[1],p[2],p[3],p[4],cfg.C.length,cfg.seed,cfg.level,adj.length,n,o)});
    var api=window.__hpRust,J=JSON.parse(new TextDecoder().decode(new Uint8Array(api.memory.buffer,api.hp_maps_ptr(),len).slice()));
    T.sr=window.__hpOwn(new Int16Array(R.subarray(0,n)));T.sd=window.__hpOwn(new Int16Array(R.subarray(n,2*n)));T.ln=window.__hpOwn(new Int16Array(R.subarray(2*n)));T.sinfo=window.__hpRecords(J.sinfo);T.linfo=window.__hpRecords(J.linfo)}
  
  function seaInfo(T,i){var q=T.sinfo[T.sr[i]];return '<b>'+q.name+'</b> · '+q.cls+' · 전체 바다의 '+Math.round(q.wshare*100)+'% · 해안까지 '+T.sd[i]+'칸'}
  
  function updNames(force){var on=!animating||force;seaG.visible=on&&(UI.showNames||!!force);
    seaG.children.forEach(function(sp){sp.visible=sp.userData.kind==='land'?(UI.showNames&&!animating):(UI.showNames||!!force)})}
  function buildSeaLabels(T,v){var o;while(seaG.children.length){o=seaG.children.pop();if(o.material){if(o.material.map)o.material.map.dispose();o.material.dispose()}}
    (T.sinfo||[]).slice(0,24).map(function(q){return [q,'sea']}).concat((T.linfo||[]).map(function(q){return [q,'land']})).forEach(function(qq){var q=qq[0],p=v[q.center],c=document.createElement('canvas');c.width=320;c.height=72;var x=c.getContext('2d');
      x.font='700 34px sans-serif';x.textAlign='center';x.textBaseline='middle';x.lineWidth=8;x.strokeStyle='rgba(0,0,0,.7)';x.strokeText(q.name,160,36);x.fillStyle=qq[1]==='land'?'#ffe9a8':'#fff';x.fillText(q.name,160,36);
      var sp=new THREE.Sprite(new THREE.SpriteMaterial({map:new THREE.CanvasTexture(c),transparent:true,depthWrite:false})),sc=q.cls==='대양'?1.15:q.cls==='바다'?1:.85;
      sp.userData.bw=.32*sc;sp.userData.bh=.072*sc;sp.scale.set(.32*sc,.072*sc,1);sp.position.set(p[0]*1.03,p[1]*1.03,p[2]*1.03);sp.userData.kind=qq[1];seaG.add(sp)});
    updNames()}
  
  function bioLegend(){var i,o=[],S=planetService.getBiomeStats(planetService.getWorldId()),C=S.counts,L=S.total;
    var pc=function(k){return L?C[k]*100/L:0},bar=pc(0)+pc(9)+pc(10),poor=pc(1)+pc(2)+pc(6);for(i=0;i<BIO.length;i++)o.push(i);if(L)o.sort(function(x,y){return C[y]-C[x]});   // biggest first
    return '<div style="display:flex;flex-wrap:wrap;gap:2px 8px;max-width:330px;font-size:11px;margin-top:4px">'+o.map(function(k){var b=BIO[k];return '<span><i style="display:inline-block;width:9px;height:9px;border-radius:2px;margin-right:3px;background:#'+('00000'+b[2].toString(16)).slice(-6)+'"></i>'+b[0]+(L?' '+pc(k).toFixed(1)+'%':'')+'</span>'}).join('')+'</div>'
      +(L?'<div style="font-size:11px;margin-top:4px">불모지(빙원·사막) <b>'+bar.toFixed(0)+'%</b> · 척박지(툰드라·고산·스텝) <b>'+poor.toFixed(0)+'%</b>'+(bar>18?' · 불모지 많음 → 습도↑':bar<8?' · 불모지 적음 → 습도↓':' · 적정')+'</div>':'')}
  var rgOpen=false;function collapseLegend(){rgOpen=false;var g=document.querySelector('.rg.open');if(g)g.classList.remove('open')}

  
  



  // ---------- tectonic world: plates grown on a fixed fine grid, everything else is a function of position ----------
  // PlateStageCache: 판·저해상도 격자 단계의 캐시. 월드 데이터(WorldSnapshot)가 아님
  var PlateStageCache={seed:null},PLATES=null;
  
  // domain warp: plate borders stop following the reference grid and become organic
  
  
  
  
  // ---------- volcanoes: a consequence of the tectonic field, not a separate lottery ----------
  // A volcano stands where the stress field lets magma rise, and its size and activity come from the same numbers (convergence m, border
  // distance d, plate motion). There is no fixed count and no coin toss for whether a vent is alive:
  //   arc      the field's own arc ridge (kd 2 continental margin / kd 4 island arc: the overriding plate, ridge at the slab's melting distance d~.05)   lam = m * ridge(d)
  //   rift     the axis of a continental rift (kd 5)                                                                                                 lam = m * axis(d)
  //   hotspot  a mantle plume: fixed under the moving plate, so independent of borders (a stress-free interior or a ridge); the plate's rotation
  //            drags older edifices away, they shrink and sink, the track stops at a trench
  // Candidates are sampled on a fixed 20000-point sphere, ranked by tectonic strength, then thinned with a seeded, variable exclusion radius.
  // This keeps volcanic belts tectonically aligned but gives them natural clusters and gaps; a higher threshold and wider spacing reduce vent density. A vent is active when its
  // boundary moves fast, dormant when the motion is weak (hotspot tracks: only the plume end is active). Each volcano is a mountain massif added in volH().
  
  // md 0: old edifices (built before erosion -> worn down, dormant) · 1: young cones (after erosion, active) · 2: caldera collapse of dormant ones
  
  // Index each edifice only in the spatial cells intersecting its influence radius.
  // Height evaluation then visits nearby cones rather than scanning the entire volcano list.
  // what the plate/stress data says about a point: its plate, the border it belongs to, the border kind and strength. field() and the volcanoes both read this.
  //   kd: 0 none · 1 continent-continent collision · 2 continental-margin arc (continent overrides ocean) · 3 trench side (subducting plate) · 4 island arc (ocean overrides ocean) · 5 continental rift · 6 ridge / other divergence
  // ---- v46 smooth plate lookup ----
  // Nearest-cell lookup quantises everything to the fine grid (1.5 tiles): plate borders became saw teeth, and the border distance / kind jumped
  // wherever the nearest border cell changed. Now the plate is the winner of a Gaussian vote of the cells around the point, and border distance,
  // convergence and shear are Gaussian-weighted averages over the same-plate cells there, so borders are smooth curves and the relief has no seams.
     // scratch buffers: tec() runs ~3 times per tile and used to allocate two arrays each time
  
  // ---- Rust terrain kernel bridge: tec()/field() run in wasm (hp_tec_point / hp_field_point).
  // The result objects keep the same shape as the JS versions, so every caller is unchanged.
  // The JS versions (tecJS / fieldJS) remain only as a fallback when the wasm is not available.
  var RF={api:null,W:null,pIn:0,pQ:0,pOut:0};
  
  function rfSync(api,W){
    if(api!==window.__hpRust||W!==PlateStageCache)throw new Error('rfSync: 판 데이터가 없는 인스턴스');
    api.hp_plate_grid_apply();api.hp_fw_from_plates(W.m);
    api.hp_fw_nplate(W.pa.length);RF.W=W;
  }
  // returns a 26-slot Float64Array, or null when the wasm bridge is not usable
  
  
  // many points in one wasm call: returns Float64Array with 26 slots per point, or null
  
  // many points through tec() in one wasm call; returns an array of tec result objects
  
  
  
  // The crust map is the first-order height field: thick cratonic interiors rise,
  // continental margins stay shallow (the shelf), and oceanic crust descends into the basin.
  // Noise rounds the relief; plate motion is applied afterward as a tectonic overprint.
  
  
  

  // Coarse-to-fine terrain: global low-frequency relief is evaluated on a half-resolution icosphere.
  // High-frequency FBM bands are restored analytically on every fine corner; tectonic/crust margins
  // transition smoothly to exact field() evaluation. Categorical plate and crust labels stay exact.
  function terrainCoarseLevel(cfg){return Math.min(cfg.level,Math.max(16,Math.round(cfg.level/2)))}
  
  // The fine and coarse icospheres are generated from the same 20 base faces and the
  // same triangular row order. For every fine face, calculate its parent coarse face
  // and barycentric weights directly. No spatial hashing, nearest-vertex scan, or
  // per-tile triangle solve is needed during terrain generation.
  ;
  function refreshFieldLattice(cfg,W){
    var F=terrainCoarseLevel(cfg);if(W.coarse&&W.coarse.F===F)return W.coarse;
    RF.W=null;
    var r=rustF64('hp_world_lattice',[[cfg.G.mt,cfg.DV.riftD,cfg.DV.riftW,cfg.G.sea,cfg.C[1205],cfg.C[1206]]],4,function(f,p,o){f(F,W.m,W.pa.length,cfg.seed>>>0,p[0],o)});
    W.sea=r[0];W.sr=r[1];W.lo=r[2];W.hi=r[3];
    return W.coarse={F:F};
  }

