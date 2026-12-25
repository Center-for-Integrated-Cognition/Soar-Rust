#!/usr/bin/env python3
"""A blocks world generated from English, its rules as they are, with RL alone and with library/all.soar (docs/confidence.md).

Usage: SOAR_RUST=target/release/soar-lite tools/confidence/english.py RULES [SEEDS] [EPISODES]

RULES: blocks-world-rules.soar of SoarGroup/soar-lean-agents (Tasks/From-English/rosie-teaching/block-puzzles/blocks-world).
Every episode starts from the same tower; the shortest way is 4 moves. agents/english.soar stands in for the Soar library.
"""
import concurrent.futures as cf, os, re, statistics as st, subprocess, sys

HERE = os.path.dirname(os.path.abspath(__file__))
LIB = os.path.join(HERE, "..", "..", "library")
SOAR = os.environ.get("SOAR_RUST", "soar-lite")


def run(agent, seed, rules, n):
    lib = open(os.path.join(LIB, "all.soar")).read()
    if agent == "rl":
        lib = "\n".join(l for l in lib.splitlines() if not re.search(r"^epmem|impasse on|^source (?!rewards)", l))
    lib = re.sub(r"^source ", f"source {LIB}/", lib, flags=re.M)
    c = [f"decide srand {seed}", "trace 0", lib, f"source {rules}", f"source {HERE}/agents/english.soar"]
    out = subprocess.run([SOAR], input="\n".join(c) + "\n" + f"run {15000 if agent != 'rl' else 40 * n}\n", capture_output=True, text=True, timeout=1200).stdout
    moves, k = [], 0
    for l in out.splitlines():
        if l == "M":
            k += 1
        elif l.startswith("E "):
            moves.append(k)
            k = 0
            if len(moves) == n:
                return moves, int(l.split()[1])
    sys.exit(f"{agent} {seed}: only {len(moves)} episodes")


if __name__ == "__main__":
    rules = os.path.abspath(sys.argv[1])
    seeds, n = (int(x) for x in (sys.argv[2:] + ["8", "60"][len(sys.argv) - 2:])[:2])
    print("moves and decisions per run of %d episodes: mean, standard error; moves in episodes 1, 2, 3, the rest (mean)" % n)
    with cf.ThreadPoolExecutor(int(os.environ.get("JOBS", os.cpu_count()))) as ex:
        for a in ("rl", "all"):
            r = list(ex.map(lambda s: run(a, s, rules, n), range(1, seeds + 1)))
            cols = [sum(m) for m, _ in r], [d for _, d in r]
            part = [st.mean(m[i] for m, _ in r) for i in range(3)] + [st.mean(x for m, _ in r for x in m[3:])]
            print("%-4s" % a, *("%7.0f %5.0f |" % (st.mean(c), st.stdev(c) / len(c) ** 0.5) for c in cols), *("%5.1f" % x for x in part))
