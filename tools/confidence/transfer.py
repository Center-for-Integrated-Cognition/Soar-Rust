#!/usr/bin/env python3
"""What carries over from one problem to the next of the same kind (docs/confidence.md, "What carries over").

Usage: ROSIE=... SOAR_RUST=... transfer.py starts OUT SEEDS TRIES-BEFORE TRIES-AFTER TASKS
       ROSIE=... SOAR_RUST=... transfer.py bigger OUT SEEDS TRIES-BEFORE TRIES-AFTER

starts: the agent learns with the task's own start, and then gets another one, made by random moves from the first.
bigger: from the five to the eight puzzle, and the tower of Hanoi from 3 to 4 and from 4 to 5 blocks.
Agents: none (library/all.soar, only the second problem), all (what it learned is kept), model (only the action model is kept),
rules (only the RL rules), right (as none, with a right model), rlfresh and rlonly (RL alone, as none and all).
Tasks as in tasks.py, with moves that can be taken back. Env as there.
"""
import concurrent.futures as cf, os, random, re, statistics as st, subprocess, sys, tempfile
import tasks as T

def rules_text(task):
    t=open(T.rule_file(task)).read(); return re.sub(r"\{ (<\w+>) 0 \}", r"{ \1 <= 0 }", t)
def walk(task,text,seed):
    """keys (situations) of one random try, in order, the end left out"""
    name=re.search(r"\(<s> \^name (\S+)\s+\^(?:environment none\s+\^)?desireds", text).group(1)
    d=os.path.join(tempfile.gettempdir(),'starts'); os.makedirs(d,exist_ok=True); f=f'{d}/{os.path.basename(task)}.{seed}'
    open(f+'.rules.soar','w').write(text); open(f+'.shim.soar','w').write(T.shim(text,'rl'))
    extra=f"sp {{log*key (state <s> ^superstate nil ^name {name} ^stats.key <k> ^operator <o>) (<o> ^action-handle) --> (write (crlf) |K | <k> (crlf))}}"
    c=f"decide srand {seed}\ntrace 0\nrl --set learning off\ndecide indifferent-selection --random\nsource {T.LIB}/rewards.soar\nsource {f}.rules.soar\nsource {f}.shim.soar\n{extra}\nrun 4000\n"
    out=subprocess.run([T.SOAR],input=c,capture_output=True,text=True,timeout=60).stdout
    return [l[2:].strip() for l in out.splitlines() if l.startswith('K ')]
def slots_text(text,key):
    """the task's rules with the start that the key describes"""
    sl=T.situation(text); vals=key[1:].split(' ') if key.startswith('k') else key.split(' ')
    assert len(vals)==len(sl),(len(vals),len(sl),key)
    m=re.search(r"sp \{\S*\*apply\*initialize-.*?\n\s*\}",text,re.S); r=m.group(0)
    var={}
    for v,h in re.findall(r"\((<[\w-]+>) \^object-handle (\S+)",r): var[h]=v if h not in var or v.startswith("<o-") else var[h]
    rels={n for k,n,h in sl if k!='prop'}; allr=rels|({'below'} if 'on' in rels else set())
    had=set()
    for n in allr:
        ids=re.findall(rf"\(<w> \^{n} ([^)]*)\)",r)
        for i in ' '.join(ids).split():
            r=re.sub(rf"\n\s*\({re.escape(i)} [^)]*\)",'',r); had.add(n)
        r=re.sub(rf"\n\s*\(<w> \^{n} [^)]*\)",'',r)
    add=[]
    for q,((k,n,h),v) in enumerate(zip(sl,vals)):
        if k=='prop':
            line=re.search(rf"\({re.escape(var[h])} \^object-handle [^)]*\)",r).group(0)
            new=re.sub(rf" \^{n} (?!\^)[^\s)]+",'',line)
            if v!='n': new=new[:-1]+f" ^{n} {v})"
            r=r.replace(line,new)
        elif v!='n':
            add.append(f"   (<w> ^{n} <q-{q}>)\n   (<q-{q}> ^argument1 {var[h]}"+(f" ^argument2 {var[v]}" if k=='two' else '')+")")
            if n=='on' and 'below' in had and k=='two': add.append(f"   (<w> ^below <u-{q}>)\n   (<u-{q}> ^argument1 {var[v]} ^argument2 {var[h]})")
    i=r.rindex('}'); r=r[:i].rstrip()+'\n'+'\n'.join(add)+'\n}'
    return text[:m.start()]+r+text[m.end():]
SWAP={'all':'','rlonly':'','model':'production excise --rl\nproduction excise --templates\nsource %(shim)s','rules':'production excise --chunks\nsmem --enable\nsmem --clear\nepmem --init','none':None,'rlfresh':None}
def new_start(task,text,seed):
    r=random.Random(seed*7919+len(task)); 
    for k in range(40):
        ks=walk(task,text,seed*100+k); f=ks[0]; c=[x for x in ks[8:] if x!=f]
        if c:
            x=r.choice(c); return x
    return None
def cmdfile(d,task,agent,seed,arm,na,nb):
    text=rules_text(task); b=slots_text(text,START[task,seed]); f=f'{d}/{os.path.basename(task)}.{arm}.{seed}'
    lib=open(T.LIB+'/all.soar').read()
    if agent=='rl': lib="\n".join(l for l in lib.splitlines() if not re.search(r"^epmem|impasse on|^source (?!rewards)",l))
    lib=re.sub(r"^source ",f"source {T.LIB}/",lib,flags=re.M)
    open(f+'.A.soar','w').write(text); open(f+'.B.soar','w').write(b); open(f+'.shim.soar','w').write(T.shim(text,agent))
    open(f+'.init.soar','w').write(re.search(r"sp \{\S*\*apply\*initialize-.*?\n\s*\}",b,re.S).group(0)+'\n')
    head=f"decide srand {seed}\ntrace 0\n{lib}\n"; go="run\ninit-soar\n"
    if SWAP[arm] is None: return f,head+f"source {f}.B.soar\nsource {f}.shim.soar\n"+go*nb
    return f,head+f"source {f}.A.soar\nsource {f}.shim.soar\n"+go*na+f"echo SWAP\n"+SWAP[arm]%dict(shim=f+'.shim.soar')+f"\nsource {f}.init.soar\necho SWAPPED\n"+go*nb
def run(j):
    task,arm,seed,na,nb,d=j; agent={'rlonly':'rl','rlfresh':'rl','right':'right'}.get(arm,'all')
    f,c=cmdfile(d,task,agent,seed,arm,na,nb); open(f+'.soar','w').write(c)
    with open(f,'w') as o:
        try: subprocess.run([T.SOAR],stdin=open(f+'.soar'),stdout=o,stderr=subprocess.STDOUT,timeout=T.LIMIT)
        except subprocess.TimeoutExpired: pass
    raw=open(f,errors='replace').read(); i=raw.find('SWAPPED')
    if SWAP[arm] is None: i=0
    open(f+'.b','w').write(raw[i:] if i>=0 else ''); return j[:3],T.parse(f+'.b')
SWAP['right']=None
P=[('grid-puzzles/five-puzzle','grid-puzzles/eight-puzzle'),('block-puzzles/tower-of-hanoi','block-puzzles/tower-of-hanoi-4'),('block-puzzles/tower-of-hanoi-4','block-puzzles/tower-of-hanoi-5')]
def run_bigger(j):
    A,B,arm,seed,na,nb,d=j; an,bn=os.path.basename(A),os.path.basename(B)
    a=rules_text(A).replace(an,'the-puzzle'); b=rules_text(B).replace(bn,'the-puzzle'); f=f'{d}/{bn}.{arm}.{seed}'
    lib=re.sub(r"^source ",f"source {T.LIB}/",open(T.LIB+'/all.soar').read(),flags=re.M)
    ag='right' if arm=='right' else 'all'
    for x,t in (('A',a),('B',b)): open(f'{f}.{x}.soar','w').write(t); open(f'{f}.{x}s.soar','w').write(T.shim(t,ag))
    names=lambda t:{n for n,_ in T.rules(t)}
    gone=(names(a)|names(T.shim(a,ag)))-(names(b)|names(T.shim(b,ag)))
    head=f"decide srand {seed}\ntrace 0\n{lib}\n"; go="run\ninit-soar\n"; src=f"source {f}.B.soar\nsource {f}.Bs.soar\n"
    c=head+src+go*nb if arm!='all' else head+f"source {f}.A.soar\nsource {f}.As.soar\n"+go*na+"echo SWAP\n"+''.join(f"excise {n}\n" for n in gone)+src+"echo SWAPPED\n"+go*nb
    open(f+'.soar','w').write(c)
    with open(f,'w') as o:
        try: subprocess.run([T.SOAR],stdin=open(f+'.soar'),stdout=o,stderr=subprocess.STDOUT,timeout=T.LIMIT)
        except subprocess.TimeoutExpired: pass
    raw=open(f,errors='replace').read(); i=raw.find('SWAPPED') if arm=='all' else 0
    open(f+'.b','w').write(raw[i:] if i>=0 else ''); return j[1:4],T.parse(f+'.b')
def show(name,a,r):
    al=[e for x in r for e in x]; r=[x for x in r if x]
    if not al: print('%-20s %-8s nothing'%(name,a)); return
    print('%-20s %-8s tries %4.1f goals %3.0f%% actions %6.1f decisions %7.0f | first try %6.1f %7.0f'%(name,a,len(al)/len(r),100*sum(e[1]>0 for e in al)/len(al),st.mean(e[0] for e in al),st.mean(e[2] for e in al),st.mean(x[0][0] for x in r),st.mean(x[0][2] for x in r)),flush=True)

if __name__=='__main__':
    kind,d,(seeds,na,nb)=sys.argv[1],os.path.abspath(sys.argv[2]),map(int,sys.argv[3:6]); os.makedirs(d,exist_ok=True)
    with cf.ThreadPoolExecutor(int(os.environ.get('JOBS',4))) as ex:
        if kind=='bigger':
            res=dict(ex.map(run_bigger,[(A,B,a,s,na,nb,d) for A,B in P for a in ('right','none','all') for s in range(1,seeds+1)]))
            ts,arms=[B for _,B in P],['right','none','all']
        else:
            ts,arms=sys.argv[6].split(','),['right','none','all','model','rules','rlfresh','rlonly']
            START={(t,s):new_start(t,rules_text(t),s) for t in ts for s in range(1,seeds+1)}
            res=dict(ex.map(run,[(t,a,s,na,nb,d) for t in ts for a in arms for s in range(1,seeds+1)]))
    for t in ts:
        for a in arms: show(os.path.basename(t),a,[res[t,a,s] for s in range(1,seeds+1)])
