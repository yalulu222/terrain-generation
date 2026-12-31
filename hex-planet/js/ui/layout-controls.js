/* 지도 크게/작게 및 UI 숨기기 */
(function(){
var mb=document.getElementById('mapbox'),b=document.createElement('button');b.id='mapsize';b.textContent='크게';mb.appendChild(b);
b.onclick=function(e){e.stopPropagation();var big=mb.classList.toggle('big');b.textContent=big?'작게':'크게';var m=document.getElementById('map');m.click();m.click()};
var u=document.createElement('button');u.id='uihide';u.textContent='⛶';u.setAttribute('aria-label','UI 숨기기');document.body.appendChild(u);
u.onclick=function(){var h=document.body.classList.toggle('uihide');u.textContent=h?'☰':'⛶';window.dispatchEvent(new Event('resize'))};
})();

/* 분류 탭 */
(function(){var G=[['1 판',['plate','plateType','stress','crust','belt']],['2 고도',['heat']],['3 바람·해류',['wind','cur']],['4 기온',['temp','env_Tc','env_Tw','env_A']],['5 강수',['wet','rain','env_s','env_dry']],['6 물·토양',['env_tx','env_q','env_gs','env_wl','env_fl','env_mi','env_ai','env_res']],['7 식생·산불',['env_fuel','env_fire','env_burn','env_cover']],['8 결과',['bio','terr']]],
$=function(x){return document.getElementById(x)},first=$('plate');if(!first)return;var chips=first.parentNode,row=chips.parentNode,nr=document.createElement('div'),box=document.createElement('div'),cur=-1,bs=[];
nr.className='row';nr.innerHTML='<span class="lb">분류</span>';box.className='chips';nr.appendChild(box);row.parentNode.insertBefore(nr,row);row.querySelector('.lb').textContent='보기';
function show(n){cur=n;G.forEach(function(g,k){bs[k].classList.toggle('on',k===n);g[1].forEach(function(id){var e=$(id);if(e)e.style.display=k===n?'':'none'})});row.style.display=G[n][1].length>1?'':'none'}
G.forEach(function(g,k){var b=document.createElement('button');b.type='button';b.textContent=g[0];b.onclick=function(){show(k);var on=g[1].some(function(id){return $(id)&&$(id).classList.contains('on')});if(!on&&$(g[1][0]))$(g[1][0]).click()};box.appendChild(b);bs.push(b)});
function sync(){if(cur>=0&&G[cur][1].some(function(id){return $(id)&&$(id).classList.contains('on')}))return;G.forEach(function(g,k){if(k!==cur&&g[1].some(function(id){return $(id)&&$(id).classList.contains('on')}))show(k)})}
G.forEach(function(g){g[1].forEach(function(id){var e=$(id);if(e)chips.appendChild(e)})});show(7);sync();var O={subtree:true,childList:true,attributes:true,attributeFilter:['class']},mo=new MutationObserver(function(m){
if(m.some(function(r){return r.type==='childList'})){mo.disconnect();G.forEach(function(g){g[1].forEach(function(id){var e=$(id);if(e)chips.appendChild(e)})});show(cur);mo.observe(chips,O)}sync()});mo.observe(chips,O)})();

/* 개발 버튼 행 정리 */
(function(){
var sh=document.getElementById('sheet');if(!sh)return;
var d=[].filter.call(document.body.children,function(e){return e.tagName==='BUTTON'&&e.textContent==='기후·생태 진단'})[0],w=document.getElementById('hpsw');
var r=document.createElement('div'),c=document.createElement('div');r.className='row';r.id='devrow';c.className='chips';r.appendChild(c);
[w,d].forEach(function(b){if(b){b.removeAttribute('style');c.appendChild(b)}});
sh.insertBefore(r,sh.firstChild);
})();

/* 초기 뷰 설정 */
addEventListener('load',function(){setTimeout(function(){var t=document.getElementById('terr');if(!t)return;t.click();[].forEach.call(document.querySelectorAll('#bar button'),function(b){if(b.textContent==='8 결과')b.click()})},300)})
