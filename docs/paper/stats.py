import re,json,math,statistics as st,collections
R='/home/user/soar-rust/tools/'
def sec(f,start):
    out={};on=False
    for l in open(R+'confidence/results/'+f):
        if l.startswith('## '): on=l.startswith(start)
        elif on:
            m=re.match(r'(\S+)\s+(rl|all|right)\s+([\d.]+)\s+(\d+)\s+(\d+)\s+(\S+)\s+([\d.]+)\s+(\S+) \| (.*)',l)
            if m: out[m[1]]=dict(ep=float(m[3]),mv=int(m[4]),g=int(m[5]),apg=float(m[6]),dec=float(m[7]),first=[float(x) for x in m[9].split()[:3]])
    return out
o='overnight-2026-12-31.txt'
rl=sec(o,'## tasks.py, RL alone'); right=sec(o,'## tasks.py, right model'); lm=sec('imagined-relations-2026-12-31.txt','## tasks.py, learned model, 4 seeds, 60 s, after')
lm0=sec(o,'## tasks.py, learned model, 4 seeds, 60 s\n')
print(len(rl),len(right),len(lm),len(lm0))
se=lambda x:st.stdev(x)/math.sqrt(len(x))
def gm(x): 
    y=[math.log(v) for v in x]; m=st.mean(y); s=se(y); return f"{math.exp(m):.2f} (x/ {math.exp(s):.2f}) n={len(x)}"
A={'rl':rl,'learned':lm,'right':right,'learned c99a015':lm0}
for k,a in A.items():
    print(k,'goals %.1f se %.1f'%(st.mean(v['g'] for v in a.values()),se([v['g'] for v in a.values()])),
     'unfinished=fail %.1f'%st.mean(v['g']*v['ep']/20 for v in a.values()), 'incomplete',{t:v['ep'] for t,v in a.items() if v['ep']<20},
     '>=99:',sum(v['g']>=99 for v in a.values()))
def cmp(a,b):
    d=[a[t]['g']-b[t]['g'] for t in a]; print(' goal diff %.1f (%.1f)'%(st.mean(d),se(d)),'better/worse >0:',sum(x>0 for x in d),sum(x<0 for x in d))
    d=[a[t]['g']*a[t]['ep']/20-b[t]['g']*b[t]['ep']/20 for t in a]; print('  conservative %.1f (%.1f)'%(st.mean(d),se(d)))
    ok=[t for t in a if a[t]['g']and b[t]['g']]
    print(' actions/goal ratio',gm([a[t]['apg']/b[t]['apg'] for t in ok]),'sum excluded',[t for t in a if t not in ok])
    print(' dec/episode ratio',gm([(a[t]['dec']/a[t]['ep'])/(max(b[t]['dec'],.05)/b[t]['ep']) for t in a]),'median %.1f'%st.median((a[t]['dec']/a[t]['ep'])/(max(b[t]['dec'],.05)/b[t]['ep']) for t in a))
print('learned vs rl');cmp(lm,rl);print('learned vs right');cmp(lm,right);print('right vs rl');cmp(right,rl)
print('worse than rl:',[(t,lm[t]['g'],rl[t]['g']) for t in lm if lm[t]['g']<rl[t]['g']])
F={'Blocks':'blocks-world king-stacking-frogs lazy-stacking-frogs sorting stacking-frogs tower-of-hanoi tower-of-hanoi-4 tower-of-hanoi-5','Chess':'knights-tour n-kings n-knights n-queens n-rooks','Grid':'eight-puzzle fifteen-puzzle five-puzzle pushing-maze simple-maze sokoban traveling-salesman','Logic':'four-map-coloring kakuro killer-sudoku shuffle sudoku sujiko suko survo','Crossing':'family-crossing fox-goose-bean jealous-husbands jealous-wives missionaries-and-cannibals','Swapping':'4-corner-knights 8-men-on-a-raft frogs-and-toads','Solitaire':'golf-solitaire mahjong peg-solitaire tri-peaks-solitaire'}
fam={}
for f,t in F.items():
    t=t.split(); ok=[x for x in t if rl[x]['g'] and lm[x]['g']]
    fam[f]=dict(n=len(t),**{k:[st.mean(A[k][x]['g'] for x in t),se([A[k][x]['g'] for x in t])] for k in('rl','learned','right')},ratio=math.exp(st.mean(math.log(lm[x]['apg']/rl[x]['apg']) for x in ok)) if ok else None,nr=len(ok))
    print(f,fam[f])
for i in range(3):
    print('ep',i+1,{k:round(st.mean(A[k][t]['first'][i] for t in rl),1) for k in('rl','learned','right')})
json.dump(dict(A=A,fam=fam),open('stats.json','w'))
# planning
P=R+'ippc/results/'
def load(*fs):
    g=collections.defaultdict(list)
    for f in fs:
        for l in open(P+f):
            r=json.loads(l)
            if 'failed' not in r: g[r['agent'],r['problem']].append(r)
    return g
base=load('first-b32d046.jsonl','fresh-b32d046.jsonl'); new=load('traces-0.8-2026-12-30.jsonl'); nt=load('no-hidden-memory-2026-12-29.jsonl')
print({a for a,_ in base},{a for a,_ in new},{a for a,_ in nt})
S=lambda g,a:{p:st.mean(st.mean(r['score']) for r in v) for (b,p),v in g.items() if b==a}
sims=lambda g,a:sum(st.mean(sum(r['sims']) for r in v) for (b,p),v in g.items() if b==a)
rows={'ours (current)':S(new,'unified'),'no traces':S(nt,'unified'),'old kernel':S(base,'unified'),**{a:S(base,a) for a in('UCT 100','UCT 10','Dyna','Q-learning','standard Soar')}}
for k,v in rows.items():
    dom=collections.defaultdict(list)
    for p,x in v.items(): dom[p.split('-')[0]].append(x)
    dm={d:st.mean(x) for d,x in dom.items()}
    print(k,len(v),'%.2f (%.2f)'%(st.mean(v.values()),se(list(v.values()))),'lowest dom %.2f'%min(dm.values()),min(dm,key=dm.get))
u=rows['ours (current)']
for k,v in rows.items():
    if v is not u: d=[u[p]-v[p] for p in u]; print(' ours -',k,'%.2f (%.2f)'%(st.mean(d),se(d)))
print('sims',{'ours':sims(new,'unified'),**{a:sims(base,a) for a in('unified','UCT 100','UCT 10','Dyna')}}, len(next(iter(new.values()))),'seeds')
print('fresh only'); fr={p for (a,p) in load('fresh-b32d046.jsonl')}
for k,v in rows.items(): x=[v[p] for p in fr]; print(k,'%.2f (%.2f)'%(st.mean(x),se(x)))
for f,t in F.items(): print(f,'conservative %.0f'%st.mean(lm[x]['g']*lm[x]['ep']/20 for x in t.split()),'decisions/ep rl %.0f lm %.0f right %.0f'%tuple(1000*st.mean(a[x]['dec']/a[x]['ep'] for x in t.split()) for a in(rl,lm,right)))
