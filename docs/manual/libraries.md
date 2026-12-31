# Rule Libraries for Soar and Soar-Rust

31 December 2026. A short guide: when to use each library, what it does, its flags, and its weaknesses.

There are two sets:

| Set | Libraries | Runs on | Where it is |
|---|---|---|---|
| **A. The Soar library** (v2.84 candidate) | `soar-base`, `agent-world`, `selection-world`, `object-world`; `thor-soar` for the kitchen agent | Soar 9.6 and Soar-Rust | SoarGroup/Soar-Lean-Agents, `Soar/soar-library` |
| **B. The learning library** **NEW** (pilot) | `rewards`, `lookahead`, `world`, `recall`, `models`, `explore`; optional `search`, `progress`, `elements` | Soar-Rust only | `library/` in the Soar-Rust release |

**NEW** marks what is new: all of set B, and what set A has gained since v2.50 (December 2026).

## Which one to use

1. **Your task gives the operators' effects, and you want a plan:** set A. Ties are settled by look-ahead search.
2. **The agent must act in an external environment, with objects to find:** set A, with `object-world`.
3. **The task is repeated, and the agent should learn values or the effects of its own actions:** set B.
4. **Do not load both sets**, except through `search.soar`, which is experimental. Both answer operator ties.

---

## A. The Soar library

Load with `source soar-library.soar`, from its own folder and before your task. The order is fixed: `soar-base`, `agent-world`,
`selection-world`, `object-world`, then the task. Every flag has a default. To change one:

```
sp {my-task*elaborate*flags
   (state <s> ^superstate nil)
-->
   (<s> ^flag-override <f>)
   (<f> ^cost-metric unit ^optimize true)}
```

### A1. soar-base

1. **Use it** always; the others need it.
2. **It does** the default rules: names for substates, `^top-state`, waiting, and operators to query, retrieve and store in semantic memory.
3. **Settings** (commands, not flags): `chunk only`, `chunk add-osk on`, epsilon-greedy selection, `max-goal-depth 50`, `max-elaborations 100`, `max-nil-output-cycles 100`, `srand 1`.
4. **Weaknesses:**
   1. It changes settings of the whole agent when it loads. Put your own settings after it.
   2. `srand 1` makes every run the same until you set another seed.

### A2. agent-world

1. **Use it** for any task that states its goal as `^desireds` and its situation as `^world`.
2. **It does** the bookkeeping of goals (achieved, unachieved, phases, loops), applies operators internally or sends them to the environment, keeps costs and future events, and ends the task in success or failure.
3. **NEW:** output errors reject the failed operator, or fail the task; stuck states are detected; goals to maintain (`^standing true`); a run can end on the environment's signal; output commands with up to 7 arguments; goals that name a relation.
4. **Flags:**

| Flag | Default | Use |
|---|---|---|
| `run-mode` | `single-task` | `ongoing`: go on to the next task. **NEW** `environment-end`: stop on the environment's signal |
| `output-error` **NEW** | `reject` | `fail`: fail the task. `interrupt`: stop, for debugging |
| `failed-operator-retries` **NEW** | 2 | Tries of a failed operator after the world has changed |
| `stuck-wait-limit` **NEW** | 10 | Waits before a state counts as stuck |
| `output-wait-limit` **NEW** | none | Decisions to wait for an answer to a command |
| `cost-metric` | `none` | `unit`: cost per operator (`^step-cost`). `time`: elapsed time |
| `min-step-cost` | 0.01 | Least cost of an operator, with `unit` |
| `cost-weight` | 1 | Weight of path cost against state value |
| `heuristic-weight` | 1 | Above 1: faster search, plan not always the cheapest |
| `desired-preferences` | `true` | Use the preferences marked on goals (preferred, avoid) |
| `gps-desired-ordering` | `true` | Use the task's order of goals |
| `rl` | `false` | Reward 1 for success and -1 for failure |
| `agent-mode` | none | `testing`: report the result to the environment |
| `desireds-source` | none | `elaboration`: goals come from rules, and the run halts after them. `language`: goals come from instructions |

5. **Weaknesses:**
   1. At most 10 goals in one `^desireds`.
   2. Goals cannot be negated, counted, or have relations of three arguments; the task needs its own rule for those.
   3. RL support is only the two rewards.
   4. A command that the environment never answers makes the agent wait for ever, unless `output-wait-limit` is set.

### A3. selection-world

1. **Use it** when operators tie and the task has rules that apply its operators internally.
2. **It does** look-ahead: it tries each operator in a copy of the world, with iterative deepening, and turns the results into preferences and chunks. By default it finds a plan with the fewest steps.
3. **NEW:** nothing is learned from a result that rests on a random pick (except among plain indifferent operators); goals to maintain are compared by a number; it holds all look-ahead rules now.
4. **Flags.** Start with none set.

| Flag | Default | Use |
|---|---|---|
| `max-evaluation-depth` | 12 | Set above the longest plan needed. Above 20, raise `max-goal-depth` too |
| `init-evaluation-depth` | `unachieved-desireds` | `one`: when one operator can achieve several goals |
| `iterative-step` | `operator` | `tie-impasse`: long forced chains between choices. `cost`: cheapest plan when costs vary widely |
| `optimize` | `false` | `true`: the cheapest plan, with a cost metric |
| `max-look-ahead-steps` | 1000 | Stops a runaway evaluation |
| `failure-grounding` | `counter` | Keep. `explicit` is slower; `none` can leave outdated failures |
| `aspiration`, `aspiration-step` | none, 1 | Accept any plan this cheap. Not yet measured |
| `termination`, `progress-threshold`, `progress-score` | depth, 0.15, unachieved goals | `progress`: cut branches that make little progress. Not yet measured |
| `cost-quantum` | none | Least increase of the cost limit, with `iterative-step cost` |

5. **Weaknesses:**
   1. Cost grows quickly with depth and with the number of tied operators. Long puzzles (Hanoi with 4 disks, missionaries) did not finish in our 90-second runs.
   2. It needs the right effects of every operator. It does not learn them, and has no model of chance.
   3. It does not notice repeated states; the task needs a rule for that.
   4. With `tie-impasse`, depth counts only ties, so a search can become very long.
   5. Chunks learned in look-ahead can be too general, or costly to match with many tied operators. This is an open problem.

### A4. object-world

1. **Use it** when goals name objects that the agent must first find: a percept, a remembered object, or "a mug".
2. **It does** the scene and attention, the matching of a description to a real object (grounding), assumed objects during look-ahead, and storing objects in semantic memory.
3. **NEW:** it holds all rules about perceived objects, which were partly in `agent-world`; the marks that look-ahead tests always have a value, so chunks keep the test.
4. **Flags:** `smem-store` (`false`; `true` stores the scene when a goal is achieved) and `explore` (`false`; `true` explores for objects).
5. **Weaknesses:**
   1. The task must supply the operators that look for objects and that retrieve them from memory.
   2. A description can have only a class and one other feature.
   3. Finding an object is not itself evaluated by look-ahead.

### A5. thor-soar

1. **Use it** only for the kitchen agent in AI2-THOR. Load `thor.soar` after the library; it needs the THOR-Soar connector.
2. **It does** the kitchen operators (go, pick up, open, cook, clean, slice), exploration, memory of the kitchen, and perception with a limited view.
3. **NEW:** limited field of view, re-identification of objects that get new handles, walking up before acting, and grounding from semantic memory.
4. **Flags:**

| Flag | Default | Use |
|---|---|---|
| `view-frustum`, `reidentify-objects` **NEW** | from the connector, else `false` | Limited view; new handles each time an object is seen |
| `smem-retrieve`, `epmem-retrieve` **NEW** | `true`, `false` | Find objects in semantic or episodic memory |
| `initialize-scene-with-smem` | `false` | Start from a remembered scene |
| `close-doors-desired` | `true` | Close what was opened, as part of the goal |
| `clean-up-on-success` | `false` | Tidy up after success. Not tested recently |
| `explore`, `explore-receptacles`, `search-open-surfaces` **NEW** | `false` | Look around the room, in closed containers, on open surfaces |
| `task-search-control` | `true` | Hand-written preferences among the kitchen operators |
| `above-computed` | `false` | Work out `above` relations |

   It also sets `cost-metric time`, `iterative-step tie-impasse` and `run-mode ongoing`. `mea-operator-selection` must stay `true`.

5. **Weaknesses:**
   1. Knowledge of one kitchen is built into its semantic memory.
   2. With re-identification on, the goal "a potato is reachable" loops when the potato is in a closed upper cabinet.
   3. The latest versions (2.79 to 2.84) were tested mostly in the internal simulator, and little or not at all in AI2-THOR.

---

## B. The learning library (new)

**New in this release, and a pilot: the rules may change.** They let an agent think before it acts when its values are uncertain, and learn what its own actions do.
They work inside impasses, so the agent makes no extra decisions while it is sure.

Load with `source library/all.soar` before your task. It loads B1 to B6.

### What the task supplies

1. A `^name` on the state, and the situation in `^world` (objects and relations) or in constants on the state.
2. Rules that propose its operators in any state of that name.
3. `^reward <number>`, and `^done yes` at the end.
4. One RL rule for each operator, which tests the situation and the goal.
5. Anything it keeps for itself under `^stats`.

### The libraries

| | Library | When it acts | What it does | Weaknesses |
|---|---|---|---|---|
| B1 | `rewards` | Every decision | Passes `^reward` to RL | None known |
| B2 | `lookahead` | A tie or an uncertain impasse | Plays the task on in a copy of the state; RL learns from the result | Needs a model: the task's rules, or B4 or B5. Without one it does not help |
| B3 | `world` | When B2, B4 or B5 ask | Copies and compares situations | Relations have at most 3 arguments |
| B4 | `recall` | An imagined operator has no rules | Predicts its effect from the last episode in the same situation | Only for situations seen before; assumes no chance |
| B5 | `models` | As B4 | Learns general effects from episodes, keeps them in semantic memory, and compiles them after 3 confirmations | See below |
| B6 | `explore` | No simulation came to a reward | Prefers the operator that leads to what the model cannot predict | Useful only with B5 |

Not loaded by `all.soar`, and experimental:

| | Library | When to use it | What it does | Weaknesses |
|---|---|---|---|---|
| B7 | `search` | Short puzzles with a right model | Gives a tie to `selection-world` for 1,000 decisions, then to `lookahead` | Needs a small change to the Soar library, not in this release; saves decisions in 18 of 40 tasks and costs more in the others |
| B8 | `progress` | RL without look-ahead; goals with several parts | Rewards each part of the goal reached, and takes it back when lost | Helped early on (32% of goals, 21% without); did worse in the end in one puzzle |
| B9 | `elements` | Situations that repeat exactly | As `models`, with one element for each situation | Replaced by `models`; do not load both |

### Flags

Set these after `all.soar`:

| Setting | In `all.soar` | Use |
|---|---|---|
| `decide confidence impasse` | `on` | `off`: no thinking about uncertain values |
| `decide confidence budget` | 500 | Decisions that one impasse may take |
| `decide confidence margin` | 0.1 | Differences that do not matter. Fit it to your rewards |
| `chunk` | `only` | `never`: nothing is compiled. Better in puzzles with many relations of one kind |
| `chunk allow-uncertain-operators` | `confident` | `off` with `search.soar` |
| `epmem --set append` | `memory` | Keeps episodes over `init-soar` |
| `rl --set learning-policy`, `decay-mode` | `q-learning`, `exp` | Keep `exp`: with a constant rate no value becomes certain |

Three limits are in the rules; to change one, load your own version of the rule after the library:

1. `models*elaborate*limit`: length of the short imagined walks, which are half of them (50).
2. `models*elaborate*confirmations`: confirmations before a model is compiled (3).
3. `recall*elaborate*limit`: length of an imagined walk (5). Only when `recall` is used without `models`.

For `progress`, set `^part-value` (1.0) and `^part-discount` (0.9) on the state.

### Weaknesses of the set

1. **Thinking is expensive.** With a learned model, 40 test puzzles took about 20 times the decisions of RL alone, for about 90% of goals instead of 48%. It pays when real actions cost much more than decisions.
2. **A learned model is not always a good one.** In one small blocks world it reached only 51% of the goals (8 runs, which varied a lot).
3. **A wrong model, or a world that changes late, is not noticed.**
4. **Memory.** Peg solitaire with a learned model ran out of memory in 1 of 16 runs, because of one rule that is costly to match.
5. **Tasks are assumed to have no chance** in B4 and B5.
6. **The goal form differs from set A** (`^reward` and `^done` here; `^desireds` with `^success` there), so a task needs both to use both.
