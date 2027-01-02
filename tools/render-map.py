#!/usr/bin/env python3
"""생성 결과를 평면 지도(PNG)로 그린다. 게임 화면이 아니라 높이·호수만 칠한 비교용 지도다.

  python3 tools/render-map.py 지도.png                      # 이 저장소
  python3 tools/render-map.py 비교.png --seed 2024
  python3 tools/render-map.py 비교.png --compare ../before   # 위: before 폴더, 아래: 이 저장소

필요: node, numpy, scipy, pillow
"""
import argparse, json, os, subprocess, tempfile
import numpy as np
from PIL import Image, ImageDraw
from scipy.spatial import cKDTree

W, H = 1200, 600
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))

# gen-node.js 를 난수 시작값만 바꿔 돌리고 타일 좌표·높이·호수를 받는다
DUMP = r"""
const fs=require('fs'),[dir,seed,out]=process.argv.slice(1);
const src=fs.readFileSync(dir+'/tools/gen-node.js','utf8');
if(!src.includes('var s=12345'))throw new Error('gen-node.js 의 난수 시작값 위치가 바뀜');
const g=src.replace('var s=12345','var s='+seed).replace('process.argv[2]',()=>JSON.stringify(dir)),m={exports:{}};
new Function('require','module','process',g)(require,m,process);
process.on('exit',()=>{const T=m.exports.__T;fs.writeFileSync(out,JSON.stringify({ht:Array.from(T.ht),lk:Array.from(T.lk),v:Array.from(T.vv,p=>Array.from(p)),sea:T.world.sea}))});
"""

def generate(folder, seed):
    with tempfile.TemporaryDirectory() as tmp:
        out = os.path.join(tmp, 'd.json')
        subprocess.run(['node', '-e', DUMP, os.path.abspath(folder), str(seed), out], check=True, stdout=subprocess.DEVNULL)
        with open(out) as f:
            return json.load(f)

def draw(d, label):
    la = (0.5 - (np.arange(H) + .5) / H) * np.pi
    lo = ((np.arange(W) + .5) / W * 2 - 1) * np.pi
    lo, la = np.meshgrid(lo, la)
    pts = np.stack([np.cos(la) * np.cos(lo), np.sin(la), np.cos(la) * np.sin(lo)], -1)
    _, i = cKDTree(np.array(d['v'])).query(pts)
    rel = ((np.array(d['ht']) - d['sea']) / (1 - d['sea']))[i]
    stops = [-1, -.25, -.001, 0, .08, .2, .35, .55, 1]
    col = np.array([[10,30,80],[35,85,150],[110,170,210],[80,140,70],[150,175,90],[190,165,100],[140,100,70],[170,160,155],[255,255,255]])
    rgb = np.stack([np.interp(rel, stops, col[:, k]) for k in range(3)], -1)
    rgb[np.array(d['lk'])[i] > 0] = [70, 200, 230]
    im = Image.fromarray(rgb.astype(np.uint8))
    ImageDraw.Draw(im).text((10, 10), label, fill=(255, 255, 255))
    return im

def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument('out')
    ap.add_argument('--seed', type=int, default=12345)
    ap.add_argument('--compare', metavar='DIR', help='비교할 이전 저장소 폴더')
    a = ap.parse_args()
    ims = []
    if a.compare:
        ims.append(draw(generate(a.compare, a.seed), 'BEFORE'))
    ims.append(draw(generate(ROOT, a.seed), 'AFTER' if a.compare else 'seed %d' % a.seed))
    canvas = Image.new('RGB', (W, H * len(ims) + 8 * (len(ims) - 1)), (255, 0, 0))
    for n, im in enumerate(ims):
        canvas.paste(im, (0, n * (H + 8)))
    canvas.save(a.out)
    print(a.out)

if __name__ == '__main__':
    main()
