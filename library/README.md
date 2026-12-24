# Libraries for learning with uncertainty

Rules that work for any task (Soar-Rust only; pilots). They answer impasses, so an agent makes no decisions
for them otherwise. The design, results and limits are in [docs/confidence.md](../docs/confidence.md).

| File | Answers | What it does | What the task needs |
|---|---|---|---|
| [lookahead.soar](../tools/confidence/agents/lookahead.soar) (still in `tools/confidence/agents`) | an operator tie or `^impasse uncertain` | simulates an operator in a copy of the state; RL learns from the simulated reward | operators that apply in the copy (or `recall.soar`), `^reward`, `^done yes` |
| [attend.soar](attend.soar) | `^impasse failed-expectation` | learns an RL rule that tests one more property | an RL rule for each operator; no model |
| [recall.soar](recall.soar) | operator no-change in lookahead's copy | predicts the operator from the last episode in the same situation | a deterministic world, the situation in constants on the state; what the agent works out itself excluded from episodic memory |
| [elements.soar](elements.soar) | the same, before `recall.soar` | keeps confirmed predictions in semantic memory, and compiles them after 3 confirmations and no violation | as `recall.soar`; load it after that |

## Settings

For all of them:

    rl --set learning on
    rl --set decay-mode exp
    decide indifferent-selection --epsilon-greedy

| For | Settings |
|---|---|
| lookahead | `decide confidence impasse on`, `rl --set learning-policy q-learning`, `rl --set temporal-extension off` |
| attend | `decide confidence expectation on`, `chunk always`, `chunk allow-uncertain-operators confident` |
| recall | `epmem --set exclusions done`, `epmem --set exclusions reward` (what the agent works out itself) |
| elements | those for recall, and `chunk only` |

The agents in `tools/confidence` also load `agents/rewards.soar`, which passes `^reward` on to RL.
`recall.soar` and `elements.soar` turn on episodic and semantic memory themselves.

**Attend and elements do not go together yet**: one needs `chunk always`, the other `chunk only`. All four
have not been run in one agent.

Examples: `tools/confidence/attend.py` (attend), `tools/confidence/compare.py` (lookahead),
`tools/confidence/recall.py` (lookahead with recall and elements), `tools/confidence/both.py` (the two impasses).
