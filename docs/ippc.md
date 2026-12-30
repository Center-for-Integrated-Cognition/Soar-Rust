# One agent on nine kinds of planning-competition problems

2026-12-23. John asked for a benchmark with internal diversity, where one fixed architecture over many
domains would be a win, and for lesions of each mechanism. The code is in `tools/ippc/`; the mechanisms
are in [confidence.md](confidence.md) and the claims in [confidence-claims.md](confidence-claims.md).

**Since 2026-12-29** the kernel no longer keeps one-step records ([confidence.md](confidence.md), "What was taken out"). Over the 18 problems the
unified agent then scores 0.33 (0.53 before; `tools/ippc/results/no-hidden-memory-2026-12-29.jsonl`), with 1.1 times the decisions. That is a little above UCT 10 (0.28) and
below UCT 100 (0.49). By domain, before and after: navigation 0.60 and 0.23, crossing traffic 0.46 and 0.34, skill teaching 0.84 and 0.71,
elevators 0.39 and 0.13, system administration 0.44 and 0.39, game of life 0.49 and 0.49, tireworld 0.56 and 0.43, academic advising 0.46 and -0.01, wildfire
0.58 and 0.17. What follows is about the kernel before.

## The benchmark

The International Probabilistic Planning Competitions of 2011 and 2014 (discrete track) gave one
planner many domains, all with chance outcomes, a known model, 40 steps and a reward at each step. The
problem files come from `rddlrepository`. `rddl.py` grounds them with `pyRDDLGym`, and `to_soar.py`
writes each one as Soar rules: its actions and its model. Nothing else differs between problems, and
nobody writes a rule for one. `check_model.py` compared the converted models with pyRDDLGym's own
simulator for 1,000 steps in each of 11 domains: no wrong reward and no impossible step.

Used here are the problems small enough for exact optimal values (`rddl.solve`), so that regret is
exact. That leaves nine domains: navigation, crossing traffic, elevators, game of life, skill teaching,
system administration, triangle tireworld, academic advising and wildfire. Traffic and cooperative
recon are too large to solve, and the toolkit could not ground tamarisk.

## The agent

`agent.soar` is the same for all problems. In a situation that is new to it, an operator tie leads to a
substate that asks the model what each action would bring at once. The chunk of that is the RL rule for
the action in that situation. An uncertain choice leads to a substate that simulates one of the
actions and then the agent's own policy to the end of the episode, and RL learns from both real and
simulated rewards.

An agent has 30 episodes of 40 steps with a problem and starts from nothing. Its score is 1 for optimal
play and 0 for the better of random play and doing nothing, over *all* episodes, so that learning
time counts. Below 0 is worse than that.

**One setting.** The discount rate (0.9), the budget (150 decisions of thought per step) and the absence
of eligibility traces were chosen on four problems: instance 1 of navigation, crossing traffic, skill
teaching and system administration. All else has the pilot's defaults, and the setting never changed
after that.

**Two sets of nine problems.** The *first problems* include five domains that were not used for the
setting. Looking at their results led to a change in the kernel (below), so they are no longer a clean test. The
*fresh problems* are nine other instances, some larger (crossing traffic has 4,312 situations, elevators
7,232), and were run with the final kernel (b32d046). They have no system administration or academic advising,
as no other instance of those can be solved exactly.

**The others.** Q-learning; Dyna, which has 25 simulated steps for each real one; UCT with 10 or 100
simulations per step, which plans anew at each step and keeps nothing. They have the same model,
discount and scaling of rewards (`baselines.py`). UCT's exploration constant was checked on the four
practice problems: of 0.1, 0.3, 1, 3 and 10, the 1 used here is best with 100 simulations, and with 10 it
makes no clear difference.

## Results

3 seeds each. "Most given up" is the largest gap to the best agent of the table on any one problem
(claim 1). Simulations are summed over the nine problems.

**Fresh problems**

| Agent | Seeds | Mean | Last third | Lowest | Most given up | Simulations | Last third |
|---|---|---|---|---|---|---|---|
| UCT 100 | 3 | 0.44 | 0.45 | 0.00 | 0.35 | 1,080,000 | 360,000 |
| **unified** | 3 | 0.41 | 0.50 | -0.02 | 0.58 | 87,655 | 28,198 |
| UCT 10 | 3 | 0.23 | 0.24 | 0.00 | 0.57 | 108,000 | 36,000 |
| Dyna | 3 | 0.09 | 0.23 | -0.46 | 1.11 | 270,000 | 90,000 |
| standard Soar | 3 | -0.23 | -0.17 | -1.03 | 1.39 | 9 | 0 |
| Q-learning | 3 | -0.28 | -0.20 | -2.15 | 2.20 | 0 | 0 |

Score by problem:

| Agent | Navigation 3 | CrossingTraffic 3 | SkillTeaching 3 | Elevators 2 | Elevators 3 | GameOfLife 2 | GameOfLife 3 | TriangleTireworld 2 | Wildfire 2 |
|---|---|---|---|---|---|---|---|---|---|
| UCT 100 | 0.10 | 0.49 | 0.84 | 0.10 | 0.00 | 0.59 | 0.51 | 0.44 | 0.91 |
| unified | 0.43 | 0.33 | 0.79 | 0.45 | -0.02 | 0.40 | 0.42 | 0.56 | 0.33 |
| UCT 10 | 0.00 | 0.21 | 0.57 | 0.20 | 0.05 | 0.21 | 0.13 | 0.34 | 0.34 |
| Dyna | 0.39 | 0.22 | 0.21 | -0.19 | -0.46 | 0.27 | 0.22 | 0.38 | -0.20 |
| standard Soar | -0.09 | 0.07 | -0.08 | -0.52 | -1.03 | -0.17 | -0.08 | 0.34 | -0.48 |
| Q-learning | 0.01 | -0.07 | -0.08 | -0.26 | -2.15 | -0.03 | -0.05 | 0.16 | -0.06 |

**First problems, run again with the final kernel**

| Agent | Seeds | Mean | Last third | Lowest | Most given up | Simulations | Last third |
|---|---|---|---|---|---|---|---|
| **unified** | 3 | 0.61 | 0.67 | 0.37 | 0.33 | 71,450 | 20,713 |
| UCT 100 | 3 | 0.54 | 0.54 | 0.00 | 0.72 | 1,080,000 | 360,000 |
| UCT 10 | 3 | 0.32 | 0.31 | 0.00 | 0.72 | 108,000 | 36,000 |
| Dyna | 3 | 0.31 | 0.38 | -0.33 | 1.24 | 270,000 | 90,000 |
| Q-learning | 3 | 0.00 | 0.06 | -0.27 | 1.18 | 0 | 0 |
| standard Soar | 3 | -0.03 | 0.07 | -0.58 | 1.50 | 9 | 0 |

Score by problem:

| Agent | Navigation 2 | CrossingTraffic 2 | SkillTeaching 2 | SysAdmin 2 | Elevators 1 | GameOfLife 1 | TriangleTireworld 1 | AcademicAdvising 1 | Wildfire 1 |
|---|---|---|---|---|---|---|---|---|---|
| unified | 0.86 | 0.63 | 0.87 | 0.46 | 0.63 | 0.65 | 0.37 | 0.45 | 0.60 |
| UCT 100 | 0.15 | 0.40 | 0.89 | 0.61 | 0.00 | 0.76 | 0.36 | 0.78 | 0.91 |
| UCT 10 | 0.14 | 0.34 | 0.60 | 0.15 | 0.00 | 0.40 | 0.22 | 0.44 | 0.60 |
| Dyna | 0.49 | 0.61 | 0.80 | 0.07 | 0.40 | 0.51 | 0.26 | -0.06 | -0.33 |
| Q-learning | 0.28 | 0.10 | 0.14 | -0.02 | -0.24 | 0.02 | 0.08 | -0.08 | -0.27 |
| standard Soar | 0.18 | 0.13 | 0.26 | -0.15 | -0.27 | -0.08 | 0.22 | -0.02 | -0.58 |

- **With one setting the unified agent does about as well as UCT with 100 simulations per step, on a
  fourteenth of the simulations.** Over all 18 problems it scores 0.51 for 0.49. On the fresh ones alone it is
  a little behind, 0.41 for 0.44, which is within the differences between seeds.
- **It is well ahead of what costs about the same**: UCT 10 has 0.28 over all 18, Dyna 0.20, and
  Q-learning and standard Soar are below 0.
- **No domain defeats it.** Averaged by domain, its lowest score is 0.35. UCT 100's is 0.04, in elevators, and the
  others' are below 0.1. But it is not the best in every domain: UCT 100 is far ahead in wildfire
  and academic advising. On one single problem, elevators 3, the agent is no better than doing nothing.
- **Its thinking fades only where situations come back.** It drops in navigation and tireworld, and
  stays at the budget in system administration, game of life and the large elevators, where new
  situations keep coming.

## Lesions

Each takes one mechanism out of the unified agent and leaves the rest. The numbers are the unified agent's
score less the lesion's, averaged over the nine problems, one for each seed run (3, or 2 for the last lesions). Above 0 the mechanism helps.

| Taken out | Fresh problems, final kernel | First problems, kernel before the fix |
|---|---|---|
| The uncertain impasse | +0.58, +0.60, +0.73 | +0.50, +0.63, +0.51 |
| Chunking as a whole | +0.83, +1.00, +0.89 | +0.72, +0.77, +0.71 |
| Chunking, with an RL template by hand in its place | -0.03, +0.04, -0.01 | -0.14, -0.05, -0.15 |
| Confident chunking (chunks as in 9.6.6) | not run | -0.15, -0.01, -0.11 |
| First results as starting values (they count as evidence) | -0.05, +0.05, +0.09 | not run |
| Values from one-step records | +0.10, +0.24 | +0.12, +0.11, +0.15 |
| Real and simulated evidence kept apart | -0.01, -0.03 | +0.00, +0.01, +0.02 |
| Stopping when sure (always thinks to the budget) | -0.07, +0.07 | +0.01, +0.05, -0.00 |
| Competing picks | not run | +0.00 |

- **The uncertain impasse** matters most. Without it the agent is about standard Soar with chunking, and no
  better than random play over these 30 episodes.
- **Stopping when sure** saves simulations at no cost in score: always thinking to the budget takes 87% more of them on the first problems, and 21% more on the fresh ones.
- **Values from one-step records** matter in long chains: on the first problems, navigation has 0.41 without
  and 0.86 with.
- **Chunking** has two answers. Without it this agent has no RL rules at all, and is worse than doing
  nothing. With an RL template by hand in its place it does as well. A chunk here tests the whole
  situation, as the template does, so nothing is generalized. What chunking gives here is that nobody has to write the
  template. It does not learn faster.
- **Confident chunking lowered the score at first**, and that led to the change in the kernel (next section).
- **Real and simulated evidence kept apart** makes no difference here. The models are right, so real
  experience has nothing to correct. That mechanism is for wrong models (claim 5).
- **Competing picks** are never made here, and the runs are identical without them. No chunk in this agent rests
  on a chance pick.

### What the lesions found

With `confident`, a new RL rule started from one observation: the value the substate returned. In this agent
that value is only the immediate reward, a place to start and not an estimate of the whole. The kernel
counted it as an outcome after which nothing follows, so the agent was sure too soon. In crossing traffic it
settled on running into the traffic in all three seeds. Now a result is a starting value when the
discount rate is above 0, and an operator cut off when an uncertain impasse
ends no longer counts as the end of an episode. On the first problems the unified agent went from 0.50
to 0.61. **On the fresh problems the first change makes no clear difference** (-0.05, +0.05, +0.09 for the three seeds).

## What this shows for the claims

| Claim | Here |
|---|---|
| 1. Range of tasks | Supported: one setting, nine domains, and no domain where it fails outright. It is not the best everywhere |
| 2. Pre-encoded knowledge | Supported: the actions and the model, converted by program. No RL template, features or hierarchy, and no setting per problem |
| 3. Training | Partly: far fewer simulations than planning anew for the same score. Thinking fades only where situations return |
| 4. Irrelevant features | Not shown: the RL rules test the whole situation |
| 5. Wrong models | Not tested (deferred) |
| 6. Chance and ties | Not tested: no chunk here rests on a chance pick |

The large problems point to what is missing. There nearly every situation is new, and a rule about one
situation helps nowhere else. Chunks that test only what matters (claim 4) would be the next thing to
try. The first version of this agent did that by returning the value of a whole simulation. Its chunks then
tested only what happened to matter on that one path through chance, and so were too general and
wrong.

## Where the loss since 2026-12-29 comes from

2026-12-30, after eligibility traces came in (all 18 problems: 0.40; 0.53 before the removals). Nine problems that lose most, 3 seeds; standard errors over the
problems are 0.05 to 0.08 for a difference, so only the first two lines are sure. Raw: `results/diagnosis-2026-12-30.txt`; the test build is main with the `.patch` beside it.

| Kernel | Score | Last third |
|---|---|---|
| before the removals | 0.60 | 0.68 |
| the same, only the one-step records off | 0.28 | 0.35 |
| main (traces 0.8) | 0.35 | 0.41 |
| main, recent outcomes count more: step 4 / (3 + n) for 1 / n | 0.40 | 0.47 |
| the same, 11 / (10 + n) | 0.45 | 0.53 |
| main, losses passed back whole (no third correction) | 0.35 | 0.41 |
| losses passed back whole, and 4 / (3 + n) | 0.47 | 0.55 |

1. The whole loss comes from the one-step records.
2. The added regret is at decisions that the agent thought about (0.30 before, 0.59 without the records), not at new situations or ones it was sure of.
3. A cause that seemed likely (the test below does not bear it out as a main one) is that a value is the average of all outcomes, also those from when the agent did not yet know how to go on. The records worked the values
   out again from what the next situations are worth now.
4. The third correction of the traces cuts both ways: without it wildfire gains (0.31 to 0.54, -0.15 to 0.15) and navigation 2 loses (0.73 to 0.23).
5. Not explained: academic advising (0.46 before, 0 to 0.12 in all others), where the reward is many moves away and each costs something.

**The fuller test of recent outcomes counting more** (John: "Build and test it"), as an RL setting `decay-mode-recency` H: step (H + 1) / (H + n). Raw:
`results/recency-2026-12-30.txt`; the change is `results/recency-2026-12-30.patch`, not applied.

| | main | H = 3 | H = 10 |
|---|---|---|---|
| planning benchmark, 18 problems, 3 new seeds | 0.43 | 0.46, +0.03 (0.03) | 0.41, -0.02 (0.03) |
| its last third | 0.52 | 0.53, +0.01 (0.04) | 0.45, -0.06 (0.04) |
| 40 puzzles, right model, 2 seeds: goals | 96.7% | 94.8%, -1.9 (2.1) | 96.4%, -0.3 (0.4) |
| 40 puzzles, learned model | 88.2% | 90.6%, +2.4 (2.1) | 92.9%, +4.7 (2.7) |
| 40 puzzles, RL alone | 53.4% | 53.6% | 53.7% |
| dice, regret | 0.0042 (0.0014) | 0.0050 (0.0012) | 0.0147 (0.0022) |

The gains of the first test (nine problems chosen for their loss, seeds 1 to 3) mostly did not come back with new seeds and all problems. Tri-peaks solitaire
with a learned model does gain: 5, 50 and 92% of goals. With losses passed back whole, the jealous husbands and wives fall to 0% again, so that is no way out.

`table.py` is a small table version of the agent for trying such changes in seconds. It is only a guide: it does not get academic advising with the records either.

## Limits

- Three seeds, and only problems small enough to solve exactly, out of the competition's ten instances per domain.
- The score is not the competition's, so it can not be set beside the planners' published results.
- The baselines are simple. The competition's winners (PROST, Gourmand, Glutton) were not run.
- "Simulations" of different agents are not equal in length: Dyna's is one step, while UCT's and
  Soar's run to the end of the episode.
- Rewards are shifted and scaled by the mean and spread of random play, worked out from the model, for
  all agents alike.

## Running it

    python3 -m venv v && v/bin/pip install pyRDDLGym rddlrepository scipy numpy
    cargo build --release -p soar-cli --features soar-rust
    SOAR_RUST=target/release/soar-lite v/bin/python tools/ippc/run.py out.jsonl 3 -a "unified,UCT 100"
    v/bin/python tools/ippc/report.py out.jsonl

The unified agent takes 15 to 30 minutes of one core per seed over nine problems. Results:
`tools/ippc/results/`.
