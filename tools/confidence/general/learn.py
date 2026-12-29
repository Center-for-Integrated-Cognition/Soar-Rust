"""learn.py OUT SEEDS TRIES tasks|A>B,.. : general rules learned from the values of the exact ones, from general to specific (outside Soar, after each try)"""
import sys,os,re,random,json,math,itertools,select,time,subprocess,collections as C,concurrent.futures as cf,statistics as st
sys.path.insert(0,os.path.dirname(os.path.dirname(os.path.abspath(__file__)))); import transfer as S, tasks as T
S0=int(os.environ.get('SEED0',1))
DEPTH=int(os.environ.get('DEPTH',3)); CONST=os.environ.get('CONST','1')!='0'   # (conditions in a rule; whether constants may be tested)
NA=int(os.environ.get('NA',0))   # (tries at A, else as many as at B)
KEEP=os.environ.get("KEEP")
INIT=re.compile(r"sp \{\S*\*apply\*initialize-.*?\n\s*\}",re.S)
def objs(text):
    o={}
    for m in re.finditer(r"\(<[\w-]+> \^object-handle (\S+)([^)]*)\)",INIT.search(text).group(0)):
        if '^type' in m.group(2): o[m.group(1)]={a:v for a,v in re.findall(r"\^([\w-]+) ([^\s^)]+)",m.group(2)) if a not in('static','anchored','available','goal-met')}
    return o
def feats(st_,a1,a2,O):
    """facts true of this operator here, objects named by their part"""
    on=st_.get(('on',a1)); X={'1':a1,'2':a2,'on':on}; f={}
    blk=[o for o in O.values() if o.get('type')==O.get(a1,{}).get('type')]
    for n,h in X.items():
        for a,v in O.get(h,{}).items(): f['val',n,a,v]=True
    for (n,h),(m,g) in itertools.combinations(X.items(),2):
        for a in set(O.get(h,{}))&set(O.get(g,{})):
            if a!='type': f['eq',n,m,a]=O[h][a]==O[g][a]
    num=lambda h,a:float(O[h][a]) if re.fullmatch(r'[\d.]+',O.get(h,{}).get(a,'')) else None
    for a in O.get(a1,{}):
        u=num(a1,a)
        if u is None: continue
        f['max','1',a]=not any(float(o[a])>u for o in blk if a in o)
        for n in ('2','on'):
            v=num(X[n],a) if X[n] in O else None
            if v is not None: f['next','1',n,a]=not any(u<float(o[a])<v for o in blk if a in o) and v>u
    return f
NAMES=re.compile(r'sp \{(rl\*\S*)')
def exact(out,text,O,done=()):   # (done: the RL rules of the puzzles before)
    sl=T.situation(text); rows=[]
    for b in re.findall(r"sp \{rl\*.*?\n\}",out,re.S):
        k=re.search(r"\^key \|k([^|]*)\|",b); v=re.search(r"= (-?[\d.e-]+)(?:, ([\d.]+))?",b); 
        if not k or not v or float(v.group(2) or 0)<=0 or NAMES.match(b).group(1) in done: continue
        h={x:o for x,o in re.findall(r"\((<<\w+>>) \^object-handle (\S+)\)",b)}; ar={int(i):h.get(x) for i,x in re.findall(r"\^argument(\d) (<<\w+>>)",b)}
        vals=k.group(1).split(' ')
        if len(vals)!=len(sl): continue
        w={(n,hh):x for (kk,n,hh),x in zip(sl,vals) if kk=='two'}
        rows.append((k.group(1),float(v.group(1)),float(v.group(2) or 0),feats(w,ar.get(1),ar.get(2),O)))
    by=C.defaultdict(list)
    for r in rows: by[r[0]].append(r)
    D=[]
    for g in by.values():   # how much worse each move is than the best known one in the same situation, in steps to the goal
        g=[x for x in g if x[1]>1e-6]
        if len(g)<2: continue
        top=max(x[1] for x in g); y=[math.exp(-math.log(x[1]/top)/math.log(.9)) for x in g]; m=st.mean(y); D+=[(q-m,x[3]) for q,x in zip(y,g)]
    return D
def tree(D,path=(),depth=0):
    """from general to specific: a condition is added where it tells outcomes apart"""
    y=[d[0] for d in D]; best=None
    if depth<DEPTH and len(D)>=10:
        keys={k for d in D for k in d[1] if CONST or k[0]!='val'}
        for k in keys:
            a=[d[0] for d in D if d[1].get(k)]; b=[d[0] for d in D if not d[1].get(k)]
            if min(len(a),len(b))<5: continue
            va,vb=st.pvariance(a),st.pvariance(b); se=math.sqrt((va+1e-6)/len(a)+(vb+1e-6)/len(b)); t=abs(st.mean(a)-st.mean(b))/se
            gain=st.pvariance(y)*len(y)-va*len(a)-vb*len(b)
            need=2 if k[0]!='val' else 3.5   # (a relation is more general than a constant, and needs less)
            if t>need and (best is None or (gain,str(k))>best[:2]): best=(gain,str(k),k)
    if not best: return [(path,st.mean(y) if y else 0,len(y))]
    k=best[2]
    return tree([d for d in D if d[1].get(k)],path+((k,True),),depth+1)+tree([d for d in D if not d[1].get(k)],path+((k,False),),depth+1)
def soar(leaves,name):
    top=max((abs(v) for _,v,_ in leaves),default=0); out=[]; V={'1':'<b>','2':'<d>','on':'<l>'}
    if len(leaves)<2 or top<1e-9: return out
    for i,(p,v,n) in enumerate(leaves):
        c=[]
        for q,(k,yes) in enumerate(p):
            u=f'<u{q}>'; w=f'<w{q}>'
            if k[0]=='val': x=f"({V[k[1]]} ^{k[2]} {k[3]})"; c.append(x if yes else '-'+x)
            elif k[0]=='eq': x=f"({V[k[1]]} ^{k[3]} {u}) ({V[k[2]]} ^{k[3]} {u})"; c.append(x if yes else f"-{{{x}}}")
            elif k[0]=='max': c.append(f"(<b> ^{k[2]} {u} ^type <ty{q}>) "+('-' if yes else '')+f"{{(<s> ^world.objects.object <c{q}>) (<c{q}> ^type <ty{q}> ^{k[2]} > {u})}}")
            else: 
                z=f"{{(<s> ^world.objects.object <c{q}>) (<c{q}> ^type <ty{q}> ^{k[3]} {{ > {u} < {w} }})}}"
                if yes: c.append(f"(<b> ^{k[3]} {u} ^type <ty{q}>) ({V[k[2]]} ^{k[3]} {{ {w} > {u} }}) -{z}")
                else: c.append(f"-{{(<b> ^{k[3]} {u} ^type <ty{q}>) ({V[k[2]]} ^{k[3]} {{ {w} > {u} }}) -{z}}}")
        c=[x if not x.startswith('{') else x[1:-1] for x in c]
        out.append(f"sp {{general*{i} (state <s> ^name {name} ^stats <x> ^operator <o> +) (<o> ^argument1 <b> ^argument2 <d>) (<s> ^world.on <r>) (<r> ^argument1 <b> ^argument2 <l>)\n   "+' '.join(c)+f"\n   --> (<x> ^hint <h>) (<h> ^for <o> ^value {v/top:.3f})}}")
    return out
class Agent:
    def __init__(s,f,env): s.o=open(f,'w'); s.p=subprocess.Popen([T.SOAR],stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,env=env,bufsize=0); s.n=0
    def do(s,c,end):
        s.n+=1; m=f'MARK{s.n}'; b=b''
        try: s.p.stdin.write((c+f'\necho {m}\n').encode())
        except BrokenPipeError: s.p.wait(); s.o.close(); return None   # (it died, out of memory)
        while m.encode()+b'\n' not in b:
            left=end-time.time()
            if left<=0 or not select.select([s.p.stdout],[],[],left)[0]: s.p.kill(); s.p.wait(); s.o.close(); return None
            x=os.read(s.p.stdout.fileno(),1<<16)
            if not x: s.p.wait(); s.o.close(); return None
            b+=x
        t=b.decode(errors='replace')
        if 'print --rl' not in c: s.o.write(t); s.o.flush()
        return t
def run(j):
    pair,mode,learn,seed,n,d=j; ab=pair.split('>'); B=len(ab)>1
    f=f"{d}/{'_'.join(map(os.path.basename,ab))}.{mode}.all.{learn}.{seed}"; lib=re.sub(r"^source ",f"source {T.LIB}/",open(T.LIB+'/all.soar').read(),flags=re.M)
    env=dict(os.environ); env.pop('HINT',0)
    if learn!='0': env['HINT']=learn
    a=Agent(f,env); end=time.time()+T.LIMIT; a.do(f"decide srand {seed}\ntrace 0\n{lib}",end); D=[]; gen=[]; prev=None; info=[]; r=''; done=set()
    for w,task in enumerate(ab):
        text=S.rules_text(task).replace(os.path.basename(task),'the-puzzle') if B else S.rules_text(task)
        name=re.search(r"\(<s> \^name (\S+)\s+\^(?:environment none\s+\^)?desireds",text).group(1); sh=T.shim(text,'all'); O=objs(text)
        open(f'{f}.{w}.rules.soar','w').write(text); open(f'{f}.{w}.shim.soar','w').write(sh); nm={x for x,_ in T.rules(text)}|{x for x,_ in T.rules(sh)}
        if prev: a.do(''.join(f'excise {x}\n' for x in sorted(prev-nm)),end); a.o.write('\nSWAPPED\n'); old=D; done|=set(NAMES.findall(r))
        else: old=[]
        prev=nm; a.do(f'source {f}.{w}.rules.soar\nsource {f}.{w}.shim.soar',end)
        for i in range(NA if NA and w<len(ab)-1 else n):
            if mode=='D': 
                open(f'{f}.{w}.{i}.soar','w').write(INIT.search(S.slots_text(S.rules_text(task),START[task,seed,i])).group(0).replace(os.path.basename(task),'the-puzzle' if B else os.path.basename(task))+'\n'); a.do(f'source {f}.{w}.{i}.soar',end)
            if a.do('run\ninit-soar',end) is None: break
            if learn!='0' or KEEP:
                r=a.do('print --rl --full',end)
                if r is None: break
                if KEEP: open(f'{f}.{w}.{i}.rl','w').write(r)
            if learn!='0':
                D=old+exact(r,text,O,done); L=tree(D); info.append([w,i,len(D),[(str(p),round(v,3),k) for p,v,k in L]])
                new=soar(L,name)
                open(f'{f}.g.soar','w').write('\n'.join(new)+'\n'); a.do(''.join(f'excise general*{q}\n' for q in range(len(gen)))+(f'source {f}.g.soar' if new else ''),end); gen=new
        else: continue
        break
    try: a.p.kill()
    except Exception: pass
    json.dump(info,open(f+'.info','w')); 
    raw=open(f,errors='replace').read()
    if B: i=raw.rfind('SWAPPED'); raw=raw[i:] if i>=0 else ''; 
    open(f+'.b','w').write(raw); return j[:4],T.parse(f+'.b')
def start(task,text,seed,i):
    r=random.Random(f'{task} {seed} {i}')
    for k in range(40):
        ks=S.walk(task,text,seed*10000+i*100+k); c=[x for x in ks[8:] if x!=ks[0]]
        if c: return r.choice(c)
if __name__=='__main__':
    d,seeds,n,ts=sys.argv[1],int(sys.argv[2]),int(sys.argv[3]),sys.argv[4].split(','); modes=os.environ.get('MODES','R,D').split(','); hs=os.environ.get('HS','0,0.5').split(',')
    os.makedirs(d,exist_ok=True); START={(t,s,i):start(t,S.rules_text(t),s,i) for p in ts for t in p.split('>') for s in range(S0,S0+seeds) for i in range(max(n,NA)) if 'D' in modes}
    jobs=[(t,m,h,s,n,d) for t in ts for m in modes for h in hs for s in range(S0,S0+seeds)]
    with cf.ThreadPoolExecutor(int(os.environ.get('JOBS',4))) as ex: res=dict(ex.map(run,jobs))
    for t in ts:
        for m in modes:
            for h in hs:
                r=[res[t,m,h,s] for s in range(S0,S0+seeds)]; al=[e for x in r for e in x]
                if al: print('%-34s %s learned %-3s tries %4.1f goals %3.0f%% actions %6.1f dec/try %7.0f | try 1: %6.1f %7.0f goals %3.0f%%'%('>'.join(os.path.basename(x) for x in t.split('>')),m,h,len(al)/len(r),100*sum(e[1]>0 for e in al)/(n*len(r)),st.mean(e[0] for e in al),st.mean(e[2] for e in al),st.mean(x[0][0] for x in r if x),st.mean(x[0][2] for x in r if x),100*st.mean(x[0][1]>0 for x in r if x)),flush=True)
                else: print(t,m,h,'nothing')
