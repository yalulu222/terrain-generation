import re,glob,json,base64,subprocess,collections
d=open('js/wasm-data.js').read()
mods={k:base64.b64decode(re.search(r'\n  %s: "([^"]*)'%k,d)[1]) for k in ['render','tile','planet']}
mods['extra']=base64.b64decode(re.search(r'atob\("([^"]*)',open('js/extra-wasm.js').read())[1])
ex={}
for k,b in mods.items():
    open('/tmp/%s.wasm'%k,'wb').write(b)
    ex[k]=json.loads(subprocess.check_output(['node','-e',"console.log(JSON.stringify(WebAssembly.Module.exports(new WebAssembly.Module(require('fs').readFileSync('/tmp/%s.wasm'))).filter(e=>e.kind=='function').map(e=>e.name)))"%k]))
names={n for v in ex.values() for n in v}
use=collections.defaultdict(set);mem=collections.Counter()
for f in sorted(glob.glob('js/**/*.js',recursive=True)):
    if re.search(r'vendor|wasm-data|textures|extra-wasm',f):continue
    fn='(최상위)'
    for ln,l in enumerate(open(f).read().split('\n'),1):
        m=re.match(r'\s{0,2}(?:function|class) (\w+)|\s{0,2}window\.(\w+)\s*=\s*function',l)
        if m:fn=m[1] or m[2]
        for n in re.findall(r"(?:\.|rustF64\(')([a-z_][a-z0-9_]*)",l):
            if n in names:use[(f[3:],fn)].add(n)
        mem[(f[3:],fn)]+=l.count('memory.buffer')
for k,v in ex.items():print(k,len(v))
for k in sorted(set(use)|{k for k in mem if mem[k]}):print(k[0],k[1],mem[k],' '.join(sorted(use[k])))
