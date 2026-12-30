#!/usr/bin/env python3
"""Regenerates the agents of a Tasks/PDDL folder (used by regen.sh): for every <domain>/soar/<problem>, pddl2ws.py, then the
WorldSpec tools of $WORLDGEN. An agent that the generator refuses loses its rules file, and the reason is printed."""
import glob, os, sys
from pathlib import Path

root = Path(sys.argv[1]).resolve()
sys.path.insert(0, str(root / "tools"))
import run_pddl

print("== PDDL agents")
for d in sorted(glob.glob(f"{root}/*/soar/*/")):
    p = Path(d)
    for f in p.glob("*-rules.soar"):
        f.unlink()
    info, msg = run_pddl.build(p.parent.parent, p.name + ".pddl")
    if not info:        # (spec_backend.py leaves an empty file)
        for f in p.glob("*-rules.soar"):
            f.unlink()
    print(p.parent.parent.name, p.name, f"ok, {info['nrules']} rules" if info else "REFUSED " + msg.strip().splitlines()[-1])
