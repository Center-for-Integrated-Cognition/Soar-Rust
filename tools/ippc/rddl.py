"""Problems of the probabilistic planning competitions (IPPC 2011 and 2014, discrete track) as
factored models: for each state variable and each reward term, a decision tree over the action and
the state variables that matter. The trees are what the Soar rules, the simulator and the exact
solution are all made from.

Needs pyRDDLGym and rddlrepository (pip), which hold the parser and the problem files.
"""
import contextlib, functools, io, math, os, pickle, random, warnings

import numpy as np

NOOP = "noop"


def load(year, domain, inst):
    warnings.filterwarnings("ignore")
    import rddlrepository
    from pyRDDLGym.core.grounder import RDDLGrounder
    from pyRDDLGym.core.parser.parser import RDDLParser
    from pyRDDLGym.core.parser.reader import RDDLReader
    d = f"{os.path.dirname(rddlrepository.__file__)}/archive/competitions/IPPC{year}/{domain}/MDP/"
    with contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()):
        p = RDDLParser(None, False)
        p.build()
        g = RDDLGrounder(p.parse(RDDLReader(d + "domain.rddl", d + f"instance{inst}.rddl").rddltxt)).ground()
    return Model(f"{domain}-{year}-{inst}", g)


def is_const(e):
    return not isinstance(e, tuple)


BIN = {"+": lambda a, b: a + b, "-": lambda a, b: a - b, "*": lambda a, b: a * b, "/": lambda a, b: a / b,
       ">=": lambda a, b: a >= b, "<=": lambda a, b: a <= b, "<": lambda a, b: a < b, ">": lambda a, b: a > b,
       "==": lambda a, b: a == b, "~=": lambda a, b: a != b, "=>": lambda a, b: (not a) or b, "<=>": lambda a, b: bool(a) == bool(b)}


def make(op, args):
    """An operation, folded as far as its constant arguments allow."""
    if op == "^":
        args = [a for a in args if not (is_const(a) and a)]
        if any(is_const(a) for a in args):
            return False
        return True if not args else args[0] if len(args) == 1 else (op, *args)
    if op == "|":
        args = [a for a in args if not (is_const(a) and not a)]
        if any(is_const(a) for a in args):
            return True
        return False if not args else args[0] if len(args) == 1 else (op, *args)
    if op == "if":
        c, a, b = args
        return (a if c else b) if is_const(c) else a if a == b else (op, c, a, b)
    if op == "*" and any(is_const(a) and a == 0 for a in args):
        return 0
    if op == "+":
        k = sum(float(a) for a in args if is_const(a))
        rest = [a for a in args if not is_const(a)]
        return k if not rest else (op, k, *rest)
    if all(is_const(a) for a in args):
        if op == "~":
            return not args[0]
        if op == "neg":
            return -args[0]
        if op == "exp":
            return math.exp(args[0])
        if op == "bern":
            return float(args[0])
        if op == "max":
            return max(args)
        if op == "min":
            return min(args)
        return functools.reduce(BIN[op], args)
    return (op, *args)


def subst(e, var, val):
    if is_const(e):
        return e
    if e[0] == "var":
        return val if e[1] == var else e
    return make(e[0], [subst(a, var, val) for a in e[1:]])


def first_var(e, want):
    if is_const(e):
        return None
    if e[0] == "var":
        return e[1] if want(e[1]) else None
    for a in e[1:]:
        v = first_var(a, want)
        if v is not None:
            return v
    return None


def variables(e, out=None):
    out = set() if out is None else out
    if not is_const(e):
        if e[0] == "var":
            out.add(e[1])
        else:
            for a in e[1:]:
                variables(a, out)
    return out


class Model:
    def __init__(self, name, g):
        self.name = name
        self.fluents = list(g.state_fluents)
        self.index = {f: i for i, f in enumerate(self.fluents)}
        acts = list(g.action_fluents)
        assert g.max_allowed_actions == 1 or len(acts) <= 8, "too many concurrent actions"
        # joint actions, if several may be taken at once
        import itertools
        self.actions = [NOOP] + ["+".join(c) for n in range(1, min(g.max_allowed_actions, len(acts)) + 1) for c in itertools.combinations(acts, n)]
        self.parts = [frozenset() if a == NOOP else frozenset(a.split("+")) for a in self.actions]
        self.horizon = g.horizon
        self.init = tuple(bool(v) for v in g.state_fluents.values())
        nf = {}
        for k, v in g.non_fluents.items():
            nf[k] = v
        actset = set(acts)

        def conv(e):
            (kind, op), args = e.etype, e.args
            if kind == "constant":
                return args
            if kind == "pvar":
                n = args[0]
                if n in self.index or n in actset:
                    return ("var", n)
                return nf[n]
            if kind == "control":
                assert op == "if", e.etype
                return make("if", [conv(a) for a in args])
            if kind == "randomvar":
                if op == "KronDelta":
                    return make("bern", [conv(args[0])])
                assert op == "Bernoulli", e.etype
                return make("bern", [conv(args[0])])
            if kind == "func":
                return make(op, [conv(a) for a in args])
            assert kind in ("arithmetic", "boolean", "relational"), e.etype
            if op == "-" and len(args) == 1:
                return make("neg", [conv(args[0])])
            return make(op, [conv(a) for a in args])

        self.trees = []
        for f in self.fluents:
            e = g.cpfs[g.next_state[f]][1]
            self.trees.append(self.tree(conv(e)))
        # the reward: its terms, joined where one's variables include the other's
        groups = []
        self.constant = 0.0

        def split(e, k):
            if is_const(e):
                self.constant += k * float(e)
            elif e[0] == "+":
                for a in e[1:]:
                    split(a, k)
            elif e[0] == "neg":
                split(e[1], -k)
            elif e[0] == "-":
                split(e[1], k)
                split(e[2], -k)
            elif e[0] == "*" and is_const(e[1]) and len(e) == 3:
                split(e[2], k * float(e[1]))
            else:
                groups.append((variables(e) - actset, ("*", k, e)))
        split(conv(g.reward), 1.0)
        by = []
        for vs, e in sorted(groups, key=lambda x: -len(x[0])):
            for b in by:
                if vs <= b[0]:
                    b[1].append(e)
                    break
            else:
                by.append((vs, [e]))
        self.rewards = [t for t in (self.tree(make("+", es)) for _, es in by) if t != ("leaf", 0.0)]

    def tree(self, e):
        """{action index: tree}; key None stands for the other actions. A tree is ("leaf", x) or
        (variable's index, tree if true, tree if false)."""
        acts = {v for v in variables(e) if v not in self.index}

        @functools.lru_cache(None)
        def grow(e):
            if is_const(e):
                return ("leaf", round(float(e), 9))
            v = first_var(e, lambda n: True)
            a, b = grow(subst(e, v, True)), grow(subst(e, v, False))
            return a if a == b else (self.index[v], a, b)

        out = {}
        for i, p in enumerate([frozenset(), *self.parts]):
            x = e
            if i == 0 or p & acts:
                for v in acts:
                    x = subst(x, v, v in p)
                t = grow(x)
                if i == 0:
                    out[None] = t
                elif t != out[None]:
                    out[i - 1] = t
        return out

    @staticmethod
    def look(t, a, s):
        t = t.get(a, t[None])
        while t[0] != "leaf":
            t = t[1] if s[t[0]] else t[2]
        return t[1]

    def step_model(self, s, a):
        """The probability of each variable being true next, and the reward."""
        return [self.look(t, a, s) for t in self.trees], self.constant + sum(self.look(t, a, s) for t in self.rewards)

    def solve(self, max_states=150000, max_edges=6 * 10 ** 7):
        """Exact Q(steps to go, state, action) of every reachable state, or None if too large."""
        ids, order, k = {self.init: 0}, [self.init], 0
        A = len(self.actions)
        rows, cols, ps, R, edges = [[] for _ in range(A)], [[] for _ in range(A)], [[] for _ in range(A)], [], 0
        while k < len(order):
            s = order[k]
            r = []
            for a in range(A):
                p, x = self.step_model(s, a)
                r.append(x)
                succ = [((), 1.0)]
                for q in p:
                    if q <= 0 or q >= 1:
                        succ = [(t + (q >= 1,), w) for t, w in succ]
                    else:
                        succ = [(t + (b,), w * (q if b else 1 - q)) for t, w in succ for b in (True, False)]
                    if len(succ) > 5000:
                        return None
                edges += len(succ)
                if edges > max_edges:
                    return None
                for t, w in succ:
                    j = ids.get(t)
                    if j is None:
                        j = ids[t] = len(order)
                        order.append(t)
                    rows[a].append(k)
                    cols[a].append(j)
                    ps[a].append(w)
            R.append(r)
            if len(order) > max_states:
                return None
            k += 1
        import scipy.sparse as sp
        n = len(order)
        P = [sp.csr_matrix((ps[a], (rows[a], cols[a])), shape=(n, n)) for a in range(A)]
        R = np.array(R)
        Q = np.zeros((self.horizon + 1, n, A), dtype=np.float64)
        rnd, noop = np.zeros(n), np.zeros(n)
        for h in range(1, self.horizon + 1):
            V = Q[h - 1].max(1) if h > 1 else np.zeros(n)
            Q[h] = R + np.stack([P[a] @ V for a in range(A)], 1)
            rnd = (R + np.stack([P[a] @ rnd for a in range(A)], 1)).mean(1)
            noop = R[:, 0] + P[0] @ noop
        return dict(ids=ids, Q=Q, random=float(rnd[0]), noop=float(noop[0]), best=float(Q[self.horizon][0].max()), states=n)

    def scale(self, gamma, depth, runs=500, seed=0):
        """Mean and spread of the discounted return of `depth` random steps, from random points of
        random episodes: the unit in which every agent sees this problem's rewards."""
        rng = random.Random(seed)
        xs = []
        for _ in range(runs):
            s, x, w = self.init, 0.0, 1.0
            skip = rng.randrange(self.horizon - depth)
            for t in range(skip + depth):
                p, r = self.step_model(s, rng.randrange(len(self.actions)))
                if t >= skip:
                    x += w * r
                    w *= gamma
                s = tuple(rng.random() < q for q in p)
            xs.append(x)
        m, sd = float(np.mean(xs)), float(np.std(xs))
        return m / sum(gamma ** k for k in range(depth)), sd if sd > 1e-9 else 1.0


DOMAINS = [(2011, d) for d in ("CooperativeRecon", "CrossingTraffic", "Elevators", "GameOfLife", "Navigation", "SkillTeaching", "SysAdmin", "Traffic")] + \
          [(2014, d) for d in ("AcademicAdvising", "TriangleTireworld", "Wildfire")]


def problem(year, domain, inst, cache=os.environ.get("IPPC_CACHE", "/tmp/ippc")):
    """The model and its exact solution (kept in a file, as it takes a while)."""
    os.makedirs(cache, exist_ok=True)
    f = f"{cache}/{domain}-{year}-{inst}.pkl"
    if not os.path.exists(f):
        m = load(year, domain, inst)
        with open(f + ".tmp%d" % os.getpid(), "wb") as h:
            pickle.dump((m, m.solve()), h)
        os.replace(f + ".tmp%d" % os.getpid(), f)
    with open(f, "rb") as h:
        return pickle.load(h)


if __name__ == "__main__":
    import concurrent.futures as cf, sys, time
    from rddl import problem  # (so that the kept files name this module)

    def one(j):
        t = time.time()
        try:
            m, x = problem(*j)
        except Exception as e:
            return f"{j} ERROR {e!r}"[:300]
        leaves = lambda t: 1 if t[0] == "leaf" else leaves(t[1]) + leaves(t[2])
        n = sum(leaves(t) for d in m.trees + m.rewards for t in d.values())
        return f"{m.name:28} vars {len(m.fluents):3} actions {len(m.actions):3} leaves {n:6} terms {len(m.rewards):3} " + (
            f"states {x['states']:6} random {x['random']:9.2f} noop {x['noop']:9.2f} best {x['best']:9.2f}" if x else "no exact solution") + f"  {time.time() - t:.0f}s"
    with cf.ProcessPoolExecutor() as ex:
        for r in ex.map(one, [(y, d, i) for y, d in DOMAINS for i in map(int, sys.argv[1:] or ["1"])]):
            print(r, flush=True)
