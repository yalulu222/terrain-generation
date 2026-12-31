(function(){
var sheet=document.getElementById('sheet');if(!sheet)return;
var el=function(t,p,txt,css){var e=document.createElement(t);if(txt)e.textContent=txt;if(css)e.style.cssText=css;if(p)p.appendChild(e);return e};
var G_=function(k){return document.getElementById(k==='lv'?'lv':'g_'+k)};
var OPT=[['lv','맵 크기 (단계)','타일 수 = 10×단계²+2',16,192],['sea','바다 비율 (%)','물이 차지하는 비율',60,80],['tmp','기온 (℃)','전체 기온 가감',-8,8],['wet','강수량 (%)','전체 비의 양',50,180],['crustCores','대륙 수 기준','지각 핵 개수',1,10],['crustMode','대륙 구성','0 초대륙 · 1 보통 · 2 작은 대륙',0,2],['crustShape','대륙 모양 복잡도 (%)','낮으면 둥글고 높으면 들쭉날쭉',0,100],['mt','산지 강도 (%)','산의 높이',60,150],['np','초기 판 수','지각판 개수',5,25],['crustCells','지각 셀 수','대륙을 만드는 조각 수',30,400],['eqh','적도 습도 (%)','적도 바다 증발량',40,100]];
OPT.forEach(function(o){var x=G_(o[0]);if(x)x.closest('.row').classList.add('devhide')});
var row=el('div',sheet);row.className='row adv';var chips=el('div',row);chips.className='chips';var open=el('button',chips,'고급 설정');
var pane=el('div',document.body,'','display:none;position:fixed;inset:0;z-index:999;background:#10151f;color:#e8edf5;flex-direction:column;padding:env(safe-area-inset-top) 0 env(safe-area-inset-bottom)');
var bar=el('div',pane,'','display:flex;gap:6px;padding:8px 10px;align-items:center');el('b',bar,'고급 설정','flex:1;font-size:13px');
var body=el('div',pane,'','overflow:auto;flex:1;padding:0 10px 20px');
var BS='font-size:11px;padding:5px 9px;border-radius:6px;border:1px solid #445;background:#1c2636;color:inherit';
function save(){try{localStorage.setItem('hp_dv',JSON.stringify(DV))}catch(e){console.warn('[hp L4284]',e)}G_('np').dispatchEvent(new Event('change'))}
function line(name,desc,val,min,max,step,set){var w=el('label',body,'','display:flex;gap:8px;align-items:center;padding:5px 0;border-bottom:1px solid #263042');
  var t=el('div',w,'','flex:1');el('div',t,name,'font-size:11.5px');el('div',t,desc,'font-size:9.5px;opacity:.6');
  var n=el('input',w,'','width:64px;font-size:11.5px;padding:3px;text-align:right;background:#1c2636;color:inherit;border:1px solid #445;border-radius:5px');
  n.type='number';n.min=min;n.max=max;n.step=step;n.value=val;n.onchange=function(){var v=+n.value;if(n.value===''||!isFinite(v))v=val;v=Math.max(min,Math.min(max,v));n.value=val=v;set(v)}}
function head(t){el('div',body,t,'margin-top:12px;font-size:12px;font-weight:700;color:#8fc0ff')}
function draw(){body.textContent='';var mode=+G_('crustMode').value,g='';
  head('기본에서 옮긴 항목');
  OPT.forEach(function(o){line(o[1],o[2],+G_(o[0]).value,o[3],o[4],1,function(v){var x=G_(o[0]);x.value=v;x.dispatchEvent(new Event('input'));x.dispatchEvent(new Event('change'));if(o[0]==='crustMode')draw()})});
  DVS.forEach(function(d){var mm=d[1].match(/^m(\d)_/);if(mm&&+mm[1]!==mode)return;if(d[0]!==g){g=d[0];head(g)}
    line(d[2],d[3]+' · 기본 '+d[7],DV[d[1]],d[4],d[5],d[6],function(v){var o={};o[d[1]]=v;dvSet(o);save()})});
  head('코드 상수 전체 ('+Object.keys(__M).length+'개)');var by={};__M.forEach(function(m,i){(by[m[0]]=by[m[0]]||[]).push(i)});
  Object.keys(by).forEach(function(fn){var dt=el('details',body,'','padding:4px 0');el('summary',dt,fn+' ('+by[fn].length+')','font-size:11.5px');var done=false;
    dt.ontoggle=function(){if(done||!dt.open)return;done=true;var keep=body;body=dt;by[fn].forEach(function(i){line('#'+i+' · '+__M[i][2]+'행',__M[i][1],__C[i],-1e9,1e9,'any',function(v){__C[i]=v;window.__hpSyncC();if(v===__C0[i])delete CHG[i];else CHG[i]=v;try{localStorage.setItem('hp_c',JSON.stringify(CHG))}catch(e){console.warn('[hp L4297]',e)}save()})});body=keep}})}
function show(on){pane.style.display=on?'flex':'none';if(on){draw();body.scrollTop=0;if(document.getElementById('genb').classList.contains('on')){g2.textContent='생성 ●';g2.style.background='#e8edf5';g2.style.color='#10151f'}}}
el('button',bar,'기본값',BS).onclick=function(){dvSet({},true);__C0.forEach(function(v,i){__C[i]=v});window.__hpSyncC();for(var ck in CHG)delete CHG[ck];localStorage.removeItem('hp_c');var d={lv:96,sea:70,tmp:0,wet:100,crustCores:2,crustMode:1,crustShape:50,mt:100,np:12,crustCells:180,eqh:50};for(var k in d){G_(k).value=d[k];G_(k).dispatchEvent(new Event('input'));G_(k).dispatchEvent(new Event('change'))}save();draw()};
var cp=el('button',bar,'옵션 복사',BS);cp.onclick=function(){
  var o={seed:seed_(),level:+document.getElementById('lv').value};OPT.map(function(q){return q[0]}).filter(function(k){return k!=='lv'}).forEach(function(k){o[k]=+G_(k).value});for(var k in DV)o[k]=DV[k];o.code=CHG;
  var t=JSON.stringify(o),done=function(){cp.textContent='복사됨';setTimeout(function(){cp.textContent='옵션 복사'},1500)},fb=function(){prompt('길게 눌러 복사하세요',t)};
  if(navigator.clipboard&&navigator.clipboard.writeText)navigator.clipboard.writeText(t).then(done,fb);else fb()};
function seed_(){var x=document.getElementById('seednum'),m=x&&x.textContent.match(/\d+/);return m?+m[0]:null}
var g2=el('button',bar,'생성',BS);g2.id='genb2';g2.onclick=function(){if(document.activeElement)document.activeElement.blur();show(false);document.getElementById('genb').click()};
el('button',bar,'닫기',BS).onclick=function(){show(false)};
open.onclick=function(){show(true)};
})();
