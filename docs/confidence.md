# Decision confidence (pilot)

Soar-Rust only, off by default; not part of the Soar 9.6.6 comparison. Asked for by John Laird,
2026-12-22. Background and terms: the proposal "Uncertainty impasses and confident chunking for
RL decisions".

## What it does

**Evidence.** While it is on, each RL rule keeps three numbers beside its value and count: the
variance of its temporal-difference error, its effective sample size, and the error inherited
from the values that followed. Together they give the value a standard error.

**Real and simulated.** The evidence is kept in two parts, each with its own average. An update is
real if it is made in the top state, or if the reward on a substate's reward-link was made from a
reward on the top state's reward-link (found by backtracing it). So a substate that passes the top
state's reward down, as in means-ends analysis, learns from real experience, and a lookahead that
rewards its own copy of the state from simulated experience. A step without a reward is of the kind
of the last one with a reward in that state (simulated if there was none). A numeric preference
returned from a substate is simulated.

A rule's value is the mean of its two averages, weighted by precision. The simulated one also bears
the *model's error*. The model is judged by its one-step predictions (`kernel/onestep.rs`): for each
kind of experience a rule keeps the rewards that followed its operator, and how often each next
situation did (a situation is the set of RL rules for the operators to choose from there). Both
kinds are valued with the present values, and the difference of their means is compared with what
chance would give. So in a world of chance a single miss says nothing; the frequencies do. The
averaged long-run values do not serve for this: most simulation is done early, while the values of
what follows are still poor, so its average trails behind the real one under a perfect model too.

The model's error is estimated from all RL rules that have both kinds, less 2 standard deviations
of what a right model would give, and is 0 until the evidence is against that. Where one rule's two
means are more than 4 standard errors apart, that difference is used for that rule. Once 80% of an unresolved comparison's error is the
model's, more simulation cannot settle it: no uncertain impasse is made, and the exploration policy
picks, so that real experience can.

**Values from the one-step records.** RL's usual update averages in the next value as it was at the
time. Along a chain of operators a value then takes many repetitions to arrive, and its standard
error does not show that it is still on its way. So a rule's value is worked out again at each update
from its records, by the present values of what follows, and at the end of an episode (or after 100
operators) this is repeated backwards along the operators that led there. This is done with
Q-learning, `decay-mode exp`, and one RL rule per operator; otherwise the usual update stays. Soar's
default policy is Sarsa, so `rl --set learning-policy q-learning` is needed.

**Three outcomes.** When a decision comes down to numeric preferences, the best operator is
compared with each other one. It is *better* (the interval around the difference excludes 0),
*equivalent* (the interval lies inside the margin) or *unresolved*.

**Impasse.** An unresolved decision makes a substate with `^impasse uncertain`, `^attribute
operator`, `^choices multiple` and the `^item`s. It ends when the comparison is settled, when the
substate has nothing left to do (a state no-change), or when the budget runs out; the exploration
policy then picks. An operator that is cut off when it ends leaves no record of its outcome. A better operator is taken without exploring, and with the impasse on the policy never picks an operator that is
clearly worse than the best one. There is no uncertain impasse
inside another.

**Chunking.** With `chunk allow-uncertain-operators confident`, a chunk that rests on an
uncertain or random selection is judged by its result (`kernel/pick.rs`), be it a preference or
part of an operator's application:

| The result | What is learned |
|---|---|
| comes about whichever operator is picked | The chunk, after the same result has come about six times (`agree`) without the pick in question, and never failed to. Until then it is held, and the substate supports its result as usual |
| is a numeric preference | The chunk. It is an RL rule that starts from one observation (count 1, assumed variance), or only from a starting value (below). A later result of the same rule for the same operator, or a later chunk with the same conditions, goes into its value and evidence. (By default 9.6.6 drops the second of two such chunks with the same conditions) |
| is the pick, among equivalent operators: `A >` one time, `B >` another | One chunk that prefers both and makes them indifferent |
| is what the pick does, such as an element that names it | The alternatives, as operators that compete (below) |
| comes from the agent's own `rand-int` or `rand-float` in the substate | Nothing, unless it is a numeric preference |

**Starting values.** With a discount rate above 0, the value of an RL rule includes what follows its
operator. A result may be an estimate of all that, or only a place to start, and the kernel cannot
tell which. To take a starting value for evidence makes the agent sure too early, while the reverse
only costs it more thinking. So a result is evidence with a discount rate of 0, where nothing that
follows counts, and otherwise a starting value, which has no count until the rule has outcomes.
(A setting for this, `results`, was taken out on 2026-12-29: it changed nothing in any task.)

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
| `decide confidence calm <n>` | 30 | so many outcomes in a row without a surprise halve that variance; a surprise brings it back. Counted from the first outcome that is worth something. 0: it stays |
| `decide confidence budget <n>` | 500 | decision cycles one impasse may last |
| `decide confidence max-error <p>` | 0.001 | error probability a confident chunk may carry |
| `decide confidence agree <n>` | 6 | how often a result must come about without a pick before the pick is taken not to matter |
| `decide confidence evidence on\|off` | on | write the evidence into printed and saved rules |
| `decide confidence kinds on\|off` | on | real and simulated evidence apart; off: all counts as real |
| `decide confidence records on\|off` | on | values from the one-step records; off: RL's usual update |
| `decide confidence judge on\|off` | on | judge the model by its one-step outcomes; off: it is taken to be right |
| `decide confidence spread on\|off` | on | an imagined walk takes the least tried of the operators that are equally good so far; off: any of them |
| `decide confidence forget on\|off\|<count>` | on (4096) | forget RL rules made by templates that were never updated, when there are so many of them; off: keep them all |
| `decide confidence rules` | | value, standard error and updates of each RL rule |
| `chunk allow-uncertain-operators on\|off\|confident` | on | which selections a chunk may rest on |

**In a rule** the evidence follows the value, separated by commas:

```
(<s> ^operator <o> = 0.30, 12, 0.04)
# value, count, variance
```

The positions are fixed, and new fields go at the end:

| Position | Meaning | If left out |
|---|---|---|
| 1 | value | |
| 2 | count | |
| 3 | variance | the assumed one (`decide confidence variance`) |
| 4 | sum of the squared update weights | 1/count |
| 5 | inherited squared error | 0 |
| 6 | the simulated part of the count | 0: all real |
| 7, 8 | value by simulated, and by real experience | the value |

Trailing fields are printed only when they say something, so a rule with real experience alone
has three numbers, one with simulated experience six, and one with both eight. RL's update count
starts from the count. Only an RL rule can have these numbers.

By the parser before this change, which mirrors it, Soar 9.6.6 loads such a rule without an error but
misreads it, as proposals of the operators `12`
and `0.04`. Use `decide confidence evidence off` before saving rules for it.

Use `rl --set decay-mode exp` with it: a constant learning rate never becomes certain.
An unlearned RL rule counts as unknown whatever its initial value. With learning off, numeric
preferences are taken as exact.

## The test

`library/lookahead.soar` is one set of rules for any task. In the impasse it picks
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
| | **uncertain impasse** | **0.0046** | 76,070 | 430,891 |
| Dice (1,000) | RL only, best of 3 settings | 0.1797 | 0 | 4,261 |
| | 10 at every decision | 0.0106 | 38,649 | 241,305 |
| | 200 once per situation | 0.0269 | 5,361 | 35,207 |
| | 1,000 once per situation | 0.0128 | 26,201 | 151,419 |
| | **uncertain impasse** | **0.0037** | 7,453 | 48,470 |
| Maze (500) | RL only, best of 3 settings | 0.1159 | 0 | 5,128 |
| | 10 at every decision | **0.0008** | 33,055 | 305,570 |
| | 200 once per situation | 0.0423 | 1,761 | 21,153 |
| | 1,000 once per situation | 0.0382 | 8,601 | 82,946 |
| | **uncertain impasse** | 0.0061 | 1,496 | 18,030 |

(The rows for the uncertain impasse are from 2026-12-23. In the first version, before real and
simulated evidence were kept apart and values worked out from the one-step records, they were 0.0050,
0.0057 and 0.0086. Over 20 seeds: dice 0.0053, for 0.0111 then; maze 0.0150, for 0.0174. The figure is
from then.)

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
  2,287 decisions. Most of the regret with on is its exploration, not its chunks.

## What would set it apart

Most parts exist in RL one at a time: arbitration between planning and habit by uncertainty (Daw,
Niv and Dayan 2005), learning when to plan (Labiosa and Hanna 2026, which moves to reactive control
as its policy improves), holding back a poor model (selective Dyna-style planning, Abbas et al.
2020), one setting for many tasks (the CHS benchmark, arXiv 2407.18840). A task that tests one
part has a specialist that does as well. What sets this apart should show in one life with problems
that call for different parts, with no switch and no signal in between, and where reasoning can be
composed into rules that hold for more than the situation it was done in.

Metrics, all over the whole life and with one setting: regret; the amount of thinking; the *worst
phase*, the most an agent gives up per trial against the best agent of that phase; thinking left
once a kind of problem is familiar; and what a person had to supply.

`tools/confidence/life.py` is a first such task: 9,000 trials, each with an item of six features
(4,096 items) and three tools. Whether a tool works depends on two of the features, a different
pair for each tool. Every agent has the same simulator. Regret per trial, 20 seeds (last tenth of
the phase in parentheses):

| Agent | Known: right model | Wrong model | Known again | World changed | Simulations | Worst phase |
|---|---|---|---|---|---|---|
| **Soar, unified** | 0.003 | 0.052 (0.015) | 0.015 | 0.188 (0.173) | 25,783 | **0.015** |
| Soar, experience not told apart | 0.002 | 0.212 (0.206) | 0.002 | 0.200 (0.186) | 39,971 | 0.164 |
| Soar as 9.6.6 (run in Soar-Rust) | 0.050 | 0.047 (0.027) | 0.027 | 0.191 (0.181) | 220 | 0.050 |
| Q-learning, table | 0.210 | 0.213 (0.202) | 0.201 | 0.210 (0.207) | 0 | 0.210 |
| Q-learning, network | 0.116 | 0.143 (0.102) | 0.096 | 0.187 (0.159) | 0 | 0.116 |
| Dyna, table | 0.192 | 0.218 (0.218) | 0.153 | 0.215 (0.213) | 90,000 | 0.191 |
| Dyna, network | 0.059 | 0.191 (0.196) | 0.041 | 0.201 (0.198) | 90,000 | 0.144 |
| Plan every time | 0.009 | 0.237 (0.235) | 0.009 | 0.221 (0.223) | 810,000 | 0.189 |
| Plan if uncertain, table | 0.006 | 0.236 (0.234) | 0.005 | 0.219 (0.220) | 853,685 | 0.189 |
| Q-learning, told the features | 0.060 | 0.051 (0.029) | 0.030 | 0.189 (0.174) | 0 | 0.059 |
| Plan if uncertain, told the features | 0.000 | 0.211 (0.195) | 0.000 | 0.205 (0.199) | 40,177 | 0.163 |

- Composition does most of the work. The substate's reasoning looks at two features, so the chunk
  is an RL rule for those two, and experience with one item counts for 256. Nobody says which
  features matter, but the agent's model is made of rules that can be backtraced, where the other
  agents have a black box. "Told the features" gives them the same knowledge by hand.
- Soar 9.6.6's features alone give that too. What the new parts add over them is less regret with a
  right model (0.003 for 0.050), for many more simulations.
- If the model is wrong about which features matter, the learned rules have the wrong conditions,
  and regret in that phase is 0.152 (last tenth 0.129; 10 seeds). There the plain network does as
  well (0.139, last tenth 0.100).
- No agent copes with the changed world.
- The network was not tuned (64 hidden units, step 0.003, replay of 32), and no published
  implementation was used. The task was made for this comparison.

## Chains

`tools/confidence/chain.py`: a walk that succeeds 78 times in 100, or 0.6 for sure. The model is
right, so walking is right. How often the agent walks over 300 episodes, 100 seeds (40 for the
column "before", the usual update):

| Steps | Before | Now | Simulations, before | Now |
|---|---|---|---|---|
| 3 | 100% | 97% | 214 | 93 |
| 6 | 0% | 99% | 228 | 106 |
| 12 | 0% | 100% | 337 | 124 |
| 25 | 0% | 99% | 726 | 174 |
| 50 | 2% | 100% | 1,893 | 329 |

Eligibility traces (0.95) do not help the usual update: 0% from 6 steps on. The few runs that still
stay settle by chance: the interval is 2 standard errors wide.

## After a failed expectation

Which properties should an RL rule test? General rules average over situations that differ, and the
average can look certain. Asked for by John Laird, 2026-12-23: something on a need basis, driven by
impasses or failed expectations, that adds no decisions when all goes well and keeps no records in
working memory. It works without an internal action model.

**The impasse** (`decide confidence expectation on`, `kernel/expect.rs`). RL already works out how far
a real reward, with what follows it, is from the value its operator had. When it falls short by more
than the margin in the top state, the RL rules behind that value are noted. The next time one of them speaks for
a candidate there is a substate with `^impasse failed-expectation` and the operators in question
(`^failed`). What RL rules test is never shown in working memory (John, 2026-12-29; until then there was a
description, `^rule`). The impasse ends when an RL rule has been learned, when the substate has nothing left to do, or with the
budget. It does not need `decide confidence impasse on`, and by itself leaves exploration as it is.

**When it stops.** If the substate finds nothing new to test, its RL rules are marked with how many of
them there were for the operator. A failure leads to another impasse only if one of the operator's
rules is unmarked, or if fewer rules speak for it than were marked. This is a small table outside
working memory, which starts again when a rule is excised and is not saved.

**The library** (`library/attend.soar`). A problem space with one operator, attend, which knows nothing about the rules.

1. It is proposed for each property of the situation: a symbol or an integer on the operator, on the state, on what these point to, on
   the input link and what that points to, or on what a relation on `^world` ties to an argument of the operator; or the same value in two
   of the operator's things (the block and the place have the same color). One is picked at random unless the task adds preferences.
2. The first time, nothing applies it, and in a second substate a rule returns `^tried yes`. The chunk recognizes that property for that
   operator from then on. This is how the agent knows what it has tried.
3. Then it applies: it tests the property in the state above and returns a numeric preference of 0. The chunk is an RL rule for operators
   of that name in that task, with the property as a constant, or one variable in two places for a relation.
4. What is recognized at the start is rejected. Two properties together come when each has been tried alone; `^attend-limit 1` on the state turns that off.

This is close to the way Miller's SCA learns concepts from general to specific, but a step is taken only after a failure. Operators need a
`^name`. The kernel leaves out of these chunks why the operators above were selected (operator selection knowledge).

**Test** (`tools/confidence/attend.py`; results/attend-2026-12-29.txt). A thing with 6 properties of 3
values each, two operators, and a payoff that depends on one property (or on two together), a
different one for each operator. 2,000 trials, 20 seeds, 20% of the payoffs flipped. Regret is over the last 400
trials, and includes about 0.015 to 0.025 for epsilon-greedy exploration.

| RL rules | one property matters | two matter together | impasses | in the last 400 trials |
|---|---|---|---|---|
| general only | 0.092 | 0.128 | | |
| the library, one at a time | 0.017 | 0.069 | 50 | 0 |
| the library, up to two | 0.014 | 0.034 | 362 | 0 to 1 |
| templates for all, by hand | 0.016 | 0.032 | | |
| templates for what matters, by hand | 0.014 | 0.015 | | |

An impasse takes about 2 decisions. In a second task (tests/confident_chunks.rs) the property
that matters is on an object the operator points to. It showed that the library did not look there,
which it now does for any task. The version before 2026-12-29, which read the rules, had 0.019, 0.060, 0.014 and 0.030.

**In puzzles** (`tools/confidence/general/attend_puzzles.py`; results/attend-puzzles-2026-12-29.txt). RL alone, without lookahead or a model; 20 tries, another start
each time, at most 200 actions a try, one property a rule.

1. **With a reward only at the goal it does not help.** At the margin of 0.1 there is no failed expectation: a step without progress falls short by a tenth
   of a value that is itself small. At 0.001 nearly every step is one, 74 to 127 impasses a run, and the new rules' values stay near 0. The goal is
   reached in 16% of the last four tries, for 25% with one general rule an operator (sorting, 8 seeds). In the first 4 seeds it was 62%, which did not hold.
2. **With a reward for each part of the goal reached or lost, it does in sorting.** The task's `^achieved` gives it, as the change of a potential, which
   leaves the best way to act as it is. All agents get the same reward. Sorting, 16 seeds, actions with decisions beside them:

| RL rules | first four tries | goals | last four tries | goals |
|---|---|---|---|---|
| one for each operator | 160 (162) | 33% | 172 (174) | 25% |
| one for each whole situation | 92 (94) | 82% | 16 (18) | 100% |
| general, more specific after failures | 26 (60) | 100% | 5.7 (11) | 100% |
| both | 16 (37) | 100% | 5.1 (9) | 100% |

   Standard errors: 6 to 8 actions in the first two rows (2 at the end of the second), 4 and 2 in the first four tries of the others, 0.5 at the end.
   The very first try is won in 16 of 16 runs, for 8 of 16 with a rule for each situation. Without relations as properties, the last four tries take 36 actions (14; 8 seeds) for 5.3.
3. **Not in the five puzzle** (8 seeds). General and more specific rules reach the goal in 28% of the last four tries, and rules for each situation in 84%; together 38%, so
   there the general rules do harm. Parts of the goal must be undone on the way there, which one property of a move does not say.
4. **More puzzles, after a fix.** `library/progress.soar` holds this reward now, and the noted failure stays over init-soar as the RL rules do
   (before, a failure at the last step of a try was lost, so puzzles with dead ends never had an impasse). See the next section.
5. Two properties together do not finish: a puzzle has about a hundred properties, so thousands of pairs.

**A reward for parts of the goal** (`library/progress.soar`, optional; John, 2026-12-29; results/progress-2026-12-29.txt). It reads `^desireds.achieved`, and does
nothing useful where the goal is one part, as in most of the puzzles (Hanoi, blocks world, mazes, crossings). It works in the top state only, so not in lookahead. RL alone in the 15 puzzles
with several parts that were tried, 20 tries:

1. **By itself, with a rule for each situation, it helps some** (8 seeds): goals 32% for 21% in the first four tries (difference 11, standard error over puzzles 4), 65% for 58% in the
   last four (6, 5). Most in sorting, sujiko and suko; the fox, goose and bean are worse at the end (56% for 81%).
2. **General to specific with it gains in sorting only.** With new seeds (31-38) sorting takes 49 actions (16) in the first four tries and 27 (19) in the last, for 93 (13) and 16 (3)
   with a rule for each situation: one run of 8 lost most of its tries. Added to the rules for each situation: 27 (6) and 4.8 (0.4), and no try lost.
3. **Elsewhere it does not help or does harm.** Added to the rules for each situation, goals in the last four tries: knights 34% for 100%, five puzzle 38% for 62%, sujiko 34% for 72%,
   suko 6% for 50% (8 seeds each). In the first 4 seeds sujiko and suko looked better with it, which did not hold. Some runs of n-queens, n-kings, n-knights and
   the jealous husbands do not finish: boards have too many properties.

So one property for each rule is enough where a move is good or bad by itself. Where that depends on what else is the case, the general rules average over it, and their values, which add
to those of the exact rules, mislead.

**Together with the uncertain impasse** (`tools/confidence/both.py`; 1,000 trials, 6 seeds, two properties
matter, 20% of payoffs flipped). The two answer different questions: the uncertain impasse asks which operator is better,
the other one what its rules should test. Only one is there at a time, and neither arises inside the
other. With both on, an unresolved decision goes to an uncertain impasse first, once after a failure. The
other one follows at a later decision if the operator's rules got no simulated evidence, or if
the model's error is above the margin. So where a model is right it has the say, about chance
too, and its chunks already test what it depends on.

| Model | Impasses on | regret, last 200 trials | decisions per trial |
|---|---|---|---|
| none | uncertain | 0.118 | 2.0 |
| none | failed expectation | 0.046 | 3.0 |
| none | both | 0.046 | 3.0 |
| of both operators | uncertain | 0.000 | 217 |
| of both operators | both | 0.001 | 301 |
| of one operator | uncertain | 0.007 | 27 |
| of one operator | both | 0.020 | 55 |

**Operators that simulation says nothing about** (`kernel/silent.rs`; John agreed 2026-12-24). An operator is
silent if its RL rules got no evidence in an uncertain impasse although the substate had its chance: its time was up
and no other candidate got any either, or the candidates together had seven pieces of evidence for each of them. The error of a silent operator
is counted with the model's error, as something that thinking cannot reduce, so an uncertain impasse
arises only where the rest of the error can still be reduced. It is tried again after 1, 2, 4, ... decisions of the agent, in
this situation or others (since 2026-12-25; before, only those in the same situation counted), because a
model may cover some situations only, or be learned later. Before this, a model of one operator took 427
decisions per trial with both impasses on, and no model 4.0. In the case of one operator with only the uncertain
impasse, regret rises from 0.008 to 0.021 for a quarter of the thinking (6 seeds). Blackjack, dice and maze (8 seeds) are
about as before: regret 0.0072, 0.0031 and 0.0077, from 0.0063, 0.0036 and 0.0077.

Open:
- **Many properties.** With 20, one at a time, the regret after 4,000 trials is 0.071, against 0.044 for
  templates for all of them and 0.108 for the general rules. Up to two together would need thousands of rules.
- **Properties that never repeat**, such as a counter on the state. There is always a new value, so it
  does not stop: with a counter in view nearly every impasse learned a rule for one of its values.
- Which property to try is random. Episodic and semantic memory are not used yet.
- Limit 2 tries every pair after enough failures, also where one property is enough: noise
  looks like a failure.

## Past episodes in place of an action model

Asked for by John Laird, 2026-12-24, as the step after the failed-expectation impasse. `library/recall.soar`
lets lookahead go on where the agent has no rules that apply an operator in the copy of the
situation. In the operator no-change impasse that follows, it asks episodic memory for the last time the operator was used in
the same situation (`^require`), steps to the next episode (`^next` with `^changes only`), and makes those
changes in the copy. The two commands are from John's action-model library of December 2026.

- **Only on need.** It runs in that impasse and adds no decisions to the agent otherwise. With `epmem --set phase selection`
  the episode holds the selected operator, so nothing has to record the action.
- **Only the real state is stored.** Substates ask, and are neither stored nor retrieved (John, 2026-12-24).
- **No setup by task or operator**, except that what the agent works out itself (here, that its goal is
  reached) must be excluded from episodic memory. Otherwise it would come back as part of what happened.
- **An operator never used in that situation gives no prediction**, and lookahead gives the simulation up.
- At most 5 moves of a simulation are answered this way (`^walk-limit`).

**A change in the kernel** (`silent.rs`). Simulations now run into operators that nothing can
predict. The values before them inherit that uncertainty, and the impasse used to think on to the end of its budget. Such an
operator's error now counts as one that thinking cannot reduce, wherever it comes up in a simulation. In the maze below
with six goals this cut the decisions of an agent without a model from 153,076 to 10,878, for about the same number of moves.

**The test** (`tools/confidence/recall.py`): Sutton's Dyna maze, 9x6 cells, deterministic, 60 episodes, 8
seeds. RL rules test the cell, the goal and the move. The goal is always the same, or one of six at random. The numbers are
moves beyond the shortest way, per episode.

| Goal | Agent | Episodes 1-15 | 16-30 | 31-45 | 46-60 | All | Decisions | in 31-60 |
|---|---|---|---|---|---|---|---|---|
| one | RL only | 168.4 | 18.0 | 4.4 | 4.5 | 48.8 | 3,900 | |
| | uncertain impasse, no model | 47.9 | 6.1 | 5.8 | 5.3 | 16.3 | 5,800 | 1,400 |
| | episodes | 70.8 | 2.4 | 2.6 | 2.2 | 19.5 | 152,600 | 3,700 |
| | episodes and elements | 81.6 | 2.8 | 2.9 | 2.6 | 22.5 | 76,900 | 1,400 |
| six | RL only | 158.7 | 84.6 | 56.0 | 49.0 | 87.1 | 5,900 | |
| | uncertain impasse, no model | 58.6 | 21.8 | 6.6 | 5.4 | 23.1 | 10,800 | 2,000 |
| | episodes | 77.4 | 6.7 | 2.0 | 1.4 | 21.9 | 303,200 | 47,300 |
| | episodes and elements | 41.5 | 25.2 | 1.6 | 1.8 | 17.5 | 146,800 | 12,300 |

The first 15 episodes vary widely. Over 24 other seeds they took, in extra moves per episode (standard error):
one goal, no model 53.2 (7.8), elements 33.5 (4.1); six goals, no model 94.6 (9.2), elements 59.0 (9.2). Both differences are clear of chance (2.2 and 2.7 standard errors).

The first version of `recall.soar` (pull request 19) had two mistakes, so the numbers given with it no longer hold. Its
count of moves was kept where changing it ended the substate, so imagined walks stopped after one or two
moves instead of five. And a proposed operator that differed between two episodes counted as a change of the state.

### Model elements

`library/elements.soar` (load it after `recall.soar`), after the model elements of John's December library: what an
operator did in a situation is kept in semantic memory first, and becomes a rule after 3 confirmations and no violation.

- **An element** holds the situation, the operator, the changes, the counts of confirmations and violations, and the oldest and newest
  episode it was checked against.
- **It is checked in the impasse, when a prediction is needed**, against another episode of the same
  operator in the same situation: older ones first, then what has happened since. The same changes confirm it. Others make
  it unreliable for good, and then episodes predict. With no other episode to check, it predicts as it is.
- **After 3 confirmations** (`^confirmations`) it predicts without a check, and chunking compiles that.
  Use `chunk only`: the library marks just these substates, so nothing unconfirmed is compiled. The rules test the
  situation and the operator as constants, in imagined states only, and make the changes with no impasse.
- **No decisions are added outside the impasse.**

In the maze this halves the decisions. In the second half of the run with six goals it takes a quarter of those with
episodes alone, and with one goal as many as without a model. An agent learned about 240 to 280 rules.

Open:
- **Cost.** Over the whole run the agent still makes 13 times the decisions of one without a model. Most come early, while
  little is confirmed.
- **One element is one exact situation**: all constants on the state. One irrelevant property that keeps changing would
  end the predictions, and nothing carries over to a similar situation. The properties that RL rules test are what should be compared.
  Structures are neither compared nor changed; for objects John's library has the mapping. An attribute
  that is absent is not tested by a compiled rule.
- **Chance.** An outcome of chance that comes out the same in the first four episodes checked is compiled, for a
  50:50 chance 1 time in 8. The rule is not taken back. An unreliable element falls back on the last episode, which is one outcome and
  not the odds.
- **A remembered outcome is not new evidence**, but it is counted as simulated evidence. This does no harm in a
  deterministic world.
- A random walk of 5 steps rarely finds a goal that the RL values say nothing about yet.

### Everything together

On 2026-12-24 `library/all.soar` loaded all libraries with one set of settings (since then without elements and attend; see the next section).
`tools/confidence/together.py` runs it, and the same with parts left out, in three tasks: the maze with six goals, a part of
John's Workroom (5 places, 3 things, 4 goals), and a blocks world in which moving a block breaks those above it
(4 blocks, 4 goals). The agent knows which operators are legal and when its goal is reached, and not what its operators do. Reward comes
only at the goal. 8 seeds; the score of an episode is 0.95 to the power of the moves it wastes, 0 if it fails. In brackets: standard error;
then thousands of decisions in the first and the second half of the run. Full output: `tools/confidence/results/together-2026-12-24.txt`.

| Agent | maze | Workroom | blocks | Workroom that changes |
|---|---|---|---|---|
| RL alone | 0.69 (0.02), 1.6 + 0.6 | 0.64 (0.04), 1.6 + 0.5 | 0.10 (0.03), 0.4 + 0.4 | 0.35 (0.01), 2.5 + 1.8 |
| lookahead, no model | 0.63 (0.03), 10 + 3 | 0.60 (0.05), 23 + 7 | 0.13 (0.05), 8 + 5 | 0.36 (0.02), 43 + 26 |
| with recall | 0.81 (0.02), 258 + 59 | 0.74 (0.02), 139 + 54 | 0.38 (0.03), 47 + 83 | 0.47 (0.02), 150 + 137 |
| with recall and elements | 0.80 (0.02), 155 + 12 | 0.72 (0.02), 92 + 41 | 0.29 (0.06), 47 + 66 | 0.47 (0.02), 137 + 137 |
| given a right model | | 0.93 (0.02), 48 + 4 | 0.94 (0.01), 80 + 17 | |

"Workroom that changes": the brush and the drill are in another place in each episode.

- **A model learned from episodes helps in all four**, and lookahead without one does not.
- **Elements do not raise the score. They save decisions**, and only where situations come back (the maze: a fifth in the second half). In the
  Workroom that changes they save none, and a run takes four times as long as with recall alone (644 s against 149 s).
  In the blocks world the lower score is within chance (1.4 standard errors).
- **The price is high**: 60 to 160 times the decisions of RL alone. It pays where a real move costs much more than a decision.
- **What is missing is a model that covers new situations.** With a right model the blocks world is nearly solved. A copy of the exact situation
  predicts 46% of moves 50 to 150 in a random walk there, and 34% in the Workroom; the most similar episode with the same operator would be
  right in 77% and 94%, and wrong in 22% and 3% (worked out outside Soar). A quick version of that in the agent did worse in the blocks world (0.13, 4 seeds) and was
  not looked into.
- **attend never acts here.** When one RL rule tests the whole situation there is nothing to add, and the runs are identical. When it starts from
  general rules it stays far behind RL alone (Workroom 0.24 against 0.67 in trial runs with 4 seeds; a smaller margin gives more impasses, and most runs
  did not finish). It is for tasks that reward each move.
- **Values worked out again from the one-step records** (`records`) are worth keeping: without them the Workroom takes twice the decisions for the
  same score. `kinds` and `judge` make no difference in the blocks world: they are for models that are wrong, and one copied from
  episodes in a deterministic world is right.

### Objects, general elements and exploration

Asked for by John Laird, 2026-12-25, in this order. What counts is actions in the world, with decisions beside them, and how good the
learned model is.

**Objects and relations** (`library/world.soar`). The libraries read a situation in the form of World-Conventions: objects with
`^object-handle`, relations with `^argument1` to `^argument3`, all on `^world`; the problem space says what is copied. Lookahead
copies the world. A situation is compared as facts (`relation on a table`, `property drawer state open`), worked out only in the
substate that asks. Constants on the state still work.

**General elements** (`library/models.soar`, in place of `elements.soar`). An element names an object by its part in the operator:
`argument1`, `on of argument1` (what argument1 is on), `on to argument1` (the one thing on it). So what one block did tells what
another will do.

- The first time an operator comes up in an uncertain impasse, its episodes since the last time are looked at, the newest first. The same changes as an element:
  the element keeps the conditions that both have. Otherwise there is a new element.
- The most specific element whose conditions hold predicts. If none holds, one whose changes are possible does. Otherwise there is no prediction.
- After 3 confirmations and no violation an element is compiled to rules with variables for the objects. They act in imagined states
  only, with no impasse.
- As before, all of it happens in the impasse, only the real state is stored, and nothing is declared by the task.
- The limit on an imagined walk is 50 moves, not 5. (It did not work where the model makes a move at once; see "How long an imagined walk may be".)

**Exploration** (`library/explore.soar`). If no simulation of an impasse came to a reward, the operator that led soonest to something the
model cannot predict is preferred, once. Before a first task there is no reward, so this is also how the agent explores then.

**A task generated from English** (`tools/confidence/english.py`). The blocks world of the Rosie script in SoarGroup/soar-lean-agents, with its
rules as they are; `agents/english.soar` stands in for the Soar library around them. The same tower is the start of each episode,
and the shortest way is 4 moves. 8 seeds, 60 episodes; in brackets the standard error.

| Agent | actions | decisions | episode 1 | 2 | 3 | the rest |
|---|---|---|---|---|---|---|
| RL alone | 490 (73) | 550 | 47.4 | 15.0 | 9.0 | 7.3 |
| `all.soar` | 243 (1) | 5,306 | 6.2 | 4.2 | 4.2 | 4.0 |

One element covers its whole `move`: `on`, `below` and `clear`, for all blocks and places. As generated, `move` is
also proposed for a block onto itself; `english.soar` rejects that.

**The three tasks of the last section**, now in objects and relations. 60 episodes, 8 seeds (`FORM=objects tools/confidence/together.py`; full
output in `tools/confidence/results/objects-2026-12-25.txt`). The model is scored outside the agent: before each real move, what would the learned
model say?

| Agent | maze: actions | decisions | Workroom: actions | decisions | blocks world: goals reached | score | decisions |
|---|---|---|---|---|---|---|---|
| RL alone | 2,032 (247) | 2,200 | 2,218 (232) | 2,300 | 5% | 0.04 (0.02) | 400 |
| `all.soar` | 670 (22) | 91,200 | 773 (82) | 194,600 | 74% | 0.72 (0.06) | 66,500 |
| the same, after 50 moves of exploration | 702 (26) | 77,500 | 762 (108) | 214,900 | 86% | 0.84 (0.02) | 69,900 |
| given a right model | 560 (10) | 78,300 | 333 (29) | 50,100 | 91% | 0.90 (0.01) | 70,400 |

In the blocks world a broken block ends the episode, so fewer actions are not better there; the score is that of the last section. The actions
of the exploration are counted. One of the 8 Workroom runs with exploration did not finish in 40 minutes and is left out; as the slowest run it may well
have been a poor one, so that row may look too good.

- **A general model takes about a third of the actions of RL alone** in the maze and the Workroom. Episodes alone took 1,491 (113) in the maze, and reached
  14% of the goals in the blocks world (that run with constants on the state, the form recall was built for).
- **The learned model is good**: right about 94 to 96% of the moves made, wrong about none in the maze and 4 to 6% elsewhere, and silent about the rest.
- **The Workroom is still at twice the actions of a right model.** Most go into the first episodes: the first
  alone takes about 40 to 200, because a goal many steps away is rarely found by random simulations.
- **Exploring first is not worth its actions by these numbers**, except perhaps in the blocks world, where mistakes are final (0.12 higher, 1.9 standard errors).
  In the maze it costs 32 more actions than it saves, within chance.
- **The price in decisions** is 40 to 170 times that of RL alone, nearly all in the first half of a run. A decision takes 1 to 6 ms here.
- **What is wrong in the blocks world**: elements name what is directly on or under an argument, and moving a block breaks all that is above it.
  (A likely reason, not traced case by case.)
- Not run in this form: `elements.soar` and recall in the Workroom (more than 12 minutes a run).

**Kernel**, found on the way: elements removed from working memory no longer enter a goal's dependency set (some long runs hung on it; no small test
shows it yet); `matches` on nested negated conjunctions no longer ends the program (`tests/matches_nested.rs`); RL templates look for a duplicate
before they make a name; large output links are compared in linear time.

### Forty-one tasks generated from English

John Laird, 2026-12-25: as many of the existing generated tasks as possible. They are the Rosie teaching tasks of SoarGroup/soar-lean-agents.
`tools/confidence/tasks.py` puts the same things around every one, worked out from its rules, so nobody sets anything up for a task:
the reward (1 for `^goal-met`, -1 for `^failure` or when nothing can be done), one RL rule per operator that tests the whole
situation, and a cut after 200 actions. 20 episodes, 4 seeds, at most 90 seconds a run. Every task is in
`tools/confidence/results/tasks-2026-12-25.txt`; here are averages over the tasks of a kind.

| Kind | tasks | goals reached: RL alone | learned model | right model |
|---|---|---|---|---|
| Blocks (Hanoi, sorting, frogs) | 8 | 75% | 83% | 99% |
| Chess (queens, knight's tour) | 5 | 41% | 98% | 85% |
| Grid (mazes, sliding tiles, sokoban) | 7 | 76% | 84% | 95% |
| Logic (sudoku, kakuro) | 8 | 11% | 61% | 77% |
| River crossings | 5 | 11% | 20% | 52% |
| Side swapping | 4 | 40% | 73% | 73% |
| Solitaires | 4 | 73% | 88% | 93% |
| **All** | 41 | 47% | 73% | 84% |

- **Goals**: more than RL alone in 21 tasks (by over 2 standard errors), fewer in 2, no clear difference in 18, where several are easy for both.
- **Actions for each goal reached**: 0.37 times those of RL alone (geometric mean of the 29 tasks where both reach it), 1.55 times those with a right model (38 tasks).
- **Decisions**: 28 times RL alone (median). About as many as with a right model.
- The right model is the task's own rules for imagined states. It can do worse than the learned one, as in the chess problems: it takes more
  decisions there, and some runs were cut by the time limit.

**What the tasks needed that the libraries did not have.** None of it is about one task.

- `^share-relation`: relations that never change are read, and named from: `step-1 of argument2`.
- Names for things further away: `on to step-1 of argument2` (the peg that is jumped over), `the available clear`, `the opposite`; and values: `number of argument2`.
  In the first trial (1 seed) the learned model reached 20% of the goals in sudoku, 15% in peg solitaire and 40% in the knight's tour; now it is 72%, 74% and 98%.
- An operator that thinking could not help with is tried again after 1, 2, 4, ... decisions anywhere. Counting those in the same situation only, the start of
  an episode was tried again after 8 episodes. Sokoban went from 0% to 95% in a trial with 1 seed, and is at 76% over 4.
- -1 for a losing state. With 0 the agent has no reason to avoid it.

**Where it falls short**

- *King and lazy stacking frogs* (41% and 75%, RL alone 55% and 92%): the operator adds up block counts, and an element could not say a sum. See "Numbers that change" below.
- *Traveling salesman* (40%, RL alone 60%, right model 100%): the last move does something else than the others, and is seen only at the end of a run. (A likely reason, not traced.)
- *Jealous husbands and wives* (12% and 5%, right model 82% and 79%): 11 moves, many ways to lose, and most runs were cut by the time limit.
- *Family crossing, missionaries and cannibals, knight swapping*: no agent gets there, not with a right model either (at most 10%).
- *Survo* 28% (15), right model 71%: not looked into.

**Changes to the tasks.** The river crossings have search control that was added by hand and names the situation each operator leads to. That is a
model, so it is left out for all agents (with it, all three solved the family crossing in about 10 actions). In the frogs tasks Soar drops the variable of `{ <m> 0 }`, so the
rules that count blocks fail; the runs use `{ <m> <= 0 }`. Left out: tic-tac-toe, where the other player moves; copies of other tasks; and six (jigsawdoku, kenken twice, logi-five, and the second
eight-puzzle and peg solitaire) that gave nearly the same numbers as another in the trial.

### Numbers that change

John Laird, 2026-12-25: "then work on sums". An operator that adds up numbers had one element for each pair of numbers. Now an element says what the
new number could be, and later episodes leave what is always so, as with the conditions:

- a number (`0`), the number of a part (`block-count of argument1`), or the old number with something added or taken away: a part's number, or
  a constant (`+1`). After one episode several of these can be so. The first in the order part added, part, number, part taken away, constant predicts.
- If nothing is left in common, the episode is another element. A number that no such step explains (a product, a maximum) still gets one element per case.
- It is worked out only in the impasse, and nothing is declared. The compiled rules have the sum in them: `^block-count <b> - (+ <b> <k>)`.

The frogs tasks, 4 seeds, 20 episodes; standard error in brackets.

| Task | goals: RL alone | learned, before | learned, now | right model | actions for each goal: RL alone | before | now | right model |
|---|---|---|---|---|---|---|---|---|
| king | 55% (8) | 41% (15) | 84% (3) | 98% (1) | 71 | 89 | 22 | 5.8 |
| lazy | 92% (3) | 75% (5) | 84% (3) | 99% (1) | 12 | 38 | 16 | 5.7 |
| stacking | 92% (3) | 92% (1) | 98% (2) | 99% (1) | 21 | 21 | 8.9 | 5.5 |

- Decisions a run: king 18.7 thousand (7.7 before, right model 19.8), lazy 5.7 (3.1), stacking 15.1 (6.2).
- With constants only (`+1`, no parts added), the same three tasks came out about the same (84%, 82%, 98%): what helped here is that a changing number no longer splits
  elements. That real sums are learned and compiled is shown by `elements_say_a_sum` in `crates/soar-core/tests/recall.rs`.
- Other tasks: the ten with a changing number or position, 4 seeds, are the same within chance (largest change 3 points); 27 more (26 with 1 seed) reach the same
  number of goals in all but three, which are better. Knight swapping was not run again. (`tools/confidence/results/sums-2026-12-25.txt`)
- What is left in the frogs tasks: a move takes all the blocks of a pile, and an element names each block of a pile of two or more by its own name, as it
  cannot say "everything on argument1". (Seen in how elements are named; not measured.)

### Where the decisions went, and fewer of them

John Laird, 2026-12-26: "yes" to finding where the decisions go. Counted by operator in 12 of the 41 tasks (trace level 1, 1 seed): 1 to 6% of the decisions
are the agent's own moves. The rest is in uncertain impasses, and most of these ended at their limit of 500 decisions, undecided. Sorting thought for 500
decisions about the same choice in each of its last 11 episodes. The reason: an outcome was taken to have a variance of 1 until there was evidence, for each RL
rule alone, so each of them needed about 30 simulations. Yet in these tasks an operator does the same thing every time.

**Now the agent notes how long nothing has surprised it** (`decide confidence calm`). A surprise is an outcome unlike the earlier ones of the same RL rule and kind,
by present values. After 30 outcomes without one the assumed variance is half of what it was, after 270 a tenth. One surprise, and it is back at the start.
It is one count for the agent: nothing in working memory, no decisions, nothing for a task to say.

40 of the 41 tasks (not knight swapping), 4 seeds, 20 episodes (`tools/confidence/results/calm-2026-12-26.txt`):

| Learned model | before | now |
|---|---|---|
| goals reached | 74% | 75% (mean change +1.5, standard error 1.7) |
| actions for each goal | 1 | 0.87 times (within chance) |
| decisions for each episode | 1 | 0.56 times (median and geometric mean) |
| decisions against RL alone (median) | 29 times | 22 times |

With a right model: decisions 0.46 times, goals the same (84%), 10 times RL alone (was 23).

- **Better**: jealous husbands 12% to 48% (difference 36, standard error 20), jealous wives 5% to 51% (10). Before, the time limit cut most of these runs.
- **Worse**: sudoku 72% to 56% (6), peg solitaire 74% to 62% (4). The reason is in the next section; it was not settling too early.
- **No fewer decisions**: n-queens, n-kings, n-rooks, mahjong, king and stacking frogs. Nearly every episode is a new situation there, or the learned model is
  corrected often, which is a surprise.
- **Where chance matters nothing is lost**: dice regret 0.0046 (0.0006), before 0.0057 (0.0008), 30 seeds; blackjack 0.0059 and 0.0071 (5 seeds); chains the same;
  `life` with 67 thousand decisions for 71 and the same regret.

Tried and left out: a limit of 100 or 200 decisions (100 loses goals), `z 1` or `variance 0.1` (settings for one kind of world), waiting before thinking about
the same choice again (little gain), and a variance pooled over all operators (as good here, but dice regret doubled).

### Exploring only what is open

Sudoku and peg solitaire lost goals with `calm`. Traced in 6 tasks (sudoku, killer sudoku, shuffle, peg solitaire, n-queens, golf solitaire; learned and right
model, episodes 11 to 20): 75 of 480 episodes were lost, and in 68 of them the agent had found two or more operators to be equally good, and then explored
(epsilon 0.1) among *all* operators, those it knew to be losing too. A better operator was already taken without exploring, but not one of several equal ones.
`calm` only brought this out: the agent is certain sooner, so it makes more of its moves this way.

**Now the exploration policy picks only among the operators that are not clearly worse than the best one.** Nothing new to set; without
`decide confidence impasse on` exploration is as before.

40 tasks as above (`tools/confidence/results/open-2026-12-27.txt`; averages of the 40, RL alone 48%):

| | before `calm` | with `calm` | now |
|---|---|---|---|
| goals, learned model | 76% | 77% | 83% (+5.2, standard error 1.6) |
| goals, right model | 86% | 86% | 93% (+7.1, 1.5) |
| actions for each goal, learned model | 1 | 0.87 times | 0.83 times (0.11) |
| decisions for each episode, learned model | 1 | 0.56 times | 0.56 times |

(The 74 and 75% above count knight swapping as 0.)

- Learned model: sudoku 56 to 86%, peg solitaire 62 to 74%, jealous husbands 48 to 88%, jealous wives 51 to 85%. No task clearly worse.
- With a right model 31 of the 40 tasks now reach 99% or more.
- Dice, chains, coin tosses and blackjack regret are the same as before, `life` within chance.
- What it gives up: a move wrongly taken to be worse is not tried again by chance. That was already so when one operator was better than all others.

### Learning from the last move too

The largest gaps between the learned and a right model were in survo (30% of goals, 96% with a right model) and traveling salesman (51%). Causes:

1. **`init-soar` empties an episodic memory without a file**, as in Soar 9.6.6 (where `append on` is only for files). The last move of a game was therefore never
   learned from, and in survo that is often the only move. New, in Soar-Rust only: `epmem --set append memory` keeps the episodes over `init-soar`.
   `on` and `off` are as in 9.6.6. `library/all.soar` sets it.
2. **An operator that thinking had brought nothing on was tried again only after 8, 16, 32, ... decisions**: many games, when a game is lost after one move. Now after
   1, 2, 4, ... And an operator that an impasse had no time to reach no longer counts as one.
3. **With all episodes kept, an impasse could be spent reading hundreds of them** (five-disk Hanoi fell from 53 to 33%). `models.soar` now reads at most the newest 20 each time.

40 tasks as above (`tools/confidence/results/kept-2026-12-27.txt`; averages of the 40, RL alone 48%):

| | before | now |
|---|---|---|
| goals, learned model | 83% | 88% (+5.2, standard error 1.8) |
| goals, right model | 93% | 93% (+0.2, 0.2) |
| actions for each goal, learned model | 1 | 0.91 times (0.04) |
| decisions for each episode, learned model | 1 | 1.12 times |

- **Better**: traveling salesman 51 to 94%, survo 30 to 66%, shuffle 72 to 95%, five-disk Hanoi 56 to 78% (standard error 22), suko 68 to 89%, sokoban 65 to 85% (17), peg solitaire 74 to 92%.
- **Worse**: lazy frogs 91 to 74% (25) and stacking frogs 99 to 81% (12). Many of these runs were cut by the limit of 90 s while other programs ran; repeated
  without them, they reach 97 and 96%, still cut after 11 to 15 of the 20 episodes. So the frogs and n-knights take more time than before.
- **More decisions for nothing**: n-queens, n-kings and n-rooks take 2.5 to 3 times as many, and were at 100% already.
- **Still at 0 to 2%**: family crossing and missionaries.
- Dice, `life`, blackjack and chains are as before. With a model of one operator of two, 5.1 decisions per trial for 4.3; with none, 11 uncertain impasses for 8 (`both.py`).
  The maze of `recall.py` takes a fifth to a half more decisions with a model that is missing or learned.
- An outcome of chance can still be compiled when it comes up the same several times in a row (1 of 10 seeds in a coin toss with 3 confirmations).

### The selection space and the lookahead

Two ways to answer a decision with a right model: John's selection space (soar-library: iterative deepening from the state, results kept in chunks) and
`lookahead.soar` (play on to the end with the current RL values, results kept in those values). The question was whether they combine. The 40 tasks as above, a right model,
4 seeds, 20 episodes, 90 s a run (`tools/confidence/select.py`, `results/select-2026-12-27.txt`):

| | goals | tasks with no game finished in 90 s | actions for each goal | decisions for each episode | decisions in the first game |
|---|---|---|---|---|---|
| lookahead alone | 93% | 0 | 1 | 1 | 1 |
| selection space alone | 85% (-8.0, standard error 5.7) | 5 | 0.97 | 0.87 (standard error 45%) | 0.78 (42%) |
| one step of selection at each tie, its values as starting values of the RL rules | 89% (-4.2, 3.7) | 0 | 1.26 | 2.0 | |
| **selection space for 1,000 decisions, then the lookahead** (`library/search.soar`) | 93% (0.0, 0.8) | 0 | 1.00 | 0.82 (14%) | 0.59 (21%) |

(Actions and decisions: times those of the lookahead alone, geometric means over the tasks where both have a number. RL alone reaches 48%.)

- **The selection space alone** wins nearly every game it finishes, with the shortest solution, and replays it with about 10 decisions a game. It finishes no game in Hanoi with 4 and
  5 disks, jealous husbands and wives, and missionaries, and only some in sokoban, traveling salesman, kakuro and survo.
- **One step at each tie** does not help: a step sees only an end that is one move away, and it is paid for at every new situation.
- **With a limit**, the search wins the short tasks and the lookahead the long ones. When the time is up the agent learns one rule, that this task is `^by lookahead`, so it pays
  for the search once. It is no better than the lookahead alone in goals. It saves decisions in 18 of the 40 tasks and costs more in the others, most where the search gives up.
- **Worse**: five-disk Hanoi 75% (one seed of 4 walks in circles; the lookahead alone has 91%, with the same trouble in one seed) and survo 86% (96%). Neither is clear with 4 seeds.
- **Family crossing** shows what a fixed limit costs: the search alone finds the way after 45,000 decisions and wins 100%; the lookahead alone and the two together win 0%.
  Missionaries is won by none of them.
- **`chunk allow-uncertain-operators confident`** must be off here: it compiled a result of the search that was so costly to match that shuffle ran out of memory.
- soar-library needs a small change for this (rules that leave out the substate of `evaluate-operator` must leave out the lookahead's too); `select.py` makes it in a copy.
- Not done: the same with a learned model.

**Chunking in 13 of these tasks.** Their files say `chunk never`, so in all runs with a learned model above, its elements were never compiled there. With chunking on (7 of the
13 run, then stopped), it is worse: n-queens 100 to 70% of games, n-rooks 100 to 88%, n-knights 96 to 84%, kakuro 77 to 50%, traveling salesman 93 to 50% with 2 games done in 90 s for 20,
and one run of 11 GB. The compiled elements test several relations of the same kind that nothing ties together, which is costly to match. So `chunk never` stays, and the results above stand as
results without compiling in these tasks.

### The task families

The same four agents on the task families of soar-lean-agents (`Tasks/Families`), with a right model, 4 seeds, 20 episodes, 90 s a run. The stored agents of the families cannot use RL:
most have no reward and no end to a try. `tools/confidence/families.py` writes them again from the families' own English descriptions, starts, goals and cages, as 28 problems in 8 families
(`results/families-2026-12-28.txt`).

| goals | RL alone | lookahead alone | selection space alone | selection space for 1,000 decisions, then the lookahead |
|---|---|---|---|---|
| blocks world (5 problems) | 88% | 100% | 80% | 100% |
| eight puzzle | 31% | 100% | 100% | 71% |
| water jug, Hanoi, left-right (3) | 95% | 100% | 100% | 100% |
| missionaries and cannibals | 0% | 100% | 0% | 100% |
| KenKen 4x4 (7) | 0% | 78% | 86% | 84% |
| KenKen 5x5 (5) | 0% | 20% | 30% | 28% |
| KenKen 6x6 (4) | 0% | 0% | 0% | 0% |
| knight's tour, 6x6 and 8x8 (2) | 0% | 0% | 0% | 0% |
| **all 28 problems** | 27% | 59% | 55% | 61% |
| all 8 families | 50% | 80% | 66% | 77% |

- **The combination** has 2.0 points more goals than the lookahead alone over the problems (standard error 1.7) and 2.9 fewer over the families (3.7), 1.03 times its actions and 1.18
  times its decisions: no gain. It loses in the eight puzzle: the search's time starts again at each tie, it leads the agent away from the start, and the lookahead then wanders.
- **The lookahead** needs 0.21 times the actions of RL alone for each goal (9 problems where both reach it) and 57 times its decisions for each episode.
- **KenKen**: nearly every simulation loses, so the lookahead learns only where the dead ends are. The selection space goes through them in order, which is better when it ends in time.
- **Knight's tour** is won by none; the selection space finishes no game.
- **An error in the kernel** showed up here and is corrected (`next_situation` in kernel/onestep.rs, tests/rejected_next.rs). In the value worked out again from its outcomes, the best
  operator of the next situation could be a rejected one, whose value is 0 because it is never tried. So dead ends did not carry back where chunks of the search reject operators.
  In kenken-4-1 the combination had 5% of goals with it and has 96% without.
- **Changed**: the knight's tour is one tour (the family counts 100 closed ones), and left-right ends with a goal or a failure (it had rewards of its own).
- **Left out**: hello-world, counting, pyramid, arithmetic and wizards (never two operators to choose from) and tictactoe (an opponent).
- **Fifteen puzzle** (not in the table): its old start could not reach the goal. With the new one, 10 moves from it, RL alone wins 0% and the other three finish no game in 90 s.
- **These problems leave out knowledge that the families' own agents have** (ruling out candidates in KenKen, fewest exits first and backing up in the knight's tour, which block goes
  where, repeated states), so they understate soar-library. The next section has the families' own agents.
- Not done: the same with a learned model.

### The task families' own agents

The families' own rules as they are (`families-world-lean-2026-12-07.zip`), with an end and a reward added, so that all four agents start with the same knowledge. 26 problems in 8
families, right model, 4 seeds, 20 episodes, 90 s a run (`tools/confidence/families_own.py`, `results/families-own-2026-12-28.txt`). In 13 of them the four agents make the same moves:
the rules leave almost nothing to choose. The other 13:

| goals | RL alone | lookahead alone | selection space alone | selection space for 1,000 decisions, then the lookahead |
|---|---|---|---|---|
| KenKen with guesses (4-5, 6-1, 6-2, 6-3) | 45% | 42% | 98% | 98% |
| eight puzzle, fifteen puzzle (2) | 21% | 12% | 100% | 100% |
| missionaries and cannibals | 0% | 100% | 100% | 100% |
| knight's tour, 6x6 and 8x8 (2) | 98% | 62% | 99% | 99% |
| blocks world (3), water jug (1) | 99% | 100% | 100% | 100% |
| **all 13** | 62% | 63% | 99% | 99% |
| all 26 | 81% | 81% | 99.6% | 99.6% |

- **The selection space** has 36 points more goals than the lookahead (standard error 11; the 13 problems). It goes through the operators in order and to a depth, and the families' search
  control (numeric evaluation, repeated states) is written for it. In blocks-world-random it is never asked, as the task makes all operators indifferent: 48 actions, where the other two
  learn to need 2 and 4.
- **The combination** has the goals and actions of the selection space, for 1.6 times its decisions. So here the lookahead adds nothing.
- **The lookahead** stalls when every imagined walk is longer than its budget of 500 decisions: it learns nothing from them, and moves without knowing better, 500 decisions for each
  move. So in the eight puzzle, where these agents never move a tile back, 1 of 4 runs won a game, and in the fifteen puzzle none finished one. The next section is about this.
- **Changed**: one knight's tour in place of 100, and a copy of its state has the squares' `^jump` relations, which the family does not declare (its agent never looks ahead).
- **Left out**: blocks-world-operator-subgoaling-relevant. It needs the means-ends rules of soar-library, which RL and the lookahead do not have.
- Not done: the same with a learned model.

### How long an imagined walk may be

John Laird, 2026-12-28: "yes" to a limit on imagined walks. There was one, of 50 moves (`^walk-limit`, library/recall.soar), but its rules tested the operator after it had been counted. When a
model's rules make the move at once, the operator is gone by then, so with a right model or a compiled one no walk was ever given up. Now they fire together with the count.

A limit that always holds is no answer (right model, seeds 5 to 12 of Hanoi and 1 to 4 of the eight puzzle, 60 s a run, goals of 20 games):

| walks end after 50 moves | Hanoi, 5 discs (31 moves at best) | the family's own eight puzzle (5 at best) |
|---|---|---|
| never (as it was) | 17.0 | 0.5 |
| always | 4.8 | 15.8 |
| the first 3 at each decision | 14.8 | 0 |
| **at half of the decisions, by chance** | 16.0 | 7.8 |

The agent cannot know whether the goal is near and easily missed or far, so a coin decides, once for each impasse (library/models.soar). It takes no decisions and nothing is remembered.

**In the kernel**, `calm` took "nothing has happened yet" for knowledge: after a few hundred outcomes of 0 the agent held all moves to be equally good and stopped thinking, before it had ever
seen a reward. Now the count starts with the first outcome that is worth something. With the limit always on, Hanoi with 5 discs had 14% of goals without this and 60% with it (4 seeds).

Before and after, 4 seeds, 20 episodes, 90 s a run (`results/walks-2026-12-28.txt`; standard errors in brackets):

| | goals | actions for each goal | decisions for each episode |
|---|---|---|---|
| 40 tasks, right model | 93.1% to 93.2% (0.8) | 1.02 times (3%) | 0.92 times (4%) |
| 40 tasks, learned model | 87.8% to 86.1% (1.1) | 1.05 times (4%) | 1.10 times (4%) |
| families' own agents, the 13 with choices, right model | 62.9% to 64.3% (4.6) | 0.85 times (10%) | 0.98 times (13%) |

- **Better**: the family's own eight puzzle (25% to 75% of goals), fifteen puzzle from English (75% to 100%), sokoban (8.1 actions for 13.2) and the pushing maze (4.1 for 6.7).
- **Worse**: the eight puzzle written from English takes 4.5 times the decisions (320 to 1,452 for each episode, goals 100% to 99%), nearly all in one first game of 100,000; the 17 problems written from English that both
  finish change little together (goals 91% to 93%, decisions 1.08 times, standard error 9%).
- **No gain with a learned model**, and a tenth more decisions. King frogs, lazy frogs and Hanoi with 5 discs looked worse with 4 seeds; 8 more seeds show no clear difference
  (-14, -2 and -12 points, standard errors 24, 15 and 17).
- **Still not won**: the family's fifteen puzzle, 10 moves from the goal. By chance no walk gets there, long or short; it takes an order or an evaluation, as the selection space has.

### Imagined walks that spread

John Laird, 2026-12-28: "yes" to imagined walks that prefer what was not tried yet. Before, a walk among operators of equal value (all of them, until something is known) chose by chance.
Now it takes the one with the least evidence (`decide confidence spread on`, the default; kernel/silent.rs). The evidence is what each RL rule already has, so there is nothing new in working
memory and no decision more. It holds only inside an uncertain impasse, and only between operators of the same value: once one is better, the walk follows it. The agent's own moves are as before.

Forms tried (right model, 3 runs or fewer of 45 s; `results/spread-2026-12-28.txt`): taking untried operators first whatever their value was no better. Walks of any length with it do not win the
eight puzzle: spreading needs the short walks of the last section. With them the family's own eight puzzle is won in all games.

4 seeds, 20 episodes, 90 s a run (standard errors in brackets):

| | goals | actions for each goal | decisions for each episode |
|---|---|---|---|
| 40 tasks, right model | 93.2% to 93.4% (0.3) | 0.99 times (2%) | 0.92 times (3%) |
| 40 tasks, learned model | 86.1% to 87.5% (1.1) | 1.00 times (4%) | 0.96 times (3%) |
| families' own agents, 13 problems with choices, right model | 64.3% to 68.7% (2.8) | 0.92 times (8%) | 0.93 times (10%) |
| families from English, 18 problems, right model | 87.5% to 85.8% (1.3) | 0.98 times (3%) | 0.83 times (18%) |

- **Better**: the families' own eight puzzle 75% to 100% of goals with 0.37 times the decisions; the one from English 1,452 to 66 decisions for each episode; Hanoi with 5 discs with a learned
  model 45% to 79%, which was the loss of the last section.
- **The family's fifteen puzzle** is won for the first time, but only with walks of at most 15 moves and 7 minutes: one run, first game lost after 84,000 decisions, then 19 of 19 won. Within
  the usual 90 s it finishes no game. If a third or a half of the walks are that short, the run is out of memory (3.5 GB) after the first game: each situation visited makes RL rules. Short walks
  of 15 moves are not the default, as Hanoi with 5 discs falls to 65% with a third of them.
- **KenKen 4x4 from English** has 82% to 78% of goals over 7 problems, some up and some down (78% before the walk limit).
- **Where chance matters nothing changes**: dice regret 0.0050 and 0.0049 (60 seeds, standard error 0.0004), blackjack 0.0066 and 0.0078 (4 seeds, 0.001), chains the same.
- Knight's tour (8x8) and KenKen 6x6 are as they were.

### Forgetting rules that say nothing

John Laird, 2026-12-28: "yes" to forgetting the RL rules that were never updated. A template makes a rule for each operator proposed in each situation, also in imagined ones. On the family's fifteen
puzzle 84% of the rules after 40,000 decisions were never updated, as their operator was never tried. Now such a rule is taken out when it no longer matches (`decide confidence forget on`, the default,
only with the uncertain impasse on; kernel/forget.rs). A rule that was updated even once stays. If the situation comes back, the template makes the rule again, with its old name and starting value.

- **What stays**: the rule's number, its name and its starting value. The one-step records of other rules name what there was to choose from next by these numbers, also operators that were never
  tried. Without them the value of a next situation would change (one operator tried at -1 and one untried at 0: the best is 0).
- **When**: once 4,096 such rules have gathered, and at least a quarter of all rules. Forgetting them sooner (256) saved little more memory, and in n-knights nearly half were soon made again.
- **What the agent does**: the same decisions, up to the order in which numeric preferences are added. A rule made again fires one wave later, which can change the last digit of a sum (0.1853020188851844
  for 0.18530201888518436). Among operators that are otherwise equal this decides, and from there the random choices differ.

The family's fifteen puzzle, walks of at most 15 moves, one run each way, side by side (`results/forget-2026-12-28.txt`):

| 20 games, 97,000 decisions | all rules kept | forgetting |
|---|---|---|
| games won | 19 | 19, with the same decisions |
| memory | 1,372 MB | 513 MB |
| time | 181 s | 160 s |

- **40 tasks**, 4 seeds, 20 episodes: goals 93.4% and 93.5% with a right model, 87.5% and 87.4% with a learned one, decisions 1.00 times; 298 of 320 runs are the same decision for decision. In small
  tasks nothing is forgotten, as they never have so many rules.
- **Not solved**: with the usual walks, or half of them at most 15 moves, the fifteen puzzle still loses its first game and does not finish the second in 9 minutes. It no longer runs out of memory
  (0.9 GB). Memory still grows with the situations visited, at about 0.4 times the rate: the rules that were updated, mostly once and to a value of 0, are what is left.

### Each mechanism taken out

John Laird, 2026-12-28: test the settings by removing them, for "a somewhat stable version". Each row takes one mechanism out and leaves the rest. 40 tasks, 20 episodes, 90 s a run, 4 seeds (one seed where
marked); changes against the full agent, standard errors over the tasks in brackets (`results/lesions-2026-12-29.txt`).

| Taken out | goals, right model | decisions | goals, learned model | decisions |
|---|---|---|---|---|
| values from one-step records (`records`) | -4.2 (2.0) | 4.8 times | -9.1 (3.5), one seed | 3.5 times |
| exploring only what is not clearly worse | -7.2 (1.6) | 1.0 | -7.0 (1.6) | 1.0 |
| `calm` | -0.1 (0.3) | 2.3 times | -1.2 (1.1) | 1.8 times |
| the margin of 0.1 | +0.1 (0.3) | 3.8 times | -2.4 (2.4) | 2.5 times |
| `spread` (PR 31 against PR 32) | -0.2 (0.3) | 1.09 times | -1.4 (1.1) | 1.04 times |
| silent operators | -0.1 (0.3) | 1.0 | -1.2 (1.1) | 1.0 |
| `kinds` | -0.7 (0.6) | 1.06 times | 0.0 (0.4) | 1.03 times |
| `forget` | the same | 1.0 | the same | 1.0 |
| `judge`, `chunk allow-uncertain-operators confident`, `results`, one seed | the same runs | | the same runs, but for `judge` in 2 of 40 | |

Actions for each goal change clearly only without the exploring rule (1.12 times with a right model and 1.08 with a learned one, standard error 4% and 3%). Mechanisms that these tasks do not need are needed elsewhere:

- **Wrong model** (`walk`, 3,000 episodes, 120 seeds): regret 0.0046; without `kinds` 0.0389, without `judge` 0.0417. In blackjack with the wrong cards (8,000 hands, 12 seeds) the difference is
  small: 0.0330, 0.0346 and 0.0354 (0.0009).
- **Chunks over uncertain picks** (`picks.py`, 10 seeds): with chunks as in Soar 9.6.6 one random pick is fixed for good in four of the six tests, at a regret of 0.20 against 0.025 in the test that pays, and
  one agent never finishes a trial.
- **Long chains** (`chain.py`): without `records` the agent settles on the sure reward (regret 0.18 against 0.00). Dice regret is 0.0097 for 0.0053.
- **A model of one operator of two** (`both.py`, 600 trials, 6 seeds): without the rule for silent operators 138 decisions for each trial against 44, and 425 against 59 with the failed-expectation
  impasse on, for the same regret.
- **`spread`** wins the families' own eight puzzle (75% to 100%), and **`forget`** takes the fifteen puzzle's memory from 1,372 to 513 MB.

**Conclusion.** All of them stay. The setting `results` was taken out after this test, and its `auto` rule is what the kernel does.

### What carries over

An agent learns one problem (10 tries), and then gets another one of the same kind (`tools/confidence/transfer.py`,
`results/transfer-2026-12-29.txt`; 4 seeds; geometric means over the tasks, standard errors as factors).

**Another start**, made by random moves, in 9 puzzles with moves that can be taken back. The first try at the second problem, against
the same agent without the first problem:

| Kept | goals, first try | actions | decisions |
|---|---|---|---|
| nothing | 83% | 1 | 1 |
| model and RL rules | 97% | 0.65 (1.16) | 0.11 (1.50) |
| only the model | 83% | 0.86 (1.05) | 0.50 (1.10) |
| only the RL rules | 92% | 0.73 (1.11) | 0.14 (1.51) |
| (RL alone, nothing kept) | 47% | 1 | 1 |
| (RL alone, its RL rules kept) | 75% | 0.32 (1.39) | 0.34 (1.37) |

This is memory and not generalization: in 31 of the 36 problems the agent had an RL rule with evidence for the new start already,
mostly from imagined walks. Sokoban and the pushing maze are left out, as the goal cannot be reached from many of the starts.

**A bigger problem.** No RL rule applies, since each tests the whole situation. Only the model carries over:

| From, to | goals, nothing kept | goals, all kept | decisions of the first try |
|---|---|---|---|
| five to eight puzzle (3 moves) | 100% | 100% | 1,141 to 959 |
| Hanoi, 3 to 4 blocks | 100% | 100% | 4,574 to 2,016 |
| Hanoi, 4 to 5 blocks | 58% | 35% (not a clear difference: 8, 1, 4, 10 against 0, 2, 4, 8 of 10) | 12,842 to 5,079 |

### General rules by hand

A trial, not in the library or the kernel (`tools/confidence/general`, `results/general-2026-12-29.txt`). Each operator gets a second value
from general rules that name objects by their part in the operator and by the goal: moving a block onto a place of its colour is worth 1,
moving it off one -1 (Hanoi: the next block of the finished tower). The value only decides which of equally good operators an imagined
walk tries first; the exact RL rule still decides in the world. Six puzzles, 4 seeds, 10 tries, a learned model; against the same
agent without general rules (geometric means over the puzzles, standard errors as factors; tries that both finished):

| Starts | goals | actions | decisions | actions, first try | decisions, first try |
|---|---|---|---|---|---|
| the same each try | +7 points (7) | 0.80 (1.14) | 0.91 (1.08) | 0.80 (1.14) | 0.78 (1.15) |
| another each try | +13 points (12) | 0.77 (1.14) | 0.73 (1.21) | 0.60 (1.19) | 0.56 (1.20) |

1. The gain is in the hard puzzles: the eight puzzle with other starts 28% to 98% of goals (400 seconds a run), Hanoi with 5 blocks 58% to 98%
   (same start). In four puzzles all goals were reached anyway. Over the puzzles the gain in goals is within two standard errors.
2. The strength matters. This is for 0.5, the better of the two tried, chosen after seeing the results. With 2 the eight puzzle with
   other starts falls to 18% of goals (100 seconds a run) and the five puzzle needs 3.5 times the decisions: "into place" is often
   wrong for a move or two in sliding puzzles.
3. The rules were written by a person who knows the puzzles. The trial says what such rules could be worth, not that they can be learned.

### General rules learned, from general to specific

A trial (`tools/confidence/general/learn.py`, `results/general-learned-2026-12-29.txt`). The rules are learned outside Soar, by a script that reads
the RL rules after each try; in the agent they work as the ones by hand (strength 0.5), and the exact rule still decides in the world.

1. **Start general.** One rule covers all operators and says nothing. After each try, every operator tried in a situation is compared with
   the best one known there: how many steps longer its way to the goal is.
2. **Get specific where outcomes disagree.** The rule is split by the property that best tells good from bad operators there: a relation between
   the operator's objects (same colour, next size), or a constant, which needs more evidence. At most three conditions.
3. **What did not work as a signal.** The values themselves: most rest on one imagined walk, and no property stood out.

What came out:

1. **It finds the relation written by hand** in 22 of 24 runs of the colour puzzles in the first test ("the block goes to a place of its own colour", or its
   mirror, "it leaves one"), and part of the Hanoi rule ("onto the next bigger one") in 8 of 16.
2. **No gain within one kind of puzzle.** Actions 0.93 (1.03) and decisions 0.99 (1.02) with another start each try, 0.95 (1.03) and 1.06 (1.03) with
   the same. The thinking is done in the first try, and the rules come after it.
3. **From the five to the eight puzzle, another start each try, it depends on whether the rule was found.** Where one was, the first try at the
   eight puzzle was won in 8 of 8 runs; where none was, in 1 of 8; without general rules, in 1 of 12. A rule was found in half of the runs (5 of 8 after 8
   tries, 3 of 8 after 20), so more tries at the small puzzle do not help. The runs are not a random split, and 4 of the seeds are in both tests.
4. **Not from Hanoi with 4 to 5 blocks** (goals 41% to 19%, 4 seeds, own spread large). The rule found is only part of the one by hand, which
   also says which blocks are in place already.

**Several kinds of puzzles together.** Five tries at each puzzle, with all evidence in one set, then the eight puzzle with another start each try (8 new
seeds, 13 to 20; the same seeds in each row):

| Before the eight puzzle | general rules | color relation found | first try won |
|---|---|---|---|
| sorting, Hanoi with 4 blocks, knights, five puzzle | learned | 8 of 8 | 6 of 8 |
| the same four | none | | 0 of 8 |
| only the five puzzle | learned | 5 of 8 | 3 of 8 |
| sorting, knights | learned | 8 of 8 | 1 of 8 |
| the same two | none | | 0 of 8 |

With more kinds the relation is found every time, and what holds for one kind only, as a row or a column of the knights' board, is more often left out. After
sorting and knights alone such conditions stay in the rules, and the agent has no model of sliding yet: the first try is mostly lost, but 6 of 8 runs win the
second (1 of 8 without general rules).

**What a version inside Soar needs.** Two checks with the script: (1) one relation in a rule is enough, without constants and without a second condition: again
6 of 8 first tries won after the mix of four puzzles. (2) The situations met in the world are enough to learn from: they hold about a third of the moves,
and set the relation apart as clearly as all situations with the imagined ones do (color relation in the mix, seed 1: 5.7 against 5.0 standard errors). So the comparison could be made in the
uncertain impasse, where the candidates are together already, with nothing added to the other decisions.

The properties to choose from were given to the script, and seeds 1 and 2 of these puzzles were used to pick the signal.

## Limits

- **A wrong model is corrected, but slowly.** With simulated cards dealt in the wrong proportions,
  regret in blackjack over 30,000 hands is 0.0256 (last fifth 0.0209; 12 seeds, the others 5). With both kinds of experience
  counted the same it stays at 0.0356 (0.0351); 10 simulations at every decision give 0.0320 and 200
  once 0.0418. Over the first 5,000 hands there is little difference.
- **Small errors that add up.** In `walk`, a walk of six steps falls with chance 0.1 at each step and
  0.04 in the model, so it succeeds 53 times in 100 and not 78. Regret per episode over 100 seeds:
  0.0075, for 0.0167 when the model was judged by long-run values and 0.0399 with both kinds counted
  the same. Some runs still end on the wrong choice.
- **Chains, without the values worked out again** (Sarsa, a constant rate, or several RL rules per
  operator): the agent can settle on a sure reward before the values of a longer way have come back.
- The outcomes behind the judgement are not saved with a rule. After loading, its two values stand in
  for them. A rule keeps at most 64 next situations of each kind apart.
- The model's error is one number for the whole agent. After a wrong model in one task the agent
  also trusts a good one less in another (`life`, phase "again").
- A world that changes after much experience is not noticed: averages with step 1/n hardly move
  (`life`, phase "changed").
- What counts as real is where the reward is, not where it comes from. An agent that observes the
  world and rewards only a substate (as `cues.soar` does) has its experience counted as simulated.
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

Backtracing the rewards takes 1.9% of the instructions in blackjack, and less in the maze. Working
out the values again takes about 15% more time per decision in blackjack, for 10% fewer decisions.

With everything off: 985 agents (Soar's UnitTests and PerformanceTests, and this repository's
test agents), each as is and with chunking and RL on, give the same output as the build before
(trace 3, 60 decisions, then the rules printed). Unit tests for the statistics are in
`kernel/confidence.rs`.
