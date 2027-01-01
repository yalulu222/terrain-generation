  // ---------- interaction ----------
  // one finger: rotate (1:1 with the finger, slower when zoomed in) + inertia · two fingers: pinch to zoom · tap: tile info
  var drag=false,lx=0,ly=0,sx=0,sy=0,auto=!(window.matchMedia&&matchMedia('(prefers-reduced-motion: reduce)').matches),ptr={},pd=1,pz= __C[1953],multi=false,vx=0,vy=0,lt=0;
  function pcount(){return Object.keys(ptr).length}
  function pdist(){var k=Object.keys(ptr),a=ptr[k[0]],b=ptr[k[1]];return Math.max(1,Math.hypot(a.x-b.x,a.y-b.y))}
  // game view: when you zoom in the camera tips forward (up to ~57 deg) and looks at the ground ahead like Civilization; zoomed out it is the plain globe
  function applyCam(){var alt=cz-1,tg=gameView?1.0*ss(.75,.16,alt):0,th,d=alt;tiltNow+=(tg-tiltNow)*.15;if(Math.abs(tg-tiltNow)<.002)tiltNow=tg;th=tiltNow;
    cam.position.set(0,-Math.sin(th)*d,1+Math.cos(th)*d);cam.up.set(0,1,0);cam.lookAt(0,0,1);cam.updateMatrixWorld();var nr=Math.min(.1,Math.max(.004,d*.25));if(Math.abs(cam.near-nr)>1e-4){cam.near=nr;cam.updateProjectionMatrix()}
    if(scene.fog){if(th>.04){scene.fog.near=d*1.6;scene.fog.far=d*7.5}else{scene.fog.near=900;scene.fog.far=1000}}   // distance haze only in game view
    window.__rsView={d:d,th:th};if(ATM)ATM.uniforms.uA.value=ss(.1,.5,alt)}   // the glow shell must not fill the screen once the camera is inside it
  function setAlt(a){dist=1+Math.max( __C[1954],Math.min(5,a))} // zoom by height above the surface: even feel from orbit down to the ground
  function kRot(){return  __C[1955]*2*(dist-1)*Math.tan(cam.fov*Math.PI/360)/Math.max(200,stage.clientHeight)}
  function clampX(x){return Math.max(- __C[1956],Math.min( __C[1957],x))}
  stage.addEventListener('pointerdown',function(e){if(e.target.closest&&e.target.closest('button,#mapbox'))return;auto=false;ptr[e.pointerId]={x:e.clientX,y:e.clientY};try{stage.setPointerCapture(e.pointerId)}catch(_){}vx=vy=0;
    if(pcount()===1){drag=true;multi=false;lx=sx=e.clientX;ly=sy=e.clientY}
    else if(pcount()===2){multi=true;drag=false;pd=pdist();pz=dist}});
  stage.addEventListener('pointermove',function(e){if(!ptr[e.pointerId])return;ptr[e.pointerId]={x:e.clientX,y:e.clientY};
    if(pcount()>=2){setAlt((pz-1)*pd/pdist());cz=dist;return}
    if(!drag)return;
    var k=kRot(),dx=(e.clientX-lx)*k,dy=(e.clientY-ly)*k;
    globe.rotation.y+=dx;globe.rotation.x=clampX(globe.rotation.x+dy);
    vx= __C[1958]*vx+ __C[1959]*dx;vy= __C[1960]*vy+ __C[1961]*dy;lt=performance.now();lx=e.clientX;ly=e.clientY});
  function pend(e){if(e.target.closest&&e.target.closest('button,#mapbox,#sel,details'))return;var had=ptr[e.pointerId];delete ptr[e.pointerId];var rem=Object.keys(ptr);
    if(rem.length===1){var q=ptr[rem[0]];lx=q.x;ly=q.y;drag=true;vx=vy=0;return} // pinch ended: keep rotating with the remaining finger, no jump
    drag=false;if(rem.length>0)return;
    if(performance.now()-lt>90)vx=vy=0;
    if(e.type==='pointercancel'||multi||!had||!SCR||Math.hypot(e.clientX-sx,e.clientY-sy)>10)return;
    var r=stage.getBoundingClientRect(),m=new THREE.Vector2((e.clientX-r.left)/r.width*2-1,-((e.clientY-r.top)/r.height)*2+1),rc=new THREE.Raycaster();
    if(!(window.__rsRay&&window.__rsRay(m.x,m.y,rc.ray)))rc.setFromCamera(m,cam);var ti=rayTile(rc.ray);if(ti>=0)pick(ti);else clearSel()}
  ['sel'].forEach(function(id){var el=document.getElementById(id);['pointerdown','pointerup','click','wheel','touchstart','touchmove'].forEach(function(t){el.addEventListener(t,function(ev){ev.stopPropagation()},{passive:true})})});stage.addEventListener('pointerdown',function(ev){if(ev.target.closest&&ev.target.closest('details'))ev.stopImmediatePropagation()},true);stage.addEventListener('pointerup',pend);stage.addEventListener('pointercancel',pend);
  stage.addEventListener('wheel',function(e){e.preventDefault();setAlt((dist-1)*Math.exp(e.deltaY* __C[1962]))},{passive:false});
  ['gesturestart','gesturechange','gestureend'].forEach(function(g){document.addEventListener(g,function(e){e.preventDefault()})}); // iOS Safari page pinch
  stage.addEventListener('contextmenu',function(e){e.preventDefault()});

  // ---------- tile picking: 광선을 globe 좌표로 바꾸는 일만 화면에서 하고, 고르기는 PlanetService 가 한다 ----------
  function eBuf(){var e=window.__hpE;return new Float64Array(e.memory.buffer,e.buf(),256)}
  function rayTile(ry){if(!SCR)return -1;globe.updateMatrixWorld();var inv=new THREE.Matrix4().copy(globe.matrixWorld).invert(),o=ry.origin.clone().applyMatrix4(inv),d=ry.direction.clone().transformDirection(inv);
    return planetService.pickTile(planetService.getWorldId(),[o.x,o.y,o.z],[d.x,d.y,d.z])}
  function dropSel(){if(hl){globe.remove(hl);hl.traverse(function(o){if(o.geometry)o.geometry.dispose();if(o.material)o.material.dispose()});hl=null}}
  // yellow fan + outline lifted a hair above the very same triangles the terrain is made of
  function selMesh(i){var M=planetService.getTileMesh(planetService.getWorldId(),i),pts=M.ring,m=pts.length/3,fill,p=M.center;
    var B=eBuf();B.set(p.concat(pts));window.__hpE.sel_fan(m);fill=B.slice(128,128+9*m);
    var g1=new THREE.BufferGeometry(),g2=new THREE.BufferGeometry(),grp=new THREE.Group();
    g1.setAttribute('position',new THREE.Float32BufferAttribute(pts,3));g2.setAttribute('position',new THREE.Float32BufferAttribute(fill,3));
    grp.add(new THREE.Mesh(g2,new THREE.MeshBasicMaterial({color:0xffd23f,transparent:true,opacity:.28,side:THREE.DoubleSide,depthWrite:false,polygonOffset:true,polygonOffsetFactor:-2,polygonOffsetUnits:-2})));
    grp.add(new THREE.LineLoop(g1,new THREE.LineBasicMaterial({color:0xffd23f})));return grp}
  function pick(i){selI=i;var T=planetService.getWorldSnapshot(planetService.getWorldId()),q=planetService.getTileInfo(planetService.getWorldId(),i);
    collapseLegend();document.getElementById('sel').innerHTML='<b>'+(T.lk[i]?(T.ck&&T.ck[i]?'칼데라호':'호수'):(T.vo&&T.vo[i])?(T.kind[i]>1?'':'해저 ')+(T.vs&&T.vs[i]===2?'휴화산':'활화산')+['',' (섭입대)',' (열곡)',' (열점)'][T.vo[i]]:(T.dl&&T.dl[i])?'삼각주':(q.glacier||(T.bio&&T.bio[i]===0))?'빙하':T.kind[i]>1?LC5[q.landClass][0]:KN[T.kind[i]])+'</b>'+(T.ln&&T.ln[i]>=0&&T.linfo[T.ln[i]]?' · '+T.linfo[T.ln[i]].name:'')+(T.kind[i]<2&&!T.lk[i]?' · 수심 약 '+Math.max(10,Math.round((T.world.sea-T.ht[i])*T.world.depthK/10)*10).toLocaleString('ko-KR')+'m':' · 고도 약 '+(Math.round(7500*Math.pow(Math.max(0,(T.ht[i]-T.world.sea- __C[1967])/(1-T.world.sea- __C[1968])),2)/10)*10).toLocaleString('ko-KR')+'m')+' · '+(T.pent[i]?'오각형 · ':'')+'판 '+(T.pl[i]+1)+(' ('+(T.plates[T.pl[i]].c?'대륙판':'해양판')+' · '+((T.cr&&T.cr[i])?'대륙 지각':'해양 지각')+')')+(T.tr[i]?' · 강 '+T.tr[i]+'변':'')+(T.kind[i]>1||T.lk[i]?'<br>'+riverText(T,i,q.river):'')+(T.lk[i]?lakeInfo(q.lake):'')+(UI.view==='cur'&&T.sst&&T.kind[i]<2&&T.sst[i]>-50?'<br>🌡 해수면 온도 약 '+Math.round(T.sst[i])+'°C · 위도 + 해류 보정':'')+(UI.view==='temp'?'<br>'+tempInfo(T,i,q.temperature):UI.view==='wet'?'<br>'+humInfo(T,i,q.humidity)+'<br>'+rainInfo(T,i,q.rain):UI.view==='rain'?'<br>'+rainInfo(T,i,q.rain):'')+(T.kind[i]>1&&!T.lk[i]?(q.biome?bioDetail(T,i,q.biome):''):'')+(T.kind[i]<2&&T.sr&&T.sr[i]>=0?'<br>'+seaInfo(T,i):'');
    dropSel();
    hl=selMesh(i);globe.add(hl)}

  var lv=document.getElementById('lv'),lvn=document.getElementById('lvn');
  lv.addEventListener('input',function(){lvn.textContent=lv.value+'단계 · '+(10*lv.value*lv.value+2).toLocaleString('ko-KR')+'개'+(lv.value>128?' · 느림':'')});
  lv.addEventListener('change',function(){level=+lv.value;markPending()});
  document.getElementById('seed').addEventListener('click',function(){seed=Math.floor(Math.random()*100000);markPending()});
  var optDefs=[
    ['sea',60,80,70,function(v){return v+'%'}],
    ['mt',60,150,100,function(v){return (v/100).toFixed(2)+'×'}],
    ['np',5,25,12,function(v){return v+'개'}],
    ['tmp',-8,8,0,function(v){return (v>0?'+':'')+v+'℃'}],
    ['wet',50,180,100,function(v){return (v/100).toFixed(2)+'×'}],
    ['eqh',40,100,50,function(v){return v+'%'}],
    ['crustCells',30,400,180,function(v){return v+'개'}],
    ['crustCores',1,10,2,function(v){return v+'개'}],
    ['crustMode',0,2,1,function(v){return ['초대륙','보통','작은 대륙'][v]}],
    ['crustShape',0,100,50,function(v){return v+'%'}]
  ];
  function syncOpt(id,value){var el=document.getElementById('g_'+id),out=document.getElementById('v_'+id),raw=(id==='sea'||id==='mt'||id==='wet'||id==='eqh')?Math.round(value*100):value;if(el)el.value=raw;if(out){var d=optDefs.filter(function(x){return x[0]===id})[0];out.textContent=d?d[4](raw):String(raw)}}
  function bindOpt(d){var id=d[0],el=document.getElementById('g_'+id),out=document.getElementById('v_'+id);el.addEventListener('input',function(){out.textContent=d[4](+el.value)});el.addEventListener('change',function(){var v=+el.value;if(id==='crustCells')CRUST_CELLS=v;else if(id==='crustCores')CRUST_CORES=v;else if(id==='crustMode')CRUST_MODE=v;else if(id==='crustShape')CRUST_SHAPE=v;else if(id==='sea'||id==='mt'||id==='wet'||id==='eqh')G[id]=v/100;else G[id]=v;markPending()})}
  optDefs.forEach(bindOpt);
  document.getElementById('g_rnd').addEventListener('click',function(){G.sea= __C[1969]+Math.random()* __C[1970];G.mt= __C[1971]+Math.random()* __C[1972];G.np=5+Math.floor(Math.random()*21);G.tmp=-8+Math.floor(Math.random()*17);G.wet= __C[1973]+Math.random()* __C[1974];CRUST_CELLS=30+Math.floor(Math.random()*371);CRUST_CELLS=Math.round(CRUST_CELLS/5)*5;CRUST_CORES=1+Math.floor(Math.random()*10);CRUST_MODE=Math.floor(Math.random()*3);CRUST_SHAPE=5*Math.floor(Math.random()*21);optDefs.forEach(function(d){syncOpt(d[0],d[0]==='crustCells'?CRUST_CELLS:d[0]==='crustCores'?CRUST_CORES:d[0]==='crustMode'?CRUST_MODE:d[0]==='crustShape'?CRUST_SHAPE:G[d[0]])});seed=Math.floor(Math.random()*100000);markPending()});
  document.getElementById('names').addEventListener('click',function(){UI.showNames=!UI.showNames;this.classList.toggle('on',UI.showNames);updNames();if(mapOpen)drawMap()});
  function hashStr(){return 's='+seed+'&sea='+G.sea.toFixed(2)+'&mt='+G.mt.toFixed(2)+'&np='+G.np+'&tmp='+G.tmp+'&wet='+G.wet.toFixed(2)+'&cc='+CRUST_CELLS+'&cn='+CRUST_CORES+'&cm='+CRUST_MODE+'&cx='+CRUST_SHAPE+'&eq='+G.eqh.toFixed(2)+'&dv='+encodeURIComponent(JSON.stringify(DV))+'&l='+level}
  function applyHash(){try{var h=location.hash.replace(/^#/,''),m,q=new URLSearchParams(h);if(m=h.match(/^m(\d+)-([0-2]{5})-(\d+)$/)){seed=+m[1];G.sea=[.62,.70,.80][+m[2][0]];G.mt=[.75,1,1.3][+m[2][1]];G.np=[10,19,32][+m[2][2]];G.tmp=[-6,0,6][+m[2][3]];G.wet=[.6,1,1.6][+m[2][4]];level=Math.max(16,Math.min(192,+m[3]))}else{
      if(q.has('s'))seed=+q.get('s');['sea','mt','np','tmp','wet'].forEach(function(k){if(q.has(k))G[k]=+q.get(k)});if(q.has('cc'))CRUST_CELLS=+q.get('cc');if(q.has('cn'))CRUST_CORES=+q.get('cn');if(q.has('cm'))CRUST_MODE=+q.get('cm');if(q.has('cx'))CRUST_SHAPE=+q.get('cx');if(q.has('l'))level=Math.max(16,Math.min(192,+q.get('l')))}
      if(q.has('s'))dvSet(q.has('dv')?JSON.parse(q.get('dv')):{},true);if(q.has('eq'))G.eqh=+q.get('eq');G.eqh=Math.max(.4,Math.min(1,G.eqh));G.sea=Math.max(.60,Math.min(.80,G.sea));G.np=Math.max(5,Math.min(25,G.np));CRUST_CELLS=Math.max(30,Math.min(400,Math.round(CRUST_CELLS/5)*5));CRUST_CORES=Math.max(1,Math.min(10,CRUST_CORES));CRUST_MODE=Math.max(0,Math.min(2,Math.round(CRUST_MODE)||0));CRUST_SHAPE=Math.max(0,Math.min(100,Math.round(CRUST_SHAPE/5)*5));optDefs.forEach(function(d){syncOpt(d[0],d[0]==='crustCells'?CRUST_CELLS:d[0]==='crustCores'?CRUST_CORES:d[0]==='crustMode'?CRUST_MODE:d[0]==='crustShape'?CRUST_SHAPE:G[d[0]])});lv.value=level;lvn.textContent=level+'단계 · '+(10*level*level+2).toLocaleString('ko-KR')+'개'}catch(e){console.warn('[hp L4077]',e)}}
  
  
  
  // game data: one column per attribute, neighbours as index lists, rivers as corner chains
  
  document.getElementById('seednum').addEventListener('click',function(){var r=prompt('맵 번호를 입력하세요 (숫자)',seed);if(r===null)return;var n=parseInt(r,10);if(isNaN(n))return;seed=Math.abs(n);markPending()});
    var pb=document.getElementById('pent');
  pb.addEventListener('click',function(){UI.showPent=!UI.showPent;pb.classList.toggle('on',UI.showPent);build()});
  function tg(id,fn){var b=document.getElementById(id);b.addEventListener('click',function(){fn();b.classList.toggle('on');if(id==='ero'||id==='jit')markPending();else build()})}
  document.getElementById('genb').addEventListener('click',function(){build()});
  function flip(id,fn){var b=document.getElementById(id);b.addEventListener('click',function(){fn();b.classList.toggle('on')})}
  function riverVisible(){return makeViewState().river}
  var VB=['terr','plate','plateType','crust','belt','heat','temp','stress','wet','rain','wind','bio','cur'];
  function setView(k,env){UI.view=k;UI.env=(k==='bio'&&env)||null;
    TXU.uOn.value=txOn(UI)?1:0;VB.forEach(function(x){document.getElementById(x).classList.toggle('on',x===k&&!UI.env)});if(window.__envSync)window.__envSync();updNames();
    if(animating)return;if(SCR&&SCR.carve===riverVisible()&&k!=='wind'&&k!=='cur'&&!hasVec&&globe.children.length){var vs=makeViewState(),L=recolor(vs);if(BL){BL.material.opacity=(k==='plate'||k==='crust')? __C[1977]: __C[1978];BL.visible=UI.showBord||k==='crust'}if(CBL)CBL.visible=k==='crust';setInfo(vs,L.info,{seed:seed,level:level});drawMap()}else build()}
  VB.forEach(function(k){document.getElementById(k).addEventListener('click',function(){setView(k)})});
  flip('riv',function(){UI.showRiv=!UI.showRiv;if(!animating&&SCR)build()});
  flip('flow',function(){UI.showFlow=!UI.showFlow;if(UI.showFlow&&riverVisible()&&!AM&&SCR)build();if(AM)AM.visible=UI.showFlow&&riverVisible()&&UI.view!=='bio'});
  flip('infob',function(){UI.showInfo=!UI.showInfo;var q=document.getElementById('infoq');document.getElementById('info').style.display=UI.showInfo?'':'none';q.style.opacity=UI.showInfo?'':'.45';q.setAttribute('aria-pressed',UI.showInfo)});
  // one-tap copy of the same switch, always visible next to the settings button
  document.getElementById('infoq').addEventListener('click',function(){document.getElementById('infob').click();this.setAttribute('aria-pressed',UI.showInfo);this.style.opacity=UI.showInfo?'':'.45'});
  flip('lat',function(){latG.visible=!latG.visible});
  flip('grid',function(){UI.showGrid=!UI.showGrid;if(GL)GL.visible=UI.showGrid});
  flip('bord',function(){UI.showBord=!UI.showBord;if(BL)BL.visible=UI.showBord||UI.view==='crust'});
  tg('rel',function(){UI.relief=!UI.relief});tg('jit',function(){jit=!jit});tg('ero',function(){erode=!erode});
  (function(){var opts=document.getElementById('opts'),fold=document.getElementById('fold');
    fold.addEventListener('click',function(){var hidden=!opts.hidden;opts.hidden=hidden;opts.classList.toggle('hide',hidden);
      fold.setAttribute('aria-expanded',hidden?'false':'true');
      fold.setAttribute('aria-label',hidden?'옵션 열기':'옵션 접기');
      fold.textContent=hidden?'▸':'▾';
      requestAnimationFrame(resize);
    });
  })();

  (function(){var bar=document.getElementById('bar'),adv=document.getElementById('advb'),info=document.getElementById('info'),sel=document.getElementById('sel'),stage=document.getElementById('stage'),q=0;
    adv.addEventListener('click',function(){var o=bar.classList.toggle('advon');adv.classList.toggle('on',o);adv.setAttribute('aria-expanded',o?'true':'false')});
    info.addEventListener('pointerdown',function(e){if(e.target.closest('.rg'))e.stopPropagation()});
    info.addEventListener('click',function(e){var g=e.target.closest('.rg');if(g){rgOpen=!rgOpen;g.classList.toggle('open',rgOpen)}});
    sel.addEventListener('pointerdown',function(e){e.stopPropagation()});
    sel.addEventListener('click',function(e){if(e.target.closest('#selx'))clearSel()});
    if(window.ResizeObserver)new ResizeObserver(function(){cancelAnimationFrame(q);q=requestAnimationFrame(resize)}).observe(stage);
  })();
  

  function resize(){if(mapOpen)drawMap();var w=Math.max(1,stage.clientWidth),h=Math.max(1,stage.clientHeight);renderer.setSize(w,h,false);cam.aspect=w/h;cam.fov=cam.aspect<1?2*Math.atan(Math.tan(20*Math.PI/180)/cam.aspect)*180/Math.PI:40;cam.updateProjectionMatrix()}

