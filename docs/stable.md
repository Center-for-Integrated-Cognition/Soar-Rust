# The stable version (2026-12-29)

What is frozen, so that later work (first: RL rules that generalize) starts from a fixed point. A change to
anything in lists 1 to 3 needs the checks in list 5 and an entry in `docs/sessions.md`.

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
3. **The libraries that `library/all.soar` loads**: rewards, lookahead, world, recall, models, explore.

## What it does not hold

4. Experimental, and may change or go:
   1. `library/search.soar` (needs a right model and a changed soar-library)
   2. `library/elements.soar` (`models.soar` takes its place)

## Checks

5. Run these before a change to the stable part is merged:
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
| Commands, `explain`, XML trace | 780/783 (the size of the SQLite memory twice, the order of an smem export once); 120 of 134 the same, 3 known differences, and 11 where 9.6.6 crashes; 99/99 |
| Task families | learning off 128/128, chunking 126/126 the same; kernel time 0.80 and 0.87 times 9.6.6's, peak memory 0.90 and 0.95 times (other work ran at the same time) |
| Planning benchmark, 18 problems, 3 seeds | 0.53, and 0.51 in the run of 2026-12-23 (difference 0.02, standard error 0.02); lowest domain 0.39 (0.35) |
| 40 tasks, 4 seeds (kernel of PR 33) | goals 93.5% with a right model, 87.4% with a learned one |

Not rerun: the agents in the 9.6.6 release folder (the zip was not at hand), THOR-Soar and knight swapping. The 40 tasks were not
repeated after the setting `results` was taken out, as its default is what the kernel does now.
