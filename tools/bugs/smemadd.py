"""CIC report on 0.0.5, open bug 1: smem --add in a sourced file was dropped unless the file was
the first thing loaded into a new agent. Prints each sequence's commands, their results and the
smem node count. Expected: the same output from Soar 9.6.6 and Soar-Rust (except the SQLite
lines of smem --stats).
Compare with smemadd.expected (9.6.6 output without the smem --stats result lines).
usage: smemadd.py 966 SOAR966_BIN | smemadd.py rust [PYTHON_DIR]   (PYTHON_DIR holds soarlite)"""
import os, re, sys
here = os.path.dirname(os.path.abspath(__file__))
if sys.argv[1] == '966':
    sys.path.insert(0, sys.argv[2]); import Python_sml_ClientInterface as sml
else:
    sys.path.insert(0, sys.argv[2] if len(sys.argv) > 2 else os.path.join(here, '..', '..', 'python')); import soarlite.sml as sml
os.chdir(os.path.join(here, 'smemadd'))
seqs = [["smem --set database memory", "source smem1.soar"], ["smem --stats", "source smem1.soar"],
        ["source smem1.soar", "init-soar", "smem --clear", "source smem1.soar"], ["source rule1.soar", "source smem1.soar"],
        ["source smem1.soar", "source smem2.soar"], ["source smem1.soar"], ["smem --enable", "source smem1.soar", "source smem2.soar"],
        ["source rule1.soar", "source smem1.soar", "smem --remove {(@1 ^name first)}", "source smem2.soar"]]
k = sml.Kernel.CreateKernelInCurrentThread(True)
for i, s in enumerate(seqs):
    a = k.CreateAgent('a%d' % i)
    for c in s:
        print('  ', c, '=>', repr(a.ExecuteCommandLine(c)))
    m = re.search(r'Nodes:\s+(\d+)', a.ExecuteCommandLine('smem --stats'))
    print(' / '.join(s), '-> nodes', m.group(1) if m else '?')
    k.DestroyAgent(a)
k.Shutdown()
