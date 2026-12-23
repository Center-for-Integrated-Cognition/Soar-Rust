#!/usr/bin/env python3
"""One agent, one setting, many problems: the probabilistic planning competitions' discrete track.

Usage: SOAR_RUST=target/release/soar-lite [SOAR_OLD=...] run.py OUT.json SEEDS [-a AGENT,...] [-p DOMAIN-YEAR-INST,...]
"""
import argparse, concurrent.futures as cf, json, os, re, subprocess, sys, tempfile, time

import baselines, rddl, to_soar

HERE = os.path.dirname(os.path.abspath(__file__))
SOAR = os.environ.get("SOAR_RUST", "target/release/soar-lite")
OLD = os.environ.get("SOAR_OLD")
# the one setting
GAMMA, DEPTH, EPISODES = float(os.environ.get("GAMMA", "0.9")), 10, 30
BASE = ["trace 0", "soar max-elaborations 1000", "rl -s learning on", "rl -s decay-mode exp", "rl -s temporal-extension off",
        "rl -s learning-policy q-learning", f"rl -s discount-rate {GAMMA}", "decide indifferent-selection --epsilon-greedy",
        "decide indifferent-selection --epsilon 0.1", "decide numeric-indifferent-mode --avg"]
CONF = ["chunk always", "chunk allow-uncertain-operators confident", "decide confidence impasse on"]
AGENTS = {
    "unified": (SOAR, CONF),
    "always think": (SOAR, CONF + ["decide confidence z 1000"]),
    "no uncertain impasse": (SOAR, CONF[:2]),
    "chunks as 9.6.6": (SOAR, ["chunk always", "decide confidence impasse on"]),
    "no competing picks": (SOAR, CONF + ["decide confidence agree 1000000"]),
    "kinds not told apart": (OLD, CONF),
    "no chunking": (SOAR, ["chunk never", "decide confidence impasse on"]),
    "standard Soar": (SOAR, ["chunk always"]),
}


def soar(m, agent, seed, extra=()):
    exe, opts = AGENTS[agent]
    shift, unit = m.scale(GAMMA, DEPTH)
    with tempfile.NamedTemporaryFile("w", suffix=".soar") as f:
        f.write("\n".join([f"decide srand {seed}", *BASE, *opts, *extra, f"source {HERE}/agent.soar"]) + "\n" + to_soar.rules(m, shift, unit, GAMMA, EPISODES))
        f.flush()
        out = subprocess.run([exe], input=f"source {f.name}\nrun\ndecide confidence\nstats\nquit\n", capture_output=True, text=True, timeout=int(os.environ.get("LIMIT", "600"))).stdout
    log, sims = [], 0
    for l in out.splitlines():
        if l.startswith("L"):
            sims += 1
        elif l.startswith("D "):
            _, n, a, *v = l.split()
            log.append((int(n), int(a[1:]), tuple(x == "t" for x in v), sims))
            sims = 0
    assert len(log) >= EPISODES * m.horizon, (m.name, agent, len(log), out[-1500:])
    g = lambda p: (lambda x: int(x.group(1)) if x else None)(re.search(p, out))
    return log[:EPISODES * m.horizon], dict(decisions=g(r"(\d+) decisions"), chunks=g(r"(\d+) chunks"), tail=out[-3000:] if os.environ.get("TAIL") else None)


def score(m, x, log):
    """Regret of each episode: the expected return given up against the optimum, summed over its
    decisions (by the performance difference lemma this is the expected shortfall)."""
    Q, ids, H = x["Q"], x["ids"], m.horizon
    reg, sims = [0.0] * EPISODES, [0] * EPISODES
    for k, (n, a, s, z) in enumerate(log):
        q = Q[H - n][ids[s]]
        reg[k // H] += float(q.max() - q[a])
        sims[k // H] += z
    return reg, sims


def job(j):
    agent, prob, seed, extra = j
    d, y, i = prob.rsplit("-", 2)
    m, x = rddl.problem(int(y), d, int(i))
    t = time.time()
    try:
        if agent in AGENTS:
            log, info = soar(m, agent, seed, extra)
        else:
            log, info = baselines.run(m, agent, seed, GAMMA, DEPTH, EPISODES), dict(decisions=None, chunks=None)
    except subprocess.TimeoutExpired:
        return dict(agent=agent, problem=prob, seed=seed, failed="time")
    reg, sims = score(m, x, log)
    floor = max(x["random"], x["noop"])
    span = x["best"] - floor
    return dict(agent=agent, problem=prob, seed=seed, score=[1 - r / span for r in reg], sims=sims, sec=round(time.time() - t, 1), **info)


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("out"), ap.add_argument("seeds", type=int), ap.add_argument("-a", default="unified"), ap.add_argument("-p", required=True)
    ap.add_argument("-x", action="append", default=[])
    o = ap.parse_args()
    jobs = [(a, p, s, o.x) for p in o.p.split(",") for a in o.a.split(",") for s in range(1, o.seeds + 1)]
    rs = []
    with cf.ProcessPoolExecutor(os.cpu_count()) as ex:
        for r in ex.map(job, jobs):
            rs.append(r)
            if "failed" in r:
                print(r, flush=True)
            else:
                q = EPISODES // 3
                print("%-26s %-22s %2d  score %6.3f  thirds %s  sims %6d (last third %5d)  dec %8s chunks %6s %6.1fs" % (r["problem"], r["agent"], r["seed"], sum(r["score"]) / EPISODES,
                      " ".join("%6.3f" % (sum(r["score"][k * q:(k + 1) * q]) / q) for k in range(3)), sum(r["sims"]), sum(r["sims"][-q:]), r["decisions"], r["chunks"], r["sec"]), flush=True)
                if r.get("tail"):
                    print(r["tail"])
    json.dump(rs, open(o.out, "w"))
