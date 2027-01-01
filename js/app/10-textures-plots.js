  // ---------- terrain painting: seamless, non-repeating textures synthesized with EmbarkStudios/texture-synthesis, blended per vertex and multiplied onto the biome colour ----------
  var WNF='float wtH(vec3 p){return fract(sin(dot(p,vec3(127.1,311.7,74.7)))*43758.5453);}float wtN(vec3 p){vec3 i=floor(p),f=fract(p);f=f*f*(3.-2.*f);return mix(mix(mix(wtH(i),wtH(i+vec3(1.,0.,0.)),f.x),mix(wtH(i+vec3(0.,1.,0.)),wtH(i+vec3(1.,1.,0.)),f.x),f.y),mix(mix(wtH(i+vec3(0.,0.,1.)),wtH(i+vec3(1.,0.,1.)),f.x),mix(wtH(i+vec3(0.,1.,1.)),wtH(i+vec3(1.,1.,1.)),f.x),f.y),f.z);}';
  var TXU={uOn:{value:1},uS:{value:11},uA:{value:1}},TXI=false,TXB=[1,2,3,4,4,4,5,2,4,2,6,5,8,8,7,7],   // biome -> texture: 1 snow 2 tundra/gravel 3 rock 4 forest 5 grass 6 sand 7 wetland 8 rainforest
      TXF="#ifdef USE_COLOR\n{vec3 txN=normalize(vTp);vec3 txW=pow(abs(txN),vec3(4.));txW/=txW.x+txW.y+txW.z;\nvec3 txP=txN*uS,txQ=TXR*(txN*uS*.41)+vec3(3.7,1.3,8.1);\nvec2 ua=txP.yz,ub=txP.zx,uc=txP.xy,a1=dFdx(ua),a2=dFdy(ua),b1=dFdx(ub),b2=dFdy(ub),c1=dFdx(uc),c2=dFdy(uc);\nvec2 va=txQ.yz,vb=txQ.zx,vc=txQ.xy,d1=dFdx(va),d2=dFdy(va),e1=dFdx(vb),e2=dFdy(vb),g1=dFdx(vc),g2=dFdy(vc);\nfloat txS=vWa.x+vWa.y+vWa.z+vWa.w+vWb.x+vWb.y+vWb.z+vWb.w;\nif(uOn>.5&&txS>.05){vec3 acc=vec3(0.);\n#define TXS(S) (textureGrad(S,ua,a1,a2).rgb*txW.x+textureGrad(S,ub,b1,b2).rgb*txW.y+textureGrad(S,uc,c1,c2).rgb*txW.z)\n#define TXQ(S) (textureGrad(S,va,d1,d2).rgb*txW.x+textureGrad(S,vb,e1,e2).rgb*txW.y+textureGrad(S,vc,g1,g2).rgb*txW.z)\n#define TXC(W,S) if(W>.03){acc+=W*((TXS(S)*2.-1.)*.7+(TXQ(S)*2.-1.)*.5);}\nTXC(vWa.x,uT0)\nTXC(vWa.y,uT1)\nTXC(vWa.z,uT2)\nTXC(vWa.w,uT3)\nTXC(vWb.x,uT4)\nTXC(vWb.y,uT5)\nTXC(vWb.z,uT6)\nTXC(vWb.w,uT7)\ndiffuseColor.rgb*=mix(vec3(1.),clamp(vec3(1.)+acc/txS,.3,2.),uA*min(1.,txS));}\nif(uOn>.5&&vWl>.02){vec3 wq=txN*uS*9.;diffuseColor.rgb*=mix(1.,.8+.4*(wtN(wq)*.6+wtN(wq*2.3+vec3(7.1))*.4),vWl);}}\n#endif";
  function txOn(){return !(viewBio||viewPlate||viewPlateType||viewCrust||viewBelt||viewHeat||viewTemp||viewStress||viewWet||viewRain||viewWind||viewCur)}
  function smoothView(){return viewTemp||viewWet||viewRain}
  function txDom(T,t){return T.lk[t]?2:(T.kind[t]>=2?1:0)}
  function txClsAll(T,n){var I=new Float64Array(9*n),i,o,d,c,api=window.__hpRust,V=null;
    // 기후 저장소는 한 번만 선택하고, 타일마다 Rust 를 부르지 않고 바로 읽음
    if(T.clm&&api.hp_climate_select(T.clm.hpId))V=new Float64Array(api.memory.buffer,api.hp_climate_ptr(),48*n);
    for(i=0;i<n;i++){o=9*i;I[o]=T.bio?T.bio[i]:-1;I[o+1]=T.lk[i]?1:0;I[o+2]=T.kind[i];I[o+3]=T.dl&&T.dl[i]?1:0;I[o+4]=T.vo&&T.vo[i]?1:0;
      d=T.clm&&Object.getOwnPropertyDescriptor(T.clm,i);if(!d)continue;
      if(d.get&&V){I[o+5]=1;I[o+6]=V[48*i+4];I[o+7]=V[48*i];I[o+8]=V[48*i+13]}else{c=T.clm[i];if(c){I[o+5]=1;I[o+6]=c.Tw;I[o+7]=c.m;I[o+8]=c.rl}}}
    return rustF64('hp_tex_class',[I,__C.slice(1903,1908).concat(TXB)],n,function(f,p,o){f(p[0],p[1],n,o)})}
  // every tile corner takes the mean colour of the like tiles (land / sea / lake) that meet there, so biomes fade into each other instead of changing at the hex edge
  function smoothRing(col,nv,rs,tp,f,T,shore){return window.__hpRing(col,nv,rs,tp,f,function(t){return txDom(T,t)},shore)}
  // same for the lighting: land tiles meeting at a corner share one normal, so the faceted look goes away; water tiles keep a perfectly radial (flat) normal and never borrow the slope of the shore
  function smoothNorm(na,nv,rs,tp,f,T,pos){return window.__hpNorm(na,nv,rs,tp,f,function(t){return T.kind[t]<2||T.lk[t]},pos)}
  // texture weights per vertex (8 classes in two vec4): a tile centre is pure, a corner is the mix of the textured tiles around it
  function txWeights(geo,nt,n,K,rs,order,f){var api=window.__hpRust,m=f.length,c=rs[n],i,mem;
    var pk=api.hp_alloc_u8(n),pr=api.hp_alloc_u32(n+1),po=api.hp_alloc_u32(c),pf=api.hp_alloc_u32(3*m),pa=api.hp_alloc_u8(4*nt),pb=api.hp_alloc_u8(4*nt),pl=api.hp_alloc_u8(nt);
    mem=api.memory.buffer;new Uint8Array(mem,pk,n).set(K);new Uint32Array(mem,pr,n+1).set(rs);new Uint32Array(mem,po,c).set(order);var F=new Uint32Array(mem,pf,3*m);for(i=0;i<m;i++)F.set(f[i],3*i);
    api.hp_tx_weights(pk,pr,po,pf,m,n,nt,pa,pb,pl);mem=api.memory.buffer;
    var A=new Uint8Array(mem,pa,4*nt).slice(),B=new Uint8Array(mem,pb,4*nt).slice(),Lw=new Uint8Array(mem,pl,nt).slice();
    api.hp_free_u8(pk,n);api.hp_free_u32(pr,n+1);api.hp_free_u32(po,c);api.hp_free_u32(pf,3*m);api.hp_free_u8(pa,4*nt);api.hp_free_u8(pb,4*nt);api.hp_free_u8(pl,nt);
    geo.setAttribute('aWa',new THREE.BufferAttribute(A,4,true));geo.setAttribute('aWb',new THREE.BufferAttribute(B,4,true));geo.setAttribute('aWl',new THREE.BufferAttribute(Lw,1,true))}
  function txInit(){if(TXI)return;TXI=true;var g=new THREE.DataTexture(new Uint8Array([128,128,128,255]),1,1,THREE.RGBAFormat);g.needsUpdate=true;
    window.__TXD.forEach(function(u,k){var n='uT'+k;TXU[n]={value:g};var im=new Image();im.onload=function(){var x=new THREE.Texture(im);x.wrapS=x.wrapT=THREE.RepeatWrapping;x.anisotropy=Math.min(8,renderer.capabilities.getMaxAnisotropy());x.needsUpdate=true;TXU[n].value=x;try{wake=performance.now()}catch(e){}};im.src=u})}
  function txMat(){var m=new THREE.MeshLambertMaterial({vertexColors:true});if(!(renderer&&renderer.capabilities.isWebGL2&&window.__TXD&&window.__TXD.length===8))return m;   // WebGL1 keeps the plain colours
    txInit();TXU.uOn.value=txOn()?1:0;TXU.uS.value=level/ __C[1923];   // texture period ~7 tiles whatever the resolution
    m.onBeforeCompile=function(s){for(var k in TXU)s.uniforms[k]=TXU[k];
      s.vertexShader=s.vertexShader.replace('#include <common>','#include <common>\nattribute vec4 aWa,aWb;attribute float aWl;varying float vWl;varying vec4 vWa,vWb;varying vec3 vTp;').replace('#include <begin_vertex>','#include <begin_vertex>\nvWa=aWa;vWb=aWb;vWl=aWl;vTp=position;');
      s.fragmentShader=s.fragmentShader.replace('#include <common>','#include <common>\n'+WNF+'varying float vWl;varying vec4 vWa,vWb;varying vec3 vTp;uniform float uOn,uS,uA;uniform sampler2D uT0,uT1,uT2,uT3,uT4,uT5,uT6,uT7;\nconst mat3 TXR=mat3(vec3(0.81063,0.51453,-0.27955),vec3(-0.45636,0.85425,0.24897),vec3(0.36691,-0.07425,0.92729));').replace('#include <color_fragment>','#include <color_fragment>\n'+TXF)};
    return m}
  function colOf(T,i,p,fs){return viewBelt?(T.ob&&T.ob[i]>.008?mx(hex(0xffe08a),hex(0xd9381e),Math.min(1,T.ob[i]/.09)):hex(T.kind[i]<2?0x1f3f57:0x77776f)):viewCrust?(T.cs&&T.cs[i]?hex(0xffe28a):(T.cc&&T.cc[i]>=0?crustCellColor(T.pl[i],T.cc[i]):hex(0x245b83))):(showPent&&fs.length===5)?C.pent:(viewPlate?plateCol(T.pl[i]):viewPlateType?(WORLD.pa[T.pl[i]].c?hex(0xd6a84b):hex(0x287fb8)):viewWet?humCol(T,i):viewRain?rainMapCol(T,i):viewCur?curBase(T,i):viewWind?windBase(T,i):viewBio?(window.__env?envCol(T,i,p):eco(T,i,bioCol(T,i,p))):viewStress?(T.vo&&T.vo[i]?hex(T.vs&&T.vs[i]===2?0xff9a3c:0xff2d1a):stressTile(T,i)):viewTemp?tempCol(T,i,p):viewHeat?rampTile(T,'ht',i,function(k){return Math.max(0,Math.min(1,T.ht[k]))},HS,false):tileCol(T,i,p));}

  // ---------- density plots: smoothed histogram (Gaussian kernel on 160 bins) of the value an overlay shows, land and sea as separate curves (each integrates to 1) ----------
  function kdeVals(T,pred,fn){var a=[],i,n=T.vv.length,x;for(i=0;i<n;i++)if(pred(i)){x=fn(i);if(isFinite(x))a.push(x)}return a}
  function kdeFmt(x){var a=Math.abs(x);return a>=1000?Math.round(x).toLocaleString('ko-KR'):a>=100?Math.round(x)+'':a>=10?x.toFixed(1):x.toFixed(2)}
  function kdePlot(key,title,unit,sets,o){var T=LAST&&LAST.T;if(!T||!T.vv)return '';T.kd=T.kd||{};var ck=key+'|'+G.wet+'|'+G.tmp;if(T.kd[ck])return T.kd[ck];o=o||{};
    var f=o.f||function(x){return x},fi=o.fi||function(x){return x},B=160,W=300,H=64,all=[],lo,hi,i,j;
    sets=sets.map(function(s){var v=s.v(T),t=v.map(f);t.forEach(function(x){all.push(x)});return {n:s.n,c:s.c,v:v,t:t}}).filter(function(s){return s.v.length});
    if(!all.length)return '';all.sort(function(a,b){return a-b});
    lo=o.lo!=null?f(o.lo):all[Math.floor(all.length* __C[1924])];hi=o.hi!=null?f(o.hi):all[Math.max(0,Math.ceil(all.length* __C[1925])-1)];if(hi<=lo)hi=lo+1;
    var bw=(hi-lo)/B,sg= __C[1926],ym=0;
    sets.forEach(function(s){var n=s.v.length,r=rustF64('hp_kde',[s.t,s.v],162,function(f,p,o){f(p[0],p[1],n,lo,bw,sg,o)});
      s.d=r.subarray(0,B);for(i=0;i<B;i++)if(s.d[i]>ym)ym=s.d[i];s.med=r[160];s.mean=r[161]});
    var X=function(t){return 4+(t-lo)/(hi-lo)*(W-8)},g='<svg viewBox="0 0 '+W+' '+(H+14)+'" width="100%" style="max-width:330px;display:block;margin-top:3px">';
    (o.mark||[]).forEach(function(m){var x=X(f(m[0]));if(x>4&&x<W-4)g+='<line x1="'+x+'" x2="'+x+'" y1="2" y2="'+H+'" stroke="#999" stroke-width=".6"/><text x="'+(x+2)+'" y="9" font-size="8" fill="#aaa">'+m[1]+'</text>'});
    sets.forEach(function(s){var p='M4 '+H,x;for(i=0;i<B;i++)p+=' L'+X(lo+(i+ __C[1927])*bw).toFixed(1)+' '+(H-s.d[i]/ym*(H-6)).toFixed(1);p+=' L'+(W-4)+' '+H+' Z';
      g+='<path d="'+p+'" fill="'+s.c+'" fill-opacity=".22" stroke="'+s.c+'" stroke-width="1.2"/>';x=X(f(s.med));g+='<line x1="'+x+'" x2="'+x+'" y1="4" y2="'+H+'" stroke="'+s.c+'" stroke-dasharray="2 2"/>'});
    g+='<line x1="4" x2="'+(W-4)+'" y1="'+H+'" y2="'+H+'" stroke="#888" stroke-width=".6"/>';
    for(i=0;i<=4;i++)g+='<text x="'+X(lo+(hi-lo)*i/4)+'" y="'+(H+11)+'" font-size="9" fill="#bbb" text-anchor="'+(i===0?'start':i===4?'end':'middle')+'">'+kdeFmt(fi(lo+(hi-lo)*i/4))+'</text>';
    g+='</svg>';
    return '<div style="font-size:11px;margin-top:6px"><b>📈 '+title+'</b> ('+unit+') · 점선 = 중앙값'+g+sets.map(function(s){return '<span style="color:'+s.c+'">■ '+s.n+'</span> 중앙 '+kdeFmt(s.med)+' · 평균 '+kdeFmt(s.mean)}).join(' &nbsp; ')+'</div>'}
  var KL='#7fd36b',KS='#4aa8ff';
  function kL(T){return function(i){return T.kind[i]>1&&!T.lk[i]}}
  function kS(T){return function(i){return T.kind[i]<2&&!T.lk[i]}}
  function kLS(name,fn){return [{n:'육지',c:KL,v:function(T){return kdeVals(T,kL(T),fn(T))}},{n:'바다',c:KS,v:function(T){return kdeVals(T,kS(T),fn(T))}}]}
  function KD(fn){try{return fn()}catch(e){return ''}}
  function denHeat(){return kdePlot('hh','행성 높이 (육지·바다)','상대 높이 0~1',kLS('',function(T){return function(i){return T.ht[i]}}),{mark:[[sea,'해수면']]})
    +kdePlot('hm','육지 해발고도','m',[{n:'육지',c:KL,v:function(T){return kdeVals(T,kL(T),function(i){return elevM(T,T.ht[i])})}}],{lo:0,mark:[[200,'구릉'],[700,'고지'],[2000,'산악'],[4500,'설봉']]})}
  // v29: five land classes by elevation (m), measured per crust cell
  var LC5=[['평야',200,'#8fbf6a'],['구릉',700,'#c9c36a'],['고지',2000,'#c9955a'],['산악',4500,'#9a8578'],['고산 설봉', __C[1928],'#eef3f7']];
  function lc5(T,i){var m=elevM(T,T.ht[i]),k=0;while(m>=LC5[k][1])k++;return k}
  function landDist(T){var n=T.vv.length,I=new Float64Array(3*n),i,ids=0;
    for(i=0;i<n;i++){var land=!(T.kind[i]<2||T.lk[i]),id=T.ln?T.ln[i]:-1;if(id+1>ids)ids=id+1;I.set([land?elevM(T,T.ht[i]):0,land?1:0,id],3*i)}
    var C=rustF64('hp_land_dist',[I,LC5.map(function(q){return q[1]})],5*(ids+1),function(f,p,o){f(p[0],n,p[1],ids,o)}),all={n:0,c:[0,0,0,0,0]},lands=[];
    for(var q=0;q<=ids;q++){var id2=q<ids?q:-1,c=Array.from(C.subarray(5*(id2+1),5*(id2+1)+5)),sum=c.reduce(function(a,b){return a+b},0);
      all.n+=sum;c.forEach(function(x,k){all.c[k]+=x});
      if(sum>=300)lands.push({id:id2,name:T.linfo&&T.linfo[id2]?T.linfo[id2].name:'작은 섬',n:sum,c:c})}
    return {all:all,lands:lands.sort(function(a,b){return b.n-a.n})}}
  function denLand(){var T=LAST&&LAST.T;if(!T||!T.vv)return '';var D=window.__hpLD=landDist(T);
    function row(name,r){return '<tr><td style="text-align:left">'+name+'</td><td>'+r.n+'</td>'+r.c.map(function(c){return '<td>'+(r.n?Math.round(c*100/r.n):0)+'</td>'}).join('')+'</tr>'}
    return '<div style="font-size:11px;margin-top:6px;max-height:190px;overflow:auto"><b>대륙별 지형 분포 (%)</b><table style="border-collapse:collapse;text-align:right;width:100%"><tr><th>대륙</th><th>타일</th>'+
      LC5.map(function(q){return '<th style="color:'+q[2]+'">'+q[0]+'</th>'}).join('')+'</tr>'+row('전체',D.all)+
      D.lands.map(function(r){return row(r.name,r)}).join('')+'</table>평야 &lt;200m · 구릉 &lt;700m · 고지 &lt;2000m · 산악 &lt;4500m · 설봉 ≥4500m</div>'}
  // Pull each connected continent's height distribution toward a shared target.
  // The remap is monotonic inside a continent, so high/low order (and drainage direction) is kept.
  
  function denStress(){var bar=function(n,c){return '<div style="font-size:11px">'+n+' 약<span style="display:inline-block;width:110px;height:8px;margin:0 4px;background:linear-gradient(90deg,'+c+')"></span>강</div>'};return bar('압축','#24323d,#6b4a24 12%,#c9701c 38%,#ffc21f 68%,#fffbd0')+bar('확장','#24323d,#46307a 12%,#8e3fc4 38%,#e56be0 68%,#ffe0fb')+kdePlot('st','지각 응력 (응력 있는 타일만)','− 확장 · + 압축',kLS('',function(T){return function(i){return Math.abs(T.st[i])>=.01?T.st[i]:NaN}}),{mark:[[0,'0']]})}
  function denWind(){return kdePlot('wd','풍속','상대값',kLS('',function(T){return function(i){var w=T.wd[i];return w?Math.hypot(w[0],w[1],w[2]):NaN}}))}
  function denCur(){return kdePlot('cu','해류 성질','− 한류 · + 난류',[{n:'바다',c:KS,v:function(T){return kdeVals(T,kS(T),function(i){return T.cu[i]})}}],{mark:[[0,'0']]})
    +(LAST.T.sst?kdePlot('ss','해수면 수온','°C',[{n:'바다',c:'#ff9a5a',v:function(T){return kdeVals(T,kS(T),function(i){return T.sst[i]>-50?T.sst[i]:NaN})}}],{mark:[[0,'0°C']]}):'')}
  function denWet(){return kdePlot('hu','대기 수증기','1 = 열대 해상',kLS('',function(T){var h=humField(T);return function(i){return h[i]}}))}
  function denRain(){return kdePlot('rn','연 강수량','mm, √ 눈금',kLS('',function(T){var r=rainField(T);return function(i){return r[i]}}),{lo:0,f:Math.sqrt,fi:function(x){return x*x},mark:[[250,'건조'],[1000,'습윤'],[2500,'다우']]})}
  function denBio(){return kdePlot('bt','육지 연평균 기온','°C',[{n:'육지',c:'#ff9a5a',v:function(T){return kdeVals(T,kL(T),function(i){return climate(T,i,T.vv[i]).t})}}],{mark:[[0,'0°C'],[18,'열대']]})
    +kdePlot('bm','수분충족률 (실제/잠재 증발산)','%',[{n:'육지',c:KL,v:function(T){return kdeVals(T,kL(T),function(i){return climate(T,i,T.vv[i]).mi*100})}}],{lo:0,hi:100,mark:[[42,'숲 한계']]})}
  function setInfo(){
    if(RM)RM.visible=!!(LAST&&LAST.carve)&&!viewBio;if(BRL)BRL.visible=viewBio&&riverVisible();if(AM)AM.visible=showFlow&&riverVisible()&&!viewBio;
    document.getElementById('info').style.display=showInfo?'':'none';if(mapOpen)drawMap();var tx=(viewPlateType?'<span style="color:#d6a84b">■ 대륙판</span> · <span style="color:#55a9df">■ 해양판</span> · 대륙판 '+WORLD.pa.filter(function(p){return p.c}).length+'개 / 해양판 '+WORLD.pa.filter(function(p){return !p.c}).length+'개 · 타일을 누르면 판 번호와 종류를 확인할 수 있어요':(viewCrust?'<span style="color:#ffe28a">■ 지각 핵</span> · 색상별 = 핵에서 확장된 선택 지각 셀 · 파랑 = 해양판':''))+(viewWind?'줄무늬: 바람 흐름 · 주황은 동쪽으로, 하늘색은 서쪽으로 · 밝을수록 강해요':'')+(viewTemp?tempLegend():'')+(viewWet?humLegend():'')+(viewRain?rainLegend():'')+(viewBio&&window.__env?envLegend():viewBio?(function(h){return h?'<details style="pointer-events:auto"'+(window.__f_bl?' open':'')+' ontoggle="window.__f_bl=this.open"><summary style="cursor:pointer">바이옴 비율</summary>'+h+'</details>':''})(LAST.biomeLegendHtml||(LAST.biomeLegendHtml=bioLegend())):'')+(viewCur?'줄무늬: 해류 흐름 · 주황은 난류(극 쪽), 파랑은 한류(적도 쪽) · 밝을수록 강해요':'');tx+=KD(function(){return (function(h){return h?'<details style="pointer-events:auto"'+(window.__f_dn?' open':'')+' ontoggle="window.__f_dn=this.open"><summary style="cursor:pointer">📈 분포 그래프</summary>'+h+'</details>':''})((viewHeat?denLand()+denHeat():'')+(viewStress?denStress():'')+(viewWind?denWind():'')+(viewCur?denCur():'')+(viewWet?denWet():'')+(viewRain?denRain():'')+(viewBio&&!window.__env?(LAST.densityHtml||(LAST.densityHtml=denBio())):''))});info.innerHTML=tx||'<span class="mini">지형 생성 · 맵 #'+seed+' · '+(10*level*level+2).toLocaleString('ko-KR')+'개</span>';}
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
  function recolor(key){paintLater();var g=globe.children[0].geometry.attributes.color,a=g.array,rs=LAST.ringStart,T=LAST.T,v=LAST.v,vf=LAST.vf,i,j,o,c;
    // 타일 색만 저장(꼭짓점 색은 여기서 다시 만듦). 새로 빌드하면 LAST 와 함께 버려짐
    if(!key)LAST.colorCache=null;var cache=LAST.colorCache||(LAST.colorCache={}),id=key&&key+'|'+window.__env+'|'+showPent,hit=id&&cache[id];
    var E=window.__hpE,n=v.length,pent=showPent,mode=hit||viewCrust&&!viewBelt?0:viewBelt?1:pent?0:viewPlate?2:viewPlateType?3:0,rv=!hit&&mode===0&&!viewCrust&&!pent?rampView(T):null,w;
    if(rv)mode=4;w=mode===0?3:mode===1?2:mode===4?4:1;
    var p=E.paint_in(n,w),r=E.paint_rs(n),P=new Float32Array(E.memory.buffer,p,n*w),R=new Uint32Array(E.memory.buffer,r,n+1);R.set(rs.subarray?rs.subarray(0,n+1):rs.slice(0,n+1));
    for(i=0;i<n;i++){
      if(mode===1){P[2*i]=T.ob?T.ob[i]:0;P[2*i+1]=T.kind[i]}else if(mode===2)P[i]=T.pl[i];else if(mode===3)P[i]=WORLD.pa[T.pl[i]].c?1:0;
      else if(mode===4)P.set(rv(i),4*i);
      else if(!hit){c=colOf(T,i,v[i],vf[i]);P[3*i]=c[0];P[3*i+1]=c[1];P[3*i+2]=c[2]}}
    // colOf 가 WASM 메모리를 쓸 수 있으므로 결과는 paint 뒤에 새로 읽는다
    var at=E.paint(mode,n);a.set(new Uint8Array(E.memory.buffer,at,3*(n+rs[n])));
    if(hit)a.set(hit);
    if(hit)for(i=0;i<n;i++)for(j=rs[i];j<rs[i+1];j++){o=(n+j)*3;a[o]=a[i*3];a[o+1]=a[i*3+1];a[o+2]=a[i*3+2]}
    if(id&&!hit)cache[id]=a.slice(0,v.length*3);
    if(txOn()||smoothView())smoothRing(a,v.length,rs,LAST.tp,LAST.f,T,txOn());g.needsUpdate=true;
    if(window.__rsGeo){window.__rsGeo.c.set(a);window.__rsColorChanged=true}
    }
  // rivers / grid / borders fade in after the ripple instead of popping up
  var fadeToken=0;
  function fadeIn(){var token=++fadeToken,ms=[];globe.children.forEach(function(o,k){if(k>0&&o.material){ms.push([o.material,o.material.opacity,o.material.transparent]);o.material.transparent=true;o.material.opacity=0}});
    var t0=performance.now();(function f(){if(token!==fadeToken)return;var u=Math.min(1,(performance.now()-t0)/900);ms.forEach(function(m){m[0].opacity=m[1]*u;if(u>=1)m[0].transparent=m[2]});if(u<1)requestAnimationFrame(f)})()}
  // soft atmosphere rim
  (function(){var am=new THREE.ShaderMaterial({uniforms:{uA:{value:1}},transparent:true,side:THREE.BackSide,blending:THREE.AdditiveBlending,depthWrite:false,
    vertexShader:'varying vec3 n;void main(){n=normalize(normalMatrix*normal);gl_Position=projectionMatrix*modelViewMatrix*vec4(position,1.);}',
    fragmentShader:'uniform float uA;varying vec3 n;void main(){float i=pow(max(0.,.68-dot(n,vec3(0.,0.,1.))),3.)*.3*uA;gl_FragColor=vec4(vec3(.36,.62,1.)*i,i);}'});ATM=am;scene.add(new THREE.Mesh(new THREE.SphereGeometry( __C[1939],48,32),am))})();
  var stars=null;(function(){var n=1600,p=new Float32Array(n*3),c=new Float32Array(n*3),r=mulberry(4242);for(var i=0;i<n;i++){var z=2*r()-1,a=r()*6.2832,q=Math.sqrt(1-z*z),R=16+8*r(),b= __C[1940]+ __C[1941]*Math.pow(r(),3),w=r();
    p[i*3]=q*Math.cos(a)*R;p[i*3+1]=z*R;p[i*3+2]=q*Math.sin(a)*R;c[i*3]=b*( __C[1942]+ __C[1943]*w);c[i*3+1]=b* __C[1944];c[i*3+2]=b*(1- __C[1945]*w)}
    var g=new THREE.BufferGeometry();g.setAttribute('position',new THREE.Float32BufferAttribute(p,3));g.setAttribute('color',new THREE.Float32BufferAttribute(c,3));
    stars=new THREE.Points(g,new THREE.PointsMaterial({size: __C[1946],vertexColors:true,transparent:true,depthWrite:false}));scene.add(stars)})();
  // ---------- generation show: the planet is built in front of the player, stage by stage ----------
  var PIPE=['plate','stress','heat','wind','cur','wet','rain','bio','terr'];
  
  
  // river ribbon shader: aT = distance from the source; everything beyond uP is cut, the front glows
  function riverMat(){return new THREE.ShaderMaterial({side:THREE.DoubleSide,transparent:true,depthWrite:false,polygonOffset:true,polygonOffsetFactor:-3,polygonOffsetUnits:-3,uniforms:{uP:{value: __C[1951]},uC:{value:new THREE.Color(0x28587f)},uS:TXU.uS,uOn:TXU.uOn},
    // lit with the same sun / rim / sky lights as the terrain (radial water normal) plus a sun glint: a river now darkens on the night side and shines in the sun instead of glowing flat
    vertexShader:'attribute float aT,aS;varying float vT,vS;varying vec3 vP,vN,vV;void main(){vT=aT;vS=aS;vP=position;vec4 wp=modelMatrix*vec4(position,1.);vN=mat3(modelMatrix)*position;vV=cameraPosition-wp.xyz;gl_Position=projectionMatrix*viewMatrix*wp;}',
    fragmentShader:WNF+'uniform float uP,uS,uOn;uniform vec3 uC;varying float vT,vS;varying vec3 vP,vN,vV;void main(){if(vT>uP)discard;float e=clamp(abs(vS)+.2*(wtN(normalize(vP)*uS*24.)-.5),0.,1.);float al=1.-smoothstep(.55,1.,e);if(al<.01)discard;vec3 q=mix(vec3(.55,.75,.9),uC,smoothstep(0.,1.2,uP-vT));if(uOn>.5){vec3 wq=normalize(vP)*uS*9.;q*=.8+.4*(wtN(wq)*.6+wtN(wq*2.3+vec3(7.1))*.4);}q=mix(q*.86,q*1.2+vec3(.03,.06,.07),smoothstep(.15,.95,e));vec3 n=normalize(vN),v=normalize(vV),ls=normalize(vec3(3.,2.,4.));float ds=max(dot(n,ls),0.),dr=max(dot(n,normalize(vec3(-3.,-1.,-2.))),0.);vec3 lit=vec3(1.,.941,.847)*1.05*ds+vec3(.561,.714,1.)*.22*dr+mix(vec3(.427,.373,.298),vec3(.839,.902,1.),.5*n.y+.5)*.62;float sp=pow(max(dot(n,normalize(ls+v)),0.),90.)*step(.001,ds)*.3;gl_FragColor=vec4(q*lit+vec3(1.,.96,.88)*sp*(1.-e),al);}'})}
  
