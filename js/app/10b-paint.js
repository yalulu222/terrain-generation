  // 단계색 화면: 눈금은 한 번 넘기고, 타일마다 [값, 눈금번호, 회청색, 남색] 만 만든다
  function rampView(T){
    if(!(viewWet||viewRain||!(viewCur||viewWind||viewBio)&&(viewStress||viewTemp||viewHeat)))return null;
    function load(a,b,smooth){var S=new Float64Array(window.__hpE.memory.buffer,window.__hpE.ramp_stops(),163),k=3;S[0]=a.length;S[1]=b?b.length:0;S[2]=smooth?1:0;
      a.concat(b||[]).forEach(function(q){S[k++]=q[0];S[k++]=q[1][0];S[k++]=q[1][1];S[k++]=q[1][2]})}
    function code(c){return Math.round(c[0]*255)*65536+Math.round(c[1]*255)*256+Math.round(c[2]*255)}
    var F,lake=[code(P.lake),2,0,0];
    if(viewWet){load(HUMS,null,true);F=humField(T);return function(i){return T.lk[i]?lake:[Math.max(0,Math.min(1.25,F[i])),0,0,T.kind[i]<2?.4:0]}}
    if(viewRain){load(RAINS,null,true);F=rainField(T);return function(i){var sea=T.kind[i]<2;return T.lk[i]?lake:[Math.max(0,Math.min(4500,F[i])),0,sea?.25:0,sea?.62:0]}}
    if(viewStress){load(stressStops(false),stressStops(true),false);return function(i){return T.vo&&T.vo[i]?[T.vs&&T.vs[i]===2?0xff9a3c:0xff2d1a,2,0,0]:[Math.min(1,Math.abs(T.st[i])/.7),T.st[i]<0?1:0,0,0]}}
    if(viewTemp){load(TMPS,null,true);return function(i){return [tempOf(T,i,T.vv[i]),0,0,tempSea(T,i)?.1:0]}}
    load(HS,null,false);return function(i){return [Math.max(0,Math.min(1,T.ht[i])),0,0,0]}
  }
  // 화면 쪽: 받은 색 배열을 GPU 버퍼에 반영만 한다 (위치·인덱스·법선은 건드리지 않음)
  function recolor(key){paintLater();var g=globe.children[0].geometry.attributes.color,a=g.array;
    a.set(planetService.getLayer(key).colors);g.needsUpdate=true;
    if(window.__rsGeo){window.__rsGeo.c.set(a);window.__rsColorChanged=true}
    }
  // planet 쪽: 현재 화면 상태의 정점 색을 새 배열(WASM 메모리와 무관)로 만든다
  function computeLayer(key){var rs=LAST.ringStart,T=LAST.T,v=LAST.v,vf=LAST.vf,i,j,o,c;
    // 타일 색만 저장(꼭짓점 색은 여기서 다시 만듦). 새로 빌드하면 LAST 와 함께 버려짐
    if(!key)LAST.colorCache=null;var cache=LAST.colorCache||(LAST.colorCache={}),id=key&&key+'|'+window.__env+'|'+showPent,hit=id&&cache[id];
    var E=window.__hpE,n=v.length,pent=showPent,mode=hit||viewCrust&&!viewBelt?0:viewBelt?1:pent?0:viewPlate?2:viewPlateType?3:0,rv=!hit&&mode===0&&!viewCrust&&!pent?rampView(T):null,w;
    if(rv)mode=4;w=mode===0?3:mode===1?2:mode===4?4:1;
    var p=E.paint_in(n,w),r=E.paint_rs(n),P=new Float32Array(E.memory.buffer,p,n*w),R=new Uint32Array(E.memory.buffer,r,n+1);R.set(rs.subarray?rs.subarray(0,n+1):rs.slice(0,n+1));
    // 기본 지형 화면: Rust 가 만든 타일 색 배열을 통째로 넘긴다 (타일마다 배열을 만들지 않음)
    var plain=!hit&&mode===0&&!pent&&!(viewBelt||viewCrust||viewPlate||viewPlateType||viewWet||viewRain||viewCur||viewWind||viewBio||viewStress||viewTemp||viewHeat);
    if(plain){tileCol(T,0);P.set(T.tcol.subarray?T.tcol.subarray(0,3*n):T.tcol.slice(0,3*n))}
    else for(i=0;i<n;i++){
      if(mode===1){P[2*i]=T.ob?T.ob[i]:0;P[2*i+1]=T.kind[i]}else if(mode===2)P[i]=T.pl[i];else if(mode===3)P[i]=WORLD.pa[T.pl[i]].c?1:0;
      else if(mode===4)P.set(rv(i),4*i);
      else if(!hit){c=colOf(T,i,v[i],vf[i]);P[3*i]=c[0];P[3*i+1]=c[1];P[3*i+2]=c[2]}}
    // colOf 가 WASM 메모리를 쓸 수 있으므로 결과는 paint 뒤에 새로 읽는다
    var at=E.paint(mode,n),a=new Uint8Array(E.memory.buffer,at,3*(n+rs[n])).slice();
    if(hit)a.set(hit);
    if(hit)for(i=0;i<n;i++)for(j=rs[i];j<rs[i+1];j++){o=(n+j)*3;a[o]=a[i*3];a[o+1]=a[i*3+1];a[o+2]=a[i*3+2]}
    if(id&&!hit)cache[id]=a.slice(0,v.length*3);
    if(txOn()||smoothView())smoothRing(a,v.length,rs,LAST.tp,LAST.f,T,txOn());
    return a}
