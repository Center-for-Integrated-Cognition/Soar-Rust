# Decision confidence (pilot)

Soar-Rust only, off by default; not part of the Soar 9.6.6 comparison. Asked for by John Laird,
2026-12-22. Background and terms: the proposal "Uncertainty impasses and confident chunking for
RL decisions".

## What it does

**Evidence.** While it is on, each RL rule keeps three numbers beside its value and count: the
variance of its temporal-difference error, its effective sample size, and the error inherited
from the values that followed. Together they give the value a standard error.

**Three outcomes.** When a decision comes down to numeric preferences, the best operator is
compared with each other one. It is *better* (the interval around the difference excludes 0),
*equivalent* (the interval lies inside the margin) or *unresolved*.

**Impasse.** An unresolved decision makes a substate with `^impasse uncertain`, `^attribute
operator`, `^choices multiple` and the `^item`s. It ends when the comparison is settled, when the
substate has nothing left to do (a state no-change), or when the budget runs out; the exploration
policy then picks. A better operator is taken without exploring. There is no uncertain impasse
inside another.

**Chunking.** A chunk may be refused because it rests on an uncertain selection. A confident
chunk also tests what the losing operators' values depended on.

| Command | Default | Meaning |
|---|---|---|
| `decide confidence` | | settings and counts |
| `decide confidence impasse on\|off` | off | the uncertain impasse |
| `decide confidence margin <x>` | 0.1 | differences this small do not matter |
| `decide confidence z <x>` | 2 | half-width of the interval, in standard errors |
| `decide confidence variance <x>` | 1 | variance assumed before there is evidence |
| `decide confidence budget <n>` | 500 | decision cycles one impasse may last |
| `decide confidence max-error <p>` | 0.001 | error probability a confident chunk may carry |
| `decide confidence rules` | | value, standard error and updates of each RL rule |
| `chunk allow-uncertain-operators on\|off\|confident` | on | which selections a chunk may rest on |

Use `rl --set decay-mode exp` with it: a constant learning rate never becomes certain.
An unlearned RL rule counts as unknown whatever its initial value. With learning off, numeric
preferences are taken as exact.

## The test

`tools/confidence/agents/lookahead.soar` is one set of rules for any task. In the impasse it picks
an operator, applies it to a copy of the state, and follows the agent's own policy there to the
end; the RL rules learn from the simulated reward as they do from a real one. The three tasks
(blackjack, one turn of the dice game Pig, Russell and Norvig's 4x3 maze) hold only their own
operators, rewards and an RL template, and use it unchanged with the default settings.

`tools/confidence/compare.py` scores each real decision by its regret: the expected reward given
up against the best operator, from an exact solution. Averages of 5 seeds:

| Task (real episodes) | Agent | Regret per episode | Simulations | Decision cycles |
|---|---|---|---|---|
| Blackjack (5,000) | RL only, best of 3 settings | 0.0943 | 0 | 17,504 |
| | 10 simulations at every decision | 0.0119 | 76,403 | 432,208 |
| | 200 once per situation | 0.0137 | 55,681 | 324,965 |
| | 1,000 once per situation | 0.0079 | 278,201 | 1,551,018 |
| | **uncertain impasse** | **0.0050** | 79,609 | 451,071 |
| Dice (1,000) | RL only, best of 3 settings | 0.1797 | 0 | 4,261 |
| | 10 at every decision | 0.0106 | 38,649 | 241,305 |
| | 200 once per situation | 0.0269 | 5,361 | 35,207 |
| | 1,000 once per situation | 0.0128 | 26,201 | 151,419 |
| | **uncertain impasse** | **0.0057** | 6,256 | 41,032 |
| Maze (500) | RL only, best of 3 settings | 0.1159 | 0 | 5,128 |
| | 10 at every decision | **0.0008** | 33,055 | 305,570 |
| | 200 once per situation | 0.0423 | 1,761 | 21,153 |
| | 1,000 once per situation | 0.0382 | 8,601 | 82,946 |
| | **uncertain impasse** | 0.0086 | 1,850 | 21,490 |

![Simulations and regret over the agent's life](images/confidence.png)

The lookahead agents without the new impasse use only Soar 9.6.6 features (run in Soar-Rust, not
in the 9.6.6 binary). They need what the new agent does not: a number of simulations chosen by
the designer, RL rules changed to hold back until the thinking is done, and, for "once per
situation", a rule per task that says what a situation is.

**Chunking** (`tools/confidence/cues.py`: six cues, two answers each, 3,000 trials, 20 seeds).
"Right" and "wrong" count the chunks learned for the five cues with a better answer.

| `allow-uncertain-operators` | Regret per trial | last 10% | Right | Wrong | Equal cue |
|---|---|---|---|---|---|
| on (as 9.6.6) | 0.2389 | 0.2384 | 1.95 | 3.05 | 1.00 |
| chunking never | 0.0300 | 0.0211 | | | |
| confident | 0.0150 | 0.0029 | 3.90 | 0.00 | 0.05 |

## Limits

- **A wrong model gives confident wrong answers.** With simulated cards dealt in the wrong
  proportions, regret in blackjack is 0.0367 (10 at every decision: 0.0363; 200 once: 0.0454).
  Simulated and real rewards count the same, so nothing notices the conflict.
- What is left of the regret is mostly choices inside the margin or made when the budget ran out.
- The carried error is a heuristic (it follows the uncertainty Bellman equation, with a floor on
  its step), and errors of several RL rules on one operator are added as if independent.
- The threshold is not corrected for repeated testing: 1 of 20 seeds chunked the equal cue.
- The tasks are small and tabular, and each task still needs an RL template. The copy is one
  level deep, so a task with structured states needs a deeper one.
- Not done: numeric evidence with a strength of its own, values and errors on the impasse's items,
  removing chunks whose RL rules shift later, and saving the evidence with the rules.

## Checks

With everything off: 984 agents (Soar's UnitTests and PerformanceTests, and this repository's
test agents), each as is and with chunking and RL on, give the same output as the build before
(trace 3, 60 decisions, then the rules printed). Unit tests for the statistics are in
`kernel/confidence.rs`.
