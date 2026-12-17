"""CIC report on 0.0.5: in Soar 9.6.6 every agent of a process draws from one random generator
(gSoarRand), so srand in one agent seeds all and the agents' draws interleave.
usage: rng.py 966 SOAR966_BIN | rng.py soar-sml SOAR966_BIN PORT | rng.py inproc [PYTHON_DIR]
Expected: the same output in every mode (rng.expected)."""
import os, sys
here = os.path.dirname(os.path.abspath(__file__))
mode = sys.argv[1]
if mode == 'inproc':
    sys.path.insert(0, sys.argv[2] if len(sys.argv) > 2 else os.path.join(here, '..', '..', '..', 'python')); import soarlite.sml as sml
else:
    sys.path.insert(0, sys.argv[2]); import Python_sml_ClientInterface as sml
k = sml.Kernel.CreateRemoteConnection(True, '127.0.0.1', int(sys.argv[3])) if mode == 'soar-sml' else sml.Kernel.CreateKernelInNewThread()
agents = [k.CreateAgent(n) for n in ('alpha', 'beta')]
out = []
def cb(mid, ud, agent, msg): out.append((agent.GetAgentName(), msg))
for a in agents:
    a.RegisterForPrintEvent(sml.smlEVENT_PRINT, cb, None)
    a.ExecuteCommandLine('source ' + os.path.join(here, 'rng.soar'))
    a.ExecuteCommandLine('watch 1')
agents[0].ExecuteCommandLine('srand 42')
def show(t):
    print('==', t)
    for n, m in out:
        for l in m.splitlines():
            if l.strip():
                print(n, l)
    out.clear()
for a in agents:
    a.RunSelf(4)
show('each runs 4 in turn')
agents[1].ExecuteCommandLine('srand 7')
for a in agents:
    a.RunSelf(3)
show('srand in beta, each runs 3')
for a in agents:
    a.ExecuteCommandLine('init-soar')
agents[0].RunSelf(3); agents[1].RunSelf(1); agents[0].RunSelf(2); agents[1].RunSelf(4)
show('after init-soar')
print('rand', agents[0].ExecuteCommandLine('srand 3'))
sys.stdout.flush(); os._exit(0)
