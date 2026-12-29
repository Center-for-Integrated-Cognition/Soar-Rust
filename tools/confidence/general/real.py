"""real.py OUT : are the situations met in the world enough to find the relations? OUT holds runs of learn.py with KEEP=1, HS=0, 6 tries, seeds 1 and 2"""
import re,sys,glob,math,statistics as st,collections as C
sys.path.insert(0,''+__import__('os').path.dirname(__import__('os').path.abspath(__file__))+''); import learn as L, transfer as S
P={'sorting':'block-puzzles','tower-of-hanoi-4':'block-puzzles','tower-of-hanoi-5':'block-puzzles','five-puzzle':'grid-puzzles','4-corner-knights':'side-swapping-puzzles'}
def t(D,k):
    a=[d[0] for d in D if d[1].get(k)]; b=[d[0] for d in D if not d[1].get(k)]
    if min(len(a),len(b))<3: return None
    return round((st.mean(a)-st.mean(b))/math.sqrt((st.pvariance(a)+1e-6)/len(a)+(st.pvariance(b)+1e-6)/len(b)),1)
pool={'all':[],'real':[]}
for n,p in P.items():
    x=S.rules_text(p+'/'+n); O=L.objs(x)
    for s in '12':
        r=open(sys.argv[1]+f'/{n}.D.all.0.{s}.0.5.rl').read(); keys=set()
        for b in re.findall(r"sp \{rl\*.*?\n\}",r,re.S):
            k=re.search(r"\^key \|k([^|]*)\|",b); v=re.search(r"= ([-\d.e, ]+)\)",b)
            if k and v:
                q=[float(z) for z in v.group(1).split(',')]
                if len(q)>1 and q[1]-(q[5] if len(q)>5 else 0)>0: keys.add(k.group(1))
        rr='\n'.join(b for b in re.findall(r"sp \{rl\*.*?\n\}",r,re.S) if (re.search(r"\^key \|k([^|]*)\|",b) or [0,0])[1] in keys)
        for nm,txt in (('all',r),('real',rr)):
            D=L.exact(txt,x,O); k=('next','1','2','volume') if 'hanoi' in n else ('eq','1','2','color')
            if s=='1' and n!='tower-of-hanoi-5': pool[nm]+=D
            print(n,s,nm,'situations',len(keys) if nm=='real' else '','moves',len(D),'t',t(D,k))
for k,D in pool.items(): print('mix, seed 1',k,len(D),'color',t(D,('eq','1','2','color')),'next',t(D,('next','1','2','volume')))
