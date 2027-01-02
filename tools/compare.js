// 작업 트리의 결과·속도를 기준 커밋과 비교. 저장소 파일(base64 포함)은 건드리지 않고 임시 폴더에서 빌드
// 사용법: node tools/compare.js [기준=HEAD] [--all] [--bench [횟수]]
//   기본: 설정 6개의 최종 해시 + 판 버퍼 + World 저장소 모든 열 비교 (약 2분)
//   --all: 설정 18개 (약 5분)   --bench: 결과 비교 대신 기준/작업 트리를 번갈아 실행해 시간 중앙값 비교
const { sideBySide, run } = require('./lib/workdir');

const QUICK = [
  '', '#s=2', '#s=12&l=48&sea=0.75&np=30', '#s=14&l=64&sea=0.4&np=8',
  '#s=777&l=48&sea=0.62&np=19&tmp=6&wet=1.6&cm=2&cc=300',
  '#s=5&l=48&dv=%7B%22landMM%22%3A900%2C%22oro%22%3A0.5%7D',
];
const ALL = QUICK.concat([
  '#s=1', '#s=3', '#s=7', '#s=99', '#s=1234', '#s=31337', '#s=2027', '#s=555',
  '#s=10&l=48', '#s=11&l=48&sea=0.5', '#s=13&l=64&tmp=10&wet=2', '#s=42&l=64&cm=0&cn=5&cx=90&eq=0.8&sea=0.8&tmp=-6',
]);

const args = process.argv.slice(2);
const benchAt = args.indexOf('--bench');
const rounds = benchAt < 0 ? 0 : Number(args[benchAt + 1]) || 7;
const ref = args.find((a, i) => !a.startsWith('--') && !(benchAt >= 0 && i === benchAt + 1)) || 'HEAD';

sideBySide(ref, ({ base, work }) => {
  if (rounds) return bench(base, work);
  let different = 0;
  const configs = args.includes('--all') ? ALL : QUICK;
  for (const config of configs) {
    const [a, b] = [base, work].map(dir => lines(dir, config));
    const bad = a.filter((line, i) => line !== b[i]).map(line => line.replace(/ [0-9a-f]{32}.*/, ''));
    const ok = !bad.length && a.length === b.length;
    if (!ok) different++;
    console.log((ok ? '[같음] ' : '[다름] ') + (config || '(기본)') + (ok ? '' : '  → ' + bad.slice(0, 6).join(', ') + (bad.length > 6 ? ` 외 ${bad.length - 6}개` : '')));
  }
  console.log(different ? `FAIL · ${different}/${configs.length} 설정이 다름` : `PASS · ${configs.length}개 설정 모두 같음`);
  process.exitCode = different ? 1 : 0;
});

function lines(dir, config) {
  const out = run(dir, ['tools/gen-node.js', '.'], { HP_HASH: config, HP_HOOK: __dirname + '/compare-hook.js' });
  const picked = out.split('\n').filter(l => /^(hash|state)/.test(l));
  if (!picked.some(l => l.startsWith('hash ')) || !picked.some(l => l.startsWith('state '))) throw new Error('생성 실패:\n' + out);
  return picked;
}

function bench(base, work) {
  const samples = { base: [], work: [] };
  for (let i = 0; i < rounds; i++) {
    for (const [name, dir] of [['base', base], ['work', work]]) {
      const out = run(dir, ['tools/gen-node.js', '.']);
      const times = {};
      times['전체'] = +out.match(/total (\d+)/)[1];
      times['WASM 합계'] = +out.match(/; wasm (\d+)/)[1];
      for (const m of out.matchAll(/^(hp_\w+) (\d+)$/gm)) times[m[1]] = +m[2];
      samples[name].push(times);
    }
  }
  const median = (list, key) => list.map(t => t[key] || 0).sort((a, b) => a - b)[list.length >> 1];
  console.log(`ms, ${rounds}회 중앙값: 기준 → 작업 트리`);
  for (const key of Object.keys(samples.base[0])) {
    const a = median(samples.base, key), b = median(samples.work, key);
    console.log(`${key.padEnd(20)} ${a} → ${b}  ${a ? ((b / a - 1) * 100).toFixed(1) : '-'}%`);
  }
}
