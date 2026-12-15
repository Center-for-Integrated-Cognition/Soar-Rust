"""Bugs 1 and 7 (CIC report on 0.0.4): a client marks an output command pending, then complete,
before the next input phase. Expected (Soar 9.6.6): 3 client children after each run.
usage: outcmd_status.py SOAR966_BIN host|client|inproc PORT (LD_LIBRARY_PATH=SOAR966_BIN)."""
import sys, time
sys.path.insert(0, sys.argv[1])
import Python_sml_ClientInterface as sml
mode, port = sys.argv[2], int(sys.argv[3])
if mode == 'host':
    k = sml.Kernel.CreateKernelInNewThread(port); time.sleep(30); sys.exit()
k = sml.Kernel.CreateKernelInCurrentThread(True) if mode == 'inproc' else sml.Kernel.CreateRemoteConnection(True, '127.0.0.1', port)
a = k.CreateAgent('a1')
print(a.ExecuteCommandLine('source ' + __import__('os').path.join(__import__('os').path.dirname(__file__), 'outcmd_status.soar') + '').strip())
a.RunSelf(1); a.RunSelf(1)
m = a.GetCommand(0)
print('cmd', m.GetCommandName(), 'children', m.GetNumberChildren())
p = m.CreateStringWME('status', 'pending'); p.DestroyWME()
m.CreateStringWME('status', 'complete'); a.Commit()
for i in (1, 2):
    a.RunSelf(1); k.CheckForIncomingCommands()
    kids = [m.GetChild(j) for j in range(m.GetNumberChildren())]
    print('run', i, 'client children', len(kids), sorted((c.GetAttribute(), c.GetValueAsString()) for c in kids if c))
    print(' kernel', a.ExecuteCommandLine('print M1').strip())
k.Shutdown()
