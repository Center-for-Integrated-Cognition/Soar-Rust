#!/usr/bin/env python3
"""Chunks that rest on an uncertain pick: always learned (Soar 9.6.6), never, or judged by the
result (`chunk allow-uncertain-operators on|off|confident`).

Usage: SOAR_RUST=target/release/soar-lite tools/confidence/picks.py [SEEDS]
"""
import collections, concurrent.futures as cf, os, re, subprocess, sys

HERE = os.path.dirname(os.path.abspath(__file__))
SOAR = os.environ.get("SOAR_RUST", "target/release/soar-lite")
SEEDS = int(sys.argv[1]) if len(sys.argv) > 1 else 20
N = 1000
TASKS = ["sum", "pay", "chance", "nested", "imagine", "doors"]
PAY = {("0", "a"): 0, ("0", "b"): 0.4, ("1", "a"): 0.3, ("1", "b"): 0}


def run(job):
    task, mode, seed = job
    top = "imagine" if task == "imagine" else "doors" if task == "doors" else "sum"
    text = "\n".join([
        f"source {HERE}/agents/{task}.soar",
        "sp {stop (state <s> ^superstate nil ^trial %d) --> (halt)}" % N,
        f"decide srand {seed}", "trace 0", "chunk always", f"chunk allow-uncertain-operators {mode}",
        "decide confidence impasse on" if mode == "confident" and task == "imagine" else "",
        "rl -s learning on" if task in ("imagine", "pay") else "", "rl -s decay-mode exp", "rl -s temporal-extension off", "rl -s discount-rate 0",
        "decide indifferent-selection --epsilon-greedy", "run 60000", "print --chunks -f", "decide confidence", "stats", "quit", ""])
    out = subprocess.run([SOAR], input=text, capture_output=True, text=True, timeout=300).stdout
    tr = [l.split()[1:] for l in out.splitlines() if re.match(r"T \d", l)]
    picked = collections.Counter(t[-1] for t in tr)
    ch = [c.split("-->")[1] for c in re.findall(r"sp \{chunk.*?\n\}", out, re.S)]
    x = {"trials": len(tr), "decisions": int(re.search(r"(\d+) decisions", out).group(1)), "chunks": len(ch)}
    if top == "sum":
        x["totals"] = sum("^total" in c for c in ch)
        x["hand fixed"] = sum(bool(re.search(r"\^hand (left|right|hit|miss)\)", c)) for c in ch if "^choice" not in c) if "competing" not in out or not re.search(r"[1-9]\d* \(competing", out) else 0
        x["hands compete"] = int(re.search(r"(\d+) \(competing", out).group(1))
        x["wrong"] = sum(int(t[1]) + int(t[2]) != int(t[3]) for t in tr)
    if top == "imagine":
        x["regret"] = sum(PAY.get((t[1], t[2]), 0) for t in tr) / max(1, len(tr))
    if task == "pay":
        x["regret"] = sum(0.4 for t in tr if t[-1] == "left") / len(tr)
        x["regret, last half"] = sum(0.4 for t in tr[len(tr) // 2:] if t[-1] == "left") / (len(tr) - len(tr) // 2)
    if task != "imagine" and tr:
        x["commonest pick"] = picked.most_common(1)[0][1] / len(tr)
    return task, mode, x


if __name__ == "__main__":
    by = collections.defaultdict(list)
    with cf.ThreadPoolExecutor(os.cpu_count()) as ex:
        for t, m, x in ex.map(run, [(t, m, s) for t in TASKS for m in ("on", "off", "confident") for s in range(1, SEEDS + 1)]):
            by[t, m].append(x)
    for (t, m), v in by.items():
        ks = dict.fromkeys(k for x in v for k in x)
        print("%-8s %-10s" % (t, m), "  ".join("%s %.4g" % (k, sum(x.get(k, 0) for x in v) / len(v)) for k in ks))
