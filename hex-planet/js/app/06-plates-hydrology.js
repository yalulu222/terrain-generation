  // ---- v41 realistic plate shapes ----
    // Real plates are large rigid caps with long, smoothly curving margins that meet in triple junctions, not noisy blobs.
    // Each plate is a seeded anisotropic region (elongated along its own axis, bent into a gentle arc) in a smoothly warped space; every tile belongs to the
    // plate with the lowest cost (distance in that plate's own metric - area bias). The bias is iterated until every plate has its planned area.
    // Single-tile spikes are filtered and pieces cut off from their plate are handed to the neighbour they touch, so every plate stays one connected piece.

  // Continent-layout presets (index = CRUST_MODE: 0 supercontinent, 1 normal, 2 small continents).
  //   share    fraction of the globe given to continental plates (crust is still exactly 40% of the globe)
  //   coreMul  number of crust cores in the world = "지각 핵 수" option x coreMul  (one core = one continent)
  //   alpha    how unequal the continents are: core k gets the size share (k+1)^-alpha, so 3 = one giant + crumbs, 0 = all equal (normal mode: .65 -> the biggest of 6 continents is about 30% of the crust)
  //   jit      random variation of those shares (+-)
  //   pure     chance that a continental plate is "pure" (extra crust) rather than mixed ocean+continent (less crust) · plateW = that bias
  //   terrPen  score lost near the border between two cores' territories: this is what keeps continents apart (terrR = width in cell spacings)
  //   seamPen  score lost next to a plate seam (seamR = width) · edgeW weight of the distance from a PASSIVE oceanic-plate edge (the shelf stays inside the plate) · actB bonus next to an ACTIVE (convergent) one (coast on the border) · noise weight of the coast noise (the "대륙 모양 복잡도" option scales it)
  var CM_T=[{share: __C[1264],coreMul: __C[1265],alpha:3,jit: __C[1266],pure: __C[1267],plateW: __C[1268],terrPen: __C[1269],terrR: __C[1270],seamPen:0,seamR:1,edgeW: __C[1271],actB: __C[1272],noise: __C[1273]},
            {share: __C[1274],coreMul:3,alpha: __C[1275],jit: __C[1276],pure: __C[1277],plateW: __C[1278],terrPen:3,terrR: __C[1279],seamPen:0,seamR:1,edgeW: __C[1280],actB: __C[1281],noise: __C[1282]},
            {share: __C[1283],coreMul:6,alpha: __C[1284],jit: __C[1285],pure: __C[1286],plateW: __C[1287],terrPen:3,terrR: __C[1288],seamPen: __C[1289],seamR:1,edgeW: __C[1290],actB: __C[1291],noise: __C[1292]}];
  // Crust map. Cell partition = unchanged (random-frontier cells inside each continental plate);
  // cores and cell expansion = score ranking of the cells (see the comment inside).
  // Geometry and adjacency are invariant across seeds; retain them instead of rebuilding maps/edge keys.
  var WORLD_TOPO=null;
  var TILE_GRAPH_CACHE=null,CORNER_GRAPH_CACHE=null;
  function tileGraph(v,f,vf){
    var graphKey=v.length+':'+f.length;
    if(!window.__hpTileGraph)throw new Error('tileGraph: Rust 커널을 쓸 수 없음');
    if(!TILE_GRAPH_CACHE||TILE_GRAPH_CACHE.key!==graphKey)TILE_GRAPH_CACHE={key:graphKey,nb:window.__hpTileGraph(v.length,f)};return TILE_GRAPH_CACHE.nb
  }
  function cornerGraph(f,K,n){
    var graphKey=n+':'+K;
    if(!window.__hpCornerGraph)throw new Error('cornerGraph: Rust 커널을 쓸 수 없음');
    if(!CORNER_GRAPH_CACHE||CORNER_GRAPH_CACHE.key!==graphKey)CORNER_GRAPH_CACHE={key:graphKey,cn:window.__hpCornerGraph(f,n)};return CORNER_GRAPH_CACHE.cn
  }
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

  // ---------- hydrology data classes (used by the generator) ----------
  // the river network of a finished world: nodes, segments, stems, systems, basins, tile index. No gameplay in here.
  class RiverNetwork{
    constructor(o){for(var k in o)this[k]=o[k]}
    // route ANY per-corner runoff (season, snow melt ...) down the same drainage tree; this.runoff is the static baseline
    route(runoff){var self=this,acc=Float32Array.from(runoff),o,c,r;
      if(self.topo){for(o=0;o<self.topo.length;o++){c=self.topo[o];var a=acc[c],O=self.outs,b=5*c;for(var z=0;z<O[b];z++)acc[O[b+1+2*z]]+=a*O[b+2+2*z]}}
      else for(o=self.order.length-1;o>=0;o--){c=self.order[o];r=self.recv[c];if(r>=0)acc[r]+=acc[c]}
      return {acc:acc,segQ:self.segs.map(function(s){return acc[s.corners[Math.max(0,s.corners.length-2)]]/self.lcnt})}}
  }
  // ---------- rain shaping ----------
  // The vapour sweep (climateFinal) decides how much water the air carries; this class decides how that turns into rain on the tiles.
  // Kept separate so the sweep stays a plain transport model and the rain look can be tuned in one place.
  //  orographic : share of the passing vapour that one tile wrings out. Slope is derived once from the neighbourhood's mean upslope,
  //               then the effect saturates so a ridge is a strong but finite sink instead of stripping the air bare in a single step
  //  rainFrom   : rain on a tile = baseline (frontal / convective rain that follows the vapour the tile sees) + what the slope squeezes out.
  //               Without the baseline the lowlands only got the leftovers (about 1% of the air per tile) and ridges 60x more
  //  compress   : rank-preserving power law applied to the final rain field: windward ridges stay the wettest places, but not by a factor of fifty
  // neighbour weights, per-tile constants and sweep order for both moisture solves (Rust)
  
  // ---------- flow around obstacles ----------
  // Flow lives on the edges of the tile graph. Each tile has a conductance c (0 = wall, 1 = open); an edge uses the smaller of its two tiles.
  // A potential-flow correction makes the divergence the wanted one, so water / air goes AROUND an island or a ridge and closes up behind it:
  //   sum_j c_ij (chi_j - chi_i) = sum_j (c_ij - keepDiv) f0_ij ,   f_ij = c_ij (f0_ij - (chi_j - chi_i))     (keepDiv 1: keep f0's divergence, 0: remove it)
  // Graph-Laplacian solver (L = D - W): aggregation multigrid as the preconditioner of a conjugate-gradient iteration. Converges in tens of cycles whatever the tile count,
  // where the plain relaxation it replaces needed thousands of sweeps and still stopped at its iteration cap.
  
  
  // Wind and ocean-current solves use the same immutable tile geometry. Reuse the
  // edge directions / CSR adjacency instead of rebuilding a second ~550k-edge operator.
  ;
  
  // Ocean currents: the wind drags the surface water along the zonal belts (trades west, westerlies east, polar easterlies west). Coasts and
  // islands are walls, the flow is corrected to go around them, so gyres, coast-following boundary currents and wakes behind islands follow
  // from the geometry instead of from rules. Poleward flow carries warm water, equatorward flow cold water.
