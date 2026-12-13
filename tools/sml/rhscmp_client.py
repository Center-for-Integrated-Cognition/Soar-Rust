"""Client for rhscmp.py: registers a right-hand-side function over a remote connection and
runs rules that call it with (exec ...). env SML_PORT, SOAR966; GRAPH=1 also turns on stats --graph."""
import os, sys
sys.path.insert(0, os.environ['SOAR966'])
import Python_sml_ClientInterface as sml
k = sml.Kernel.CreateRemoteConnection(True, None, int(os.environ['SML_PORT']))
a = k.GetAgent('soar1') or k.CreateAgent('soar1')
calls = []
def h(id, ud, agent, name, arg):
    calls.append((name, arg)); return 'got-' + arg.replace(' ', '_')
k.AddRhsFunction('graph', h, None)
print(a.ExecuteCommandLine('sp {t (state <s> ^superstate nil) --> (<s> ^r (exec graph |addvalue a 1 b 1 | 5))}'))
print(a.ExecuteCommandLine('sp {u (state <s> ^superstate nil) --> (<s> ^q (exec nothere x))}'))
print(a.ExecuteCommandLine('stats --graph graph') if os.environ.get('GRAPH') else '')
a.RunSelf(3)
print(a.ExecuteCommandLine('print s1'))
for c in calls: print(c)
k.Shutdown()
