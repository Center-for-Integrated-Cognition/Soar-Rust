"""Bug 5 (CIC report on 0.0.4): a source that an error stops must fail (GetLastCommandLineResult).
usage: srcfail.py SOAR966_BIN inproc|PORT  (LD_LIBRARY_PATH=SOAR966_BIN); compare 9.6.6 inproc with soar-sml.
Known difference: f2's parse error text."""
import sys, os
sys.path.insert(0, sys.argv[1])
import Python_sml_ClientInterface as sml
D = os.path.join(os.path.dirname(os.path.abspath(__file__)), 'srcfail') + '/'
mode = sys.argv[2]
k = sml.Kernel.CreateKernelInCurrentThread(True) if mode == 'inproc' else sml.Kernel.CreateRemoteConnection(True, '127.0.0.1', int(mode))
a = k.CreateAgent('soar')
for c in ['source ' + D + 'f1.soar', 'excise --all', 'source ' + D + 'f2.soar', 'excise --all', 'source ' + D + 'f3.soar', 'source ' + D + 'nothere.soar', 'source -x ' + D + 'f3.soar', 'print -c']:
    r = a.ExecuteCommandLine(c)
    print('>>', c, '->', a.GetLastCommandLineResult()); print(r)
k.Shutdown()
