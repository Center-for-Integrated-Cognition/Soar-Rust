# Decision confidence (pilot)

**Numbers from before 2026-12-29 were measured with mechanisms that are no longer in the kernel** ("What was taken out"), unless a
section says otherwise.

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

A rule's value is the mean of its two averages, weighted by precision. Nothing says that the model is wrong, so many
simulated outcomes of a wrong model can outweigh a few real ones.

**Where it is kept.** The evidence is in the RL rules, and is printed and saved with them. Beyond that the kernel keeps
one number for the agent (`calm`, below) and nothing about the structure of a task (John Laird, 2026-12-29: the
architecture should not hold a memory of the task that the agent cannot get at). See "What was taken out".

**Three outcomes.** When a decision comes down to numeric preferences, the best operator is
compared with each other one. It is *better* (the interval around the difference excludes 0),
*equivalent* (the interval lies inside the margin) or *unresolved*.

**Impasse.** An unresolved decision makes a substate with `^impasse uncertain`, `^attribute
operator`, `^choices multiple` and the `^item`s. It ends when the comparison is settled, when the
substate has nothing left to do (a state no-change), or when the budget runs out; the exploration
policy then picks. An operator that is cut off when it ends brings no update. A better operator is taken without exploring, and with the impasse on the policy never picks an operator that is
clearly worse than the best one. There is no uncertain impasse
inside another.

**Chunking.** With `chunk allow-uncertain-operators confident`, a chunk may not rest on an uncertain selection
(`kernel/pick.rs`). A selection is uncertain if RL has not settled it, or if it explored:

| The selection, or the result | What is learned |
|---|---|
| at least one candidate has a value from an RL rule, and the best is not clearly better | No chunk; a justification. The substate's work is done again next time |
| the same, but the result is a numeric preference | The chunk. It is an RL rule that starts from one observation (count 1, assumed variance), or only from a starting value (below). A later result of the same rule for the same operator, or a later chunk with the same conditions, goes into its value and evidence. (By default 9.6.6 drops the second of two such chunks with the same conditions) |
| only `=`, `<a> = <b>`, or numbers from rules that are not RL rules | The chunk, as in 9.6.6: such preferences say that the choice does not matter (John Laird, 2026-12-29) |
| the result comes from `rand-int` or `rand-float` in a rule of the substate | No chunk, unless it is a numeric preference |

`off` refuses every chunk over a random selection, whatever its preferences.

**Starting values.** With a discount rate above 0, the value of an RL rule includes what follows its
operator. A result may be an estimate of all that, or only a place to start, and the kernel cannot
tell which. To take a starting value for evidence makes the agent sure too early, while the reverse
only costs it more thinking. So a result is evidence with a discount rate of 0, where nothing that
follows counts, and otherwise a starting value, which has no count until the rule has outcomes.
(A setting for this, `results`, was taken out on 2026-12-29: it changed nothing in any task.)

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
| `decide confidence evidence on\|off` | on | write the evidence into printed and saved rules |
| `decide confidence kinds on\|off` | on | real and simulated evidence apart; off: all counts as real |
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

**Uncertain picks** (`tools/confidence/picks.py`: 1,000 trials, 10 seeds, 2026-12-29, after the kernel's memory of picks was
taken out). `sum` applies one operator in a substate, where RL rules (all 0) leave open which hand writes the total:

| Task | on (as 9.6.6) | off | confident |
|---|---|---|---|
| sum: decisions | 3,024, always the first hand picked | 8,003 | 8,003, both hands |
| chance (hit or miss by `rand-int`) | 3,023, always the first outcome | 7,992 | 7,992 |
| nested (the hand is picked two levels down) | 3,026, always the first one | 10,000 | 10,000 |
| pay (the right hand pays 0.4 more): regret per trial | 0.200 | 0.202 | 0.202 |
| imagine (a noisy model gives numeric preferences; the uncertain impasse only with confident): regret; decisions | 0.013; 2,012 | 0.069; 8,004 | 0; 2,273 |
| doors (two of three are equal) | stops in an endless stack of substates | 3,000 | 3,000 |

So `confident` learns nothing wrong and compiles confident choices (cues) and numeric preferences (imagine), and it reasons again each
time where a pick by RL values stays open. In `pay` nothing gives the hands their values, so it goes on picking at random.

## What was taken out

2026-12-29. John Laird: "What disturbs me is that the architecture is maintaining memory of task structures that the task cannot
directly access. [...] I would be much more comfortable if this knowledge was localized in RL rules". What remains is in the RL
rules, but for one number for the agent (`calm`) and the list of rules that may be forgotten. Taken out:

1. **Held-back chunks.** A chunk over an uncertain pick was held, with coded descriptions of the operators picked, until its result
   had come about often enough without the pick; and picks among equivalent operators became indifferent, or competing operators
   (`^choice`) with RL values in the state above. In `picks.py`, sum then took 4,209 decisions (8,003 now) and pay had a regret of 0.030
   (0.202 now).
2. **One-step records.** Each RL rule kept the rewards and the next situations that followed its operator, as the numbers of the
   RL rules there. Values were worked out again from them, and carried back along the episode.
3. **The judging of the model**, which used the records. By the evidence alone it did not help: `walk` with a wrong model, 3,000
   episodes, 24 seeds, regret 0.011 (0.005) with it and 0.006 (0.004) without.
4. **Silent operators.** An operator that thinking brought nothing on did not cause an uncertain impasse for the next 1, 2, 4, ...
   decisions.
5. **The failed-expectation impasse**, with `library/attend.soar`.

What it costs (new kernel against main at 63d4e3c, standard errors in brackets; results/no-hidden-memory-2026-12-29.txt):

| | before | now |
|---|---|---|
| 40 tasks, right model, 4 seeds, 60 s a run: goals | 93.5% | 89.3%, -4.1 (2.4) |
| actions for each goal | 1 | 1.02 (9%) |
| decisions | 1 | 5.0 (13%) |
| 40 tasks, learned model, 2 seeds, 60 s a run: goals | 89.2% | 76.7%, -12.5 (4.1) |
| actions for each goal (37 tasks where both reached some) | 1 | 1.13 (9%) |
| decisions | 1 | 3.6 (15%) |
| planning benchmark ([ippc.md](ippc.md)), 18 problems, 3 seeds: score | 0.53 | 0.33, -0.20 (0.04) |
| chain of 3 steps against a sure reward (`chain.py`, 12 seeds): takes the chain | 100% | 100% |
| chain of 6, 12, 25, 50 steps | 100% | 0 to 1% |
| dice, regret | 0.0053 (0.0006) | 0.0073 (0.0021) |
| blackjack, regret | 0.0074 (0.0010) | 0.0066 (0.0005) |
| maze, regret | 0.007 (0.005) | 0.042 (0.024) |
| walk, right model, regret | 0.0004 (0.0003) | 0.0000 |
| model of one operator of two, 20% noise (`partial.py`, 400 trials, 4 seeds), decisions per trial | 119 | 98 to 186 |
| no model, the same task | 2.0 | 3.1 |

The largest losses among the 40 with a right model are Hanoi with 5 disks (-64 points) and n-knights (-50); family crossing gains 44.
With a learned model they are the jealous wives (-92) and husbands (-79), tri-peaks solitaire (-76) and Hanoi with 5 disks (-72).
Nearly all of it comes from the one-step records: with them alone taken out, goals were 4.2 and 9.1 points lower for 4.8 and 3.5 times the
decisions ("Each mechanism taken out"). Without them a value comes back one step for each visit.

**Tried instead of the records, and left out:** a step of (H + 1) / (H + n) in place of 1 / n, so that later outcomes count for more.
(Since 2026-12-30 this is the setting `rl --set decay-mode-recency H`, off by default: [ippc.md](ippc.md), "Where the loss since 2026-12-29 comes from".)
With H = 3 the agent takes chains of up to 12 steps (none of 25), and the 40 tasks take 3.5 times the decisions rather than 5 (one
seed), but walk with a right model goes wrong in some runs (regret 0.013 to 0.026). Soar's own eligibility traces do not help the chains;
corrected ones do, and win back much of what was lost ("Eligibility traces").

**An agent without a model** now has an uncertain impasse at each decision that its RL values leave open, one that brings
nothing. Turn the impasse on only for an agent that can simulate or predict its operators.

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

(With the values worked out from the one-step records, which are gone since 2026-12-29. With corrected eligibility traces: next section.)

Soar's own eligibility traces (0.95) do not help the usual update: 0% from 6 steps on. The few runs that still
stay settle by chance: the interval is 2 standard errors wide.

## Eligibility traces

2026-12-29. John Laird: "see if they can solve some of the issues and check that Soar has a good implementation", then "make
eligibility traces on by default".

**Soar 9.6.6's.** The Rust port gives the same values in 8 test agents. Within one episode and with a fixed learning rate they are the textbook's
Watkins Q(λ). Two flaws, the same in both:

1. With `decay-mode exp` each update that reaches a rule by its trace counts as another use of the rule. Its step 1/n collapses: the first
   rule of a chain of 4 has the count 36 after 10 tries, and its value hardly moves from then on.
2. With `temporal-extension off`, traces are not cleared when a sequence of RL operators ends. A later try in the same top state
   pays into the rules of the one before: a value of 1.22 where nothing is worth more than 1.

Seen in the code only, not tested: when a substate goes, the rules reached by their trace get an update without the expected part;
and the decay of the traces over a gap uses the length of the present gap, not of the one before.

**Corrected** (`rl --set eligibility-trace-mode corrected|soar`; Soar-Rust only; for Sarsa and Q-learning):

1. One use of an operator is one outcome. What later steps add to its return reaches the rule with the step of that use, and is not
   counted. With `decay-mode exp` a value is the average of the returns. The variance and the inherited error follow the return.
2. Traces end with the sequence of RL operators.
3. (With Q-learning, and since 2026-12-31 with Sarsa too: "Sarsa" below.) A step that went worse than expected reaches the operators before it only as far as no other operator would have
   done better there. (Without this, a slip late in a puzzle ruins the way to it: jealous husbands and wives fell to 0% of goals.) Returns that
   count only where they are better than what is known are used in deep RL too, as lower bounds on the value (Tang 2020,
   [arXiv 2006.07442](https://arxiv.org/abs/2006.07442)). Here it can make values too high where outcomes are a matter of chance.

Nothing is kept beyond the traces: for each traced rule the last use's step and error, until the sequence ends.

**On by default**, with the rate 0.8. This departs from 9.6.6 for every agent with RL rules. For Soar's behaviour:
`rl --set eligibility-trace-decay-rate 0` and `rl --set eligibility-trace-mode soar`, or the environment variable `KETRACE=0`, as the comparison tools
do. With a GQ(λ) policy the default rate stays 0: the corrections do not cover it, and with 0.8 it goes astray (RL alone, 12 seeds,
regret in the maze 0.18 (0.02) without traces, 4.6 (3.8) with them; dice 0.177, 0.147; blackjack 0.101, 0.113). A rate that is set holds for every policy.

**Sarsa** (Soar's default policy; 2026-12-31). Until then item 3 was only for Q-learning, which every measurement here uses. With Sarsa a good
move was blamed for a bad one after it, and an agent that acts greedily did not come back to it. In water-jug-rl (-1 whenever both jugs are empty)
it went round for thousands of decisions in a loop that costs nothing. Soar's own traces do the same there (rate 0.8: 78% of 200 first tries solved).
Family agents as they are (`Tasks/Families`, original), and the 40 tasks with RL alone and Sarsa (20 tries); standard errors in brackets:

| | traces off (Soar's default) | 0.8, before | 0.8, item 3 for Sarsa too |
|---|---|---|---|
| water-jug-rl, first try, 200 seeds: solved in 3,000 decisions; median | 100%; 122 | 83%; 824 | 97%; 127 |
| water-jug-rl, 15 tries, 40 seeds: decisions in all | 921 (163) | 2,636 (739) | 448 (103) |
| blocks-world-rl, the same | 792 (78) | 483 (51) | 483 (51) |
| blocks-world-hrl, the same, 200 seeds | 915 (35) | 1,172 (58) | 1,141 (57) |
| mac-rl, 300 tries, 40 seeds: solved | 16% (1.6) | 0% | 25% (1.8) |
| 40 tasks, 8 seeds: goals | 35.2% | 49.5% | 51.4%, +16.2 (2.9) over off |

What is left: a few first tries of the water jug still go round for long, and blocks-world-hrl is slower with traces than without.

What they do (traces off = main at 286be83; before = with the one-step records; standard errors in brackets; results/traces-2026-12-29.txt):

| | before | traces off | 0.8 | 0.9 |
|---|---|---|---|---|
| 40 tasks, right model, 2 seeds: goals | 93.5% | 89.3% | 96.7% | 95.7% |
| decisions | 1 | 5.0 | 2.0 | 1.8 |
| 40 tasks, learned model, 2 seeds: goals | 89.2% | 76.7% | 89.2% | 88.3% |
| decisions | 1 | 3.6 | 1.7 | 1.6 |
| 40 tasks, RL alone, 2 seeds: goals | | 33.5% | 53.4%, +19.8 (3.9) | |
| planning benchmark, 18 problems, 3 seeds: score | 0.53 | 0.33 | 0.40, +0.07 (0.04) | 0.40, +0.07 (0.03) |
| chain of 6, 12, 25, 50 steps: takes the chain (6 seeds) | 100% | 0 to 1% | 100, 54, 0, 0% | |
| dice, regret | 0.0053 (0.0006) | 0.0073 (0.0021) | 0.0042 (0.0014) | 0.0053 (0.0009) |
| blackjack, regret | 0.0074 (0.0010) | 0.0066 (0.0005) | 0.0108 | 0.0081 |
| blackjack, wrong model | | 0.0325 | 0.0387 | 0.0405 |
| maze, regret | 0.007 (0.005) | 0.042 (0.024) | 0.054 | 0.051 (0.03) |
| walk, right model, regret (0.95) | 0.0004 | 0.0000 | 0.0056 (0.0036) | |
| walk, wrong model, regret (0.95) | | 0.0089 | 0.0661 (0.0010) | |
| RL alone: dice, regret (12 seeds) | | 0.200 (0.005) | 0.126 (0.003) | |
| RL alone: blackjack | | 0.104 (0.003) | 0.109 (0.002) | |
| RL alone: maze | | 0.182 (0.019) | 0.257 (0.039) | |

With a rate of 1 chains of all lengths are taken. Without the third correction, 0.9 took 100, 98, 44, 0% of the chains, and the 40 tasks reached
90.0% of goals.

**What they do not solve.**

1. A wrong model does more harm: in `walk` the imagined returns are passed back whole, and the agent settles on them.
2. Tasks of chance: blackjack and the maze are somewhat worse, also for RL alone.
3. Tri-peaks solitaire with a learned model stays at 5 to 8% of goals (76 points were lost with the one-step records).
4. Most of the loss in the planning benchmark stays (0.40, and 0.53 with the one-step records; difference -0.13, standard error 0.04). By domain, before,
   traces off, 0.9: navigation 0.60, 0.23, 0.47; elevators 0.39, 0.13, 0.34; academic advising 0.47, -0.01, 0.02; wildfire 0.58, 0.17, 0.20;
   system administration 0.44, 0.39, 0.28. Why is not known.

## Past episodes in place of an action model

Asked for by John Laird, 2026-12-24. `library/recall.soar`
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

**A change in the kernel** (`silent.rs`, taken out again on 2026-12-29). Simulations now run into operators that nothing can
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
- **Rerun on 2026-12-31** (4 seeds, kernel and library of that day): maze 639 (18) actions, after a correction, as the learned model had been stuck there
  since the sums were added; blocks world 51% of goals (8 seeds), 84% before the kernel's hidden memory was taken out. See docs/sessions.md.
- **Compiled too early** (corrected 2026-12-31). An element with 3 confirmations was compiled to rules for good. Where the first three moves broke
  nothing, the agent compiled "a move only moves", never looked at its model again, and broke blocks to the end of the run (4 of 8 runs under a
  half of the goals, 1 of 8 before 2026-12-29). Now such rules test that the element is still good, the model is looked at once in each uncertain
  impasse, and an element that was wrong needs twice as many new confirmations. Blocks world, 8 seeds: goals 88% (51% before, 84% before
  2026-12-29), score 0.84 (0.05) against 0.49 (0.11). Only asking for more confirmations: 69% with 6, 78% with 12. Maze 100%, 631 (14)
  actions; Workroom 89%, 1,877 (604) actions (88%, 2,062 (824) with 4 seeds before). The 40 tasks: goals -0.4 (1.0).
- **Equal facts in an imagined world** (corrected 2026-12-31). Compiled rules that say the same each added a relation of their own, and a rule
  added one for each of its matches. The next move imagined matched every copy, so their number multiplied at each step of a walk: peg solitaire
  with a learned model ran out of memory (3.5 GB) in 2 of 16 runs. Now a rule leaves a mark that is the same however many say it, and one relation
  is made from it (world.soar, section 3). Taking the copies away afterwards is too late, as the change that makes them also ends the operator.
  Peg solitaire, 16 runs of 20 games: all finish, 86% won (86% in the 14 that finished before), 12,600 decisions a run against 10,800 (standard
  errors about 800). Blocks world 87% of goals (88%), maze the same moves, Workroom 89% in 16 runs (88.5%), the 40 tasks
  91.3% (89.8%, difference 1.6, standard error 0.95). (Relations with three arguments:
  the next point.)
- **Which place it is** (corrected 2026-12-31). A model names the place where the robot is `the at`, and did not keep which place that is. So putting
  the drill down at the charger, which charges it, and putting it down elsewhere had the same conditions, and the agent could take the drill and
  put it down until the move limit. Now the thing itself is a fact too (`models*elaborate*general*fact*itself`). As elements are joined, the
  condition goes where the place does not matter. Workroom, 16 runs: 95% of goals (89%), 1,076 (211) moves (1,788). Peg solitaire (16 runs), the
  blocks world and the maze (8 each) make the same moves as before. Equal relations with three arguments are one relation now too.
- **Moves in a circle.** In 2 of the 16 runs the model is right, and the agent still circles at times. With step 1/n a value that is the mean of hundreds
  of outcomes hardly falls. `rl --set decay-mode-recency 3` ends that (98% of goals, 771 (96) moves; peg solitaire 89% won, 86% without) but takes
  tower of Hanoi with 5 disks from 75% to 32% of goals (8 runs; H = 10: 35%), so it is not set. The 40 tasks as a whole do not change with it (91.4% and 91.3%).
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
- The number may be on an object that the operator does not name, such as a count on the task object. Until 2026-12-30 such an element was learned
  but held to be impossible, so it never predicted. That showed when the generator of 29 December made the goal of peg solitaire a count: 0% of goals with a learned
  model (95% with the files before), and 88% since the correction (2 seeds, `results/regenerated-2026-12-30.txt`).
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

The families' own rules as they are (then `families-world-lean-2026-12-07.zip`; the tool takes the newest), with an end and a reward added, so that all four agents start with the same knowledge. 26 problems in 8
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
Now it takes the one with the least evidence (`decide confidence spread on`, the default; kernel/confidence.rs). The evidence is what each RL rule already has, so there is nothing new in working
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

- **What stays**: the rule's number, its name and its starting value. So the rule comes back as it was, and nothing the agent does or prints depends on whether it was forgotten.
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

(Before "What was taken out": `records`, `judge`, silent operators and the held-back chunks were in the kernel then.)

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

### A reward for parts of the goal

`library/progress.soar`, optional, not in `all.soar` (John Laird, 2026-12-29; results/progress-2026-12-29.txt). It rewards each part of the goal that is
reached and takes that back when the part is lost: the change of a potential, which leaves the best way to act as it is. It reads `^desireds.achieved`, and does
nothing useful where the goal is one part, as in most of the puzzles (Hanoi, blocks world, mazes, crossings). It works in the top state only, so not in
lookahead.

RL alone in the 15 puzzles with several parts that were tried, one RL rule for each whole situation, 20 tries, 8 seeds: goals 32% for 21% in the first four
tries (difference 11, standard error over puzzles 4), and 65% for 58% in the last four (6, 5). Most in sorting, sujiko and suko; the fox, goose and bean are
worse at the end (56% for 81%).

**From general to specific inside Soar** was tried with it: a failed expectation (`library/attend.soar`) adds RL rules that test one more property. It
gained in sorting only (new seeds: 49 actions (16) in the first four tries for 93 (13)), and did harm in knights, the five puzzle, sujiko and suko, where one
property does not decide whether a move is good. John ended the experiment on 2026-12-29, and the impasse and the library go. The numbers are in
results/attend-puzzles-2026-12-29.txt and progress-2026-12-29.txt; the code is in the history of this branch (65f885b).

## Limits

- **A wrong model is corrected, but slowly.** (This item and the next were measured with the one-step records and the judging of the
  model, before 2026-12-29.) With simulated cards dealt in the wrong proportions,
  regret in blackjack over 30,000 hands is 0.0256 (last fifth 0.0209; 12 seeds, the others 5). With both kinds of experience
  counted the same it stays at 0.0356 (0.0351); 10 simulations at every decision give 0.0320 and 200
  once 0.0418. Over the first 5,000 hands there is little difference.
- **Small errors that add up.** In `walk`, a walk of six steps falls with chance 0.1 at each step and
  0.04 in the model, so it succeeds 53 times in 100 and not 78. Regret per episode over 100 seeds:
  0.0075, for 0.0167 when the model was judged by long-run values and 0.0399 with both kinds counted
  the same. Some runs still end on the wrong choice.
- **Chains.** The agent can settle on a sure reward before the values of a longer way have come back.
- A wrong model is not noticed: many simulated outcomes can outweigh a few real ones.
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
