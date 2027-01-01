// js/app/ 의 조각을 순서대로 이어 하나의 스크립트로 실행한다. 조각끼리 변수를 공유하므로 순서를 바꾸지 말 것.
(function(){
  var parts=["01-boot","02-mesh-color","03-view-layers","04-biome-climate","05-regions-tectonics","06-plates-hydrology","07-temperature","08-scene-rivers","09-gamedata-wind-channels","09b-generate","09c-channels","09d-planet-service","10-textures-plots","10b-paint","11-input-picking","12-flatmap","13-ai-capture"];
  var code=parts.map(function(n){var r=new XMLHttpRequest();r.open('GET','js/app/'+n+'.js',false);r.send();
    if(r.status!==200)throw new Error('js/app/'+n+'.js 로드 실패: '+r.status);return r.responseText}).join('');
  var el=document.createElement('script');el.textContent=code;document.body.appendChild(el);
})();
