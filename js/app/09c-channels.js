

  // ---------- generation animation: the planet is shown while it is being made ----------
  var animTok=0,PC=null,boost=0,introT=0,animating=false,skipFn=null,hasVec=false;
  function crustCellColor(pid,id){return hslRgb((pid*.618+.05)%1,.62,.34+.26*(((id+1)*.7548776662)%1))}
  
