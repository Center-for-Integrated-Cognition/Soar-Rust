# Libraries for learning with uncertainty

Rules that work for any task (Soar-Rust only; pilots). They answer impasses, so an agent makes no decisions
for them otherwise. The design, results and limits are in [docs/confidence.md](../docs/confidence.md).

| File | Answers | What it does | What the task needs |
|---|---|---|---|
| [rewards.soar](rewards.soar) | nothing | passes `^reward` on the state to RL | `^reward` for one decision |
| [lookahead.soar](lookahead.soar) | an operator tie or `^impasse uncertain` | simulates an operator in a copy of the state; RL learns from the simulated reward | operators that apply in the copy (or `recall.soar`), `^reward`, `^done yes` |
| [attend.soar](attend.soar) | `^impasse failed-expectation` | learns an RL rule that tests one more property | an RL rule for each operator; no model |
| [recall.soar](recall.soar) | operator no-change in lookahead's copy | predicts the operator from the last episode in the same situation | a deterministic world, the situation in constants on the state; what the agent works out itself excluded from episodic memory |
| [elements.soar](elements.soar) | the same, before `recall.soar` | keeps confirmed predictions in semantic memory, and compiles them after 3 confirmations and no violation | as `recall.soar`; load it after that |

## Loading

`source library/all.soar` before the task loads everything with one set of settings (the file lists them). What each part needs,
to load it alone:

    rl --set learning on
    rl --set decay-mode exp
    decide indifferent-selection --epsilon-greedy

| For | Settings |
|---|---|
| lookahead | `decide confidence impasse on`, `rl --set learning-policy q-learning`, `rl --set temporal-extension off` |
| attend | `decide confidence expectation on`, `chunk only` or `chunk always`, `chunk allow-uncertain-operators confident` |
| recall | `epmem --set exclusions done`, `epmem --set exclusions reward` (what the agent works out itself) |
| elements | those for recall, and `chunk only` |

`recall.soar` and `elements.soar` turn on episodic and semantic memory themselves.

## What a task looks like

- The state has a `^name` and the situation in constants on it. Operators are proposed (what is legal) in every state of that name.
- The goal is on `^desired`. `^reward`, and `^done yes` at the end, are worked out from the state.
- What the task keeps for itself goes under `^stats`: no library looks there.
- Its operators apply only where a world rule says so. Without rules for imagined states (`^imagined yes`), recall and elements predict.
- One RL rule for each operator tests the whole situation and the goal.

Examples: `tools/confidence/together.py` (all of it, in three tasks), `attend.py`, `compare.py` (lookahead),
`recall.py` (lookahead with recall and elements), `both.py` (the two impasses).
