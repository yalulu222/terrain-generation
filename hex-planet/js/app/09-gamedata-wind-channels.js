  // ---------- GAME DATA LAYER: reads a finished World, never writes to it, never used by the generator ----------
  class RiverQuery{
    constructor(world){this.w=world;this.net=world.river}
    // everything a game system may ask about water at one tile
    at(i){var N=this.net,t=N.tile,ids=[],j;for(j=t.segStart[i];j<t.segStart[i+1];j++)ids.push(t.segIds[j]);
      var ms=t.mainSeg[i]>=0?N.segs[t.mainSeg[i]]:null,nr=t.nearest[i],h=t.hops[i],ns=nr>=0&&t.mainSeg[nr]>=0?N.segs[t.mainSeg[nr]]:null;
      return {hasRiver:ids.length>0,segments:ids,mainSegment:ms,streamOrder:ms?ms.streamOrder:0,discharge:t.flow[i],dischargeNearby:t.flowNear[i],
        hops:h<255?h:Infinity,distanceRad:nr>=0?Math.acos(Math.min(1,N.v[i][0]*N.v[nr][0]+N.v[i][1]*N.v[nr][1]+N.v[i][2]*N.v[nr][2])):Infinity,
        basin:t.basin[i],system:ms?ms.system:ns?ns.system:-1,isLake:!!this.w.lk[i]}}
    route(runoff){return this.net.route(runoff)}   // dynamic discharge (seasonal rain, snow melt)
  }
  class WaterAccess{
    constructor(world){this.w=world}
    floodRisk(i){return this.w.fp[i]}   // floodplain: low flat land beside a big, slow river
    access(i){return this.w.gw[i]}      // damp ground around rivers and lakes, 0..1
  }
  function riverLine(T,i){var d=new RiverQuery(T).at(i),wa=new WaterAccess(T),o=[];
      if(d.hasRiver)o.push('강 '+d.streamOrder+'차 · 유량 '+(d.discharge*100).toFixed(1)+'% · 수계 #'+(d.system+1));
      else if(d.hops<255)o.push('강까지 '+d.hops+'칸');
      if(wa.floodRisk(i)> __C[1870])o.push('범람 위험 '+Math.round(wa.floodRisk(i)*100)+'%');
      if(T.kind[i]>1)o.push('수자원 접근 '+Math.round(wa.access(i)*100)+'%');
      return o.join(' · ')}


  // ---------- wind view ----------
  
  // flow texture (line integral convolution on the tile graph): tile noise averaged along each streamline
  function flowTex(T,key){var c=T['_lic_'+key];if(c)return c;var W=T[key],P=T.vp,nb=T.bnb,n=P.length,p3=new Float64Array(3*n),w3=new Float64Array(3*n),off=[0],adj=[],i;
    for(i=0;i<n;i++){p3.set(P[i],3*i);if(W[i])w3.set([W[i][0],W[i][1],W[i][2]],3*i);adj.push.apply(adj,nb[i]);off.push(adj.length)}
    var r=rustF64('hp_flow_tex',[p3,w3,off,adj],2*n+1,function(fn,p,o){fn.apply(null,p.concat([adj.length,n,o]))});
    return T['_lic_'+key]={tex:Float32Array.from(r.subarray(0,n)),m:Float32Array.from(r.subarray(n,2*n)),top:r[2*n]}}
  
  function windBase(T,i){if(!T.wd||!T.vp)return hex(0x24506b);return flowTile(T,i,true)}
  // streamlines through the wind field; spaced out with a coarse occupancy grid so lines do not pile up. Thin tail -> thick head with an arrow tip; colour = speed.
  

  function boostNorm(na,pos){var api=window.__hpRust,n=na.length/3,a=api.hp_alloc_f32(na.length),b=api.hp_alloc_f32(pos.length);
    new Float32Array(api.memory.buffer,a,na.length).set(na);new Float32Array(api.memory.buffer,b,pos.length).set(pos);api.hp_norm_boost(a,b,n);
    na.set(new Float32Array(api.memory.buffer,a,na.length));api.hp_free_f32(a,na.length);api.hp_free_f32(b,pos.length)}
  
  // ---------- river channels: the river is not drawn over the tiles; the tiles next to it are cut back so the channel fits exactly ----------
    
  // move every corner of a tile inwards so that edge k is pulled back by D[k] (edges without river stay where they are)
  
  var GCH=null,BASE_TOPO_CACHE=null,bq=0,selI=-1,busyE=document.getElementById('busy');
  function build(){if(bq)return;bq=1;busyE.classList.add('on');requestAnimationFrame(function(){bq=0;selI=-1;markPending(false);var tb=performance.now();window.__hpRustMetrics={calls:{},ms:{},totalMs:0};calcBadge(null,0);try{buildNow()}catch(e){showDiagnostic('buildNow / '+(window.__hpPhase||'unknown phase'),e)}finally{window.__hpPhase='(idle)';busyE.classList.remove('on');wake=performance.now();calcBadge(null,Math.max(1,wake-tb))}})}
  function clearSel(){selI=-1;document.getElementById('sel').innerHTML='';dropSel()}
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
    var BT=BASE_TOPO_CACHE&&BASE_TOPO_CACHE.level===level?BASE_TOPO_CACHE:null,
      g=GH?GH.g:BT?BT.g:ico2(level),f=g.f,
      v0=GH?GH.v0:BT?BT.v0:g.v.map(function(p){return Math.abs(p[1])> __C[1881]?norm([p[0]+ __C[1882],p[1],p[2]+ __C[1883]]):p});
    if(!BT){BASE_TOPO_CACHE=BT={level:level,g:g,v0:v0,vf:GH?GH.vf:null}}
    var v=GH?GH.v:jit?jitterAll(v0):v0;
    var cf=function(vv){return f.map(function(q){return norm([(vv[q[0]][0]+vv[q[1]][0]+vv[q[2]][0])/3,(vv[q[0]][1]+vv[q[1]][1]+vv[q[2]][1])/3,(vv[q[0]][2]+vv[q[1]][2]+vv[q[2]][2])/3])})},cent=GH?GH.cent:cf(v);
    var vf=GH?GH.vf:BT.vf||v.map(function(){return []});
    if(!GH){cent.forEach(function(c,k){c.id=k});
    if(!BT.vf){f.forEach(function(q,i){q.forEach(function(k){vf[k].push(i)})});BT.vf=vf}
    GCH={k:gk,g:g,v0:v0,v:v,cent:cent,vf:vf}}
    window.__hpPhase='terrain simulation';
    // Each tile is a fan: one centre plus its unique ring vertices, shared only within that tile.
    // This avoids repeating centre/ring positions for every triangle as the old non-indexed mesh did.
    var NT=3*f.length,pos=new Float32Array((v.length+NT)*3),col=new Uint8Array((v.length+NT)*3),TXK=new Uint8Array(v.length),idx=new Uint32Array(NT*3),
      gridIdx=new Uint32Array(NT),borderIdx=new Uint32Array(NT),crustIdx=new Uint32Array(NT),centPos=new Float32Array(f.length*3),
      TC=new Uint8Array(v.length*3),
      tp=[],ringStart=new Uint32Array(v.length+1),ri=0,ii=0,li=0,bi=0,cbi=0,pents=0,ck=ck0,T;
    if(PC&&PC.k!==gk)PC=null;
    if(CK===ck&&CT)T=CT;else{CT=null;CK=ck;T=CT=terrain(v0,f,jit?cf(v0):cent,vf)}
      T.vp=v=window.__hpPts(v);
    T.vv=v;if(T.bioK!==G.tmp+'|'+G.wet){T.bio=window.__hpOwn(bioMap(T,v,f,vf));T.bioK=G.tmp+'|'+G.wet}buildSeaLabels(T,v);
    window.__hpPhase='mesh buffers';RLX=relief&&!viewWind&&!viewCur&&!viewCrust;
    // Smoothing is only used by raised terrain. Flat/vector views need neither copies nor neighbour passes.
    // 높이·타일 반지름·꼭짓점·선 목록은 Rust(hp_mesh)가 한 번에 만듦
    var n9=v.length,m9=f.length,C9=new Float64Array(3*m9),i9,cN=0;
    for(i9=0;i9<m9;i9++)C9.set(cent[i9],3*i9);
    for(i9=0;i9<n9;i9++)cN+=vf[i9].length;
    var na=tileStore(T,v,T.bnb);
    var K9=[RLX?1:0,sea,seed>>>0,__C[1876],__C[1877],__C[1878],__C[1879],__C[1880],__C[1885],__C[1886],T.cc?1:0];
    var M=rustF64('hp_mesh_stored',[C9,K9],(n9+1)+2*n9+m9+cN+3*(n9+cN)+3*m9+3*cN+3+3*cN,function(fn,p,o){fn(p[0],p[1],na,n9,m9,o)});
    var at=0,part=function(len){var r=M.subarray(at,at+len);at+=len;return r};
    ringStart.set(part(n9+1));var hsO=part(n9);T.hs=RLX?window.__hpOwn(Float32Array.from(hsO)):null;var rtO=part(n9),RT=RLX?Float32Array.from(rtO):null,CSc=Float32Array.from(part(m9)),order=part(cN);
    function CS(c){return CSc[c]}
    CORR=function(c){return RLX?CS(c)- __C[1884]:1};
    pos.set(part(3*(n9+cN)));centPos.set(part(3*m9));idx.set(part(3*cN));var cnt9=part(3);li=cnt9[0];bi=cnt9[1];cbi=cnt9[2];gridIdx.set(part(cN));borderIdx.set(part(cN));crustIdx.set(part(cN));
    var carve=!!(riverVisible()&&T.rch&&T.rch.length);
    v.forEach(function(p,i){
      var fs=vf[i];if(fs.length===5)pents++;
      var c=colOf(T,i,p,fs),base=i*3,r0=ringStart[i],r1=ringStart[i+1];
      TC[base]=Math.round(c[0]*255);TC[base+1]=Math.round(c[1]*255);TC[base+2]=Math.round(c[2]*255);
      col[base]=TC[base];col[base+1]=TC[base+1];col[base+2]=TC[base+2];
      var cs=tp[i]=[];for(var k=r0;k<r1;k++){cs.push(cent[order[k]]);var o=(v.length+k)*3;col[o]=TC[base];col[o+1]=TC[base+1];col[o+2]=TC[base+2]}
    });
    window.__hpPhase='river and line buffers';
    var cpos=new Float32Array(0),ct=new Float32Array(0),cSd=null;
    // Keep the main tile buffers in place: avoid allocating/copying full-size P9/C9/T9 arrays.
    
    var geo=new THREE.BufferGeometry();
    geo.setIndex(new THREE.BufferAttribute(idx,1));
    geo.setAttribute('position',new THREE.BufferAttribute(pos,3));
    if(!RLX)geo.setAttribute('normal',geo.attributes.position);
    if(RLX){geo.computeVertexNormals();var na=geo.attributes.normal.array,rx,ry,rl,nx,ny,nz2,nl;smoothNorm(na,v.length,ringStart,tp,f,T,pos);
      boostNorm(na,pos)}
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

  // ---------- generation animation: the planet is shown while it is being made ----------
  var relief=true,RLX=true,CORR=null,animTok=0,PC=null,boost=0,introT=0,animating=false,skipFn=null,hasVec=false;
  function crustCellColor(pid,id){var c=new THREE.Color().setHSL((pid*.618+.05)%1,.62,.34+.26*(((id+1)*.7548776662)%1));return [c.r,c.g,c.b]}
  
