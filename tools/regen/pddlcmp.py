#!/usr/bin/env python3
"""The PDDL agents on Soar 9.6.6 and on Soar-Rust: outcome, decisions, actions, and whether the plan is valid.

Usage: SOAR966=DIR RUST_PY=DIR tools/regen/pddlcmp.py PDDL-FOLDER OUT.jsonl [SEEDS] [CAP] [CHUNK]

PDDL-FOLDER: Tasks/PDDL with the rules made (regen.sh), at its place beside Soar/soar-library. SOAR966: the folder with
9.6.6's Python_sml_ClientInterface.py; RUST_PY: python/ of this repository, built with soar-rust (tools/build_py.sh). An agent
without a rules file is skipped. TL: seconds for a run (200). JOBS: runs at a time (4). Needs unified-planning for the plan check."""
import concurrent.futures as cf, glob, json, os, subprocess, sys, tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
root, out = os.path.abspath(sys.argv[1]), sys.argv[2]
seeds, cap, chunk = int((sys.argv[3:4] or ["3"])[0]), int((sys.argv[4:5] or ["5000"])[0]), (sys.argv[5:6] or ["never"])[0]
TL = float(os.environ.get("TL", "200"))
SHIM = tempfile.mkdtemp()
open(f"{SHIM}/soar_sml.py", "w").write("from Python_sml_ClientInterface import *\n")
PATHS = {"soar": [SHIM, os.environ["SOAR966"]], "rust": [os.path.join(HERE, "..", "bench", "rustsml"), os.environ["RUST_PY"]]}
RUN = """
import json, sys
sys.path.insert(0, sys.argv[1] + '/tools')
import run_pddl as r
from pathlib import Path
p = Path(sys.argv[2]); dom = p.parent.parent
load = next(f for f in p.glob('*.soar') if not f.name.endswith('-rules.soar'))
x = r.run(str(p), str(load), int(sys.argv[3]), int(sys.argv[4]), sys.argv[5])
x['valid'] = r.validate(dom / 'domain.pddl', dom / 'problems' / (p.name + '.pddl'), x['actions']) if x['outcome'] == 'success' else '-'
print('RESULT ' + json.dumps(x))
"""


def go(job):
    d, seed, engine = job
    env = dict(os.environ, PYTHONPATH=os.pathsep.join(PATHS[engine]), PYTHONDONTWRITEBYTECODE="1",
               KJMERGE="0", KSMEMCUE="0", KLTMLINKS="0", KETRACE="0", SOAR_RETE_VALUE_ORDER="0")
    r = dict(agent=os.path.relpath(d, root).replace("/soar/", " ").strip("/"), seed=seed, engine=engine)
    try:
        p = subprocess.run([sys.executable, "-c", RUN, root, d, str(seed), str(cap), chunk], env=env, capture_output=True, text=True, timeout=TL)
    except subprocess.TimeoutExpired:
        return dict(r, outcome="time")
    res = [l for l in p.stdout.splitlines() if l.startswith("RESULT ")]
    return dict(r, **json.loads(res[0][7:])) if res else dict(r, outcome="error", error=(p.stderr or p.stdout)[-400:])


dirs = [os.path.dirname(f) for f in sorted(glob.glob(f"{root}/*/soar/*/*-rules.soar"))]
jobs = [(d, s, e) for d in dirs for s in range(1, seeds + 1) for e in ("soar", "rust")]
with cf.ThreadPoolExecutor(int(os.environ.get("JOBS", "4"))) as ex, open(out, "w") as o:
    res = list(ex.map(go, jobs))
    for x in res:
        o.write(json.dumps(x) + "\n")
same = 0
for a, b in zip(res[::2], res[1::2]):
    k = [(x["outcome"], x.get("decisions"), x.get("actions"), x.get("valid")) for x in (a, b)]
    timed = "time" in (a["outcome"], b["outcome"])
    ok = k[0] == k[1] and not timed
    same += ok
    show = lambda x: f"{x['outcome']} {x.get('decisions', '')} dc {x.get('n_actions', '')} actions {x.get('valid', '')} {x.get('cpu', '')} s {x.get('error', '')}"
    print(f"{a['agent']:32} {a['seed']} {'same' if ok else 'TIME' if timed else 'DIFFERENT':9} | {show(a)} | {show(b)}")
print(f"{same} of {len(res) // 2} the same")
