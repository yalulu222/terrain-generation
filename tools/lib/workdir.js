// compare.js, profile.js 공용: 임시 폴더에 소스를 복사해 WASM 을 빌드하고 실행
const fs = require('fs'), os = require('os'), path = require('path');
const { execFileSync, spawnSync } = require('child_process');
const root = path.join(__dirname, '..', '..');
const MODULES = ['planet', 'render', 'tile_store', 'extra'];

function run(cwd, args, env) {
  const r = spawnSync(process.execPath, args, { cwd, encoding: 'utf8', maxBuffer: 1 << 26, env: { ...process.env, ...env } });
  if (r.status !== 0) throw new Error(args.join(' ') + ' 실패:\n' + (r.stdout || '') + (r.stderr || ''));
  return r.stdout;
}

// ref 가 null 이면 지금 작업 트리(커밋하지 않은 변경 포함)
function prepare(dir, ref, env) {
  fs.mkdirSync(dir, { recursive: true });
  if (ref) {
    const tar = execFileSync('git', ['archive', ref], { cwd: root, maxBuffer: 1 << 28 });
    execFileSync('tar', ['-x', '-C', dir], { input: tar });
  } else {
    fs.cpSync(root, dir, { recursive: true, filter: p => !['.git', 'target'].includes(path.basename(p)) });
  }
  run(dir, ['tools/build-wasm.js', ...MODULES], env);
  return dir;
}

function withTemp(fn) {
  const temp = fs.mkdtempSync(path.join(os.tmpdir(), 'hp-'));
  try { return fn(temp); } finally { fs.rmSync(temp, { recursive: true, force: true }); }
}

function sideBySide(ref, fn) {
  withTemp(temp => {
    console.log(`빌드: 기준(${ref}) 과 작업 트리`);
    fn({ base: prepare(path.join(temp, 'base'), ref), work: prepare(path.join(temp, 'work'), null) });
  });
}

module.exports = { run, prepare, withTemp, sideBySide };
