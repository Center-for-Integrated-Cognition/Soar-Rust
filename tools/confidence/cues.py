#!/usr/bin/env python3
"""Chunking a choice made by RL values: any choice (Soar 9.6.6), none, or only confident ones.

Usage: SOAR_RUST=target/release/soar-lite tools/confidence/cues.py [TRIALS] [SEEDS]
"""
import collections, concurrent.futures as cf, os, re, subprocess, sys, tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
SOAR = os.environ.get("SOAR_RUST", "target/release/soar-lite")
N = int(sys.argv[1]) if len(sys.argv) > 1 else 3000
SEEDS = int(sys.argv[2]) if len(sys.argv) > 2 else 20
PAY = [(90, 10), (60, 40), (50, 50), (20, 80), (30, 70), (75, 45)]


def run(job):
    mode, seed = job
    text = "\n".join([
        f"decide srand {seed}", "trace 0", "soar max-elaborations 1000",
        "chunk never" if mode == "off" else "chunk always",
        "chunk allow-uncertain-operators confident" if mode == "confident" else "",
        f"source {HERE}/agents/cues.soar",
        "sp {cues*limit (state <s> ^superstate nil ^stats <st>) --> (<st> ^limit %d)}" % N,
        "rl -s learning on", "rl -s decay-mode exp", "rl -s temporal-extension off", "rl -s discount-rate 0",
        "decide indifferent-selection --epsilon-greedy", ""])
    with tempfile.NamedTemporaryFile("w", suffix=".soar") as f:
        f.write(text)
        f.flush()
        out = subprocess.run([SOAR], input=f"source {f.name}\nrun\ndecide confidence\nstats\nprint --chunks -f\nquit\n", capture_output=True, text=True, timeout=120).stdout
    reg = [0.0] * 10
    n = 0
    for l in out.splitlines():
        if l.startswith("D "):
            _, t, c, a = l.split()
            p = PAY[int(c)]
            reg[min(9, int(t) * 10 // N)] += (max(p) - p[a == "b"]) / 100
            n += 1
    assert n >= N, out[-1500:]
    ch = re.findall(r"sp \{chunk.*?\n\}", out, re.S)
    learned = []
    for c in ch:
        m, a = re.search(r"\^cue (\d)", c), re.search(r"\^answer ([ab])", c)
        learned.append((int(m.group(1)) if m else None, a and a.group(1)))
    return mode, seed, reg, learned, int(re.search(r"(\d+) decisions", out).group(1)), ch[:1]


if __name__ == "__main__":
    by = collections.defaultdict(list)
    with cf.ThreadPoolExecutor(os.cpu_count()) as ex:
        for r in ex.map(run, [(m, s) for m in ("on", "off", "confident") for s in range(1, SEEDS + 1)]):
            by[r[0]].append(r)
    print("%-10s %11s %11s %7s %7s %7s %7s %10s" % ("chunking", "regret/tr", "last 10%", "right", "wrong", "equal", "no cue", "decisions"))
    for m, v in by.items():
        k = collections.Counter()
        for r in v:
            for c, a in r[3]:
                k["no cue" if c is None else "equal" if PAY[c][0] == PAY[c][1] else "right" if (PAY[c][0] > PAY[c][1]) == (a == "a") else "wrong"] += 1
        n = len(v)
        print("%-10s %11.4f %11.4f %7.2f %7.2f %7.2f %7.2f %10.0f" % (m, sum(sum(r[2]) for r in v) / n / N, sum(r[2][-1] for r in v) / n / N * 10,
              k["right"] / n, k["wrong"] / n, k["equal"] / n, k["no cue"] / n, sum(r[4] for r in v) / n))
    for m in by:
        for r in by[m][:1]:
            print(m, r[3], *r[5], sep="\n")
