#!/usr/bin/env python3
"""The task families' own agents (World versions generated through Lean), with an end and a reward, so that they can use RL.

Usage: families_own.py SOAR-LEAN-AGENTS OUT
       ROSIE=OUT ... tools/confidence/tasks.py (or select.py) kenken/own-kenken-4-1,... AGENTS

families.py starts from the families' descriptions in English. The families' own agents know more: how to rule out candidates in
KenKen, which square a knight should take next, which block goes where. Here their rules are taken as they are, from
the newest Tasks/Families/families-world-lean-*.zip. Added: a rule that says when the goal is reached (from the ^desired of the task),
and comments that tell tasks.py what makes up a situation for RL, which operators RL chooses among, and the longest try.
Two changes, both in the knight's tour: it ends after one closed tour (the family counts 100), and its problem space declares that a
copy of the state has the squares' ^jump relations. Without them nothing can be looked ahead (the family's agent never does).
"""
import glob, os, re, sys, zipfile

# variant: (objects' attributes, relations, operators to choose from, their other attributes, most actions in a try)
BLOCKS = ("", "on", "move-block", "", 200)
KENKEN = ("mark gcell", "", "guess choose-cell-2 choose-cell-3", "", 5000)
OWN = {f"kenken/kenken-{v}": KENKEN for v in "4-1 4-2 4-3 4-4 4-5 4-6 4-7 5-1 5-2 5-3 5-4 5-5 6-1 6-2 6-3 6-4".split()} | {
    "blocks-world/blocks-world-look-ahead": BLOCKS, "blocks-world/blocks-world-random": BLOCKS,
    "blocks-world/blocks-world-operator-subgoaling-relevant": BLOCKS, "blocks-world/blocks-world-simple": BLOCKS,
    "eight-puzzle/eight-puzzle": ("", "at", "move-tile", "", 200), "eight-puzzle/fifteen-puzzle": ("", "at", "move-tile", "", 200),
    "knights/knights-6": ("at used", "", "knight-move", "", 5000), "knights/knights-8": ("at used", "", "knight-move", "", 5000),
    "missionaries-cannibals/mac-look-ahead": ("missionaries cannibals boat", "", "move-boat", "missionaries cannibals", 200),
    "towers-of-hanoi/towers-of-hanoi": ("", "on", "move-disc", "", 200),
    "water-jug/water-jug-look-ahead": ("contents", "", "empty fill pour", "", 200)}


def goal(init, task):
    """the ^desired of the initialization, as the conditions of a rule"""
    wme = {}
    for i, body in re.findall(r"\((<[\w-]+>)((?:[^()|]|\|[^|]*\|)*)\)", init):
        for a, v in re.findall(r"\^([\w-]+)((?:\s+(?!\^)\S+)*)", body):
            wme.setdefault(i, {}).setdefault(a, []).extend(v.split())
    c = []
    for d in wme["<ds>"]["desired"]:
        (a, (x,)), = wme[d].items()
        if a == "object":
            (h,), ps = wme[x]["object-handle"], [(p, v[0]) for p, v in wme[x].items() if p != "object-handle"]
            c.append(f"    (<os> ^object <x{len(c)}>)\n    (<x{len(c)}> ^object-handle {h} " + " ".join(f"^{p} {v}" for p, v in ps) + ")")
        else:
            hs = [wme[wme[x][f"argument{i}"][0]]["object-handle"][0] for i in (1, 2)]
            c.append(f"    (<w> ^{a} <x{len(c)}>)\n    (<x{len(c)}> ^argument1.object-handle {hs[0]} ^argument2.object-handle {hs[1]})")
    assert len(c) == int(wme["<ds>"]["desired-count"][0]), task
    return f"sp {{{task}*elaborate*goal-met\n    (state <s> ^name {task} ^world <w>)\n    (<w> ^objects <os>)\n" + "\n".join(c) \
        + "\n-->\n    (<os> ^end <e>)\n    (<e> ^goal-met true)\n}\n"


if __name__ == "__main__":
    root, out = sys.argv[1:3]
    z = zipfile.ZipFile(max(glob.glob(f"{root}/Tasks/Families/families-world-lean-*.zip")))
    for v, (attrs, rels, ops, more, most) in OWN.items():
        family, name = v.split("/")
        d = f"{family}/world-lean/{name}"
        load = z.read(f"{d}/{name}.soar").decode()
        text = "\n".join(z.read(f"{d}/{f}").decode() for f in re.findall(r"(?m)^source (?!soar-library)(\S+)", load))
        if family == "knights":
            assert text.count("^solutions >= ") == 1
            text = re.sub(r"\^solutions >= \d+", "^solutions >= 1", text)
            text, k = re.subn(r"(\(<p> \^name knights\n)", r"\1        ^copy-relation jump\n", text)
            assert k
        init = re.search(r"sp \{\S+\*apply\*initialize-.*?\n\}", text, re.S).group(0)
        task = re.search(r"\(<s> \^name (\S+)", init).group(1)
        n = f"own-{name}"
        os.makedirs(f"{out}/{family}/{n}", exist_ok=True)
        open(f"{out}/{family}/{n}/{n}-rules.soar", "w").write(
            f"# rl situation: {attrs}\n# rl relations: {rels}\n# rl operators: {ops}\n# rl with: {more}\n# rl moves: {most}\n{text}\n{goal(init, task)}")
        open(f"{out}/{family}/{n}/{n}.soar", "w").write(f"source {n}-rules.soar\n")
        print(f"{family}/{n}")
