  // ---------- map options: 0 / 1 (default) / 2 ----------
  var G={sea: __C[0],mt:1,np:12,tmp:0,wet:1,eqh: __C[1]},CRUST_CELLS=180,CRUST_CORES=2,CRUST_MODE=1,CRUST_SHAPE=50,pending=false;   // LK: share of the v34 crust-thickness effect on mountain width/strength that is kept (0 = v33 fixed values, 1 = full v34)
  // WorldConfig: 빌드 시점의 설정 사본. 생성·조회·색 코드는 화면 설정 대신 이것만 읽는다
  // 고급 설정(DV, CHG)과 상수(__C)도 여기에 복사. 화면 전용 색·선 상수만 __C 를 직접 읽음
  function makeWorldConfig(){return {level:level,seed:seed,erode:erode,jit:jit,G:Object.assign({},G),CRUST_CELLS:CRUST_CELLS,CRUST_CORES:CRUST_CORES,CRUST_MODE:CRUST_MODE,CRUST_SHAPE:CRUST_SHAPE,oldClimate:/oldclim/.test(location.href),fingerprint:/[?&#]fp\b/.test(location.href),DV:Object.assign({},DV),CHG:Object.assign({},CHG),C:__C.slice()}}
  var WC=makeWorldConfig();
  // ViewState: UI 의 한 시점 사본. 메시·색·지도 계산은 UI 대신 이 값(vs)을 인자로 받는다
  var NO_RIVER=['plate','plateType','crust','heat','temp','stress','wet','rain','wind','cur'];
  function makeViewState(){var k=UI.view;return Object.freeze({view:k,env:UI.env,showPent:UI.showPent,showGrid:UI.showGrid,showBord:UI.showBord,showNames:UI.showNames,showInfo:UI.showInfo,
    relief:UI.relief&&k!=='wind'&&k!=='cur'&&k!=='crust',river:UI.showRiv&&NO_RIVER.indexOf(k)<0,flow:UI.showFlow})}
  function TMPO(cfg){return cfg.G.tmp/75}
  function WETO(cfg){return (cfg.G.wet-1)* cfg.C[2]}
  function gkey(cfg){return [cfg.G.sea.toFixed(2),cfg.G.mt.toFixed(2),cfg.G.np,cfg.G.tmp,cfg.G.wet.toFixed(2),cfg.CRUST_CELLS,cfg.CRUST_CORES,cfg.CRUST_MODE,cfg.CRUST_SHAPE,cfg.G.eqh.toFixed(2),JSON.stringify(cfg.DV),JSON.stringify(cfg.CHG)].join('|')}
  
  
  

  
  


  
  
  


  

  function recordRustMetric(name,ms,detail){
    var r=window.__hpRustMetrics||(window.__hpRustMetrics={calls:{},ms:{},totalMs:0});
    r.calls[name]=(r.calls[name]||0)+1;r.ms[name]=(r.ms[name]||0)+ms;if(!detail)r.totalMs+=ms;
  }
  

  // ---------- noise ----------
  
  
  
  
  // Split the same six-octave FBM without allocating temporary coordinate/result arrays.
  // Callers pass reusable two-number scratch buffers; the total remains bit-identical to fbm().
  
  

  // ---------- icosphere ----------
  
  
  // arbitrary frequency F: tiles = 10*F*F+2 (not limited to powers of two)
  function ico2(F,flatFaces){var x=window.__hpX;x.hp_ico(F);
    var P=new Float64Array(x.memory.buffer,x.verts(),x.vlen()),Q=new Uint32Array(x.memory.buffer,x.faces(),x.flen()),v=[],f=[],i;
    v=window.__hpOwn3(P,P.length/3);
    if(flatFaces)return {v:v,faces:new Uint32Array(Q),faceCount:Q.length/3};
    for(i=0;i<Q.length;i+=3)f.push([Q[i],Q[i+1],Q[i+2]]);return {v:v,f:f}}

  // ---------- terrain colour ----------
  function hex(h){return [(h>>16&255)/255,(h>>8&255)/255,(h&255)/255]}
  var C={deep:hex(0x1b4a78),shallow:hex(0x2f80a8),sand:hex(0xd9c68c),grass:hex( __C[11]),forest:hex(0x3a7a43),rock:hex(0x8b8678),snow:hex(0xf1f4f6),ice:hex( __C[12]),pent:hex( __C[13])};
  var WORLD_SEQ=0;   // 월드 데이터(sea, depthK, plates)는 전역이 아니라 T.world 에 있다
  function mulberry(a){return function(){a|=0;a=a+0x6D2B79F5|0;var t=Math.imul(a^a>>>15,1|a);t=t+Math.imul(t^t>>>7,61|t)^t;return((t^t>>>14)>>>0)/4294967296}}
  
  // THREE.Color().setHSL 과 같은 계산 (색 계산이 THREE 에 의존하지 않게)
  function hslRgb(h,s,l){h=((h%1)+1)%1;s=Math.max(0,Math.min(1,s));l=Math.max(0,Math.min(1,l));if(s===0)return [l,l,l];
    var p=l<=.5?l*(1+s):l+s-l*s,q=2*l-p;function f(t){if(t<0)t+=1;if(t>1)t-=1;return t<1/6?q+(p-q)*6*t:t<1/2?p:t<2/3?q+(p-q)*6*(2/3-t):q}
    return [f(h+1/3),f(h),f(h-1/3)]}
  function plateCol(q){return hslRgb((q*.618)%1,.55,.55)}
  
  var KN=['심해','얕은 바다','평지','구릉','산악','고산 설봉'];
  var HS=[[0, __C[19]],[ __C[20], __C[21]],[ __C[22],0x2aa6c4],[ __C[23],0x3cb878],[ __C[24], __C[25]],[ __C[26], __C[27]],[1,0xffffff]].map(function(s){return [s[0],hex(s[1])]});
  function rampRun(vals,stops,smooth){var S=[],n=vals.length;stops.forEach(function(q){S.push(q[0],q[1][0],q[1][1],q[1][2])});
    return rustF64('hp_ramp',[vals,S],3*n,function(f,p,o){f(p[0],n,p[1],stops.length,smooth?1:0,o)})}
  function rampOne(x,stops,smooth){var r=rampRun([x],stops,smooth);return [r[0],r[1],r[2]]}
  // 타일 색: 한 번의 그리기에 필요한 값을 모아 Rust에 한 번만 보냄
  function rampTile(T,key,i,val,stops,smooth){var C=T.rampC;if(!C){C=T.rampC={};Promise.resolve().then(function(){T.rampC=null})}
    var r=C[key];if(!r){var n=T.vv.length,a=new Float64Array(n),k;for(k=0;k<n;k++)a[k]=val(k);r=C[key]=window.__hpOwn(rampRun(a,stops,smooth))}
    return [r[3*i],r[3*i+1],r[3*i+2]]}
  
  function stressStops(neg){var R=neg?[0x24323d,0x46307a,0x8e3fc4,0xe56be0,0xffe0fb]:[0x24323d,0x6b4a24,0xc9701c,0xffc21f,0xfffbd0];return [0,.12,.38,.68,1].map(function(x,k){return [x,hex(R[k])]})}
  function stressTile(T,i){var neg=T.st[i]<0;return rampTile(T,neg?'sn':'sp',i,function(k){return Math.min(1,Math.abs(T.st[k])/.7)},stressStops(neg),false)}
   var P={des:hex(0xdcc58b),dsh:hex(0xd9a063),dsc:hex(0xcfc3a0),sav:hex(0xbcb766),stc:hex(0xb4b88a),gra:hex(0x7fb65c),gtr:hex( __C[28]),frs:hex(0x3f8b4b),jun:hex(0x23783f),hil:hex(0x9c9467),tun:hex(0xa7b49c),tai:hex(0x4d7c62),rock:hex(0x8d867a),snow:hex(0xf3f6f8),ice:hex( __C[29]),sh:hex(0x52c2c6),md:hex(0x2b82b6),dp:hex(0x0a2a58),lake:hex(0x275f80)};
  function mx(a,b,t){return [a[0]+(b[0]-a[0])*t,a[1]+(b[1]-a[1])*t,a[2]+(b[2]-a[2])*t]}
  function ss(a,b,x){var t=Math.max(0,Math.min(1,(x-a)/(b-a)));return t*t*(3-2*t)}
  // biome colour: water by depth, land by temperature (latitude + altitude) and moisture, rock/snow by altitude
