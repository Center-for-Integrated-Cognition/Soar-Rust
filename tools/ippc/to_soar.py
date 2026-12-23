"""Write a problem (rddl.py) as Soar rules: its actions, its first situation and its model."""
import re


def name(m, i):
    return f"v{i}"


def paths(t, tests=()):
    if t[0] == "leaf":
        yield tests, t[1]
    else:
        yield from paths(t[1], tests + ((t[0], "t"),))
        yield from paths(t[2], tests + ((t[0], "f"),))


def template(m):
    """What a person would write in place of the chunks: a value for each action in each situation."""
    return ("sp {hand*rl :template (state <s> ^name plan ^operator <o> + ^sit <x>) (<o> ^name act ^is <a> ^sit <x>) (<x> "
            + " ".join(f"^v{i} <v{i}>" for i in range(len(m.fluents))) + ") --> (<s> ^operator <o> = 0.0)}\n")


def rules(m, shift, unit, gamma, episodes, start="<r>"):
    out = ["# " + " ".join(f"v{i}={f}" for i, f in enumerate(m.fluents))]
    acts = " ".join(f"a{i}" for i in range(len(m.actions)))
    first = " ".join(f"^v{i} {'t' if b else 'f'}" for i, b in enumerate(m.init))
    seen = " ".join(f"^seen{i} yes" for i in range(len(m.fluents)))
    every = " ".join(f"^v{i} <v{i}>" for i in range(len(m.fluents)))
    out.append(f"sp {{problem*init (state <s> ^superstate nil) --> (<s> ^name plan ^problem <p> ^sit <x> ^step 0 ^episode 0)"
               f" (<p> ^action {acts} ^horizon {m.horizon} ^episodes {episodes} ^first <x>) (<x> {first})}}")
    out.append(f"sp {{new*return (state <s> ^impasse tie ^superstate <t> ^ask <q>) (<q> ^item <i> ^sum <r> ^means <a>) (<t> ^name plan ^operator <i> + ^sit <x>)"
               f" (<i> ^name act ^is <a> ^sit <x>) (<s> {seen}) --> (<t> ^operator <i> = {start})}}")
    for i in range(len(m.fluents)):
        for b in "tf":
            # (a rule for each value, so that the chunk is about this situation and not any)
            out.append(f"sp {{new*seen*v{i}*{b} (state <s> ^impasse tie ^superstate.sit <x>) (<x> ^v{i} {b}) --> (<s> ^seen{i} yes)}}")
    for k in range(len(m.actions)):
        out.append(f"sp {{new*means*a{k} (state <s> ^impasse tie ^ask <q>) (<q> ^is a{k}) --> (<q> ^means a{k})}}")
    out.append(f"sp {{world*log (state <s> ^superstate nil ^operator <o> ^sit <x> ^step <n>) (<o> ^name act ^is <a> ^sit <x>) (<x> {every})"
               " --> (write (crlf) |D | <n> | | <a> | | " + " | | ".join(f"<v{i}>" for i in range(len(m.fluents))) + ")}")

    def leaves(kind, trees, head, act):
        others = [f"a{k}" for k in trees if k is not None]
        for k, t in trees.items():
            on = f"a{k}" if k is not None else "{ <a> " + " ".join("<> " + x for x in others) + " }" if others else "<a>"
            for j, (tests, x) in enumerate(paths(t)):
                out.append(f"sp {{{kind}*{'other' if k is None else 'a%d' % k}*{j} {head % on}"
                           + (" (<x> " + " ".join(f"^v{i} {b}" for i, b in tests) + ")" if tests else "") + f" --> {act(x)}}}")
    for i, t in enumerate(m.trees):
        leaves(f"model*v{i}", t, "(state <s> ^operator <o> ^sit <x> ^new <y>) (<o> ^name act ^sit <x> ^is %s)",
               lambda p: f"(<y> ^v{i} {'t' if p >= 1 else 'f'})" if p <= 0 or p >= 1 else f"(<y> ^d{i} (- (rand-float) {p:.9f}))")
    for i, t in enumerate(m.trees):
        if any(0 < p < 1 for x in t.values() for _, p in paths(x)):
            for b, c in (("t", "< 0"), ("f", ">= 0")):
                out.append(f"sp {{chance*v{i}*{b} (state <s> ^operator <o> ^sit <x> ^new <y>) (<o> ^name act ^sit <x>) (<y> ^d{i} {c}) --> (<y> ^v{i} {b})}}")
    # the reward, in the units all problems share, term by term and then the sum
    for i, t in enumerate(m.rewards):
        leaves(f"reward*{i}", t, "(state <s> ^ask <q>) (<q> ^sit <x> ^is %s)", lambda x: f"(<q> ^r{i} {x / unit:.9f})")
    n = len(m.rewards)
    out.append("sp {reward*sum (state <s> ^ask <q>) (<q> " + " ".join(f"^r{i} <r{i}>" for i in range(n))
               + f") --> (<q> ^sum (+ {(m.constant - shift) / unit:.9f} " + " ".join(f"<r{i}>" for i in range(n)) + "))}")
    return "\n".join(out) + "\n"
