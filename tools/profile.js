// 생성 1회의 WASM 함수별 CPU 시간. 심볼을 남긴 빌드를 임시 폴더에 만들므로 저장소 파일은 바뀌지 않음
// 사용법: node tools/profile.js [줄 수=25]      다른 설정은 HP_HASH='#s=2&l=48' node tools/profile.js
const fs = require('fs'), path = require('path');
const { prepare, withTemp, run } = require('./lib/workdir');
const limit = Number(process.argv[2]) || 25;

// Rust 의 v0 심볼에서 경로 부분만 남김
const pretty = name => name.replace(/^_R[A-Za-z]*?Cs[0-9A-Za-z]+_\d+/, '').replace(/\.llvm\.\d+$/, '').slice(0, 70);

withTemp(temp => {
  const dir = prepare(path.join(temp, 'work'), null, { CARGO_PROFILE_RELEASE_STRIP: 'false' });
  const out = path.join(temp, 'prof');
  run(dir, ['--cpu-prof', '--cpu-prof-dir=' + out, 'tools/gen-node.js', '.']);
  const profile = JSON.parse(fs.readFileSync(path.join(out, fs.readdirSync(out)[0])));
  const nodes = new Map(profile.nodes.map(n => [n.id, n])), parent = new Map();
  for (const n of profile.nodes) for (const c of n.children || []) parent.set(c, n.id);
  const self = {}, total = {};
  profile.samples.forEach((id, i) => {
    const time = (profile.timeDeltas[i] || 0) / 1000, seen = new Set();
    for (let node = nodes.get(id), leaf = true; node; node = nodes.get(parent.get(node.id)), leaf = false) {
      const { url, functionName } = node.callFrame;
      if (!/wasm/.test(url) || !functionName) continue;
      const name = pretty(functionName);
      if (leaf) self[name] = (self[name] || 0) + time;
      if (!seen.has(name)) { seen.add(name); total[name] = (total[name] || 0) + time; }
    }
  });
  for (const [title, table] of [['자기 시간', self], ['호출 포함 시간', total]]) {
    console.log(`--- ${title} (ms)`);
    Object.entries(table).sort((a, b) => b[1] - a[1]).slice(0, limit).forEach(([n, t]) => console.log(t.toFixed(0).padStart(6), n));
  }
});
