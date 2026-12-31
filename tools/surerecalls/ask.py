#!/usr/bin/env python3
"""What chunks over recalls cost and save: an agent answers the same questions about a small, changing
world, each in a substate that asks one memory, with chunking off and with each value of
`chunk allow-opaque`. An answer is wrong if it is not the one the agent gives with chunking off, which
is what a fresh recall gives; for epmem-number, not the one in that episode of the same run. Tests (each QUESTIONS questions, SEEDS seeds):
  smem-one      semantic: name -> color; each name has one memory, nothing is added
  smem-many     semantic: kind -> color; up to four memories of a kind, the last one recalled
                is picked, and every fifth question another task recalls one
  smem-grows    semantic: kind -> color; memories of new things are added between the questions,
                and another task then recalls them
  epmem-number  episodic: the color of the thing seen in episode N
  epmem-partly  episodic: kind and place -> color, where things are seldom seen in that place at first
  epmem-newest  episodic: kind -> color last seen; the colors change
  epmem-still   episodic: kind -> color last seen; the colors never change
Usage: SOAR_RUST=target/release/soar-lite tools/surerecalls/ask.py [QUESTIONS [SEEDS]]"""
import os, random, re, subprocess, sys, tempfile
HERE = os.path.dirname(os.path.abspath(__file__))
RUST = os.path.abspath(os.environ.get("SOAR_RUST", os.path.join(HERE, "..", "..", "target", "release", "soar-lite")))
Q = int(sys.argv[1]) if len(sys.argv) > 1 else 200
SEEDS = int(sys.argv[2]) if len(sys.argv) > 2 else 10
KINDS = ["apple", "pear", "plum", "fig", "lime"]
PLACES = ["shelf", "table", "box", "bag"]
COLORS = ["red", "green", "blue", "gold", "black", "white", "pink", "grey"]

# The world comes from outside as rules by question number: `^now N` counts the questions.
AGENT = r"""
sp {init (state <s> ^superstate nil) --> (<s> ^now 1 ^world <w>) (<w> ^ready yes)}
sp {propose*see (state <s> ^superstate nil ^now <n> -^seen <n>) --> (<s> ^operator <o> +) (<o> ^name see ^now <n>)}
sp {apply*see (state <s> ^operator <o>) (<o> ^name see ^now <n>) --> (<s> ^seen <n>)}
sp {apply*see*forget (state <s> ^operator <o> ^seen { <m> <> <n> }) (<o> ^name see ^now <n>) --> (<s> ^seen <m> -)}
sp {propose*ask (state <s> ^superstate nil ^now <n> ^seen <n> ^question <q>) (<q> ^at <n>) --> (<s> ^operator <o> +) (<o> ^name ask ^question <q>)}
sp {apply*ask (state <s> ^operator <o> ^now <n>) (<o> ^name ask ^question <q> ^answer <a>) (<q> ^at <n>) --> (<s> ^now <n> - (+ <n> 1)) (write (crlf) |ANSWER | <n> | | <a> (crlf))}
sp {elaborate (state <s> ^superstate.operator <o>) (<o> ^name ask ^question <q>) --> (<s> ^question <q> ^ask <o>)}
"""
SMEM = r"""
smem --set learning on
smem --set activate-on-query on
sp {answer (state <s> ^ask <o> ^smem.result.retrieved.color <c>) --> (<o> ^answer <c>)}
sp {no-answer (state <s> ^ask <o> ^smem.result.failure) --> (<o> ^answer none)}
"""
EPMEM = r"""
epmem --set learning on
epmem --set trigger dc
epmem --set phase selection
epmem --set exclusions question
sp {no-answer (state <s> ^ask <o> ^epmem.result.failure) --> (<o> ^answer none)}
"""


def task(name, r):
    """The rules, and what the shell types before each question."""
    rules, typed = [AGENT], {}
    asks = []
    if name.startswith("smem"):
        rules.append(SMEM)
        mems = []
        if name == "smem-one":
            for i in range(20):
                mems.append((f"item-{i}", r.choice(KINDS), r.choice(COLORS)))
            asks = [f"^name {r.choice(mems)[0]}" for _ in range(Q)]
            rules.append("sp {cue (state <s> ^ask <o> ^question.name <x> ^smem.command <c>) --> (<c> ^query.name <x>)}")
        else:
            for i, k in enumerate(KINDS):
                for j in range(1 + (i if name == "smem-many" else 0) % 4):
                    mems.append((f"item-{len(mems)}", k, r.choice(COLORS)))
            asks = [f"^kind {r.choice(KINDS)}" for _ in range(Q)]
            rules.append("sp {cue (state <s> ^ask <o> ^question.kind <x> ^smem.command <c>) --> (<c> ^query.kind <x>)}")
            # another task: the top state recalls a memory by name now and then
            if name == "smem-many":
                other = {n: r.choice(mems)[0] for n in range(3, Q, 5)}
            else:
                other = {n + 2: f"item-{1000 + n}" for n in range(10, Q, 20)}
                for n in range(10, Q, 20):
                    typed[n] = f"smem --add {{ (@{1000 + n} ^name item-{1000 + n} ^kind {r.choice(KINDS)} ^color {r.choice(COLORS)}) }}"
            rules.append("sp {other (state <s> ^superstate nil ^now <n> ^smem.command <c> ^other <t>) (<t> ^at <n> ^name <x>) --> (<c> ^query.name <x>)}")
            rules.append("sp {others (state <s> ^superstate nil) --> (<s> " + " ".join(f"^other <t{n}>" for n in other) + ")"
                         + "".join(f" (<t{n}> ^at {n} ^name {x})" for n, x in other.items()) + "}")
        rules.append("smem --add {\n" + "\n".join(f"(@{i + 1} ^name {n} ^kind {k} ^color {c})" for i, (n, k, c) in enumerate(mems)) + "\n}")
    else:
        rules.append(EPMEM)
        color = {k: r.choice(COLORS) for k in KINDS}
        for n in range(1, Q + 1):
            k = r.choice(KINDS)
            if name != "epmem-still" and r.random() < 0.1:
                color[k] = r.choice(COLORS)
            p = r.choice(PLACES if n > Q // 4 else PLACES[:2])
            rules.append(f"sp {{see*{n} (state <s> ^superstate nil ^now {n} ^world <w>) --> (<w> ^thing <t>) (<t> ^kind {k} ^place {p} ^color {color[k]})}}")
        got = "sp {answer (state <s> ^ask <o> ^epmem.result.retrieved.world.thing.color <c>) --> (<o> ^answer <c>)}"
        if name == "epmem-number":
            asks = [f"^episode {r.randint(1, max(1, min(n, 25)))}" for n in range(1, Q + 1)]
            rules += [got, "sp {cue (state <s> ^ask <o> ^question.episode <x> ^epmem.command <c>) --> (<c> ^retrieve <x>)}"]
        elif name == "epmem-partly":
            asks = [f"^kind {r.choice(KINDS)} ^place {r.choice(PLACES)}" for _ in range(Q)]
            rules += [got, "sp {cue (state <s> ^ask <o> ^question <q> ^epmem.command <c>) (<q> ^kind <x> ^place <p>) --> (<c> ^query.world.thing <t>) (<t> ^kind <x> ^place <p>)}"]
        else:
            asks = [f"^kind {r.choice(KINDS)}" for _ in range(Q)]
            rules += [got, "sp {cue (state <s> ^ask <o> ^question.kind <x> ^epmem.command <c>) --> (<c> ^query.world.thing.kind <x>)}"]
    rules += [f"sp {{question*{n + 1} (state <s> ^superstate nil ^now {n + 1}) --> (<s> ^question <q>) (<q> ^at {n + 1} {a})}}" for n, a in enumerate(asks)]
    return rules, typed


def run(rules, typed, learn, opaque):
    with tempfile.TemporaryDirectory() as d:
        open(d + "/a.soar", "w").write("\n".join(rules) + "\n")
        # (the commands typed before question N: run until the answer to question N-1)
        c = ["source a.soar", f"chunk {learn}", f"chunk allow-opaque {opaque}", "srand 1"]
        for n in sorted(typed):
            c += [f"sp {{stop*{n} (state <s> ^superstate nil ^now {n}) --> (interrupt)}}"]
        for n in sorted(typed):
            c += ["run 5000", typed[n]]
        c += [f"sp {{end (state <s> ^superstate nil ^now {Q + 1}) --> (halt)}}", "run 20000", "stats", "chunk"] + [f"epmem --print {n}" for n in range(1, 26)]
        open(d + "/c", "w").write("\n".join(c) + "\n")
        t = subprocess.run([RUST, "--commands", "c"], capture_output=True, text=True, cwd=d, stdin=subprocess.DEVNULL).stdout
    ans = dict(re.findall(r"^ANSWER (\d+) (\S+)", t, re.M))
    dcs = int(re.search(r"^(\d+) decisions? \(", t, re.M).group(1))
    num = lambda x: int((re.search(x + r"\s+(\d+)", t) or [0, 0])[1])
    if len(ans) != Q:
        sys.exit(f"only {len(ans)} answers:\n" + t[-3000:])
    seen = {k + 1: (re.search(r"\^color ([a-z]+)", e) or [0, "none"])[1] for k, e in enumerate(re.split(r"^### epmem --print \d+$", t, flags=re.M)[1:])}
    return ans, dcs, num("Chunks learned"), num("uncertain recalls"), seen


if __name__ == "__main__":
    print(f"{Q} questions, {SEEDS} seeds, means\n{'test':14}{'chunks':12}{'wrong %':>8}{'decisions':>11}{'chunks':>8}{'refused':>9}")
    for name in ["smem-one", "smem-many", "smem-grows", "epmem-number", "epmem-partly", "epmem-newest", "epmem-still"]:
        rows = {}
        for seed in range(SEEDS):
            rules, typed = task(name, random.Random(f"{name} {seed}"))
            truth = None
            for label, learn, op in [("none", "never", "on"), ("on", "always", "on"), ("confident", "always", "confident"), ("off", "always", "off")]:
                ans, dcs, ch, no, seen = run(rules, typed, learn, op)
                truth = truth or ans
                if name == "epmem-number":  # (which episode has which number depends on the decisions made)
                    truth = {n: seen[int(re.search(rf"\^at {n} \^episode (\d+)", " ".join(rules))[1])] for n in ans}
                wrong = 100 * sum(ans[n] != truth[n] for n in truth) / Q
                rows.setdefault(label, []).append((wrong, dcs, ch, no))
        for label, v in rows.items():
            m = [sum(x) / len(v) for x in zip(*v)]
            print(f"{name:14}{label:12}{m[0]:8.1f}{m[1]:11.0f}{m[2]:8.1f}{m[3]:9.1f}", flush=True)
