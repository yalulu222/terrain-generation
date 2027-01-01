  // ---------- three.js ----------
  var renderer=(function(){var c=document.createElement('canvas'),pr=1;c.style.display='block';var w2=!!document.createElement('canvas').getContext('webgl2');
    return{domElement:c,capabilities:{isWebGL2:w2,getMaxAnisotropy:function(){return 8}},setPixelRatio:function(r){pr=r},setSize:function(w,h){c.width=Math.floor(w*pr);c.height=Math.floor(h*pr);c.style.width=w+'px';c.style.height=h+'px'},getClearColor:function(k){return k.setRGB(0,0,0)},getClearAlpha:function(){return 0}}})();
  window.__hpWebGL2=!!renderer.capabilities.isWebGL2;window.__hpWebGL=true;
  renderer.setPixelRatio(Math.min(devicePixelRatio||1,2));
  stage.appendChild(renderer.domElement);
  // Big buffers drop their CPU copy after upload (onUpload), so a restored WebGL context cannot re-upload them:
  // pause drawing while the context is gone and rebuild the meshes when it comes back.
  var glLost=false;renderer.domElement.addEventListener('webglcontextlost',function(){glLost=true});
  renderer.domElement.addEventListener('webglcontextrestored',function(){glLost=true;build()});
  var scene=new THREE.Scene(),cam=new THREE.PerspectiveCamera(40,1, __C[1716],50);
  var dist= __C[1717],cz= __C[1718],gameView=true,tiltNow=0,ATM=null;cam.position.z=dist;scene.fog=new THREE.Fog(0x86a6cc,900,1000);
  var sun=new THREE.DirectionalLight(0xfff0d8, __C[1719]);sun.position.set(3,2,4);scene.add(sun);var rim=new THREE.DirectionalLight(0x8fb6ff, __C[1720]);rim.position.set(-3,-1,-2);scene.add(rim);
  scene.add(new THREE.HemisphereLight( __C[1721],0x6d5f4c, __C[1722]));
  var globe=new THREE.Group();scene.add(globe);
  globe.rotation.x= __C[1723];

  // ---------- latitude lines: every 15deg, stronger at 30/60, equator, tropics and polar circles coloured + labelled ----------
  var latG=new THREE.Group();latG.visible=false;scene.add(latG);var seaG=new THREE.Group();seaG.visible=false;scene.add(seaG);var resG=new THREE.Group();resG.visible=false;scene.add(resG);
  (function(){
    var LR= __C[1724],defs=[],a,k;
    for(a=-75;a<=75;a+=15)defs.push([a,a===0?0xffffff:0xffffff,a===0? __C[1725]:(a%30===0? __C[1726]: __C[1727]),a===0?'적도 0°':Math.abs(a)%30===0?Math.abs(a)+'°'+(a>0?'N':'S'):'']);
    defs.push([ __C[1728],0xffc857, __C[1729],'북회귀선 23.4°N'],[- __C[1730],0xffc857, __C[1731],'남회귀선 23.4°S'],[ __C[1732],0x8fd3ff, __C[1733],'북극권 66.6°N'],[- __C[1734],0x8fd3ff, __C[1735],'남극권 66.6°S']);
    function label(txt,col){var c=document.createElement('canvas');c.width=256;c.height=64;var x=c.getContext('2d');x.font='600 30px sans-serif';x.textAlign='center';x.textBaseline='middle';
      x.lineWidth=7;x.strokeStyle='rgba(0,0,0,.65)';x.strokeText(txt,128,32);x.fillStyle='#'+('00000'+col.toString(16)).slice(-6);x.fillText(txt,128,32);
      var sp=new THREE.Sprite(new THREE.SpriteMaterial({map:new THREE.CanvasTexture(c),transparent:true,depthWrite:false}));sp.scale.set(.2,.05,1);sp.userData.bw=.2;sp.userData.bh=.05;return sp}
    defs.forEach(function(d){var la=d[0]*Math.PI/180,pts=[],cl=Math.cos(la),sl=Math.sin(la);
      for(k=0;k<128;k++){var l=k/128*2*Math.PI;pts.push(cl*Math.cos(l)*LR,sl*LR,cl*Math.sin(l)*LR)}
      var g=new THREE.BufferGeometry();g.setAttribute('position',new THREE.Float32BufferAttribute(pts,3));
      latG.add(new THREE.LineLoop(g,new THREE.LineBasicMaterial({color:d[1],transparent:true,opacity:d[2]})));
      if(d[3])[ __C[1736], __C[1737]+Math.PI].forEach(function(l){var sp=label(d[3],d[1]);sp.position.set(cl*Math.cos(l)* __C[1738],sl* __C[1739],cl*Math.sin(l)* __C[1740]);latG.add(sp)})})
  })();

  // ---------- rivers ----------
  // chains of tile-corner points -> nudged by a position-based meander field (stronger on flat ground, so confluences stay joined) -> Catmull-Rom spline -> ribbon that widens continuously with the flow
  function riverTris(cfg,T,cent,top){
    var m=cent.length,c3=new Float64Array(3*m),cs=new Float64Array(m),start=[0],ids=[],acc=[],sea=[],i;
    for(i=0;i<m;i++){c3.set(cent[i],3*i);cs[i]=top.relief?top.CS(i)-cfg.C[1884]+cfg.C[1884]:0}
    T.rch.forEach(function(c){for(var j=0;j<c.p.length;j++){ids.push(c.p[j]);acc.push(c.a[j])}start.push(ids.length);sea.push(c.sea?1:0)});
    if(!ids.length)return {arr:[]};
    var K=[8/cfg.level,cfg.C[1741],T.T,top.relief?1:0].concat(cfg.C.slice(1769,1791),cfg.C[1884]);
    var R=rustF64('hp_river_arrows',[c3,cs,start,ids,acc,sea,K],1+9*ids.length,function(f,p,o){f(p[0],p[1],m,p[2],p[3],p[4],p[5],sea.length,ids.length,p[6],o)});
    return {arr:R.subarray(1,1+R[0])}}

  // smooth river: Catmull-Rom spline through the chain's corner points (so tributaries, confluences and the mouth still meet exactly), the same small position-based meander
  // at every shared corner, width growing with the discharge, and every point of the ribbon (centre + both banks) sitting on the terrain surface found by surf(P, corner)
  // v13: the river path follows hex corners, which zig-zags with the hex grid. Relax it before adding meander noise; end points and junction corners (shared by several chains) stay fixed so tributaries still meet their parent.
  function riverJunctions(T,n){var J=window.__hpRiverJ;if(J&&J.T===T&&J.n===n)return J.cnt;var cnt=new Uint8Array(n);T.rch.forEach(function(c){for(var i=0;i<c.p.length;i++)if(cnt[c.p[i]]<255)cnt[c.p[i]]++});window.__hpRiverJ={T:T,n:n,cnt:cnt};return cnt}

  // Cached topology and batched terrain-surface intersections for river ribbons.
  function hpRiverSurfCache(top){
    var api=window.__hpRust,old=window.__hpSurfTopology;
    if(old&&old.v===top.v&&old.cent===top.cent&&old.f===top.f&&old.vf===top.vf)return old.ptr;
    if(old&&old.ptr&&api&&api.hp_surf_cache_free){try{api.hp_surf_cache_free(old.ptr)}catch(e){console.warn('[hp L3494]',e)}}
    if(!api||!api.hp_surf_cache_new)return 0;
    var nv=top.v.length,nt=top.cent.length,nf=0,nvf=0,i,j;
    for(i=0;i<nt;i++)nf+=top.f[i].length;
    for(i=0;i<nv;i++)nvf+=top.vf[i].length;
    var p={};
    try{
      p.v=api.hp_alloc_f64(nv*3);p.c=api.hp_alloc_f64(nt*3);
      p.fo=api.hp_alloc_u32(nt+1);p.fi=api.hp_alloc_u32(nf);
      p.vo=api.hp_alloc_u32(nv+1);p.vi=api.hp_alloc_u32(nvf);
      var mem=api.memory.buffer;
      var vv=new Float64Array(mem,p.v,nv*3),cc=new Float64Array(mem,p.c,nt*3);
      var fo=new Uint32Array(mem,p.fo,nt+1),fi=new Uint32Array(mem,p.fi,nf);
      var vo=new Uint32Array(mem,p.vo,nv+1),vi=new Uint32Array(mem,p.vi,nvf),z=0;
      for(i=0;i<nv;i++){vv[i*3]=top.v[i][0];vv[i*3+1]=top.v[i][1];vv[i*3+2]=top.v[i][2]}
      for(i=0;i<nt;i++){cc[i*3]=top.cent[i][0];cc[i*3+1]=top.cent[i][1];cc[i*3+2]=top.cent[i][2]}
      z=0;fo[0]=0;for(i=0;i<nt;i++){for(j=0;j<top.f[i].length;j++)fi[z++]=top.f[i][j];fo[i+1]=z}
      z=0;vo[0]=0;for(i=0;i<nv;i++){for(j=0;j<top.vf[i].length;j++)vi[z++]=top.vf[i][j];vo[i+1]=z}
      var ptr=api.hp_surf_cache_new(p.v,p.c,p.fo,p.fi,p.vo,p.vi,nv,nt,nf,nvf);p={};
      if(!ptr)throw new Error('hp_surf_cache_new returned null');window.__hpSurfTopology={v:top.v,cent:top.cent,f:top.f,vf:top.vf,ptr:ptr};
      return ptr;
    }catch(e){
      Object.keys(p).forEach(function(k){if(p[k]){try{if(k==='v'||k==='c')api.hp_free_f64(p[k],k==='v'?nv*3:nt*3);else if(k==='fo')api.hp_free_u32(p[k],nt+1);else if(k==='fi')api.hp_free_u32(p[k],nf);else if(k==='vo')api.hp_free_u32(p[k],nv+1);else if(k==='vi')api.hp_free_u32(p[k],nvf)}catch(_){console.warn('[hp L3516]',_)}}});
      window.__hpRustStatus='하천 지형 캐시 실패: '+String(e);return 0;
    }
  }
  function hpRiverSurfBatch(top,RT,CSarr,points,tiles){
    var api=window.__hpRust,cache=hpRiverSurfCache(top);
    if(!cache)return null;
    var nq=tiles.length,p={};
    try{
      p.points=api.hp_alloc_f64(points.length);p.tiles=api.hp_alloc_u32(nq);
      p.rt=api.hp_alloc_f32(RT.length);p.cs=api.hp_alloc_f32(CSarr.length);p.out=api.hp_alloc_f64(nq);
      var mem=api.memory.buffer;
      new Float64Array(mem,p.points,points.length).set(points);
      new Uint32Array(mem,p.tiles,nq).set(tiles);
      new Float32Array(mem,p.rt,RT.length).set(RT);
      new Float32Array(mem,p.cs,CSarr.length).set(CSarr);
      var t0=performance.now();
      api.hp_surf_eval(cache,p.points,p.tiles,p.rt,p.cs,nq,p.out);
      mem=api.memory.buffer;
      var out=new Float64Array(mem,p.out,nq).slice();
      recordRustMetric('하천 표면 교차',performance.now()-t0,true);
      return out;
    }catch(e){window.__hpRustStatus='하천 표면 커널 실패: '+String(e);return null}
    finally{
      if(p.points)api.hp_free_f64(p.points,points.length);
      if(p.tiles)api.hp_free_u32(p.tiles,nq);
      if(p.rt)api.hp_free_f32(p.rt,RT.length);
      if(p.cs)api.hp_free_f32(p.cs,CSarr.length);
      if(p.out)api.hp_free_f64(p.out,nq);
    }
  }
  function riverRibbonRust(cfg,T,cent,top){
    var chains=T.rch.filter(function(c){return c.p.length>=2}),nc=chains.length,i;
    if(!nc)return {pos:new Float32Array(0),t:new Float32Array(0),s:new Float32Array(0)};
    var start=[0],ids=[],acc=[],seas=[],q=0,segs=0,n=cent.length,c3=new Float64Array(3*n);
    chains.forEach(function(c){for(var j=0;j<c.p.length;j++){ids.push(c.p[j]);acc.push(c.a[j])}start.push(ids.length);seas.push(c.sea?1:0);var m=(c.p.length-1)*6+1;q+=m;segs+=m-1});
    for(i=0;i<n;i++)c3.set(cent[i],3*i);
    var len=nc+1+9*q,B=rustF64('hp_ribbon_build',[c3,riverJunctions(T,n),start,ids,acc,seas,cfg.C.slice(1791,1797).concat(cfg.C.slice(1833,1869))],len,function(fn,p,o){fn.apply(null,p.concat([cfg.level,T.T,cfg.seed>>>0,n,nc,ids.length,q,o]))});
    var ends=B.subarray(0,nc+1),times=B.subarray(nc+1,nc+1+q),tiles=Uint32Array.from(B.subarray(nc+1+q,nc+1+3*q)),bank=B.subarray(nc+1+3*q),radii;
    if(top.relief){
      var CSarr=new Float32Array(top.f.length);for(i=0;i<top.f.length;i++)CSarr[i]=top.CS(i);
      radii=hpRiverSurfBatch(top,top.RT,CSarr,bank,tiles);
      if(!radii)return null;
    }else{radii=new Float64Array(q*2);radii.fill( cfg.C[1869])}
    var M=rustF64('hp_ribbon_mesh',[ends,times,bank,radii],30*segs,function(fn,p,o){fn.apply(null,p.concat([cfg.C[1834],nc,q,segs,o]))});
    return {pos:Float32Array.from(M.subarray(0,18*segs)),t:Float32Array.from(M.subarray(18*segs,24*segs)),s:Float32Array.from(M.subarray(24*segs))}
  }
  function riverRibbon(cfg,T,cent,top){
    if(!window.__HP_DISABLE_RIBBON_RUST&&window.__hpRust&&top){
      var startRibbon=performance.now();
      try{var out=riverRibbonRust(cfg,T,cent,top);if(out){recordRustMetric('하천 리본',performance.now()-startRibbon);return out}}
      catch(e){window.__hpRustStatus='하천 리본 커널 실패: '+String(e)}
    }
    throw new Error('riverRibbon: Rust 커널 결과 없음')
  }

