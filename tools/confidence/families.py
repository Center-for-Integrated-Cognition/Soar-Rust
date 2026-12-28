#!/usr/bin/env python3
"""The task families (SoarGroup/soar-lean-agents, Tasks/Families), written again so that they can use RL.

Usage: families.py SOAR-LEAN-AGENTS WORLDGEN OUT
       ROSIE=OUT ... tools/confidence/tasks.py (or select.py) kenken/kenken-4-1,... AGENTS

WORLDGEN: the folder worldgen of SoarLean-2026-12-08-release.zip (worldspec_py.py, spec_backend.py). OUT gets a folder for
each problem, in the form of the Rosie tasks, so that tasks.py and select.py run them.

The families have 68 variants, most of them other ways to solve the same problem. What is written here is each problem once,
in the families in which there is something to choose: the description that the family has in English (its *-spec.py), and the
starts, goals and cages of the variants. RL needs an end with a reward for each try, so two descriptions change:
  - knights: one tour, a try is over when the knight is stuck (the family counts 100 closed tours and backs up)
  - left-right: right is the goal, left is a failure (the family has the rewards 1 and -1 itself)
Left out: hello-world, counting, pyramid, arithmetic, wizards (never two operators to choose from) and tictactoe (an opponent).
The fifteen puzzle has the start of December 28, 2026; the one before could not reach the goal.
"""
import glob, itertools, math, os, re, subprocess, sys

ROOT, WG, OUT = (os.path.abspath(x) for x in sys.argv[1:4])
FAM = f"{ROOT}/Tasks/Families"
sys.path.insert(0, f"{FAM}/english-tools")
from common import world

WORD = "zero one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen".split()


def spec(family):
    return open(f"{FAM}/{family}/english/{family}/{family}-spec.py").read()


def put(text, old, new):
    assert text.count(old) == 1, (old, text.count(old))
    return text.replace(old, new)


def build(family, name, text, objects):
    d = f"{OUT}/{family}/{name}"
    os.makedirs(d, exist_ok=True)
    open(f"{d}/{name}-spec.py", "w").write(text)
    open(f"{d}/init.world", "w").write(objects)
    subprocess.run([sys.executable, f"{WG}/worldspec_py.py", f"{name}-spec.py", "json", "init.world", f"{name}.json"],
                   cwd=d, check=True, stdout=subprocess.DEVNULL)
    subprocess.run([sys.executable, "spec_backend.py", f"{d}/{name}.json", f"{d}/{name}-rules.soar"],
                   cwd=WG, check=True, stdout=subprocess.DEVNULL)
    open(f"{d}/{name}.soar", "w").write(f"source {name}-rules.soar\n")
    print(f"{family}/{name}")


def stored(family):
    return open(glob.glob(f"{FAM}/{family}/english/{family}/init-*.world")[0]).read()


def blocks(name, on, goal):
    names = sorted(on)
    text = spec("blocks-world")
    text = re.sub(r"goal=ex\(.*\), goalStmts", "goal=ex(" + ", ".join(f"rel('on', H('{a}'), H('{b}'))" for a, b in goal) + "), goalStmts", text)
    objs = [("table", "table", {})] + [("block", b, {}) for b in names]
    build("blocks-world", name, text, world(objs, {"on": sorted(on.items())}))


def sliding(name, n, start, target):
    """start and target: the tiles in reading order, 0 for the blank"""
    square = lambda i: f"square-{'abcd'[i // n]}{'pqrs'[i % n]}"
    tile = lambda t: WORD[t] if t else "blank"
    text = re.sub(r"TARGET = \{.*?\}", "TARGET = " + repr({square(i): tile(t) for i, t in enumerate(target)}), spec("eight-puzzle"), flags=re.S)
    near = [(square(i), square(j)) for i in range(n * n) for j in range(n * n)
            if abs(i // n - j // n) + abs(i % n - j % n) == 1]
    objs = [("square", square(i), {}) for i in range(n * n)] + [("tile", tile(t), {}) for t in range(1, n * n)] + [("blank", "blank", {})]
    build("eight-puzzle", name, text, world(objs, {"at": [(tile(t), square(i)) for i, t in enumerate(start)], "next-to": near}))


def cages(variant):
    """[(cells, kind, target)] and the size, read from the allowed tuples of values in the family's World version"""
    zipped = f"{OUT}/world-lean"
    if not os.path.isdir(zipped):
        subprocess.run(["unzip", "-qo", f"{FAM}/families-world-lean-2026-12-07.zip", "kenken/*", "-d", zipped], check=True)
    t = re.sub(r"\s+", " ", open(f"{zipped}/kenken/world-lean/{variant}/initialize-kenken.soar").read())
    cand = {v: (int(c), int(x)) for v, c, x in re.findall(r"\((<ov\d+>) \^object-handle \S+ [^)]*?\^coord (\d+) \^value (\d+)", t)}
    rows = {}
    for v, tup in re.findall(r"\(<r\d+> \^argument1 (<ov\d+>) \^argument2 (<ot\d+>)\)", t):
        rows.setdefault(tup, {})[cand[v][0]] = cand[v][1]
    n = max(c // 10 for c, _ in cand.values())
    by = {}
    for r in rows.values():
        by.setdefault(tuple(sorted(r)), set()).add(tuple(r[c] for c in sorted(r)))
    assert sorted(c for cs in by for c in cs) == sorted({c for c, _ in cand.values()}), variant
    out = []
    for cs, allowed in sorted(by.items()):
        # (^coord is column, row)
        cells = [(c % 10, c // 10) for c in cs]
        ok = lambda v: all(a == b or (x != y and p != q) or v[i] != v[j] for i, (a, (x, p)) in enumerate(zip(cs, cells))
                           for j, (b, (y, q)) in enumerate(zip(cs, cells)) if i < j)
        every = [v for v in itertools.product(range(1, n + 1), repeat=len(cs)) if ok(v)]
        kinds = {"add": sum, "mul": math.prod}
        if len(cs) == 2:
            kinds |= {"sub": lambda v: abs(v[0] - v[1]), "div": lambda v: max(v) / min(v)}
        fit = [(k, f(next(iter(allowed)))) for k, f in kinds.items()
               if {v for v in every if f(v) == f(next(iter(allowed)))} == allowed]
        assert fit, (variant, cells, allowed)
        out.append((cells, fit[0][0], int(fit[0][1])))
    return n, out


def kenken(name):
    n, cs = cages(name)
    text = spec("kenken")
    text = put(text, "has('l', 'row', 'eq', n(4)), has('l', 'column', 'eq', n(4))", f"has('l', 'row', 'eq', n({n})), has('l', 'column', 'eq', n({n}))")
    text = put(text, "('max-evaluation-depth', '16')", f"('max-evaluation-depth', '{n * n}')")
    text = re.sub(r"\(6, '.*?'\)", f"(6, 'This instance is the {n} x {n} puzzle {name}.')", text)
    cell = lambda r, c: f"cell-{r}-{c}"
    order = [(r, c) for r in range(1, n + 1) for c in range(1, n + 1)]
    objs = [("cell", cell(r, c), dict(row=r, column=c, value=0, turn=int((r, c) == (1, 1)))) for r, c in order]
    objs += [("number", WORD[i], dict(number=i)) for i in range(1, n + 1)]
    inc = []
    for i, (cells, kind, t) in enumerate(cs):
        g = "cage-" + "abcdefghijklmnopqrstuvwxyz"[i]
        objs.append(("cage", g, dict(kind=kind, size=len(cells), target=t, square=t * t, filled=0, sum=0, product=1, difference=0, ratio=0)))
        inc += [(cell(r, c), g) for r, c in cells]
    build("kenken", name, text, world(objs, {"in-cage": inc, "empty": [(cell(*x),) for x in order],
                                            "next": [(cell(*a), cell(*b)) for a, b in zip(order, order[1:])]}))


KNIGHTS = '''# One knight's tour (statements 1 to 3 of the family's english-input.txt).
from worldspec_py import *
def n(i): return val(num(i))
TASK = task(
  name='knights', title="Knight's tour (families, one tour)", folder='Families/knights', lean_name='knightsOneTour',
  statements=[
    (1, 'A chess knight moves in an L: two squares in one direction and one square at right angles.'),
    (2, 'Starting from a given square, move the knight so that it lands on every square of the board exactly once.'),
    (3, 'This instance uses a SIZE x SIZE board, and the knight starts on b3 (column 2, row 3).')],
  world_rels=['knight-move', 'at'],
  flags=[('max-evaluation-depth', 'ALL')],
  ops=[
    dict(name='move', params=[('n', 'knight'), ('t', 'square')], stmts=[1, 2],
         pre=[rel('at', V('n'), V('q')), rel('knight-move', V('q'), V('t')), has('t', 'visited', 'eq', n(0))],
         bind=[rel('at', V('n'), V('old'))],
         effects=[e_change('at', [V('n'), V('old')], 2, V('t')), e_update('t', 'visited', n(1)),
                  e_update('n', 'steps', plus(prop('n', 'steps'), n(1)))],
         report=[])],
  goal=ex(obj('n', 'knight'), has('n', 'steps', 'eq', n(ALL))), goalStmts=[2],
  assumptions=[])
'''


def knights(name, n):
    square = lambda c, r: f"square-{'abcdefgh'[c - 1]}{r}"
    at = [(c, r) for r in range(1, n + 1) for c in range(1, n + 1)]
    objs = [("square", square(*x), dict(visited=int(x == (2, 3)))) for x in at] + [("knight", "knight", dict(steps=1))]
    jump = [(square(*a), square(*b)) for a in at for b in at if {abs(a[0] - b[0]), abs(a[1] - b[1])} == {1, 2}]
    build("knights", name, KNIGHTS.replace("SIZE", str(n)).replace("ALL", str(n * n)),
          world(objs, {"knight-move": jump, "at": [("knight", square(2, 3))]}))


if __name__ == "__main__":
    abc = [("a", "b"), ("b", "c"), ("c", "table")]
    blocks("blocks-world", {"a": "table", "b": "table", "c": "a"}, abc)                         # (most variants)
    blocks("blocks-world-random", {"a": "table", "b": "table", "c": "table"}, abc)
    blocks("blocks-world-relevant", {"a": "b", "b": "table", "c": "table"}, abc)
    blocks("blocks-world-rl", {"a": "table", "b": "d", "c": "a", "d": "table"}, abc[:2] + [("c", "d"), ("d", "table")])
    blocks("blocks-world-simple", {"a": "table", "b": "e", "c": "a", "d": "table", "e": "d"}, abc[:2] + [("c", "d"), ("d", "e"), ("e", "table")])
    sliding("eight-puzzle", 3, [2, 1, 7, 8, 6, 0, 3, 4, 5], [1, 8, 7, 2, 0, 6, 3, 4, 5])
    sliding("fifteen-puzzle", 4, [0, 1, 2, 3, 5, 7, 8, 4, 9, 6, 10, 12, 13, 14, 11, 15], [*range(1, 16), 0])
    for v in "4-1 4-2 4-3 4-4 4-5 4-6 4-7 5-1 5-2 5-3 5-4 5-5 6-1 6-2 6-3 6-4".split():
        kenken("kenken-" + v)
    knights("knights-6", 6)
    knights("knights-8", 8)
    text = put(spec("left-right"), "goal=ex(A, has('a', 'moved', 'eq', n(1))), goalStmts=[1],", "goal=ex(A, has('a', 'location', 'eq', n(1))), goalStmts=[2],\n"
               "  failures=[dict(name='left', stmts=[2], cond=ex(A, has('a', 'location', 'eq', n(-1))))],")
    text = re.sub(r"  rewards=\[.*?\n  rl=True,\n", "", text, flags=re.S)
    build("left-right", "left-right", text, stored("left-right"))
    for f in ("missionaries-cannibals", "towers-of-hanoi", "water-jug"):
        build(f, f, spec(f), stored(f))
