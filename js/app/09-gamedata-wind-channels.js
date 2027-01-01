  // ---------- GAME DATA LAYER: reads a finished World, never writes to it, never used by the generator ----------
  class WaterAccess{
    constructor(world){this.w=world}
    floodRisk(i){return this.w.fp[i]}   // floodplain: low flat land beside a big, slow river
    access(i){return this.w.gw[i]}      // damp ground around rivers and lakes, 0..1
  }
  function readRiver(T,i){var r=rustF64('hp_river_at',[],5,function(f,p,o){f(i,o)}),wa=new WaterAccess(T);
      return {onRiver:!!r[0],distance:r[1],order:r[2],flow:r[3],basin:r[4],floodRisk:wa.floodRisk(i),access:wa.access(i)}}
  function riverText(T,i,r){var o=[];
      if(r.onRiver)o.push('강 '+r.order+'차 · 유량 '+(r.flow*100).toFixed(1)+'% · 수계 #'+(r.basin+1));
      else if(r.distance<255)o.push('강까지 '+r.distance+'칸');
      if(r.floodRisk> __C[1870])o.push('범람 위험 '+Math.round(r.floodRisk*100)+'%');
      if(T.kind[i]>1)o.push('수자원 접근 '+Math.round(r.access*100)+'%');
      return o.join(' · ')}


  // ---------- wind view ----------
  
  // flow texture (line integral convolution on the tile graph): tile noise averaged along each streamline
  function flowTex(T,key){var c=T['_lic_'+key];if(c)return c;var W=T[key],P=T.vp,nb=T.bnb,n=P.length,p3=new Float64Array(3*n),w3=new Float64Array(3*n),off=[0],adj=[],i;
    for(i=0;i<n;i++){p3.set(P[i],3*i);if(W[i])w3.set([W[i][0],W[i][1],W[i][2]],3*i);adj.push.apply(adj,nb[i]);off.push(adj.length)}
    var r=rustF64('hp_flow_tex',[p3,w3,off,adj],2*n+1,function(fn,p,o){fn.apply(null,p.concat([adj.length,n,o]))});
    return T['_lic_'+key]={tex:Float32Array.from(r.subarray(0,n)),m:Float32Array.from(r.subarray(n,2*n)),top:r[2*n]}}
  
  function windBase(T,i){if(!T.wd||!T.vp)return hex(0x24506b);return flowTile(T,i,true)}
  // streamlines through the wind field; spaced out with a coarse occupancy grid so lines do not pile up. Thin tail -> thick head with an arrow tip; colour = speed.
  

  
  // ---------- river channels: the river is not drawn over the tiles; the tiles next to it are cut back so the channel fits exactly ----------
    
  // move every corner of a tile inwards so that edge k is pulled back by D[k] (edges without river stay where they are)
  
  var GCH=null,BASE_TOPO_CACHE=null,bq=0,selI=-1,busyE=document.getElementById('busy');
  function build(){if(bq)return;bq=1;busyE.classList.add('on');requestAnimationFrame(function(){bq=0;selI=-1;markPending(false);var tb=performance.now();window.__hpRustMetrics={calls:{},ms:{},totalMs:0};calcBadge(null,0);try{buildNow()}catch(e){showDiagnostic('buildNow / '+(window.__hpPhase||'unknown phase'),e)}finally{window.__hpPhase='(idle)';busyE.classList.remove('on');wake=performance.now();calcBadge(null,Math.max(1,wake-tb))}})}
  function clearSel(){selI=-1;document.getElementById('sel').innerHTML='';dropSel()}
