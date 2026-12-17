"""output enabled / callbacks off as 9.6.6: what still prints, what the settings report.
usage: oen.py PYTHON_DIR (Soar 9.6.6 bin with LD_LIBRARY_PATH, or a Soar-Rust python copy); compare with oen.expected (from 9.6.6)."""
import sys; sys.path.insert(0, sys.argv[1])
import Python_sml_ClientInterface as sml
k = sml.Kernel.CreateKernelInCurrentThread(True)
a = k.CreateAgent("a")
pr=[]
a.RegisterForPrintEvent(sml.smlEVENT_PRINT, lambda i,u,ag,m: pr.append(m), None)
for l in ["output enabled", "output enabled off", "output enabled", "print s1", "sp {x (state <s> ^superstate nil) --> (write |hi|)}", "run 1", "echo hello", "stats -d", "output", "output enabled on", "print s1", "run 1", "print --depth 2 s1"]:
    del pr[:]
    r = a.ExecuteCommandLine(l)
    print(repr(l), repr(r), a.GetLastCommandLineResult(), repr(''.join(pr)))
