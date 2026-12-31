#!/usr/bin/env python3
"""Percepts recorded and replayed (`save percepts`, `load percepts`) in Soar 9.6.6 and in
Soar-Rust: the recordings must be the same but for the names clients give identifiers and
elements, a replay must run as its recording did, and either program must replay the other's
file. Usage: tools/py/perceptcmp.py [SEED...]   (needs SOAR966 and tools/build_py.sh)"""
import os, re, subprocess, sys, tempfile
HERE = os.path.dirname(os.path.abspath(__file__))
os.environ.update({k: os.environ.get(k, '0') for k in ('KJMERGE', 'KSMEMCUE', 'KLTMLINKS', 'KETRACE', 'SOAR_RETE_VALUE_ORDER', 'KMAFIRST')})


def run(kernel, *args):
    p = subprocess.run([sys.executable, os.path.join(HERE, 'percepts.py')] + list(args), capture_output=True, text=True, env=dict(os.environ, KERNEL=kernel), timeout=300)
    if '=== LOG' not in p.stdout:
        sys.exit('%s %s failed:\n%s%s' % (kernel, args, p.stdout, p.stderr))
    # (9.6.6 also writes a replayed file's fields to the standard output)
    # (in `init-soar` it repeats the warning that a replay has ended; Soar-Rust does not)
    log = p.stdout.split('=== LOG\n')[1]
    return log.replace('==>S: S1 \n\nWarning: end of replay has been reached.\n> init-soar', '==>S: S1 > init-soar').splitlines()


def named(path):
    """A recording with client names and timetags numbered as they appear."""
    ids, tags, out = {}, {}, []
    for L in open(path).read().splitlines():
        L = re.sub(r'^(\d+) (-\d+) ', lambda m: '%s T%d ' % (m.group(1), tags.setdefault(m.group(2), len(tags))), L)
        L = re.sub(r'(?<= )([a-z]\d+)(?= )', lambda m: 'C%d' % ids.setdefault(m.group(1), len(ids)), L)
        out.append(L)
    return out


def diff(what, a, b):
    if a == b:
        return 0
    i = next(i for i in range(max(len(a), len(b))) if a[i:i + 1] != b[i:i + 1])
    print('DIFF %s at line %d\n   %s\n   %s' % (what, i + 1, '\n   '.join(a[i:i + 3])[:300], '\n   '.join(b[i:i + 3])[:300]))
    return 1


def trace(log):
    i = [i for i, L in enumerate(log) if L == '=====']
    return log[i[0]:i[1]]


bad = 0
with tempfile.TemporaryDirectory() as d:
    for seed in sys.argv[1:] or ['1', '2', '3']:
        f = {k: os.path.join(d, k + seed) for k in ('soar', 'rust')}
        for flush in ([], ['flush']):
            rec = {k: run(k, 'record', f[k], seed, *flush) for k in f}
            bad += diff('record %s' % seed, rec['soar'], rec['rust'])
            bad += diff('file %s' % seed, named(f['soar']), named(f['rust']))
        for w in f:
            rep = {k: run(k, 'replay', f[w]) for k in f}
            bad += diff('replay %s of %s' % (seed, w), rep['soar'], rep['rust'])
            bad += diff('replay %s of %s and its recording' % (seed, w), trace(rec[w]), trace(rep['rust']))
print('percepts: %s' % ('SAME' if not bad else '%d differences' % bad))
sys.exit(bad > 0)
