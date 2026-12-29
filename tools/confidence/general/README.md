# General RL rules, a trial

Not part of the stable version, and nothing here is used by the libraries. Results: `../results/general-2026-12-29.txt`, `general-learned-2026-12-29.txt` and docs/confidence.md, "General rules by hand".

1. `hint.patch`: the kernel change of the trial (`git apply`, then build). With the environment variable `HINT=<strength>`, an imagined walk
   takes, of equally good operators, the one with the lowest (tries + 1) * exp(-strength * value), the value being that of the general rules
   (`^stats.hint` with `^for <operator> ^value <v>`). `HINTTOP` does so in the world too. Without `HINT` nothing changes.
2. `gen.py OUT SEEDS TRIES TASKS`: general rules by hand (function `hints`), with the same start each try (R) and another one each try (D).
   Environment: ROSIE, SOAR_RUST (a build with the patch), MODES, HS (strengths, 0 for none), LIMIT (seconds), JOBS.
3. `gsum.py OUT TRIES 0`: ratios to no general rules, over the tasks, with standard errors as factors.
4. `learn.py OUT SEEDS TRIES TASKS`: general rules learned from general to specific, outside Soar, after each try (docs/confidence.md, "General rules
   learned"; `../results/general-learned-2026-12-29.txt`). `A>B` for a task: first A, then B with all that was learned. Environment as for gen.py, and
   SEED0 (first seed), NA (tries at A), KEEP (keep the RL rules of each try). HS 0 is the agent without general rules.
5. `real.py OUT`: whether the situations met in the world are enough to find the relations.
6. `attend-relations.soar`: STOPPED, a record only. Relations for `library/attend.soar`; it depends on the description of rules in the failed-expectation impasse, which John ruled out (2026-12-29).
7. `attend_puzzles.py OUT SEEDS TRIES TASKS`: `library/attend.soar` in puzzles, RL alone, no patch needed (docs/confidence.md, "In puzzles").
8. `color.soar`: a small task for the same: put the block on the place of its own color. In 3 of 4 seeds 92% right (chance 33%), and in 1 of 4 62%, stuck; with `decay-mode normal` 92% in 4 of 4.
