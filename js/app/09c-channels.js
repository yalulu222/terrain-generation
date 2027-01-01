

  // ---------- generation animation: the planet is shown while it is being made ----------
  var relief=true,RLX=true,CORR=null,animTok=0,PC=null,boost=0,introT=0,animating=false,skipFn=null,hasVec=false;
  function crustCellColor(pid,id){var c=new THREE.Color().setHSL((pid*.618+.05)%1,.62,.34+.26*(((id+1)*.7548776662)%1));return [c.r,c.g,c.b]}
  
