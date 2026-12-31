#!/bin/sh
# The documents of a Soar-Rust release: the manual and the guide to library/ from this repository, and the guides to the
# Soar library and to the conventions from a checkout of SoarGroup/Soar-Lean-Agents (SOAR_LEAN_AGENTS=DIR; by default the
# folder Soar-Lean-Agents next to this repository). usage: tools/release/docs.sh DEST_DIR
set -e
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
SLA=${SOAR_LEAN_AGENTS:-$ROOT/../Soar-Lean-Agents}
mkdir -p "$1"
cp "$ROOT"/docs/manual/*.md "$1/"
for f in Soar/docs/Soar-Library-Guide.md Conventions/Conventions-Guide.md; do
    if [ -f "$SLA/$f" ]; then cp "$SLA/$f" "$1/"
    else echo "WARNING: $SLA/$f not found; this release will lack it (set SOAR_LEAN_AGENTS)" >&2; fi
done
