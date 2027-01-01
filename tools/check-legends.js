// 사용법: node tools/check-legends.js [--update]
// 범례 통계 HTML(바이옴 비율, 물수지 보고, 대륙별 지형 분포)을 tools/legend-baseline.json 과 글자 단위로 비교
const fs=require('fs'),path=require('path');
const root=path.join(__dirname,'..'),base=path.join(__dirname,'legend-baseline.json'),update=process.argv.includes('--update');
process.argv=[process.argv[0],path.join(__dirname,'gen-node.js'),root];
const c=require('./gen-node.js');
process.removeAllListeners('exit');
process.once('beforeExit',()=>{
  const q=(fn,get)=>c.__ev(fn+'(planetService.'+get+'(planetService.getWorldId()))');
  const got={bioLegend:q('bioLegend','getBiomeStats'),reportHtml:q('reportHtml','getClimateReport'),denLand:q('denLand','getLandStats')};
  for(const[k,v]of Object.entries(got))if(typeof v!=='string'||!v.startsWith('<')||/NaN|undefined/.test(v)){console.error(k,'출력이 이상함');process.exit(1)}
  if(update){fs.writeFileSync(base,JSON.stringify(got,null,1)+'\n');console.log('기준 저장');return}
  const want=JSON.parse(fs.readFileSync(base,'utf8')),bad=Object.keys(got).filter(k=>got[k]!==want[k]);
  if(bad.length){console.error('범례가 기준과 다름:',bad.join(', '));process.exit(1)}
  console.log('범례 기준 일치:',Object.keys(got).length,'항목');
});
