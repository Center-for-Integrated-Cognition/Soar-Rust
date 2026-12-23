#!/usr/bin/env python3
"""Does the agent settle before values have come back along a chain (docs/confidence.md)?

Usage: SOAR_RUST=target/release/soar-lite tools/confidence/chain.py [SEEDS]

agents/walk.soar with a right model, walks of several lengths that succeed 78 times in 100, and
0.6 for sure for staying. Walking is right; staying gives up 0.18.
"""
import concurrent.futures as cf, os, re, subprocess, sys, tempfile

import compare

STEPS, EPISODES = (3, 6, 12, 25, 50), 300


def run(job):
    steps, seed = job
    t = compare.config("walk", seed, "uncertain", EPISODES, eps=0.1).replace("rl -s eligibility-trace-decay-rate 0.95\n", "")
    fall = round(10000 * (1 - 0.78 ** (1 / steps)))
    a = re.search(r"sp \{walk\*apply\*stop.*?(?=sp \{walk\*propose\*clear)", t, re.S).group(0)
    t = t.replace(a, "sp {walk*apply*stop\n    (state <s> ^name walk ^operator.name stop)\n-->\n    (<s> ^done yes ^reward 0.6)}\n\n")
    t = t.replace("(rand-int 99))}\n\nsp {walk*fall", "(rand-int 9999))}\n\nsp {walk*fall").replace("< 10 }", f"< {fall} }}").replace(">= 10 }", f">= {fall} }}")
    t = t.replace("< 5 }", f"< {steps - 1} }}").replace("^at 5)", f"^at {steps - 1})")
    with tempfile.NamedTemporaryFile("w", suffix=".soar") as f:
        f.write(t)
        f.flush()
        out = subprocess.run([compare.SOAR], input=f"source {f.name}\nrun\nstats\nquit\n", capture_output=True, text=True, timeout=600).stdout
    picks = re.findall(r"^D \S+ 0 (\w+)", out, re.M)
    assert len(picks) >= EPISODES, out[-1000:]
    return steps, picks.count("go") / len(picks), picks[-1] == "go", len(re.findall(r"^L", out, re.M)), int(re.search(r"(\d+) decisions", out).group(1))


if __name__ == "__main__":
    seeds = int(sys.argv[1]) if len(sys.argv) > 1 else 40
    with cf.ThreadPoolExecutor(os.cpu_count()) as ex:
        rs = list(ex.map(run, [(n, s) for n in STEPS for s in range(1, seeds + 1)]))
    print("steps  walks  right at the end  regret  simulations  decisions")
    for n in STEPS:
        v = [r for r in rs if r[0] == n]
        m = lambda i: sum(r[i] for r in v) / len(v)
        print("%5d  %4.0f%%  %15.0f%%  %6.3f  %11.0f  %9.0f" % (n, 100 * m(1), 100 * m(2), 0.18 * (1 - m(1)), m(3), m(4)))
