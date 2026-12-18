"""Bug 6 (CIC report on 0.0.4): a plain run, or Kernel.RunAllAgents, must run every agent
in the kernel, as Soar 9.6.6's RunScheduler does. Prints decision counts and the event order.
usage: multirun.py SOAR966_BIN host|client|inproc PORT (LD_LIBRARY_PATH=SOAR966_BIN).
multirun-inproc.expected: the same with an in-process 9.6.6 kernel (inproc mode; its Run* methods return "DirectRun completed").
multirun.expected is a remote 9.6.6 kernel's output (host in one process, client in another);
run the client against soar-sml --port PORT and diff."""
import os, sys, time
sys.path.insert(0, sys.argv[1])
import Python_sml_ClientInterface as sml
mode, port = sys.argv[2], int(sys.argv[3])
if mode == 'host':
    k = sml.Kernel.CreateKernelInNewThread(port); time.sleep(60); sys.exit()
k = sml.Kernel.CreateKernelInCurrentThread(True) if mode == 'inproc' else sml.Kernel.CreateRemoteConnection(True, '127.0.0.1', port)
here = os.path.dirname(os.path.abspath(__file__))
log = []
def sysev(i, u, kk): log.append('sys:%d' % i)
def updev(i, u, kk, f): log.append('upd:%d' % i)
def runev(i, u, ag, ph): log.append('%s:%d' % (ag.GetAgentName(), i))
k.RegisterForSystemEvent(sml.smlEVENT_SYSTEM_START, sysev, None)
k.RegisterForSystemEvent(sml.smlEVENT_SYSTEM_STOP, sysev, None)
k.RegisterForUpdateEvent(sml.smlEVENT_AFTER_ALL_OUTPUT_PHASES, updev, None)
k.RegisterForUpdateEvent(sml.smlEVENT_AFTER_ALL_GENERATED_OUTPUT, updev, None)
ags = {}
for n in ('a2', 'a1'):   # created out of name order on purpose
    a = k.CreateAgent(n); ags[n] = a
    a.ExecuteCommandLine('srand 1')
    # the agent learns its own name through the halt rule's test
    a.ExecuteCommandLine('source ' + os.path.join(here, 'multirun.soar'))
    a.ExecuteCommandLine('sp {elab*agent (state <s> ^superstate nil) --> (<s> ^agent %s)}' % ('two' if n == 'a2' else 'one'))
    for e in (sml.smlEVENT_BEFORE_RUN_STARTS, sml.smlEVENT_AFTER_RUN_ENDS, sml.smlEVENT_AFTER_DECISION_CYCLE):
        a.RegisterForRunEvent(e, runev, None)
a1, a2 = ags['a1'], ags['a2']
def dc(a): return a.GetDecisionCycleCounter()
def step(label, f):
    del log[:]
    r = f()
    if mode != 'inproc': time.sleep(0.3); k.CheckForIncomingCommands()
    r = (r or '').strip().replace('\n', ' | ') if isinstance(r, str) else r
    print('%-24s a1=%d a2=%d result=%r' % (label, dc(a1), dc(a2), r))
    print('   events', ' '.join(log))
step('a1 run -d -i p 1', lambda: a1.ExecuteCommandLine('run -d -i p 1'))
step('RunAllAgents(1)', lambda: k.RunAllAgents(1))
step('a1 run -d 1', lambda: a1.ExecuteCommandLine('run -d 1'))
step('a2 run -p 3', lambda: a2.ExecuteCommandLine('run -p 3'))
step('a1 run -e 4', lambda: a1.ExecuteCommandLine('run -e 4'))
step('a1 run -d 1 --self', lambda: a1.ExecuteCommandLine('run -d 1 --self'))
step('a2 run 5 (a2 halts)', lambda: a2.ExecuteCommandLine('run 5'))
step('a1 run -d 2', lambda: a1.ExecuteCommandLine('run -d 2'))
step("a1 run -o 2", lambda: a1.ExecuteCommandLine("run -o 2"))
step("a2 run -d 3 --self", lambda: a2.ExecuteCommandLine("run -d 3 --self"))
step("RunAllAgents(2)", lambda: k.RunAllAgents(2))
step('a2 init-soar', lambda: a2.ExecuteCommandLine('init-soar'))
step('a1 run -d 2 -i e', lambda: a1.ExecuteCommandLine('run -d 2 -i e'))
step('a2 run -o 2 -i d', lambda: a2.ExecuteCommandLine('run -o 2 -i d'))
step('a1 run -e 7', lambda: a1.ExecuteCommandLine('run -e 7'))
step('a1 run -p 2 -i d', lambda: a1.ExecuteCommandLine('run -p 2 -i d'))
step('a1 run (stop at 18)', lambda: a1.ExecuteCommandLine('run'))
step('a2 run -d 9 (intr 24)', lambda: a2.ExecuteCommandLine('run -d 9'))
step('a1 run -d 3 --self', lambda: a1.ExecuteCommandLine('run -d 3 --self'))
step('a2 init-soar', lambda: a2.ExecuteCommandLine('init-soar'))
step('RunAllAgentsForever', lambda: k.RunAllAgentsForever())
step('a1 soar stop; run -d 2', lambda: a1.ExecuteCommandLine('soar stop') + a1.ExecuteCommandLine('run -d 2'))
step('a1 run -o 3', lambda: a1.ExecuteCommandLine('run -o 3'))
k.Shutdown()
