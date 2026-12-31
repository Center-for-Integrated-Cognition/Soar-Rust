# The World Conventions: a Short Guide

31 December 2026. Based on World-Conventions v8 of 30 December 2026 (724 rows) and Soar-Conventions (315 rows), in
SoarGroup/Soar-Lean-Agents, folder `Conventions`. Those two specifications are the reference; this guide only summarizes.

The conventions say how to write a Soar agent so that its rules, the shared library and generated code fit together. They are ordered in
levels, from what Soar itself is to what one application needs. A higher level builds on the lower ones. Where two rows
disagree, the more specific one wins.

**NEW** marks a level or a specification added since 21 November 2026. In that time the set grew from 589 to 724 rows (150 new, 15 dropped or replaced).

## The levels at a glance

| Level | About | Applies to | Rows | New |
|---|---|---|---|---|
| L0 | What Soar is | Every program | 114 | 1 |
| L1 | What the architecture requires | Every program | 25 | 1 |
| L2 | Universal practice | Every program | 15 | 1 |
| L3 | Guidance | Every program | 112 | 9 |
| L4 | Default rules | With `soar-base` | 9 | 0 |
| L5 | Classic selection space | With look-ahead | 13 | 4 |
| L6 | Program organization | Library programs | 19 | 9 |
| L7 | World state | Library programs | 47 | 22 |
| L8 | Desireds (goals) | Library programs | 37 | 13 |
| L9 | Operators | Library programs | 28 | 2 |
| L10 | Application and output | Library programs | 17 | 6 |
| L11 | Learning | Library programs | 8 | 3 |
| L12 | Scene and attention | Agents that perceive objects | 10 | 6 |
| L13 | Grounding | Agents that must find objects | 35 | 21 |
| L14 | Selection space | With look-ahead | 75 | 8 |
| L15 | Substates, search and look-ahead | With look-ahead | 29 | 5 |
| L16 | Iterative deepening | With look-ahead | 50 | 7 |
| L17 | Means-ends subgoaling | With means-ends analysis | 5 | 1 |
| L18 | Time and future events | Tasks with time | 17 | 4 |
| L19 | Goal completion and memory storage | Library programs | 9 | 3 |
| L20 | Thor-Soar | The kitchen agent only | 45 | 19 |
| **L21 NEW** | Strategy selection | Generated agents | 1 | 1 |
| **L22 NEW** | Multi-agent | Agents that model other agents | 4 | 4 |

## The two new levels

1. **NEW: L21 Strategy selection.** How the description of a task decides which methods the agent uses: look-ahead, iterative deepening, means-ends analysis, learning. It has one row so far: when a task is a set of slots to fill and the order does not matter, fill them in one fixed order.
2. **NEW: L22 Multi-agent.** How an agent predicts another agent: it puts itself in the other's place, in a substate with its own goals, its own copy of the world and only what it believes. The model can always act and never looks ahead itself. The task says whether agents move together or in turn. The library has no rules for this yet.

## Every program: L0 to L3

1. **L0 What Soar is.** Definitions: rules, working memory, preferences, decisions, impasses, memories, learning. No program can violate it. **NEW** When RL makes its last update of an episode.
2. **L1 What the architecture requires.** What fails if you do it differently, such as how rule conditions are linked and how support works. **NEW** The care needed when a rule names one state twice and also has a negated test.
3. **L2 Universal practice.** What nearly every Soar program does. **NEW** The more specific row wins.
4. **L3 Guidance.** Good design for state, operators, goals, search, memory and learning. **NEW**
   1. Count objects that nothing tells apart, instead of naming each.
   2. One instance of a proposal for each operator, and no two rules that propose the same one.
   3. Do not learn from a result that rests on a random pick or on a failed retrieval.
   4. End an episode of learning by halting in an operator.
   5. When order does not matter, fix it.

## The library's foundation: L4 to L11

5. **L4 Default rules.** What the default rules give every state: its name, the top state, waiting.
6. **L5 Classic selection space.** What remains of Soar's original look-ahead rules. **NEW** Which learning settings look-ahead needs, that states share what never changes, and that a cut-off of the search is not a verdict on the task.
7. **L6 Program organization.** Names, files, folders, flags and constants. **NEW** A fixed load order; how a task declares things to the library; how a higher library extends an operator of a lower one; flags that are always true or false; output through the log.
8. **L7 World state.** The situation as objects and relations. **NEW** The level that grew most:
   1. **Grids:** cells, adjacency, directions, distance, size, and what may change.
   2. **Maps built from perception,** with what is unknown marked.
   3. **Point of view:** every state says who "self" is.
   4. **Only input rules read the input.**
   5. **Assumptions** are stated and marked.
   6. Counts for objects that are alike, and marks for objects that never change.
9. **L8 Desireds.** Goals as structures that are achieved or not. **NEW**
   1. **Phases, loops, repeats and termination.**
   2. **Goals to maintain,** and not only to reach.
   3. **How a run ends:** one task, task after task, or on the environment's signal.
   4. Goals over all objects of a kind, about what is held, and about relations that the task names.
10. **L9 Operators.** Task operators, composite operators and internal ones; preconditions and proposals. **NEW** Proposals for a choice with one option left, and for steps that achieve no goal by themselves.
11. **L10 Application and output.** The same operator, applied internally in look-ahead or sent to the environment. **NEW** A description of the environment's interface; what to do about output errors, about commands that are never answered, and about waiting to see the result of an action.
12. **L11 Learning.** What rules must test for chunks to be correct. **NEW** Unknown outcomes, hints for matching, and a list of known defects of Soar that make chunks wrong.

## Perception: L12 and L13

13. **L12 Scene and attention.** The scene holds all that the agent knows of; attention picks what enters the world. **NEW** Objects out of view stay, with their last known place, and are marked as not seen now.
14. **L13 Grounding.** Matching the object in a goal to a real one. **NEW** Mostly new:
    1. **Memory:** who asks it, how the answer enters the world, and what to do when it finds nothing.
    2. **Search:** always have a next step when an object is not seen, and remember where the agent has looked.
    3. **Objects made from others,** such as a slice: look for the source.

## Choosing by look-ahead: L14 to L17

15. **L14 Selection space.** How tied operators are tried in a copy of the world, what the results can be, how they become preferences, and when to change a flag. **NEW** A loss in a game, "no verdict", and numbers for goals to maintain.
16. **L15 Substates, search and look-ahead.** What a look-ahead state contains, preferences among operators, and cost. **NEW** Steps that never need comparing; look-ahead that fits the time the environment allows; recovery from errors only in the real world.
17. **L16 Iterative deepening.** How the depth or cost limit grows, and what counts as failure under a limit. **NEW** Deepening by cost, lower bounds, a step limit, and results that depend on the state they came from.
18. **L17 Means-ends subgoaling.** Selecting an operator that cannot apply yet, and working on its preconditions. **NEW** A subgoal must not undo what the operator above it needs.

## Time, the end, and applications: L18 to L20

19. **L18 Time and future events.** The clock, and things that will happen (a pan that heats). **NEW** Waiting for an event, and events in look-ahead.
20. **L19 Goal completion and memory storage.** What happens when a task succeeds or fails. **NEW** Every task ends the same way, also on failure; a state with nothing to do is detected as stuck; what goes into semantic memory.
21. **L20 Thor-Soar.** What only the kitchen agent needs. **NEW** A limited field of view, objects that return with a new name, walking up before acting, and searching surfaces.

## For Soar in general

Soar-Conventions holds the same L0 to L5, written for programs that do not use the library, and two levels of its own:

1. **L3S** (4 rows): general guidance that the World Conventions replace with one specific form.
2. **L6P** (14 rows): stricter rules for generated agents, such as declared attributes, one template for each operator, and goals and failures declared once.

## What may be missing

These come from a reading of all levels against the libraries, and are proposals to judge. The first four matter most for this release.

1. **Learned action models.** No row says how an agent represents, checks or repairs what it has learned about its own operators. Soar-Rust's new learning library does this, in a form of its own.
2. **Uncertainty and chance.** No row covers actions whose outcome varies, or a choice between values that are not yet certain.
3. **Reinforcement learning.** There is a reward for success and failure, and advice on when to use it. Nothing says what an RL rule should test, how to reward parts of a goal, or how values and look-ahead work together.
4. **One form for ending and reward.** Set B of the [libraries](libraries.md) uses `^reward` and `^done`; the conventions use `^success` and `^failure`.
5. **Strategy selection (L21) is nearly empty.** The advice on when to use which search setting is in L14. Nothing covers an agent that changes its strategy while it runs.
6. **Episodic memory.** There are single rows about its use, but no common way to store and reuse solutions, failures or postponed goals. Semantic memory has one only for objects in a scene.
7. **Interruption.** Goals can be ordered in phases, but not suspended and resumed, or ranked against a new, more urgent one.
8. **Richer goals.** Negation, counts and relations of three arguments need a rule of the task. A goal set is limited to 10 parts.
9. **Checking an action's result.** Errors that the environment reports are covered. An action that is reported as done but had another effect is not.
10. **Spatial reasoning beyond grids.** SVS and continuous space have almost no rows.
11. **Language and instruction.** Named as a source of goals, but not specified.
12. **Multi-agent (L22) is a start.** Cooperation, communication and several other agents at once are not covered, and three of its four rows wait for library rules.

**One row to correct.** L3-065 says that chunking does not trace back to the cue of a retrieval from semantic or episodic memory. In our tests
it does, in Soar 9.6.5 and in Soar-Rust. What Soar leaves out is which memory a cue names, and what a math query compares; Soar-Rust adds both.
