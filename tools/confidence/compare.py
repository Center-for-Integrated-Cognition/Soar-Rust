#!/usr/bin/env python3
"""Compare ways of using lookahead with RL (docs/confidence.md).

Usage: SOAR_RUST=target/release/soar-lite tools/confidence/compare.py OUT.json [TASK...]

WRONG=1 runs agents whose simulations are wrong: blackjack with the wrong cards, or walk (only for this)
with a chance of falling that is a little too small at every step. HANDS sets the blackjack episodes.

Every real decision is scored by its regret: the expected return it gives up against the best
operator, from an exact solution of the task (never shown to the agent). Reasoning is counted in
simulated episodes and in decision cycles.
"""
import collections, concurrent.futures as cf, functools, json, os, re, subprocess, sys, tempfile, time

HERE = os.path.dirname(os.path.abspath(__file__))
AG = os.path.join(HERE, "agents")
LIB = os.path.join(HERE, "..", "..", "library")
SOAR = os.environ.get("SOAR_RUST", "target/release/soar-lite")
SEEDS = int(os.environ.get("SEEDS", "5"))
EPISODES = {"blackjack": int(os.environ.get("HANDS", "5000")), "dice": 1000, "maze": 500}
if os.environ.get("WRONG"):
    EPISODES = {"blackjack": EPISODES["blackjack"], "walk": 3000}
GAMMA = {"walk": 1.0, "blackjack": 1.0, "dice": 1.0, "maze": 0.9}
FILES = {"walk": "walk.soar", "blackjack": "blackjack.soar", "dice": "dice.soar", "maze": "maze.soar"}

CARDS = [(c, (4 if c == 10 else 1) / 13) for c in range(1, 11)]


def add(p, ace, c):
    t = p + c
    if t <= 21:
        return (t + 10, True) if c == 1 and t <= 11 else (t, ace)
    return (t - 10, False) if ace else (None, False)


@functools.lru_cache(None)
def dealer(p, ace):
    if p >= 17:
        return {p: 1.0}
    out = collections.Counter()
    for c, w in CARDS:
        q, a = add(p, ace, c)
        for k, v in ({0: 1.0} if q is None else dealer(q, a)).items():
            out[k] += w * v
    return dict(out)


@functools.lru_cache(None)
def bj(p, ace, d):
    s = sum(w * ((p > k) - (p < k)) for k, w in dealer(*add(0, False, d)).items())
    h = 0
    for c, w in CARDS:
        q, a = add(p, ace, c)
        h += w * (-1 if q is None else max(bj(q, a, d).values()))
    return {"hit": h, "stand": s}


@functools.lru_cache(None)
def pig(p):
    roll = p / 20 if p > 400 else sum(max(pig(p + k).values()) for k in range(2, 7)) / 6
    return {"hold": p / 20, "roll": roll}


@functools.lru_cache(None)
def walk(p):
    go = {"go": 0.9 ** (6 - p)}
    return {"stop": 0.6, **go} if p == 0 else go


def solve_maze(g=0.9):
    D = {"north": (0, 1), "south": (0, -1), "east": (1, 0), "west": (-1, 0)}
    side = {"north": ("west", "east"), "south": ("west", "east"), "east": ("north", "south"), "west": ("north", "south")}
    end = {(4, 3): 1.0, (4, 2): -1.0}
    cells = [(x, y) for x in range(1, 5) for y in range(1, 4) if (x, y) != (2, 2)]
    go = lambda c, d: (c[0] + D[d][0], c[1] + D[d][1]) if (c[0] + D[d][0], c[1] + D[d][1]) in cells else c
    V = {c: 0.0 for c in cells}
    for _ in range(500):
        # (a move that ends at a terminal cell is rewarded at once)
        val = lambda c: end[c] if c in end else g * V[c]
        Q = {c: {d: 0.8 * val(go(c, d)) + 0.1 * sum(val(go(c, e)) for e in side[d]) for d in D} for c in cells if c not in end}
        for c in Q:
            V[c] = max(Q[c].values())
    return Q


MAZE = solve_maze()


def q_of(task, w):
    if task == "blackjack":
        return bj(int(w[0]), w[1] == "yes", int(w[2])), w[3]
    if task == "walk":
        return walk(int(w[0])), w[1]
    if task == "dice":
        return pig(int(w[0])), w[1]
    return MAZE[(int(w[0]), int(w[1]))], w[2]


def config(task, seed, kind, episodes, **o):
    """The commands for one run. `kind`: rl, every, once, uncertain."""
    text = open(os.path.join(AG, FILES[task])).read()
    if o.get("model") == "wrong" and task == "walk":
        for r in re.findall(r"sp \{walk\*(?:fall|step|arrive)\n.*?\n\n", text, re.S):
            sim = r.replace("^name walk", "^name walk ^superstate <> nil", 1).replace("< 10", "< 4").replace(">= 10", ">= 4").replace("\n", "*simulated\n", 1)
            text = text.replace(r, r.replace("^name walk", "^name walk ^superstate nil", 1) + sim)
    elif o.get("model") == "wrong":
        # simulated cards are 1 to 10 with equal chances: too few tens (blackjack only)
        for r in re.findall(r"sp \{blackjack\*(?:apply\*hit|dealer\*draw)\n.*?\n\n", text, re.S):
            real = r.replace("^name blackjack", "^name blackjack ^superstate nil", 1)
            sim = r.replace("^name blackjack", "^name blackjack ^superstate <> nil", 1).replace("(min 10 (+ 1 (rand-int 12)))", "(+ 1 (rand-int 9))").replace("\n", "*simulated\n", 1)
            text = text.replace(r, real + sim)
    c = [f"decide srand {seed}", "chunk never", "soar max-elaborations 1000", "trace 0"]
    files = [os.path.join(LIB, "rewards.soar"), os.path.join(AG, "measure.soar")]
    if kind != "rl":
        files.append(os.path.join(LIB, "lookahead.soar"))
    if kind in ("every", "once"):
        files.append(os.path.join(AG, "fixed-lookahead.soar"))
        text = re.sub(r"(:template\n    \(state <s> )", r"\1^thought yes ", text)
        c.append("sp {stats*tries (state <s> ^superstate nil ^stats <st>) --> (<st> ^tries %d)}" % o["tries"])
    if kind == "once":
        files.append(os.path.join(AG, "fixed-once.soar"))
    c += [f"source {f}" for f in files] + [text]
    c.append("sp {stats*limit (state <s> ^superstate nil ^stats <st>) --> (<st> ^limit %d)}" % episodes)
    c += ["rl -s learning on", "rl -s temporal-extension off", "rl -s learning-policy q-learning", f"rl -s discount-rate {GAMMA[task]}"]
    # (without traces the value of the far end takes hundreds of walks to reach the start)
    c += ["rl -s eligibility-trace-decay-rate 0.95"] if task == "walk" else []
    a = o.get("rate", "exp")
    c += [f"rl -s decay-mode {a}"] if isinstance(a, str) else [f"rl -s learning-rate {a}"]
    c += ["decide indifferent-selection --epsilon-greedy", f"decide indifferent-selection --epsilon {o.get('eps', 0.1)}"]
    if kind == "uncertain":
        c.append("decide confidence impasse on")
        c += [f"decide confidence {k} {o[k]}" for k in ("margin", "z", "budget", "variance") if k in o]
    return "\n".join(c) + "\n"


def run(job):
    name, task, seed, kind, o = job
    n = o.pop("episodes", EPISODES[task])
    t0 = time.time()
    with tempfile.NamedTemporaryFile("w", suffix=".soar") as f:
        f.write(config(task, seed, kind, n, **o))
        f.flush()
        p = subprocess.run([SOAR], input=f"source {f.name}\nrun\ndecide confidence\nstats\nquit\n", capture_output=True, text=True, timeout=900)
    dt = time.time() - t0
    B = 50
    regret, sims, reward, k, seen = [0.0] * B, [0] * B, 0.0, 0, None
    late = []
    for l in p.stdout.splitlines():
        b = min(B - 1, k * B // n)
        if l.startswith("L"):
            sims[b] += 1
        elif l.startswith("D "):
            w = l.split()[1:]
            if w[0] != seen:
                seen = w[0]
                Q, a = q_of(task, w[1:])
                regret[b] += max(Q.values()) - Q[a]
        elif l.startswith("E "):
            k += 1
            reward += float(l.split()[1])
    dc = re.search(r"(\d+) decisions", p.stdout) or re.search(r"(\d+) decision cycles", p.stdout)
    imp = re.search(r"Uncertain impasses: .*", p.stdout)
    # (the halt may come one episode late)
    assert k in (n, n + 1), (name, seed, k, n, p.stdout[-600:], p.stderr[-300:])
    return dict(name=name, task=task, seed=seed, kind=kind, opts=o, episodes=n, regret=regret, sims=sims, reward=reward / n,
                dcs=int(dc.group(1)), sec=round(dt, 2), impasses=imp and imp.group(0))


CONFIGS = [
    ("RL only, e=0.1", "rl", dict(eps=0.1)),
    ("RL only, e=0.02", "rl", dict(eps=0.02)),
    ("RL only, e=0.1, rate 0.1", "rl", dict(eps=0.1, rate=0.1)),
    ("every decision, 10", "every", dict(eps=0, tries=10)),
    ("once per situation, 50", "once", dict(eps=0.02, tries=50)),
    ("once per situation, 200", "once", dict(eps=0.02, tries=200)),
    ("once per situation, 1000", "once", dict(eps=0.02, tries=1000)),
    ("uncertain", "uncertain", dict(eps=0.1)),
]


WRONG = [(n + ", wrong model", k, dict(o, model="wrong")) for n, k, o in CONFIGS if n in ("every decision, 10", "once per situation, 200", "uncertain")]


def summary(rs):
    by = collections.OrderedDict()
    for r in rs:
        by.setdefault((r["task"], r["name"]), []).append(r)
    print("%-10s %-28s %9s %9s %9s %10s %11s %7s" % ("task", "agent", "regret/ep", "last 20%", "reward", "sims", "decisions", "sec"))
    for (t, n), v in by.items():
        m = lambda f: sum(map(f, v)) / len(v)
        ep = v[0]["episodes"]
        print("%-10s %-28s %9.4f %9.4f %9.3f %10.0f %11.0f %7.1f" % (t, n, m(lambda r: sum(r["regret"])) / ep, m(lambda r: sum(r["regret"][-10:])) / (ep / 5),
              m(lambda r: r["reward"]), m(lambda r: sum(r["sims"])), m(lambda r: r["dcs"]), m(lambda r: r["sec"])))


if __name__ == "__main__":
    out, tasks = sys.argv[1], sys.argv[2:] or list(EPISODES)
    jobs = [(n, t, s, k, dict(o)) for t in tasks for n, k, o in (CONFIGS if not os.environ.get("WRONG") else WRONG) for s in range(1, SEEDS + 1)]
    with cf.ThreadPoolExecutor(os.cpu_count()) as ex:
        rs = list(ex.map(run, jobs))
    with open(out, "w") as f:
        json.dump(rs, f)
    summary(rs)
