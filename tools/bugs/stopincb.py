"""A stop command given from a callback while the agent runs (THOR-Soar's experiment connector
sends `stop` from its output handler): the run ends as with Soar 9.6.6.

Usage: PYTHONPATH=<Soar 9.6.6 bin dir, or a dir with the Soar-Rust shim and python/>
python3 tools/bugs/stopincb.py; the output of 9.6.6 is stopincb.expected."""
import re
import Python_sml_ClientInterface as sml

RULES = """
sp {count*init (state <s> ^superstate nil ^io <io>) --> (<s> ^operator <o> +) (<o> ^name init)}
sp {count*init*prefer (state <s> ^operator <o> + -^n) (<o> ^name init) --> (<s> ^operator <o> !)}
sp {count*init*apply (state <s> ^operator.name init) --> (<s> ^n 1)}
sp {count*propose (state <s> ^superstate nil ^n <n>) --> (<s> ^operator <o> + >) (<o> ^name count ^n <n>)}
sp {count*apply (state <s> ^operator <o> ^n <n> ^io.output-link <ol>) (<o> ^name count ^n <n>)
--> (<s> ^n <n> - ^n (+ <n> 1)) (<ol> ^tick <t>) (<t> ^n <n>) (write (crlf) |n | <n>)}
sp {count*exec (state <s> ^operator <o>) (<o> ^name count ^n 4) --> (write (crlf) |exec | (exec tell x))}
"""


def one(where, stop, run, agents=1):
    k = sml.Kernel.CreateKernelInCurrentThread(True, 0)
    ags = [k.CreateAgent("a%d" % i) for i in range(agents)]
    a = ags[0]
    seen = {"n": 0, "log": []}
    text = []

    def act():
        seen["n"] += 1
        if seen["n"] == 3:
            seen["log"].append(repr(a.ExecuteCommandLine(stop)))
            seen["log"].append(a.GetLastCommandLineResult())

    for x in ags:
        x.ExecuteCommandLine("srand 1")
        for r in re.findall(r"^sp \{.*?\}$", RULES, re.S | re.M):
            x.ExecuteCommandLine(r)
    a.RegisterForPrintEvent(sml.smlEVENT_PRINT, lambda i, u, ag, m: text.append(m), None)
    f_out = lambda u, ag, name, w: act()
    f_run = lambda i, u, ag, p: act()
    f_print = lambda i, u, ag, m: "n 3" in m and (seen.update(n=2), act())
    f_upd = lambda i, u, kk, fl: act()
    f_rhs = lambda i, u, ag, name, arg: (seen.update(n=2), act(), "told")[2]
    if where == "output":
        a.AddOutputHandler("tick", f_out, None)
    elif where == "input":
        a.RegisterForRunEvent(sml.smlEVENT_BEFORE_INPUT_PHASE, f_run, None)
    elif where == "decision":
        a.RegisterForRunEvent(sml.smlEVENT_AFTER_DECISION_CYCLE, f_run, None)
    elif where == "print":
        a.RegisterForPrintEvent(sml.smlEVENT_PRINT, f_print, None)
    elif where == "update":
        k.RegisterForUpdateEvent(sml.smlEVENT_AFTER_ALL_OUTPUT_PHASES, f_upd, None)
    k.AddRhsFunction("tell", f_rhs if where == "rhs" else (lambda i, u, ag, name, arg: "told"), None)
    print("==", where, "|", stop, "|", run, "|", agents)
    for line in run.split(";"):
        r = a.ExecuteCommandLine(line)
        print(line, "->", repr(r))
    print("stop gave", seen["log"], "after", re.findall(r"n (\d+)", "".join(text))[-1:])
    print("dc", [x.ExecuteCommandLine("stats -d").split("\n")[0] for x in ags],
          "n", [x.ExecuteCommandLine("print -e s1").count("^") for x in ags])
    k.Shutdown()


import sys
runs = ["step;step;step;step;step", "run 8;run 1", "run;run 2", "run -p 40;run -p 5", "run -e 40;run 1", "run -o 8;run -o 1"]
for where in ["output", "input", "decision", "print", "update", "rhs"]:
    for run in runs:
        one(where, "stop", run)
for stop in ["stop-soar", "ss", "soar stop", "soar stop --self", "stop -s", "  stop  "]:
    one("output", stop, "run 8;run 1")
if len(sys.argv) > 1:  # (several agents)
    for where in ["output", "input", "decision", "update"]:
        for stop in ["stop", "soar stop --self"]:
            for run in ["run 8;run 1", "run;run 2", "step;step;step;step;step"]:
                if run[3] == ";" and "self" in stop:
                    continue  # (the other agent runs on forever)
                one(where, stop, run, 2)
