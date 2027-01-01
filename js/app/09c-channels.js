

  // ---------- generation animation: the planet is shown while it is being made ----------
  var SCR=null; // present() 가 만드는 화면 상태 {worldId, carve, 범례 HTML 캐시}
  var animTok=0,PC=null,boost=0,introT=0,animating=false,skipFn=null,hasVec=false;
  function crustCellColor(pid,id){return hslRgb((pid*.618+.05)%1,.62,.34+.26*(((id+1)*.7548776662)%1))}
  
