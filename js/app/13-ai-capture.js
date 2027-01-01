  // ---------- AI capture: hpAIShot({view,width,lat,names}) -> Promise<PNG data URL> ----------
  var aiW=0,aiBusy=Promise.resolve();
  function aiIdle(){return new Promise(function(ok){(function f(){if(SCR&&!animating)ok();else setTimeout(f,100)})()})}
  function aiView(){return VB.filter(function(x){return document.getElementById(x).classList.contains('on')})[0]||'terr'}
  window.hpAIShot=function(o){o=o||{};var job=aiBusy.then(aiIdle).then(function(){
    var view=o.view||'terr',prevEnv=UI.env,prev=aiView(),open=mapOpen,lat0=latG.visible,nm=UI.showNames;
    if(VB.indexOf(view)<0)throw new Error('view: '+VB.join(','));
    setView(view);
    return aiIdle().then(function(){try{
      aiW=o.width||1600;latG.visible=o.lat!==false;UI.showNames=!!o.names;if(!open)setMap(true);else drawMap();
      var c=document.createElement('canvas'),P=56,x,p;c.width=aiW+P*2;c.height=aiW/2+P;x=c.getContext('2d');
      x.fillStyle='#000';x.fillRect(0,0,c.width,c.height);x.drawImage(mapC,P,P);
      x.fillStyle='#fff';x.font='22px sans-serif';x.textBaseline='middle';
      x.fillText('view='+view+'  seed='+seed+'  level='+level+'  sea='+Math.round(G.sea*100)+'%  Mollweide',P,P/2);
      x.font='16px sans-serif';x.textAlign='right';
      if(latG.visible)[60,30,0,-30,-60].forEach(function(a){p=moll(-Math.PI,a*Math.PI/180);x.fillText(a+'°',P+p[0]-6,P+p[1])});
      return c.toDataURL('image/png')
    }finally{aiW=0;latG.visible=lat0;UI.showNames=nm;setMap(open);setView(prev,prevEnv)}})});
    aiBusy=job.catch(function(){});return job};
  mapC.addEventListener('click',function(e){var r=mapC.getBoundingClientRect(),x=(e.clientX-r.left)/r.width*mW,y=(e.clientY-r.top)/r.height*mH,u=(x-mW/2)/(mW/2),yy=(mH/2-y)/(mH/2);
    if(Math.abs(yy)>=1)return;var th=Math.asin(yy),lat=Math.asin((2*th+Math.sin(2*th))/Math.PI),lon=Math.PI*u/Math.cos(th);if(Math.abs(lon)>Math.PI)return;
    var px=Math.cos(lat)*Math.cos(lon),py=Math.sin(lat),pz=-Math.cos(lat)*Math.sin(lon),h=Math.hypot(px,pz);rotateTo(Math.atan2(py,h),Math.atan2(-px,pz))});
  
  document.getElementById('map').addEventListener('click',function(){setMap(!mapOpen)});
  document.getElementById('mapx').addEventListener('click',function(){setMap(false)});
  addEventListener('keydown',function(e){if(e.target.closest&&e.target.closest('input,textarea')||e.metaKey||e.ctrlKey||e.altKey)return;var k=e.key,s= __C[2006]*Math.min(1,(dist-1)/ __C[2007]);
    if(k==='ArrowLeft')globe.rotation.y-=s;else if(k==='ArrowRight')globe.rotation.y+=s;else if(k==='ArrowUp')globe.rotation.x=clampX(globe.rotation.x-s);else if(k==='ArrowDown')globe.rotation.x=clampX(globe.rotation.x+s);
    else if(k==='+'||k==='=')setAlt((dist-1)/ __C[2008]);else if(k==='-'||k==='_')setAlt((dist-1)* __C[2009]);
    else if(/^[1-9]$/.test(k))setView(PIPE[+k-1]);else if(k==='m'||k==='M')setMap(!mapOpen);else if(k==='n'||k==='N')document.getElementById('seed').click();else if(k==='Escape')clearSel();else return;
    auto=false;vx=vy=0;e.preventDefault()});
  stage.addEventListener('dblclick',function(){if(selI>=0&&SCR){var p=planetService.getTilePosition(SCR.worldId,selI);rotateTo(Math.atan2(p[1],Math.hypot(p[0],p[2])),Math.atan2(-p[0],p[2]))}});
  addEventListener('hashchange',function(){var k=hashStr();applyHash();if(hashStr()!==k)build()});
  applyHash();
  var lastSig='',wake=0;['pointerdown','pointerup','click','keydown','wheel','resize','hashchange'].forEach(function(t){addEventListener(t,function(){wake=performance.now()},true)});
  addEventListener('resize',resize);resize();build();
  (function loop(){if(introT){var u=Math.min(1,(performance.now()-introT)/2800);cz=dist*(1+ __C[2010]*Math.pow(1-u,3));if(u>=1){introT=0;cz=dist}}
    if(boost> __C[2011]&&!drag){globe.rotation.y+=boost*Math.min(1,(dist-1)/ __C[2012]);boost*= __C[2013]}
    if(auto&&!drag&&!pcount())globe.rotation.y+= __C[2014]*Math.min(1,(dist-1)/ __C[2015]);
    if(!drag&&!pcount()&&Math.abs(vx)+Math.abs(vy)> __C[2016]){globe.rotation.y+=vx;globe.rotation.x=clampX(globe.rotation.x+vy);vx*= __C[2017];vy*= __C[2018]}
    (function(){var z=Math.max( __C[2019],dist- __C[2020])/ __C[2021],g=seaG.children.concat(latG.children,resG.children),q;for(q=0;q<g.length;q++){var u=g[q].userData;if(u.bw)g[q].scale.set(u.bw*z,u.bh*z,1)}})();latG.rotation.set(globe.rotation.x,globe.rotation.y,globe.rotation.z);seaG.rotation.set(globe.rotation.x,globe.rotation.y,globe.rotation.z);resG.rotation.set(globe.rotation.x,globe.rotation.y,globe.rotation.z);cz+=(dist-cz)* __C[2022];applyCam();var nn=Math.max( __C[2023],Math.min( __C[2024], __C[2025]*(Math.hypot(cam.position.y,cam.position.z)- __C[2026])));if(Math.abs(nn-cam.near)>cam.near* __C[2027]){cam.near=nn;cam.updateProjectionMatrix()}if(stars)stars.rotation.set(globe.rotation.x* __C[2028],globe.rotation.y* __C[2029],0);var sg=globe.rotation.x.toFixed(5)+','+globe.rotation.y.toFixed(5)+','+cz.toFixed(4)+','+tiltNow.toFixed(3);window.__rsWake=function(){lastSig=''};if(sg!==lastSig||performance.now()-wake<1200){lastSig=sg;if(mapOpen)drawMarker();if(!glLost)try{scene.updateMatrixWorld();cam.updateMatrixWorld();window.__rsDraw&&window.__rsDraw(cam,globe,renderer,scene)}catch(e){showDiagnostic('renderer.render',e);return}}requestAnimationFrame(loop)})();
  }
  window.__hpThreeLoadAttempts=[];
  Promise.resolve(window.__hpRustReady).then(function(){try{initApp()}catch(e){showDiagnostic('initApp exception',e)}});
})();
