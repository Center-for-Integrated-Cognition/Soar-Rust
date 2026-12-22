# What Soar 9.6.6 has that Soar-Rust lacks

Audit of 2026-12-22: each command's options tried on Soar 9.6.6 and on Soar-Rust, and the list of
RHS functions compared (all of 9.6.6's are present by name).

Useful to people writing agents:
- `visualize` (GraphViz pictures of working memory, smem, epmem, identity graphs and chunk formation)
- `trace --backtracing`: accepted, prints nothing
- `print --filename`, `print --varprint`, `print --gds`
- `preferences --object`
- `save percepts` / `load percepts` (recording and replaying input)
- `epmem --backup`

Tied to the C kernel:
- `save rete-network` / `load rete-network`
- memory-pool and Rete statistics (`stats --memory`, `stats --rete`), `debug allocate`,
  `debug internal-symbols`
- `load library` (shared-library extensions) and Tcl mode
- the libSoar library itself: SML clients connect to soar-sml over a socket, or use the Python module

Small differences:
- rules that differ only in the order of tests inside a negated condition count as duplicates here,
  as different rules in 9.6.6
- in a negated condition, an equality test on an already bound variable is printed last
- `print -o` without a stack is an error in 9.6.6; `ls` of a missing folder; `alias` column width
- a rule using `sum-ints` was handled differently in one probe; not analysed

Explainer:
- `chunk stats`, "Disjunction tests merged": 9.6.6 also counts merges made while loading rules
- lists of rules, results and backtraced firings are in address order in 9.6.6, creation order here;
  the order of conditions of an smem retrieval likewise, which can change an identity number
- 9.6.6 crashes on some deep justifications and when explaining a justification with learning off;
  Soar-Rust does not

On purpose: product name and version lines, and the extra settings (`chunk merge-justifications` etc.).
