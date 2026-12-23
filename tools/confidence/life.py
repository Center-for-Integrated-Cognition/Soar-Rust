#!/usr/bin/env python3
"""One life, four phases, one setting (docs/confidence.md, "What would set it apart").

Usage: SOAR_RUST=target/release/soar-lite tools/confidence/life.py [SEEDS] [AGENT...]

Each trial shows an item with six features of four values (4,096 items) and asks for one of three
tools. Whether a tool works depends on two of the features, a different pair for each tool, which
nobody tells the agents. All agents get the same simulator, which says whether a tool would
work this time. The phases (the agents see the kind of item, not the phase):

  known    kind 1, and the simulator is right
  wrong    kind 2, and the simulator has the wrong chances (but the right features)
  again    kind 1 again
  changed  kind 1, but in the world the best and the worst tool have changed places

With WRONG=features the simulator is wrong about the features of kind 2 as well.
Regret is the chance of success given up against the best tool. Thinking is counted in
simulated trials, for every agent. SOAR_OLD, a build from before real and simulated evidence were
kept apart, adds an agent.
"""
import collections, concurrent.futures as cf, math, os, random, re, subprocess, sys, tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
SOAR = os.environ.get("SOAR_RUST", "target/release/soar-lite")
OLD = os.environ.get("SOAR_OLD")
PHASES = [("known", 1, 2000), ("wrong", 2, 3000), ("again", 1, 1000), ("changed", 1, 3000)]
F, V, OPS = 6, 4, "abc"
BUCKETS = 10


class World:
    """`real[phase]` and `model[kind]`: tool -> (feature, feature, {(v, w): chance})."""

    def __init__(self, seed):
        r = random.Random(seed)
        table = lambda x: {o: (*x[o], {(v, w): r.choice(range(10, 91, 10)) / 100 for v in range(V) for w in range(V)}) for o in OPS}
        feats = lambda: dict(zip(OPS, r.sample([(i, j) for i in range(F) for j in range(i + 1, F)], 3)))
        k1, x2 = table(feats()), feats()
        k2 = table(x2)
        self.model = {1: k1, 2: table(feats() if os.environ.get("WRONG") == "features" else x2)}
        # (the best and the worst tool on average change places)
        mean = lambda o: sum(k1[o][2].values())
        best, worst = max(OPS, key=mean), min(OPS, key=mean)
        new = {**k1, best: k1[worst], worst: k1[best]}
        self.real = {"known": k1, "wrong": k2, "again": k1, "changed": new}

    @staticmethod
    def p(t, item, o):
        i, j, c = t[o]
        return c[item[i], item[j]]


# --- Soar

RULES = open(os.path.join(HERE, "agents", "life.soar")).read()


def soar_text(w, seed, mode):
    out = [f"decide srand {seed}", "trace 0", "chunk always", RULES]
    # the world, as elements that only the world's rules test
    t, acts = 0, []
    for k, (name, kind, n) in enumerate(PHASES):
        acts.append(f"(<w> ^phase <p{k}>) (<p{k}> ^from {t} ^to {t + n} ^kind {kind} ^name {name})")
        for o in OPS:
            i, j, c = w.real[name][o]
            acts.append(f"(<p{k}> ^tool <t{k}{o}>) (<t{k}{o}> ^is {o} ^x f{i} ^y f{j} " + " ".join(f"^chance <c{k}{o}{v}{u}>" for v, u in c) + ")")
            acts += [f"(<c{k}{o}{v}{u}> ^v {v} ^w {u} ^p {round(100 * q)})" for (v, u), q in c.items()]
        t += n
    out.append("sp {world*init (state <s> ^superstate nil) --> (<s> ^world <w>) (<w> ^end %d) %s}" % (t, " ".join(acts)))
    # the agent's model, as rules
    for kind, m in w.model.items():
        for o, (i, j, c) in m.items():
            for (v, u), q in c.items():
                out.append(f"sp {{model*{kind}*{o}*{v}*{u} (state <s> ^name eval ^thing <i> ^operator <o>) (<o> ^name imagine ^item.is {o}) (<i> ^kind {kind} ^f{i} {v} ^f{j} {u}) --> (<o> ^chance {round(100 * q)})}}")
    out += ["rl -s learning on", "rl -s decay-mode exp", "rl -s temporal-extension off", "rl -s discount-rate 0",
            "decide indifferent-selection --epsilon-greedy"]
    if mode != "9.6.6":
        out += ["chunk allow-uncertain-operators confident", "decide confidence impasse on"]
    return "\n".join(out) + "\n"


def soar(seed, mode):
    w = World(seed)
    exe = OLD if mode == "old" else SOAR
    with tempfile.NamedTemporaryFile("w", suffix=".soar") as f:
        f.write(soar_text(w, seed, mode))
        f.flush()
        out = subprocess.run([exe], input=f"source {f.name}\nrun\nstats\nquit\n", capture_output=True, text=True, timeout=3000).stdout
    log, sims = [], 0
    for l in out.splitlines():
        if l.startswith("I"):
            sims += 1
        elif l.startswith("T "):
            _, t, kind, tool, *item = l.split()
            log.append((tuple(map(int, item)), tool, sims))
            sims = 0
    assert len(log) >= sum(p[2] for p in PHASES), out[-1500:]
    return w, log, int(re.search(r"(\d+) decisions", out).group(1))


# --- standard methods

class Mean:
    """Values as averages, by a key of the item: `key(kind, item, tool)`."""

    def __init__(self, key, rng, eps):
        self.q, self.n, self.v = collections.defaultdict(float), collections.Counter(), {}
        self.key, self.rng, self.eps = key, rng, eps

    def see(self, x, o, r):
        k = self.key(*x, o)
        self.n[k] += 1
        self.q[k] += (r - self.q[k]) / self.n[k]

    def value(self, x, o):
        return self.q[self.key(*x, o)]

    def count(self, x, o):
        return self.n[self.key(*x, o)]


class Net:
    """A small network (one hidden layer) trained on what it has seen, with replay."""

    def __init__(self, rng, eps, hidden=64, rate=0.003, batch=32):
        import numpy as np
        self.np, self.eps, self.batch = np, eps, batch
        g = np.random.default_rng(rng.randrange(1 << 30))
        d = 2 + F * V
        self.w = [g.normal(0, 1 / math.sqrt(d), (d, hidden)), np.zeros(hidden), g.normal(0, 1 / math.sqrt(hidden), (hidden, 3)), np.zeros(3)]
        self.m, self.s, self.t, self.rate = [np.zeros_like(a) for a in self.w], [np.zeros_like(a) for a in self.w], 0, rate
        self.g, self.x, self.o, self.r, self.k = g, np.zeros((20000, d)), np.zeros(20000, int), np.zeros(20000), 0

    def code(self, x):
        v = self.np.zeros(2 + F * V)
        v[x[0] - 1] = 1
        for i, a in enumerate(x[1]):
            v[2 + V * i + a] = 1
        return v

    def value(self, x, o):
        h = self.np.maximum(0, self.code(x) @ self.w[0] + self.w[1])
        return float((h @ self.w[2] + self.w[3])[OPS.index(o)])

    def see(self, x, o, r):
        np, i = self.np, self.k % 20000
        self.x[i], self.o[i], self.r[i] = self.code(x), OPS.index(o), r
        self.k += 1
        b = self.g.integers(0, min(self.k, 20000), self.batch)
        X, O, R = self.x[b], self.o[b], self.r[b]
        z = X @ self.w[0] + self.w[1]
        h = np.maximum(0, z)
        e = np.zeros((self.batch, 3))
        e[np.arange(self.batch), O] = (h @ self.w[2] + self.w[3])[np.arange(self.batch), O] - R
        e /= self.batch
        d = (e @ self.w[2].T) * (z > 0)
        self.t += 1
        for k, g in enumerate((X.T @ d, d.sum(0), h.T @ e, e.sum(0))):
            self.m[k] += 0.1 * (g - self.m[k])
            self.s[k] += 0.001 * (g * g - self.s[k])
            self.w[k] -= self.rate * self.m[k] / (1 - 0.9 ** self.t) / (np.sqrt(self.s[k] / (1 - 0.999 ** self.t)) + 1e-8)


def standard(seed, kind_of):
    w, rng = World(seed), random.Random(seed + 1000)
    full = lambda k, i, o: (k, i, o)

    def told(k, i, o):
        a, b, _ = w.model[k][o]
        return (k, o, i[a], i[b])

    q = {"net": lambda: Net(rng, 0.1), "net+sim": lambda: Net(rng, 0.1)}.get(kind_of, lambda: Mean(told if "told" in kind_of else full, rng, 0.1))()
    log, dream = [], []
    for name, k, count in PHASES:
        for _ in range(count):
            x = (k, tuple(rng.randrange(V) for _ in range(F)))
            sims = 0

            def sim(y, o):
                nonlocal sims
                sims += 1
                return float(rng.random() < World.p(w.model[y[0]], y[1], o))

            if kind_of == "plan":
                # 30 simulations of each tool at every decision, nothing kept
                val = {o: sum(sim(x, o) for _ in range(30)) / 30 for o in OPS}
                a = max(OPS, key=val.get)
            else:
                if kind_of.startswith("gated"):
                    # think only while the choice is uncertain (the same test and budget as in Soar)
                    while True:
                        v = {o: q.value(x, o) for o in OPS}
                        s = {}
                        for o in OPS:
                            n = q.count(x, o)
                            s[o] = (v[o] * (1 - v[o]) * (n - 1) + 1) / n / n if n else float("inf")
                        top = max(OPS, key=v.get)
                        gap = lambda o: (v[top] - v[o], 2 * math.sqrt(s[top] + s[o]))
                        open_ = [o for o in OPS if o != top and not (gap(o)[0] > gap(o)[1] or sum(gap(o)) <= 0.1)]
                        if not open_ or sims >= 250:
                            break
                        o = rng.choice(OPS)
                        q.see(x, o, sim(x, o))
                a = rng.choice(OPS) if rng.random() < 0.1 and not (kind_of.startswith("gated") and not open_) else max(OPS, key=lambda o: (q.value(x, o), rng.random()))
            r = float(rng.random() < World.p(w.real[name], x[1], a))
            if kind_of != "plan":
                q.see(x, a, r)
            if kind_of in ("dyna", "net+sim"):
                # ten simulated trials after each real one, of situations seen before
                dream.append(x)
                for _ in range(10):
                    y, o = rng.choice(dream), rng.choice(OPS)
                    q.see(y, o, sim(y, o))
            log.append((x[1], a, sims))
    return w, log, None


AGENTS = collections.OrderedDict([
    ("Soar, unified", lambda s: soar(s, "new")),
    ("Soar, kinds not told apart", lambda s: soar(s, "old")),
    ("Soar as 9.6.6", lambda s: soar(s, "9.6.6")),
    ("Q-learning", lambda s: standard(s, "q")),
    ("Q-learning, network", lambda s: standard(s, "net")),
    ("Dyna", lambda s: standard(s, "dyna")),
    ("Dyna, network", lambda s: standard(s, "net+sim")),
    ("plan every time", lambda s: standard(s, "plan")),
    ("plan if uncertain", lambda s: standard(s, "gated")),
    ("Q-learning, told features", lambda s: standard(s, "told")),
    ("plan if uncertain, told features", lambda s: standard(s, "gated told")),
])


def one(job):
    name, seed = job
    w, log, dc = AGENTS[name](seed)
    out, t = [], 0
    for ph, _, n in PHASES:
        b = [[0.0, 0] for _ in range(BUCKETS)]
        for i in range(n):
            item, a, sims = log[t + i]
            c = {o: World.p(w.real[ph], item, o) for o in OPS}
            b[i * BUCKETS // n][0] += max(c.values()) - c[a]
            b[i * BUCKETS // n][1] += sims
        out.append(b)
        t += n
    return name, seed, out, dc


if __name__ == "__main__":
    seeds = int(sys.argv[1]) if len(sys.argv) > 1 else 10
    names = [n for n in AGENTS if (not sys.argv[2:] or n in sys.argv[2:]) and not (n == "Soar, kinds not told apart" and not OLD)]
    by = collections.OrderedDict((n, []) for n in names)
    with cf.ProcessPoolExecutor(os.cpu_count()) as ex:
        for r in ex.map(one, [(n, s) for n in names for s in range(1, seeds + 1)]):
            by[r[0]].append(r)
    print("regret per trial (and in the last tenth of the phase); simulated trials per trial\n%-33s" % "agent", *("%-22s" % p[0] for p in PHASES), "life: regret  sims  decisions  worst")
    # (worst: over the phases, the most an agent gives up per trial against the best one there)
    mean = lambda v, k: sum(b[0] for r in v for b in r[2][k]) / len(v) / PHASES[k][2]
    least = [min(mean(v, k) for v in by.values()) for k in range(len(PHASES))]
    for n, v in by.items():
        row, tot = [], [0.0, 0]
        for k, (_, _, m) in enumerate(PHASES):
            g = sum(b[0] for r in v for b in r[2][k]) / len(v)
            s = sum(b[1] for r in v for b in r[2][k]) / len(v)
            row.append("%.3f (%.3f) %7.2f   " % (g / m, sum(r[2][k][-1][0] for r in v) / len(v) / m * BUCKETS, s / m))
            tot = [tot[0] + g, tot[1] + s]
        last = sum(r[2][0][-1][1] for r in v) / len(v) / PHASES[0][2] * BUCKETS
        print("%-33s" % n, *row, "%9.0f %8.0f %8s %8.3f" % (*tot, round(sum(r[3] for r in v) / len(v)) if v[0][3] else "-", max(mean(v, k) - least[k] for k in range(len(PHASES)))), " (sims per trial at the end of known: %.2f)" % last, flush=True)
