#!/usr/bin/env python3
"""The walk of waypoints.soar with chunking off, and on with each setting of `chunk smem-cue-tests` and
`chunk add-ltm-links`: recalls from semantic memory, decisions, and whether it still visits the same places.
The `off` rows are what Soar 9.6 does. Usage: SOAR_RUST=target/release/soar-lite tools/smemcue/walk.py"""
import os, re, subprocess, tempfile
HERE = os.path.dirname(os.path.abspath(__file__))
RUST = os.environ.get("SOAR_RUST", os.path.join(HERE, "..", "..", "target", "release", "soar-lite"))


def walk(learn, tests, links):
    with tempfile.NamedTemporaryFile("w", suffix=".txt") as f:
        f.write(f"chunk smem-cue-tests {tests}\nchunk add-ltm-links {links}\nsource {HERE}/waypoints.soar\nchunk {learn}\nrun 3000\n")
        f.flush()
        t = subprocess.run([RUST, "--commands", f.name], capture_output=True, text=True, stdin=subprocess.DEVNULL).stdout
    n = re.search(r"(\d+) decision cycles", t)
    return re.findall(r"^AT (\d+)", t, re.M), "DONE" in t, t.count("RECALL"), int(n.group(1)) if n else 0


base = None
print(f"{'chunk':8}{'cue tests':11}{'links':7}{'recalls':>8}{'decisions':>11}  walk")
for row in [("never", "on", "off"), ("always", "off", "off"), ("always", "off", "on"), ("always", "on", "off"), ("always", "on", "on")]:
    path, done, recalls, dcs = walk(*row)
    base = base or path
    print(f"{row[0]:8}{row[1]:11}{row[2]:7}{recalls:8}{dcs:11}  {'the same, done' if done and path == base else f'stuck after {len(path)} of {len(base)} places'}")
