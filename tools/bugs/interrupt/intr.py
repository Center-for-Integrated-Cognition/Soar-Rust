"""(interrupt) in a run through the Python module: the run result keeps 9.6.6's "Run stopped (interrupted)." line.
usage: intr.py 966 SOAR966_BIN | intr.py inproc PYTHON_DIR; the run lines must match."""
import sys, os, threading
mode = sys.argv[1]; sys.path.insert(0, sys.argv[2])
if mode == 'inproc':
    import soarlite.sml as sml
else:
    import Python_sml_ClientInterface as sml
k = sml.Kernel.CreateKernelInNewThread()
a = k.CreateAgent('t')
print(a.ExecuteCommandLine('source ' + os.path.join(os.path.dirname(os.path.abspath(__file__)), 'intr.soar') + ''))
def run():
    print('run1', repr(a.ExecuteCommandLine('run 50')), flush=True)
    print('run2', repr(a.ExecuteCommandLine('run 50')), flush=True)
    print('run3', repr(a.ExecuteCommandLine('run')), flush=True)
t = threading.Thread(target=run); t.start(); t.join(10)
print('stats', a.ExecuteCommandLine('stats').splitlines()[:3] if not t.is_alive() else 'still running', flush=True)
os._exit(0)
