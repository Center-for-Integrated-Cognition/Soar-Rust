"""output enabled/console/callbacks queries as 9.6.6 (stale parameters until set or shown).
usage: settings.py PYTHON_DIR; compare with settings.expected (from 9.6.6)."""
import sys; sys.path.insert(0, sys.argv[1])
import Python_sml_ClientInterface as sml
k = sml.Kernel.CreateKernelInCurrentThread(True)
a = k.CreateAgent("a")
for l in ["output enabled", "output console", "output callbacks", "output warnings", "output agent-writes", "output echo-commands", "output", "output enabled", "output console", "output callbacks", "output callbacks off", "output enabled", "output", "output callbacks on", "output enabled off", "output enabled", "output ?", "output enabled", "output enabled on", "output enabled"]:
    print(repr(l), repr(a.ExecuteCommandLine(l)[:80]))
