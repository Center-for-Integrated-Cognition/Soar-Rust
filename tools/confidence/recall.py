#!/usr/bin/env python3
"""Past episodes instead of an action model, in Sutton's Dyna maze (docs/confidence.md).

Usage: SOAR_RUST=target/release/soar-lite tools/confidence/recall.py [SEEDS] [EPISODES] [one|six]

one: the goal is always the same. six: one of six goals, at random, in each episode.
"extra" is the number of moves beyond the shortest way. LIMIT: the longest imagined walk (^recall-limit).

none: no model. recall: library/recall.soar. right: the world's own rules work in the copy too.
"""
import concurrent.futures as cf, os, re, subprocess, sys, tempfile
import compare

HERE = compare.HERE
KINDS = {"RL only": ("rl", None), "impasse: no model": ("uncertain", None), "impasse: episodes": ("uncertain", "recall"), "impasse: right model": ("uncertain", "right")}


GOALS = ((8, 5), (8, 0), (0, 0), (3, 5), (5, 3), (6, 2))
WALLS = {(2, 4), (2, 3), (2, 2), (5, 1), (7, 5), (7, 4), (7, 3)}


def shortest(goal):
    d, q = {(0, 3): 0}, [(0, 3)]
    for c in q:
        for a, b in ((0, 1), (0, -1), (1, 0), (-1, 0)):
            e = (c[0] + a, c[1] + b)
            if 0 <= e[0] < 9 and 0 <= e[1] < 6 and e not in WALLS and e not in d:
                d[e] = d[c] + 1
                q.append(e)
    return d[goal]


def config(kind, seed, n, goals):
    base, model = KINDS[kind]
    compare.FILES["grid"], compare.GAMMA["grid"] = "grid.soar", 0.95
    t = compare.config("grid", seed, base, n, eps=float(os.environ.get("EPS", "0.1")))
    if goals == "one":
        t += "sp {stats*goals (state <s> ^superstate nil ^stats <st>) --> (<st> ^goals once)}\n"
    if model == "right":
        t = re.sub(r"(sp \{grid\*world\*.*?) \^superstate nil", r"\1", t, flags=re.S)
    if model == "recall":
        t += f"source {os.path.join(HERE, '..', '..', 'library', 'recall.soar')}\n"
        if os.environ.get("LIMIT"):
            t += "excise recall*elaborate*limit\nsp {limit (state <s> ^impasse uncertain) --> (<s> ^recall-limit %s)}\n" % os.environ["LIMIT"]
    return t


def run(job):
    kind, seed, n, _ = job
    with tempfile.NamedTemporaryFile("w", suffix=".soar") as f:
        f.write(config(*job))
        f.flush()
        out = subprocess.run([compare.SOAR], input=f"source {f.name}\nrun\ndecide confidence\nstats\nquit\n", capture_output=True, text=True, timeout=900).stdout
    ep = [len(re.findall(r"^D ", x, re.M)) - shortest(GOALS[int(re.search(r"^G (\d)", x, re.M)[1])]) for x in re.split(r"^E .*$", out, flags=re.M)[:-1]]
    assert len(ep) >= n, (job, len(ep), out[-1500:])
    q = [sum(ep[n * k // 4:n * (k + 1) // 4]) / (n * (k + 1) // 4 - n * k // 4) for k in range(4)]
    return *q, sum(ep[:n]) / n, int(re.search(r"(\d+) decisions", out)[1]), int((re.search(r"Uncertain impasses: (\d+)", out) or [0, 0])[1])


if __name__ == "__main__":
    a = sys.argv[1:]
    seeds, n, goals = int(a[0]) if a else 10, int(a[1]) if len(a) > 1 else 60, a[2] if len(a) > 2 else "six"
    print("extra moves per episode, by quarter of %d episodes, %s goal(s), %d seeds" % (n, goals, seeds))
    print("%-22s %6s %6s %6s %6s | %6s | %9s %8s" % ("agent", "1", "2", "3", "4", "all", "decisions", "impasses"))
    for k in [k for k in KINDS if k in os.environ.get("ONLY", ",".join(KINDS)).split(",")]:
        with cf.ThreadPoolExecutor(os.cpu_count()) as ex:
            r = list(ex.map(run, [(k, s, n, goals) for s in range(1, seeds + 1)]))
        v = [sum(x[i] for x in r) / seeds for i in range(7)]
        print("%-22s %6.1f %6.1f %6.1f %6.1f | %6.1f | %9.0f %8.0f" % (k.replace(",", ""), *v), flush=True)
