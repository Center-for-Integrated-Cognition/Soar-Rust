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
Parts: think (the uncertain impasse with lookahead), recall, models, explore, elements, attend; right (the world's own rules are the model).
RL rules to start with: general (the operator alone), whole (the operator, the goal and all of the
situation), hand (those of the situation that matter, picked by a person).

FORM=objects: the same tasks with their situation in objects and relations on ^world, in the form of
World-Conventions, and operators with ^argument1..2 (library/world.soar). The default is constants on the state.

EXPLORE=N: before its first task the agent makes N moves with no goal, at random (FORM=objects).

The score of an episode is 0.95^(moves beyond the shortest way), and 0 if it fails
or takes more than MOVES moves (200), when the world starts the next episode.
"""
import collections, concurrent.futures as cf, itertools, os, random, re, subprocess, sys, tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
LIB = os.path.join(HERE, "..", "..", "library")
SOAR = os.environ.get("SOAR_RUST", "soar-lite")
GAMMA = 0.95
LIMIT = int(os.environ.get("MOVES", "200"))
FORM = os.environ.get("FORM", "constants")
EXPLORE = int(os.environ.get("EXPLORE", "0"))


# Each task: features (name -> values), the goals, the starts, legal(s) and step(s, move) here, and the same as Soar rules:
# legal conditions and effects. A move is (act, arg). The run is replayed here, so the two are compared.
#
# For FORM=objects: `schema` says what each feature is: a relation of a thing to the object that is its value, a property of
# an object, or (None) something that follows from the others. `op` gives the name and the arguments of a move.
class Task:
    hand = None
    derived = ""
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
        self.schema = {"x": ("property", "robot", "x"), "y": ("property", "robot", "y")}
        self.objects = {"robot": "robot"}

    def op(self, a, x):
        return a, f"^direction {x}", []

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
        # (a broken block is on `gone`)
        self.schema = {b: ("relation", "on", b) for b in self.B}
        self.objects = {**{b: "block" for b in self.B}, "table": "table", "gone": "floor"}

    def op(self, a, x):
        return "move", "", [a[-1], x]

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
        self.schema = {"at": ("relation", "at", "robot"), "holding": None, "drawer": ("property", "drawer", "state"),
                       "painted": ("property", "board", "painted"), "charged": ("property", "drill", "charged"),
                       **{t: ("relation", "in", t) for t in self.THINGS}}
        self.derived = "sp {task*holds (state <s> ^flags <f> ^world.in <r>) (<f> ^facts yes) (<r> ^argument1.object-handle <t> ^argument2.object-handle hand) --> (<f> ^holding <t>)}\n" \
            "sp {task*holds*none (state <s> ^flags <f> ^world <w>) (<f> ^facts yes) -{(<w> ^in.argument2.object-handle hand)} --> (<f> ^holding none)}"
        self.objects = {"robot": "robot", "hand": "hand", "drawer": "drawer", "board": "board",
                        **{p: "place" for p in self.PLACES}, **{t: "thing" for t in self.THINGS}}

    def op(self, a, x):
        return (a + "-here", "", []) if x == "here" else (a + "-in", "", [x]) if a == "put" else (a, "", [x])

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
    if FORM == "objects":
        return object_world(t, right)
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
    w.append("sp {task*apply*clear (state <s> ^name task ^operator.name clear ^{ << desired %s >> <a> } <v>) --> (<s> ^<a> <v> -)}" % " ".join(t.features))
    for i, s in enumerate(t.starts):
        f = " ".join(f"^{k} {v}" for k, v in s.items())
        w.append(f"sp {{task*propose*start*{i} (state <s> ^name task ^superstate nil -^desired ^goals.goal <g>) --> (<s> ^operator <o> + =) (<o> ^name start ^goal <g> ^start {i})}}")
        w.append(f"sp {{task*apply*start*{i} (state <s> ^name task ^operator <o>) (<o> ^name start ^goal <g> ^start {i}) --> (<s> ^desired <g> {f})}}")
    w.append("sp {log*move (state <s> ^superstate nil ^operator <o>) (<o> ^name play ^act <a> ^arg <x>) --> (write (crlf) |M | <a> | | <x>)}")
    return "\n".join(w) + "\n" + around()


def object_effect(t, e):
    """`^a <v> - ^a b` (one or more) as conditions on the objects and relations, and the actions."""
    c, r = [], []
    for k, (f, old, new) in enumerate(re.findall(r"\^(\S+) (\S+) - \^\S+ (\S+)", e)):
        kind = t.schema.get(f, ("relation", "in", f))  # (`<h>`: the thing held)
        if kind is None:
            continue
        if kind[0] == "relation":
            c.append(f"(<w> ^{kind[1]} <r{k}> ^objects.object <n{k}>) (<r{k}> ^argument1.object-handle {kind[2]} ^argument2 <o{k}>) "
                     f"(<o{k}> ^object-handle {old}) (<n{k}> ^object-handle {new})")
            r.append(f"(<r{k}> ^argument2 <o{k}> - <n{k}>)")
        else:
            c.append(f"(<w> ^objects.object <n{k}>) (<n{k}> ^object-handle {kind[1]} ^{kind[2]} {old})")
            r.append(f"(<n{k}> ^{kind[2]} {old} - {new})")
    return " ".join(c), " ".join(r)


def object_op(t, a, x, var="<o>"):
    n, consts, args = t.op(a, x)
    return f"^name {n} {consts} " + " ".join(f"^argument{i + 1}.object-handle {h}" for i, h in enumerate(args))


def object_world(t, right):
    """The same task in objects and relations. Its own rules read the situation from ^flags, worked out in each state."""
    F = "^flags <f>) (<f> ^facts yes"
    on = lambda c: c.replace("(<s> ^name <n>", "(<f> ^facts yes").replace("(<s> ", "(<f> ")
    w = ["sp {task*init (state <s> ^superstate nil) --> (<s> ^name task ^stats <st> ^goals <g>)"]
    w += [f"(<g> ^goal <g{i}>) (<g{i}> ^n goal{i})" for i in range(len(t.goals))] + ["}"]
    w.append("sp {task*problem-space (state <s> ^name task) --> (<s> ^problem-space <p>) (<p> ^name task ^copy-relation at)}")
    w.append("sp {task*facts (state <s> ^name task ^world) --> (<s> ^flags <f>) (<f> ^facts yes)}")
    for f, k in t.schema.items():
        if k and k[0] == "relation":
            w.append(f"sp {{task*facts*{f} (state <s> ^flags <f> ^world.{k[1]} <r>) (<f> ^facts yes) (<r> ^argument1.object-handle {k[2]} ^argument2.object-handle <v>) --> (<f> ^{f} <v>)}}")
        elif k:
            w.append(f"sp {{task*facts*{f} (state <s> ^flags <f> ^world.objects.object <o>) (<f> ^facts yes) (<o> ^object-handle {k[1]} ^{k[2]} <v>) --> (<f> ^{f} <v>)}}")
    w.append(t.derived)
    seen = {}
    for (a, x), legal, effects in t.rules():
        k = seen[a, x] = seen.get((a, x), 0) + 1
        n, consts, args = t.op(a, x)
        obs = " ".join(f"(<w> ^objects.object <a{i}>) (<a{i}> ^object-handle {h})" for i, h in enumerate(args))
        w.append(f"sp {{task*propose*{a}*{x}*{k}\n    (state <s> ^name task ^desired <g> -^done yes ^world <w> {F} {on(legal)})\n    {obs}\n-->\n"
                 f"    (<s> ^operator <o> +)\n    (<o> ^name {n} {consts} ^task-operator true {' '.join(f'^argument{i + 1} <a{i}>' for i in range(len(args)))})}}")
        if k > 1 and not isinstance(t, Maze):
            continue
        for i, (c, e) in enumerate(effects):
            tie = re.findall(r"\d", c) if isinstance(t, Maze) else ""
            # (the move is made once: a note on the operator says where it starts)
            tie = f" ^note.from {tie[0]}-{tie[1]}" if tie else ""
            cond, act = object_effect(t, e)
            w.append(f"sp {{task*world*{a}*{x}*{k}*{i}\n    (state <s> ^name task{'' if right else ' ^superstate nil'} ^operator <o> ^world <w> {F} {on(c)})\n    (<o> {object_op(t, a, x)}{tie})\n    {cond}\n-->\n    {act}}}")
    if isinstance(t, Maze):
        w.append("sp {task*from (state <s> ^name task ^operator <o> + ^flags <f>) (<f> ^x <x> ^y <y>) (<o> ^name go) --> (<o> ^note <n>) (<n> ^from (concat <x> |-| <y>))}")
    for i, (c, _) in enumerate(t.goals):
        w.append(f"sp {{task*goal*{i} (state <s> ^name task ^desired.n goal{i} {F} {c}) --> (<s> ^done yes ^reward 1)}}")
    if isinstance(t, Blocks):
        w.append(f"sp {{task*fail (state <s> ^name task {F} ^<< a b c d >> gone) --> (<s> ^done yes ^reward 0)}}")
    for i, s in enumerate(t.starts):
        w.append(f"sp {{task*propose*start*{i} (state <s> ^name task ^superstate nil -^desired ^goals.goal <g>) --> (<s> ^operator <o> + =) (<o> ^name start ^goal <g> ^start {i})}}")
        o = " ".join(f"(<os> ^object <x-{h}> ^{y} <x-{h}>) (<x-{h}> ^object-handle {h} ^type {y})" for h, y in t.objects.items())
        r = ""
        for n, (f, k) in enumerate(t.schema.items()):
            if k and k[0] == "relation":
                r += f" (<w> ^{k[1]} <r{n}>) (<r{n}> ^argument1 <x-{k[2]}> ^argument2 <x-{s[f]}>)"
            elif k:
                r += f" (<x-{k[1]}> ^{k[2]} {s[f]})"
        w.append(f"sp {{task*apply*start*{i} (state <s> ^name task ^operator <o>) (<o> ^name start ^goal <g> ^start {i}) --> (<s> ^desired <g> ^world <w>) (<w> ^real true ^objects <os>) {o}{r}}}")
    w.append("sp {task*apply*clear (state <s> ^name task ^operator.name clear ^{ << desired world >> <a> } <v>) --> (<s> ^<a> <v> -)}")
    for a, x in t.moves:
        w.append(f"sp {{log*move*{a}*{x} (state <s> ^superstate nil ^operator <o>) (<o> {object_op(t, a, x)}) --> (write (crlf) |M {a} {x}|)}}")
    return "\n".join(w + around(len(t.starts)).replace("(<o> ^name play)", "(<o> ^task-operator true)").split("\n"))


def around(starts=0):
    """What both forms have in common: breaking off, the end of an episode, the log."""
    w = []
    # (after LIMIT moves the episode is broken off. The count is the world's, on a structure under ^stats.)
    w.append("sp {task*count*first (state <s> ^superstate nil ^stats <st> ^operator <o>) (<o> ^name play) (<st> -^count) --> (<st> ^count <c>) (<c> ^moves 1 ^last <o>)}")
    w.append("sp {task*count (state <s> ^superstate nil ^stats.count <c> ^operator <o>) (<o> ^name play) (<c> ^moves <k> ^last { <p> <> <o> }) --> (<c> ^moves <k> - ^moves (+ <k> 1) ^last <p> - ^last <o>)}")
    w.append("sp {task*count*start (state <s> ^superstate nil ^stats <st> ^operator.name start) (<st> ^count <c>) --> (<st> ^count <c> -)}")
    w.append("sp {task*propose*break-off (state <s> ^name task ^superstate nil ^desired -^done yes ^stats.count.moves > %d) --> (<s> ^operator <o> + >) (<o> ^name clear)}" % (LIMIT - 1))
    w.append("sp {task*log*break-off (state <s> ^name task ^superstate nil ^operator.name clear -^reward -^desired.n explore ^stats <st>) --> (write (crlf) |E 0| (crlf)) (<st> ^one-more yes)}")
    w.append("sp {task*propose*clear (state <s> ^name task ^superstate nil ^done yes) --> (<s> ^operator.name clear)}")
    if EXPLORE:
        # (the goal `explore` is never reached; after EXPLORE moves, the tasks. No RL rule is made for it.)
        w.append("sp {explore*goal (state <s> ^superstate nil ^goals <g>) --> (<g> ^explore <e>) (<e> ^n explore)}")
        w.append("sp {explore*exploring (state <s> ^superstate nil ^stats <st>) (<st> ^limit) -(<st> ^explored >= %d) --> (<st> ^exploring yes)}" % EXPLORE)
        w.append("sp {explore*count*first (state <s> ^superstate nil ^desired.n explore ^stats <st> ^operator.task-operator true) -(<st> ^explored) --> (<st> ^explored 1)}")
        w.append("sp {explore*count (state <s> ^superstate nil ^desired.n explore ^stats <st> ^operator <o>) (<o> ^task-operator true) (<st> ^explored <n> ^count.last <> <o>) --> (<st> ^explored <n> - ^explored (+ <n> 1))}")
        w.append("sp {explore*start (state <s> ^superstate nil ^stats.exploring yes ^operator <o> +) (<o> ^name start -^goal.n explore) --> (<s> ^operator <o> -)}")
        w.append("sp {explore*start*over (state <s> ^superstate nil ^stats <st> ^operator <o> +) (<st> -^exploring) (<o> ^name start ^goal.n explore) --> (<s> ^operator <o> -)}")
        w.append("sp {explore*indifferent (state <s> ^superstate nil ^desired.n explore ^operator <o> +) (<o> ^task-operator true) --> (<s> ^operator <o> =)}")
        w.append("sp {explore*over (state <s> ^name task ^superstate nil ^desired.n explore -^done yes ^stats <st>) (<st> -^exploring) --> (<s> ^operator <o> + >) (<o> ^name clear)}")
        w += [f"sp {{explore*propose*start*{i} (state <s> ^name task ^superstate nil -^desired ^goals.explore <g>) --> (<s> ^operator <o> + =) (<o> ^name start ^goal <g> ^start {i})}}" for i in range(starts)]
        w.append("sp {explore*log (state <s> ^superstate nil ^desired.n explore ^operator.name clear) --> (write (crlf) |E explore| (crlf))}")
    w.append("sp {log*start (state <s> ^superstate nil ^operator <o>) (<o> ^name start ^start <i> ^goal.n <n>) --> (write (crlf) |G | <n> | | <i> | | (dc))}")
    return "\n".join(w)


def object_template(t, f):
    c, r = "", []
    for i, a in enumerate(f):
        k = t.schema[a]
        if k and k[0] == "relation":
            c += f" (<w> ^{k[1]} <r{i}>) (<r{i}> ^argument1.object-handle {k[2]} ^argument2.object-handle <v{i}>)"
        elif k:
            c += f" (<w> ^objects.object <x{i}>) (<x{i}> ^object-handle {k[1]} ^{k[2]} <v{i}>)"
    for n, consts, args in sorted({(n, c.split(" ")[0], len(g)) for n, c, g in (t.op(*m) for m in t.moves)}):
        o = (f" {consts} <c>" if consts else "") + "".join(f" ^argument{i + 1}.object-handle <h{i}>" for i in range(args))
        r.append(f"sp {{rl*task*{n} :template (state <s> ^name task ^desired.n {{ <n> <> explore }} ^world <w> ^operator <o> +) (<o> ^name {n}{o}){c} --> (<s> ^operator <o> = 0.0)}}")
    return "\n".join(r)


def template(t, kind):
    f = {"general": [], "whole": t.features, "hand": t.hand or t.features}[kind]
    if FORM == "objects":
        return object_template(t, f)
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
    "models": (("think", "recall", "models"), "whole", []),
    "explore": (("think", "recall", "models", "explore"), "whole", []),  # (library/all.soar as it is)
    "right": (("think", "right"), "whole", []),
    "rl-hand": ((), "hand", []),
    "think-hand": (("think",), "hand", []),
    "elements-hand": (("think", "recall", "elements"), "hand", []),
    "rl-general": ((), "general", []),
    "attend": (("attend",), "general", []),
    "attend-think": (("think", "attend"), "general", []),
    "all-attend": (("think", "recall", "elements", "attend"), "general", []),
    "elements-kinds": (("think", "recall", "elements"), "whole", ["decide confidence kinds off"]),
    "elements-records": (("think", "recall", "elements"), "whole", ["decide confidence records off"]),
    "elements-confident": (("think", "recall", "elements"), "whole", ["chunk allow-uncertain-operators on"]),
    "elements-judge": (("think", "recall", "elements"), "whole", ["decide confidence judge off"]),
}


def config(name, task, seed, n):
    parts, rl, more = AGENTS[name]
    t = TASKS[task]()
    src = open(os.path.join(LIB, "all.soar")).read()
    drop = {"think": ("lookahead.soar", "impasse on"), "recall": ("recall.soar", "epmem --set"), "models": ("models.soar",), "explore": ("explore.soar",)}
    for p, ws in drop.items():
        if p not in parts:
            src = "\n".join(l for l in src.splitlines() if not any(w in l for w in ws))
    # (what all.soar leaves out)
    src += "".join("\n" + l for p, l in (("elements", "source elements.soar"), ("attend", "decide confidence expectation on\nsource attend.soar")) if p in parts)
    src = re.sub(r"^source ", f"source {LIB}/", src, flags=re.M)
    c = [f"decide srand {seed}", "trace 0", "soar max-elaborations 1000", src, f"rl --set discount-rate {GAMMA}",
         f"decide indifferent-selection --epsilon {os.environ.get('EPS', '0.1')}", *more, *os.environ.get("MORE", "").split(";"),
         f"source {HERE}/agents/measure.soar", f"sp {{limit (state <s> ^superstate nil ^stats <st>) --> (<st> ^limit {n})}}",
         world(t, "right" in parts), template(t, rl)]
    if "attend" in parts and os.environ.get("ATTEND"):
        c.append(f"sp {{attend-limit (state <s> ^superstate nil) --> (<s> ^attend-limit {os.environ['ATTEND']})}}")
    return "\n".join(c) + "\n"


# How good is the model an agent has learned? Before each move in the world: what would it say the move does? This is
# worked out here, from the moves made so far, by what the libraries do. The agent does nothing for it.
class Exact:
    """recall.soar and elements.soar: what the move did the last time in the same situation."""

    def __init__(self, t):
        self.past = {}

    def says(self, s, m):
        return self.past.get((tuple(sorted(s.items())), m))

    def learn(self, s, m, new):
        self.past[tuple(sorted(s.items())), m] = new


class General:
    """models.soar."""

    def __init__(self, t):
        self.t, self.elements = t, collections.defaultdict(list)

    def facts(self, s):
        if FORM != "objects":
            return {("state", f, v) for f, v in s.items()}
        return {k + (s[f],) for f, k in self.t.schema.items() for k in [k and (k[0], k[1] if k[0] == "relation" else k[2], k[2] if k[0] == "relation" else k[1])] if k}

    def names(self, facts, m):
        """What each object is called: its part in the operator, if it has one."""
        args = self.t.op(*m)[2] if FORM == "objects" else []
        rel = [f[1:] for f in facts if f[0] == "relation"]
        ways = [{x: f"argument{i + 1}"} for i, x in enumerate(args)]
        one = lambda found, x: {next(iter(found)): x} if len(found) == 1 else {}
        kinds = {r for r, _, _ in rel}
        ways += [w for i, x in enumerate(args) for w in [both(one({c for k, b, c in rel if (k, b) == (r, x)}, f"{r} of argument{i + 1}") for r in kinds)]]
        ways += [w for i, x in enumerate(args) for w in [both(one({b for k, b, c in rel if (k, c) == (r, x)}, f"{r} to argument{i + 1}") for r in kinds)]]
        ways += [both({c: f"the {r}"} for r, b, c in rel if sum(k == r for k, _, _ in rel) == 1)]
        out = {}
        for w in ways:
            # (two names that are equally good are not used)
            out = {**{x: n for x, n in w.items()}, **out}
        return {x: n for x, n in out.items() if n}

    def put(self, facts, names):
        g = lambda x: names.get(x, x)
        return frozenset((k, n, g(a), g(b)) if k == "relation" else (k, n, g(a), b) if k == "property" else (k, n, *r)
                         for f in facts for k, n, *r in [f] for a, b in [r if len(r) == 2 else (0, 0)])

    def op(self, m):
        return self.t.op(*m)[:2] if FORM == "objects" else m

    def says(self, s, m):
        facts = self.facts(s)
        names = self.names(facts, m)
        now, back = self.put(facts, names), {n: x for x, n in names.items()}
        able = [e for e in self.elements[self.op(m)] if e["gone"] <= now and all(n in back for n in e["called"])]
        hold = [e for e in able if e["if"] <= now]
        hold = [e for e in hold if not any(e["if"] < f["if"] for f in hold)]
        if not able:
            return None
        e = max(hold or able, key=lambda e: e["n"])
        return frozenset(facts) - self.put(e["gone"], back) | self.put(e["new"], back)

    def learn(self, s, m, new):
        old, new = self.facts(s), self.facts(new)
        names = self.names(old, m)
        now, gone, new = self.put(old, names), self.put(old - new, names), self.put(new - old, names)
        es = self.elements[self.op(m)]
        same = lambda e: (e["gone"], e["new"]) == (gone, new)
        fit = [e for e in es if same(e) and not any(e["if"] & now <= f["if"] for f in es if not same(f))]
        if fit:
            e = max(fit, key=lambda e: e["if"] <= now)
            e["if"] &= now
            e["n"] += 1
        else:
            words = {x for f in gone | new for x in f[2:]}
            es.append({"if": now, "gone": gone, "new": new, "n": 0, "called": words & set(names.values())})


def both(dicts):
    """All of them in one. A key with two values gets none."""
    out = {}
    for d in dicts:
        for k, v in d.items():
            out[k] = v if out.get(k, v) == v else None
    return out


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
    score, dc, model, ep = [], [], [], re.split(r"^G ", out, flags=re.M)[1:]
    parts = AGENTS[name][0]
    learner = (General if "models" in parts else Exact)(t) if "recall" in parts else None
    explored = 0
    for e in ep:
        g, i, d = re.match(r"(?:goal)?(\d+|explore) (\d+) (\d+)", e).groups()
        s = dict(t.starts[int(i)])
        if g != "explore":
            dc.append(int(d))
        ms = re.findall(r"^M ([a-z-]+) ([a-z]+)", e, re.M)
        if not re.search(r"^E ", e, re.M):
            break
        for m in ms:
            assert m in list(t.legal(s)), (job, s, m)
            new = t.step(s, m)
            if learner:
                said = learner.says(s, m)
                model.append("none" if said is None else "right" if said in (new, learner.facts(new) if "models" in parts else 0) else "wrong")
                learner.learn(s, m, new)
            s = new
        if g == "explore":
            explored += len(ms)
            continue
        ok = t.goals[int(g)][1](s)
        assert ok or t.fail(s) or len(ms) >= LIMIT, (job, s, g)
        best = t.shortest(t.starts[int(i)], int(g))
        score.append((GAMMA ** (len(ms) - best) if ok else 0.0, len(ms)))
    num = lambda e: int((re.search(e, out) or [0, "0"])[1].replace(",", ""))
    total = num(r"([\d,]+) decisions")
    return score, dc + [total], num(r"Uncertain impasses: (\d+)"), num(r"Failed expectations: (\d+)"), num(r"(\d+) chunks\)"), num(r"Kernel CPU Time: +(\d+)"), model, explored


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
    # (with those of the exploration)
    moves = [x[7] + sum(e[1] for e in x[0][:n]) for x in done]
    mv = sum(moves) / len(done)
    mse = (sum((x - mv) ** 2 for x in moves) / max(1, len(moves) - 1) / len(moves)) ** 0.5
    reached = sum(sum(e[0] > 0 for e in x[0][:n]) / n for x in done) / len(done)
    share = lambda w: 100 * sum(x[6].count(w) / max(1, len(x[6])) for x in done) / len(done)
    z = [sum(x[i] for x in done) / len(done) for i in (2, 3, 4, 5)]
    print(f"{task:10} {name:18} {mv:7.0f} {mse:5.0f} | {d[0]:8.1f} {d[1]:8.1f} | {share('right'):4.0f} {share('wrong'):4.0f} {share('none'):4.0f} | " + " ".join(f"{x:5.2f}" for x in q) + f" | {m:5.3f} {se:5.3f} | {z[0]:6.0f} {z[1]:6.0f} {z[2]:6.0f} | {z[3]:5.0f} | {len(done)} | {100 * reached:3.0f}", flush=True)


if __name__ == "__main__":
    a = sys.argv[1:]
    seeds, n = int(a[2]) if len(a) > 2 else 8, int(a[3]) if len(a) > 3 else 80
    print(f"{n} episodes. Moves in the world, standard error | thousands of decisions, first and second half | the model on the moves made, %: right, wrong, no prediction | score by quarter, over all, its standard error | impasses: uncertain, failed expectation; rules learned | seconds | runs | goals reached, %")
    for task in a[0].split(","):
        for name in a[1].split(","):
            show(task, name, seeds, n)
