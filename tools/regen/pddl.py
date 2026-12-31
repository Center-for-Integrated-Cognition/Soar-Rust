#!/usr/bin/env python3
"""Makes the agents of a Tasks/PDDL folder (used by regen.sh) in <domain>/soar/<problem>: pddl2ws.py, then the WorldSpec tools of
$WORLDGEN. The folder does not store the agents, so the problems are listed here. An agent that the generator refuses has no
rules file, and the reason is printed."""
import os, sys
from pathlib import Path

PROBLEMS = {"blocksworld-3ops": "p01-sussman p02-4blocks p03-5blocks", "blocksworld-4ops": "instance-1 instance-2 instance-3",
            "ferry": "p01-l2-c1 p02-l3-c2 p03-l3-c3", "grid": "instance-1", "gripper": "instance-1", "hanoi": "hanoi-3 hanoi-4 hanoi-5",
            "logistics": "instance-1", "movie": "instance-1 instance-2", "mprime": "instance-1", "mystery": "instance-1"}

root = Path(sys.argv[1]).resolve()
sys.path.insert(0, str(root / "tools"))
import run_pddl

print("== PDDL agents")
for dom, names in PROBLEMS.items():
    for name in names.split():
        p = root / dom / "soar" / name
        for f in p.glob("*-rules.soar"):
            f.unlink()
        info, msg = run_pddl.build(root / dom, name + ".pddl")
        if not info:        # (before 30 December 2026 spec_backend.py left an empty file)
            for f in p.glob("*-rules.soar"):
                f.unlink()
        print(dom, name, f"ok, {info['nrules']} rules" if info else "REFUSED " + msg.strip().splitlines()[-1])
