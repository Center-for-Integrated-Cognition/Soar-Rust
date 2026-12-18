#!/bin/bash
# Bug 3 (CIC report on 0.0.4): typed `source` with options anywhere, vs Soar 9.6.6's CLI.
# usage: SOAR966=<9.6.6 bin dir> SOAR_RUST=<soar-lite> tools/bugs/srcopts.sh
cd "$(dirname "$0")/srcopts" || exit 1
n=0; bad=0
while IFS= read -r line; do
  n=$((n+1))
  a=$(printf '%s\nexit\n' "$line" | LD_LIBRARY_PATH=$SOAR966 SOAR_HOME=$SOAR966 $SOAR966/soar 2>&1 | sed -n '/^soar %/,$p' | sed 's/soar % //g; /^exit/d; /^\s*$/d')
  b=$(printf '%s\n' "$line" | $SOAR_RUST 2>&1 | sed -n '/^soar %/,$p' | sed 's/soar % //g; /^\s*$/d')
  if [ "$a" != "$b" ]; then bad=$((bad+1)); echo "DIFF: $line"; fi
done < cases.txt
echo "$((n-bad)) / $n cases match"
