// compare.js 전용 HP_HOOK. 생성이 끝난 뒤 판 버퍼와 World 저장소의 모든 열을 해시해 'state 이름 해시' 로 출력
const crypto = require('crypto'), fs = require('fs'), path = require('path');
const md5 = (mem, ptr, bytes) => crypto.createHash('md5').update(new Uint8Array(mem.buffer, ptr, bytes)).digest('hex');
module.exports = () => {
  const Real = WebAssembly.Instance;
  WebAssembly.Instance = function (module, imports) {
    const real = new Real(module, imports), e = real.exports;
    if (!e.hp_world_col) return real;
    let plates = '없음';
    const wrapped = Object.assign({}, e, {
      hp_world_plates: (...args) => {
        const result = e.hp_world_plates(...args);
        const len = new Float64Array(e.memory.buffer, args[args.length - 1], 1)[0];
        plates = md5(e.memory, e.hp_plates_ptr(), len * 8);
        return result;
      },
    });
    process.on('exit', () => {
      const src = fs.readFileSync(path.join(process.cwd(), 'js/app/09b-generate.js'), 'utf8');
      const names = src.match(/"(pl stv [^"]*)"/)[1].split(' ');
      console.log('state plates', plates);
      names.forEach((name, i) => {
        const bytes = [1, 4, 4, 8][e.hp_world_kind(i)] * e.hp_world_len(i);
        console.log('state', name, md5(e.memory, e.hp_world_col(i), bytes));
      });
    });
    return { exports: wrapped };
  };
};
