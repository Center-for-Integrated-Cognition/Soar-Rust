#!/usr/bin/env python3
"""Check rddl.py against pyRDDLGym's own simulator: rewards must be equal, no transition may have
probability 0, and the variables must come true as often as the model says (z near 0)."""
import concurrent.futures as cf, contextlib, io, math, random, sys, warnings

from rddl import DOMAINS, load


def one(j):
    warnings.filterwarnings("ignore")
    import logging, os, rddlrepository, pyRDDLGym
    logging.disable(logging.CRITICAL)
    y, d, i = j
    m = load(y, d, i)
    p = f"{os.path.dirname(rddlrepository.__file__)}/archive/competitions/IPPC{y}/{d}/MDP/"
    with contextlib.redirect_stdout(io.StringIO()):
        env = pyRDDLGym.make(p + "domain.rddl", p + f"instance{i}.rddl")
    rng, steps, bad, z, var, zero = random.Random(1), 0, 0, 0.0, 0.0, 0
    for ep in range(25):
        s, _ = env.reset(seed=ep)
        for _ in range(env.horizon):
            v = tuple(bool(s[f]) for f in m.fluents)
            a = rng.randrange(len(m.actions))
            q, r = m.step_model(v, a)
            s, r2, done, trunc, _ = env.step({x: True for x in m.parts[a]})
            bad += abs(r - float(r2)) > 1e-6
            for f, w in zip(m.fluents, q):
                b = bool(s[f])
                zero += (w if b else 1 - w) <= 0
                z += b - w
                var += w * (1 - w)
            steps += 1
            if done or trunc:
                break
    return f"{m.name:26} steps {steps} wrong rewards {bad} impossible {zero} z {z / math.sqrt(var) if var else 0:.2f}"


if __name__ == "__main__":
    with cf.ProcessPoolExecutor(4) as ex:
        fs = {ex.submit(one, (y, d, i)): (d, i) for y, d in DOMAINS for i in map(int, sys.argv[1:] or ["1"])}
        for f in cf.as_completed(fs):
            print(f.result() if not f.exception() else f"{fs[f]} ERROR {f.exception()!r}"[:300], flush=True)
