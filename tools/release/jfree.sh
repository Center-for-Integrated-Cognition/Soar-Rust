#!/bin/sh
# The JFreeChart jars the Soar Java Debugger's RHS bar chart view needs (9.6.6 does not ship
# them): JFreeChart 1.0.9, JCommon 1.0.12 and the SWT chart composite, all LGPL, from Maven
# Central, cached in ${JFREE_CACHE:-$HOME/.cache/soar-jfree}. usage: tools/release/jfree.sh DEST_DIR
set -e
C=${JFREE_CACHE:-$HOME/.cache/soar-jfree}
mkdir -p "$C" "$1"
for u in jfree/jfreechart/1.0.9/jfreechart-1.0.9.jar jfree/jcommon/1.0.12/jcommon-1.0.12.jar jfree/jfreechart-swt/1.0.9/jfreechart-swt-1.0.9.jar; do
    f="$C/$(basename "$u")"
    [ -s "$f" ] || curl -sfL -o "$f" "https://repo1.maven.org/maven2/$u"
    cp "$f" "$1/"
done
cat > "$1/README.txt" <<'X'
JFreeChart 1.0.9, JCommon 1.0.12 and jfreechart-swt 1.0.9 (GNU LGPL, www.jfree.org), unmodified,
for the Soar Java Debugger's RHS bar chart view (Soar 9.6.6 does not ship them).
X
