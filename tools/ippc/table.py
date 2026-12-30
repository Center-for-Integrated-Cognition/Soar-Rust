# A table version of the agent, to see which part of the one-step records matters. emu.py SEEDS PROBLEMS MODE...
import sys,os,math,random,collections,time,concurrent.futures as cf
sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
import rddl, baselines
G=.9
def agent(m,seed,mode,eps=.1,sims=10,E=30):
    shift,unit=m.scale(G,10); rng=random.Random(seed); w=baselines.World(m,shift,unit,rng); A=len(m.actions); H=m.horizon
    kind,*o=mode.split(':'); hh=float(o[0]) if o else 0; lam=float(o[1]) if len(o)>1 else .8
    Q={};N={};V2={};Rec={}
    def new(s):
        if s not in Q:
            Q[s]=[(m.step_model(s,a)[1]-shift)/unit for a in range(A)]; N[s]=[0]*A; V2[s]=[0.]*A; Rec[s]=[{} for _ in range(A)]
    def upd(s,a,target):
        N[s][a]+=1; n=N[s][a]; d=target-Q[s][a]; al=(hh+1)/(hh+n)
        if n>1: V2[s][a]+=(d*d/(1+1/(n-1))-V2[s][a])/(n-1)
        Q[s][a]+=al*d
    def cont(s):
        q=Q[s]; n=N[s]; v=[(V2[s][a]*(n[a]-1)+1)/n[a]*(hh+1)/(hh+n[a]) if n[a] else 1e9 for a in range(A)]
        b=max(range(A),key=lambda a:q[a]); return [a for a in range(A) if a==b or q[b]-q[a]<2*math.sqrt(v[a]+v[b])+.0]
    def greedy(s):
        q=Q[s]; mx=max(q); c=[a for a in range(A) if q[a]>=mx-1e-12]; mn=min(N[s][a] for a in c); return rng.choice([a for a in c if N[s][a]==mn])
    def learn(path):
        # path: [(s,a,r)], ends at the horizon
        T=len(path)
        if kind=='td':
            for t,(s,a,r) in enumerate(path): upd(s,a,r+(G*max(Q[path[t+1][0]]) if t+1<T else 0))
        elif kind=='back':           # the same one-step targets, last step first
            for t in range(T-1,-1,-1):
                s,a,r=path[t]; upd(s,a,r+(G*max(Q[path[t+1][0]]) if t+1<T else 0))
        elif kind in('lam','clip'):  # lambda returns; clip: a loss only as far as no other operator would have done better
            g=0
            for t in range(T-1,-1,-1):
                s,a,r=path[t]
                if t+1<T:
                    s2,a2=path[t+1][:2]; q2=Q[s2]; mx=max(q2)
                    if kind=='clip': g=max(g,max([q2[b] for b in range(A) if b!=a2]) if A>1 else g)
                    elif q2[a2]<mx-1e-9: g=mx
                    g=r+G*((1-lam)*mx+lam*g)
                else: g=r
                path[t]=(s,a,r,g)
            for s,a,r,g in path: upd(s,a,g)
        elif kind=='rec':            # one-step records, worked out again with present values, last step first
            for t in range(T-1,-1,-1):
                s,a,r=path[t]; s2=path[t+1][0] if t+1<T else None
                d=Rec[s][a]; c=d.setdefault(s2,[0,0.]); c[0]+=1; c[1]+=r; N[s][a]+=1; n=N[s][a]
                x=[(c[0],c[1]/c[0]+(G*max(Q[k]) if k is not None else 0)) for k,c in d.items()]
                q=sum(a*b for a,b in x)/n; Q[s][a]=q; V2[s][a]=sum(a*(b-q)**2 for a,b in x)/max(1,n-1)
    log=[]
    for e in range(E):
        s=m.init; real=[]
        for k in range(H):
            new(s)
            for _ in range(sims):
                c=cont(s)
                if len(c)<2: break
                x=s; a=rng.choice(c); p=[]
                for j in range(k,H):
                    if j>k: new(x); a=greedy(x)
                    y,r=w.step(x,a); p.append((x,a,r)); x=y
                learn(p)
            a=rng.choice(cont(s)) if rng.random()<eps else greedy(s)
            log.append((k,a,s)); y,r=w.step(s,a); real.append((s,a,r)); s=y
        learn(real)
    return log
def job(j):
    p,s,mode=j; d,y,i=p.rsplit('-',2); m,x=rddl.problem(int(y),d,int(i)); L=agent(m,s,mode); H=m.horizon; span=x['best']-max(x['random'],x['noop'])
    return p,mode,1-sum(float((q:=x['Q'][H-n][x['ids'][st]]).max()-q[a]) for n,a,st in L)/30/span
if __name__=='__main__':
    S=int(sys.argv[1]); P=sys.argv[2].split(','); M=sys.argv[3:]; R=collections.defaultdict(list)
    with cf.ProcessPoolExecutor(4) as e:
        for p,md,v in e.map(job,[(p,s,md) for p in P for md in M for s in range(1,S+1)]): R[p,md].append(v)
    print('%-26s'%'',*['%12s'%x for x in M])
    for p in P: print('%-26s'%p,*['%12.2f'%(sum(R[p,x])/S) for x in M])
    print('%-26s'%'ALL',*['%12.2f'%(sum(sum(R[p,x])/S for p in P)/len(P)) for x in M])
