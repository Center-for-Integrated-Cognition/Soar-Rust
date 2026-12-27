#!/usr/bin/env python3
"""Tasks generated from English (the Rosie teaching data of SoarGroup/soar-lean-agents), with the learning libraries.

Usage: ROSIE=.../Tasks/From-English/rosie-teaching SOAR_RUST=target/release/soar-lite \\
       tools/confidence/tasks.py TASKS AGENTS [SEEDS] [EPISODES]

TASKS: folders such as block-puzzles/sorting, with commas, or all. AGENTS: rl, all (library/all.soar, no model given),
right (the same, with the task's own rules as the model). Env: MOVES (a try ends without reward after so many, 200),
LIMIT (seconds for a run, 300; what it has done by then counts), JOBS, OUT (a folder for the raw output).

The rules of a task are used as they are (but for `{ <m> 0 }` in the frogs tasks, of which Soar
drops <m>); 13 of them say `chunk never`, so nothing is compiled there. What stands around them is made here from those rules, the same way for every task:
  - in place of the shared Soar library: flags, a command that is carried out, marks of what is left to do
  - the reward: 1 for ^goal-met, -1 (FAIL) for ^failure and for a state with nothing to do; each ends the episode, and init-soar starts the next
  - one RL rule for each operator, which tests the whole situation as one word. The situation is every relation and attribute
    that the task's rules for the real world change.
"""
import concurrent.futures as cf, glob, os, re, statistics as st, subprocess, sys, tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
LIB = os.path.join(HERE, "..", "..", "library")
SOAR = os.environ.get("SOAR_RUST", "soar-lite")
ROSIE = os.environ.get("ROSIE", "")
MOVES, LIMIT = int(os.environ.get("MOVES", "200")), float(os.environ.get("LIMIT", "300"))
FAIL = os.environ.get("FAIL", "-1")
V = r"<[\w-]+>"


def rules(text):
    text = re.sub(r"(?m)^\s*#.*$", "", text)
    return re.findall(r"\bsp \{(\S+)(.*?)\n\s*\}", text, re.S)


def triples(side):
    """(id, attribute, [values]) for each attribute of a condition or an action"""
    for i, body in re.findall(rf"\((?:state )?({V})((?:[^()|]|\|[^|]*\|)*)\)", side):
        for a, vals in re.findall(r"\^([\w-]+)((?:\s+(?!\^)\S+)*)", body):
            yield i, a, vals.split()


def situation(text):
    """what the task's rules change in the real world, as slots (kind, name, handle)"""
    init, rel, prop = {}, set(), set()
    for name, body in rules(text):
        l, r = (body.split("-->") + [""])[:2]
        if "*apply*initialize-" in name:
            for i, a, v in triples(r):
                init.setdefault(i, {}).setdefault(a, []).extend(v)
        if name.split("*environment-effect")[0] != name:
            of = {x: a for _, a, v in triples(l) for x in v if re.fullmatch(V, x)}
            made = {x: a for i, a, v in triples(r) if i == "<w>" for x in v if re.fullmatch(V, x)}
            for i, a, v in triples(r):
                n = made.get(i, of.get(i))
                if i == "<w>":
                    rel.add(a)
                elif a in ("argument1", "argument2"):
                    if n: rel.add(n)
                elif i != "<pa>" and a != "effect-applied":
                    prop.add(a)
    obj = {i: d for i, d in init.items() if "object-handle" in d and i.startswith("<o-")}
    h = {i: d["object-handle"][0] for i, d in obj.items() if d.get("type") != ["task"]}
    world = init.get("<w>", {})
    slots = []
    for n in sorted(rel - {"below"}):      # (below is on, the other way round)
        first = [init[x]["argument1"][0] for x in world.get(n, []) if x in init]
        types = {tuple(obj[x].get("type", [])) for x in first if x in obj}
        who = [x for x in h if not types or tuple(obj[x].get("type", [])) in types]
        slots += [("two" if n == "on" else "one", n, h[x]) for x in who]
    for a in sorted(prop):
        slots += [("prop", a, h[x]) for x in h if a in obj[x] or "static" not in obj[x]]
    return slots


def shim(text, agent):
    task = re.search(r"\(<s> \^name (\S+) \^desireds", text).group(1)
    s = f"(state <s> ^name {task}"
    out = [f"""
sp {{shim*flags (state <s> ^name {task}) --> (<s> ^flags.mea-operator-selection true)}}
sp {{shim*world (state <s> ^superstate nil ^type state) --> (<s> ^world <w>) (<w> ^anchored-world true ^objects <o>)}}
sp {{shim*object (state <s> ^superstate nil ^world.objects <os>) (<os> ^{{ <k> <> object }} <x>) (<x> ^object-handle) --> (<os> ^object <x>)}}
sp {{shim*unachieved (state <s> ^name {task} ^desireds <ds>) --> (<ds> ^unachieved-desireds true)}}
sp {{shim*command (state <s> ^superstate nil ^operator <o> ^io.output-link <ol>) (<o> ^action-handle <n>)
    --> (<ol> ^perform-action <p>) (<p> ^name <n> ^status complete ^for <o>)}}
sp {{shim*command*argument (state <s> ^superstate nil ^operator <o> ^io.output-link.perform-action <p>) (<p> ^for <o>)
    (<o> ^{{ <a> << argument1 argument2 argument3 >> }}.object-handle <h>) --> (<p> ^<a> <h>)}}
sp {{shim*command*over :o-support (state <s> ^superstate nil ^io.output-link <ol>) (<ol> ^perform-action <p>) (<p> ^effect-applied true)
    --> (<ol> ^perform-action <p> -)}}
sp {{shim*goal {s} ^world.objects.<k>.goal-met true) --> (<s> ^done yes ^reward 1)}}
sp {{shim*failure {s} ^failure) -(<s> ^world.objects.<k>.goal-met true) --> (<s> ^done yes ^reward {FAIL})}}
sp {{shim*dead-end (state <x> ^impasse no-change ^attribute state ^superstate <s>) (<s> ^name {task})
    --> (<s> ^done yes ^reward {FAIL})}}
sp {{shim*count {s} ^superstate nil ^stats <x>) --> (<x> ^moves <m>)}}
sp {{shim*count*first (state <s> ^superstate nil ^operator <o> ^stats.moves <m>) (<o> ^action-handle) -(<m> ^n) --> (<m> ^n 1 ^counted <o>)}}
sp {{shim*count*next (state <s> ^superstate nil ^operator <o> ^stats.moves <m>) (<o> ^action-handle) (<m> ^n <n> -^counted <o>)
    --> (<m> ^n <n> - ^n (+ <n> 1) ^counted <o>)}}
sp {{shim*log (state <s> ^superstate nil ^operator <o>) (<o> ^action-handle <n>) --> (write (crlf) |M | <n> (crlf))}}
sp {{shim*end {s} ^superstate nil ^done yes) --> (<s> ^operator <o> + >) (<o> ^name episode-over)}}
sp {{shim*end*cut {s} ^superstate nil ^stats.moves.n >= {MOVES}) --> (<s> ^operator <o> + >) (<o> ^name episode-cut)}}
sp {{shim*end*only {s} ^superstate nil ^operator <e> + ^operator <o> +) (<e> ^name << episode-over episode-cut >>) (<o> ^action-handle)
    --> (<s> ^operator <o> -)}}
sp {{shim*end*halt (state <s> ^superstate nil ^operator.name episode-over ^reward <r>) --> (write (crlf) |E | <r> | | (dc) (crlf)) (halt)}}
sp {{shim*end*cut*halt (state <s> ^superstate nil ^operator.name episode-cut -^done) --> (write (crlf) |E 0 | (dc) (crlf)) (halt)}}
"""]
    # (an end that has come ends the imagined state too: no operator of the task there)
    out.append(f"sp {{shim*end*imagined {s} ^imagined yes ^done yes ^operator <o> +) (<o> ^action-handle) --> (<s> ^operator <o> -)}}")
    if agent == "right":
        out.append(f"sp {{shim*model {s} ^imagined yes) --> (<s> ^internal-actions true)}}")
    slots = situation(text)
    out.append(f"sp {{shim*situation {s}) --> (<s> ^stats <x>)}}")
    for i, (k, n, h) in enumerate(slots):
        if k == "two":
            c = f"^world.{n} <r>) (<r> ^argument1.object-handle {h} ^argument2.object-handle <v>)"
            none = f"-{{(<s> ^world.{n} <r>) (<r> ^argument1.object-handle {h})}}"
        elif k == "one":
            c = f"^world.{n}.argument1.object-handle {h}) "
            none = f"-(<s> ^world.{n}.argument1.object-handle {h})"
        else:
            c = f"^world.objects.object <b>) (<b> ^object-handle {h} ^{n} <v>)"
            none = f"-{{(<s> ^world.objects.object <b>) (<b> ^object-handle {h} ^{n} <v>)}}"
        out.append(f"sp {{shim*slot*{i} {s} ^stats <x> {c} --> (<x> ^s{i} {'y' if k == 'one' else '<v>'})}}")
        out.append(f"sp {{shim*slot*{i}*none {s} ^stats <x>) {none} --> (<x> ^s{i} n)}}")
    out.append(f"sp {{shim*key {s} ^stats <x>) (<x> " + " ".join(f"^s{i} <v{i}>" for i in range(len(slots)))
               + ") --> (<x> ^key (concat |k| " + " | | ".join(f"<v{i}>" for i in range(len(slots))) + "))}")
    ops = {}
    for name, body in rules(text):
        l, r = (body.split("-->") + [""])[:2]
        m = re.search(r"\^name (\S+) \^task-operator true", r)
        if m and "*propose*" in name:
            n = len(set(re.findall(r"\^argument([123]) ", r)))
            ops[m.group(1)] = max(n, ops.get(m.group(1), 0))
    for o, n in ops.items():
        a = " ".join(f"^argument{i}.object-handle <a{i}>" for i in range(1, n + 1))
        out.append(f"sp {{rl*{o} :template {s} ^stats.key <k> ^operator <o> +) (<o> ^name {o} {a}) --> (<s> ^operator <o> = 0.0)}}")
    # (four river crossings have search control that names the situation each operator leads to: that is a model)
    out += [f"excise {n}" for n, _ in rules(text) if re.search(r"\*operator\*(after|result|(real-)?repeated-situation|record-)", n)]
    return "\n".join(out)


def rule_file(task):
    d = os.path.join(ROSIE, task)
    load = [f for f in glob.glob(f"{d}/*.soar") if not re.search(r"-rules\.soar|-sc\d|-lean-", os.path.basename(f))]
    return os.path.join(d, re.search(r"(?m)^source (\S+-rules\.soar)", open(load[0]).read()).group(1))


def run(task, agent, seed, n):
    f = rule_file(task)
    text = open(f).read()
    frogs = re.sub(r"\{ (<\w+>) 0 \}", r"{ \1 <= 0 }", text)     # (Soar drops the variable of `{ <m> 0 }`)
    lib = open(os.path.join(LIB, "all.soar")).read()
    if agent == "rl":
        lib = "\n".join(l for l in lib.splitlines() if not re.search(r"^epmem|impasse on|^source (?!rewards)", l))
    lib = re.sub(r"^source ", f"source {LIB}/", lib, flags=re.M)
    dir_ = os.environ.get("OUT") or tempfile.mkdtemp()
    os.makedirs(dir_, exist_ok=True)
    raw = os.path.join(dir_, f"{os.path.basename(task)}.{agent}.{seed}")
    if frogs != text:
        f = raw + ".rules.soar"
        open(f, "w").write(frogs)
    open(raw + ".shim.soar", "w").write(shim(text, agent))
    cmd = f"decide srand {seed}\ntrace 0\n{lib}\nsource {f}\nsource {raw}.shim.soar\n" + "run\ninit-soar\n" * n
    open(raw + ".soar", "w").write(cmd)
    with open(raw, "w") as o:
        try:
            subprocess.run([SOAR], stdin=open(raw + ".soar"), stdout=o, stderr=subprocess.STDOUT, timeout=LIMIT)
        except subprocess.TimeoutExpired:
            pass
    return parse(raw)


def parse(raw):
    """[(moves, reward, decisions)] of the episodes"""
    ep, k = [], 0
    for l in open(raw, errors="replace"):
        if l.startswith("M "):
            k += 1
        elif l.startswith("E "):
            _, r, d = l.split()
            ep.append((k, float(r), int(d)))
            k = 0
    return ep


def main(run):
    tasks = sys.argv[1].split(",")
    if tasks == ["all"]:   # (the others are the same task again; in tic-tac-toe the world also moves)
        tasks = [t for t in sorted({os.path.relpath(os.path.dirname(f), ROSIE) for f in glob.glob(f"{ROSIE}/*/*/*-rules.soar")})
                 if not re.search(r"blocks-world2|sorting-|tic-tac-toe", t)]
    seeds, n = (int(x) for x in (sys.argv[3:] + ["4", "60"][len(sys.argv) - 3:])[:2])
    print("%-28s %-6s %s" % ("task", "agent", "episodes, moves in all, goals %, moves for each goal, thousand decisions, shortest | episodes 1, 2, 3, last 20: moves, goals %"))
    jobs = [(t, a, s) for t in tasks for a in sys.argv[2].split(",") for s in range(1, seeds + 1)]
    with cf.ThreadPoolExecutor(int(os.environ.get("JOBS", os.cpu_count()))) as ex:
        res = dict(zip(jobs, ex.map(lambda j: run(*j, n), jobs)))
    for t in tasks:
        for a in sys.argv[2].split(","):
            r = [x for s in range(1, seeds + 1) for x in [res[t, a, s]] if x]
            if not r: print("%-28s %-6s nothing" % (t, a)); continue
            al = [e for x in r for e in x]; g = sum(e[1] > 0 for e in al); m = sum(e[0] for e in al)
            last = [e for x in r for e in x[-20:]]
            print("%-28s %-6s %5.1f %6.0f %4.0f %7.1f %7.1f %4s |" % (os.path.basename(t), a, len(al) / len(r), m / len(r), 100 * g / len(al), m / g if g else float("nan"),
                  sum(e[2] for e in al) / 1000 / len(r), min((e[0] for e in al if e[1] > 0), default="-")),
                  " ".join("%.0f" % st.mean(x[i][0] for x in r if len(x) > i) for i in range(3) if any(len(x) > i for x in r)),
                  "%.1f" % st.mean(e[0] for e in last), "%.0f" % (100 * sum(e[1] > 0 for e in last) / len(last)), flush=True)


if __name__ == "__main__":
    main(run)
