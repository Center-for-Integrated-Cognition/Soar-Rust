# General RL rules, a trial

Not part of the stable version, and nothing here is used by the libraries. Results: `../results/general-2026-12-29.txt` and docs/confidence.md, "General rules by hand".

1. `hint.patch`: the kernel change of the trial (`git apply`, then build). With the environment variable `HINT=<strength>`, an imagined walk
   takes, of equally good operators, the one with the lowest (tries + 1) * exp(-strength * value), the value being that of the general rules
   (`^stats.hint` with `^for <operator> ^value <v>`). `HINTTOP` does so in the world too. Without `HINT` nothing changes.
2. `gen.py OUT SEEDS TRIES TASKS`: general rules by hand (function `hints`), with the same start each try (R) and another one each try (D).
   Environment: ROSIE, SOAR_RUST (a build with the patch), MODES, HS (strengths, 0 for none), LIMIT (seconds), JOBS.
3. `gsum.py OUT TRIES 0`: ratios to no general rules, over the tasks, with standard errors as factors.
4. `learn.py`: UNFINISHED start on general to specific. After each try, outside Soar, one general rule for all operators is split by the
   property that best tells the operator found best from the others that were possible. No result yet: with the exact rules' values
   as the measure it never added a condition, as most values rest on one imagined walk. The present measure (the best operator against
   the others) was only looked at offline in the sorting puzzle.
