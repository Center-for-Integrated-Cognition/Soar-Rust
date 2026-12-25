#!/usr/bin/env python3
"""Which properties should RL rules test? The library `library/attend.soar` against RL rules
written in advance (docs/confidence.md, "After a failed expectation").

A thing with NF properties of 3 values each comes up, and the agent picks one of two operators.
Whether one pays 1 or 0 depends on one property, or on two together, which differ by operator.
The agent has one RL rule for each operator, which tests nothing else.

  general  only these rules
  all      a template for every property from the start (task 2: for every pair too)
  told     a template for just the properties that matter
  attend1  the library, one property at a time
  attend2  the library, up to two together

usage: attend.py SOAR [seeds] [trials]   (env NF=6, NOISE=0,20, TASK=1,2, KINDS=...)
"""
import itertools, os, random, re, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor

HERE = os.path.dirname(os.path.abspath(__file__))
LIB = os.environ.get('LIB') or os.path.join(HERE, '../../library/attend.soar')
NF, NV, OPS = int(os.environ.get('NF', '6')), 3, 'ab'


def world(seed, task):
    r = random.Random(seed)
    w = {}
    for o in OPS:
        fs = r.sample(range(NF), task)
        cells = list(itertools.product(range(NV), repeat=task))
        n = r.choice([1, 2]) if task == 1 else r.choice([4, 5])
        w[o] = (fs, set(r.sample(cells, n)))
    return w


def agent(seed, noise, task, kind):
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
    if kind.startswith('attend'):
        o += ['decide confidence expectation on', f'source {LIB}',
              f'sp {{t*limit (state <s> ^name t) --> (<s> ^attend-limit {kind[6:]})}}']
    for t, (f, wins) in w.items():
        for c in itertools.product(range(NV), repeat=task):
            q = 100 - noise if c in wins else noise
            test = ' '.join(f'^f{a} {b}' for a, b in zip(f, c))
            for g, cmp in ((1, '<='), (0, '>')):
                o.append(f"sp {{t*out*{t}*{'*'.join(map(str, c))}*{g} (state <s> ^operator <o> ^thing <i> ^world.hidden <h>) (<o> ^name use ^is {t}) (<i> {test} {fv}) (<h> ^roll {cmp} {q}) --> (write (crlf) |T {t} | {fw}) (<h> ^outcome {g})}}")
    sets = []
    if kind == 'all':
        sets = [('<x>', c) for n in range(1, task + 1) for c in itertools.combinations(range(NF), n)]
    elif kind == 'told':
        sets = [(t, tuple(sorted(f))) for t, (f, _) in w.items()]
    for t, c in sets:
        o.append(f"sp {{tmpl*{t.strip('<>')}*{'*'.join(map(str, c))} :template (state <s> ^name t ^operator <o> + ^thing <i>) (<o> ^name use ^is {t}) (<i> {' '.join(f'^f{k} <v{k}>' for k in c)}) --> (<s> ^operator <o> = 0.0)}}")
    return '\n'.join(o) + '\n', w


def run(a):
    soar, seed, noise, task, kind, n = a
    txt, w = agent(seed, noise, task, kind)
    with tempfile.NamedTemporaryFile('w', suffix='.soar', delete=False) as f:
        f.write(txt)
    stop = '\n'.join(f'sp {{stop{k} (state <s> ^superstate nil ^world.hidden <h>) (<h> ^trial {t} ^outcome) --> (interrupt)}}\nrun\ndecide confidence\nexcise stop{k}'
                     for k, t in enumerate((n - n // 5, n)))
    p = subprocess.run([soar], input=f'source {f.name}\n{stop}\nstats\nquit\n', capture_output=True, text=True, timeout=3000)
    os.unlink(f.name)
    out = p.stdout
    rg = []
    for t, *x in re.findall(r'^T (\w)' + r' +(\d)' * NF, out, re.M):
        pr = {o: (100 - noise if tuple(int(x[k]) for k in f) in wins else noise) / 100 for o, (f, wins) in w.items()}
        rg.append(max(pr.values()) - pr[t])
    im = [tuple(map(int, m)) for m in re.findall(r'Failed expectations: (\d+) impasses, (\d+)', out)]
    num = lambda e: int(re.search(e, out).group(1).replace(',', ''))
    assert len(rg) >= n - 1, (len(rg), p.returncode, out[-2000:], p.stderr[-500:])
    k = n // 5
    return (sum(rg[:k]) / k, sum(rg[-k:]) / k, sum(rg), num(r'(\d+) decisions') / len(rg), im[-1][0], im[-1][1],
            im[-1][0] - im[0][0], num(r'(\d+) chunks'), float(re.search(r'([\d.]+) kernel CPU|Kernel CPU Time:\s+([\d.]+)', out).group(1) or 0) if 'kernel CPU' in out else 0)


if __name__ == '__main__':
    soar, seeds, n = sys.argv[1], int((sys.argv + ['10'])[2]) if len(sys.argv) > 2 else 10, int(sys.argv[3]) if len(sys.argv) > 3 else 2000
    ints = lambda v, d: [int(x) for x in os.environ.get(v, d).split(',')]
    print(f'{NF} properties, {n} trials, {seeds} seeds. Regret: what the best operator pays on average, less the one taken')
    print('task noise kind     regret:first-fifth last-fifth total  decisions/trial  impasses nothing-new in-last-fifth  chunks')
    for task in ints('TASK', '1,2'):
        for noise in ints('NOISE', '0,20'):
            for kind in os.environ.get('KINDS', 'general,all,told,attend1,attend2').split(','):
                with ThreadPoolExecutor(os.cpu_count()) as ex:
                    r = list(ex.map(run, [(soar, s, noise, task, kind, n) for s in range(1, seeds + 1)]))
                m = [sum(x[i] for x in r) / seeds for i in range(9)]
                print(f'{task:4} {noise:5} {kind:8} {m[0]:18.3f} {m[1]:10.3f} {m[2]:5.0f} {m[3]:16.2f} {m[4]:9.0f} {m[5]:11.0f} {m[6]:13.0f} {m[7]:7.0f}', flush=True)
