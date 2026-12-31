  // ---------- flat map: Mollweide ellipse, drawn in its own card; the globe keeps running underneath ----------
  var mapOpen=false,mapC=document.getElementById('mapc'),mapM=document.getElementById('mapm'),mapB=document.getElementById('mapbox'),mW=300,mH=150,mD=1,TH=null;
  function thTable(){var e=window.__hpE,p=e.th_table();TH=new Float32Array(e.memory.buffer,p,2049).slice()}
  function moll(lon,lat){if(!TH)thTable();var u=(lat+Math.PI/2)/Math.PI*2048,j=Math.max(0,Math.min(2047,Math.floor(u))),th=TH[j]+(TH[j+1]-TH[j])*(u-j),R=mW/(4*Math.SQRT2);
    return [mW/2+2*Math.SQRT2/Math.PI*R*lon*Math.cos(th),mH/2-Math.SQRT2*R*Math.sin(th)]}
  function placeMap(){var big=mapB.classList.contains('big');mW=Math.round(Math.max(190,Math.min(760,stage.clientWidth-28)*(big?1:.55)));mH=Math.round(mW/2);mD=Math.min(devicePixelRatio||1,2);if(aiW){mW=aiW;mH=aiW/2;mD=1}
    [mapC,mapM].forEach(function(c){c.style.width=mW+'px';c.style.height=mH+'px';c.width=Math.round(mW*mD);c.height=Math.round(mH*mD)});
    stage.style.setProperty('--mt',(mH+46)+'px')}
  
  function mapShadeOn(){return !(viewBio||viewPlate||viewPlateType||viewHeat||viewTemp||viewStress||viewWet||viewRain||viewWind||viewCur)}
  // The map is rendered per pixel: inverse Mollweide -> point on the sphere -> two nearest tiles (position wobbled by noise so the hex grid
  // disappears), colours blended softly inside a land mass or inside the sea, hard at the shore. Land gets a soft relief shading.
  // river curves for the painted globe and the flat map: points from Rust, strokes on the canvas
  function strokeMapRivers(g,T,cent,wScale,project){
    var chains=T.rch.filter(function(c){return c.p.length>=2}),start=[0],ids=[],acc=[],sz=[],q=0,i,n=cent.length,c3=new Float64Array(3*n);
    if(!chains.length)return;
    chains.forEach(function(c){for(var j=0;j<c.p.length;j++){ids.push(c.p[j]);acc.push(c.a[j]);sz.push(c.s[j])}start.push(ids.length);q+=(c.p.length-1)*5+1});
    for(i=0;i<n;i++)c3.set(cent[i],3*i);
    var R=rustF64('hp_map_rivers',[c3,start,ids,acc,sz],3*q,function(fn,p,o){fn.apply(null,p.concat([T.T,level,viewBio?0:1,wScale,seed>>>0,n,chains.length,ids.length,q,o]))}),at=0;
    chains.forEach(function(c){var k,end=(c.p.length-1)*5+1,prevLon=null,prevXY=null;
      for(k=0;k<end;k++,at+=3){var lo=R[at],xy=project(lo,R[at+1]);
        if(prevXY&&Math.abs(lo-prevLon)<Math.PI){g.lineWidth=R[at+2];g.beginPath();g.moveTo(prevXY[0],prevXY[1]);g.lineTo(xy[0],xy[1]);g.stroke()}
        prevLon=lo;prevXY=xy}})}
  function mapImage(T,v,vf,RS,eq){
    var n=v.length,W=eq?eq:Math.round(mW*RS),Hh=eq?eq/2:Math.round(mH*RS),i,api=window.__hpRust,nb=T.bnb,v3=new Float64Array(3*n),col=new Float64Array(3*n),lk=new Float64Array(n),off=[0],adj=[];
    if(!api||!api.hp_map_image)throw new Error('hp_map_image: Rust 커널을 쓸 수 없음');
    for(i=0;i<n;i++){var c=colOf(T,i,v[i],vf[i]);v3.set(v[i],3*i);col[3*i]=c[0];col[3*i+1]=c[1];col[3*i+2]=c[2];lk[i]=T.lk[i]?1:0;adj.push.apply(adj,nb[i]);off.push(adj.length)}
    var ins=[v3,col,T.kind,lk,T.ht,off,adj,__C.slice(1979,2005)],ps=ins.map(function(a){return api.hp_alloc_f64(a.length||1)}),po=api.hp_alloc_u8(4*W*Hh);
    ins.forEach(function(a,k){new Float64Array(api.memory.buffer,ps[k],a.length).set(a)});
    api.hp_map_image.apply(null,ps.concat([mapShadeOn()?1:0,eq?1:0,W,Hh,seed>>>0,adj.length,n,po]));
    var cv=document.createElement('canvas');cv.width=W;cv.height=Hh;var oc=cv.getContext('2d'),img=oc.createImageData(W,Hh);
    img.data.set(new Uint8Array(api.memory.buffer,po,4*W*Hh));oc.putImageData(img,0,0);
    ins.forEach(function(a,k){api.hp_free_f64(ps[k],a.length||1)});api.hp_free_u8(po,4*W*Hh);
    return cv}
  var paintOn=false,paintMesh=null;
  function paintSync(){if(!LAST||animating)return;
    if(paintMesh){globe.remove(paintMesh);paintMesh.material.map.dispose();paintMesh.material.dispose();paintMesh.geometry.dispose();paintMesh=null}
    globe.children.forEach(function(o){if(o.userData.paintHid){o.visible=true;o.userData.paintHid=false}});
    if(!paintOn)return;
    var T=LAST.T,v=LAST.v,W=2048,PI=Math.PI,cv=mapImage(T,v,LAST.vf,1,W),g=cv.getContext('2d');
    if(riverVisible()&&T.rch.length){var cent=LAST.cent,FF=level*.55;g.lineCap='round';g.lineJoin='round';g.strokeStyle='rgb(36,86,132)';g.globalAlpha=.88;
      strokeMapRivers(g,T,cent,W/1400,function(lo,la){return [(lo+PI)/(2*PI)*W,(.5-la/PI)*W/2]});
      g.globalAlpha=1}
    var tx=new THREE.CanvasTexture(cv);tx.anisotropy=4;
    globe.children.forEach(function(o){if(o.visible){o.visible=false;o.userData.paintHid=true}});
    paintMesh=new THREE.Mesh(new THREE.SphereGeometry(1.012,192,96),new THREE.MeshLambertMaterial({map:tx}));globe.add(paintMesh)}
  function paintLater(){if(paintOn)setTimeout(paintSync,30)}
  document.getElementById('paint').addEventListener('click',function(){paintOn=!paintOn;this.classList.toggle('on',paintOn);paintSync()});
  function drawMap(){if(!mapOpen||!LAST||animating)return;
    placeMap();var ctx=mapC.getContext('2d'),T=LAST.T,v=LAST.v,vf=LAST.vf,PI=Math.PI,k;
    ctx.setTransform(mD,0,0,mD,0,0);ctx.clearRect(0,0,mW,mH);
    ctx.save();ctx.beginPath();ctx.ellipse(mW/2,mH/2,mW/2,mH/2,0,0,2*PI);ctx.clip();
    ctx.fillStyle='#0a1218';ctx.fillRect(0,0,mW,mH);
    ctx.imageSmoothingEnabled=true;ctx.imageSmoothingQuality='high';
    ctx.drawImage(mapImage(T,v,vf,v.length>30000?1:Math.min(mD,1.5)),0,0,mW,mH);
    // soft vignette so the ellipse reads as a sphere laid flat
    if(!aiW){ctx.save();ctx.translate(mW/2,mH/2);ctx.scale(1,mH/mW);var gr=ctx.createRadialGradient(0,0,mW*.28,0,0,mW/2);gr.addColorStop(0,'rgba(0,10,20,0)');gr.addColorStop(1,'rgba(0,10,20,.34)');ctx.fillStyle=gr;ctx.fillRect(-mW/2,-mW/2,mW,mW);ctx.restore()}
    if(riverVisible()&&T.rch.length){var cent=LAST.cent,FF=level*.55,rl=document.createElement('canvas');rl.width=mapC.width;rl.height=mapC.height;var rc2=rl.getContext('2d');
      rc2.setTransform(mD,0,0,mD,0,0);rc2.lineCap='round';rc2.lineJoin='round';rc2.strokeStyle='rgb(36,86,132)';
      strokeMapRivers(rc2,T,cent,mW/700,moll);
      ctx.globalAlpha=.88;ctx.drawImage(rl,0,0,mW,mH);ctx.globalAlpha=1}
    if(latG.visible){var LD=[],a2,p3,p4;for(a2=-75;a2<=75;a2+=15)LD.push([a2,'#ffffff',a2===0?.9:(a2%30===0?.5:.25)]);
      LD.push([23.44,'#ffc857',.8],[-23.44,'#ffc857',.8],[66.56,'#8fd3ff',.85],[-66.56,'#8fd3ff',.85]);
      ctx.lineWidth=1;LD.forEach(function(d){p3=moll(-PI,d[0]*PI/180);p4=moll(PI,d[0]*PI/180);ctx.globalAlpha=d[2];ctx.strokeStyle=d[1];ctx.beginPath();ctx.moveTo(p3[0],p3[1]);ctx.lineTo(p4[0],p4[1]);ctx.stroke()});
      ctx.globalAlpha=.16;ctx.strokeStyle='#ffffff';for(a2=-150;a2<=150;a2+=30){ctx.beginPath();for(k=-90;k<=90;k+=3){p3=moll(a2*PI/180,k*PI/180);if(k>-90)ctx.lineTo(p3[0],p3[1]);else ctx.moveTo(p3[0],p3[1])}ctx.stroke()}
      ctx.globalAlpha=1}
    if(showNames&&T.sinfo){ctx.font='italic 600 '+Math.max(9,Math.round(mW/62))+'px Georgia,serif';if('letterSpacing' in ctx)ctx.letterSpacing='1px';ctx.textAlign='center';ctx.textBaseline='middle';ctx.lineWidth=3;ctx.lineJoin='round';
      (showNames?T.sinfo.slice(0,24).concat(T.linfo||[]):T.sinfo.slice(0,24)).forEach(function(q){var c=v[q.center],pp=moll(Math.atan2(-c[2],c[0]),Math.asin(c[1]));ctx.strokeStyle='rgba(5,20,40,.55)';ctx.strokeText(q.name,pp[0],pp[1]);ctx.fillStyle='rgba(235,245,255,.92)';ctx.fillText(q.name,pp[0],pp[1])});
      if('letterSpacing' in ctx)ctx.letterSpacing='0px'}
    
    ctx.restore();ctx.strokeStyle='rgba(150,165,175,.7)';ctx.lineWidth=1;ctx.beginPath();ctx.ellipse(mW/2,mH/2,mW/2-.5,mH/2-.5,0,0,2*PI);ctx.stroke();
    drawMarker()}
  // yellow outline = the part of the planet the globe is showing right now, dot = centre of the view
  function drawMarker(){if(!LAST)return;var ctx=mapM.getContext('2d'),PI=Math.PI,q=globe.quaternion.clone().conjugate(),f=new THREE.Vector3(0,0,1).applyQuaternion(q),
      rho=Math.acos(Math.min(1,1/dist)),ax=Math.abs(f.y)<.9?[0,1,0]:[1,0,0],a=[ax[1]*f.z-ax[2]*f.y,ax[2]*f.x-ax[0]*f.z,ax[0]*f.y-ax[1]*f.x],la=Math.hypot(a[0],a[1],a[2]),k;
    a=[a[0]/la,a[1]/la,a[2]/la];var b=[f.y*a[2]-f.z*a[1],f.z*a[0]-f.x*a[2],f.x*a[1]-f.y*a[0]];
    ctx.setTransform(mD,0,0,mD,0,0);ctx.clearRect(0,0,mW,mH);ctx.save();ctx.beginPath();ctx.ellipse(mW/2,mH/2,mW/2,mH/2,0,0,2*PI);ctx.clip();
    ctx.strokeStyle='#ffd23f';ctx.lineWidth=1.5;ctx.setLineDash([5,3]);ctx.beginPath();var pl=null,cr=Math.cos(rho),sr=Math.sin(rho);
    for(k=0;k<=96;k++){var t=k/96*2*PI,c=Math.cos(t)*sr,s2=Math.sin(t)*sr,x=f.x*cr+a[0]*c+b[0]*s2,y=f.y*cr+a[1]*c+b[1]*s2,z=f.z*cr+a[2]*c+b[2]*s2,lo=Math.atan2(-z,x),pt=moll(lo,Math.asin(Math.max(-1,Math.min(1,y))));
      if(pl===null||Math.abs(lo-pl)>PI)ctx.moveTo(pt[0],pt[1]);else ctx.lineTo(pt[0],pt[1]);pl=lo}
    ctx.stroke();ctx.setLineDash([]);var cp=moll(Math.atan2(-f.z,f.x),Math.asin(Math.max(-1,Math.min(1,f.y))));
    ctx.fillStyle='#ffd23f';ctx.strokeStyle='#000';ctx.lineWidth=1.5;ctx.beginPath();ctx.arc(cp[0],cp[1],4,0,2*PI);ctx.fill();ctx.stroke();ctx.restore()}
  function setMap(on){mapOpen=on;mapB.style.display=on?'block':'none';stage.classList.toggle('mapon',on);document.getElementById('map').classList.toggle('on',on);
    if(on){placeMap();drawMap()}else stage.style.removeProperty('--mt')}
  var rtok=0;
  function rotateTo(rx,ry){auto=false;vx=vy=0;var r0=globe.rotation.x,y0=globe.rotation.y,dy=((ry-y0+Math.PI)%(2*Math.PI)+2*Math.PI)%(2*Math.PI)-Math.PI,t0=performance.now(),id=++rtok,tx=clampX(rx);
    (function st(){if(id!==rtok||drag)return;var u=Math.min(1,(performance.now()-t0)/800),e=u< __C[2005]?2*u*u:1-Math.pow(-2*u+2,2)/2;globe.rotation.x=r0+(tx-r0)*e;globe.rotation.y=y0+dy*e;if(u<1)requestAnimationFrame(st)})()}
