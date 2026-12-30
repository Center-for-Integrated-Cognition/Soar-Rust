# Claims, prior work and benchmarks for the decision confidence pilot

Draft of 2026-12-23, for John Laird to accept or change. The mechanisms and the numbers are in
[confidence.md](confidence.md); the numbers here are from commit c69ca77, before the model is judged by
its one-step predictions. The survey is one night's search, not a systematic review: "none found" means
no more than that. Some papers were read only in part. Results on nine kinds of planning-competition
problems, with lesions, are in [ippc.md](ippc.md).

**Since 2026-12-29** the kernel no longer keeps one-step records, judges the model, or holds back chunks to see whether a pick
mattered ([confidence.md](confidence.md), "What was taken out"). The numbers below are from before and were not repeated. In the planning competitions the score is now
0.33 for 0.53, and the lowest domain is at 0, so claim 1 no longer holds there as written. Claim 5 has lost its mechanism, and claim 6 is weaker: a chunk over an uncertain pick is never learned, so nothing wrong is locked in, but the reasoning
is not compiled either.

## The overall claim

One agent, with one setting and an approximate model, does well over a whole life of varied
problems, and needs less reasoning as it learns. No prior system was found that combines all the parts.

| # | Claim | Metric | Evidence so far |
|---|---|---|---|
| 1 | **Range of tasks.** One setting works whether the model is right or wrong, with no signal of which | Worst phase: the most regret given up to the best agent of any phase | `life`: 0.013, next best 0.050. One task, made here. [Planning competitions](ippc.md): one setting, 9 domains, lowest domain score 0.35 of 1, where UCT with 14 times the simulations falls to 0.04 |
| 2 | **Pre-encoded knowledge.** Operators, an approximate model and an RL template; no hierarchy, relevant features or simulation counts | Items a person supplies per task, at equal regret | The same lookahead rules in 3 tasks. `life`, right model: 0.003, for 0.060 of Q-learning told the features |
| 3 | **Training.** Thinking replaces most real trials, then fades | Real trials, and total simulations, to reach a given regret | Dice: about the regret of 10 simulations per decision with a fifth of them. Not shown in blackjack or the maze. Planning competitions: the score of UCT with a fourteenth of its simulations, but thinking fades only where situations return |
| 4 | **Many irrelevant features.** Learned rules test only what the reasoning used | Regret in unseen situations, per real trial | `life`: one trial counts for 256 items. Standard Soar gets most of this too. Not shown in the planning competitions, where rules test the whole situation |
| 5 | *Deferred to the work on action learning (John, 2026-12-22).* **Wrong models** are corrected by real experience | Regret as the model's error grows | `life`: 0.049, for 0.212 with both kinds counted the same; 9.6.6 features alone give 0.047 |
| 6 | **Chance and ties.** Reasoning is compiled without locking in a lucky pick | Wrong rules learned; regret afterwards | `cues`: 0 wrong rules per run, for 3.05 |

Not claimed: coping with a world that changes (no agent here does; it belongs with expectation learning);
that any source of knowledge can supply the evidence (only lookahead was tested); no human setup (each task
needs its operators and an RL template).

## Prior work closest to each claim

| Claim | Work | Difference |
|---|---|---|
| 1 | [Daw, Niv and Dayan 2005](https://sites.socsci.uci.edu/~lpearl/courses/readings/DawEtAl2005.pdf): the less uncertain of planning and habit wins | Does not compile |
| 1 | [Lee, Shimojo and O'Doherty 2014](https://pmc.ncbi.nlm.nih.gov/articles/PMC3968946): reliability from state and reward prediction errors | Weights two systems, not rules |
| 2 | [MAXQ](https://ar5iv.arxiv.org/html/cs/9905014) | The programmer gives the hierarchy |
| 2 | [HI-MAT](https://icml.cc/imls/conferences/2008/papers/458.pdf): MAXQ hierarchies from causal analysis of one successful run | Needs factored models and a solved source task |
| 2 | [PEORL](https://ar5iv.arxiv.org/html/1804.07779): symbolic planning with RL on options | Needs a hand-written action description |
| 3 | [When to Plan](https://arxiv.org/pdf/2607.16421) (2026): a learned switch; planning fades | Assumes a right model; not new alone |
| 3 | [Mixed Instrumental Controller](https://pmc.ncbi.nlm.nih.gov/articles/PMC3586710) (2013): simulates if values are uncertain and close | Simulated results seem not to be kept |
| 4 | [Explanation-Based RL](https://www.usu.edu/cs/people/NicholasFlann/mlj.pdf) (Dietterich and Flann 1997) | Needs a complete and correct model |
| 4 | [Option Iteration](https://arxiv.org/pdf/2310.01569): search distilled into options | Networks, many samples |
| 4 | Soar plays dice, [2011](https://cdn.aaai.org/ocs/4189/4189-17776-1-PB.pdf) and [2012](https://raw.githubusercontent.com/SoarGroup/website-downloads/main/pubs/paper-3-2-38.pdf): model values chunked into RL rules | The model gives the first value only |
| 5 | [EBNN](https://proceedings.nips.cc/paper_files/paper/1992/file/851ddf5058cf22df63d3344ad89919cf-Paper.pdf) (Mitchell and Thrun 1992): explanations weighted by the model's one-step accuracy | Not new alone |
| 5 | [Dyna-2](https://icml.cc/imls/conferences/2008/papers/564.pdf): separate values for real and simulated experience | Adds them |
| 5 | [Multi-fidelity RL](https://dspace.mit.edu/handle/1721.1/104936): better simulators override worse | Assumes optimistic simulators |
| 5 | [MIN-UCB](https://arxiv.org/html/2405.02594v2): drops biased data that does not help; proves some bound on the bias is needed | Bandits |
| 5 | [STEVE](https://ar5iv.labs.arxiv.org/html/1807.01675), [MBPO](https://arxiv.org/abs/1906.08253), [M2AC](https://arxiv.org/pdf/2010.04893), [Kalweit and Boedecker](https://proceedings.mlr.press/v78/kalweit17a.html), [selective Dyna](https://arxiv.org/pdf/2007.02418) | Weight or mask model data in networks |
| 6 | [ACT-R's production compilation](https://arxiv.org/pdf/2201.09305) | Keeps the choice open, without a test |

Cautions: one-step accuracy is a weak proxy for how well a model plans
([Talvitie](https://arxiv.org/pdf/1612.06018)). Hierarchical RL for changing worlds does exist
([DISk](https://ar5iv.labs.arxiv.org/html/2203.11176),
[CoHAC](https://relevant-project.github.io/pubs/jardim24msc.pdf)).

## Benchmarks

**Many domains, one agent (claim 1).**

| Suite | Diversity | Fit for a Soar agent |
|---|---|---|
| **Probabilistic planning competitions** [2011](https://users.cecs.anu.edu.au/~ssanner/IPPC_2011/), [2014](https://cs.kent.ac.uk/people/staff/mg483/IPPC_2014/IPPC_2014_Presentation_Discrete.pdf). **Chosen**, see [ippc.md](ippc.md) | 12 discrete domains, 10 instances each; rules against domain-specific code | Best: Boolean, stochastic, comes with the model, small instances have exact solutions |
| [OpenSpiel](https://github.com/google-deepmind/open_spiel/blob/master/docs/games.md) | Over 70 games: board, card, dice, one to many players | Good second. Opponents complicate it. Has Pig, blackjack, Liar's Dice |
| General Game Playing | Many games, rules given as logic | Good, but mostly deterministic with opponents. Its papers could not be read |
| [PDDLGym](https://ar5iv.arxiv.org/html/2002.06432) | 20 relational domains | Good for claim 4; only three are probabilistic |
| [XLand-MiniGrid](https://ar5iv.labs.arxiv.org/html/2312.12044) | Millions of generated rule sets in one grid world | Rules are hidden: for action learning |
| [GVGAI](https://arxiv.org/pdf/1802.10363) | 180 small video games | 40 ms per step; moving objects |
| [ARC-AGI-3](https://arxiv.org/html/2603.24621) | 135 novel games, goals not told | Tests discovery of rules and goals: too early |

**Single abilities.** [Two-step task](https://cbmm.mit.edu/sites/default/files/publications/KoolEtAl_PLOS_CB_0.PDF)
(Kool et al.; planning hardly pays in the original), Taxi
([Soar-RL version, 2009](https://raw.githubusercontent.com/SoarGroup/website-downloads/main/pubs/bazald_-_tr1.pdf)),
[Mouselab-MDP](https://cocosci.princeton.edu/papers/Callaway_CogSci_2018.pdf) (price of reasoning, known optimum).

**Later, for a changing world.** [LoCA](https://github.com/chandar-lab/loca),
[NovGrid](https://ar5iv.labs.arxiv.org/html/2203.12117), [Forager](https://arxiv.org/html/2605.01131).
