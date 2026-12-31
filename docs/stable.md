# The stable version (2026-12-29)

What is frozen, so that later work (first: RL rules that generalize) starts from a fixed point. A change to
anything in items 1 to 4 needs the checks in item 6 and an entry in `docs/sessions.md`.

## What it holds

1. **The Soar 9.6.6 part of the kernel**, with the differences in [gaps-vs-9.6.6.md](gaps-vs-9.6.6.md).
2. **Decision confidence** ([confidence.md](confidence.md)), off by default. `decide confidence impasse on` turns it on.
   What it keeps is in the RL rules, but for one number for the agent (`calm`): on 2026-12-29 the parts that kept a hidden memory of a
   task's structure were taken out ("What was taken out" there, with what it costs). The defaults are frozen:

   | Setting | Default |
   |---|---|
   | margin, z, variance | 0.1, 2, 1 |
   | calm | 30 |
   | budget | 500 |
   | max-error | 0.001 |
   | kinds, spread | on |
   | forget | on (4,096) |

   What several of these numbers should be was never tested by itself: z, variance and max-error.
3. **Eligibility traces**, corrected and on by default for Sarsa and Q-learning (rate 0.8; "Eligibility traces" in confidence.md).
   `KETRACE=0` gives Soar 9.6.6's behaviour, which is off.
4. **The libraries that `library/all.soar` loads**: rewards, lookahead, world, recall, models, explore.

## What it does not hold

5. Experimental, and may change or go:
   1. `library/search.soar` (needs a right model and a changed soar-library)
   2. `library/elements.soar` (`models.soar` takes its place)
   3. `library/progress.soar`
   4. `rl --set decay-mode-recency H` (recent outcomes count more; 0, the default, is off; no clear gain so far)

## Checks

6. Run these before a change to the stable part is merged:
   1. `cargo test --release -p soar-core --features soar-rust`
   2. the regression agents against Soar 9.6.6 (`tools/runcmp.py`, `clicmp.py`, `explaincmp.py`, `xmlcmp.py`)
   3. the task families against Soar 9.6.6 (`tools/bench/families.py`)
   4. the 40 tasks, 4 seeds, with a right and with a learned model (`tools/confidence/tasks.py`)
   5. the planning benchmark (`tools/ippc/run.py`)

## Results on 2026-12-29

The 9.6.6 here was built from the source at e6d0e9068, the last commit of the day the release was built (2026-11-06).

| Check | Result |
|---|---|
| Kernel tests | all pass |
| Regression agents, `trace 3` | 4,913 of 4,916 the same as 9.6.6 (in scope 3,193/3,194, episodic memory and activation 1,418/1,419, RL 151/151, chunking 151/152); the three were known |
| SVS | 126 of 131; the others are ties broken by memory address, and give what release 0.0.6 gave |
| Commands, `explain`, XML trace | 834/836 (the size of the SQLite memory twice); 120 of 134 the same, 3 known differences, and 11 where 9.6.6 crashes; 3,194/3,194 |
| Task families (kernel before "What was taken out") | learning off 128/128, chunking 126/126 the same; kernel time 0.80 and 0.87 times 9.6.6's, peak memory 0.90 and 0.95 times (other work ran at the same time) |
| Planning benchmark, 18 problems, 3 seeds | 0.33 (0.40 with eligibility traces, 2026-12-30), and 0.53 before "What was taken out" (-0.20, standard error 0.04 over the problems); lowest domain -0.01 (0.39 before) |
| 40 tasks, 60 s a run | goals 89.3% with a right model (4 seeds; 93.5% before), 76.7% with a learned one (2 seeds; 89.2% before) |

## Results on 2026-12-31

All of it again with main at c99a015 (PR 48) and the library v2.83 of Soar-Lean-Agents (`tools/confidence/results/overnight-2026-12-31.txt`):

| Check | Result |
|---|---|
| Kernel tests | all pass |
| Regression agents, `trace 3` | in scope 3,194/3,194, episodic memory and activation 1,418/1,419, RL 151/151, chunking 151/152, SVS 131/131 (each in its own process) |
| Commands, `explain`, XML trace | 834/836 (the size of the SQLite memory twice); 120 of 134 the same, 3 known differences, 11 where 9.6.6 crashes; 3,194/3,194 |
| Task families | learning off 128/128, chunking 126/126 the same; PDDL agents 57/57 |
| Planning benchmark, 18 problems, 3 seeds | 0.40; every score and number of decisions as in the run of 2026-12-30 |
| 40 tasks, 60 s a run, 4 seeds | goals 95.4% with a right model, 90.5% with a learned one; the moves are those of the run of 2026-12-30 where both reach |

Not rerun: the agents in the 9.6.6 release folder (the zip was not at hand), THOR-Soar and knight swapping.
