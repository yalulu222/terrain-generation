(function(){var $=function(i){return document.getElementById(i)},bar=$('bar');if(!bar||!$('advb'))return;
var G=[['판',['plate','plateType','stress','crust','belt']],['고도',['heat']],['바람',['wind','cur']],['기온',['temp','env_Tc','env_Tw','env_A']],['강수',['wet','rain','env_s','env_dry']],['토양',['env_tx','env_q','env_gs','env_wl','env_fl','env_mi','env_ai','env_res']],['식생',['env_fuel','env_fire','env_burn','env_cover']],['결과',['terr','bio']]];
var ui=document.createElement('div');ui.id='ui2';var menu=document.createElement('div');menu.id='ui2menu';menu.hidden=true;
function btn(p,id,t,f){var b=document.createElement('button');b.type='button';b.id=id;b.textContent=t;b.onclick=f;p.appendChild(b);return b}
function all(){var r=[];G.forEach(function(g){g[1].forEach(function(i){if($(i)&&!$(i).disabled)r.push([g[0],i])})});return r}
function name(i){return $(i).textContent}
function index(){var L=all();for(var k=0;k<L.length;k++)if($(L[k][1]).classList.contains('on'))return k;return -1}
function sync(){var L=all(),k=index(),t=k<0?'보기 선택 ▴':L[k][0]+' · '+name(L[k][1])+' ▴';if(cur.textContent!==t)cur.textContent=t;set.classList.toggle('on',bar.classList.contains('advon'))}
function sheet(open){if(bar.classList.contains('advon')!==open)$('advb').click()}
function draw(){menu.textContent='';G.forEach(function(g){var ids=g[1].filter($);if(!ids.length)return;var d=document.createElement('div'),h=document.createElement('span'),p=document.createElement('p');h.textContent=g[0];d.appendChild(h);d.appendChild(p);
ids.forEach(function(i){var b=btn(p,'',name(i),function(){$(i).click();menu.hidden=true;sync()});b.disabled=$(i).disabled;if($(i).classList.contains('on'))b.className='on'});menu.appendChild(d)})}
function step(n){var L=all(),k=index();if(!L.length)return;$(L[(Math.max(k,0)+n+L.length)%L.length][1]).click();menu.hidden=true;sync()}
btn(ui,'ui2prev','‹',function(){step(-1)});
var cur=btn(ui,'ui2cur','',function(){sheet(false);if(menu.hidden)draw();menu.hidden=!menu.hidden});
btn(ui,'ui2next','›',function(){step(1)});
btn(ui,'ui2info','ⓘ',function(){menu.hidden=true;$('infoq').click()});
var set=btn(ui,'ui2set','⚙',function(){menu.hidden=true;$('advb').click();sync()});
btn(ui,'ui2full','⛶',function(){menu.hidden=true;sheet(false);$('uihide').click()});
bar.appendChild(menu);bar.appendChild(ui);
new MutationObserver(sync).observe($('opts'),{subtree:true,attributes:true,attributeFilter:['class']});
new MutationObserver(sync).observe(bar,{attributes:true,attributeFilter:['class']});sync()})();
