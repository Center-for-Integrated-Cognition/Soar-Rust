"""CIC report on 0.0.5, open bug 2: the order a client gets output-link children in.
usage: order.py 966 SOAR966_BIN | order.py soar-sml SOAR966_BIN PORT | order.py inproc [PYTHON_DIR]
Expected: the same output in every mode as with 966 (order.expected)."""
import os, sys
here = os.path.dirname(os.path.abspath(__file__))
mode = sys.argv[1]
if mode == 'inproc':
    sys.path.insert(0, sys.argv[2] if len(sys.argv) > 2 else os.path.join(here, '..', '..', '..', 'python')); import soarlite.sml as sml
else:
    sys.path.insert(0, sys.argv[2]); import Python_sml_ClientInterface as sml
if mode == 'soar-sml':
    kernel = sml.Kernel.CreateRemoteConnection(True, '127.0.0.1', int(sys.argv[3]))
else:
    kernel = sml.Kernel.CreateKernelInNewThread()
agent = kernel.CreateAgent('test')
agent.LoadProductions(os.path.join(here, 'order.soar'))
def show(ident, ind):
    for i in range(ident.GetNumberChildren()):
        c = ident.GetChild(i)
        if c.IsIdentifier():
            print(ind + c.GetAttribute(), c.GetTimeTag())
            show(c.ConvertToIdentifier(), ind + '  ')
        else:
            print(ind + c.GetAttribute(), c.GetValueAsString(), c.GetTimeTag())
for step in range(5):
    agent.RunSelf(1)
    print('== after', step + 1)
    if agent.GetOutputLink():
        show(agent.GetOutputLink(), '  ')
sys.stdout.flush()
os._exit(0)
