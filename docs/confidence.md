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

**Chunking.** With `chunk allow-uncertain-operators confident`, a chunk that rests on an
uncertain or random selection is judged by its result (`kernel/pick.rs`), be it a preference or
part of an operator's application:

| The result | What is learned |
|---|---|
| comes about whichever operator is picked | The chunk, after the same result has come about six times (`agree`) without the pick in question, and never failed to. Until then it is held, and the substate supports its result as usual |
| is a numeric preference | The chunk. It is an RL rule that starts from one observation (count 1, assumed variance). A later result of the same rule for the same operator, or a later chunk with the same conditions, goes into its value and evidence. (By default 9.6.6 drops the second of two such chunks with the same conditions) |
| is the pick, among equivalent operators: `A >` one time, `B >` another | One chunk that prefers both and makes them indifferent |
| is what the pick does, such as an element that names it | The alternatives, as operators that compete (below) |
| comes from the agent's own `rand-int` or `rand-float` in the substate | Nothing, unless it is a numeric preference |

**Competing operators.** When the substate applies an operator O, and each candidate has had its
turn at least `agree` times in the same situation with the same result each time, chunking makes:

- one rule that proposes a copy of O for each candidate, marked `^choice <what sets it apart>`,
  and rejects O in that situation;
- for each copy, an RL rule with the value and evidence of the candidate in the substate;
- for each copy, a rule that applies the candidate's result.

The agent then chooses in the state above without a substate, and reward there corrects the values.
This is done when the candidates are equivalent as far as the agent knows, or when the state above
has had reward. Otherwise RL in the substate is still settling which one is better, and the agent
waits for that. A `^operator <o> >` result for an uncertain pick becomes a numeric preference in
the same way, if the state above has had reward.

A chunk that depends on a substate's refused result is refused as well. A chunk over a selection
that was confidently better also tests what the losing operators' values depended on.

| Command | Default | Meaning |
|---|---|---|
| `decide confidence` | | settings and counts |
| `decide confidence impasse on\|off` | off | the uncertain impasse |
| `decide confidence margin <x>` | 0.1 | differences this small do not matter |
| `decide confidence z <x>` | 2 | half-width of the interval, in standard errors |
| `decide confidence variance <x>` | 1 | variance assumed before there is evidence |
| `decide confidence budget <n>` | 500 | decision cycles one impasse may last |
| `decide confidence max-error <p>` | 0.001 | error probability a confident chunk may carry |
| `decide confidence agree <n>` | 6 | how often a result must come about without a pick before the pick is taken not to matter |
| `decide confidence evidence on\|off` | on | write the evidence into printed and saved rules |
| `decide confidence rules` | | value, standard error and updates of each RL rule |
| `chunk allow-uncertain-operators on\|off\|confident` | on | which selections a chunk may rest on |

**In a rule** the evidence follows the value, separated by commas:

```
(<s> ^operator <o> = 0.30, 12, 0.04)
# value, count, variance
```

The positions are fixed, and new fields go at the end. A fourth number is the sum of the squared
update weights (1/count if left out) and a fifth the inherited squared error (0 if left out); they
are printed only when they differ from that. A variance left out is the assumed one
(`decide confidence variance`). RL's update count starts from the count. Only an RL rule can have
these numbers.

By the parser before this change, which mirrors it, Soar 9.6.6 loads such a rule without an error but
misreads it, as proposals of the operators `12`
and `0.04`. Use `decide confidence evidence off` before saving rules for it.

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

**Judging by the result** (`tools/confidence/picks.py`: 1,000 trials, 20 seeds). `sum` applies
one operator in a substate, with two results: a total counted up from either number, and the hand
that writes it.

| Task | Setting | Chunks for the total | The hand | Decisions |
|---|---|---|---|---|
| sum | on (as 9.6.6) | 5.7 | always the first one picked | 3,025 |
| | off | 0 | reasoned each time | 8,007 |
| | confident | 5.35 | two competing operators | 4,207 |
| chance: hit or miss by `rand-int` | on | 5.4 | always the first outcome | 3,023 |
| | confident | 5.7 | reasoned each time | 5,157 |
| nested: the hand is picked two levels down | on | 5.7 | always the first one picked | 3,027 |
| | confident | 5.35 | competing operators at both levels | 4,237 |

`pay` is `sum` with a surprise: the agent takes the hands to be equal, but the right one pays 0.7
and the left one 0.3 on average.

| Setting | Regret per trial | last half | Decisions |
|---|---|---|---|
| on | 0.220 | 0.220 | 3,024 |
| off | 0.200 | 0.200 | 7,991 |
| confident | 0.025 | 0.020 | 4,196 |

With on, the first pick is fixed for good, right or wrong. With off, the agent has no RL rule for
the hand, so it goes on picking at random. The 0.020 left with confident is its exploration (5% of
picks at 0.4).

- `doors` (the pick is the result, two of three are equal): on learns "prefer any good door",
  which ties again with nothing left to do, and the agent stops in an endless stack of substates.
  Confident learns that the good doors are best and indifferent: 1,005 decisions for 1,000 trials
  (off: 3,000), with both doors still in use.
- `imagine` (a noisy model gives numeric preferences; the uncertain impasse is on for confident
  only): regret per trial 0.0127 with on, 0.0670 with off, 0 with confident, in 2,013, 7,981 and
  2,282 decisions. Most of the regret with on is its exploration, not its chunks.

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
- Agreement is evidence, not proof. Before results by `rand-int` were excluded, 4 of 200 runs of
  `chance` learned a wrong chunk with `agree` 3, and none of 200 with 6.
- Competing operators need: one uncertain pick behind the result, one kind of result for that pick,
  the same conditions for every candidate, and a substate that applies an operator. Otherwise
  nothing is learned.
- Their values change only with reward in the state above. An agent that rewards only the substate
  gets no correction from them.
- Two picks are told apart by the constants on the operators and on what they refer to, three
  levels deep. Operators that differ only in structure are never cleared.
- A held rule is compared by matching it against working memory (at most 200 for each kind of
  result). One with nested negations is never confirmed.
- An operator application may end up partly chunked: the chunks make their part at once and the
  substate does the rest.
- Soar 9.6.6 counts a numeric result twice while its substate lasts (the result and the new
  chunk's copy). With confidence on it counts once.
- Not done: numeric evidence with a strength of its own, values and errors on the impasse's items,
  removing chunks whose RL rules shift later. The settings themselves are not saved by `save agent`.

## Checks

With everything off: 984 agents (Soar's UnitTests and PerformanceTests, and this repository's
test agents), each as is and with chunking and RL on, give the same output as the build before
(trace 3, 60 decisions, then the rules printed). Unit tests for the statistics are in
`kernel/confidence.rs`.
