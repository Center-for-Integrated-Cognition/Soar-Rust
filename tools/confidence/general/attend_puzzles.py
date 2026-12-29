#!/usr/bin/env python3
"""library/attend.soar in puzzles, RL alone (no lookahead, no model); docs/confidence.md, "In puzzles".

usage: attend_puzzles.py OUT SEEDS TRIES TASKS

Agents: exact (an RL rule for each whole situation), general (one for each operator), attend (general, and more
specific ones after failed expectations), both (exact and attend).
Environment: ROSIE and SOAR_RUST as for tasks.py, LIMIT (seconds a run), AGENTS, SEED0 (first seed),
MODES R (the same start each try) or D (another one), MARGIN (0.1), PROPS (properties put together, 1),
PART (size of a reward for each part of the goal: the change of a potential, discount 0.9),
EXTRA (a command after the library, as `excise attend*elaborate*property*relation`).
A>B for a task: first A, then B; NA tries at A.
"""
import sys,os,re,subprocess,concurrent.futures as cf,statistics as st,math
HERE=os.path.dirname(os.path.abspath(__file__)); sys.path[:0]=[os.path.dirname(HERE),HERE]; import transfer as S,tasks as T,learn as L
MARGIN=os.environ.get('MARGIN','0.1'); LIMITP=os.environ.get('PROPS','1'); NA=int(os.environ.get('NA',0)); S0=int(os.environ.get('SEED0',1))
def sh(text,ag):
    s=T.shim(text,'rl'); name=re.search(r"\(<s> \^name (\S+)\s+\^(?:environment none\s+\^)?desireds",text).group(1)
    t=re.findall(r"(?m)^sp \{rl\*(\S+) :template.*$",s)
    if ag in('general','attend'): s=re.sub(r"(?m)^sp \{rl\*\S+ :template.*$","",s)
    if ag!='exact': s+=''.join(f"\nsp {{general*{o} (state <s> ^name {name} ^operator <o> +) (<o> ^name {o} ^action-handle) --> (<s> ^operator <o> = 0.0)}}" for o in t)
    if ag in('attend','both'): s+=f"\nsp {{shim*limit (state <s> ^name {name}) --> (<s> ^attend-limit {LIMITP})}}"
    c=os.environ.get('PART')
    if c: s+=f'''
sp {{part*known (state <s> ^name {name} ^superstate nil ^operator <o> ^desireds.achieved <d>) (<o> ^action-handle) -(<s> ^seen <o>) --> (<s> ^known <d>)}}
sp {{part*unknown (state <s> ^name {name} ^superstate nil ^operator <o> ^known <d> ^desireds <ds>) (<o> ^action-handle) -(<s> ^seen <o>) -(<ds> ^achieved <d>) --> (<s> ^known <d> -)}}
sp {{part*seen (state <s> ^name {name} ^superstate nil ^operator <o>) (<o> ^action-handle) -(<s> ^seen <o>) --> (<s> ^seen <o>)}}
sp {{part*seen*old (state <s> ^name {name} ^superstate nil ^operator <o> ^seen {{ <x> <> <o> }}) (<o> ^action-handle) --> (<s> ^seen <x> -)}}
sp {{part*reached (state <s> ^name {name} ^superstate nil ^seen ^desireds.achieved <d> ^reward-link <r>) -(<s> ^known <d>) --> (<r> ^reward <x>) (<x> ^value {0.9*float(c)})}}
sp {{part*held (state <s> ^name {name} ^superstate nil ^seen ^known <d> ^desireds.achieved <d> ^reward-link <r>) --> (<r> ^reward <x>) (<x> ^value -{0.1*float(c)})}}
sp {{part*lost (state <s> ^name {name} ^superstate nil ^seen ^known <d> ^desireds <ds> ^reward-link <r>) -(<ds> ^achieved <d>) --> (<r> ^reward <x>) (<x> ^value -{c})}}
'''
    return s
def run(j):
    pair,m,ag,seed,n,d=j; ab=pair.split('>'); f=f"{d}/{'_'.join(map(os.path.basename,ab))}.{m}.{ag}.{seed}"
    lib='\n'.join(l for l in open(T.LIB+'/all.soar').read().splitlines() if not re.search(r"^epmem|impasse on|^source (?!rewards)",l)); lib=re.sub(r"^source ",f"source {T.LIB}/",lib,flags=re.M)
    c=f"decide srand {seed}\ntrace 0\n{lib}\n"
    if ag in('attend','both'): c+=f"decide confidence expectation on\ndecide confidence margin {MARGIN}\nsource {T.LIB}/attend.soar\n{os.environ.get('EXTRA','')}\n"
    prev=set()
    for w,t in enumerate(ab):
        x=S.rules_text(t); bn=os.path.basename(t)
        if len(ab)>1: x=x.replace(bn,'the-puzzle')
        s=sh(x,ag); open(f'{f}.{w}.r.soar','w').write(x); open(f'{f}.{w}.s.soar','w').write(s); nm={a for a,_ in T.rules(x)}|{a for a,_ in T.rules(s)}
        keep={a for a in nm if a.startswith('general*')}&prev   # (what they learned stays)
        if prev: s=''.join(l+'\n' for l in s.splitlines() if not any(l.startswith('sp {'+k+' ') for k in keep)); open(f'{f}.{w}.s.soar','w').write(s)
        c+=''.join(f'excise {a}\n' for a in sorted(prev-nm))+('echo SWAPPED\n' if prev else '')+f"source {f}.{w}.r.soar\nsource {f}.{w}.s.soar\n"; prev=nm
        for i in range(NA if NA and w<len(ab)-1 else n):
            if m=='D':
                open(f'{f}.{w}.{i}.soar','w').write(L.INIT.search(S.slots_text(S.rules_text(t),START[t,seed,i])).group(0).replace(bn,'the-puzzle' if len(ab)>1 else bn)+'\n'); c+=f"source {f}.{w}.{i}.soar\n"
            c+="run\ninit-soar\n"
    c+="decide confidence\nprint --chunks --full\nprint --rl --full\n"; open(f+'.soar','w').write(c)
    with open(f,'w') as o:
        try: subprocess.run([T.SOAR],stdin=open(f+'.soar'),stdout=o,stderr=subprocess.STDOUT,timeout=T.LIMIT)
        except subprocess.TimeoutExpired: pass
    raw=open(f,errors='replace').read(); i=raw.rfind('SWAPPED') if len(ab)>1 else 0; open(f+'.b','w').write(raw[i:] if i>=0 else '')
    e=re.search(r"Failed expectations: (\d+) impasses, (\d+)",raw); return j[:4],(T.parse(f+'.b'),int(e.group(1)) if e else -1)
if __name__=='__main__':
    d,seeds,n,ts=sys.argv[1],int(sys.argv[2]),int(sys.argv[3]),sys.argv[4].split(','); modes=os.environ.get('MODES','R,D').split(','); ags=os.environ.get('AGENTS','exact,general,attend,both').split(',')
    os.makedirs(d,exist_ok=True); rng=range(S0,S0+seeds)
    ND=min(max(n,NA),int(os.environ.get('STARTS','1000')))
    with cf.ThreadPoolExecutor(4) as ex:
        ks=[(t,s,i) for p in ts for t in p.split('>') for s in rng for i in range(ND) if 'D' in modes]; START=dict(zip(ks,ex.map(lambda k:L.start(k[0],S.rules_text(k[0]),k[1],k[2]),ks)))
        jobs=[(t,m,a,s,n,d) for t in ts for m in modes for a in ags for s in rng]; res=dict(ex.map(run,jobs))
    for t in ts:
        for m in modes:
            for a in ags:
                r=[res[t,m,a,s][0] for s in rng]; im=[res[t,m,a,s][1] for s in rng]; q=max(1,n//5); row=[]
                for lo,hi in ((0,q),(n-q,n)):
                    v=[st.mean(e[0] for e in x[lo:hi]) for x in r if len(x)>=hi]; g=[100*st.mean(e[1]>0 for e in x[lo:hi]) for x in r if len(x)>=hi]
                    row.append('%6.1f (%4.1f) %3.0f%%'%(st.mean(v),st.stdev(v)/len(v)**.5 if len(v)>1 else 0,st.mean(g)) if v else 'cut')
                print('%-26s %s %-8s tries %5.1f | first fifth: actions %s | last fifth: %s | impasses %5.0f'%('>'.join(os.path.basename(x)[:14] for x in t.split('>')),m,a,st.mean(len(x) for x in r),*row,st.mean(im)),flush=True)
