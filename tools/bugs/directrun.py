"""In-process Run* methods (KernelSML::DirectRun) with two agents: decision counts and results as Soar 9.6.6.
usage: directrun.py PYTHON_DIR (Soar 9.6.6 bin with LD_LIBRARY_PATH, or a Soar-Rust python copy); compare with directrun.expected."""
import sys; sys.path.insert(0, sys.argv[1])
import Python_sml_ClientInterface as sml
k = sml.Kernel.CreateKernelInCurrentThread(True)
a = k.CreateAgent("a"); b = k.CreateAgent("b")
print(repr(a.RunSelf(2)), a.GetDecisionCycleCounter(), b.GetDecisionCycleCounter())
print(repr(k.RunAllAgents(1)), a.GetDecisionCycleCounter(), b.GetDecisionCycleCounter())
print(repr(a.ExecuteCommandLine("run 1")), a.GetDecisionCycleCounter(), b.GetDecisionCycleCounter())
print(repr(b.ExecuteCommandLine("run --self 1")), a.GetDecisionCycleCounter(), b.GetDecisionCycleCounter())
print(repr(k.ExecuteCommandLine("run 1", "b")), a.GetDecisionCycleCounter(), b.GetDecisionCycleCounter())
print(repr(a.RunSelfTilOutput()), a.GetDecisionCycleCounter(), b.GetDecisionCycleCounter())
print(repr(k.RunAllTilOutput()), a.GetDecisionCycleCounter(), b.GetDecisionCycleCounter())
