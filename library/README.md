# Libraries for learning with uncertainty

Rules that work for any task (Soar-Rust only; pilots). They answer impasses, so an agent makes no decisions
for them otherwise. The design, results and limits are in [docs/confidence.md](../docs/confidence.md).

| File | Answers | What it does | What the task needs |
|---|---|---|---|
| [rewards.soar](rewards.soar) | nothing | passes `^reward` on the state to RL | `^reward` for one decision |
| [lookahead.soar](lookahead.soar) | an operator tie or `^impasse uncertain` | simulates an operator in a copy of the state; RL learns from the simulated reward | operators that apply in the copy (or `recall.soar`), `^reward`, `^done yes` |
| [attend.soar](attend.soar) | `^impasse failed-expectation`; not in `all.soar` | learns an RL rule that tests one property of the situation, or a relation between two things; recognizes what it has tried by a chunk | `^name` on the state and its operators, an RL rule for each operator; no model |
| [progress.soar](progress.soar) | nothing; not in `all.soar` | a reward for each part of the goal reached, taken back when it is lost (the change of a potential) | `^desireds.achieved` on the state; a goal with several parts; RL without lookahead |
| [recall.soar](recall.soar) | operator no-change in lookahead's copy | predicts the operator from the last episode in the same situation | a deterministic world; what the agent works out itself excluded from episodic memory |
| [world.soar](world.soar) | nothing (it serves the others) | copies and compares a situation in objects and relations | the form of World-Conventions, `^problem-space.copy-relation` and `^share-relation` |
| [models.soar](models.soar) | the same impasse as `recall.soar` | learns general elements from episodes (objects named by their part in the operator, numbers by what is added or taken away), keeps them in semantic memory, compiles them after 3 confirmations and no violation | as `recall.soar`; load it after that |
| [explore.soar](explore.soar) | `^impasse uncertain`, when no simulation came to a reward | prefers the operator that leads to what the model cannot predict | load it after `models.soar` |
| [search.soar](search.soar) | an operator tie; not in `all.soar` | gives a tie to the selection space of soar-library for 1,000 decisions, and then to the lookahead | soar-library (with a small change), a right model, RL rules that test `^by lookahead` (`tools/confidence/select.py`) |
| [elements.soar](elements.soar) | the same, before `recall.soar`; not in `all.soar` | as models, with one element for each exact situation | as `recall.soar`; load it after that, without `models.soar` |

## Loading

`source library/all.soar` before the task loads rewards, lookahead, world, recall, models and explore with one set of settings (the file lists them). What each part needs,
to load it alone:

    rl --set learning on
    rl --set decay-mode exp
    decide indifferent-selection --epsilon-greedy

| For | Settings |
|---|---|
| lookahead | `decide confidence impasse on`, `rl --set learning-policy q-learning`, `rl --set temporal-extension off` |
| attend | `decide confidence expectation on`, `chunk only` or `chunk always`, `chunk allow-uncertain-operators confident` |
| recall | `epmem --set exclusions done`, `epmem --set exclusions reward` (what the agent works out itself); `epmem --set append memory`, so that `init-soar` keeps the episodes |
| models, elements | those for recall, and `chunk only` |

`recall.soar`, `models.soar` and `elements.soar` turn on episodic and semantic memory themselves.

## What a task looks like

- The state has a `^name` and the situation in objects and relations on `^world`, or in constants on the state. Operators are proposed (what is legal) in every state of that name.
- The goal is on `^desired`. `^reward`, and `^done yes` at the end, are worked out from the state.
- What the task keeps for itself goes under `^stats`: no library looks there.
- Its operators apply only where a world rule says so. Without rules for imagined states (`^imagined yes`), the learned model predicts.
- One RL rule for each operator tests the whole situation and the goal.

Examples: `tools/confidence/together.py` (all of it, in three tasks), `english.py` (a task generated from English), `attend.py`, `compare.py` (lookahead),
`recall.py` (lookahead with recall and elements), `both.py` (the two impasses).
