#!/usr/bin/env python3
"""The selection space of the shared Soar library, alone and before the lookahead, on the tasks of tasks.py.

Usage: SOAR_LIBRARY=.../Soar/soar-library ROSIE=.../rosie-teaching SOAR_RUST=target/release/soar-lite OUT=folder \\
       tools/confidence/select.py TASKS AGENTS [SEEDS] [EPISODES]

AGENTS: library (soar-library as it is, with the tasks' own settings, `chunk never` too), search (library/search.soar: the
same search for BUDGET decisions, 1000, and then the lookahead). Both have the task's rules as a right model. Search control
that names the result of an operator is left out, as in tasks.py. LIMIT: seconds for a run, 90. GB: memory for a run, 3.
The output has the form of tasks.py.
"""
import os, re, shutil, subprocess, sys, tempfile
import tasks as T

SHARED = os.environ.get("SOAR_LIBRARY", "")
BUDGET, LIMIT, GB = os.environ.get("BUDGET", "1000"), float(os.environ.get("LIMIT", "90")), int(os.environ.get("GB", "3"))
# (what soar-library does itself, so tasks.py need not)
DOES = r"shim\*(flags|world(\*internal|\*monotonic(\*first)?)?|object|unachieved|command|command\*argument|command\*over|dead-end)"
MORE = """
sp {shim*complete (state <s> ^superstate nil ^io.output-link.<c> <p>) (<p> -^status) (<s> ^operator.action-handle) --> (<p> ^status complete)}
sp {shim*top-dead-end (state <x> ^impasse no-change ^attribute state ^superstate <s>) (<s> ^superstate nil ^problem-space.name)
    --> (<s> ^done yes ^reward -1)}
"""
IMAGINED = """
sp {shim*dead-end (state <x> ^impasse no-change ^attribute state ^superstate <s>) (<s> ^imagined yes) --> (<s> ^done yes ^reward -1)}
"""

# (a task that says `chunk never` keeps soar-library's search out of the chunks: they would be slow there. The one rule that
# search.soar learns is still learned.)
UNLEARNED = """
excise selection-world*elaborate*selection*force-learn
sp {selection-world*elaborate*evaluate-operator*evaluate-operator*internal-actions
    (state <s> ^name evaluate-operator)
    -->
    (<s> ^internal-actions true ^real false ^top-state <s> ^deep-copy-world true)}
"""


def shim(text, search):
    out = []
    for r in re.split(r"\n(?=sp \{|excise )", T.shim(text, "right")):
        n = (re.match(r"\s*sp \{(\S+)", r) or [0, ""])[1]
        if re.fullmatch(DOES, n):
            continue
        if re.match(r"rl\*|shim\*(slot|key|model|end\*imagined)", n):
            if not search:
                continue
            if not re.match(r"shim\*(model|end)", n):
                r = re.sub(r"\(state <s> \^name (\S+?)(?=\)| )", r"(state <s> ^name \1 ^by lookahead", r, count=1)
        out.append(r)
    if search:      # (lookahead.soar's rule for this is replaced in search.soar)
        out += [f"sp {{shim*first*{x} (state <s> ^first.{x} <v> ^name ^operator <o> +) (<o> ^{x} <> <v>) --> (<s> ^operator <o> -)}}"
                for x in T.declared(text).get("with", [])]
    return "\n".join(out) + MORE + (IMAGINED if search else "") \
        + (UNLEARNED if search and re.search(r"(?m)^chunk never", text) else "")


def patched(to):
    """a copy of soar-library that leaves the substate of simulate, and an imagined state, to the lookahead"""
    if os.path.isdir(to):
        return
    shutil.copytree(SHARED, to)
    for f in ("soar-base/simple", "agent-world/elaborations/_all", "agent-world/elaborations/internal-actions",
              "object-world/elaborations/search-control"):
        p = f"{to}/{f}.soar"
        s = open(p, newline="").read()
        s = re.sub(r"(-\^(?:operator\.)?name) evaluate-operator\b", r"\1 << evaluate-operator simulate >>", s)
        open(p, "w", newline="").write(s)
    for f, rule in (("agent-world/generic-operator/elaborations", "agent-world*elaborate*substate*super-operator*attributes"),
                    ("agent-world/elaborations/internal-actions", "agent-world*elaborate*state*internal-actions*false"),
                    ("agent-world/generic-operator/fail-subgoal", "agent-world*elaborate*operator-substate*failed"),
                    ("agent-world/generic-operator/fail-subgoal", "agent-world*elaborate*operator-substate*failed*no-desireds"),
                    ("soar-base/simple", "soar-base*elaborate*real")):
        p = f"{to}/{f}.soar"
        s = open(p, newline="").read()
        cond = "-^superstate.operator.name simulate" if rule.endswith("attributes") else "-^imagined yes"
        s, n = re.subn(rf"(sp \{{{re.escape(rule)}\s.*?\(state <s> )", rf"\1{cond} ", s, count=1, flags=re.S)
        assert n == 1, rule
        open(p, "w", newline="").write(s)


def run(task, agent, seed, n):
    text = open(T.rule_file(task)).read()
    raw = f"{OUT}/{os.path.basename(task)}.{agent}.{seed}"
    rules = re.sub(r"\{ (<\w+>) 0 \}", r"{ \1 <= 0 }", text)
    search = agent == "search"
    if search:
        rules = re.sub(r"(?m)^chunk .*$", "", rules)
        lib = re.sub(r"(?m)^source (recall|models|explore).*$|^epmem.*$", "", open(f"{T.LIB}/all.soar").read())
        lib = re.sub(r"(?m)^source ", f"source {T.LIB}/", lib)
        lib += f"\nsource {raw}.search.soar\n"
        open(raw + ".search.soar", "w").write(open(f"{T.LIB}/search.soar").read().replace("(+ (dc) 1000)", f"(+ (dc) {BUDGET})"))
    open(raw + ".rules.soar", "w").write(rules)
    open(raw + ".shim.soar", "w").write(shim(text, search))
    open(raw + ".soar", "w").write(f"pushd {OUT + '/soar-library' if search else SHARED}\nsource soar-library.soar\npopd\ntrace 0\n"
        f"decide srand {seed}\n{lib if search else ''}\nsource {raw}.rules.soar\nsource {raw}.shim.soar\n" + "run\ninit-soar\n" * n)
    with open(raw, "w") as o:
        try:
            subprocess.run(["bash", "-c", f'ulimit -v {GB}000000; exec "$0"', T.SOAR], stdin=open(raw + ".soar"), stdout=o,
                           stderr=subprocess.STDOUT, timeout=LIMIT)
        except subprocess.TimeoutExpired:
            pass
    return T.parse(raw)


if __name__ == "__main__":
    OUT = os.path.abspath(os.environ.get("OUT") or tempfile.mkdtemp())
    os.makedirs(OUT, exist_ok=True)
    patched(OUT + "/soar-library")
    T.main(run)
