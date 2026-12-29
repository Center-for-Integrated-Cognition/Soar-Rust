"""gen.py OUT SEEDS TRIES tasks : R the task's start each time, D another start each time; with and without general rules (HINT)"""
import sys,os,re,random,subprocess,concurrent.futures as cf,statistics as st
sys.path.insert(0,os.path.dirname(os.path.dirname(os.path.abspath(__file__)))); import transfer as S, tasks as T
def hints(task,text):
    name=re.search(r"\(<s> \^name (\S+)\s+\^(?:environment none\s+\^)?desireds",text).group(1); s=f"(state <s> ^name {name} ^stats <x> ^operator <o> +) (<o> ^argument1 <b> ^argument2 <d>)"
    add=lambda v:f"--> (<x> ^hint <h>) (<h> ^for <o> ^value {v})}}"
    if 'hanoi' in task: return f"""
sp {{general*placed*base (state <s> ^name {name} ^stats <x> ^world.on <r>) (<r> ^argument1 <b> ^argument2 <l>) (<l> ^type location ^color blue ^volume <v>) (<b> ^volume <u>)
   -{{(<s> ^world.objects.block <c>) (<c> ^volume > <u>)}} --> (<x> ^placed <b>)}}
sp {{general*placed*next (state <s> ^name {name} ^stats <x> ^world.on <r>) (<x> ^placed <l>) (<r> ^argument1 <b> ^argument2 <l>) (<b> ^volume <u>) (<l> ^volume <v>)
   -{{(<s> ^world.objects.block <c>) (<c> ^volume {{ > <u> < <v> }})}} --> (<x> ^placed <b>)}}
sp {{general*in*base {s} (<d> ^type location ^color blue) (<b> ^volume <u>) -{{(<s> ^world.objects.block <c>) (<c> ^volume > <u>)}} {add(1)}
sp {{general*in*next {s} (<x> ^placed <d>) (<b> ^volume <u>) (<d> ^volume <v>) -{{(<s> ^world.objects.block <c>) (<c> ^volume {{ > <u> < <v> }})}} {add(1)}
sp {{general*out {s} (<x> ^placed <b>) {add(-1)}
"""
    return f"""
sp {{general*in {s} (<b> ^color <c>) (<d> ^color <c>) {add(1)}
sp {{general*out {s} (<b> ^color <c>) (<s> ^world.on <r>) (<r> ^argument1 <b> ^argument2 <l>) (<l> ^color <c>) {add(-1)}
"""
INIT=re.compile(r"sp \{\S*\*apply\*initialize-.*?\n\s*\}",re.S)
def run(j):
    task,mode,agent,h,seed,n,d=j; text=S.rules_text(task); f=f'{d}/{os.path.basename(task)}.{mode}.{agent}.{h}.{seed}'
    lib=re.sub(r"^source ",f"source {T.LIB}/",open(T.LIB+'/all.soar').read(),flags=re.M)
    open(f+'.rules.soar','w').write(text); open(f+'.shim.soar','w').write(T.shim(text,agent)+(hints(task,text) if h!='0' else ''))
    c=f"decide srand {seed}\ntrace 0\n{lib}\nsource {f}.rules.soar\nsource {f}.shim.soar\n"
    for i in range(n):
        if mode=='D':
            open(f'{f}.{i}.soar','w').write(INIT.search(S.slots_text(text,START[task,seed,i])).group(0)+'\n'); c+=f"source {f}.{i}.soar\n"
        c+="run\ninit-soar\n"
    open(f+'.soar','w').write(c); env=dict(os.environ); env.pop('HINT',0); env.pop('HINTTOP',0)
    if h!='0': env['HINT']=h.rstrip('t')
    if h.endswith('t'): env['HINTTOP']='1'
    with open(f,'w') as o:
        try: subprocess.run([T.SOAR],stdin=open(f+'.soar'),stdout=o,stderr=subprocess.STDOUT,timeout=T.LIMIT,env=env)
        except subprocess.TimeoutExpired: pass
    return j[:5],T.parse(f)
def start(task,text,seed,i):
    r=random.Random(f'{task} {seed} {i}')
    for k in range(40):
        ks=S.walk(task,text,seed*10000+i*100+k); c=[x for x in ks[8:] if x!=ks[0]]
        if c: return r.choice(c)
d,seeds,n,ts=sys.argv[1],int(sys.argv[2]),int(sys.argv[3]),sys.argv[4].split(','); modes=os.environ.get('MODES','R,D').split(','); ags=os.environ.get('AGENTS','all').split(','); hs=os.environ.get('HS','0,2').split(',')
os.makedirs(d,exist_ok=True); START={(t,s,i):start(t,S.rules_text(t),s,i) for t in ts for s in range(1,seeds+1) for i in range(n) if 'D' in modes}
jobs=[(t,m,a,h,s,n,d) for t in ts for m in modes for a in ags for h in hs for s in range(1,seeds+1)]
with cf.ThreadPoolExecutor(int(os.environ.get('JOBS',4))) as ex: res=dict(ex.map(run,jobs))
for t in ts:
    for m in modes:
        for a in ags:
            for h in hs:
                r=[res[t,m,a,h,s] for s in range(1,seeds+1)]; al=[e for x in r for e in x]
                if al: print('%-18s %s %-5s hint %-3s tries %4.1f goals %3.0f%% actions %6.1f dec/try %7.0f | try 1: %6.1f %7.0f goals %3.0f%%'%(os.path.basename(t),m,a,h,len(al)/len(r),100*sum(e[1]>0 for e in al)/(n*len(r)),st.mean(e[0] for e in al),st.mean(e[2] for e in al),st.mean(x[0][0] for x in r if x),st.mean(x[0][2] for x in r if x),100*st.mean(x[0][1]>0 for x in r if x)),flush=True)
