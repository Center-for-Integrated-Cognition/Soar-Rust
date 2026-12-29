#!/usr/bin/env python3
"""The two impasses together (docs/confidence.md): uncertain, and after a failed expectation.
The task is that of attend.py. The model is right: 0 = none, 1 = for both operators, 2 = for `a`.

usage: both.py SOAR SEEDS TRIALS
"""
import sys, re, os, subprocess, itertools, tempfile
os.environ.setdefault('CHUNK', 'chunk always')     # (what the substate works out has to be learned)
import attend as A
from concurrent.futures import ThreadPoolExecutor
SOAR,S,N=sys.argv[1],int(sys.argv[2]),int(sys.argv[3])
def agent(seed,noise,task,imp,exp,model):
    t,w=A.agent(seed,noise,task,'attend2' if exp else 'general')
    o=[t, f"decide confidence impasse {'on' if imp else 'off'}"]
    if model:
        o.append("""sp {eval*elaborate (state <s> ^impasse uncertain ^superstate <ss>) (<ss> ^name t ^thing <i>) --> (<s> ^name eval ^thing <i> ^top <ss>)}
sp {eval*propose*imagine (state <s> ^name eval ^item <i> -^roll) (<i> ^name << use-a use-MB >>) --> (<s> ^operator <o> + =) (<o> ^name imagine ^item <i>) }
sp {eval*apply*imagine (state <s> ^name eval ^operator <o>) (<o> ^name imagine ^item <i>) --> (<s> ^roll <r>) (<r> ^item <i> ^n (+ 1 (rand-int 99)))}
sp {eval*return (state <s> ^name eval ^roll <r> ^top <ss>) (<r> ^item <i> ^value <v>) (<ss> ^operator <i> +) --> (<ss> ^operator <i> = <v>)}
sp {eval*propose*next (state <s> ^name eval ^roll <r>) (<r> ^value) --> (<s> ^operator <o> +) (<o> ^name next ^roll <r>)}
sp {eval*apply*next (state <s> ^name eval ^operator <o> ^roll <r>) (<o> ^name next) --> (<s> ^roll <r> -)}""")
        for op,(f,wins) in list(w.items())[:1 if model==2 else 2]:
            for c in itertools.product(range(A.NV),repeat=task):
                q=100-noise if c in wins else noise
                test=' '.join(f'^f{a} {b}' for a,b in zip(f,c))
                for v,cmp in ((1.0,'<='),(0.0,'>')):
                    o.append(f"sp {{model*{op}*{'*'.join(map(str,c))}*{int(v)} (state <s> ^name eval ^thing <i> ^roll <r>) (<i> {test}) (<r> ^item <a> ^n {cmp} {q}) (<a> ^name use-{op}) --> (<r> ^value {v})}}")
    o=[x.replace('MB','a' if model==2 else 'b') for x in o]
    return '\n'.join(o)+'\n',w
def run(a):
    seed,noise,task,imp,exp,model=a
    t,w=agent(*a); fn=tempfile.mktemp(suffix='.soar'); open(fn,'w').write(t)
    st=f"sp {{stop0 (state <s> ^superstate nil ^world.hidden <h>) (<h> ^trial {N} ^outcome) --> (interrupt)}}"
    st0=st.replace('stop0','stop1').replace(str(N),str(N-N//5))
    p=subprocess.run([SOAR],input=f"source {fn}\n{st0}\nrun\ndecide confidence\nexcise stop1\n{st}\nrun\ndecide confidence\nstats\nquit\n",capture_output=True,text=True,timeout=900); out=p.stdout
    rg=[]
    for t,*x in re.findall(r'^T (\w)'+r' +(\d)'*A.NF,out,re.M):
        pr={o:(100-noise if tuple(int(x[k]) for k in f) in wins else noise)/100 for o,(f,wins) in w.items()}; rg.append(max(pr.values())-pr[t])
    assert len(rg)>=N-1,(a,len(rg),out[-600:],p.returncode)
    os.remove(fn)
    u=[int(x) for x in re.findall(r'Uncertain impasses: (\d+)',out)]; f=[int(x) for x in re.findall(r'Failed expectations: (\d+)',out)]
    k=N//5
    return sum(rg[:k])/k,sum(rg[-k:])/k,int(re.search(r'(\d+) decisions',out)[1])/len(rg),u[-1],u[-1]-u[0],f[-1],f[-1]-f[0],int(re.search(r'(\d+) chunks',out)[1])
print('task noise model unc exp | regret first last | dec/trial | uncertain last | failed last | chunks')
for task in (1,2):
  for noise in (0,20):
    for model in (0, 1, 2):
      for imp,exp in ((0,0),(1,0),(0,1),(1,1)):
        if model and not imp:
            continue
        with ThreadPoolExecutor(4) as ex: r=list(ex.map(run,[(s,noise,task,imp,exp,model) for s in range(1,S+1)]))
        m=[sum(x[i] for x in r)/S for i in range(8)]
        print(task,noise,model,imp,exp,'|',*(f'{x:.3f}' for x in m[:2]),f'| {m[2]:.2f} |',*(round(x) for x in m[3:]),flush=True)
