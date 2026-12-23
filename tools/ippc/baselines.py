"""Standard methods on the same problems, in the same units, with the same discount.

q       Q-learning in a table, from real steps only (10% random, step 1/n)
dyna    the same with 25 simulated steps after each real one, from situations seen before
uct N   plans anew at each decision with N simulations to the end of the episode (UCT); keeps nothing
"""
import collections, math, random


class World:
    """Samples steps of a problem; what a step may lead to is worked out once per situation and action."""

    def __init__(self, m, shift, unit, rng):
        self.m, self.shift, self.unit, self.rng, self.memo = m, shift, unit, rng, {}

    def step(self, s, a):
        k = (s, a)
        e = self.memo.get(k)
        if e is None:
            p, r = self.m.step_model(s, a)
            e = self.memo[k] = ([q >= 1 for q in p], [(i, q) for i, q in enumerate(p) if 0 < q < 1], (r - self.shift) / self.unit)
        if not e[1]:
            return tuple(e[0]), e[2]
        t, rnd = list(e[0]), self.rng.random
        for i, q in e[1]:
            t[i] = rnd() < q
        return tuple(t), e[2]


def table(w, episodes, gamma, dream, eps=0.1):
    m, rng, A = w.m, w.rng, range(len(w.m.actions))
    q, n, seen, known, log = collections.defaultdict(lambda: [0.0] * len(A)), collections.Counter(), [], set(), []

    def learn(s, a, r, t, end):
        n[s, a] += 1
        q[s][a] += (r + (0 if end else gamma * max(q[t])) - q[s][a]) / n[s, a] ** 0.8
    for _ in range(episodes):
        s = m.init
        for k in range(m.horizon):
            if s not in known:
                known.add(s)
                seen.append(s)
            v = q[s]
            a = rng.choice(A) if rng.random() < eps else max(A, key=lambda a: (v[a], rng.random()))
            log.append((k, a, s, dream))
            t, r = w.step(s, a)
            learn(s, a, r, t, k + 1 == m.horizon)
            s = t
            for _ in range(dream):
                y, b = rng.choice(seen), rng.choice(A)
                t2, r = w.step(y, b)
                learn(y, b, r, t2, False)
                if t2 not in known:
                    known.add(t2)
                    seen.append(t2)
    return log


def uct(w, episodes, gamma, sims, c=1.0):
    m, rng, A = w.m, w.rng, range(len(w.m.actions))
    log = []

    def plan(s0, k0):
        N, Q = {}, {}
        for _ in range(sims):
            s, k, path, new = s0, k0, [], False
            while k < m.horizon:
                key = (s, k)
                if not new and key not in N:
                    N[key], Q[key] = [0] * len(A), [0.0] * len(A)
                    new = True
                    leaf = True
                else:
                    leaf = False
                if new and not leaf:
                    a = rng.choice(A)
                else:
                    nn = N[key]
                    free = [a for a in A if not nn[a]]
                    if free:
                        a = rng.choice(free)
                    else:
                        L = math.log(sum(nn))
                        # (the exploration constant is in units of the spread of a random run)
                        a = max(A, key=lambda a: Q[key][a] + c * math.sqrt(L / nn[a]))
                t, r = w.step(s, a)
                path.append((key if not new or leaf else None, a, r))
                s, k = t, k + 1
            g = 0.0
            for key, a, r in reversed(path):
                g = r + gamma * g
                if key is not None:
                    N[key][a] += 1
                    Q[key][a] += (g - Q[key][a]) / N[key][a]
        best = Q[(s0, k0)]
        nn = N[(s0, k0)]
        return max((a for a in A if nn[a]), key=lambda a: (best[a], rng.random()))
    for _ in range(episodes):
        s = m.init
        for k in range(m.horizon):
            a = plan(s, k)
            log.append((k, a, s, sims))
            s, _ = w.step(s, a)
    return log


def run(m, name, seed, gamma, depth, episodes):
    shift, unit = m.scale(gamma, depth)
    w = World(m, shift, unit, random.Random(seed))
    if name == "Q-learning":
        return table(w, episodes, gamma, 0)
    if name == "Dyna":
        return table(w, episodes, gamma, 25)
    return uct(w, episodes, gamma, int(name.split()[1]))
