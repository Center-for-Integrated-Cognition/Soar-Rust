# Episodic memory: checks, fixes and experimental extensions for action-model learning

For the Soar-Lite-Rust repository (Soar-Rust build). Written 14 December 2026 by Claude,
supervised by John E. Laird, from the action-model-learning work (folder *Action and Model
Learning*, pinned to Soar-Lite-Rust commit `41dcb0d`).

**Ground rule for every item below: with its new setting at its default, behaviour, results and
timing are unchanged.** Existing tests must pass unmodified, and an agent that does not use a
new setting must produce identical traces and episodic-memory results. New settings go through
`epmem --set` (and `epmem` with no arguments must list them); new command attributes go on the
`^epmem.command` link. Where an item touches matching or retrieval code, keep the Lean-faithful
path as the default code path and put the new behaviour behind the setting.

## Why: what the application needs

An agent stores an episode every decision (`trigger dc`). To predict the result of an action it
is about to take (Xu and Laird 2010), it queries for the most similar earlier episode in which
it took the same action, retrieves the episode after it, takes the differences, and maps them
onto the present state by analogy. The cue holds the action and the relations within one or two
links of its arguments: typically 10 to 80 cue elements, in worlds of 20 to 300 objects and
relations, over hundreds to thousands of episodes.

The agent library is `agents/lib/action-model.soar` in the action-model folder; `aml learn`
runs it (see that folder's README). Measured problems, each traced to episodic memory:

| Problem | Measured | Item |
|---|---|---|
| Turning learning off also stops retrieval. | Found in the replication runner. | C2 |
| A query cannot require the action and its argument types to match; the best partial match often has another action. The library prohibits and re-queries. | In the Workroom, up to 10 re-queries per prediction (capped); one 48-action run made 77 repeat queries. | E1 |
| Graph matching is needed for relational retrieval, but can run for minutes on one query. | Breaking blocks: exact predictions 0.91 with graph-match on, 0.57 off. Workroom, cue order 2 (about 80 cue elements): one query did not finish in 10 minutes. | E2 |
| Episodic memory ranks by counting matched cue elements; the method assumes the largest consistent match. | Workroom: the library's predictions are right 0.62 of the time late in a run, a reference implementation using consistent matching 0.74, on the same transitions. | E3 |
| A retrieval installs the whole episode; the method then needs a second whole episode (`next`) and compares them in rules. | Workroom: about 1,100 elements per retrieved episode, 620,000 working-memory changes in 381 decisions, about 27 ms per decision. | E4 |
| Only one result per query; Xu and Laird (2011) combine several retrievals, and disagreement among them is a useful signal. | Library cannot do it without repeated prohibit-and-query. | E4, E5 |
| The action of a decision is often not in its episode (see C1). | The library copies each action onto the state as `^action-taken`. | C1, E6 |

## Checks (possible divergences from CSoar 9.6.6)

Please check each against CSoar 9.6.6 and the Lean spec. Fix if divergent; otherwise record the
behaviour in the documentation.

### C1. The selected operator and episode storage

Observed: in a probe agent whose operator stays selected, the episode holds `^operator <id>`
(selected) and `^operator* <id>` (acceptable). In the action-model agents, the operator that
issues an output command is proposed only while there is no command, so its proposal retracts
during its own application; the episode stored in that decision's output phase then holds the
acceptable preferences (`^operator*`) but no selected `^operator`. Check:

1. Is the selected operator's WME removed as soon as its acceptable preference retracts in the
   application phase, or at the next decision phase, in CSoar 9.6.6? Does Soar-Rust do the
   same?
2. Does CSoar 9.6.6 store the episode before or after that removal?

A smaller probe points at the cause, which is in the decision cycle rather than in
episodic memory: in Soar-Rust, an operator whose proposal retracts during its own application
is removed at once, so rules that test it stop firing in the rest of that application phase.

```
sp {init (state <s> ^superstate nil) --> (<s> ^items <i> ^dest <d>) (<i> ^item 1 2 3)}
sp {prop (state <s> ^superstate nil -^go) --> (<s> ^operator <o> + =) (<o> ^name start)}
sp {apply-start (state <s> ^operator.name start) --> (<s> ^go true)}
sp {copy (state <s> ^operator <o> ^go true ^items.item <x> ^dest <d>) --> (<d> ^copy <x>)}
run 2
print D1
```

Soar-Rust: `copy` never fires (3 rules fired: init, prop, apply-start); D1 has no `^copy`.
If `prop` instead tests something `apply-start` does not change, `copy` fires for every item.
Check what CSoar 9.6.6 does: if there the selected operator stays until the next decision
phase (so `copy` fires and the episode stored in that decision's output phase holds the
operator), this is a divergence to fix, and E6 below becomes unnecessary.

### C2. Retrieval should not depend on learning

Observed: with `epmem --set learning off`, `^epmem.command ^retrieve N` gets no result: in Soar
9.6, and in Soar-Rust, `learning` is the module's on/off switch, so no command is processed.
Storage and retrieval are different things: an agent may want to stop storing (or the
experimenter may) and still retrieve what is stored. **Change (architecture):** make storage and
retrieval independent, keeping CSoar's behaviour by default. For example a new setting
`epmem --set retrieval on|off|with-learning` (default `with-learning`, today's behaviour); with
`on`, commands are processed whatever `learning` is. Alternatively `learning` controls storage
only, behind a compatibility setting. (`trigger none` already stops storage and keeps
retrieval; document it in `help epmem` either way.)

Note on our side: the replication runner turned learning off only to fix the store at the
first L transitions; the agent's `^before` bound already does that, so the agent will leave
learning on. That is a change to our runner, not to Soar.

### C3. Attribute `a1` becomes `A1`

Observed: `sp {p (state <s> ^superstate nil) --> (<s> ^a1 x ^b2 y)}` creates `^|A1| x ^|B2| y`;
`(<s> ^a1 x)` and `(<s> ^A1 x)` both match it; `print` shows `^|A1|`. A token of one letter and
digits is being taken as an identifier name and upper-cased. Check what CSoar 9.6.6 does with
such a token in an attribute or value position (an error, or the constant `a1`), and do the
same. (We have renamed nothing; rules still match.)

## Experimental extensions (each off by default)

### E1. Required parts of a cue

**Need.** The library needs "the best match among episodes whose `^action-taken` has this
action, with arguments of these types". Today the best partial match wins whatever it lacks.

**Proposal.** A new command attribute `^require <n>`, where `<n>` is an identifier inside the
`^query` cue. An episode is a candidate only if every cue element in the subtree rooted at
`<n>` is matched (and, with graph-match on, matched consistently with the rest of the cue).
Several `^require` are allowed. Ranking among candidates is unchanged. If no episode meets the
requirement: `^result.failure <query>` as today.

```
(<cmd> ^query <q> ^require <qa> ^before 120)
(<q> ^action-taken <qa> ^observed-world <qw>)
(<qa> ^action approach ^arg1 <c1>)
(<c1> ^type drawer)
```

**Where.** `kernel/epmem.rs` `ep_process_cmds` (accept `require`, path 3 like `prohibit`) and
`ep_process_query` (mark required leaves); `epmem.rs` `run_query` / `consider`: an episode whose
required leaves are not all satisfied is not considered (prune as early as possible: the
required leaves can be checked first, like the neg-query intervals).

**Tests.** Two episodes, one matching the required subtree and one matching more of the rest:
the first is returned. No episode meeting it: failure. No `^require`: identical to today.

**Acceptance.** In the library, replace the prohibit loop by `^require`; the number of queries
per prediction becomes 1, and `aml learn` results do not get worse.

### E2. A bound on graph matching

**Need.** Graph matching must stay on (E3 depends on it too), but one query must not take
minutes.

**Proposal.** `epmem --set graph-match-limit N` (default 0, no limit): the number of
unification steps (`gmatch` calls or bindings tried) allowed per query. When the limit is
reached, the query returns the best episode found so far (the best leaf-score episode if no
graph match completed) and adds `^result.graph-match-limited true`. Optionally also
`graph-match-ordering mcv` documented for large cues, if it helps here (it exists as a setting;
please measure).

**Where.** `epmem.rs` `gmatch`, `consider` (a counter in the query state).

**Tests.** A cue with many interchangeable objects (for example 8 identical `^object` children
each with `^type block` and a chain of relations) over 1,000 episodes: with a limit, the query
returns within a set time and reports the limit; without, the result equals today's.

**Acceptance.** `aml learn domains/workroom.toml agents/random-actor/random-actor.soar --set
list-valid-actions=true --trials 1 --actions 128 --cue-order 2` finishes in under 2 minutes.

### E3. Ranking by the largest consistent match

**Need.** Xu and Laird define the best source as the episode with the largest structural
match. Episodic memory counts cue leaves matched by any binding (balance-weighted), and uses
graph matching only to prefer a perfect match. Partial matches that are inconsistent (a leaf
matched through one object, another through a different one) can outrank consistent ones.

**Proposal.** `epmem --set scoring structural` (default `leaf`, today's): candidates are
ranked by the largest number of cue leaves satisfied under one consistent mapping of cue
identifiers to episode identifiers; ties as today (recency). Computed only for the top K
episodes by leaf score (`epmem --set structural-candidates K`, default 20), with the E2 limit
applying. Report `^result.structural-score`.

**Where.** `epmem.rs` `consider` and the end of `run_query`: keep the K best by leaf score,
then score each with a bounded matcher that, unlike `gmatch`, may leave cue leaves
unsatisfied (maximise, not require).

**Tests.** Two episodes: A matches 6 of 8 cue leaves but through two different objects for the
same cue identifier; B matches 5 consistently. `leaf` returns A, `structural` returns B.

**Acceptance.** On the same transitions, the library's exact predictions in the Workroom move
toward the reference implementation's (0.74 late in a run) from 0.62.

### E4. Changes relative to the cue, merged over several episodes

**Need.** The method needs only what changed between a source episode and the next one, named
so that it can be carried over to the present state; and Xu and Laird (2011) predict from
several retrieved episodes, keeping what they agree on. Disagreement among them is a signal
that the cue lacks a condition (planning document, Section 5), which is when to experiment.
Today the agent retrieves two whole episodes (about 1,100 elements each in the Workroom),
compares them in rules, maps the changes by analogy in rules, and can get only one source per
query.

**Proposal.** With graph matching, a query already binds each cue identifier to an episode
node. The architecture can therefore express an episode's changes (episode N to N+1) in terms
of the cue's own identifiers, which makes the changes of different episodes comparable, and
merge them. A query command attribute `^changes K` (K at least 1; default: absent, today's
behaviour):

1. Take the K best episodes for the cue (each with its cue bindings; with E1, only episodes
   meeting the requirement).
2. For each, find the elements added and removed between it and the next episode (cheap from
   the interval store: edges whose interval ends at N or starts at N+1).
3. Express each change through the bindings: an element whose ends are bound to cue
   identifiers becomes that element between those cue identifiers (or with that constant);
   one that touches an unbound node is kept apart.
4. Merge over the K episodes: one element per distinct change, with its support (how many of
   the K had it).

Result, without installing any episode:

```
(<r> ^changes <c>)
(<c> ^episodes 3
     ^added <a1> ^removed <d1> ...)
(<a1> ^from <cue-id1> ^attribute contains-object-handle ^to <cue-id2> ^support 3)
(<d1> ^from <cue-id1> ^attribute contains-object-handle ^value none ^support 2)
(<c> ^unbound <u>)          ;; changes touching nodes outside the cue, per episode
(<c> ^match <m1> <m2> <m3>) ;; each episode's ^memory-id and ^match-score
```

The agent then takes the changes with full support as its prediction, treats partial support
as uncertainty, and maps only the `^unbound` changes itself. This moves the part of the
analogical mapping that the graph match already did into the architecture; the rest stays in
rules. With K = 1 it is the change from the single best episode.

**Where.** `epmem.rs` `run_query` (keep the K best with their bindings; a query of edges by
interval end or start); `kernel/epmem.rs` (`ep_process_cmds`: the new attribute; an install
function for the result).

**Tests.** A store where three episodes match the cue: two in which a relation between cue
objects is added, one in which it is not: support 2 of 3. An episode change touching an object
outside the cue appears under `^unbound`. With no `^changes`, results identical to today.

**Acceptance.** The library's prediction step becomes one query (with E1), no whole-episode
retrieval, and no mapping rules for objects in the cue; working-memory changes per prediction
in the Workroom fall by an order of magnitude; with K = 1 the predictions equal today's.

### E5. Several results, listed (a smaller step toward E4)

If E4 is too large at first: `^max-results K` lists the K best episodes (`^match` with
`^memory-id` and `^match-score`) without installing them, and the agent retrieves or compares
them itself. With K = 1 the result is today's.

### E6. Recording the operator applied in a decision

Only if C1 confirms that the operator applied in a decision can be missing from that
decision's episode. `epmem --set record-applied-operator on` (default off): the episode stored
at the output phase includes `^applied-operator <o>` on each state where an operator was
applied in that decision, with the operator's augmentations, even if the operator was removed
before storage. The library would then not need `^action-taken`.

### E7. Excluding an attribute within a subtree only (small)

`exclusions` removes an attribute everywhere. The library excludes `^model` and `^io`
(fine), but would like to exclude scratch attributes only under its world structure. Low
priority; mention only if it is simple: `epmem --set exclusions world.above-pair` as a path.

## Not an episodic-memory change, but it affects its cost

The cost of graph matching depends on the agent's representation. When objects all hang from
one attribute (`^object`) and relations are nodes under one attribute (`^relation <r> ^name
...`), every cue identifier can bind to every object or relation node, and the type or the
relation name is checked only after binding. With the class as the attribute
(`^objects.drawer <o>`) and relations as attributes (`<o1> ^contains <o2>`), a cue identifier
can bind only to nodes of its class or relation. The action-model library now has both forms
(`^model.representation`); the comparison is not finished. Worth knowing when measuring E2 and
E3.

## Suggested order

1. C1 to C3 (checks; small fixes if divergent).
2. E1 (required cue parts) and E2 (graph-match limit): the two that block the Workroom.
3. E4 (changes relative to the cue, merged over several episodes), or E5 first as a smaller step.
4. E3 (structural scoring): the largest, and the one whose benefit to measure first.

For each item: add a short note to the epmem documentation, a unit test in `epmem.rs` or the
kernel tests, and confirm that the existing epmem tests and the Lean cross-checks are
unchanged with the new setting at its default.
