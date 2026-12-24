#!/usr/bin/env python3
"""All the libraries in one agent (library/all.soar), and what each part is worth (docs/confidence.md).

Usage: SOAR_RUST=target/release/soar-lite tools/confidence/together.py TASK[,TASK] AGENT[,AGENT] [SEEDS] [EPISODES]

Tasks. The same world with another goal in each episode, at random. The agent knows which of its
operators are legal, and whether its goal is reached, but not what its operators do.
  maze       Sutton's Dyna maze: 6 goals
  blocks     breaking blocks world (Xu and Laird 2010): moving a block breaks those above it.
             4 blocks, 4 goals (three blocks in a tower), 3 situations to start from. A broken block ends the episode with nothing
  workroom   a part of John Laird's Workroom: 5 places, 3 things to carry, a drawer; 4 goals of 2 to 5 moves
  workroom2  the same, with the brush and the drill in another place in each episode

Agents: a comma list of names from AGENTS below, or of the form base+part or base-part.
Parts: think (the uncertain impasse with lookahead), recall, elements, attend.
RL rules to start with: general (the operator alone), whole (the operator, the goal and all of the
situation), hand (those of the situation that matter, picked by a person).

The score of an episode is 0.95^(moves beyond the shortest way), and 0 if it fails
or takes more than MOVES moves (200), when the world starts the next episode.
"""
import collections, concurrent.futures as cf, itertools, os, random, re, subprocess, sys, tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
LIB = os.path.join(HERE, "..", "..", "library")
SOAR = os.environ.get("SOAR_RUST", "soar-lite")
GAMMA = 0.95
LIMIT = int(os.environ.get("MOVES", "200"))


# Each task: features (name -> values), the goals, the starts, legal(s) and step(s, move) here, and the same as Soar rules:
# legal conditions and effects. A move is (act, arg). The run is replayed here, so the two are compared.
class Task:
    hand = None
    fail = staticmethod(lambda s: False)

    def shortest(self, s, g):
        s = tuple(sorted(s.items()))
        seen, q = {s: 0}, collections.deque([s])
        while q:
            c = q.popleft()
            d = dict(c)
            if self.goals[g][1](d):
                return seen[c]
            if self.fail(d):
                continue
            for m in self.legal(d):
                e = tuple(sorted(self.step(d, m).items()))
                if e not in seen:
                    seen[e] = seen[c] + 1
                    q.append(e)


class Maze(Task):
    WALLS = {(2, 4), (2, 3), (2, 2), (5, 1), (7, 5), (7, 4), (7, 3)}
    DIR = {"north": (0, 1), "south": (0, -1), "east": (1, 0), "west": (-1, 0)}

    def __init__(self):
        self.features = ["x", "y"]
        self.goals = [(f"^x {x} ^y {y}", lambda s, x=x, y=y: (s["x"], s["y"]) == (x, y)) for x, y in ((8, 5), (8, 0), (0, 0), (3, 5), (5, 3), (6, 2))]
        self.starts = [{"x": 0, "y": 3}]
        self.cells = [(x, y) for x in range(9) for y in range(6) if (x, y) not in self.WALLS]
        self.moves = [("go", d) for d in self.DIR]

    def to(self, c, d):
        e = (c[0] + self.DIR[d][0], c[1] + self.DIR[d][1])
        return e if e in self.cells else None

    def legal(self, s):
        return [("go", d) for d in self.DIR if self.to((s["x"], s["y"]), d)]

    def step(self, s, m):
        x, y = self.to((s["x"], s["y"]), m[1])
        return {"x": x, "y": y}

    def rules(self):
        for c in self.cells:
            for d in self.DIR:
                e = self.to(c, d)
                if e:
                    a, i = (0, "x") if e[0] != c[0] else (1, "y")
                    yield ("go", d), f"^x {c[0]} ^y {c[1]}", [(f"^x {c[0]} ^y {c[1]}", f"^{i} {c[a]} - ^{i} {e[a]}")]


class Blocks(Task):
    B = "abcd"

    def __init__(self):
        self.features = list(self.B)
        self.goals = []
        for x, y, z in ("abc", "cba", "bda", "dac"):
            self.goals.append((f"^{x} {y} ^{y} {z}", lambda s, x=x, y=y, z=z: s[x] == y and s[y] == z))
        t = "table"
        self.starts = [dict(a=t, b=t, c=t, d=t), dict(a="b", b=t, c="d", d=t), dict(a=t, b="c", c="a", d=t)]
        self.moves = [("move-" + b, d) for b in self.B for d in self.B + "." if d != b]
        self.moves = [(m, "table" if d == "." else d) for m, d in self.moves]

    fail = staticmethod(lambda s: "gone" in s.values())

    def above(self, s, y, x):
        while s[y] in self.B:
            y = s[y]
            if y == x:
                return True
        return False

    def legal(self, s):
        return [(m, d) for m, d in self.moves for b in m[-1] if s[b] not in ("gone", d) and
                (d == "table" or (s[d] != "gone" and d not in s.values() and not self.above(s, d, b)))]

    def step(self, s, m):
        b = m[0][-1]
        return {**{x: "gone" if x != b and s[x] != "gone" and self.above(s, x, b) else s[x] for x in self.B}, b: m[1]}

    def chains(self, y, x):
        rest = [z for z in self.B if z not in (x, y)]
        for n in range(3):
            for p in itertools.permutations(rest, n):
                w = (y, *p, x)
                yield " ".join(f"^{i} {j}" for i, j in zip(w, w[1:]))

    def rules(self):
        for m, d in self.moves:
            b = m[-1]
            c = f"^{b} {{ <> gone <> {d} }}"
            if d != "table":
                c += f" ^{d} <> gone" + "".join(f" -^{z} {d}" for z in self.B if z not in (b, d))
                c = c + "".join(f")\n   -(<s> {h}" if " ^" not in h else f")\n   -{{(<s> {h})}}\n    (<s> ^name <n>" for h in self.chains(d, b))
            e = [(f"^{b} {{ <v> <> {d} }}", f"^{b} <v> - ^{b} {d}")]
            for y in self.B:
                if y != b:
                    # (the block has not been moved yet)
                    e += [(f"{h} ^{b} <> {d}", f"^{y} {h.split()[1]} - ^{y} gone") for h in self.chains(y, b)]
            yield (m, d), c, e


class Workroom(Task):
    PLACES = ["bench", "rack", "cabinet", "shelf", "charger"]
    THINGS = ["brush", "drill", "toolbox"]

    def __init__(self, vary=False):
        self.features = ["at", "holding", "drawer", "painted", "charged"] + self.THINGS
        self.goals = [("^drawer open", lambda s: s["drawer"] == "open"), ("^toolbox bench", lambda s: s["toolbox"] == "bench"),
                      ("^painted yes", lambda s: s["painted"] == "yes"), ("^charged yes", lambda s: s["charged"] == "yes")]
        first = dict(at="bench", holding="none", drawer="closed", painted="no", charged="no",
                     brush="drawer", drill="rack", toolbox="shelf")
        self.starts = [first]
        if vary:
            self.starts = [{**first, "brush": b, "drill": w} for b in ("drawer", "rack", "shelf") for w in ("rack", "drawer", "shelf")]
        self.moves = [("go", p) for p in self.PLACES] + [("take", t) for t in self.THINGS] + \
            [("put", "here"), ("put", "drawer"), ("open", "drawer"), ("close", "drawer"), ("paint", "board")]
        self.hand = ["at", "holding", "drawer"]

    def near(self, s, t):
        return s[t] == s["at"] or (s[t] == "drawer" and s["at"] == "cabinet" and s["drawer"] == "open")

    def legal(self, s):
        for a, x in self.moves:
            if {"go": lambda: s["at"] != x, "take": lambda: s["holding"] == "none" and self.near(s, x),
                "put": lambda: s["holding"] != "none" and (s["at"] == "cabinet" and s["drawer"] == "open" and s["holding"] != "toolbox"
                                                          if x == "drawer" else s["at"] != "cabinet"),
                "open": lambda: s["at"] == "cabinet" and s["drawer"] == "closed",
                "close": lambda: s["at"] == "cabinet" and s["drawer"] == "open" and s["holding"] == "none",
                "paint": lambda: s["holding"] == "brush" and s["at"] == "bench" and s["painted"] == "no"}[a]():
                yield a, x

    def step(self, s, m):
        a, x = m
        s = dict(s)
        if a == "go":
            s["at"] = x
        elif a == "take":
            s["holding"] = x
            s[x] = "hand"
        elif a == "put":
            h = s["holding"]
            s[h], s["holding"] = ("drawer" if x == "drawer" else s["at"]), "none"
            if h == "drill" and s["at"] == "charger":
                s["charged"] = "yes"
        elif a in ("open", "close"):
            s["drawer"] = {"open": "open", "close": "closed"}[a]
        else:
            s["painted"] = "yes"
        return s

    def rules(self):
        for p in self.PLACES:
            yield ("go", p), f"^at <> {p}", [(f"^at {{ <v> <> {p} }}", f"^at <v> - ^at {p}")]
        for t in self.THINGS:
            e = [(f"^holding none ^{t} <v>", f"^holding none - ^holding {t} ^{t} <v> - ^{t} hand")]
            yield ("take", t), f"^holding none ^at <p> ^{t} <p>", e
            if t != "toolbox":
                yield ("take", t), f"^holding none ^at cabinet ^drawer open ^{t} drawer", e
        yield ("put", "here"), "^holding <> none ^at <> cabinet", [
            ("^holding { <h> <> none } ^at <p> ^<h> hand", "^holding <h> - ^holding none ^<h> hand - ^<h> <p>"),
            ("^holding drill ^at charger ^charged no", "^charged no - ^charged yes")]
        yield ("put", "drawer"), "^holding << brush drill >> ^at cabinet ^drawer open", [
            ("^holding { <h> <> none } ^<h> hand", "^holding <h> - ^holding none ^<h> hand - ^<h> drawer")]
        yield ("open", "drawer"), "^at cabinet ^drawer closed", [("^drawer closed", "^drawer closed - ^drawer open")]
        yield ("close", "drawer"), "^at cabinet ^drawer open ^holding none", [("^drawer open", "^drawer open - ^drawer closed")]
        yield ("paint", "board"), "^holding brush ^at bench ^painted no", [("^painted no", "^painted no - ^painted yes")]


TASKS = {"maze": Maze, "blocks": Blocks, "workroom": Workroom, "workroom2": lambda: Workroom(True)}


def world(t, right):
    """The task as Soar rules. right: the world's own rules work in the copy too."""
    w = [f"sp {{task*init (state <s> ^superstate nil) --> (<s> ^name task ^stats <st> ^goals <g>)"]
    w += [f"(<g> ^goal <g{i}>) (<g{i}> ^n goal{i})" for i in range(len(t.goals))] + ["}"]
    seen = {}
    for (a, x), legal, effects in t.rules():
        k = seen[a, x] = seen.get((a, x), 0) + 1
        w.append(f"sp {{task*propose*{a}*{x}*{k}\n    (state <s> ^name task ^desired <g> -^done yes {legal})\n-->\n"
                 f"    (<s> ^operator <o> +)\n    (<o> ^name play ^act {a} ^arg {x})}}")
        if k > 1 and not isinstance(t, Maze):
            continue
        for i, (c, e) in enumerate(effects):
            real = "" if right else " ^superstate nil"
            tie = f" ^was-x {re.search(r'.x (.)', c)[1]} ^was-y {re.search(r'.y (.)', c)[1]}" if isinstance(t, Maze) else ""
            w.append(f"sp {{task*world*{a}*{x}*{k}*{i}\n    (state <s> ^name task{real} ^operator <o> {c})\n    (<o> ^name play ^act {a} ^arg {x}{tie})\n-->\n    (<s> {e})}}")
    if isinstance(t, Maze):
        # (the operator says where it starts, so that it makes one move)
        w.append("sp {task*from (state <s> ^name task ^operator <o> + ^x <x> ^y <y>) (<o> ^name play) --> (<o> ^was-x <x> ^was-y <y>)}")
    for i, (c, _) in enumerate(t.goals):
        w.append(f"sp {{task*goal*{i} (state <s> ^name task ^desired.n goal{i} {c}) --> (<s> ^done yes ^reward 1)}}")
    if isinstance(t, Blocks):
        w.append("sp {task*fail (state <s> ^name task ^<< a b c d >> gone) --> (<s> ^done yes ^reward 0)}")
    # (after LIMIT moves the episode is broken off. The count is the world's, on a structure under ^stats.)
    w.append("sp {task*count*first (state <s> ^superstate nil ^stats <st> ^operator <o>) (<o> ^name play) (<st> -^count) --> (<st> ^count <c>) (<c> ^moves 1 ^last <o>)}")
    w.append("sp {task*count (state <s> ^superstate nil ^stats.count <c> ^operator <o>) (<o> ^name play) (<c> ^moves <k> ^last { <p> <> <o> }) --> (<c> ^moves <k> - ^moves (+ <k> 1) ^last <p> - ^last <o>)}")
    w.append("sp {task*count*start (state <s> ^superstate nil ^stats <st> ^operator.name start) (<st> ^count <c>) --> (<st> ^count <c> -)}")
    w.append("sp {task*propose*break-off (state <s> ^name task ^superstate nil ^desired -^done yes ^stats.count.moves > %d) --> (<s> ^operator <o> + >) (<o> ^name clear)}" % (LIMIT - 1))
    w.append("sp {task*log*break-off (state <s> ^name task ^superstate nil ^operator.name clear -^reward ^stats <st>) --> (write (crlf) |E 0| (crlf)) (<st> ^one-more yes)}")
    w.append("sp {task*propose*clear (state <s> ^name task ^superstate nil ^done yes) --> (<s> ^operator.name clear)}")
    w.append("sp {task*apply*clear (state <s> ^name task ^operator.name clear ^{ << desired %s >> <a> } <v>) --> (<s> ^<a> <v> -)}" % " ".join(t.features))
    for i, s in enumerate(t.starts):
        f = " ".join(f"^{k} {v}" for k, v in s.items())
        w.append(f"sp {{task*propose*start*{i} (state <s> ^name task ^superstate nil -^desired ^goals.goal <g>) --> (<s> ^operator <o> + =) (<o> ^name start ^goal <g> ^start {i})}}")
        w.append(f"sp {{task*apply*start*{i} (state <s> ^name task ^operator <o>) (<o> ^name start ^goal <g> ^start {i}) --> (<s> ^desired <g> {f})}}")
    w.append("sp {log*start (state <s> ^superstate nil ^operator <o>) (<o> ^name start ^start <i> ^goal.n <n>) --> (write (crlf) |G | <n> | | <i> | | (dc))}")
    w.append("sp {log*move (state <s> ^superstate nil ^operator <o>) (<o> ^name play ^act <a> ^arg <x>) --> (write (crlf) |M | <a> | | <x>)}")
    return "\n".join(w)


def template(t, kind):
    f = {"general": [], "whole": t.features, "hand": t.hand or t.features}[kind]
    if kind == "general":
        return "\n".join(f"sp {{rl*{a}*{x} (state <s> ^name task ^operator <o> +) (<o> ^name play ^act {a} ^arg {x}) --> (<s> ^operator <o> = 0.0)}}" for a, x in t.moves)
    c = " ".join(f"^{a} <v{i}>" for i, a in enumerate(f))
    return f"sp {{rl*task :template (state <s> ^name task ^desired.n <n> ^operator <o> + {c}) (<o> ^name play ^act <a> ^arg <x>) --> (<s> ^operator <o> = 0.0)}}"


# name: (parts, RL rules, other settings)
AGENTS = {
    "rl": ((), "whole", []),
    "think": (("think",), "whole", []),
    "recall": (("think", "recall"), "whole", []),
    "elements": (("think", "recall", "elements"), "whole", []),
    "right": (("think", "right"), "whole", []),
    "rl-hand": ((), "hand", []),
    "think-hand": (("think",), "hand", []),
    "elements-hand": (("think", "recall", "elements"), "hand", []),
    "rl-general": ((), "general", []),
    "attend": (("attend",), "general", []),
    "attend-think": (("think", "attend"), "general", []),
    "all": (("think", "recall", "elements", "attend"), "general", []),
    "all-whole": (("think", "recall", "elements", "attend"), "whole", []),
    "elements-kinds": (("think", "recall", "elements"), "whole", ["decide confidence kinds off"]),
    "elements-records": (("think", "recall", "elements"), "whole", ["decide confidence records off"]),
    "elements-confident": (("think", "recall", "elements"), "whole", ["chunk allow-uncertain-operators on"]),
    "elements-judge": (("think", "recall", "elements"), "whole", ["decide confidence judge off"]),
}


def config(name, task, seed, n):
    parts, rl, more = AGENTS[name]
    t = TASKS[task]()
    src = open(os.path.join(LIB, "all.soar")).read()
    drop = {"think": ("lookahead.soar", "impasse on"), "recall": ("recall.soar", "epmem --set"), "elements": ("elements.soar",), "attend": ("attend.soar", "expectation on")}
    for p, ws in drop.items():
        if p not in parts:
            src = "\n".join(l for l in src.splitlines() if not any(w in l for w in ws))
    src = re.sub(r"^source ", f"source {LIB}/", src, flags=re.M)
    c = [f"decide srand {seed}", "trace 0", "soar max-elaborations 1000", src, f"rl --set discount-rate {GAMMA}",
         f"decide indifferent-selection --epsilon {os.environ.get('EPS', '0.1')}", *more, *os.environ.get("MORE", "").split(";"),
         f"source {HERE}/agents/measure.soar", f"sp {{limit (state <s> ^superstate nil ^stats <st>) --> (<st> ^limit {n})}}",
         world(t, "right" in parts), template(t, rl)]
    if "attend" in parts and os.environ.get("ATTEND"):
        c.append(f"sp {{attend-limit (state <s> ^superstate nil) --> (<s> ^attend-limit {os.environ['ATTEND']})}}")
    return "\n".join(c) + "\n"


def run(job):
    name, task, seed, n = job
    t = TASKS[task]()
    with tempfile.NamedTemporaryFile("w", suffix=".soar") as f:
        f.write(config(name, task, seed, n))
        f.flush()
        try:
            p = subprocess.run(["bash", "-c", "ulimit -v 6000000; exec " + SOAR], input=f"source {f.name}\nrun\ndecide confidence\nstats\nquit\n",
                               capture_output=True, text=True, timeout=float(os.environ.get("TIMEOUT", "1800")))
            out = p.stdout
        except subprocess.TimeoutExpired as e:
            out = (e.stdout or b"").decode()
    score, dc, ep = [], [], re.split(r"^G ", out, flags=re.M)[1:]
    for e in ep:
        g, i, d = re.match(r"goal(\d+) (\d+) (\d+)", e).groups()
        s = dict(t.starts[int(i)])
        dc.append(int(d))
        ms = re.findall(r"^M ([a-z-]+) ([a-z]+)", e, re.M)
        if not re.search(r"^E ", e, re.M):
            break
        for m in ms:
            assert m in list(t.legal(s)), (job, s, m)
            s = t.step(s, m)
        ok = t.goals[int(g)][1](s)
        assert ok or t.fail(s) or len(ms) >= LIMIT, (job, s, g)
        best = t.shortest(t.starts[int(i)], int(g))
        score.append((GAMMA ** (len(ms) - best) if ok else 0.0, len(ms)))
    num = lambda e: int((re.search(e, out) or [0, "0"])[1].replace(",", ""))
    total = num(r"([\d,]+) decisions")
    return score, dc + [total], num(r"Uncertain impasses: (\d+)"), num(r"Failed expectations: (\d+)"), num(r"(\d+) chunks\)"), num(r"Kernel CPU Time: +(\d+)")


def show(task, name, seeds, n):
    with cf.ThreadPoolExecutor(int(os.environ.get("JOBS", os.cpu_count()))) as ex:
        r = list(ex.map(run, [(name, task, s, n) for s in range(1, seeds + 1)]))
    done = [x for x in r if len(x[0]) >= n]
    if not done:
        print(f"{task:10} {name:18} none of {seeds} runs finished; episodes done: {[len(x[0]) for x in r]}", flush=True)
        return
    q = [sum(sum(e[0] for e in x[0][n * k // 4:n * (k + 1) // 4]) / (n * (k + 1) // 4 - n * k // 4) for x in done) / len(done) for k in range(4)]
    per = [sum(e[0] for e in x[0][:n]) / n for x in done]
    m = sum(per) / len(per)
    se = (sum((x - m) ** 2 for x in per) / max(1, len(per) - 1) / len(per)) ** 0.5
    d = [sum((x[1][n] if k == 1 else x[1][n // 2]) - (x[1][n // 2] if k else 0) for x in done) / len(done) / 1000 for k in (0, 1)]
    mv = sum(sum(e[1] for e in x[0][:n]) for x in done) / len(done)
    z = [sum(x[i] for x in done) / len(done) for i in (2, 3, 4, 5)]
    print(f"{task:10} {name:18} " + " ".join(f"{x:5.2f}" for x in q) + f" | {m:5.3f} {se:5.3f} | {mv:7.0f} | {d[0]:8.1f} {d[1]:8.1f} | {z[0]:6.0f} {z[1]:6.0f} {z[2]:6.0f} | {z[3]:5.0f} | {len(done)}", flush=True)


if __name__ == "__main__":
    a = sys.argv[1:]
    seeds, n = int(a[2]) if len(a) > 2 else 8, int(a[3]) if len(a) > 3 else 80
    print(f"{n} episodes. Score by quarter, over all, its standard error | real moves | thousands of decisions, first and second half | impasses: uncertain, failed expectation; rules learned | seconds | runs")
    for task in a[0].split(","):
        for name in a[1].split(","):
            show(task, name, seeds, n)
