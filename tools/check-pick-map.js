// 타일 고르기·선택 메시·지도 픽셀을 tools/pick-map-baseline.json 과 비교. 사용법: node tools/check-pick-map.js [--update]
const path=require('path'),fs=require('fs'),crypto=require('crypto'),base=path.join(__dirname,'pick-map-baseline.json');
process.env.HP_HASH=process.env.HP_HASH||'#s=1&l=48';
const update=process.argv.includes('--update');
process.argv=[process.argv[0],path.join(__dirname,'gen-node.js'),path.join(__dirname,'..')];
const c=require('./gen-node.js');process.removeAllListeners('exit');
const run=`(function(){
  var picks=[],mesh=[],maps=[],k,rel;
  function rays(){var out=[];for(k=0;k<600;k++){var y=1-2*(k+.5)/600,r=Math.sqrt(1-y*y),a=k*2.399963,p=new THREE.Vector3(Math.cos(a)*r,y,Math.sin(a)*r);
    var o=p.clone().multiplyScalar(2.5),t=new THREE.Vector3((k%7-3)*.05,(k%5-2)*.05,(k%3-1)*.05);var d=t.sub(o).normalize();var rc=new THREE.Raycaster();rc.ray.origin.copy(o);rc.ray.direction.copy(d);out.push(rc.ray)}return out}
  globe.rotation.set(.3,1.1,0);
  rays().forEach(function(ry){picks.push(rayTile(ry))});
  picks.slice(0,80).forEach(function(i){if(i<0)return;selMesh(i).children.forEach(function(o){mesh.push(Array.from(o.geometry.attributes.position.array))})});
  var make=document.createElement;
  document.createElement=function(t){if(t!=='canvas')return make.call(document,t);var cv={width:0,height:0,getContext:function(){return{createImageData:function(w,h){return{data:new Uint8ClampedArray(4*w*h)}},putImageData:function(img){maps.push(img.data.slice())}}}};return cv};
  mapImage(1,256);mW=300;mH=150;mapImage(1);
  document.createElement=make;
  return {picks:JSON.stringify(picks),mesh:JSON.stringify(mesh),map0:maps[0],map1:maps[1]}})()`;
setTimeout(()=>{
  const R=c.__ev(run),got={};for(const k in R)got[k]=crypto.createHash('sha256').update(R[k]).digest('hex').slice(0,16);
  if(update){fs.writeFileSync(base,JSON.stringify(got,null,1)+'\n');console.log('저장',JSON.stringify(got));process.exit(0)}
  const want=JSON.parse(fs.readFileSync(base,'utf8')),bad=Object.keys(want).filter(k=>want[k]!==got[k]);
  console.log(bad.length?'FAIL '+bad.join(' '):'PASS pick-map');process.exit(bad.length?1:0)},500);
