import sys,glob,os,math,statistics as st
sys.path.insert(0,os.path.dirname(os.path.dirname(os.path.abspath(__file__)))); import tasks as T
d=sys.argv[1]; n=int(sys.argv[2]); base=sys.argv[3]; ag=sys.argv[4] if len(sys.argv)>4 else 'all'
def g(xs): l=[math.log(x) for x in xs]; return '%.2f (x/ %.2f)'%(math.exp(st.mean(l)),math.exp(st.stdev(l)/len(l)**.5))
R={}
for f in glob.glob(d+'/*.[RD].*.[1-9]'):
    b=os.path.basename(f).split('.'); t,m,a,s=b[0],b[1],b[2],b[-1]; h='.'.join(b[3:-1])
    if a==ag: R[t,m,h,s]=T.parse(f)
ts=sorted({k[0] for k in R}); hs=sorted({k[2] for k in R}); S=sorted({k[3] for k in R})
for m in 'RD':
    for h in hs:
        if h==base: continue
        c={x:[] for x in ('goals','a1','d1','a','d')}
        for t in ts:
            A=[R.get((t,m,h,s),[]) for s in S]; B=[R.get((t,m,base,s),[]) for s in S]
            if not any(A) or not any(B): continue
            c['goals'].append(100*(sum(e[1]>0 for x in A for e in x)-sum(e[1]>0 for x in B for e in x))/(n*len(S)))
            k=[min(len(x),len(y)) for x,y in zip(A,B)]   # (the tries that both had)
            if not sum(k): continue
            q=lambda X,i:sum(e[i] for x,j in zip(X,k) for e in x[:j])+1
            c['a'].append(q(A,0)/q(B,0)); c['d'].append(q(A,2)/q(B,2)); k=[min(1,j) for j in k]; c['a1'].append(q(A,0)/q(B,0)); c['d1'].append(q(A,2)/q(B,2))
        print(m,h,'tasks',len(c['a']),'goals %+.1f (%.1f)'%(st.mean(c['goals']),st.stdev(c['goals'])/len(c['goals'])**.5),'actions',g(c['a']),'decisions',g(c['d']),'| try 1 actions',g(c['a1']),'decisions',g(c['d1']))
