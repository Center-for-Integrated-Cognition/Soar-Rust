"""report.py RESULTS.jsonl: the tables of docs/ippc.md.

Score of a problem: 1 is optimal play, 0 the better of random play and doing nothing, over all 30 episodes.
"given up": the mean score of the best agent in the table on that problem less this agent's.
"""
import collections, json, statistics as st, sys

rs = [json.loads(l) for l in open(sys.argv[1])]
bad = [r for r in rs if "failed" in r]
rs = [r for r in rs if "failed" not in r]
get = collections.defaultdict(list)
for r in rs:
    get[r["agent"], r["problem"]].append(r)
agents = list(dict.fromkeys(r["agent"] for r in rs))
probs = list(dict.fromkeys(r["problem"] for r in rs))
for a in [a for a in agents if any(not get.get((a, p)) for p in probs)]:
    print("(not all problems run yet: %s)" % a)
    agents.remove(a)


def m(a, p, f=lambda r: st.mean(r["score"])):
    x = [f(r) for r in get.get((a, p), [])]
    return st.mean(x) if x else float("nan")


third = lambda r: st.mean(r["score"][-len(r["score"]) // 3:])
best = {p: max(m(a, p) for a in agents if get.get((a, p))) for p in probs}
agents.sort(key=lambda a: -st.mean(m(a, p) for p in probs))
names = [p.split("-")[0] + " " + p.split("-")[2] for p in probs]
print("| Agent | Seeds | Mean | Last third | Lowest | Most given up | Simulations | Last third | " + " | ".join(names) + " |")
print("|" + "---|" * (8 + len(probs)))
for a in agents:
    n = [len(get[a, p]) for p in probs]
    s = [m(a, p) for p in probs]
    sims = sum(m(a, p, lambda r: sum(r["sims"])) for p in probs)
    last = sum(m(a, p, lambda r: sum(r["sims"][-10:])) for p in probs)
    print("| %s | %s | %.2f | %.2f | %.2f | %.2f | %d | %d | %s |" % (
        a, min(n) if min(n) == max(n) else "%d-%d" % (min(n), max(n)), st.mean(s), st.mean(m(a, p, third) for p in probs), min(s),
        max(best[p] - x for p, x in zip(probs, s)), sims, last, " | ".join("%.2f" % x for x in s)))

# each agent against the unified one, by seed (a seed's mean over the problems both have run)
print("\n| without | unified less agent, one number per seed |\n|---|---|")
for a in agents:
    if a == "unified":
        continue
    d = []
    for s in sorted({r["seed"] for r in rs}):
        x = [(st.mean(u["score"]) - st.mean(v["score"])) for p in probs for u in get["unified", p] for v in get[a, p] if u["seed"] == v["seed"] == s]
        if len(x) == len(probs):
            d.append(st.mean(x))
    print("| %s | %s |" % (a, ", ".join("%+.2f" % x for x in d)))
if bad:
    print("\nfailed:", [(r["agent"], r["problem"], r["seed"], str(r["failed"])[:80]) for r in bad])
