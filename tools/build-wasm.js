// 사용법: node tools/build-wasm.js [planet|render|tile_store|extra ...] [--verify]
// 인자가 없으면 planet 만 빌드해 JS 의 base64 를 갱신한다. --verify 는 tools/baseline.txt 와 해시 비교
const fs = require('fs'), path = require('path'), { execFileSync } = require('child_process');
const root = path.join(__dirname, '..');
const OUT = {
  planet: ['js/wasm-data.js', /(\n  planet: ")[^"]*/],
  render: ['js/wasm-data.js', /(\n  render: ")[^"]*/],
  tile_store: ['js/wasm-data.js', /(\n  tile: ")[^"]*/],
  extra: ['js/extra-wasm.js', /(atob\(")[^"]*/],
};
const args = process.argv.slice(2), names = args.filter(a => a !== '--verify');
if (!names.length) names.push('planet');
for (const n of names) if (!OUT[n]) throw new Error('알 수 없는 모듈: ' + n);
execFileSync('cargo', ['build', '--release', '--locked', '--target', 'wasm32-unknown-unknown', '--target-dir', 'target', ...names.flatMap(n => ['-p', n])], { cwd: root, stdio: 'inherit' });
for (const n of names) {
  const [file, re] = OUT[n], p = path.join(root, file), src = fs.readFileSync(p, 'utf8');
  if (!re.test(src)) throw new Error(file + ' 에서 ' + n + ' 위치를 찾지 못함');
  const b64 = fs.readFileSync(path.join(root, 'target/wasm32-unknown-unknown/release', n + '.wasm')).toString('base64');
  fs.writeFileSync(p, src.replace(re, (_, head) => head + b64));
  console.log('반영:', n, '→', file);
}
if (args.includes('--verify')) {
  const got = execFileSync('node', ['tools/gen-node.js', '.'], { cwd: root, encoding: 'utf8' }).split('\n').filter(l => l.startsWith('hash'));
  const want = fs.readFileSync(path.join(root, 'tools/baseline.txt'), 'utf8').trim().split('\n');
  const bad = want.filter(l => !got.includes(l));
  if (bad.length) { console.error('검증 실패. 기준과 다른 항목:\n' + bad.join('\n')); process.exit(1); }
  console.log('검증 통과:', want.length, '항목');
}
