#!/usr/bin/env bash
# Regenerates every test agent that the generators of SoarGroup/soar-lean-agents make, in a scratch copy, compares it
# with the stored files and checks it with worldcheck. Rerun it whenever a generator, World-Conventions or the
# library changes. Nothing in the repository is written; copy what you want to keep from OUT.
#
# Usage: tools/regen/regen.sh SOAR-LEAN-AGENTS OUT      (OUT must not exist; needs elan with Lean 4.35.0,
#        see SoarLean/install-lean-sandbox.sh, about 5 minutes the first time; WORK, default OUT.work, keeps the build)
#
# OUT/Tasks: the regenerated tasks. OUT/families: the 67 family variants (familygen). OUT/report.txt: what differs
# from the stored files, generator errors, violations (soar-conv folders follow Soar-Conventions, which worldcheck does not check).
set -eu
export PYTHONDONTWRITEBYTECODE=1 PATH="$HOME/.elan/bin:$PATH"
S=$(cd "$1" && pwd); mkdir "$2"; OUT=$(cd "$2" && pwd); WORK=${WORK:-$OUT.work}
HERE=$(cd "$(dirname "$0")" && pwd)
Z=$(ls "$S"/SoarLean/SoarLean-*.zip | sort | tail -1)          # the newest by date
if [ ! -x "$WORK/SoarLean/agentgen/.lake/build/bin/familygen" ] || [ "$(cat "$WORK/from" 2>/dev/null)" != "$(basename "$Z")" ]; then
  rm -rf "$WORK/SoarLean"; mkdir -p "$WORK"; unzip -qo "$Z" -d "$WORK"
  unzip -qo "$S/CMC/cmcsoar-release-2026-11-14.zip" -d "$WORK/SoarLean"
  (cd "$WORK/SoarLean/agentgen" && lake build agentgen worldcheck rosiegen familygen > "$WORK/lake.log" 2>&1) || { tail "$WORK/lake.log"; exit 1; }
  basename "$Z" > "$WORK/from"
fi
WG="$WORK/SoarLean/worldgen"; BIN="$WORK/SoarLean/agentgen/.lake/build/bin"; R="$OUT/report.txt"
echo "generators: $(basename "$Z"), soar-lean-agents $(git -C "$S" rev-parse --short HEAD)" | tee "$R"
cp -r "$S/Tasks" "$OUT/Tasks"; mkdir "$OUT/Soar"; ln -s "$S/Soar/soar-library" "$OUT/Soar/soar-library"
cd "$OUT/Tasks/From-English/rosie-teaching"
CTL=$(ls */*/*-sc*-rules.soar | while read -r f; do echo "$(dirname "$f") $(basename "$f" | grep -o 'sc[0-9]\(-sc[0-9]\)*-rules' | sed 's/-rules//; s/-sc/,SC-/g; s/^sc/SC-/')"; done)
# the stored rules go first, so that a generator that fails cannot pass for one that agrees
find "$OUT/Tasks/From-English" "$OUT/Tasks/webtasks/classic-ai" "$OUT"/Tasks/Families/*/english -name '*-rules.soar' -delete
fail() { echo "ERROR $1: $(tail -1 "$2" | cut -c1-200)" | tee -a "$R"; }
L="$WORK/log"
for g in */*/gen.py; do python3 "$g" > "$L" 2>&1 || fail "$g" "$L"; done
for g in */*/gen-soar-conv.py; do python3 "$g" > "$L" 2>&1 || fail "$g" "$L"; done
# path A (Lean, then the conventions pass): the task, and the start that its WorldSpec was made for
while read -r t w; do o=${w%/*}/$t-lean-a-rules.soar; "$BIN/rosiegen" compile "$t" "$w" "$o" > "$L" 2>&1 && python3 "$WG/convpass.py" "$o" >> "$L" 2>&1 || { rm -f "$o"; fail "$o" "$L"; }; done <<EOF
tower-of-hanoi block-puzzles/tower-of-hanoi/init-tower3.world
goose-fox-beans river-crossing-puzzles/fox-goose-bean/init-fox.world
color-ken-ken logic-puzzles/kenken/init-color-ken.world
EOF
echo "$CTL" | while read -r d c; do python3 "$d/gen.py" --control "$c" > "$L" 2>&1 || fail "$d $c" "$L"; done
cd ..; for w in artists mc wizards zebra; do (cd $w-world && python3 gen.py > "$L" 2>&1) || fail $w-world "$L"; done
# path B (WorldSpec)
for j in "$OUT"/Tasks/From-English/rosie-teaching/*/*/*-worldspec.json "$OUT"/Tasks/webtasks/classic-ai/*/*-worldspec.json "$OUT"/Tasks/Families/*/english/*/*-worldspec.json; do
  case $j in */rosie-teaching/*) o=${j%-worldspec.json}-lean-b-rules.soar;; *) o=${j%-worldspec.json}-rules.soar;; esac
  (cd "$WG" && python3 spec_backend.py "$j" "$o" > "$L" 2>&1) || { rm -f "$o"; fail "$j" "$L"; }
done
"$BIN/familygen" "$OUT/families"
if [ -d "$OUT/Tasks/PDDL" ]; then WORLDGEN="$WG" python3 "$HERE/pddl.py" "$OUT/Tasks/PDDL" | tee -a "$R"; fi
echo "== differences from the stored files" | tee -a "$R"
diff -rq -x __pycache__ "$S/Tasks" "$OUT/Tasks" | sed "s|$S/||; s|$OUT/|regenerated |" | tee -a "$R" || true
mkdir "$WORK/zip.$$"; unzip -qo "$(ls "$S"/Tasks/Families/families-world-lean-*.zip | sort | tail -1)" -d "$WORK/zip.$$"
for f in "$OUT"/families/*/; do diff -rq "$WORK/zip.$$/$(basename "$f")" "$f" | sed "s|$WORK/zip.$$/|families zip |; s|$OUT/|regenerated |" | tee -a "$R" || true; done
echo "== worldcheck" | tee -a "$R"
find "$OUT/Tasks/From-English" "$OUT/Tasks/webtasks/classic-ai" "$OUT"/Tasks/Families/*/english "$OUT/Tasks/PDDL" -name '*-rules.soar' ! -path '*/soar-conv/*' 2>/dev/null | sort | while read -r f; do "$BIN/worldcheck" --task "$f" 2>&1 || true; done > "$WORK/wc.txt"
for v in "$OUT"/families/*/world-lean/*/; do "$BIN/worldcheck" $(ls "$v"*.soar | sed 's/^/--task /') 2>&1 || true; done >> "$WORK/wc.txt"
echo "$(grep -c '^==' "$WORK/wc.txt") files, $(grep -c ' 0 violations' "$WORK/wc.txt") without a violation" | tee -a "$R"
grep -v ' 0 violations' "$WORK/wc.txt" | sed "s|$OUT/||" | tee -a "$R" || true
