#!/usr/bin/env python3
"""The uncertain impasse with no model, a right one, and a model of one operator of two (docs/confidence.md).

A thing with NF properties of 3 values each comes up, and the agent picks one of two operators.
Whether one pays 1 or 0 depends on one property (task 1), or on two together (task 2), which differ by operator;
noise is the share of the payoffs that are flipped. The agent has one RL rule for each operator, which tests nothing else.
Model: 0 = none, 1 = for both operators, 2 = for `a`.

usage: partial.py SOAR SEEDS TRIALS
"""
import itertools, os, random, re, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor

SOAR, S, N = sys.argv[1], int(sys.argv[2]), int(sys.argv[3])
NF, NV, OPS = 6, 3, "ab"
os.environ.setdefault("CHUNK", "chunk always")  # (what the substate works out has to be learned)


def world(seed, task):
    r = random.Random(seed)
    w = {}
    for o in OPS:
        fs = r.sample(range(NF), task)
        cells = list(itertools.product(range(NV), repeat=task))
        n = r.choice([1, 2]) if task == 1 else r.choice([4, 5])
        w[o] = (fs, set(r.sample(cells, n)))
    return w


def base(seed, noise, task):
    w = world(seed, task)
    fs = ' '.join(f'^f{k} (rand-int {NV - 1})' for k in range(NF))
    fv = ' '.join(f'^f{k} <x{k}>' for k in range(NF))
    fw = '| |'.join(f' <x{k}> ' for k in range(NF))
    chunk = os.environ.get('CHUNK', 'chunk only')
    o = [f"""decide srand {seed}
trace 0
{chunk}
rl -s learning on
rl -s decay-mode exp
rl -s temporal-extension off
rl -s discount-rate 0
decide indifferent-selection --epsilon-greedy
chunk allow-uncertain-operators confident
sp {{t*init (state <s> ^superstate nil) --> (<s> ^name t ^world <w>) (<w> ^hidden.trial 0)}}
sp {{t*deal*first (state <s> ^name t -^thing) --> (<s> ^operator.name deal)}}
sp {{t*deal (state <s> ^name t ^world.hidden.outcome) --> (<s> ^operator.name deal)}}
sp {{t*deal*rm (state <s> ^operator.name deal ^thing <i>) --> (<s> ^thing <i> -)}}
sp {{t*deal*rm2 (state <s> ^operator.name deal ^world.hidden <h>) (<h> ^outcome <i>) --> (<h> ^outcome <i> -)}}
sp {{t*use (state <s> ^name t ^thing <i> ^world.hidden <h>) (<h> -^outcome) --> (<s> ^operator <a> + ^operator <b> +) (<a> ^name use ^is a) (<b> ^name use ^is b)}}
sp {{t*rl*a (state <s> ^name t ^operator <o> +) (<o> ^name use ^is a) --> (<s> ^operator <o> = 0.0)}}
sp {{t*rl*b (state <s> ^name t ^operator <o> +) (<o> ^name use ^is b) --> (<s> ^operator <o> = 0.0)}}
sp {{t*reward (state <s> ^name t ^world.hidden.outcome <v> ^reward-link <r>) --> (<r> ^reward.value <v>)}}
sp {{t*deal*new (state <s> ^operator.name deal ^world.hidden <h>) (<h> ^trial <t>) --> (<s> ^thing <i>) (<h> ^trial <t> - ^trial (+ <t> 1) ^roll (+ 1 (rand-int 99))) (<i> {fs})}}
sp {{t*deal*roll (state <s> ^operator.name deal ^world.hidden <h>) (<h> ^roll <r>) --> (<h> ^roll <r> -)}}"""]
    for t, (f, wins) in w.items():
        for c in itertools.product(range(NV), repeat=task):
            q = 100 - noise if c in wins else noise
            test = ' '.join(f'^f{a} {b}' for a, b in zip(f, c))
            for g, cmp in ((1, '<='), (0, '>')):
                o.append(f"sp {{t*out*{t}*{'*'.join(map(str, c))}*{g} (state <s> ^operator <o> ^thing <i> ^world.hidden <h>) (<o> ^name use ^is {t}) (<i> {test} {fv}) (<h> ^roll {cmp} {q}) --> (write (crlf) |T {t} | {fw}) (<h> ^outcome {g})}}")
    return '\n'.join(o) + '\n', w


def agent(seed, noise, task, model):
    t, w = base(seed, noise, task)
    o=[t, "decide confidence impasse on"]
    if model:
        o.append("""sp {eval*elaborate (state <s> ^impasse uncertain ^superstate <ss>) (<ss> ^name t ^thing <i>) --> (<s> ^name eval ^thing <i> ^top <ss>)}
sp {eval*propose*imagine (state <s> ^name eval ^item <i> -^roll) (<i> ^is << a MB >>) --> (<s> ^operator <o> + =) (<o> ^name imagine ^item <i>) }
sp {eval*apply*imagine (state <s> ^name eval ^operator <o>) (<o> ^name imagine ^item <i>) --> (<s> ^roll <r>) (<r> ^item <i> ^n (+ 1 (rand-int 99)))}
sp {eval*return (state <s> ^name eval ^roll <r> ^top <ss>) (<r> ^item <i> ^value <v>) (<ss> ^operator <i> +) --> (<ss> ^operator <i> = <v>)}
sp {eval*propose*next (state <s> ^name eval ^roll <r>) (<r> ^value) --> (<s> ^operator <o> +) (<o> ^name next ^roll <r>)}
sp {eval*apply*next (state <s> ^name eval ^operator <o> ^roll <r>) (<o> ^name next) --> (<s> ^roll <r> -)}""")
        for op,(f,wins) in list(w.items())[:1 if model==2 else 2]:
            for c in itertools.product(range(NV),repeat=task):
                q=100-noise if c in wins else noise
                test=' '.join(f'^f{a} {b}' for a,b in zip(f,c))
                for v,cmp in ((1.0,'<='),(0.0,'>')):
                    o.append(f"sp {{model*{op}*{'*'.join(map(str,c))}*{int(v)} (state <s> ^name eval ^thing <i> ^roll <r>) (<i> {test}) (<r> ^item <a> ^n {cmp} {q}) (<a> ^is {op}) --> (<r> ^value {v})}}")
    o=[x.replace('MB','a' if model==2 else 'b') for x in o]
    return '\n'.join(o)+'\n',w
def run(a):
    seed, noise, task, model = a
    t,w=agent(*a); fn=tempfile.mktemp(suffix='.soar'); open(fn,'w').write(t)
    st=f"sp {{stop0 (state <s> ^superstate nil ^world.hidden <h>) (<h> ^trial {N} ^outcome) --> (interrupt)}}"
    st0=st.replace('stop0','stop1').replace(str(N),str(N-N//5))
    p=subprocess.run([SOAR],input=f"source {fn}\n{st0}\nrun\ndecide confidence\nexcise stop1\n{st}\nrun\ndecide confidence\nstats\nquit\n",capture_output=True,text=True,timeout=900); out=p.stdout
    rg=[]
    for t,*x in re.findall(r'^T (\w)'+r' +(\d)'*NF,out,re.M):
        pr={o:(100-noise if tuple(int(x[k]) for k in f) in wins else noise)/100 for o,(f,wins) in w.items()}; rg.append(max(pr.values())-pr[t])
    assert len(rg)>=N-1,(a,len(rg),out[-600:],p.returncode)
    os.remove(fn)
    u=[int(x) for x in re.findall(r'Uncertain impasses: (\d+)',out)]
    k=N//5
    return sum(rg[:k])/k,sum(rg[-k:])/k,int(re.search(r'(\d+) decisions',out)[1])/len(rg),u[-1],u[-1]-u[0],int(re.search(r'(\d+) chunks',out)[1])
print("task noise model | regret, first and last fifth | decisions for each trial | uncertain impasses, all and in the last fifth | chunks")
for task in (1, 2):
    for noise in (0, 20):
        for model in (0, 1, 2):
            with ThreadPoolExecutor(4) as ex:
                r = list(ex.map(run, [(s, noise, task, model) for s in range(1, S + 1)]))
            m = [sum(x[i] for x in r) / S for i in range(6)]
            print(task, noise, model, "|", *(f"{x:.3f}" for x in m[:2]), f"| {m[2]:.2f} |", *(round(x) for x in m[3:]), flush=True)
