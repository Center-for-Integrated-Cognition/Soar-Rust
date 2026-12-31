# The Soar-Rust Learning Library

For Soar-Rust 0.1.0, 1 January 2027. A short guide: when to use each part, what it does, its flags, and its weaknesses.

**NEW in this release, and a pilot: the rules may change.** The rules in `library/` run on Soar-Rust only. They let an agent think before it acts when its values are uncertain, and learn what its own actions do.
They work inside impasses, so the agent makes no extra decisions while it is sure.

Load with `source library/all.soar` before your task. It loads parts 1 to 6 below.

## When to use it

1. **Use it** when a task is repeated, and the agent should learn the values or the effects of its own actions.
2. **Use the Soar library instead** (soar-library, in SoarGroup/Soar-Lean-Agents) when the task already gives the effects of its operators and you want a plan, or
   when the agent must find objects in an environment. It has a guide of its own, the Soar Library Guide.
3. **Do not load both**, except through `search.soar`, which is experimental. Both answer operator ties.

## What the task supplies

1. A `^name` on the state, and the situation in `^world` (objects and relations) or in constants on the state.
2. Rules that propose its operators in any state of that name.
3. `^reward <number>`, and `^done yes` at the end.
4. One RL rule for each operator, which tests the situation and the goal.
5. Anything it keeps for itself under `^stats`.

## The parts

| | File | When it acts | What it does | Weaknesses |
|---|---|---|---|---|
| 1 | `rewards` | Every decision | Passes `^reward` to RL | None known |
| 2 | `lookahead` | A tie or an uncertain impasse | Plays the task on in a copy of the state; RL learns from the result | Needs a model: the task's rules, or part 4 or 5. Without one it does not help |
| 3 | `world` | When part 2, 4 or 5 asks | Copies and compares situations | Relations have at most 3 arguments |
| 4 | `recall` | An imagined operator has no rules | Predicts its effect from the last episode in the same situation | Only for situations seen before; assumes no chance |
| 5 | `models` | As part 4 | Learns general effects from episodes, keeps them in semantic memory, and compiles them after 3 confirmations | See below |
| 6 | `explore` | No simulation came to a reward | Prefers the operator that leads to what the model cannot predict | Useful only with part 5 |

Not loaded by `all.soar`, and experimental:

| | File | When to use it | What it does | Weaknesses |
|---|---|---|---|---|
| 7 | `search` | Short puzzles with a right model | Gives a tie to `selection-world` for 1,000 decisions, then to `lookahead` | Needs a small change to the Soar library, not in this release; saves decisions in 18 of 40 tasks and costs more in the others |
| 8 | `progress` | RL without look-ahead; goals with several parts | Rewards each part of the goal reached, and takes it back when lost | Helped early on (32% of goals, 21% without); did worse in the end in one puzzle |
| 9 | `elements` | Situations that repeat exactly | As `models`, with one element for each situation | Replaced by `models`; do not load both |

## Flags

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
2. `models*elaborate*confirmations`: confirmations before a model is compiled (3; twice as many after it was wrong).
3. `recall*elaborate*limit`: length of an imagined walk (5). Only when `recall` is used without `models`.

For `progress`, set `^part-value` (1.0) and `^part-discount` (0.9) on the state.

## Weaknesses of the whole

1. **Thinking is expensive.** With a learned model, 40 test puzzles took about 20 times the decisions of RL alone, for about 90% of goals instead of 48%. It pays when real actions cost much more than decisions.
2. **A learned model is not always a good one.** In one small blocks world it reached 87% of the goals (8 runs, which varied), and in the Workroom some
   runs miss a quarter of the goals or more.
3. **A wrong model, or a world that changes late, is not noticed.**
4. **Relations with three arguments.** When several learned rules predict the same one, an imagined world holds a copy for each, and the
   copies can multiply until memory is full. Relations with one or two arguments no longer do this.
5. **Tasks are assumed to have no chance** in parts 4 and 5.
6. **The goal form differs from the Soar library** (`^reward` and `^done` here; `^desireds` with `^success` there).
