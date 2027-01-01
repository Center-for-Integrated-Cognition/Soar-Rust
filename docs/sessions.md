# Session log

## 2026-12-09, session 1: phase 0 (setup)

Done:
- Reference inputs copied from John's PC into `reference/` (the Soar 9.6.6 zip is in
  Soar-Lean-Agents/Soar/OLD, not Soar/). soar-lean built with Lean 4.35.0; Soar 9.6.6 runs through
  its own Python bindings (`bin/linux_x86-64`). Soar source pinned to `2b8dae987` (docs/inputs.md).
- Soar 9.6.6 configured with excluded features off: chunking is set to `never` for every agent
  by the harness; RL, episodic memory, WMA and SVS are off by default and stay off because every
  program that turns one on is out of scope.
- `tools/scope.py`: 5,293 regression programs sorted, 3,391 in scope, 1,902 out
  (docs/test-scope.md, tools/inscope.tsv).
- `tools/difft.py`, `tools/tolcmp.py`, `tools/run_inscope.sh`: three-way differential tool
  (Soar 9.6.6, soar-lean, soar-lite-rust) with relative tolerance 1e-9 and near-tie flagging;
  self-checked with soar-lean standing in for the Rust engine.
- In-scope run: **3,391 / 3,391 programs agree between soar-lean and Soar 9.6.6**
  (docs/phase0-inscope-results.txt; about 10 minutes on 4 cores).
- SML protocol and debugger event survey: docs/sml-survey.md.

Acceptance check (PLAN.md phase 0): in-scope tests agree on soar-lean and Soar 9.6.6 — passed.
In-scope list approved by John — pending.

Open issues:
- Approve the in-scope list; decide whether the 43 in-scope programs that keep semantic memory in
  a file (`smem --set database file`) stay in scope (PLAN.md assumption 1 says in memory only).
- `tests/agentlib/runs` is not in the release zip (only its catalog), but phase 4's check names
  agentlib traces; the agents would have to come from John's PC.
- The debugger's local-kernel mode loads libSoar through JNI; Soar-Lite will serve it with
  `-remote` (docs/sml-survey.md). Phase 6c's check should say so.

## 2026-12-09, session 1 (continued): phase 1 (parser, types, RNG)

John said "next" with the phase 0 card unanswered; taken as approval of the in-scope list, with the
question of the 43 file-database smem programs left open on the card (it does not affect parsing).

Done:
- soar-core: `sym` (symbols, quoting, exact `std::fixed` printing), `syntax` (conditions, actions,
  productions, `toSoar` printer), `rand` (MT19937), `graph` (closure), `rhsfns` (function table),
  `parse` (tokenizer, constants, productions, `gp`, `parseFile`, smem clauses), `config` (smem,
  agent, exploration settings, multi-attributes, symbol order), `loader` (soar-lean's `source`,
  `excise`, `-s` and cut-at-bad-production handling).
- Reference `parse-dump` built from the Lean specification (tools/lean) and the Rust one
  (crates/soar-cli/src/bin/parse-dump.rs) print the same S-expression dump.

Acceptance check (PLAN.md phase 1: all in-scope .soar files parse identically to soar-lean):
**passed** — 3,434 / 3,434 in-scope files (programs and their .pre.soar) identical; also 5,362 /
5,362 files including out-of-scope programs, and 38,000 mutated programs from mutation fuzzing
(after fixing Lean `Repr` line-breaking in two error messages). MT19937 sequences identical to
the Lean `MT` for four seeds (7,600 values).

Deferred:
- `Store.lean` (writing and reading semantic/episodic stores in files) moves to phase 5: its types
  are semantic memory's, and whether file-backed smem is in scope is John's open decision.
- Configs of excluded features (epmem, WMA, chunking, SVS) are not read; RL settings are read
  (they are in `agentConfig`) but unused.

Open issues: as in session 1, plus integers beyond 64 bits saturate (the Lean `Int` is unbounded;
no test has one).

Decision (2026-12-09): John approved the in-scope list and kept the 43 file-database smem programs
in scope (option "approve, keep file-db programs in"). PLAN.md assumption 1 updated; file-backed
semantic memory (`Store.lean`) is part of phase 5.

## 2026-12-09 — session 3, phase 2 (working memory, preferences, RHS)

Done:
- soar-core: `rhs` (every right-hand-side function of Rhs.lean: arithmetic with 64-bit wrapping,
  `/`, trig, headings, `round-off`, extrapolation, haversine, dice probabilities, string functions,
  C `strtoll`/`strtod` reading including hex floats, `min`/`max`, the state-reading functions
  (`dc`, `@`, `size`, `sum`, `product`, the `set-` family, `select-point-closest-to-vector`,
  `make-constant-symbol`, `timestamp`, `accept`), `rand-int`/`rand-float`, `RVal.eval`,
  `RVal.evalR` with `RState.canon`); `prefs` (preference resolution in its stages, `resolve`,
  `oskEquiv`/`oskAdd`/`oskSelect`); `wmix` (the working-memory index `WIx`: add, remove, build,
  links).
- `Sym::Int` is now `i128`, so integer arithmetic follows Lean's unbounded `Int` (closes the
  session 2 open issue on integers beyond 64 bits).
- Lean's `Float.toBits` gives every NaN as `0x7ff8000000000000`; `Sym::of_float` now does the same
  (`lean::float_to_bits`). Found by the unit comparison (a NaN inside `concat`/`strlen` evaluated
  without the agent state).

Acceptance check (PLAN.md phase 2: RHS function tests and unit traces match), read as a unit
differential test against the specification — reference `unit-dump` built from Lean
(tools/lean/UnitDump.lean) against the Rust `unit-dump`, compared exactly by tools/unitcmp.py:
**passed**.
- Every RHS value of every production in the 3,391 in-scope test programs (50,196 productions,
  305,425 results, including tests/rhslib and tests/rhsfuzz), evaluated with and without a
  synthetic agent state, with one random-number generator carried through each file: identical.
- Generated cases, 20 seeds: 60,000 random RHS productions (typed numeric trees and untyped
  trees over all functions), 60,000 preference sets (filters, `resolve` choosing first and last,
  OSK sets), 60,000 add/remove sequences on the index: identical.
- Phase 1 rechecked after the changes: 5,362 / 5,362 files parse identically.

Not covered yet: RHS behaviour inside full runs (tests/rhslib traces) needs the decision cycle and
is checked with phase 4's trace comparison.

Open issues: none new.

## 2026-12-09 — session 4, phase 3 (matching)

Done:
- soar-core `matching`: bindings (`Binding`, letters, long-term-identifier marks), the tests
  (`RelOp.holdsL`, `STest.run`, `Pat.run`), the nested-loop matcher `matchConds` and its indexed
  form `matchCondsIx` (one function over `Wm::All` / `Wm::Ix`), negated conjunctions as trees
  (`NegNodes.tree`, `NegTree.holds`), the join order (`joinOrder`, with `moveRel` for cycles of
  relational tests), Soar's condition reorderer (`soarCondOrder`: simplify, cost-ordered choice
  with Soar 9.6.6's tie-breaks, restore of saved tests), and the condition helpers from
  Cycle.lean (`reteConds`, `reteAssign`, `usesLti`, `usesOrd`).
- soar-core `rete`: the model of Soar's Rete order (Rete.lean, function by function): alpha
  memories filled newest first, beta memories, MP nodes merged and split, negative nodes, CN and
  partner nodes, left and right unlinking and relinking, token trees removed leftmost leaf first,
  and the step records of each match (`live`, `gone`).
- Reference dumps: the loader and printers moved to tools/lean/SLCommon.lean (a `lean_lib`),
  shared by `parse-dump` and `unit-dump`; Rust printers in crates/soar-cli/src/dump.rs.

Acceptance check (PLAN.md phase 3: match sets match across the fuzz suites), as a differential
test of `unit-dump match PROG CASE` (tools/matchcmp.py): each program's rules with their join
order, Soar's order and the Rete's order, then its final working memory plus random elements,
with states, long-term links and letters, driven through a script of Rete additions, removals and
rule loading, dumping after each step every rule's matches (`matchConds` and `matchCondsIx`, with
bindings and elements) and the Rete's records: **passed**.
- All 3,391 in-scope programs with a working-memory file: identical (35,829 matches).
- The fuzz suites again with another seed, 40 extra elements and 6 rounds: 2,100/2,100 identical.
- Random rules (relational tests, disjunctions, negations, conjunctive negations nested three
  deep, `@` tests, acceptable-preference tests, multi-attributes) on random working memories
  (tools/matchfuzz.py): 2,300/2,300 programs identical (about 11,600 rules, 22,000 matches).
- Phases 1 and 2 rechecked after the refactoring: 5,362/5,362 files parse identically; unit
  comparison passes.

Not covered yet: the state-level glue (`St.matches` reading goals, letters and links from the
agent's state; `St.reteOrder` ordering new matches by the Rete's records) belongs to the decision
cycle and is checked by phase 4's traces. The matcher computes all matches from scratch as the
specification does; making it incremental is phase 7 work.

Open issues: none new.

## 2026-12-09 — session 5, phase 4 (decision cycle)

Done:
- soar-core `agent` (Cycle.lean without RL, episodic memory, WMA, chunking and SVS):
  - `mod.rs`: the state `St`, instantiations, preference records, goals, `St::init`.
  - `wm.rs`: working memory and links, `retag`, promotion (`relevel`), support, `instantiate`.
  - `prefmem.rs`: preference memory (`addPref`, `assertPrefs`, `desired`), backtracing.
  - `goals.rs`: goal removal, the slots' synchronisation (`sync`), garbage collection, the GDS check.
  - `matchglue.rs`: `St.matches`, the Rete's order (`reteSync`, `reteCache`, `curMatches`,
    `pending`, `reteOrder`), `placeGoals`, letters and long-term-identifier bindings.
  - `results.rs`: result sets, justifications, `addGds`.
  - `wmphase.rs`: the working-memory phase, Soar's order of its changes (`pushOrder`),
    `candOrder`, `creationKey`, `soarRetag`.
  - `elab.rs`: the right-hand-side context, `deep-copy`, `newInst`, firing, assertion,
    retraction, the waterfall test, `elabCycle`.
  - `decide.rs`: substates and impasses, the decision procedure, consistency checks,
    `determine`, the phases and the cycle.
- soar-core `explore` (Explore.lean) and Lean-exact `qsort` and `mergeSort` in `lean` (the
  specification sorts with both; `qsort` is not stable and `mergeSort` with a strict order is not
  either, so ties come out in their exact orders).
- `soar-lite` CLI (crates/soar-cli/src/bin/soar-lite.rs): soar-lean's options and output
  (`-d`, `--settings`, `--hints`, `--input`, `--trace-file`, `--wm-file`, `--all-wm`, `--wm`,
  `--watch`, `--no-rete`, `--check-match`).
- tools/run_inscope.sh takes `SKIP=REGEX` to leave out sets by their options.

Acceptance check (PLAN.md phase 4): every in-scope program of the sets that run without semantic
memory, three ways (Soar 9.6.6, soar-lean, soar-lite; `SKIP=smem tools/run_inscope.sh`):
**1,695 / 1,695 identical traces and working memory** (docs/phase4-results.txt; fuzz 300/300,
fuzz2 100/100, justfuzz 300/300, idorder/idattr/dupwme and their B sets 800/800, rhsfuzz,
explore, test, real, parser, rhslib, settings, input, mapdiff). About 10 minutes on 4 cores.
- Scope correction: `chunk enabled` turns chunking on (soar-lean's `chunkConfig` also takes
  `alw…`, `o`, `onl`, `exc…`); tools/scope.py now matches these and
  `mapdiff/chunk/chunkcfg_enabled` is out of scope (3,390 in scope).

Open issues:
- PLAN.md named agentlib and bwbook traces for phase 4. bwbook/world is wholly out of scope (its
  set runs with RL), and `tests/agentlib/runs` is not in the release zip. John chose to pass
  phase 4 on the in-scope programs (2026-12-09); the check in PLAN.md is reworded. **Phase 4
  passed.**
- The sets run with `--smem` (smemfuzz, ltifuzz, batchfuzz, dbfile, …) wait for phase 5;
  `St.smemPass` stops with "not yet ported" if semantic memory is enabled.
- The matcher still computes all matches from scratch each elaboration cycle (as the
  specification does); speed is phase 7.

## Session 6 — 2026-12-09 — phase 5 (semantic memory)

- `crates/soar-core/src/smem.rs` ports SMem.lean: the store and `LTM_to_DB` writing, base-level
  activation (naive, stable and incremental updates, inhibition, frequency), cue-based queries
  with libstdc++'s heap order, math queries, prohibits, spreading activation (trajectories,
  fingerprints, `spSync`), and the command-line operations (`smem --add/--remove/--query/--clear`,
  `reopen`).
- `crates/soar-core/src/store.rs` ports Store.lean (file-backed stores, soar-lean's token format).
- `crates/soar-core/src/agent/smem.rs` ports Cycle.lean's semantic-memory section: Soar's
  augmentation order, LTI links, store/retrieve/query commands, architectural instantiations
  for the results, `smemPass` with `noteLti`, and `spSync` after each working-memory phase.
  `St.withDelta` discards the slot marks, `aNext` and `everLinked` changes made inside a state's
  processing; the port restores them the same way.
- soar-lite: `--smem-file`, `--db-dir`, load-time smem settings and commands, `smem --backup`,
  and the store written back at the end.
- tools/run_inscope.sh: `OPTS=REGEX` (only sets whose options match) and `KEEP=DIR`.

Acceptance check (PLAN.md phase 5): every in-scope program of the sets run with `--smem`, three
ways (`OPTS=smem tools/run_inscope.sh`): **1,695 / 1,695 identical traces, working memory and
semantic stores** (docs/phase5-results.txt: smemfuzz 300, smemfuzz2 200, smembl 200, ltifuzz
200, ltifuzzB 200, batchfuzz/batchfuzz2 150 each, batchfuzz4s 100, smemspread 84, dbfile 42,
realsmem 37, smemextra 14, mapdiff/smem 6, smemcli 4, kerneldefects 4, smem 3, lti 1). No
results were within tolerance only: every number was identical. About 6 minutes on 4 cores.
The non-smem sets were re-run after the change: still 1,695 / 1,695.

Open issues:
- `smem_pass` clones the agent state when a command changes (to compute `noteLti`'s pre-pass
  sync); fine for now, a target for phase 7 (speed).
- Phase 5 passed. Next: phase 6a (user commands).

## Session 7 — 2026-12-09 — phase 6a (user commands), in progress

John chose the full command set with every default alias (excluded-feature commands parse and
warn; C++-internal ones report unsupported).

Done so far (all compared with Soar 9.6.6 through SML):
- `print` of productions as Soar rebuilds them from the rete (condition order, grouping,
  parser gensyms, NCC reorder, RHS order, flags, doc strings); `print -f/-n/-D/-u/-T/-c/-j/-a/-r`.
- `source` output: `*`/`#` markers, duplicate notices, parse errors with file and line (and
  the load stops there), parser and connectivity warnings, the messages of the file's other
  commands, `smem --add/--remove/--query` messages worked out on a copy of the store that
  follows the file.
- `run` output: write output (identifiers named as Soar names them, `(cmd …)` inside write runs
  the command), halt/interrupt/goal-depth messages and the run result line, max-elaborations
  warnings, `@` markers for smem stores, RHS function error messages.
- `decide` (all sub-commands), `init-soar`, `smem` (settings with Soar's checks, summary and
  help screens, live add/remove/query/history/clear/init/stats/timers/backup), `print @`,
  `soar` (settings, summary, help), `output` (settings, agent-logs, log, command-to-file),
  `sp`, `gp`, `alias`, `help` (pages generated from Soar's cli_help.cpp by
  tools/gen/gen_help.py), `cd/pwd/dirs/pushd/popd/ls`.

Checks:
- tools/clicmp.py (scripted sessions tools/cli/s01–s15): **226 / 226 commands match**.
- `SRC=1 tools/prodcmp.py` (source, `print -f`, `print -f -i` on every in-scope program):
  **3,388 / 3,390**; the 2 are information the Lean parser drops (`$` shorthand, `state` on a
  lone negated condition).
- tools/runcmp.py . 3 (source + run on 99 programs; run with stdin from /dev/null): **93 / 99**.

Open issues (to classify with John):
- St.rank (soar-lean) omits the integers 0..100 Soar creates at startup, which flips reorder
  tie-breaks; only printing uses the corrected rank.
- dupwme sets: soar-lean (and the port, which matches it) fires more rules than Soar 9.6.6 when
  duplicate WMEs meet max-elaborations (dw000: 4,159 vs 3,900 firings in 7 decisions);
  decisions and working memory match. Phase 4's traces never compared firings.
- soar-lean names identifiers made by RHS dot paths with the variable's letter (`_r1` → I);
  Soar uses the attribute's letter. Printing uses Soar's letters (`St.name_letters`); the
  spec's letters still order identifier comparisons.
- `(accept)` at end of input: Soar's write prints nothing, soar-lean writes the prompt.
- RL templates (ChunkingTests_RL_Variablization): Soar fires template instances; RL is excluded.
- Not yet done: run -e/-p/-o, trace levels 2–5, load/save sub-commands, excluded-feature
  commands' messages, stats details.

### 2026-12-09 (later), phase 6a: trace levels 2–5

John decided: trace levels 2–3 must match Soar line for line; level 4–5 lines (`=>WM:`, `<=WM:`,
`+`/`-` preferences) are compared as sets within each run of them (clicmp/runcmp `setrun`).
Later he decided that smem retrieval order need not match as long as it is functionally the
same and checked: `IDNORM=1` blanks identifiers inside those sets.

Done: `trace` levels and Soar's level messages (agent/trace.rs); phase headers, firing and
retraction lines, the waterfall, consistency and GDS messages, `=>WM`/`<=WM` lines, preference
lines (smem results as `|Memory System Recall|`, `ALREADY SUPPORTED ON TOP LEVEL`, o-reject
clones Soar never adds), Soar's nil-goal retraction cycle (stats and trace only, including the
removals Soar makes in it), justification names (`justify1`, `justify3`, …: Soar's counter
moves twice per name), `smem --query`/`--remove` side effects on identifier names, `L` letters
for smem-made identifiers, `D` and the original's letter for deep-copy, goal-depth message
order. Fixed: `smem --set` applied activation-mode after spreading (spreading was lost).

Checks:
- tools/clicmp.py (s01–s16): **247 / 247**.
- `PRE='trace 3' tools/runcmp.py . 3 </dev/null`: **93 / 99** (the known findings below).
- `PRE='trace 5'`: 78 / 99; with `IDNORM=1`: **89 / 99**.
- `OPTS=smem tools/run_inscope.sh`: 1,695 / 1,695 (no regression).

Open findings:
- smem retrieval order: Soar orders a retrieval by SQLite symbol hash ids, assigned while
  walking a `std::map` keyed by `Symbol*` (memory-pool addresses). Names of retrieved and
  derived identifiers and the timetags of retrieved elements differ; John accepted this.
- dc3_smem_linkleak: Soar builds an intermediate justification at each level a result passes
  through (justify1 at level 2, justify3 at the top); soar-lean builds one.
- Still not done: run -e/-p/-o, trace flags (-p, -w, …) and summary screen, init-soar WM lines
  at trace ≥ 4, load/save, excluded-feature messages, stats details.

### 2026-12-09/10, phase 6a: remaining commands

Done since the trace-level entry:
- `run -e/-p/-o` (phase stepping, Soar's decision and output counting, per-step WM statistics);
  SML's `RunScheduledAgents` counts a decision-run one short when it starts past the stop phase.
- `trace` options, settings screen and firing detail (`-t`, `--fullwmes`); init-soar lists the
  new top state at trace ≥ 4; preference trace in Soar's order.
- load/save, `save agent`, `smem --export`, excluded-feature screens, stats options, debug and
  visualize.
- `wm watch` filters (all applicable filters must pass; `*` wildcard), `wm` help and errors.
- `production` sub-commands: summary, matches (`-t`/`-w`, partial-match counts via the rete
  `emerging` walk), firing-counts and memory-usage (libstdc++ `std::sort` emulated, since tie
  order follows it), excise (all type options), optimize-attribute (per-rule snapshot, so it
  only affects rules loaded later), break, watch (pwatch traces firings and retractions),
  find (`-l`/`-r`/`-s`/`-c`, Soar's greedy binding match over the reconstructed conditions).
  Options are first checked against the union table, as Soar does, so `--enable`/`--disable`
  are rejected and `production -x` prints the summary.
- `:interrupt` and `production break`: a new match prints Soar's match-time interrupt message
  and stops at the end of the phase. soar-lean marks this NOT MODELED; Rust adds it in the CLI.

New scripted sessions: s24–s32 (production break/matches/summary/interrupt runs), s33 (wm
watch), s34 (production find/watch/excise/optimize-attribute/option errors).

Soar 9.6.6 defects found (not reproduced):
- `wm watch` filters on identifiers keep a freed `Symbol*`; after init-soar Soar prints the
  filter with a reused symbol (`I1`) and garbage timetags in init-soar's `=>WM` lines.
- Retraction trace prints timetags of freed WMEs in some cases.
- `production find --rhs` searches the LHS; `-s` without `-l` searches nothing.
- `wm watch -R` lists filters incorrectly; `load library` with no arguments segfaults.
- `smem --export` order follows pointer order.

Known gaps: `optimize-attribute` inside a file uses the spec's prescan; a second sourced file's
multi-attributes are ignored; re-sourcing a rule of the same name keeps the old Net structure.

Checks (2026-12-10):
- tools/clicmp.py, all scripted sessions s01–s34: **646 / 646** commands match Soar 9.6.6.
- `tools/runcmp.py . 3 </dev/null`: **93 / 99**; `PRE='trace 3'`: **93 / 99**;
  `IDNORM=1 PRE='trace 5'`: **89 / 99**. Same programs as before, no regressions: dupwme
  (dw000/dw001/dwB000 firing counts; dw002/dwB002 at trace 5), testDollarSyntax (RHS dot-path
  identifier letters), accept (prompt), ChunkingTests_RL_Variablization (RL templates),
  dc3_smem_linkleak and status-removal-uaf at trace 5.
- `OPTS=smem tools/run_inscope.sh`: 1,695 / 1,695 (no regression).

Waiting on John: classification of the six runcmp mismatches, then phase 6a passes.

### 2026-12-10, phase 6a: classifying run-output mismatches with John

1. dupwme extra firings — **soar-lean bug, fixed in Rust** (John). `reteMatchOf` lets a `state`
   test take either the architecture's `(S ^type state)` or a rule-made copy, so one Rete token
   gives two instantiations with the same bindings and both fire (dw000: 4,159 firings vs Soar's
   3,900). Soar's `state` tests the identifier: one token, one firing. Rust now keeps one match
   per bindings for a token, the one using the architecture's element (`rete_cache`). The
   rete-off matcher (`--no-rete`/`check_match`) still follows the spec.
   After: runcmp 96/99 (trace 1 and 3), IDNORM trace 5 91/99; run_inscope 1,695/1,695.
   Remaining trace-5 dupwme diffs are Soar printing freed WMEs' timetags (`<=WM: 15`).
   Also fixed (Rust bug): `write` output, kernel warnings and smem `@` markers now print at
   trace 0, as Soar prints them unconditionally (session s35).
2. `$` / `$$` — **soar-lean bug, modelled in Rust** (John: "Model $$ fully"). In Soar 9.6.6 `$$ x`
   is a Rete test (`RELATIONAL_CONSTANT_MATCH_TEST`: the value is `x` and is not an
   identifier) and `$ x` is `{ x $$ x }`; soar-lean reads both as `x`. Rust adds
   `RelOp::ConstMatch` (parse, matching, Rete, printing `$ x` / `$$ x`). Effects: rules
   differing only by `$$` are no longer duplicates; `^v $ <x>` no longer matches identifiers;
   `{ $$ foo <x> }` keeps `<x>`. Not reproduced (Soar defects): `{ $$ <y> > 2 }` with `<y>` bound
   elsewhere is an internal error in Soar; a lone `$$ <z>` leaves the field untested and prints a
   made-up variable (Rust reads it as `$ <z>`); a `|...|` string later in a rule after `$` broke
   Soar's sp in one probe. parsecmp: 3,432/3,433 (testDollarSyntax differs by design).
   Also: `sp` rejects a rule name that lexes as an identifier (`m1`), as Soar does.
   Checks: clicmp s01–s36 674/674; runcmp 97/99 (trace 1, 3), IDNORM trace 5 92/99;
   run_inscope 1,695/1,695.
3. accept — **soar-lean bug, fixed in Rust** (John). Soar's `instantiate_rhs_value` does not
   call a function when an argument has no value, so `(write |read: | (accept) (crlf))` prints
   nothing at end of input; soar-lean prints the other arguments. Rust drops the write (its
   arguments are still evaluated). runcmp 98/99 (trace 1, 3), IDNORM trace 5 93/99;
   run_inscope 1,695/1,695; clicmp 674/674.
4. ChunkingTests_RL_Variablization — **out of scope (RL)** (John). Soar fires `:template`
   rules and adds the RL rules they make even with RL off; templates are RL, excluded.
5. Trace-5 timetags in dupwme dw002/dwB000/dwB002 and status-removal-uaf — **accepted**
   (John): Soar numbers a batch of new elements in an order of its own (already accepted for
   the set comparison), which shows when one element of a batch is removed later. runcmp now
   names a timetag by the element it was given to (`ttmap`). IDNORM trace 5: 97/99.
6. dc3_smem_linkleak — **soar-lean simplification, not ported** (John). Soar justifies a
   justification whose goal is still below the results' level again (bottom-up,
   `learn_rule_from_instance`), one per level; soar-lean makes only the top one. The extra one
   is a second support that adds nothing except in a rare case (a level-2 condition that is
   o-supported or architectural while the level-1 element backtraced through it changes).
   Only a trace-5 preference line differs.

**Phase 6a passed (2026-12-10).** Final checks: clicmp s01–s36 674/674; runcmp 98/99 at trace
1 and 3 (RL_Variablization, out of scope); IDNORM trace 5 97/99 (plus dc3_smem_linkleak);
run_inscope 1,695/1,695; parsecmp 3,432/3,433 (testDollarSyntax, by design).
Rust departures from soar-lean: one firing per Rete token; `$$` constant-match test; `write`
skipped when an argument has no value; `:interrupt`/production break; trace-0 writes.

### 2026-12-10, phase 6b: embedding interface

John chose the agent-world task: a small deterministic Python grid world written for the check
(an Eaters port may follow in phase 7).

Done:
- `soar_core::embed`: `Agent` (Rust API) over the command-driven agent and the state shared
  with the host (`Io`). Input follows `AgentSML`: buffered and made at the next input phase in
  the client's order, timetags given then, new identifiers named by the attribute's first
  letter (`S` → `I`, as `make_new_identifier` prohibits `S`), updates as remove + add, input
  structures cut off from the top state removed (and traced) at the input phase, the input's
  `=>WM`/`<=WM` lines traced in the input phase. Output: the output link read after each
  output phase; commands = identifiers just added on the output link, cleared after each apply
  phase (SML's automatic change tracking). Update event after every output phase.
  `execute_parts`: `run`'s trace goes to the print event, every other command's output is its
  result (as Soar's `ExecuteCommandLine`).
- crates/soar-py (pyo3, `_soarlite`) and python/soarlite/sml.py with SML's Python names
  (Kernel, Agent, Identifier, WMElement, event ids, callback signatures); tools/build_py.sh.
- tools/py: kernelsel.py (KERNEL=soar|rust), pycmp.py (compare transcripts, WM lines as sets via
  tools/tracenorm.py, now shared with runcmp), waterjug.py, gridworld/ (gridworld.py, eater.soar).
- Test: crates/soar-core/tests/embed.rs.

Checks: Water Jug (simple, look-ahead, hierarchy; chunking off, as it is out of scope), 5 seeds
each: 15/15 identical. Grid world, 10 seeds × sizes 7 and 10 × trace 1, 3, 5: 60/60 identical
(trace 5 with WM lines as sets). Phase 6a checks unchanged (clicmp 674/674, runcmp 98/99,
IDNORM trace 5 97/99, run_inscope 1,695/1,695).

**Phase 6b passed (2026-12-10).**

Not provided (noted in python/README.md): remote connections/threads, XML events, run events
other than the update event, production events, client input kept across init-soar.

### 2026-12-10, phase 6c: SML wire protocol and the Java debugger

Done:
- XML trace (`soar_core::xml`, the trace's XML parts beside its text): phases, firings and
  retractions with their matched elements, WM changes, preferences, decisions and states,
  `write` output, warnings, messages; flushed where Soar flushes it (after each output phase
  before its END line, at the end of a run, at init-soar). `soar-lite --xml FILE` writes it.
- `soar-sml` (crates/soar-sml): a kernel server clients reach over a socket as they reach
  `Kernel::CreateKernelInNewThread(port)`: framing, nested calls while waiting for an event's
  ack, agent/system/run/update/print/XML/output events, input (client identifiers and tags),
  the output link (TC order, adds and removes), cmdline (raw and structured results),
  init-soar events and `output_init`, stop-phase property event, get_run_state,
  get_all_output, last run result, the small kernel queries.
- Run scheduling as `RunScheduler`: interrupt-check every N steps, after-all-output-phases
  after each scheduler step (after the run's end for runs by phases, elaborations or outputs).
- CLI fixes the replays found: `step` (`run -d` with no count) runs one decision, run takes
  the long option names (`--self`, …), each run counts nil output cycles afresh (`run -o`),
  `print`/`preferences` take context variables (`<s> <o> <ss> <so> <sss> <sso> <ts> <to>`),
  `preferences --names/--timetags/--wmes` (and `-N` means names), a fresh agent's print column
  (18, so the first wide print wraps as Soar's does; sourcing leaves it), stats before the
  first run count the top state's elements, `print S99` says "There is no identifier S99.",
  `learn --off`/`chunk never` print Soar's messages.

Checks: xmlcmp (IDNORM, trace 5, 3 per set) 95/99 before the fixes, the rest accepted
(RL template, per-level justifications) or fixed; smlcmp w5 16/16, dbg 305/305, misc 16/16,
nonraw 8/8; the Java debugger against both servers with the same clicks gives pixel-identical
screenshots (tools/sml/dbgshot.sh); remote Python drivers through soar-sml
(tools/sml/remotecmp.py: the same driver against a Soar 9.6.6 kernel server and against
soar-sml) gridworld size 8, 60 steps, seeds 1–4 × trace 1/3/5: every completed run identical
(the loop reached its time limit in seed 4; remote runs are bound by the client's round trips).
Phase 6a checks unchanged: clicmp 674/674, runcmp 98/99, trace 3 98/99.

Open findings:
- Firing order after init-soar that follows a run of 2+ decisions differs from Soar 9.6.6
  (Soar's order after such an init-soar differs from its own fresh order; soar-lean rebuilds
  the Rete at init-soar). Decisions and working memory are the same. Asked John to classify.
- Structured (non-raw) results carry Soar's XML objects for print, print --stack, matches and
  soar stop-phase; other commands send their text as the message (production XML is not made).
- Earlier note: with 100 decisions instead of the 3-per-set sample, IDNORM trace 5 runcmp shows
  6 mismatches in 'real$|rhslib' (blocks-world look-ahead and operator subgoaling, eight puzzle,
  water jug, rhslib review/strings); the XML trace mismatches the same ones. To classify.

#### Full trace-3 sweep (every in-scope program with a decision count, not 3 per set)

`PRE='trace 3' tools/runcmp.py SETS 100000` in three shards: 3,103 / 3,194 at first. Rust bugs
found and fixed:
- `wait-snc`: Soar prints the waiting top state's decision line (`2: ==>S: S1 `,
  `print_lowest_slot_in_context_stack`); soar-lean logs nothing there (trace only; the decision
  log for the Lean comparison is unchanged).
- `(write (cmd print …))`: Soar runs the command during the firing, before working memory
  changes; Rust ran it when the trace was printed. A `print` inside `cmd` now sees the state
  as it was at the firing (a snapshot, `St.cmd_snaps`); identifiers are passed by their names.
- `print` shows an identifier's long-term link (`F2 (@2)`), as Soar's
  `neatly_print_wme_augmentation_of_id` does.
- smem settings set from a file: the CLI re-derived the store's settings in an order where
  `spreading on` came before the spreading parameters (which then cannot change) and wrote
  reals as `1e-2`, which the settings reader does not take; spreading ran with the defaults.
  (soar-lean's own loader was right; only the CLI path was wrong.)

Diagnosis aid: `FIRESET=1` (tracenorm) compares each elaboration's firings and retractions as a
set. With it, what remains besides the known cases is firing/retraction order within an
elaboration (dupwme, smemfuzz2, eight puzzle, blocks world look-ahead).

John (2026-12-10): the firing/retraction order within an elaboration and the firing order after
init-soar are **to match Soar, in phase 7** with an efficient Rete replicating Soar's (Soar keeps
its Rete across init-soar; within-elaboration order follows the order working-memory changes
reach the Rete). PLAN.md phase 7 check updated.

Still to classify with John:
- (decided) RHS messages: John chose to print them like Soar. Rust now prints, at firing time,
  the messages of Soar 9.6.6's right-hand-side functions (rhs_functions_math.cpp,
  rhs_functions.cpp: wrong argument types, division by zero, bad `int`/`float` strings,
  `compute-dice-probability` predicates, `capitalize-symbol`/`trim`, …) and runs `(log N …)` and
  `(trace N …)` actions (agent-log channels, trace settings, their channel errors) and the
  arguments of `count`/`wait`. soar-lean evaluates none of this (`St.out` is unchanged, so the
  Lean comparison is not affected). Probe (/tmp/probe kind, tools: runcmp rhslib) matches Soar;
  `select-point-closest-to-vector`'s per-point messages are left out, since the 9.6.6 release
  printed none of them in probes although its source has them. rhslib 9/9 at trace 3.
- Parser differences seen while probing (not in the in-scope tests, to look at later): Soar's
  `source` rejects a production named like an identifier (`t1`) and a value function used as a
  stand-alone action (`(+ 1 2)`); soar-lean and Rust accept both.
- testNegQuery: in a long-lived kernel Soar names an operator O4 where a fresh kernel names it
  O7 (smem retrieval order, accepted category); matches when run alone.
- BW OperatorSubgoaling: one REMOVING line's timetag (146 vs 143); BW LookAhead: justification
  numbers (per-level justifications, accepted).

Checks after these changes (2026-12-10): clicmp 674/674; runcmp . 3 98/99 (trace 1 and 3);
IDNORM trace 5 97/99; xmlcmp 97/99; smlcmp w5 16/16, dbg 305/305, misc 16/16, nonraw 8/8;
run_inscope 1,695/1,695 (no smem) and 1,695/1,695 (smem); full trace-3 sweep 3,112/3,194
before the RHS-message change (remaining: firing/retraction order, which John moved to phase 7;
RL template; testNegQuery in a long-lived kernel; per-level justification numbers; one
retraction timetag in blocks-world operator subgoaling).

**Phase 6c passed (2026-12-10).** Next: phase 7 (an efficient Rete replicating Soar's C implementation, benchmarks, release).

## 2026-12-10 — Phase 7, M1 (new kernel: symbols, WM arena, Rete)

John chose to rewrite the kernel Soar-style (docs/kernel-design.md). M1 adds
`soar_core::kernel` (`fx`, `list`, `sym`, `wmem`, `rete`): interned `u32` symbols, a WME arena,
and the Rete from rete.cpp over arenas and index lists with Soar's insertion points (alpha
memories in table order, per-(alpha memory, id) right-memory buckets and per-(node, referent)
token buckets with head insertion, left/right unlinking, MP/CN/CN-partner nodes).

Check (`unit-dump kmatch`, `KERNEL=1` for matchcmp/matchfuzz): the new Rete against the Rete
model (`crate::rete`, itself checked against Lean) — same live and removed matches with the same
step numbers, same node, alpha-memory and token counts after every step.
`KERNEL=1 tools/matchcmp.py` 3,390/3,390 (also `--seed 7 --rounds 6 --extra 30`);
`KERNEL=1 tools/matchfuzz.py 500 S` for S = 1, 2, 3: 500/500 each. **M1 passed.** Next: M2.

## 2026-12-10 — Phase 7, M2 (new kernel: decision cycle)

`soar_core::kernel` gains `core`, `wm`, `ms`, `inst`, `hooks`, `decide`, `consistency`, `cycle`
and `ebc`: ports of Soar's decide.cpp, consistency.cpp, instantiation.cpp, preference/slot/working
memory code, run loop and io link, the p-node match-set-change code from rete.cpp, and
justifications (EBC with learning off: backtrace, grounds, negations, goal tests, `justify{N}`,
duplicate excise). Also from Soar: `reorder_action_list` (RHS actions run in Soar's order, which
sets new identifiers' levels and so their garbage collection), `deep-copy` (rhs_functions.cpp and
`add_deep_copy_prefs_to_inst`), identifier ordering tests by name letter then number, and the
`(interrupt)` command. In spec-compatible mode identifiers keep the specification's numbers
(states take eight in a row; a firing's deep-copy copies are numbered first, breadth first).
`soar-lite` runs the new kernel with `SOAR_KERNEL=new` (`KTRACE=1` prints firings/retractions).

Check: `run_inscope.sh` with `SOAR_RUST` (records `NAME.rargs`), then `tools/kcmp.py`: all 1,695
in-scope programs without semantic memory give the same decision trace and working memory as
soar-lean (about 4 s on 4 cores for all of them; the spec port takes about 10 min). M1 re-check
`KERNEL=1 tools/matchcmp.py` 3,390/3,390. **M2 passed.** Next: M3 (semantic memory on the kernel).

## 2026-12-10 — Phase 7, M3 (new kernel: semantic memory)

`kernel::smem` ports Soar's `respond_to_cmd` (commands found from the command identifier's
elements, new-cue test by timetag and count per store-only pass, `clear_result`), the two
architectural instantiations of a result (status elements kept for `clear_result`, retrieved
structure), `install_memory`, `process_query`, `STM_to_LTM` and `link-stm-to-ltm` over the
existing store and query engine (`crate::smem`, which models Soar's SQL queries). Spreading
uses the engine's `sp_sync` after each pass, as soar-lean does. `spec_compat` (set by the
`soar-lite` file runner) adds a memory's elements in the store's insertion order as soar-lean
does; otherwise Soar's `web_expand` row order. kcmp now clears the stores before the pre-run.

Check: `OPTS=smem run_inscope.sh` with `SOAR_RUST` (records), then `tools/kcmp.py` on those
sets: 1,577/1,695 exact and 1,695/1,695 with `NORM=1`. The 118 differ only in identifier
numbers that come from the order rules fire within an elaboration after a retrieval (the
smem-order category John accepted on 2026-12-09: functionally the same). The 1,695
non-smem programs still match exactly (kcmp on all sets: 3,272/3,390). **M3 passed.**
Next: M4 (CLI, SML, embedding on the new kernel).

## 2026-12-10 (phase 7 M4 finish + families benchmark)
- M4: run sweeps on the kernel default/trace 3/IDNORM trace 5 all 98/99 (RL program only); clicmp 674/674; kcmp 3272/3390 exact, 3390 NORM.
- Memory: freed retracted justifications' Rete nodes, alpha memories (refcounted), rules; Python DestroyAgent frees agents; print XML not kept outside SML.
- Families benchmark (John's request): 68 variants x original/world-lean, run2.py seeds 1-3, chunk never. 117/126 same behaviour (rest RL, one within-elaboration retraction order case in mac-look-ahead world-lean). Kernel time Rust/Soar geo-mean 1.35. Report docs/bench-families-2026-12-10.md, raw tools/bench/results-families-2026-12-10.jsonl.
- Open: identifier/symbol GC (long runs grow), malloc-heavy hot paths, slow CLI load path (M6); within-elaboration order (M5).

## 2026-12-10 (phase 7 M5: firing and retraction order)
Found with an instrumented Soar 9.6.6 build (alpha-memory visit order, right relink/unlink
events, retractions with the element that caused them) on mac-look-ahead world-lean seed 2:
1. The CLI built each rule's Rete in the spec's condition order. Now `Agent::soar_net_order`
   uses Soar's reorderer with Soar's symbol ranks, reorders the inside of each conjunctive
   negation as `reorder_condition_list` does, and turns `(state <s> ...)` inside one into a
   goal test (soar-lean kept a `^type state` condition). Also per-rule multi-attributes
   (`production optimize-attribute` applies to rules loaded after it) and the LTI cost path.
2. Alpha memories keyed on a constant identifier (Soar's 8 tables): justifications no longer
   share (and reorder) the general memories.
3. Operator selection knowledge (Soar 9.6.6 `chunk add-osk` is on by default): slots keep
   OSK prefs in `run_preference_semantics`, instantiations copy them (`copy_OSK`, proposal
   OSK), justifications backtrace through them, so they retract when that knowledge goes.
mac-look-ahead seed 2 now fires 1,883,657 rules like Soar (was +2); its trace-3 tail matches.
Checks: clicmp 674/674; kcmp 3272 exact / 3390 NORM; runcmp trace 3, IDNORM trace 5, and
init-soar + rerun at trace 3: 98/99 each (RL program only). Commit 01d46eb.
Debug env (Rust and /tmp/soarsrc Soar build): KMSC=DC, DBGTT=tt, DBGAM, KORD=prod.
- Full trace-3 sweep (`PRE='trace 3' tools/runcmp.py . 100000`): 3,190/3,194, then two fixed:
  the kernel now prints RHS function error messages (`soar_fn_msg`, rhslib review), and
  module-WME protection is off as in the 9.6.6 release binary (checked through SML: a rule's
  `^epmem`/`^smem`/`^reward-link` preference replaces the architectural element on the top
  state and on substates; the 2b8dae987 source and soar-lean protect them, so spec_compat
  keeps the protection). This closes the old BW OperatorSubgoaling timetag (146 vs 143).
  Left: RL template (out of scope) and testNegQuery in a long-lived kernel (accepted).
- Families rerun (tools/bench/results-families-2026-12-10-m5.jsonl): 118/126 same; the 8
  differences are all RL variants (blocks-world-rl/-hrl, water-jug-rl, left-right). Kernel
  time Rust/Soar geo-mean 1.39 (run alongside the sweep, so timings are noisy).

## 2026-12-10 (M5 continued: release agents, init-soar sweep)
- Full init-soar sweep (PRE='trace 3' CMDS='init-soar;run 50'): 3,191/3,194. Diffs: RL_Variablization (RL), testNegQuery (accepted smem order), smemcli/remove2 (Soar prints "1 identifiers still exist. Forcing deletion." on init-soar: Soar id refcount leak; model with id refcounts in M6).
- New tools/bench/agentscmp.py + release-agents.txt: 36 agents in the 9.6.6 release Agents/ folder, trace 3 at 5000 DCs vs release CLI. All in-scope agents same; differences only in RL (BW-Op-Subgoal-RL, rl-unit) and epmem agents (count-epmem, epmem-tutorial, kb). CLI-path kernel time 2-3x Soar (M6).
- parse_file made linear (BW-RL 5,131 rules: load 28 s -> 13 s; still M6 work). parsecmp 3432/3433 (the $$ const-match difference John classified), clicmp 674/674, kcmp 3272/3390 exact (unchanged).

## 2026-12-10 (M6 tuning, part 1)
- CLI run path: output-link check walks the output-link closure (was all of WM per output phase); no RNG reseed per RHS call; alloc-free link walks; justification conditions moved not cloned; mimalloc v2 (no THP). water-jug-look-ahead 5000 DCs kernel ~0.42 s vs Soar ~0.37-0.47 s.
- Loading: linear duplicate checks (parse_file, source), compiled condition reorder (KORDCHK=1 checks against order_ref), parse cache per load, kprod via Rete name index (KPRODCHK=1). BW-RL 5,131 rules: 28 s -> 0.98 s (Soar ~0.25 s). print -f/-i + run 20 identical to the previous binary on 5,341 programs.
- SML regressions from M4 found by smlcmp (never rerun in M4): XML trace flush before after-all-output-phases (kernel Ev::XFlush), preferences --names, stats msec columns fixed 3 decimals. smlcmp 16/305/16/8 all match again; xmlcmp IDNORM sample 98/99.
- XML trace not built without a listener (XmlTrace.off).
- kernel::idgc frees unreferenced identifiers (KIDGC=0 off, KIDGC=stress every input phase). water-jug-look-ahead peak 41 -> 21 MB (Soar 17). Stress sweeps: trace 3 3,391/3,394, init-soar 3,390/3,394 (known three).
- Open: load still ~4x Soar on huge rule sets (spec AST with String variables, three passes); remove2 leak message needs Soar-style refcounts.

### 2026-12-10 — Phase 7 M6: symbol freeing (commit 447c305)
- mac-look-ahead world-lean outlier (164k DCs, 2.6x Soar time, 2.9x memory) came from the symbol table growing without bound: freed identifier entries never reused, justification names interned forever, make-constant-symbol strings never freed, and the RHS `made` list growing (quadratic).
- Fix: GC (kernel::idgc) now also frees unreferenced constants above `SymTab::base`; freed handles are reused; justifications get no interned name (`str_constant_in_use` checks `prod_ix`); kernel clears `RState.made` per call.
- 43,413 DCs: 36.7 s / 85 MB -> 24.1 s / 67 MB (Soar 31.9 s / 50 MB). Families rerun: mac-look-ahead world-lean 113 s / 74.5 MB vs Soar 128 s / 54.5 MB; geo-mean kernel time original 0.76, world-lean 0.90; 118/126 same (RL only).
- Checks at baseline: clicmp 674/674, kcmp 3272 (NORM 3390/3390), parsecmp 3432/3433, smlcmp all, pycmp SAME, xmlcmp 98/99, runcmp trace 3 98/99; KIDGC=stress sweeps trace 3 3192/3194, init-soar 3191/3194.
- Open: world-lean Python process baseline ~49 MB vs Soar ~26 MB and load CPU 2.5x; remove2 leak message; huge-ruleset load ~4x Soar.
- Load memory (follow-up commit): kernel `Prod` no longer keeps `src`/`conds` copies (CLI looks rules up in `pm`), parse cache keyed by String, per-rule multi-attribute lists shared (`St.pmulti` values are Arc), built rules moved into `pm`. water-jug world-lean Python process 48 -> 39 MB (Soar 27), CLI load 33 -> 24 MB. pfcmp (print -f, print -f -i, run 20) vs previous binary on 5,560 programs (+ all family variants): 0 differ. Regression set at baseline. Load time still ~2x Soar: parse runs in loader, session::build and the source-output pass; a single-pass loader is the next step.
- Load time (next commit): loader hands its parsed rules to `session::build_with` (no second parse), config scanners skip lines whose first word cannot match, `symbol_order` dedups as it goes (Fx set), debug env switches read once. CLI load of water-jug world-lean 87 -> 76 ms; Python `source` ~85 -> ~70 ms vs Soar ~18 ms. Remaining cost is spread thin (parse ~25%, ordering ~20%, Rete build ~20%, config scans, source output); a 4x gain needs one tokenization shared by all passes.
- init-soar leak message (next commit): Soar's `smem --remove` takes an instance of each `@` value (`get_current_iSTI_for_LTI`) and never releases it, so `init-soar` prints "N identifiers still exist.  Forcing deletion." (found with instrumented Soar: leaked L5 = @p in smemcli/remove2). Kernel keeps `smem_leaked` (LTIs), `remove_leaks` also counts the `L` identifiers made (install instances unless a leaked one exists, value instances). init-soar sweep on smem sets 62/63 (testNegQuery only), clicmp 674/674. Not modelled: a later retrieval of a leaked LTI reuses the leaked identifier's name in Soar (no test does this).

### 2026-12-10 (night) — M6: load path round 2, Windows debugger release
- Load path (957bd3a, 2c44672, 627dc14, then the tokenizer and parser commits): Fx maps in condition ordering, retest classes built once per rule, rete conditions and condition ordering take their input (no AST copies), Rete build borrows variable names, conditions move into the Rete's form, parse cache entries move out on the second parse and are keyed by the block's characters, operator tokens are static, the tokenizer hands out borrowed token texts (symbol order builds no token strings), the parser takes tokens instead of copying them, brace_scan copies runs (unit test vs the old scan). Instructions per CLI load of water-jug world-lean (879 rules) 704M -> 492M; CLI load ~87 -> ~50 ms; Python `source` 70 -> 46 ms (Soar 15.5 ms). LOADPROF=1 prints phase times (load ~18 ms, build 6, multi 2, kadd 17, output 7).
- Checks: /tmp/pfcmp2-style print -f / print -f -i / run 20 on 5,560 programs (in-scope, release Agents, all family variants) identical to the previous binary after each step; parsecmp 3432/3433; clicmp 674/674; kcmp 3272 (NORM 3390); smlcmp 16/305/16/8; pycmp gridworld and waterjug SAME; xmlcmp IDNORM 98/99; runcmp trace 3 98/99; KIDGC=stress sweeps trace 3 and init-soar both 3,192/3,194 (RL_Variablization, testNegQuery).
- Windows release (fa509ec): tools/release/build-win.sh cross-builds soar-sml.exe and soar-lite.exe (x86_64-pc-windows-gnu, mingw-w64) and zips them with SoarLiteDebugger.bat (Soar's setup.bat, soar-sml on port 12121 with agent soar1, then the 9.6.6 Java Debugger with -remote) and README.txt. Windows paths in source/pushd/cd (drive letters, backslashes; cfg(windows) only). soar-lite with no arguments, --cli or -s FILE is an interactive prompt. Not run on Windows here (wine crashes in the container); CRLF sources checked on Linux (same output).
- Open: load still ~3x Soar; the rest is spread over the String-based AST (parse ~30%, ordering ~20%, Rete build ~7%, symbol order ~7%, source output ~10%). Next: share one tokenization between the passes, then a symbol-interned AST.

### 2026-12-10 (evening) — Phase 7 M6 end: run-time gap, loader round 3, release 0.0.1. PHASE 7 PASSED
- John chose the order: close the run-time gap on the release agents, then loader round 3, then docs, Linux build and the v0.0.1 tag.
- Stats header (John): `stats` prints "Soar-Lite (Rust) 0.0.1 on HOST at <ctime> UTC", the `soar` summary banner and help header use Soar-Lite's version; comparers skip these lines. SML protocol version stays 9.6.50. John ran the Windows zip with the Java Debugger: works.
- Run path (279b23e): tokens and right-memory entries in fixed 2^14-bucket tables like Soar's left_ht/right_ht (was a hash map keyed by (node, referent)); equality join tests inline; branch-free WME field access; list links and node/alpha-memory tables indexed without bounds checks (debug_assert in debug builds); fewer copies when instantiations are made and freed. fifteen-puzzle 5000 DCs: 6.65G -> 4.86G instructions, kernel 0.54 -> 0.45 s (Soar ~0.44-0.50).
- aab41f0: walk_and_update_levels visits each identifier once (the stack walk re-walked identifiers pushed twice; levels do not depend on the order). arithmetic 0.070 -> 0.061 s (Soar 0.054).
- Release agents (36, 5000 DCs): kernel time geo-mean 1.29x -> 1.11x Soar (fifteen-puzzle 0.97x, water-jug-look-ahead 0.84x, towers-of-hanoi-recursive 1.12x, short runs up to 1.35x).
- Loader round 3 (cac3327): configuration scans share one index of command lines; 486M -> 464M instructions (CLI load ~46 ms vs Soar ~16 ms). The rest is structural: rule ASTs with String symbols are cloned for the Rete order and for the source-output pass. Next step, if wanted: a symbol-interned rule AST.
- Release (c4ab5fa): tools/release/build-linux.sh (soar-lite, soar-sml, Python module, soar-lite-debugger.sh; glibc 2.34+), tested here: CLI, Python import, debugger connects under Xvfb. Windows zip rebuilt. Both in project files soar-lite/release/. README rewritten (install, command line, debugger, Python, scope, speed, checks).
- Checks on the release build: parsecmp 3432/3433; clicmp 674/674; kcmp 3272 (normal and KIDGC=stress); pfcmp2 0/5,560 differ; smlcmp 16/305/16/8; pycmp gridworld and waterjug SAME; xmlcmp IDNORM 98/99; runcmp trace 3 98/99; KIDGC=stress sweeps trace 3 and init-soar both 3,192/3,194 (RL_Variablization, testNegQuery).
- Phase 7 passed; tag v0.0.1.

### 2026-12-10 (night) — release 0.0.1 with PGO; Soar-Rust plan
- Families rerun on the 0.0.1 build: kernel 0.67x Soar (original), 0.78x (world-lean). SML split (tools/bench/smlov.py): Rust/Soar 0.72 on the command line, so SML is not why families beat the release agents; decisions per second: release agents ~14,500 (Soar) / 14,300 (Rust), families CLI 7,300 / 9,200.
- PGO in the release scripts (0fdaf6c); release archives rebuilt with PGO (Linux tested: clicmp, kcmp, smlcmp dbg, Python, debugger under Xvfb). Tag v0.0.1 must be made on GitHub by John (tag pushes refused here).
- John agreed the Soar-Rust plan (PLAN.md section): one codebase with Cargo features; RL, WMA, episodic memory, evaluation, chunking, evaluation, SVS. The Lean spec covers all of them (my earlier note that it excluded them was wrong). Next: phase 8 (product split), then RL.

### 2026-12-11 — Phase 9: reinforcement learning (Soar-Rust)
- Ported from Soar 9.6.6 (reinforcement_learning.cpp, exploration.cpp, decide.cpp hooks) into the kernel behind the `rl` feature: kernel/rl.rs (parameters, statistics, per-goal data, eligibility traces, Q-learning/SARSA, on/off-policy GQ(lambda), delta-bar-delta and the other decay modes, hierarchical RL with gaps, apoptosis threshold, update log, the RL trace), kernel/rltmpl.rs (`:template` rules: the new rule is built from the instantiation as `rl_build_template_instantiation` does, ordered like a sourced rule, duplicates dropped as with `ignore_rhs`), the selection functions' rho updates for off-policy GQ, rl updates at every exit of `run_preference_semantics`, at goal removal and at halt; cli/rlcmd.rs (`rl` summary, -g, -s, -S, -t); `print --rl` and rule printing with RL values; template firings in the trace.
- Template speed: a template firing whose match is the same as an earlier one (template, conditions with identifiers by first place and variable class) is a known duplicate and is dropped before the rule is built (cache cleared when any rule is excised). blocks-world-rl CLI: 0.39 s -> 0.14 s kernel time (Soar 0.156 s).
- Fixes that also change Soar-Lite (all now as Soar 9.6.6): the kernel prints "Error: RHS of action ... makes a preference for X (not an identifier)" (with Soar's ten-space prefix and no newline before it); `warnings --off` and `excise` inside a sourced file; `output -e/-d` aliases.
- Checks (Soar-Rust build): tools/runcmp.py with RL=1 (rl --set learning on, epsilon-greedy 0.3, srand 42, then print --rl) on every RL program in the spec tests: 151/151 vs Soar 9.6.6. tools/rlleancmp.py vs soar-lean (Soar's choices replayed from hints, run N -d + run 2 -p): RL counts and values 151/151 (six printed decimals). RL release agents (BW-Op-Subgoal-RL, BW-RL, left-right, rl-unit, water-jug-rl) same as Soar; RL family runs (blocks-world-hrl, blocks-world-rl, left-right, water-jug-rl, original and world-lean) 8/8 same; kernel time 0.73-1.50x Soar (blocks-world-hrl original 1.50x, the rest <= 1.01x except tiny runs).
- Soar-Lite (features off) standing checks: clicmp 674/674, kcmp 3272 (of 3390, as before), parsecmp 3432/3433, smlcmp 16/305/16/8, pycmp gridworld and waterjug SAME, xmlcmp IDNORM 98/99, runcmp trace 3 98/99.
- Soar-Lite stress sweeps (KIDGC=stress): trace 3 3,192/3,194 and init-soar 3,192/3,194 (RL_Variablization, testNegQuery). pfcmp2 vs the 0.0.1 binary: 56/5,560 differ, all now as Soar 9.6.6 prints them (checked on fifteen-puzzle with Soar's CLI): `output warnings off` in the default rules now hides the "not connected to any goal" warnings and `output warnings on/off` prints "warnings is now on/off"; "N productions excised" after an excise in a sourced file; the RHS "not an identifier" error.
- PHASE 9 PASSED. Next: phase 10, working-memory activation (FEAT=wma runcmp with CMDS='print -i (* ^* *)' shows activations: 0/429 before the port).
- Noted, not RL: BW-RL (5,131 rules) peak memory 195 MB vs Soar 20 MB in both builds (load path); a tuning item.

### 2026-12-11 — Phase 10: working-memory activation (Soar-Rust), paused for John
- Ported Soar 9.6.6 working_memory_activation.cpp into the kernel behind the `wma` feature: kernel/wma.rs (decay elements with reference histories, petrov approximation, base-level decay, forgetting (naive, bsearch, approx) with Soar's priority queue, o-set support for i-supported WMEs, slot value references, `trace --wma`, activation suffixes in print and the trace, spreading's WMA sources for smem), kept in side tables so Soar-Lite's WME/preference records do not grow; cli/wmacmd.rs (`wm activation` / `wma`: summary, -g, -s with Soar's protection while on, -S, -t, -h); `soar` summary lists WMA/RL as enabled.
- Fixes found on the way (Soar-Lite too): `soar wait-snc --on/-e/--off/-d` and the old set-stop-phase options parse as Soar's SoarCommand does; `sp "..."`/`gp "..."` (quoted rule bodies) load as Soar's tokenizer reads them.
- Bug found: deallocate_instantiation freed condition preferences without dropping their o-sets, so a reused preference handle inherited a stale o-set (WMEs kept alive too long).
- Checks (Soar-Rust build): runcmp FEAT=wma PRE='trace 3' 428/429 vs Soar 9.6.6 (the one: two `WMA @2: activate` trace lines in another order: Soar orders the touched set by pointer, Rust by timetag). With CMDS='print -i (* ^* *)' (prints activations) 387/429: the 42 others differ only in the timetags of WMEs from smem retrievals (smemspread 33, smemwma 6, realwma/realsmem 3): the same retrieval order difference happens with WMA off (d059 checked), decisions and firings are identical at trace 3. Soar numbers smem symbols in an order Rust does not reproduce yet (DBGHASH-instrumented Soar: `smem --add` hashes attributes in a different order than written). RL rerun 151/151.
- Soar-Lite standing checks: clicmp 674/674, kcmp 3272/3390 (as before), parsecmp 3432/3433, runcmp trace 3 98/99, xmlcmp IDNORM 98/99, smlcmp 16/305/16/8; pfcmp2 vs 0.0.1: 57/5,560 differ (the 56 from phase 9 plus testSimpleActivation, which now loads its quoted rules).
- Open for John: classify (1) smem retrieval WME order (accepted category "functionally equivalent" or make exact), (2) `trace --wma` activate-line order (pointer order). Not done yet: WMA speed check. John asked to pause after this commit.
- John 2026-12-10 9:20 PM: smem retrieval order does not have to match exactly; 9:21 PM: the activate-line order difference is acceptable. PHASE 10 PASSED. Paused at John's request. On resume: WMA speed check, then phase 11 (episodic memory).
- WMA speed (2026-12-11, tools/bench/agentscmp.py with new PRE= option, release agents 5000 DCs, Soar-Rust build): trace 3 identical to Soar on all 33 non-epmem agents with WMA off, with `wma --set activation on`, and with forgetting on too. Kernel time geo-mean (agents with >5 ms in Soar): WMA off 1.17x, WMA on 0.69x, WMA + forgetting 0.67x Soar.

### 2026-12-11 — Phase 11: episodic memory (Soar-Rust)
- Ported Soar 9.6.6 episodic_memory.cpp behind the `epmem` feature. crate::epmem: the store (nodes, constant and identifier edges with their intervals, the symbol hash with `operator*` as string 1), the cue-based interval walk with Soar's scoring, balance with WMA, graph match (dfs/mcv/undefined orders), prohibit/before/after, and the file format of a file database. kernel/epmem.rs: the encoding hooks in the Rete's add/remove (ref sets, id pools for re-used nodes), episode recording (trigger dc/output/none, force, exclusions), `^present-id` on every state, the `^epmem` link's commands (retrieve, next, previous, query, neg-query, prohibit, before, after), reconstruction through architectural instantiations, epmem_reset/reinit at goal removal and init-soar, phase output/selection. cli/epmemcmd.rs: `epmem` summary, -g, -s (with Soar's protection rules), -e/-d, -i, -c, -S, -t, -p; `(cmd epmem ...)` on a rule's RHS acts during the firing as in Soar; `trace --epmem` (Soar sends the "New episodic memory"/"Considering episode" lines as XML warnings only, NEW KING is printed).
- File database: written when the agent ends (and at epmem --close / init-soar), read back with `append on`, reopened as soar-lean's `EpDB.reopen` does (intervals closed at the last episode, pools rebuilt). The file is Soar-Rust's own token format, not Soar's SQLite.
- Kernel fixes that also change Soar-Lite (both now as Soar 9.6.6): the "WARNING: Operator elaborations mixed with operator applications" message (rete support calculation and justifications); `timers --off` inside a sourced file prints "Timers are now disabled.".
- Checks (Soar-Rust build): runcmp FEAT=epmem,wma,smem-db-file PRE='trace 3': epfuzz 300/300, epfuzz2 300/300, the other 819 (epsettings, epwma, realep, epltichange, epsem, batchfuzz3/4e, mapdiff, ...) 818 (the accepted realwma activate-line order). New tools/epdbcmp.py (tests/dbfile programs with NAME.pre.soar, two agents sharing the file): 25/25 at trace 3. With CMDS='print -i (* ^* *)' and epmem stats: every difference left has the same WME contents (ids renamed or timetags in another order: Soar orders epmem_wme_adds and the cue literals by memory address); John 2026-12-10 10:14 PM: retrieval order need not match when it has no functional effect. Release agents count-epmem, epmem-tutorial, kb identical at trace 3 (faster than Soar). GC stress (KIDGC=stress) on the epmem sets: same, except one realep program that differs only when run after the others in the shared Soar kernel (matches alone).
- Reruns: RL 151/151, WMA trace 3 428/429. Soar-Lite: clicmp 674/674, kcmp 3272/3390, parsecmp 3432/3433, runcmp trace 3 98/99, xmlcmp 98/99, smlcmp 16/305/16/8; pfcmp2 vs 0.0.1 59/5,560 (phase 10's 57 plus testCountEpMem and count-epmem: the timers message).
- PHASE 11 PASSED. Next is phase 12: PAUSE for John's evaluation before chunking.

### 2026-12-11 — Phase 13: explanation-based chunking (Soar-Rust)
- Ported Soar 9.6.6's EBC (explanation_based_chunking/*.cpp) behind the `chunking` feature: kernel/chunk.rs (identities and identity sets, backtracing through results with OSK, grounds/locals/negations, transitive constraints, variablization by identity with Soar's literalization rules for RHS functions, condition merging, NCCs at any depth, rule reordering and validation with Soar's messages, LHS/RHS repair (superstate links and paths to the goal), duplicate detection and refraction against the chunk's own instantiation, max-chunks/max-dupes, bottom-up chunking, rule naming with naming depth, justifications in their built order, `link-stm-to-ltm` for add-ltm-links); cli/chunkcmd.rs (`chunk` summary, settings with Soar's unique-prefix matching, stats, singleton); `trace --learning`, `trace --chunks`; `print --chunks`, `print --justifications` (the live justifications, newest first) and chunk printing as Soar's Rete rebuilds it (gensym names, goal tests per variable, negation-local names, the equality test's place).
- Found and fixed on the way (Soar-Lite too, all now as Soar 9.6.6): the release binary makes SVS's symbols at agent creation (svs, spatial-scene, child, id), which changes print and reorder ranks (`^id` conditions print where Soar prints them); `smem --add` prints one `@` per identifier stored; `stats` counts chunks.
- Speed: backtracing kept locals/grounds as vectors with head insertion (quadratic): count-in-substate (75,000-step chain) 93 s -> 1.8 s (Soar 0.9 s).
- Bug found: the chunk trace flags shared bits with the WMA and epmem traces (trace 3 turned on `trace --wma` output); moved.
- Checks (Soar-Rust build): runcmp FEAT=chunk PRE='trace 3' 151/152; with CMDS='print --chunks -f;print --justifications;stats' 150/152. The two: rest_repair_unrooted (Soar's Output_Manager prefix is process-wide; an earlier program in the same Soar process cleared it, so one error line is indented differently; the program alone matches) and ChunkingDemoTests_Demo_ToH_Recursive (several `<>` tests in one field print in another order; same tests, same matches). Reruns: RL 151/151, WMA 428/429, epmem 1,418/1,419 and epdbcmp 25/25 (the accepted realwma line).
- Soar-Lite standing checks: full trace-3 sweep 3,192/3,194 (as before), clicmp 674/674, kcmp 3272/3390, parsecmp 3432/3433, smlcmp 16/305/16/8, pycmp gridworld and waterjug SAME, xmlcmp IDNORM 98/99; pfcmp2 vs the phase 11 build: 84/5,560 differ, all closer to Soar 9.6.6 (the SVS-rank `^id` print order, smem `@` marks).
- Later the same day, families with chunking (CHUNK=always EPISODES=2): 117/124 same at first; all fixed, now 124/124 same as Soar 9.6.6 (kernel time 1.08x geo-mean). Causes:
  - Soar-Lite too: Soar's tokenizer starts a comment at `#` inside a line (`wma -s activation off # on` in the soar-library settings aborted sourcing, so `chunk allow-local-negations off` never ran; kenken-6-2 then built a 2,137-condition rule).
  - Transitive constraints: the reorderer's saved tests (`simplify_condition_list` / `restore_and_deallocate_saved_tests`) are now applied to the chunk's own condition list too, so the chunk instance's conditions (and the constraints cached from them later) match Soar's (blocks-world-operator-subgoaling-relevant).
  - The 9.6.6 release binary (libSoar.so dated 2026-11-06) predates source commits 21e339126/eb8dcb442 (Nov 13) that the port had followed in two places; now as the release: the GDS loop in decide_non_context_slot (no level guard, reads the WME's first preference) and chunk repair marking only id/value fields (towers-of-hanoi-mea). This is also why the release has no module-WME protection.
  - Negated conditions: each field without an equality test gets the parser's own placeholder variable (`<d*1>`, `<p*1>`), not one shared name (arithmetic-solve-problem).
  - Learned rules with one numeric-indifferent action are RL rules, and with `rl chunk-stop` on a chunk differing only in that value is a duplicate (water-jug-look-ahead-rl).
  - RHS functions in a chunk's instance preferences are reinstantiated (`reinstantiate_rhs_symbol`), so their arguments are literalized when backtraced (arithmetic-smem-learn).
  - `chunk ?` column alignment as Soar's `%-` (1-based printer column).
- Checks: FEAT=chunk trace 3 151/152, print chunks/justifications/stats 151/152 (ToH_Recursive now matches); RL 151/151, rlleancmp 151/151, WMA 428/429, epmem 1,418/1,419. Soar-Lite: full trace-3 sweep 3,193/3,194 (only RL_Variablization, out of scope), clicmp 674/674, kcmp 3272/3390, parsecmp 3432/3433, smlcmp 16/305/16/8, xmlcmp IDNORM 98/99, pycmp gridworld and waterjug SAME.
- PHASE 13 PASSED. Phase 14 skipped (John: continue on). Next: phase 15, SVS.

### 2026-12-11 — Phase 15: SVS (Soar-Rust)
- Ported the spatial visual system behind the `svs` feature, from Soar 9.6.6's SVS/src and the specification's model (Soar/SVS/*.lean), which reproduces SVS's bookkeeping and defects: kernel/svs/geom.rs (vectors, transforms and boxes with Eigen 3.4's order of floating-point operations; `%g` through C's snprintf; `parse_double`), kernel/svs/scene.rs (the scene graph and its change events, bounds and projections, libccd's GJK distance, placement, occlusion, overlap with glibc's `rand()` from its default seed, `^adjust`), kernel/svs/mod.rs (change-tracking lists, the 34 filters with input combination, extract records and parameters, the seven scene commands and their statuses, the working-memory mirror of the scene graph, SGEL, the state callbacks with the top scene kept over init-soar, the input and output callbacks). SVS's elements are module elements read back from the kernel's slots in Soar's order.
- Kernel hooks as Soar's: state creation at the end of create_new_context, deletion in remove_existing_context_and_descendents, the input callback before do_input_cycle and the output callback before do_output_cycle. `svs` command: on/off, in substates, `<state>.scene.sgel` (other paths print that they are not implemented yet).
- Environment input: `Agent::SendSVSInput` in the Python interface (soarlite.sml, with the before-input-phase run event) and in the soar-sml server (`svs_input`; `svs_output`/`svs_query` answer empty). The host's input is now made inside the input phase through a kernel hook (`pre_input`): its SGEL before SVS's callback, its element changes after it (as `ProcessPendingInput` in `do_input_cycle`).
- Checks (Soar-Rust build): runcmp FEAT=svs PRE='trace 3' CMDS='print -i (* ^* *)' with new FRESH=1 (each program's Soar run in a process of its own: SVS's `rand()` and dirty bit are process-wide) 127/131: svs 2/2, svsextra 9/9, svsgen 40/40, svsfuzz 76/80; svschunk (FEAT=svs,chunk, chunks printed too) 1/1; CMDS='init-soar;run 6;print -i (* ^* *)' on svs, svsgen, svsextra 51/51. New tools/svsenvcmp.py (cmcsoar simenv driver, both kernels in fresh processes): svsenv 7/8 embedded and 7/8 through soar-sml. The differences are all ties in `closest`/`smallest`/`largest` that SVS breaks by the parameter set's heap address (s013, s055, s074, s076, env_cmds; the specification's doc/DIFFERENCES.md lists the svsfuzz ones); flipping the model's tie order makes env_cmds and env_errors match, confirming it.
- Reruns: chunk 151/152, RL 151/151, WMA 428/429, epmem 1,418/1,419; families (Soar-Rust Python) towers-of-hanoi-mea, arithmetic-solve-problem, water-jug-look-ahead-rl same. Soar-Lite: full trace-3 sweep 3,193/3,194, clicmp 674/674, kcmp 3272/3390, parsecmp 3432/3433, smlcmp 16/305/16/8, xmlcmp IDNORM 98/99, pycmp gridworld and waterjug SAME, remotecmp waterjug SAME.
- PHASE 15 PASSED. Not done: the `svs` inspection paths (`S1.scene.world`, `properties`, `filters`, `dir`, `help`), the viewer, `svs_query`.

### 2026-12-11 — Tuning round after phase 15 (John: items 1-4 in order)
- (1) Features vs Soar. Release agents (tools/bench/agentscmp.py, new CHUNK env) finish in milliseconds, so the task families were run with CHUNK=always EPISODES=2 on the Soar-Rust build: 124/124 same, kernel 1.11x Soar (results-families-chunk-2026-12-11-before.jsonl). Outliers were chunks with up to 2,800 conditions (mac-look-ahead world-lean 10.6x, kenken-6 2.1x, water-jug-look-ahead 2.5x). Fixed, same chunks and results:
  - reorder::order_fast: a tie list built by inserting at the front (quadratic memmove); the lookahead now stops at cost 1 as Soar's find_lowest_cost_lookahead does; each condition's cost is kept until one of its variables becomes bound (conditions in cost buckets; the lookahead re-costs only the conditions that test the candidate's new variables); has_multiple_same_attr_conds by counts.
  - EBC backtrace: instantiation conditions lent out instead of cloned (add_to_grounds, add_to_locals, constraint caching).
  - print: augmented WMEs sorted with cached keys.
  - mac-look-ahead world-lean seed 1: 93 G -> 7.6 G instructions; outlier rerun (results-families-chunk-2026-12-11-outliers-after.jsonl): kenken-6-2 0.69-0.77x, kenken-6-3 0.65-0.89x, mac-look-ahead world-lean 3.3x (before the backtrace and print changes; now about 2x), all same.
- (2)+(3) Load memory (BW-RL: 5,131 rules from one gp): kept heap 132 -> 90 MB, glibc live peak 200 -> 136 MB (Soar 20 MB process). Variable names and symbolic constants are now shared strings (sym::IStr, Arc<str>, interned by the parser while a file loads); a field's tests are a SmallVec (one test inline). LOADPROF=1 prints live heap MB (glibc builds), LOADPROF=2 also the heap without the rule store and kernel. Left: the CLI's rule store (pm) and the kernel's per-rule condition copies (rcs) are separate full syntax trees; the parse cache holds a third copy until the sourcing output is made. Load time unchanged (0.47 s vs Soar 0.14 s).
- Justifications (John asked): with learning on, Soar 9.6.6 keeps every condition that matches an already-grounded WME (ebc_backtrace.cpp add_to_grounds) and merges duplicates only for chunks (ebc_build.cpp merge_conditions), so justifications carry repeated tests of one WME; the port does the same. KJDUP=1 counts them: families with chunk always, seed 1: 1,402 justifications, 1,101 with duplicates, 210,038 of 294,649 conditions (mac-look-ahead world-lean 90%, kenken-6 world-lean 54-58%). KJMERGE=1 (experiment) drops them: same results, run instructions mac-look-ahead -45%, kenken-4-5 -11%, water-jug-look-ahead -8%.
- Checks: Soar-Lite full trace-3 sweep 3,192/3,194 (RL_Variablization, testNegQuery as before), clicmp 674/674, kcmp 3272/3390, parsecmp 3432/3433, smlcmp 16/305/16/8, xmlcmp IDNORM 98/99, pycmp gridworld and waterjug SAME; Soar-Rust chunk trace 3 and print 151/152, RL 151/151, WMA 428/429, epmem 1,418/1,419, svs FRESH 127/131.
- Action order (John asked: does reversing the order of a rule's WME adds help or hurt?). Reversing the action list outright is not legal (an action on a new identifier must follow the action that links it: reorder_action_list), so KREVACT=1 makes reorder_action_list take the last legal action each time instead of the first. tools/bench/actionorder.py, all 126 family runs (chunk never, seed 1, best of 3): behaviour changed in 83 (operator ties are broken in candidate order, which follows preference order; one run, water-jug-look-ahead-failure-states original, then hit the cap), so most time differences are different search paths (blocks-world-hrl 447 -> 31 decisions). Runs with identical behaviour: knights-8 world-lean 22.7 -> 20.1 s, count-in-substate 0.98/1.02, mac-look-ahead-numeric 1.13 (0.06 s). Geo-mean over runs >= 0.02 s: 0.89, driven by the path changes. Results: results-action-order-2026-12-11.jsonl.
- (4) Release agents: the remaining kernel-time gaps are 1.1-1.35x on runs under 0.1 s (arithmetic, mac-planning, towers-of-hanoi-simple); long runs are at or below Soar.

### 2026-12-11 ~9 AM ET: merge-justifications setting, version 0.0.2
- John chose (card) a setting for dropping duplicate justification conditions, then (8:53 AM) asked for it ON by default and listed in `chunk ?`. `chunk merge-justifications on|off` (Soar-Rust only; shown in `chunk ?` under EBC Mechanisms). Env KJMERGE=0 makes the default off; every comparison tool (runcmp, clicmp, kcmp, families, agentscmp, smlcmp, ...) sets KJMERGE=0 so it compares with Soar.
- Checks: chunk sets with it off 151/152 (trace 3) and 151/152 (print); with it on 145/152 (trace 3), and the 6 new diffs are only printed justifications that lose a repeated condition (e.g. `^operator O1` twice in Soar).
- KREVACT experiment code removed (John 8:54 AM: forget action reordering).
- Version 0.0.2 (John 8:56 AM). `version` now prints a fourth line "Mirrors Soar 9.6.6 (C version)"; product name stays build-dependent (Soar-Lite (Rust) / Soar-Rust) in `version`, `stats` and help headers. clicmp 674/674.

### 2026-12-11 ~10 AM ET: load memory round 2 (John: memory footprint matters for embedded use)
- Sym::Int holds an `I128` (i128 stored with 8-byte alignment): Sym 32 -> 24 bytes, so STest, Pat, Cond and RC shrink (Pat 208 -> 128 bytes). Hash/order/print unchanged.
- The load's output pass no longer holds copies of the rules: the parse cache maps a 128-bit key of each block's text to a `SrcInfo` (name, 128-bit body key, connectivity warnings), the duplicate check compares body keys, and blocks are scanned one at a time. `load file` no longer clones pm; `sp` no longer clones pm.
- BW-RL (5,131 rules): glibc heap kept 90 -> 65 MB, heap peak 136 -> ~66 MB; process peak (mimalloc) 195 -> 102 MB (Soar 20). Load 0.47 -> ~0.45 s.
- After `run 5000` the other release agents use about Soar's memory or less (BW-Hierarchical-LA 19 vs 11 and mac-planning 18 vs 12 are mimalloc retention: glibc heap peak 11 MB). MIMALLOC_PURGE_DELAY=0 cuts 1-4 MB but costs 10-15% time, so it is left as an environment knob.
- Remaining per-rule cost: two syntax copies of each rule (pm and the kernel's rcs, ~4 KB each for BW-RL) plus Rete ~3 KB.
- Checks: trace-3 sweep 858/860+1167+1167, clicmp 674, kcmp 3272/3390, parsecmp 3432/3433, smlcmp 16/305/16/8, xmlcmp 98/99, pycmp gridworld/waterjug SAME, chunk 151/152 (x2), RL 151/151, WMA 428/429, epmem 1418/1419, svs 127/131: all baseline.

### 2026-12-11 ~11 AM ET: load memory round 3
- Production memory (`Agent::pm`) is now `Vec<PmRule>`: a rule parsed from text keeps its name, flags, body key and source text (`Production::src`), and `full()` parses the text again for print, production-find, etc. KPMCHK=1 asserts the reparse equals the original; KPMFULL=1 keeps whole rules.
- The kernel's copy of each rule's conditions (`Prod::rcs`) is packed (`kernel::rccodec`: bytes + the rule's strings, ~10x smaller) after the Rete is built; it is unpacked to explain instantiations through a small cache (`Kernel::rc_cache`, 256 rules), so chunking costs +0.25% instructions (water-jug-look-ahead chunk always 3000 DCs: 510.3M vs 509.0M unpacked). KRCCHK=1 asserts round trips; KRCFULL=1 keeps them unpacked.
- `sp` blocks are scanned as UTF-8 bytes (`parse::Ch`), one block at a time; first-load smem symbol scan keeps whole rules only when the file has smem commands.
- BW-RL: heap kept 90 -> 28 MB, heap peak 136 -> 36 MB, process peak (mimalloc) 195 -> 50 MB (Soar 9.6.6: 20 MB).
- Checks with KRCCHK=1 KPMCHK=1: trace-3 sweep 858/860+1167+1167, kcmp 3272/3390, parsecmp 3432/3433, xmlcmp 98/99, smlcmp 16/305/16/8, chunk 151/152 x2, RL 151/151, WMA 428/429, epmem 1418/1419, svs 127/131 (all baseline).
- Run-time memory with chunking: `EField` (an explained condition's field tests) is a SmallVec with one test inline (was a Vec: 3 heap blocks of capacity 4 per condition). kenken-4-5 original, CLI `chunk always; run 3000`: heap peak 27 -> 15.6 MB, process peak 36 -> 24 MB. Chunk sets 151/152 x2, RL 151/151.
- Families, chunk always, merge-justifications on (results-families-chunk-2026-12-11-mem.jsonl, build 1d7eb80): 124/124 same behaviour; kernel time 0.90x Soar (original 0.85, world-lean 0.94), process CPU 0.61x, peak memory 1.18x (original 1.05, world-lean 1.33). Outliers rerun on 4b0eb19 (…-mem-outliers.jsonl): kenken-6-2 world-lean 268 -> 192 MB (Soar 170), kenken-6-1 249 -> 185 (152). World-lean's extra ~8 MB: the 876-rule library load (heap peak 7 MB; the rest is allocator/code pages; MIMALLOC_PURGE_DELAY=0 gives -2 MB at a time cost).
- Release 0.0.2 built with PGO (Dec 11 ~15:40 UTC): soar-lite-0.0.2-{linux-x86_64.tar.gz,windows-x86_64.zip} and soar-rust-0.0.2-{…} in /mnt/project-files/soar-lite/release/. pgo.sh takes PGO_FEAT/PGO_CHUNK; Soar-Rust trains its own build with learning on (skipping towers-of-hanoi-recursive and graph-search, which run for many minutes with learning on, Soar 9.6.6 included). Smoke: release Linux soar-lite runcmp '^(rhs|explore)' 126/126; release soar-rust chunk 151/152, RL 151/151; Python modules report their versions. Windows binaries untested here (Wine crashes in the container).

## 2026-12-11 (follow-ups 1: docs)
- README.md describes both products (features, builds, the merge-justifications setting,
  Soar-Rust speed/memory numbers and check rows). PLAN.md: phase 16 (tuning + 0.0.2) and the
  follow-up list (docs, load speed, memory, SVS).
- Release READMEs: the scope paragraph is per product (`#L `/`#R ` line markers, picked by the
  build scripts' sed); the 0.0.2 archives were built before this fix.

## 2026-12-11 (follow-ups 2-4: load speed, memory, SVS)
- Load speed (da59121): content keys by a folded-multiply 128-bit hasher (`fx::Key128`, was
  SipHash per char: 14% of BW-RL load), `order_fast` scans costs for rules of <= 48 conditions
  instead of keeping BTree buckets (KORDCHK=1 clean on chunk, justfuzz, fuzz, rhs, explore sets),
  one body key per parsed rule, byte-wise brace scan. BW-RL load 5.30G -> 3.97G instructions
  (Soar 1.88G); world-lean water-jug 414M -> 393M (Soar 151M). The rest is spread over the
  loader's passes (expand, symbol_order, parse, Soar-order reorder + kernel build, output pass);
  closing it needs the single-pass loader. Check set, trace-3 sweep (3,192/3,194) at baseline.
- Memory: chunking leaked explanation identities (`Ebc::ids` grew by two per substate and one per
  explained identity; Soar frees them by reference count). `ebc_maybe_gc_identities` (between
  decisions, when the live count doubles): marks identities referenced by live WMEs
  (`ss_ident`), live prefs (`PrefEbc` idents and RHS funcs), live insts (`ec`, NCCs), the
  identity map and the dirty list, plus joined/merged closure; the rest go on `free_ids`.
  KEBCGC=0 off, KEBCGC=stress every decision (chunk3/chunkp 151/152, RL 151/151 stressed).
  blocks-world-operator-subgoaling-relevant original: 171 MB -> 33 MB (Soar 31); flat 11.6 MB
  over 500-3000 CLI decisions. Families chunk always rerun (/tmp/fam-gc.jsonl, machine busy so
  times noisy): 124/124 same, peak memory 1.12x (original 0.98, world-lean 1.27).
- SVS: kernel/svs/cli.rs: the `svs` proxy tree (root, states, scene, world/nodes, properties,
  sgel, draw, clear, filters/commands tables from kernel/svs/tables.rs, connect/disconnect
  viewer; `help`/`dir`), table_printer, world transforms as `to_prs` (polar decomposition +
  Eigen's quaternion), svs_query (`scene::parse_query`) for SML (`svs_query` in soar-sml) and
  Python (`Agent.SVSQuery`), and the viewer (`drawer`: TCP port or Unix socket, the same lines
  as Soar's, node changes before a node is attached unannounced). tools/svscli/svsclicmp.py:
  80/80 svs commands, the viewer stream (66 lines) and query replies identical.
- Found: in Soar-Rust (and Soar-Lite) a `run` inside a sourced file is not executed (the output
  pass replays command output; soar-lean semantics). John chose to match Soar (next entry).

## 2026-12-11 (source runs a file's commands in order)
- John (12:27 PM ET): a sourced file's `run`/`print` must execute, as in Soar. A file (or a file
  it sources) holding a command that acts on the agent (run and its aliases, print, init-soar,
  stats, preferences, matches/firing-counts, wm add/remove, a `soar` setting query, ...) is now
  sourced command by command (`seq_file`): the rules and settings between two such commands load
  as one part through the whole-file loader (`loader::with_override` gives the part's lines,
  line numbers kept, earlier pushd/cd kept), then the command runs (trace to the print stream,
  result after the marks so far, as Soar's CLI). Files without such commands load as before.
- Fixed on the way (also for a plain second `source`): its settings (`srand`, `decide ...`,
  `soar max-elaborations` etc.) now act as typed; `excise` of a rule an earlier source loaded
  removes it; a rule duplicating one already loaded under another name is ignored (it was added);
  the newline after a file follows Soar's single counter (`m_NumProductionsSourced`, cleared as
  each file ends); `run`/`smem` unknown options say "No such option: x".
- Reproduced Soar 9.6.6 defect: `init-soar` inside a sourced file restores the result so far with
  `ostringstream::str(old)`, so its message and what follows overwrite that result from the
  start (leftover tail shown after the summary).
- tools/srccmp/srccmp.py: 20 cases (nested, pushd, errors, init-soar, settings, aliases, smem,
  multi-attributes, duplicates) identical to Soar 9.6.6 in both builds.
- Soar rejects production names its lexer does not read as symbols (identifiers such as `p1`,
  numbers, variables): "Expected symbol for production name". John (12:52 PM ET) chose to match
  Soar: `parse::soar_name_ok` in parse_block (soar-lean accepts them; no test file uses one:
  parsecmp unchanged). srccmp 23/23; check set, clicmp, trace-3 sweep at baseline.
- John (1:09 PM ET): a sourced file's multi-attributes declarations should apply to all its rules
  (on by default in a release, off for comparisons). `production optimize-attribute
  --whole-file on|off` (alias `multi-attributes --whole-file`), Agent::ma_first, env KMAFIRST=0
  default off; comparers set KMAFIRST=0 next to KJMERGE=0, benchmarks keep it on. In a file
  sourced in parts (run/print...), it covers each part; the switch itself acts where it stands.
- Sourced settings lines that fail in Soar now fail here too and stop the source where they stand
  (rules after them are not loaded): unknown commands, bad `decide`/`soar`/`smem`/
  `multi-attributes` options and values (and `chunk`/`epmem`/`rl`/`wm activation` in Soar-Rust).
  `src_executes` tries such a line on a scratch agent; an error there sends the file down the
  command-by-command path, where the line runs on the real agent and reports Soar's message.
  Also: `soar max-*` values read with atoi as Soar does ("5x" = 5, "x"/-3 = 0 for
  max-elaborations), `srand x` = seed 0, decide's unknown options say "No such option: x" plus
  Soar's usage line, and `soar max-elaborations -3` no longer recurses forever (stack overflow:
  a negative number was taken for an option). srccmp 37/37 both builds; check set, clicmp,
  trace-3 sweep at baseline; load cost +0.3%.
- Load speed round 2 (BW-RL load 3.96G -> 3.65G instructions, world-lean water-jug 405M ->
  375M; Soar 1.88G / 151M; BW-RL 0.35 s CPU vs Soar 0.14 s): the output pass finds each parsed
  rule by a key of its raw bytes (no char conversion), the parser's body key travels with the
  rule (`SrcText.1`, used by PmRule and the duplicate check), Fx hashing for the symbol interner
  and rule metadata, sized token and block buffers. Remaining: parse ~33% (char-based tokenizer,
  String tokens), Soar condition order ~35% (spec-style strip/order/restore on Pat values), Rete
  build ~17%.

- 2026-12-11 (load speed 2b): parser tokens Tok::Var/Sym hold interned IStr (const_of_i); BW-RL load 3.65G -> 3.50G instr, world-lean water-jug 368M. All standing checks at baseline (sweep 858/860, 1167, 1167; clicmp 674 both builds; srccmp 37/37).
- 2026-12-11 (load speed 2c): IStr equality compares short names in line (sym::str_eq, also kernel compile/var_locations/unconnected_roots); reorder Ctx maps names by text address and scans short lists; restore filters saved tests by term hash; gp expansion and fresh variables without format!; env_flag without a SipHash map; kadd_with hands a text-kept rule's conditions to the kernel (no clone). BW-RL load 3.50G -> 3.05G instr (Soar 1.88G), world-lean water-jug 368M -> 352M (Soar 151M). All standing checks at baseline (chunkp 150 once under load, 151 on rerun).
- 2026-12-11 (load speed 2d): order_fast keeps each variable's conditions in one flat list and reuses its step buffer; parse_attr_group appends to the caller's list (SmallVec attrs/values); parse_simple returns a Test (no Vec per test); kernel var_locations holds IStr, rhs_action_order an FxSet. BW-RL load 3.05G -> 2.74G instr (Soar 1.88G), world-lean water-jug 352M -> 334M (Soar 151M). Checks at baseline; chunkp's ltm-links can differ only when run beside other smem programs (passes alone, 6/6).
- 2026-12-11 (memory, John chose "move to memory gaps"): count-in-substate gap is gone on the current build (families: Rust 0.44x/0.53x Soar peak); kenken world-lean gap = fixed ~9 MB from load + allocator. BW-RL load peak 56.6 -> 45.4 MB (Soar 20): gp expansion streamed (each_block: gp-only text scanned per generated sp; mixed text scanned in pieces when that gives the whole expansion's block keys), parsed rules' cond/action vectors shrunk, kernel actions shrunk, PInfo depths as Box<[u32]>. Checks at baseline (srccmp 36/37 once, 37/37 on 5 reruns).
- 2026-12-11 (memory 2): John chose to leave held parsed rules unpacked (packing: -5.5 MB peak, +15% load time; patch in project files soar-lite/pack-held-conds.patch). After a source: kernel nodes/prods/pinfo and pm shrink to fit; source pass's duplicate index freed. BW-RL live heap after load 23.4 -> 18.5 MB (glibc DHAT; Soar process 20 MB total). Checks at baseline.
- 2026-12-11 (THOR-Soar, John: "I want to be able run this with Thor-Soar"): THOR-Soar's repo (Center-for-Integrated-Cognition/THOR-Soar) is private and not reachable from the session yet; it drives Soar through pysoarlib (public), so the Python module now covers what pysoarlib uses. soar-py: the agent can run in another Python thread (pyclass no longer unsendable; a run releases the GIL; the kernel is entered by one thread at a time, reentrant for handlers; embed::Io is behind a Mutex (IoCell) so input, output reads and stops work from other threads). sml.py: AddOutputHandler/RemoveOutputHandler, output notification, UnregisterForRunEvent, agent events (created/destroyed/before+after init-soar), input-link Refresh after init-soar (Io::reinit clears client ids; the client re-adds its tree), Kernel.AddRhsFunction for (exec ...) (kernel ext_rhs), GetLastCommandLineResult (Cli::last_err), Identifier.Create*WME, element Update/DestroyWME/Convert*, SetAutoCommit, CreateRemoteConnection gives HadError, python/Python_sml_ClientInterface.py shim (also in the Linux release). Kernel/CLI fixes found on the way, both builds: `soar stop`/StopSelf stops at the end of the run's step (Soar's sml_STOP_AFTER_DECISION_CYCLE; was after the phase) and such a run ends "completed" (no "Run stopped (interrupted)."); a standalone (cmd ...) action now runs its command (was ignored); init-soar's new top-state trace goes to a host's print event. soar-sml clears the client's id map on init-soar. Check: tools/thor/thorcmp.py (thor-mini.soar via thordrive.py: connector, run in pysoarlib's thread, stop from the connector, full_init, SVS distance): Soar-Rust in-process, soar-sml remote and Soar remote all identical to Soar 9.6.6 in-process (139 lines). Standing checks at baseline (sweep 858/860, 1167, 1167; clicmp 674 both; srccmp 37/37; pycmp SAME; chunkp/srccmp dip only when run under load).
- 2026-12-11 (comparison vs Soar 9.6.6, John asked for correctness, timing and memory): write-up in a Claude Doc. All check sets at baseline; families 126/126 (learning off) and 124/124 (on) same, release agents 36/36 same. Kernel time 0.80x (families off), 0.95x (on), 0.86x (release agents >= 50 ms); run memory 0.88x-1.12x; load of large rule sets still behind (BW-RL 0.26 s / 46 MB vs 0.14 s / 20 MB). agentscmp.py: PEAK=helper measures peak RSS with tools/bench/peak.c (fork/exec/wait4 ru_maxrss), memory = max over reps. The Windows Python module change (pyo3 generate-import-lib) is held while John paused that work (patch in project files soar-lite/windows-pyo3-importlib.patch).
- 2026-12-11 (release 0.0.3, John: "Generate all four Rust versions"): version 0.0.3; Windows zips now hold the Python module (python\soarlite\_soarlite.pyd built with pyo3 generate-import-lib, needs 64-bit Python 3.8+; plus sml.py and Python_sml_ClientInterface.py), both READMEs say how to use it with pysoarlib. Four PGO archives built by the /tmp/rel.sh sequence, copied to project files soar-lite/release/.
- 2026-12-12 (Soar-Lite vs Soar-Rust, John asked for speed and memory on Soar-Lite tasks; section added to the comparison doc): 0.0.3 release binaries. Families learning off, the 118 runs where Soar-Lite = Soar (RL families excluded): Rust/Lite kernel 0.99 (runs >= 50 ms), process 1.02, memory 1.02, behaviour same 118/118. Release agents (31 in scope): kernel 1.00 after dividing by each pass's Soar time (Soar drifted 9%), memory 1.07 = fixed ~0.6 MB extra, visible only on 6-9 MB agents. Load identical for both builds. Raw agent data in tools/bench/results-release-agents-2026-12-12-{lite,rust}.jsonl.
- 2026-12-13 (memory, John: "anything you can do to bring down the memory cost of Soar rust?"): Soar-Rust's fixed cost over Soar-Lite is ~0.25 MB of code (bare-agent heap the same); the 0.6-1.3 MB seen on small release agents is chunking at work (15 agents set chunk always in _firstload.soar; Soar-Lite ignores it). Real gap = loading large rule sets. A first load now streams: once a file has shown 256 rules, the agent (kernel + settings, small before a first load) is saved and each further rule goes to the kernel as it is parsed (Agent::stream_first_load/stream_add, parse::parse_file_stream); a name given twice, a parse error or smem commands that read the rules put the agent back and take the whole-file path; smaller files keep the whole-file path (parse::dedup_prods = parse_file's replacement/duplicate rules on the held list). KNOSTREAM=1 off, KSTREAMALL=1 streams every first load (test). BW-RL load peak 46.2 -> 34.9 MB (Soar 20.4), load time unchanged. All standing checks at baseline, also with KSTREAMALL=1 (sweep, srccmp, clicmp). John: stop producing Soar-Lite release builds; keep it as a compile-time option.
- 2026-12-13 (token counts, John chose "table plus live debugger chart"): `stats --track/--stop-track/--cycle/--cycle-csv/--sort` as Soar 9.6.6 (rows identical to 9.6.6 on water-jug-look-ahead; sort ties as sqlite's index order) with a Soar-Rust tokens column (live Rete tokens = Kernel::live_tokens, the token store's live slots, free to read). soar-sml now serves client RHS functions (register_for_event rhs-user-function + name; `event` call with function/value, the response's result): (exec) over a remote connection matches Soar 9.6.6 (tools/sml/rhscmp.py). `stats --graph FN|off`: after each decision cycle the token count goes to the host's RHS function FN as `addvalue <dc> <dc> tokens 1 <n>` (the Java debugger's RHS Bar Chart View; also Python AddRhsFunction handlers); off costs one Option check per cycle. Checked in the Java debugger under Xvfb: the 9.6.6 release does not ship JFreeChart, so the chart view fails to load; with jfreechart 1.0.9 + jcommon 1.0.12 + jfreechart-swt 1.0.9 (1.0.13 breaks SWTGraphics2D) on the classpath it graphs the tokens. Release launch scripts use tools/release/jfree.sh's jars (jfree/, LGPL) when present. All standing checks at baseline; thorcmp same.
- 2026-12-13 (John: a Soar-Rust build to share with CIC, not an official release): version 0.0.4, Soar-Rust only, Linux + Windows (PGO, jfree/ chart jars). Release README now ends with tools/release/GUIDE-rust.txt (how it connects: soar-sml for the debugger and any SML client's remote connection, in-process Python incl. pysoarlib, CLI; caveats: tie-order differences, merge-justifications and multi-attributes --whole-file on by default, own smem/epmem file format (not SQLite), load time/memory on large rule sets, soar-sml listens on all interfaces, unsigned Windows programs, Windows chart launch untested). Launch scripts named per product. Smoke test of the Linux archive: thorcmp all same, rhscmp same.
- 2026-12-15 (CIC bug report on 0.0.4, from Peter Lindes: THOR-Soar and DroneSoar; John went through them one at a time). Fixed, each checked against the 9.6.6 release binary or its Python SML client: (1) an input element removed in the same input phase as its add was dropped (Io keeps the kernel wme per handle, as AgentSML's wme map; the Lean spec's input is a set per phase, so add+remove cancels there too); (7) soar-sml sent the client's own output-link elements back with kernel timetags (now the client's tag, as CreateTagIOWme); (2) a rule-less first source left the next source as a 'first load' whose configure_kernel replaced the smem store, and typed smem --add/max-elaborations/max-goal-depth/waitsnc were lost the same way (Cli::fresh); (4) brace_delta took # as a comment only after a space where braces balanced (soar-lean braceDelta); now Soar's tokenizer rule, all 7,115 .soar files in cmcsoar and Agents/ load the same; (3) source options anywhere (load_file_args, one parser for typed and in-file), -v/-a/-d output as 9.6.6 (tools/bugs/srcopts.sh 20/20); (5) a source an error stops fails (last_err), with 9.6.6's open-failure messages (tools/bugs/srcfail.py). Also soar-sml ends a failed command's result with 'Error while sourcing file' as 9.6.6 (John). (6) John chose to fix it before the release: soar-sml with more than one agent now runs every run (plain or --self) through a port of 9.6.6's RunScheduler::RunScheduledAgents (soar-sml run_sched over Cli::sched_* steps: AgentSML::Step results, run list / step list, bug #710 decrement, update-world tests, MoveTo_StopBeforePhase, halted agents' flags, soar stop for all vs --self, interleave check); single-agent kernels keep the verified path. tools/bugs/multirun.py (23 steps: interleave, halts, init-soar, -e/-p/-o runs, soar stop, interrupt, forever) gives output identical to a remote 9.6.6 kernel (multirun.expected), counts, results and event order. In-process Python RunAllAgents still runs one agent (noted in the guide). John confirmed the Windows 0.0.5 build runs on his machine (16:26 UTC). John asked for README instructions for his new Soar Debugger (github.com/johnlaird/Soar-Debugger, Rust/Tauri): added as way 1b in GUIDE-rust.txt (soar-sml + Attach to a running kernel). Its SML test suite (crates/core/tests/sml_soar.rs, SOAR_BIN = a wrapper mapping `-l -p N` to `soar-sml --port N --agent soar`) found two soar-sml bugs, fixed: no client messages were read during a run (a stop never ended run forever; now KernelSML::ReceiveAllMessages-style pump each phase / scheduler step), and smem --enable typed before the first source was lost (first-load configure_kernel; any smem command now clears Cli::fresh). 9 of 10 debugger tests pass; the 10th needs chunk explanations (Soar-Rust has none yet). 0.0.5 rebuilt again with these. Checks: srccmp 37/37, unit tests, tools/bugs/outcmd_status.py same as 9.6.6 in-process and remote. Release 0.0.5 (Soar-Rust, PGO, Linux + Windows) in releases/ and project files.
- 2026-12-15/16 (CIC report on 0.0.5 from Peter Lindes, THOR-Soar and DroneSoar; John went through it one item at a time; branch claude/project-thread-s76u1i). Reference: the 9.6.6 bigbugfixrelease zip from SoarGroup/Soar's GitHub release (asset 718119257). Fixed, each checked against the 9.6.6 binary or its Python SML client: smem --add/--remove/--query/--clear in a sourced file that is not the agent's first load now act on the store as typed (the whole-file model only applied a first load's smem commands; tools/bugs/smemadd.py, Peter's 5 rows + 3 more); output-link children in 9.6.6's order (Kernel::output_tc_order = calculate_output_link_tc_info + get_io_wmes_for_output_link; children a client holds keep their places; soar-sml and in-process Python; tools/bugs/outorder/); output commands in a sourced file act (errors stop the source; log/ctf go command by command); (log N (cmd ...)) logs the command's result (Agent::rhs_cmd shared with write); soar summary EBC = chunk mode not never, SVS = svs on; Python float elements GetValueType 'double', text as ostream precision 16, client identifiers named as ClientSML (lower-case letter + kernel counter from 2); Python run results keep 'Run stopped (interrupted).' as 9.6.6 SML gives it. John chose (card) one random generator per process for soar-sml and embedded agents, as 9.6.6's static gSoarRand (Mt::join_process; srand anywhere reseeds; a first load reseeds only when its text sets srand; tools/bugs/sharedrng/, 2 agents, same as 9.6.6 in-process and via soar-sml). Checks: thorcmp 3/3 same, multirun same, pycmp gridworld/water-jug same, srccmp 37/37, clicmp 669/674 (the 5 need cmcsoar test files, same before the changes), unit tests. Found, not yet fixed: `output log` writes nothing to its file (9.6.6 logs each command line and its result), command-to-file and log messages differ. THOR-Soar (repo now reachable) runs headless here with its internal simulator (xvfb, python3.12 + python3-tk, pysoarlib); aaron-dev on Soar-Rust in-process stops at decision 200 when top-goal*halt*success fires (interrupt) — (interrupt) itself matches 9.6.6 on a small test; the 9.6.6 Python client deadlocks in this container under THOR's threads, so the full 9.6.6 THOR run could not be compared here.
- 2026-12-16 (output log): `output log FILE` now writes, as 9.6.6's DoCLog/DoCommand: each command line typed at the top level as "NAME> line", then its printed output and result; -a/--add, -A/--append, -c/--close, status query and 9.6.6's error messages and usage line; `output command-to-file` writes the command's output and result as 9.6.6 (also for a failing command). Agent names come from soar-sml's create-agent and Python CreateAgent (embed Agent::set_name). Log files and CLI results identical to 9.6.6 on scripted sessions (in-process Python too). Not matched: `output enabled off` then print (9.6.6 prints nothing, later wrapping changes). Checks at baseline: thorcmp 3/3, multirun, order, smemadd, pycmp, srccmp 37/37 (36 once, 37 on rerun), clicmp 669/674, unit tests.
- 2026-12-16 (John: "what about runallagents? why not fixed", then "when all is done, build 0.0.6"): the in-process Python module now runs several agents as 9.6.6: python/soarlite/sml.py has a port of RunScheduler::RunScheduledAgents (as soar-sml's run_sched) over new embed/soar-py steps (run_opts, sched_mark/begin/step/run_ends/finish/result/state); with more than one agent a plain run (or --self) and Kernel.RunAllAgents/RunAllAgentsForever/RunAllTilOutput go through it; the Run* methods return "DirectRun completed" as 9.6.6's in-process DirectRun; system start/stop, before/after-run and after-decision-cycle events, update events by id (53, 54). tools/bugs/multirun.py inproc gives output identical to an in-process 9.6.6 kernel (multirun-inproc.expected); tools/bugs/directrun.py same as 9.6.6. A run with an incompatible --interleave now fails in every path (run_args, VerifyStepSizeForRunType). `output enabled off` / `output callbacks off` as 9.6.6: agent printing stops (column kept), commands that print through Output_Manager (print, preferences, matches, production-find, explain, output/soar/smem/chunk summaries, help, chunk setting notices, smem --add) return nothing; `output enabled|console|callbacks` report 9.6.6's stale parameters (off until set, or shown by `output` / `output ?`); tools/bugs/outenabled/ same as 9.6.6. Small text fixes: stats -d and decide numeric-indifferent-mode without the newline, preferences with 3 args gives the syntax error, print -depth checks its value before later options (wmes alias), an unmatched brace fails the command, warnings name the build's product. Release 0.0.6 (Soar-Rust, PGO, Linux + Windows; "Changes in 0.0.6" in GUIDE-rust.txt) in releases/ and project files; Linux archive smoke test: thorcmp 3/3 same, multirun inproc same. Checks at baseline (srccmp 37/37, clicmp 669/674 both builds, pycmp, smemadd, order, multirun, unit tests).
- 2026-12-17 (Peter Lindes's report "Rust Soar Debugger with Soar-Rust 0.0.5: hang and pauses", John: "make the changes to Soar-rust for step-back and the others suggested"; version 0.0.7 on main): `(cmd ...)` as an element value or another function's argument runs at the firing (Kernel::cmd_now = cli::cmd_value, on a copy of the kernel; `write`/`log`/`trace` keep running it after the phase). xml::escape leaves out characters XML 1.0 does not allow (the U+0002 placeholder hung the debugger). print indexes working memory by identifier and marks depths breadth-first (each identifier once): 3,000 linked items 17 s -> 0.01 s, same output. New `snapshot` command (cli/snapshot.rs; matched only in full so Soar's abbreviations are unchanged): --on/--every/--keep, --take, --list, --restore D, --clear, --off; snapshots at run start (when a command changed the agent; SML input does not, so one-decision runs with new input don't copy the kernel each time) and every Nth decision end, as the Soar Debugger's embedded copy did; restore = latest snapshot <= D, then a silent run (no hook, trace, XML or log) to the end of D. Unit tests in cli/snapshot.rs. So the debugger can step back over SML with any soar-sml 0.0.7 or later.
- 2026-12-17 (John: "yes 0.2.0 release - merge"): Release 0.0.7 (Soar-Rust, PGO trained on SoarGroup/Agents' copies of the training agents, Linux + Windows) in releases/; README title lines and GUIDE-rust.txt's debugger section updated (Start Soar-Rust in debugger 0.2.0 finds the newest installed soar-sml; step-back over SML). Linux archive smoke test: the Soar Debugger's soar_rust_steps_back_over_sml test passes against the unpacked soar-sml.
- 2026-12-17 (John: merge only these options from the action-model work on top of 0.0.7: required cue parts, changes between episodes, ^until/^max-steps, retrieval with learning off, value-indexed joins, cheaper identifier-level update; version 0.0.8, branch action-model-options): origin/main (0.0.7) merged into epmem-action-models (one conflict, cli/mod.rs partial_match: snapshot, rete and levels are all matched by full name). On action-model-options the rest of that branch is left out: the `^mapping true` command with `mapping-limit` and its statistics (the bounded search stays as the check behind `^until`, limit epmem::UNTIL_SEARCH_LIMIT), the SOAR_EPMEM_PROF timers, the example programs, the static counter of value joins (now Kernel::value_join_conds, shown by `rete`). All options are off unless asked for. Episodic memory (kernel/epmem.rs, epmem.rs): `^require <n>` on a query (Cue.required); `^next`/`^previous` with `^changes update|only`, `^changes-root`, `^changes-exclude` (EpDB touched/wi_p time index, ep_changes); `^until <cond>` with `^max-steps` (default 100); `epmem --set retrieval on`. Rete (kernel/rete.rs, matching.rs): `rete value-joins on|off` (Node.hf, Kernel.vbk; reorder cost of a value join = one less than the variable-attribute or multi-attribute>=8 condition it stands in for); env SOAR_RETE_VALUE_HASH + SOAR_RETE_VALUE_ORDER. Working memory (kernel/wm.rs): `levels fast on|off|check` (IdData.hint/hint_n, hint_reaches_goal, fast_reached; one goal only, else Soar's walk); env SOAR_FAST_LEVELS=0|1|2. Snapshots: a restore keeps the user's `levels fast` setting and keeps the value index when it is on (cli/snapshot.rs put). The reorderer's value-join setting is the process's, not the kernel's. Tests: tests/epmem_require.rs, epmem_changes.rs, rete_value_joins.rs, levels_fast.rs; workspace tests pass with default features and with soar-rust, and with SOAR_FAST_LEVELS=2. 211 agent files (SoarGroup/Agents, Soar's PerformanceTests and unit-test agents): decisions, firings and wme changes identical with each option on, with levels check (0 disagreements), and to the pre-merge base. Measured before the merge: fifteen-puzzle -44% and arithmetic -26% with value joins; arithmetic -15%, fifteen-puzzle -13% with levels fast; others within noise. GUIDE-rust.txt has the options; no 0.0.8 archives built (releases/ stays 0.0.7).
- 2026-12-17 (John: "I want archives built"): Release 0.0.8 (Soar-Rust, PGO trained on SoarGroup/Agents' copies of the training agents with learning on, Linux + Windows) in releases/, with soar-rust-0.0.8-README.txt and a row in releases/README.md. Built with PRODUCT=rust tools/release/build-linux.sh (SOAR_AGENTS set) and build-win.sh with the Linux run's profile; the JFreeChart jars came from the 0.0.7 archive (Maven was not reachable from the build session). Smoke test of the Linux archive: rete, levels, epmem --get retrieval and snapshot answer; fifteen-puzzle runs 3,000 decisions with levels fast on. Windows zip: soar-rust.exe, soar-sml.exe, _soarlite.pyd, SoarRustDebugger.bat, README with CRLF line ends; not run (no Windows here).
- 2026-12-18 (John, checking the release on his machine): the 0.0.8 archives' README.txt said 0.0.7 on its first line (tools/release/README.txt and README-linux.txt were not bumped), and debugger 0.2.0 reads the version from that line to pick the newest soar-sml. Templates bumped to 0.0.8 and both archives rebuilt with the same PGO profile as on 17 Dec (no code changed since). Also removed soar-lite-0.0.1-linux-x86_64.tar.gz from the top of the repository (a duplicate of releases/ added by a local merge). Before the next release: bump the first line of both README templates with the version.
- 2026-12-19 (John: regression test 0.0.8 against Soar 9.6.6, then "I don't want to lose a significant optimization just to maintain strict but not functional identical behavior"; he said yes to turning the 0.0.8 speed options on by default). Regression on the 0.0.8 Linux release binary: every check set at baseline (families 126/126 learning off and 124/124 chunk always; release agents 36/36; trace-3 sweep 3,193/3,194; chunk 151/152; RL 151/151; WMA 428/429; epmem 1,418/1,419; SVS 127/131; clicmp, srccmp, smlcmp, xmlcmp 99/99, pycmp, thorcmp, bugs/*). With all options on: value index and fast levels identical to 9.6.6 everywhere; value-join reordering changes firing order within a wave, so eight-puzzle, eight-puzzle-expected-value, kenken-6-4 (tied operators picked from a list in another order) and towers-of-hanoi-mea with chunk always, seed 2 differ. Traced the last: same WM, same chunks, same four instantiations of chunk t6-1 in one wave, which reject and propose conflicting ^above values; Soar's o-reject processing per instantiation makes the last one win, so the order decides (Soar 9.6.6 is just as order-dependent; t6-1 is overgeneral). Kernel time vs Soar with index + fast levels: families 0.70x (off) / 0.78x (on), release agents 0.80x (defaults 0.80x / 0.94x / 0.88x); reordering adds ~13% on agents, 9-18% on families, unevenly (kenken 0.4x-2.1x). Now on by default: Kernel.rete_value_hash, reorder::value_order, Kernel.fast_levels = 1 (kernel::core::env_on: unset = on, 0/off/false = off; SOAR_FAST_LEVELS=0 for Soar's walk). The comparison tools set SOAR_RETE_VALUE_ORDER=0 (setdefault next to KJMERGE; also bench/families.py and agentscmp.py), so 9.6.6 comparisons stay exact with the index and fast levels on. Report: Claude Doc "Soar-Rust 0.0.8 vs Soar 9.6.6: regression test".
- 2026-12-19 (John: "let's roll this into 0.0.8 and update all the docs associated with it"): the new defaults (value index, value-join reordering, fast levels on) are part of 0.0.8, not a later version. Code comments, tests and GUIDE-rust.txt now say "on by default" (the guide's "Things to be aware of" lists rete value-joins and levels fast with merge-justifications and multi-attributes --whole-file, with how to get 9.6.6's order; speed 0.7-0.8x); releases/README.md's 0.0.8 row says the two speed options are on. 0.0.8 archives rebuilt (PRODUCT=rust, PGO trained on SoarGroup/Agents with learning on and the new defaults; Windows with the Linux profile; mingw from apt). Smoke test of the Linux archive: rete/levels report on; trace-3 sweep 3,192/3,194 (testNegQuery; testFactorization differs in some parallel runs on Soar's side, Soar-Rust's output is the same with every option setting), release agents 36/36, thorcmp 3/3, pycmp gridworld same, Soar Debugger soar_rust_steps_back_over_sml passes against the new soar-sml.
- 2026-12-22 (John: "work on chunk explain. Once that is done, Soar-rust will be complete relative to 9.6.6, correct?"; branch claude/project-thread-yeisbo). `explain` with all its subcommands and `chunk stats`, ported from Explanation_Memory (kernel/explain.rs, cli/explaincmd.rs); nothing is recorded unless a rule is watched. Also fixed: `chunk allow-opaque off` with smem/epmem recalls, tests in negated conditions print as written. Passed: new tools/explaincmp.py, 121 of 134 chunk programs the same with justifications recorded (7,292 commands), 10 crash Soar 9.6.6 itself (same until then), 3 differ (a counter; address order); smem and epfuzz sets 303/303; clicmp 674/674 both builds; runcmp chunk set trace 3 151/152 and in-scope 99/99; Soar-Lite in-scope trace 3 98/99 (RL templates, as before); prodcmp 1,060/1,061 (a dbfile program, believed a baseline failure, not verified); cargo test. Soar-Debugger's sml_soar suite against this build: 12/13, chunk explain included; the other test only asserts that the kernel is named Soar 9.6. Open: the remaining gaps against 9.6.6 are listed in docs/gaps-vs-9.6.6.md. No release built.
- 2026-12-22 (John: "yes" to the agent-developer gaps; same branch). Added, each as 9.6.6: `trace --backtracing`; `visualize` (cli/visualize.rs, vizcolors.rs: working memory, smem, epmem, identity graphs, chunk formation; departs from 9.6.6 only where its files don't draw); `print --filename` (PmRule.file, Agent::src_files), `--varprint`, `--gds` and print's argument checks; `preferences --object`; `save percepts` / `load percepts` (percepts.rs; in the embedding interface, soar-sml and the command line; 9.6.6's file format); `epmem --backup`. Bugs found on the way and fixed: a rule loaded after others could break condition-order ties differently; a chunk made through top-state operator selection knowledge could miss conditions; identifiers a chunk creates took the wrong letter (O5 for R10; in every release since chunking); `save chunks` wrote an empty file and `save agent` wrote default chunk settings (left from Soar-Lite); `load`, `save` and `load file` in a sourced file did nothing; a lone `&` was read as a value. Checks: explaincmp (now with visualize's graphs, 134 programs) 120 same, 3 differ (a counter, smem order), 11 crash 9.6.6 and are the same until then; tools/py/perceptcmp.py same (recordings, replays, each program replaying the other's file); clicmp 836/836 with the new sessions (s37-s39, cli/rust), Soar-Lite 783/783; srccmp 37/37 both; trace 3: Soar-Lite in-scope 98/99, RL 151/151, WMA 428/429, epmem 1,418/1,419, chunk 151/152; prodcmp 3,389/3,390; pycmp gridworld and water-jug same; cargo test. SVS 125/131: 6 ties 9.6.6 breaks by address; release 0.0.6 gives the same 6 here. thorcmp not run (needs pysoarlib). No release built.
- 2026-12-22 (John: merge PR 12, rerun the THOR-Soar comparison, then load speed and memory; branch claude/project-thread-yeisbo). PR 12 merged (c170408). thorcmp: in-process, soar-sml and remote 9.6.6 all the same as in-process 9.6.6 (139 lines), before and after the loader change. Loading is now one pass (cli/onepass.rs): each command of a sourced file acts where it stands, as in Soar, and a rule goes from its text to the Rete at once; the saved-agent streaming path, the parse cache, the scratch agent and the command-by-command replay are gone. Look-alike rules share one decision tree for their condition order (matching::shapes); production memory keeps a rule's text, or for a `gp` rule its command and number; packed conditions of look-alike rules are shared (rccodec::with_sharing). Load over an empty agent, instructions / peak MB / CPU s: BW-RL 2,662M / 26.1 / 0.28 -> 1,311M / 14.4 / 0.14 (Soar 1,750M / 10.6 / 0.15); big.soar 653M / 12.5 / 0.07 -> 213M / 5.3 / 0.03 (Soar 209M / 4.7 / 0.04); Teach-Soar-90 4,337M / 81.9 / 0.56 -> 1,539M / 34.5 / 0.21 (Soar 1,456M / 21.7 / 0.16). Behaviour fixed on the way, each now as 9.6.6 (Rust bugs): duplicate rules are decided in the Rete by conditions and actions (big.soar gave 959/240/7 for 9.6.6's 958/241/8); rules before a parse error stay loaded and each nested source reports its file and line; excising a rule merges a memory node left with one join back into one node (merge_into_mp_node, not ported before: graph-search retracted two rules in another order once its rules were replaced); a failed cd, pushd or popd in a sourced file stops it with Soar's message. Known difference: after a source that fails inside a pushd, 9.6.6 stays in that directory and Soar-Rust does not. Checks: srccmp 48/48 both builds (11 new cases), clicmp 836/836 and 783/783, prodcmp 3,389/3,390, runs trace 3: in scope 1,943/1,944 (100 per set), RL 151/151, WMA 428/429, epmem 1,418/1,419, chunk 151/152, SVS 131/131; explaincmp 120 same/3/11; epdbcmp 25/25; smlcmp scripts, pycmp water-jug, perceptcmp same; cargo test. New build against the old on 5,225 test programs: 1 differs (now as 9.6.6); on the 958 files of 9.6.6's Agents folder: 19 differ, all 19 now identical to 9.6.6. KORDCHK/KRCCHK clean on 2,005 programs. Task families not rerun (not in this container). No release built.
- 2026-12-22 (John: "onto the memory gap"; same branch, added to PR 13). Load memory now level with Soar 9.6.6. Peak over an empty agent: BW-RL 14.4 -> 8.5 MB (Soar 10.7), big.soar 5.3 -> 4.4 (Soar 4.8), Teach-Soar-90 34.5 -> 23 (Soar 21.8). Instructions to load: BW-RL 1,311M -> 1,320M, big.soar 213M -> 230M, Teach-Soar-90 1,539M -> 1,654M (Soar 1,753M / 209M / 1,456M). What changed: Rete nodes link their children through the nodes, as Soar's do (Node 96 bytes, a test 16); a production's rarely used data (RL values, learned-rule data) takes memory only when set (core::Rare) and its name is one shared text; kernel/press.rs keeps the records of the rules of a file (text, packed conditions, actions) as pieces repeated from a sample of earlier records; actions stay packed until the rule first fires (kernel/acts.rs); strings of packed conditions are in one table; a large `smem --add` is parsed about 16 KB at a time; the condition-order memo stops at 1,024 orders. Run instructions against the previous build: BW-RL 1.01x, water-jug-look-ahead 1.00x, graph-search 0.99x, towers-of-hanoi-recursive 0.96x, eight-puzzle and arithmetic 1.00x. Checks: no differences from the previous build on 5,225 test programs, nor on the 958 files of 9.6.6's Agents folder with learning as set or always on; every 9.6.6 comparison set, thorcmp, pycmp, smlcmp, clicmp, srccmp, epdbcmp, KORDCHK/KRCCHK, Soar-Lite and cargo test at the levels of the entry above. Not rerun: task families (not in this container). No release built.
- 2026-12-22 (John: "go for it", rerun the Soar-Lean task families on main after PR 13; branch claude/project-thread-yeisbo). No code changed. Programs, caps.json, run2.py and soar-library from SoarGroup/Soar-Lean-Agents d947ac0 (Tasks/Families; world-lean = families-world-lean-2026-12-07.zip, harness = families-v6-tools.zip); the cmcsoar release zip does not hold them. Learning off 126/126 and chunk always (2 episodes) 124/124 the same as Soar 9.6.6. Rust/Soar geometric means, original / world-lean / all: learning off kernel 0.69 / 0.77 / 0.73, peak memory 0.95 / 1.07 / 1.01; chunk always kernel 0.69 / 0.85 / 0.77, peak memory 1.01 / 1.10 / 1.05 (world-lean was 1.27 before the loader work). Raw data: tools/bench/results-families{,-chunk}-2026-12-22.jsonl. Retimed alone (J=1): knights 0.75-0.87x (the 1.0x in the full run was noise); blocks-world-hrl still 1.16x original, 1.82x world-lean; with chunking mac-look-ahead 2.13x / 1.18x, mac-look-ahead-numeric 1.90x / 1.27x, water-jug-look-ahead-failure-states 1.29x / 1.50x, blocks-world-hierarchical-lookahead 1.45x / 1.45x. Instructions for blocks-world-hrl and knights-6 (world-lean) are lower than before the loader change, so it is not a regression from it; the blocks-world-hrl profile shows condition ordering and rule compilation near the top, which suggests adding rules during a run (template instances, chunks) as the cost; not confirmed. Open: that cost.
- 2026-12-22 (John: "a pilot implementation in Soar-Rust and ... a task we can use that shows its impact compared to existing Soar"; branch claude/project-thread-xs5h2b). Decision confidence, off by default (docs/confidence.md): `decide confidence` (uncertain impasse), `chunk allow-uncertain-operators off|confident`, kernel/confidence.rs. tools/confidence: one task-independent lookahead rule set, three tasks, compare.py and cues.py. Off: 984 agents x 2 settings identical to the build before. The Soar 9.6.6 binary was not available in the session, so the "existing Soar" agents ran in Soar-Rust. Open: a wrong model gives confident wrong values; numeric evidence with its own strength.
- 2026-12-22, later (John: chunking over an equivalent choice is sometimes right; include results that are part of an operator application). `confident` now judges by the result: same result without the pick, numeric preference (updates its chunk), or the pick itself (indifference); kernel/pick.rs, tools/confidence/picks.py, tests/confident_chunks.rs. Off: 984 agents x 2 settings still identical.
- 2026-12-22, evening (John: learn the pick too, "it can always get corrected through more experience"; a second numeric chunk goes into the first; evidence is written after the RL value with commas). Competing operators (`^choice`), results by rand-int refused, `= value, count, variance` read and printed, `decide confidence evidence off` to leave it out. picks.py has a new task, pay. Off: 984 agents x 2 settings still identical. Note: the old parser (as 9.6.6) loads the new syntax silently and wrongly.
- 2026-12-23 (John: tell real from simulated reward by whether it traces to the top state's reward-link; then find tasks and metrics that set the unified approach apart). Two parts of evidence per RL rule, an estimate of the model's error, no uncertain impasse where more simulation cannot help; simulated count, simulated value and real value at the end of the RL rule's numbers. life.py: one life of four phases against nine other agents. Off: 984 agents x 2 settings identical. Open: a changed world is not noticed, and the model's error is one number for all tasks.
- 2026-12-23, later (John: judge the model by its one-step predictions; no change detection now, it may belong with learning action and world models). kernel/onestep.rs. The maze's false model error is gone: 2,285 simulations for 4,105 (1,771 before the kinds were kept apart). Two causes: long-run averages that trail, and chance differences that a cut at 0 turned into an error. New task walk (small errors that add up). Off: identical. Open: with a sure alternative, the agent can settle before values have come back along a chain.
- 2026-12-23, night (the fix offered to John for settling too early in chains). An RL rule's value is worked out from its one-step records and carried back along the episode (Q-learning, decay-mode exp). chain.py: right in 97-100% of runs for 3 to 50 steps, where it was 0-2% from 6 steps on. Dice regret halved, the maze's extra simulations gone (1,663 for 1,771). Off: identical.
- 2026-12-23, night: `decide confidence kinds|records|judge on|off` for lesions (all on by default). Set them before the run.
- 2026-12-23, night: two causes of false certainty found by the benchmark thread. A numeric result is a starting value, not evidence, when the discount rate is above 0 (`decide confidence results`), and an operator cut off when an uncertain impasse ends leaves no outcome. CrossingTraffic-2011-2 0.42 to 0.59, Navigation-2011-1 0.83 to 0.90 (8 seeds), SkillTeaching-2011-1 0.89 to 0.93 (4 seeds). The first is one of the benchmark's test problems. Off: identical.
- 2026-12-23, night (John: a benchmark with internal diversity where one fixed architecture is a win, with lesions). tools/ippc: planning-competition problems (2011, 2014) turned into Soar rules, one agent, one setting, 9 domains, exact regret; docs/ippc.md. Over 18 problems it scores 0.51, UCT with 100 simulations a step 0.49 with 14 times the simulations, standard Soar below 0. Lesions: the uncertain impasse matters most; an RL template by hand does as well as chunks; evidence kinds and competing picks make no difference here. The lesions led to two fixes in the kernel (b32d046). Open: rules test the whole situation, so nothing carries over to new situations.
- 2026-12-23 (while John's next idea, learning which features RL rules need, was tried out; branch claude/project-thread-xs5h2b, after PR 15 was merged). Rust bug fixed, in the uncertain impasse since its first version (its settings are off by default): the symbol `uncertain` was freed with other unused symbols when no rule tested it, and a later impasse crashed (after about 1,950 decisions in the agent that showed it). kernel/idgc.rs now keeps it. Passed: a new test in tests/confident_chunks.rs that crashes without the fix; the agent for 12,000 decisions with 5 seeds; the agents sum, chance, nested, pay, doors, imagine and cues give the same output when symbols are freed at every chance (KIDGC=stress).
- 2026-12-24 (John: "go with b", a library plus an impasse after failed expectations, for finding which properties RL rules should test; branch claude/project-thread-xs5h2b, after PR 17 was merged). `decide confidence expectation on` (off by default, kernel/expect.rs): a real reward clearly below the RL value leads to `^impasse failed-expectation` at the next decision its rules speak for; it stops once there is nothing new to test. library/attend.soar: a problem space without rules per task or property that learns more specific RL rules. tools/confidence/attend.py: with 6 properties it does as well as templates written by hand for all of them, and the impasses stop (docs/confidence.md, "After a failed expectation"). Off: 985 agents x 2 settings identical to main; the 17 confidence agents with the uncertain impasse on also identical; Soar-Lite compiles; tests/confident_chunks.rs 13 pass. Open: slow with 20 properties; does not stop when a property never repeats (a counter).
- 2026-12-24, later (John: do the two impasses combine; then "we will do that for now" to stopping uncertain impasses that simulation cannot help). With both on, an unresolved decision goes to an uncertain impasse first, and a right model has the say. kernel/silent.rs: an operator that simulation brings no evidence on no longer keeps an uncertain impasse going. tools/confidence/both.py: with a model of one operator of two, 427 -> 64 decisions per trial; with none, 4.0 -> 2.7. Off: 985 agents x 2 settings identical to main. Next (John): episodic memory to fill in action models, on top of the action-model work of 14-17 December.
- 2026-12-24, evening UTC (John approved and merged PR 18 through the thread; next step: "use episodic memory to fill in the action models", building on the December action-model work). library/recall.soar: in lookahead, an operator that no rule applies is predicted from the last episode in which it was used in the same situation. Substates only ask; nothing is stored of them. kernel/silent.rs: operators that nothing predicts are also noticed further on in a simulation. tools/confidence/recall.py (Dyna maze, 60 episodes, 8 seeds): extra moves per episode 9.1 against 16.3 with one goal; with six goals 25.9 against 23.1 over all, 4.7 against 11.3 after the first 15; for 26 to 49 times the decisions. Passed: 14 tests in confident_chunks.rs; blackjack, dice, maze and both.py as before; off: 985 agents x 2 settings identical to the build of PR 17; Soar-Lite compiles. Open: cost (model elements in semantic memory, compiled), similarity by the properties RL rules test, worlds of chance, objects.
- 2026-12-24, night UTC (John approved and merged PR 19: "model elements are next"). library/elements.soar: a prediction from an episode is stored as a model element in semantic memory, checked against other episodes when it is needed again, and compiled to a rule after 3 confirmations and no violation (`chunk only`). No kernel change. Two mistakes in PR 19's recall.soar corrected (imagined walks stopped after one or two moves; proposed operators counted as changes), and its maze numbers replaced. Dyna maze, six goals, 60 episodes, 8 seeds: 146,800 decisions against 303,200 with episodes alone, 12,300 against 47,300 in the second half. Passed: tests/recall.rs (3) and tests/confident_chunks.rs (13). Open: one element is one exact situation; chance outcomes that repeat are compiled; objects.
- 2026-12-24, night UTC (John merged PR 20 through the thread and asked for the big picture, with everything packaged). library/README.md: what each library answers, needs and is set with. Nothing run. Found: attend needs `chunk always` and elements `chunk only`, so they do not go together yet.
- 2026-12-24, night UTC (John: "go ahead with the plan forward. Maybe do this on more than one task", and conventions for tasks generated from English added to the plan). library/ now has all libraries, and library/all.soar loads them with one set of settings; attend works with `chunk only`. tools/confidence/together.py: all parts in one agent and with parts left out, in a maze, a part of John's Workroom and a blocks world, 8 seeds. A model learned from episodes raises the score in all three; elements save decisions and not moves; attend has nothing to do when the reward comes only at the goal. No kernel change. Tests recall and confident_chunks pass. Open: a model that covers new situations (a right model scores 0.93 to 0.94, a learned one 0.29 to 0.74); the libraries read constants on the state, tasks generated from English have objects and relations.
- 2026-12-25 (John: "Why not do b first and then A", then an exploration phase; "you can take your recommended one through these three phases"). library/world.soar: lookahead and recall read objects and relations in the form of World-Conventions. library/models.soar: general model elements, with objects named by their part in the operator, compiled after 3 confirmations. library/explore.soar: when no simulation comes to a reward, go where the model ends. all.soar loads these and leaves out elements and attend. Actions per run of 60 episodes: maze 670 (RL alone 2,032, right model 560), Workroom 773 (2,218, 333), a blocks world generated from English 243 (490; least possible 240). Exploring for 50 moves first is not earned back, except perhaps in the harder blocks world. Kernel: see docs/confidence.md; 1,001 agent files x 2 settings the same as before. All soar-core tests pass; Soar-Lite compiles. Open: decisions (40 to 170 times RL alone), goals many steps away, chance, no small test for the dependency-set fix.
- 2026-12-25, later (John: "you can do more task types than five"). tools/confidence/tasks.py: 41 tasks generated from English (SoarGroup/soar-lean-agents, Rosie teaching), one setup for all, 4 seeds, 20 episodes. Goals reached on average: RL alone 47%, model learned by the agent 73%, right model 84%; 0.37 times the actions of RL alone for each goal, 28 times the decisions (median). library/world.soar reads ^share-relation; library/models.soar names things further away and values; kernel/silent.rs counts the wait of a silent operator by the agent's decisions anywhere (only with the uncertain impasse on, so nothing changes with it off). All soar-core tests pass, with a new one in tests/recall.rs, which found that rules learned with several fixed relations were too general (corrected). Maze and blocks world of together.py: the same within chance. The 1,001 agent files were not rerun. Open: sums, long goals with many ways to lose, decisions.
- 2026-12-25, evening UTC (John: look into the slower blocks-world-hrl and short chunking runs if still relevant). They were: 1.1-1.9x Soar's kernel time on current main. Cause in blocks-world-hrl: every excised justification cleared the list of RL template matches already made into rules, so 957 of 1,177 template rules were built only to be dropped as duplicates. kernel/rltmpl.rs now remembers each match with its rule's number, valid while that rule is there (722M -> 336M instructions). Chunking runs: conditions are shared instead of copied (EConds), placeholder variables are named only when needed, and condition orders are kept by rule shape (mac-look-ahead-numeric kernel 325M -> 222M instructions, Soar 134M). Idle medians of 5: blocks-world-hrl 0.82x / 0.69x (original / world-lean); chunking always on: hierarchical-lookahead 1.00x / 1.28x, mac-look-ahead 1.15x / 1.12x, mac-look-ahead-numeric 1.27x / 1.01x, water-jug-look-ahead-failure-states 1.57x / 1.15x. Passed: families 126/126 and 124/124 same (results-families*-2026-12-25.jsonl); against 9.6.6 chunk 151/152, RL 151/151, explaincmp 120 same / 3 differ / 11 crash Soar, clicmp 836/836 (Soar-Lite 783/783), srccmp 48/48, all at baseline; 5,293 programs and 958 release agent files the same as main; cargo test of soar-core with a new test, tests/rl_templates.rs. Not rerun against 9.6.6: epmem, WMA and SVS sets (covered by the comparison with main). Seen on the way, not changed: `chunk stats` differs from 9.6.6 in 4 of the 152 chunking programs (Disjunction_Merge, Promoted_STI, Repair_NOR_Temporal_Constraint, Repair_Unconnected_RHS_ID), on main too. Left: per-instantiation explanation records and the Rete's fixed cost per WME in very short runs.
- 2026-12-25, evening UTC (John: "then work on sums"). library/models.soar: a number that changes is learned as a sum, a difference, a part's number or a constant, whatever later episodes leave; library/world.soar makes the change. Library only, no kernel change. King frogs 41% -> 84% of goals, lazy 75% -> 84%, stacking 92% -> 98%; the other tasks the same within chance (knight swapping not rerun). New test elements_say_a_sum (it found that the parts were not stored at first). Open: an element cannot say "everything on it", so moves of piles of two or more blocks do not generalize.
- 2026-12-26 (John: "yes" to finding where the decisions go and cutting them; branch claude/project-thread-xs5h2b). 94-99% of the decisions are thinking, mostly impasses that run to their limit of 500 undecided. New: `decide confidence calm 30` (on by default with the uncertain impasse): the variance assumed of an outcome shrinks while nothing surprises the agent, and a surprise brings it back. 40 tasks, 4 seeds: decisions per episode 0.56 times, goals 74% -> 75%; jealous husbands and wives 12% and 5% -> 48% and 51%; sudoku and peg solitaire lose 16 and 12 points. Dice, blackjack, chains and life as before. Two tests in tests/recall.rs set `calm 0`, as they need the same thing simulated often. soar-core tests pass. The agent-file comparison with 9.6.6 was not rerun (the change acts only when RL evidence is tracked).
- 2026-12-27 (John: "yes" to merging PR 27 and looking at sudoku and peg solitaire; branch claude/project-thread-xs5h2b). PR 27 merged. The losses were not from settling too early: with several operators equally good the agent explored among all of them, also the known losers (68 of 75 lost late episodes traced). Now, with the uncertain impasse on, what is clearly worse is not explored. 40 tasks, 4 seeds: goals 77% -> 83% with the learned model, 86% -> 93% with a right one; decisions the same. New test tests/explore_open.rs; soar-core tests pass. Not rerun: knight swapping, IPPC, the agent-file comparison with 9.6.6 (off without the impasse).
- 2026-12-27, later (John: "yes" to merging PR 28, "ok" to looking into survo and traveling salesman; branch claude/project-thread-xs5h2b). PR 28 merged. The learned model lacked the last move of each game, because init-soar empties an episodic memory without a file (as in 9.6.6). New, Soar-Rust only: `epmem --set append memory` keeps it. kernel/silent.rs: an operator thinking brought nothing on is tried again after 1, 2, 4 decisions (was 8, 16, 32), and one that was not reached no longer counts. library/models.soar reads at most the newest 20 episodes each time. 40 tasks, 4 seeds: goals 83% -> 88% with the learned model (traveling salesman 51 -> 94, survo 30 -> 66), 93% with a right one as before; decisions 1.12 times, n-queens, n-kings and n-rooks 2.5 to 3 times. New test tests/epmem_kept.rs; two tests in tests/recall.rs depended on the random seed, with the old kernel too: one has another seed, the one on chance now uses the library's 3 confirmations. All soar-core tests pass. Not rerun: knight swapping, IPPC, the agent-file comparison with 9.6.6 (`append on|off` unchanged; silent.rs acts only with the uncertain impasse).
- 2026-12-27, evening UTC (John: "yes, go for it" to testing whether the selection space and the lookahead combine; branch claude/project-thread-xs5h2b, after PR 29 was merged). 40 tasks, right model, 4 seeds: lookahead alone 93% of goals, soar-library alone 85% (no game in 90 s in 5 tasks), one selection step at each tie 89%, soar-library for 1,000 decisions and then the lookahead 93% with 0.82 times the lookahead's decisions (library/search.soar, tools/confidence/select.py). library/world.soar: a copy of a copy no longer writes into the first one. Found: 13 of the 40 task files say `chunk never`, so learned models were never compiled there; with chunking on they get worse. No kernel change; soar-core tests pass. Not done: the same with a learned model.
- 2026-12-28 (John: "Can you try this on the families? you might need to regenerate them so they can use RL", then "fix the fifteen-puzzle"; branch claude/project-thread-xs5h2b, PR 30). tools/confidence/families.py writes 8 task families again as 29 problems with an end and a reward. Four agents, right model, 28 problems, 4 seeds: RL alone 27% of goals, the lookahead 59%, soar-library 55%, both together 61%. Rust bug fixed (only with the uncertain impasse on): a rejected operator counted as the best next one in an RL value worked out again (kernel/onestep.rs, tests/rejected_next.rs); kenken-4-1 with both 5% -> 96%. The 40 earlier tasks again: the lookahead alone identical in 160 of 160 runs, both together 93.0% (was 93.1%). The families' own agents solve far more with soar-library, since they hold knowledge the English descriptions leave out. The fifteen puzzle's start could not reach its goal; corrected in soar-lean-agents PR 15, merged.
- 2026-12-28, later (John: "I'm confused. The selection library did much better I thought on these problems"; branch claude/project-thread-xs5h2b, PR 30). The families' own agents with an end and a reward (tools/confidence/families_own.py), so that all four agents have the same knowledge: 26 problems, 4 seeds. Goals: RL alone 81%, the lookahead 81%, soar-library 99.6%, both together 99.6%; in 13 problems there is almost nothing to choose, in the other 13 it is 62%, 63%, 99% and 99%. No kernel change; earlier results repeat with the changed scripts (3 tasks checked, one seed). Open: the lookahead makes no move when all imagined walks are longer than its budget; the same with a learned model.
- 2026-12-28, afternoon UTC (John: merge PR 30, and "yes" to a limit on imagined walks; branch claude/project-thread-xs5h2b). PR 30 merged. The limit of 50 moves never held where a model makes the move at once; library/recall.soar corrected, and library/models.soar applies it at half of the decisions, by chance. Kernel (only with the uncertain impasse on): outcomes count as calm only after the first one that is worth something. 40 tasks, 4 seeds: right model 93% as before with 0.92 times the decisions, learned model 88% to 86% (standard error 1.1) with 1.10 times; the families' own eight puzzle 25% to 75%. New tests: tests/walk_limit.rs, nothing_yet_is_no_calm. Three tests in tests/recall.rs depended on the random seed (one failed in 16 of 30 seeds before the change too); they now look for the rule with up to 10 seeds. All soar-core tests pass; chain.py the same. Not rerun: IPPC, knight swapping, blackjack and dice, the agent-file comparison with 9.6.6. Open: the family's fifteen puzzle.
- 2026-12-28, evening UTC (John: merge PR 31, and "yes" to imagined walks that prefer untried moves; branch claude/project-thread-xs5h2b). PR 31 merged. Kernel (only with the uncertain impasse on): `decide confidence spread on`, the default: an imagined walk takes the least tried of equally good operators. 4 seeds: 40 tasks with a right model 93% as before with 0.92 times the decisions, with a learned model 86% to 88%, families' own agents 64% to 69% (their eight puzzle 75% to 100%). The families' fifteen puzzle is won only with walks of 15 moves and 7 minutes. New test tests/walk_spread.rs; all soar-core tests pass; dice, blackjack and chains the same. Not rerun: IPPC, knight swapping, the agent-file comparison with 9.6.6. Open: RL rules for every situation visited fill memory in large spaces.
- 2026-12-28, night UTC (John: merge PR 32, and "yes" to step 1 of the memory proposal, forgetting RL rules that were never updated; branch claude/project-thread-xs5h2b). PR 32 merged. Kernel (only with the uncertain impasse on): `decide confidence forget on`, the default: rules made by templates that were never updated and no longer match are taken out, once there are 4,096; their number, name and starting value stay, and the template makes them again when it matches (kernel/forget.rs). The matches already made into rules are now remembered by a 128-bit hash instead of all their symbols (all agents with templates). Families' fifteen puzzle with walks of 15 moves: the same 19 of 20 games, 1,372 to 513 MB, 181 to 160 s. 40 tasks, 4 seeds: right model 93.4% and 93.5%, learned 87.5% and 87.4%; 298 of 320 runs identical. New test tests/forget.rs; all soar-core tests pass. Not rerun: the families, IPPC, knight swapping, the agent-file comparison with 9.6.6. Open: rules updated once to 0 still fill memory in large spaces.
- 2026-12-29 UTC (John: "I'd like to get a somewhat stable version"; test the settings by removing them; branch claude/project-thread-xs5h2b, after PR 33 was merged). 11 mechanisms taken out one at a time: 40 tasks with a right and a learned model, dice, blackjack, chains, a wrong model, picks.py, both.py (docs/confidence.md, "Each mechanism taken out"). All are needed somewhere; the setting `decide confidence results` can go. No kernel change. tools/confidence/both.py now sets `chunk always`: since library/ was reorganized it ran with `chunk only`, so nothing the substate worked out was learned. Not done: three more seeds without `records` with a learned model. Open: the agent-file comparison with 9.6.6 and IPPC were not rerun since PR 22 and PR 16.
- 2026-12-29, later UTC (John: "ok, do it": merge PR 34, take out the setting `results`, rerun the comparison with 9.6.6 and the planning benchmark, freeze; branch claude/project-thread-xs5h2b). PR 34 merged. `decide confidence results` is gone (its `auto` rule stays). docs/stable.md says what the stable version holds, what is experimental, which checks a change needs, and the results: nothing to fix. Soar 9.6.6 can be built in the container: `git checkout e6d0e90` in SoarGroup/Soar, `pip install swig`, `python3 scons/scons.py -j4 --opt kernel cli sml_python` (1 minute), SOAR966=out. Open: Soar-Lite counts a rule with only `force-learn` as a duplicate of one with only `dont-learn` (both do nothing there); no version number or release yet, that is John's choice.
- 2026-12-29, night UTC (John: merge PR 35, no release; next is generalization; branch claude/project-thread-xs5h2b). PR 35 merged (47b2364 is the stable version). Measured what carries over to another problem of the same kind (docs/confidence.md, "What carries over"): the model does (half the decisions of the first try), RL rules only where the situation had been met before. Fixed: `smem`, `smem --clear` and `smem --export` took the memory for unconnected when only rules had used it (tests/smem_by_rules.rs); 9.6.6 does not. clicmp as before; the other checks of docs/stable.md were not rerun for this.
- 2026-12-29, 03 UTC (John: merge PR 36, then try general RL rules by hand; branch claude/project-thread-xs5h2b). PR 36 merged. Trial of general rules written by hand that only order what imagined walks try first (docs/confidence.md, "General rules by hand"; tools/confidence/general, with the kernel change as a patch, not applied): with another start each try 0.60 times the actions and 0.56 times the decisions of the first try (SE factors 1.19, 1.20), the eight puzzle 28% to 98% of goals; too strong a weight makes it worse. No kernel or library change. Open: general to specific (John: "Maybe try general to specific after we try this?"); a first learner, learn.py, is begun and has no result; waits for John's go-ahead.
- 2026-12-29, 14-16 UTC (John: "yes to both": merge PR 37, go ahead with general to specific; branch claude/project-thread-xs5h2b). PR 37 merged. General rules learned from general to specific by a script outside Soar (docs/confidence.md, "General rules learned"; tools/confidence/general/learn.py): it finds the relation written by hand in 22 of 24 runs of the colour puzzles. No gain within one kind of puzzle. From the five to the eight puzzle with other starts, the first try is won in 8 of 8 runs where a rule was found, in 1 of 8 where none was, and in 1 of 12 without general rules; a rule was found in half of the runs. No gain from Hanoi 4 to 5. No kernel or library change. Open: finding the rule more reliably (evidence from several kinds of puzzles together); doing it inside Soar.
- 2026-12-29, 15-16 UTC (John: "yes" to merging PR 38 and to learning from several kinds of puzzles together, then inside Soar; branch claude/project-thread-xs5h2b). PR 38 merged. After sorting, Hanoi, knights and the five puzzle, 5 tries each, the color relation is found in 8 of 8 runs, and the first try at the eight puzzle is won in 6 of 8 (0 of 8 without general rules, 3 of 8 after the five puzzle alone; docs/confidence.md, "General rules learned"). No kernel or library change yet. One relation in a rule is enough (6 of 8 again), and so are the situations met in the world. Open, for John: how general values are kept inside Soar (RL rules of their own kind, or numbers in semantic memory).
- 2026-12-29, 17 UTC (John: general to specific with the parts Soar-Rust has; then: "this breaks a central rule in Soar that declarative representations of procedural knowledge is never made available in wm by the architecture"). The failed-expectation impasse describes RL rules in working memory (`^rule`, kernel/expect.rs `expect_describe`), and library/attend.soar reads that. Work with it stopped (tools/confidence/general/attend-relations.soar is a record only). Proposed: take the description out of the kernel, and let the agent learn a rule that recognizes what it has tried. Waits for John. Found: at the default margin of 0.1 sorting and the five puzzle never give a failed expectation, as the reward comes only at the goal.
- 2026-12-29, 17-18 UTC (John: "yes" to taking the description of rules out, "that is ok. go ahead" to a learned rule that recognizes what was tried; branch claude/project-thread-xs5h2b). The failed-expectation impasse shows only `^failed`; its chunks leave out operator selection knowledge from the proposal too. library/attend.soar is rewritten: properties of the situation, relations, a chunk that recognizes what was tried. As good as before in attend.py and both.py (operators there have names of their own now); soar-core tests pass; the other checks of docs/stable.md were not rerun. In puzzles with RL alone: no gain with a reward only at the goal; with a reward for each part of the goal, sorting takes 26 actions for 92 in the first four tries (16 seeds); no gain in the five puzzle. Open, for John: whether parts of the goal should give a reward.
- 2026-12-29, 18 UTC (John: yes to a reward for parts of the goal as an optional library; branch claude/project-thread-xs5h2b). library/progress.soar. Fixed: init-soar forgot a noted failure, so a try that ends with it never led to an impasse (only with `decide confidence expectation on`; test in confident_chunks.rs). In 15 puzzles whose goal has several parts, the reward helps rules for each situation some (goals of the first four tries 32% for 21%); general to specific gains in sorting only and does harm in knights, five puzzle, sujiko and suko. soar-core tests pass; the other checks of docs/stable.md were not rerun. Open: general values add to exact ones and mislead where one property does not decide.
- 2026-12-29, 21 UTC (John ended the general-to-specific experiment, then "let's take it out" on the failed-expectation impasse; branch claude/project-thread-xs5h2b). PR 39 cut down to library/progress.soar and the records of the experiments: the changes to the impasse and to library/attend.soar are taken back, as both go from the kernel in a PR of their own (claude/confident-rl-picks).
- 2026-12-29, 19-22 UTC (John reviewed the kernel changes one at a time: "What disturbs me is that the architecture is maintaining memory of task structures that the task cannot directly access"; branch claude/confident-rl-picks, from main). Confident chunking counts a pick as uncertain only if a value is from an RL rule. Taken out of the kernel: held-back chunks and competing operators, one-step records, the judging of the model, silent operators, the failed-expectation impasse with library/attend.soar; settings `expectation`, `records`, `judge`, `agree`. Cost (docs/confidence.md, "What was taken out"): 40 tasks with a right model 89% of goals for 93%, 5 times the decisions; with a learned one 77% for 89%, 3.6 times; long chains are no longer learned. Nearly all from the one-step records. 9.6.6 comparisons as before. PR 39 (branch claude/project-thread-xs5h2b) is cut down to library/progress.soar and the records of the generalization trials. John: merge PR 40, then PR 39; both merged. Planning benchmark afterwards: 0.33 for 0.53.
- 2026-12-29/30, 23-04 UTC (John: do eligibility traces "solve some of the issues", and are Soar's sound; then "make eligibility traces on by default"; branch claude/project-thread-xs5h2b, after PR 41 was merged). Soar 9.6.6's traces and the port's give the same values, with the same two flaws (docs/confidence.md, "Eligibility traces"). New, Soar-Rust only: `rl --set eligibility-trace-mode corrected|soar`; corrected, with the rate 0.8, is the default for Sarsa and Q-learning (GQ(lambda) goes astray with traces, so its default stays 0); `KETRACE=0` (set by the comparison tools) for Soar's. 40 tasks, 2 seeds, goals: RL alone 33% -> 53%, right model 89% -> 97%, learned model 77% -> 89%. Planning benchmark: 0.33 -> 0.40 (standard error of the gain 0.04; the same at 0.9). Worse: walk with a wrong model (regret 0.009 -> 0.066), blackjack and maze a little. Passed: all kernel tests; against 9.6.6 with KETRACE=0: 3,193/3,194, RL 151/151, chunking 151/152, epmem 1,418/1,419, SVS 128/131, explain 120/3/11, XML 3,194/3,194, commands 833/836 (one more than before: the order of attributes in an smem export of 9.6.6, which the build without the new default gives too when rerun). Not rerun: task families, SML and Python checks.
- 2026-12-30, 04-05 UTC (John: PR 42 merged; "ok" to finding out where the planning benchmark loss comes from; branch claude/project-thread-xs5h2b). Diagnosis only, no kernel change: the whole loss comes from the one-step records; counting recent outcomes more wins back up to half of it in a test build (docs/ippc.md, "Where the loss since 2026-12-29 comes from").
- 2026-12-30, 13-16 UTC (John: "Build and test it", recent outcomes count more; branch claude/project-thread-xs5h2b). Built as an RL setting and tested (docs/ippc.md): planning benchmark +0.03 (0.03) with H = 3, -0.02 (0.03) with H = 10, puzzles the same but for tri-peaks solitaire; dice worse with H = 10. John: "keep as an optional setting": `rl --set decay-mode-recency H`, 0 (off) by default. It passed the kernel tests, and with it off the comparison with 9.6.6 is as before.
- 2026-12-30, 17-22 UTC (John: "Regenerate all, PDDL here"; branch claude/project-thread-4cq3c6). All generated test cases made again with the generators of Soar-Lean-Agents main (first PR 46 with library v2.78, then PR 52 with v2.79) by the new `tools/regen/regen.sh`: Rosie (51 agents, 19 with search control, `soar-conv`, WorldSpec paths A and B), English worlds, classic-ai, 67 family variants, PDDL. They equal the files stored there, and worldcheck finds nothing in 584 files. Of the 19 PDDL agents the generator refuses 11: its goal pass has no "not met" test for a relation that an operator removes (a gap for the THOR-Soar project).
  Against files from before 29 December, same kernel: the 40 tasks make the same moves with RL alone (2 seeds) and a right model (4 seeds), as far as the 60 s reach; with a learned model (2 seeds) all but peg solitaire, 95% -> 0% of goals. Its goal is now a count on the task object, and `library/models.soar` held a change of a number to be impossible when its object has no name from the operator. Corrected: 88%, and the other 39 make the same moves as before (tools/confidence/results/regenerated-2026-12-30.txt; 87.2% of goals in all, 89.2% on main; besides peg solitaire the difference is games that did not fit in 60 s on a busier computer).
  Against Soar 9.6.6 (v2.78): families 128/128 with learning off, 126/126 with chunking; with v2.79, without the knight's tour, 124/124 and 122/122; PDDL 24/24 (3 seeds, 10,000 decisions; two problems solved in that), and 8/8 with v2.79. The count of `print --rl` differed in 6 of the family runs: Soar-Rust left out chunks with a numeric preference; corrected (cli/print.rs, tests/print_rl_chunks.rs). Kernel tests pass.
  Small tasks (not generated): chain and picks exactly as before; blackjack 0.0080, dice 0.0044, maze 0.037 regret (5 seeds). `english.py` found no goal with the regenerated blocks world, since the agents now leave the achieved and unachieved marks to the library; its test frame is corrected, and the results are the same with old and new files. Planning benchmark (not generated either): 28 runs (seed 1 of all 18 problems, 10 of seed 2), the same scores and decisions as main's stored run. The RL versions of the families: the same moves with the zips of 7 and 30 December (1 seed, 20 to 30 s a run, without KenKen 5x5 and 6x6; 34 + 34 runs).
  After merging PR 44: kernel tests, five families with chunking (54/54) and seven of the 40 tasks with a learned model (the same moves) again.
  Not rerun: the regression agents, `explain` and XML comparisons (no kernel change but `print --rl`), life.py, together.py, a learned model with seeds 3 and 4.
- 2026-12-30, 18 UTC (John: "yes on both" to the refused `stop` in THOR-Soar and to why 35 of 170 runs differ from Soar; branch claude/project-thread-c14u7z). Fixed: `stop` (and `soar stop`, `ss`, with `--self`) given from a callback while an agent runs in the Python module was refused ("the agent is running"), so THOR-Soar's experiment connector never recorded a success and the run went on to its limit. It now ends the run where Soar 9.6.6 does (tools/bugs/stopincb.py, 60 of 62 cases; left: from the after-all-output event in `run -o N`, and from a RHS function in `run -e N`). 66 THOR-Soar tasks with its internal simulator, seed 1: the same result and number of decisions as 9.6.6 in all. Checks: kernel tests, thorcmp, pycmp gridworld 3/3, directrun, multirun, interrupt, clicmp 831/836 (the five source files missing here). Why runs differ, no fix made: (1) THOR-Soar's connector keeps objects in Python sets ordered by address, so 9.6.6 differs from itself in 37 of 61 tasks run twice; (2) value-join reordering and `multi-attributes --whole-file`, on by default, change the firing order within a wave; (3) a bug since the one-pass loader (1bd1b15): after an `smem` command, or some `soar` settings, before the first `source`, the constants Soar makes at startup have no rank, so conditions are ordered otherwise and rules fire in another order. Open: John's choice on (3); commands other than `stop` from a callback are still refused.
- 2026-12-30, 19 UTC (after the causes of differing THOR-Soar runs were reported; coordinator's go-ahead for this fix). The constants Soar makes at startup are ranked from the start (cli/mod.rs), so an `smem` command or a `soar` setting before the first `source` no longer changes the condition order of the rules, and so the order they fire in: a bug since the one-pass loader (1bd1b15). Test: tests/source_keeps.rs `commands_before_source_keep_firing_order`, which fails without the fix. Checks: kernel tests, thorcmp, pycmp gridworld 3/3, clicmp 831/836 (the five source files missing here). 10 THOR-Soar tasks, 25 decisions, trace 5, speed settings off: the first 5,700 to 12,400 lines are identical to 9.6.6. Also fixed: `concat`, `make-constant-symbol`, `string` and `strlen` get an identifier by its name, as in 9.6.6 (`concat` gave `#ID964` for `D73`, `string` and `strlen` gave nothing); test: tests/id_names_in_functions.rs. With both fixes, 9.6.6's and Soar-Rust's traces of the 10 tasks have the same lines but for their order and identifier numbers, except: (1) 9.6.6's warning "WME added and removed in same phase", which Soar-Rust never prints; (2) 9.6.6's last "Interrupt received."; (3) in the two slice tasks one rule (elaborations*state*accessible*on-no) fires and retracts again in Soar-Rust (2 and 18 times; cause in the next entry). The first difference in order is in a semantic memory retrieval, whose order need not match (2026-12-09). Also open: `chunk --stats` is refused, where 9.6.6 prints the summary; a rule whose new identifier is only an argument of a function (`(<s> ^w (concat a <new>)) (<new> ^p 1)`) is accepted, where 9.6.6 refuses it as ungrounded.
- 2026-12-30, 19-20 UTC (checks of PR 44 before review). Regression agents, `trace 3`, against 9.6.6: in scope 3,193/3,194, episodic memory and activation 1,418/1,419, RL 151/151, chunking 151/152, SVS 131/131 (each in its own process). The three were known. testFactorization also differed in some batch runs, with main (3 of 8) as with PR 44 (2 of 8), and never by itself. Task families: 128/128 the same with learning off, 126/126 with chunking; kernel time 0.72 and 0.82 times 9.6.6's, with other work running. Why elaborations*state*accessible*on-no fires more in Soar-Rust: a 9.6.6 defect that neither soar-lean nor Soar-Rust copies. In `(state <s> ^top-state <s>)` the state is also a value, so `collect_root_variables` finds no root; the fallback in production_reorder.cpp then marks `<s>` with the same tc number that means "bound", so a negated condition that needs only `<s>` costs 1 and is placed first, before the state. There it is tested against every state: `sp {t (state <s> ^top <s> ^w <w>) (<w> ^o <x>) -(<s> ^foo bar) --> (<x> ^acc true)}` gets `(<s> -^foo bar)` first (`print --internal`). In a substate the rule then misses matches it should have. Two of THOR-Soar's rules are ordered so (also elaborate*init-thor-soar*flags*desired). Six others differ only in the order of positive conditions. John: "Leave it out"; listed in docs/gaps-vs-9.6.6.md.
- 2026-12-30/31, 23-01 UTC (John: "ok, rerun the regeneration"; branch claude/project-thread-4cq3c6, after PR 45 was merged). Soar-Lean-Agents main at 901090e (PRs 55 to 58, library v2.82): the generator now makes all 19 PDDL agents. `regen.sh`: all other files as stored, 595 files without a violation. PDDL against Soar 9.6.6: 57/57 the same (3 seeds, 10,000 decisions, library v2.81; v2.82 changes only Thor files), and 10/10 with 60,000 decisions (seed 1; not Grid, Logistics, Movie and Mprime). Solved with valid plans: Blocksworld-3ops 1 and 2, Ferry 1, Mystery 1, and Blocksworld-4ops 1 and 3 (over 10,000 decisions). The PDDL problems are now on main there, without the agents, so `tools/regen/pddl.py` lists the problems itself. Their converter differs from our merged copy in one place that no convertible domain reaches (type names) and gives the same 19 agents.
- 2026-12-31, 00-01 UTC (John: "let's make the change to smem (not epmem) to support better chunking"; branch claude/project-thread-tq335h). Found first: retrievals already backtrace to their cues, in Soar-Rust and in Soar (tried on 9.6.5 from PyPI; the 9.6.6 zip was not at hand). What was missing: which memory a cue names, and a math query's contents. `chunk smem-cue-tests`, on by default (kernel/smem.rs `smem_cue_links`, kernel/chunk.rs `ebc_arch_identities_linked`), adds `@ N` or `@-` tests and the math elements to the retrieval's stand-in instantiation; Soar's own constraint passing carries them to the superstate condition. `memory_tests_early` puts a chunk's `@` conditions right after their identifier is bound: Soar's order counts them for nothing, and arithmetic-smem (SoarGroup/Agents 21c780b) then ran out of memory. That agent, `chunk always`: 9.6.5 crashes within 40 decisions at a 6 GB limit, Soar-Rust before ran out of memory too, now the same 165 decisions as with learning off (it stops there by itself in both). tools/smemcue: the map of graph-search-smem (which stops at its first recall in 9.6) with a simpler search: 125 recalls and 352 decisions without chunks, 21 and 248 with (add-ltm-links on), same places; with the setting off, stuck on the first leg. Tests: tests/smem_cue_chunks.rs. Checks: 1,956 cmcsoar programs that use smem or chunking, 60 decisions, `chunk always`: with the setting off all the same as the build before, with it on 33 differ: 29 only in the `@` tests of their chunks, 4 also in the order in which one wave's new identifiers were made (same contents); with `chunk never` all the same. The arithmetic families' three smem variants learn the same chunks as before. Not rerun: the comparisons with 9.6.6 itself, the 40 tasks, the planning benchmark. Epmem is not changed. Later the same evening (John: "yes"): `chunk add-ltm-links` is on by default, KLTMLINKS=0 for Soar's off (set by the comparison tools). The same 1,956 programs against the build before: same with it off and with `chunk never`; with it on 26 differ, all only in links (`link-stm-to-ltm` actions and the `(@N)` they give).
- 2026-12-31, 02 UTC (John: "yes, do that", on the episode links found while answering his questions on chunking over epmem; branch claude/project-thread-tq335h). When an object linked to `@1` gives way to one linked to `@2` under the same attribute between two episodes, the later episodes showed `@1`. Soar 9.6.6 (built from e6d0e90) does the same: the new element takes over the stored edge, whose link is set only when an interval opens. 9.6.5 loses the element instead. Corrected here, as a difference on purpose (docs/gaps-vs-9.6.6.md): `EEdge::relink` starts a new interval with the new link, and `EEdge::spans` joins such intervals for queries, so matching is unchanged. The file format is the same. Tests: tests/epmem_links.rs. Checks: 1,026 cmcsoar programs that use epmem, trace 3, working memory and their first 40 episodes: all the same as the build before; against 9.6.6 738/739 (the known order of WMA activation lines) and the two-agent file programs 25/25. Not changed: an object that stays in place and gets a link, or another one, keeps the old link in later episodes, as in 9.6.6 (cmcsoar's epltichange programs rest on it).
- 2026-12-31, 02 UTC (John: "let's give it a try", on chunks only over certain recalls, as RL's confident chunking does for picks; branch claude/project-thread-tq335h). `chunk allow-opaque confident`, off by default (README.md). A recall's stand-in instantiation is marked `ltm_unsure`, the mark follows justifications as `tested_ltm` does, and a rule that rests on one stays a justification; nothing else is kept. `SMem::only_match` looks for a second match, only with the setting on and in substates. Tests: tests/sure_recalls.rs (20 kinds of command). Checks: 3,238 cmcsoar programs, 60 decisions, `chunk always`: with `on` and with `off` all the same as main; with `confident`, the 2,891 with nothing refused are the same as with `on`. Measured:
  1. blocks-world-epmem (Tasks/Families, original; the agent asks episodic memory what a move led to), seeds 1 to 10, `chunk always`: never finishes within 5,000 decisions with `on` (seeds 1 to 3 within 3,000 on 9.6.6 too: its chunks hold "unknown" for good), finishes in every run with `confident`, in the 82 to 430 decisions it takes without chunking. It learns no chunks then.
  2. arithmetic-smem, -learn, -chunk, count-add-smem, SoarGroup/Agents arithmetic-smem and the map walk: nothing refused, the same decisions as with `on`.
  3. tools/surerecalls/ask.py, 200 questions, 10 seeds, wrong answers with `on` and `confident`: several memories of a kind 31% and 0%; memories added 50% and 47%; partial matches 63% and 39%; the newest episode in a changing world 75% and 60%, in one that does not change 46% and 0%; one memory each, or episodes by number, 0% and 0%. Without chunks (or with `off`) 0%.
  So it takes out what is wrong when the chunk is made, and not what goes out of date later. 9.6.6 (e6d0e90) learned chunks over recalls with `allow-opaque off` too in two small agents; not looked into.
- 2026-12-31, 03-06 UTC (John: "Let's take the current ones you have and do full reruns including regeneration of the generator and the tasks if necessary"; branch claude/project-thread-4cq3c6). Everything rerun with main at c99a015 (PRs 47 and 48) and Soar-Lean-Agents 27ee1ec (library v2.83, generators of 2026-12-30b). Raw output: tools/confidence/results/overnight-2026-12-31.txt; table: docs/stable.md.
  1. Regenerated with tools/regen/regen.sh: all files equal to the stored ones, 19 of 19 PDDL agents, 595 files without a violation.
  2. Against 9.6.6 nothing new: in scope 3,194/3,194, episodic memory and activation 1,418/1,419, RL 151/151, chunking 151/152, SVS 131/131, commands 834/836 (memory size), `explain` 120 the same, 3 known, 11 where 9.6.6 crashes, XML 3,194/3,194, families 128/128 and 126/126, PDDL 57/57.
  3. PRs 47 and 48 change nothing in the learning tasks: the 40 tasks make the same moves as before (RL alone, right and learned model, 4 seeds: 50.2%, 95.4%, 90.5% of goals), the planning benchmark has the same scores and decisions in all 54 runs, life.py and together.py give the same with the binary from before.
  4. Corrected in library/: a learned model could get the agent stuck until it had 100 states (together.py, maze: no episode finished; since the sums of 2026-12-25). An element seen once says both `y becomes 2` and `y goes down by 1`; where y is 2 already, the first changes nothing, and the imagined operator never ended. models.soar now passes over what would leave a number as it is, and lookahead.soar gives up an imagined state in which nothing can be done. Maze: 100% of goals, 639 (18) moves in 60 episodes (670 (22) on 2026-12-25). The 40 tasks: 148 of 160 runs with a learned model unchanged, goals 90.15% (difference -0.35, standard error 0.38); all with a right model unchanged. together.py also failed at once, for a missing comma (since 2026-12-29).
  5. (Corrected later that day, see the next entry.) water-jug-rl solves its first try more slowly with eligibility traces (on by default): 35 of 40 seeds within 3,000 decisions, median 616, against 40 of 40 and 86 with `KETRACE=0` or 9.6.6; from about the tenth try on it is a little faster. The other family agents do not differ in this way. The task gives -1 whenever both jugs are empty, which traces pass back to the moves before; that this is the cause is a guess.
  6. Open: blocks world of together.py with a learned model, 8 seeds: 51% of goals (score 0.49 (0.11)), 84% (0.82 (0.07)) with library and kernel from just before the hidden memory was taken out (894a2fe). Runs differ a lot: some hardly ever reach a goal.
  7. Open: peg solitaire with a learned model runs out of memory (3.5 GB) in 1 of 16 seeds, 2 of 16 with the corrected library: a compiled rule with many `^on` and `^clear` conditions that nothing ties together, so its matches multiply.
- 2026-12-31, 14 UTC (John: the three open problems of the overnight reruns one at a time, "So 1 first"; same branch and PR). Problem 1, water-jug-rl slow with eligibility traces: the rule that a loss is passed back only as far as no other operator would have done better held for Q-learning alone, and the family agents use Sarsa, Soar's default, for which the traces had never been measured. It holds for both now (kernel/rl.rs; test in tests/rl_corrected_traces.rs). First try: median 824 decisions before, 127 now, 122 without traces (200 seeds); 15 tries in all 2,636, 448 and 921. The missionaries agent never solved its problem with traces, 25% now, 16% without; 40 tasks with Sarsa 49.5%, 51.4%, 35.2%. Left: 3% of first tries still take over 3,000 decisions, and blocks-world-hrl takes 25% more decisions with traces than without (numbers: docs/confidence.md, "Sarsa"). Q-learning unchanged. Checks: kernel tests, RL agents against 9.6.6 151/151, commands 833/836 (memory size twice, and the order of two attributes in a saved agent, which last night's binary now gives too).
- 2026-12-31, 15-18 UTC (John: "approve pr 49", merged; then problem 2 of the three; branch claude/project-thread-4cq3c6). Blocks world of together.py with a learned model, 51% of goals. Cause: models.soar compiles an element after 3 confirmations, and compiled rules can't be taken back or checked, as the model is only looked at in the impasse that they avoid. In 5 of 8 runs the agent had compiled "a move only moves" before it saw a block break. The version before 2026-12-29 has the same fault, and met it in 1 of 8 runs. Corrected in library/models.soar only (docs/confidence.md, "Compiled too early"): 88% of goals, maze, Workroom and the 40 tasks as before (goals 89.8%, difference -0.4, standard error 1.0; the computer was slower this time, and with both versions run one after the other the slowest tasks finish as many tries). english.py: 85 (3) moves, 82 (1) before. Checks: kernel tests. No kernel change.
  Left: one of the 8 runs stays at half of the goals; in the Workroom some runs keep a model that is often wrong (4 of 8); peg solitaire seed 3 still runs out of memory (problem 3).
- 2026-12-31, 14 UTC (John: a manual for the release of 1 January, a companion to the Soar Manual with the extensions, corrections, installing and interfacing; branch claude/project-thread-th6m50). docs/manual/soar-rust-manual.md, a draft, from main at c99a015. Settings, defaults and environment variables were read from a build; its Python example runs in-process and, against soar-sml, with Soar 9.6.5's client. Found: Soar's client lists a command again after a status is added to it, the in-process module does not. No code change. Open: sections marked [MAY CHANGE]; `library/` is not in the release archives.
- 2026-12-31, 14 UTC (John: the libraries go in the release and not in the manual; short documents for the libraries, existing and new, and for the conventions; branch claude/project-thread-th6m50). docs/manual/libraries.md: the Soar library of Soar-Lean-Agents (v2.84 candidate) and `library/`, with when to use each, flags, weaknesses and what is new. docs/manual/conventions.md: each level of World-Conventions v8, what is new since 21 November, and what may be missing. The Soar-Rust build scripts put `library/` and the three documents (as `docs/`) in the archives. Checked: the flags and defaults against the rules, the row counts against the specification; a Linux archive was built (without PGO) and its `library/all.soar` loads (237 rules); soar-library and Thor-Soar load in Soar-Rust (910 and 833 rules). Not tried: the Windows build. Maven Central answered 429 (too many requests) for the chart jars, which stops the build scripts without a message; the copies at maven-central.storage.googleapis.com work.
- 2026-12-31, 15 UTC (John: "Yes" to keeping each guide with what it describes; he releases the library and the conventions on 1 January too; branch claude/project-thread-th6m50). The entry above changes: docs/manual/learning-library.md covers `library/` only; the guides to the Soar library and to the conventions go to Soar-Lean-Agents (Soar/docs/Soar-Library-Guide.md, Conventions/Conventions-Guide.md), brought up to library v2.85 and 728 rows. New tools/release/docs.sh, used by both build scripts, copies them from a checkout of Soar-Lean-Agents (`SOAR_LEAN_AGENTS`, by default the folder next to this one) and warns when they are not there. A Linux archive built this way holds all four documents.
- 2026-12-31, 18 UTC (John: "approve both of them", PRs 50 and 51; branch claude/project-thread-th6m50). PR 50 merged after PRs 49 and 51 (conflicts only in this log). The manual and the learning-library guide brought up to date with those two: eligibility traces with Sarsa, the blocks world with a learned model, and limits of the learned model's rules. No release built. 19 UTC (John: the release is 0.1.0, dated 1 January 2027; the substate fault of PR 53 is a 9.6.6 defect to leave out): version, date and that correction are in the manual.
- 2026-12-31, 18-19 UTC (John: "approve both of them.", PR 51 merged; then problem 3 of the three; branch claude/project-thread-4cq3c6). Peg solitaire with a learned model ran out of memory (3.5 GB) in 2 of 16 runs. Cause, not the one guessed in the entry of the night (a rule with untied conditions): compiled rules that predict the same fact each added a relation to the imagined world, and the next imagined move matched every copy. Corrected in library/world.soar (docs/confidence.md, "Equal facts in an imagined world"): equal predictions of one or two arguments make one relation. All 16 runs finish, 86% of games won as in the 14 that finished before. Blocks world 87%, maze the same, Workroom 89% in 16 runs, 40 tasks 91.3% (89.8%). Test: tests/recall.rs `equal_predictions_make_one_relation`, which fails with the old library.
  Kernel fault found on the way (kernel/decide.rs, decide_non_context_slots): when a value leaves a slot and that ends a substate which also supported another value of the same slot, the slot was not decided again, an element was left without support, and the kernel could loop for ever. The order is Soar 9.6.6's (read in its source, not reproduced there), so a defect that Soar-Rust had copied; now left out. John agreed that it is a Soar 9.6.6 defect (manual, 7.1). A long run hung before and finishes now; no small test shows it. Against 9.6.6: 3,193/3,194 (testNegQuery, as accepted; the kernel before gives it too), chunking 151/152, epmem 1,418/1,419, RL 151/151, SVS 131/131, commands 834/836, XML 3,194/3,194, as before.
  Left: relations with three arguments are still added one for each match; in the Workroom some runs loop between taking the drill and putting it down until the move limit, also before this change (next entry).
- 2026-12-31, 21 UTC (John: update `help`, list `allow-uncertain-operators` in `chunk ?`, [MAY CHANGE] to [EXPERIMENTAL] in the manual, define "nothing left to do" and the budget of section 6.3; branch claude/project-thread-th6m50). New cli/help_rust.rs: pages for `levels`, `rete` and `snapshot` (also `levels ?` and so on), a section "In Soar-Rust" at the end of Soar's pages where a command has more or other settings here (decide, epmem, rl, production, smem, stats, load), and `help chunk` changed where Soar's page calls settings disabled that work. `chunk ?` shows on, off and confident for allow-opaque and allow-uncertain-operators. `KHELP=0` gives Soar's text; tools/clicmp.py sets it. Not rerun: the comparison with 9.6.6. The two endings of an uncertain impasse were tried in small agents (budget 5; no rules for the substate).
- 2026-12-31, 19-22 UTC (John: "merge 52 and 53", merged; and for the two open points of problem 3, "Both, if the tests pass", chosen on a card; branch claude/project-thread-4cq3c6). (1) Relations with three arguments predicted twice are one relation (library/world.soar; test extended, fails with the old library). (2) Workroom loops, two causes. The learned model did not keep which place `the at` is; one rule in library/models.soar adds it: 95% of goals in 16 runs (89%). And values that are means of hundreds of outcomes hardly fall, so moves in a circle hold each other up: `decay-mode-recency 3` ends that (98%), but takes tower of Hanoi with 5 disks from 75% to 32% of goals, so it stays out. Blocks world, maze, peg solitaire and the 40 tasks (seed 1) make the same moves as before. No kernel change. Checks: kernel tests. Raw: tools/confidence/results/places-2026-12-31.txt.
  Left: 2 of the 16 Workroom runs still circle at times with a right model.
- 2026-12-31, 21-22 UTC (John: "can you implement save rete-network and load rete-network; and stats --memory and stats --rete; and chunk --stats"; branch claude/project-thread-nmu983). All done, also `stats --learning`. New kernel/retefile.rs (Soar 9.6.6's file format) and cli/retenet.rs; differences on purpose in docs/gaps-vs-9.6.6.md and the manual (7.2, 8.1, 8.4). The manual and `help` are brought up to date.
  Checks, with Soar 9.6.6 built from its source (e6d0e90): 301 rule files of Soar's tests and tools/, saved by each program and loaded by each, without chunking and with `chunk always`. In all of them both programs print the same rules, `stats --rete` and `trace 3` of 25 decisions from the same file, but for `:interrupt`, RL rules that templates make a second time (Soar 9.6.6 in 5 agents, Soar-Rust in 1, cues.soar, from Soar's file), 9.6.6's message on leaked identifiers, and differences there are without a file too. One, testGDSBug1011 with `chunk always`, ends in neither program within 25 s, with or without a file. The files hold the same network in 264 without chunking and 243 with it; elsewhere only digits of numbers, a `state` test or the order of conditions differs, as before in the network. 150,000 damaged files: no crash. tests/rete_file.rs, tools/cli/rust/r04-retenet.txt (28/28). tools/clicmp.py: 857/864, the 7 others known (5 source files missing here, 2 memory sizes of smem). An agent that sources its rules does as with main (1,020 files, 15 decisions).
  Corrected on the way: `\"` in a documentation string ended it and the rule was refused; variables of RL rules made by a template were printed as `<<s1>>`; `chunk stats` did not set the number of fired rules back at `init-soar`.
  Found, not changed: `(state <s> ^foo <x>) (state <x> ^bar 1)` asks that `<x>` is a state here; 9.6.6 drops that test.
  Then the wider checks against Soar 9.6.6 (cmcsoar release and families from SoarGroup/soar-lean-agents). In scope 3,193/3,194 (testNegQuery, as accepted), epmem and WMA 1,418/1,419, RL 151/151, SVS 131/131, chunking 151/152, `chunk stats` 147/152 (the counts of 4 programs, known since 22 December, and the chunking one), `explain` 120 the same, 3 known, 11 where 9.6.6 crashes: all as before. 883 of the cmcsoar programs saved and loaded by both kernels: the same but for 14 of dupwme that differ without a file too, and rest_repair_unrooted (9.6.6's message on leaked identifiers at `init-soar`).
  Families: 128/128 with learning off (kernel time 0.92 of Soar's, peak memory 0.92), 125/126 with `chunk always` (0.93, 0.97; tools/bench/results-families-2026-12-31.jsonl, results-families-chunk-2026-12-31.jsonl). The one is towers-of-hanoi-mea, second episode with seed 2: 109 decisions, 9.6.6 has 110. Main does the same. It comes from the correction of PR 53 (the slot decided again when a substate goes), whose checks did not include the families: with Soar's order put back in a trial build it is 110 with the same firings. So it is a difference on purpose, and the first program known to show that defect.
- 2026-12-31, 22-23 UTC (John, on the slow slice-apple run of Thor-Soar: "can you put into the architecture some smarts so the value-joins don't happen in situations such as this?"; branch claude/project-thread-0fwqye). The rule thor-soar*elaborate*operator*unacheived-desired (library v2.86) had `(<desired-object> ^object-handle <handle>)` joined by value before `(<desired> ^object <desired-object>)`, because `object` is declared with 70 values: each handle was joined with the desired objects of all operators. No fixed rule for when to place a value join was good over the 168 task agents tried (only for identifiers, only for variable attributes, not between equal attributes): each lost most of the gain or kept the loss, as it depends on working memory. So the join itself chooses (kernel/rete.rs, "guarded value joins"): when a later condition links the new identifier to a bound one, the join passes down only linked identifiers, found from the shorter of the two sides for each token; a `Kind::Guard` entry in the link's alpha memory, after the nodes below the join and before those above, passes down what was held back when a link is added. Rules with `rete value-joins off` get no guard, so their network is as before.
  Results: that task in AI2-THOR (no vision, seed 1, 105 decisions): 111.9 s of kernel time before, 2.4 s now, 5.5 s with value joins off, the same firings and wme changes. Tokens made over the 168 agents (learning off), geometric mean against value joins off: 0.94 before, 0.86 now. kenken-6-2 (world-lean) 2.4 s with them off, 5.0 s before, 1.8 s now. Old and new give the same trace in 171 agents with value joins on (`trace 1`) and off (`trace 3`), and with `chunk always` (`trace 1`), but for BW-Op-Subgoal-RL with them off, which ends in neither within 20 s. Not compared with Soar 9.6.6 again. tests/rete_value_guard.rs: 400 random programs, the same matches after each change of working memory as without value joins; three faults put in on purpose were each found.
  Not changed: a value join whose identifier no bound identifier links yet has no guard. `cnp_left` and `cn_left` still look for a conjunctive negation's token through the node's whole list, where Soar 9.6.6 uses its hash table. tests/rete_file.rs a_loaded_agent_does_the_same fails without the `soar-rust` feature, on main too.
- 2026-12-31, 23-24 UTC (John: "you might as well do the negation as well"; branch claude/project-thread-0fwqye, after PR 57 was merged). The tokens of conjunctive-negation nodes are in the token table, keyed by parent and element as in Soar 9.6.6 (kernel/rete.rs, cn_key, cn_find), so `cnp_left` and `cn_left` no longer go through the node's whole list. A rule with a `-{ }` over 8,000 items: 0.41 s before, 0.17 s now. No gain in the slice-apple run (600 decisions, library v2.86: 22.9 s of kernel time before and after), where PR 57 had already made the lists short. Same traces before and after in 170 agents, with value joins on and off and learning off and always; BW-Op-Subgoal-RL with `chunk always` takes over 15 s in both and was not compared. tests/rete_value_guard.rs also checks its random programs against the model network (rete.rs).
- 2027-01-01, 02 UTC (John: "yes, do the manual update", for the commands of PR 55; branch claude/project-thread-th6m50). Manual: new sections 4.8 (`stats --rete`, `stats --memory`, `chunk --stats`) and 4.9 (Rete files: what they hold, what loading keeps, when saving is refused). `help` for save, load, stats and debug. Measured on 20,000 generated rules: loading a Rete file takes 0.8 s, the same rules as text 0.5 s.
- 2027-01-01, 18 UTC (John: "why is load-rete slower", branch claude/project-thread-th6m50). Profiled with 20,000 generated rules. `load rete-network`, 0.72 s: reading the file 0.06, making conditions and text of each rule again 0.24, parsing that text 0.18, building the network and storing the rules 0.25. As text: 0.48 s. Soar 9.6.5 (pip): 0.12 s from the Rete file, 0.32 s as text. To be faster: hand the rebuilt rule on without text and parsing (estimate 0.4 s), and build the nodes straight from the file, with the text made only when it is asked for (estimate 0.15 to 0.2 s; not tried).
- 2027-01-01, 18 UTC (coordinated with the Soar Debugger project: its 0.3.0 comes out with 0.1.0 and reads the version from the program and the first line of README.txt). VERSION, the two release READMEs and README.md say 0.1.0; GUIDE-rust.txt has a list of changes and the seventh default that differs (eligibility traces). Compared with the 0.0.8 archive on one agent: `snapshot` and the output of the commands the debugger uses are the same but for new lines in `chunk ?`, `rl`, `help`, and `chunk stats`, which printed nothing in 0.0.8. No release built.
- 2027-01-01, 18 UTC (John: "merge 59 - let's go with 1, and come back after this release"; branch claude/project-thread-th6m50). PR 59 merged. `load rete-network` no longer writes each rule as text and parses it: cli/retenet.rs `plain_rule` makes the actions and the text directly, and leaves rules with function calls, templates, evidence and rare tests to the parser. 20,000 generated rules: 0.43 s (0.72 before; as text 0.48). Checks: 472,114 rules in the files of 2,925 programs, without chunking and after runs with `chunk always`: text, actions, notes and constants the same both ways (86% go the new way). 30,000 damaged files: no crash; two batches ran on without end in a damaged program that 0.0.8 and Soar 9.6.5 do not end either.
  Later, after 0.1.0: nodes straight from the file (John: "come back after this release"). Also for then, from the Soar Debugger project: `matches justify1` says "Production not found" (also in 0.0.8), where Soar 9.6.5 prints the matches.
- 2027-01-01, 19 UTC (John: merge PR 60, "How about update of the soar-rust manual"; branch claude/project-thread-th6m50). PR 60 merged (02343c6). Final comparison for 0.1.0 with Soar 9.6.6 built from its source (e6d0e90): core 3,193/3,194 (testNegQuery, as accepted; the same when run alone), epmem and WMA 1,418/1,419, RL 151/151, chunking 151/152, SVS 131/131, XML trace 3,194/3,194 (IDNORM=1), clicmp 862/864 (smem's memory usage twice), `explain` 120, 3 known, 11 where 9.6.6 crashes. Families on the Python module of the Linux archive: 128/128 with learning off (kernel time 0.78), 125/126 with `chunk always` (0.81; towers-of-hanoi-mea, as known). families.py now turns eligibility traces off; without that the RL families differ (the first pass; rerun with them off in the files named notraces). Not rerun: the PDDL agents and THOR-Soar. The manual is no longer marked as a draft, and its appendix B has these results. Both 0.1.0 archives built and not published; the Windows one was not run.
- 2027-01-01, 21 UTC (John: "do what you can"; branch claude/project-thread-th6m50). The two guides are in a pull request on Soar-Lean-Agents (number 68). Release 0.1.0 put in releases/ in a pull request that waits for John's word. The archives are the ones of 19 UTC, built from the program at 02343c6 with the manual of PR 61.
