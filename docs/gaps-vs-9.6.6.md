# What Soar 9.6.6 has that Soar-Rust lacks

Audit of 2026-12-22: each command's options tried on Soar 9.6.6 and on Soar-Rust, and the list of
RHS functions compared (all of 9.6.6's are present by name).

What agent writers use is now all here: `visualize`, `trace --backtracing`, `print --filename`,
`--varprint` and `--gds`, `preferences --object`, `save percepts` / `load percepts` and
`epmem --backup` were added on 2026-12-22, and `save rete-network` / `load rete-network`,
`stats --memory`, `stats --rete`, `stats --learning` and `chunk --stats` on 2026-12-31.

Tied to the C kernel:
- `debug allocate`, `debug internal-symbols`
- `load library` (shared-library extensions) and Tcl mode
- the libSoar library itself: SML clients connect to soar-sml over a socket, or use the Python module

Small differences:
- rules that differ only in the order of tests inside a negated condition count as duplicates here,
  as different rules in 9.6.6
- in a negated condition, an equality test on an already bound variable is printed last
- `ls` of a missing folder, `source` of a file in a missing folder: other messages; `alias` column width
- the parser's message for some malformed right-hand sides
- a `state` test of a second state in a rule, as in `(state <s> ^foo <x>) (state <x> ^bar 1)`, holds
  only for states here; 9.6.6 drops it, so `<x>` can be any object
- a rule using `sum-ints` was handled differently in one probe; not analysed

Explainer:
- `chunk stats`, "Disjunction tests merged": 9.6.6 also counts merges made while loading rules
- lists of rules, results and backtraced firings are in address order in 9.6.6, creation order here;
  the order of conditions of an smem retrieval likewise, which can change an identity number
- 9.6.6 crashes on some deep justifications and when explaining a justification with learning off;
  Soar-Rust does not

On purpose, where 9.6.6 has a slip:
- `visualize`: 9.6.6 writes some files GraphViz can't draw (`<FONT COLOR` without `=`, unescaped
  text, arrows to ports that don't exist, a preference mark outside its cell); here all of them draw
- `load percepts --close` closes the stream; in 9.6.6 it stays open and warns in each input phase
- the order of conditions when no condition gives a root but the state's own, as in
  `(state <s> ^top-state <s>)`: 9.6.6 puts a negated condition that needs only `<s>` before the state
  condition, where it is tested against every state, and the rule can miss matches; here the state
  comes first (John, 2026-12-30)
- episodes, when an object linked to a long-term memory gives way to another object under the same
  attribute between two episodes: 9.6.6 goes on recording the first one's link (`@1` where working
  memory has `@2`); here each episode has the link of its own object (John, 2026-12-31). An object
  that stays and is linked, or linked anew, keeps its first link in the episodes, as in 9.6.6
- `save chunks` to a file that can't be written is an error; 9.6.6 says it was written

Rete-network files are in 9.6.6's format, and each program loads the other's. Differences:
- `:interrupt` flags, the evidence behind RL values and all digits of floating-point numbers are kept.
  9.6.6 keeps six decimals and drops the rest; it skips what Soar-Rust adds at the end of a file
- a file that can't be read leaves the agent as it was, and the reason is printed. 9.6.6 empties the
  agent first, and crashes on a file of another kind
- after loading, templates know the rules they made before. 9.6.6 can make some of them a second time.
  So can Soar-Rust with a file that 9.6.6 saved, if the rules test the superstate
- a join on a value (an extension of this kernel's Rete) is written as an unhashed join, which 9.6.6
  runs correctly but more slowly
- inside a negation that holds another negation, the positive conditions come first
- `Rete save operation failed.` also says what to do about justifications

Statistics:
- `stats --rete` prints the live tokens where 9.6.6 prints its counts of activations, which are
  always 0 in the release
- `stats --memory` lists this kernel's tables (items used and free, bytes), not 9.6.6's memory pools
- `chunk --stats` and `chunk -s` print the same as `chunk stats`; 9.6.6 takes them and prints the
  summary of settings

Files: episodic and semantic memory files (so also `epmem --backup` and `smem --backup`) are in
Soar-Rust's own format, not SQLite. Percept files are 9.6.6's, and each program replays the other's.

On purpose: product name and version lines, and the extra settings (`chunk merge-justifications` etc.). Chunks over semantic memory test which memory a cue named and a math query's values (`chunk smem-cue-tests`, on by default; README.md; `KSMEMCUE=0` for Soar's). `chunk add-ltm-links` is on by default (`KLTMLINKS=0` for Soar's default, off). `chunk allow-opaque confident` (off by default; README.md) learns only over recalls that are certain. Eligibility traces are on by default and corrected (README.md; `KETRACE=0` for Soar's).
