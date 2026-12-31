# Soar-Lite-Rust

A Rust implementation of the Soar cognitive architecture, ported from the Lean specification of
Soar (cmcsoar, locked release 2026-11-14) and Soar 9.6.6's C source. It is checked against both
the Lean executable (`soar-lean`) and Soar 9.6.6.

One codebase builds two products, chosen by Cargo features at compile time:
- **Soar-Lite (Rust)**: the core of Soar, with semantic memory. This is the default build.
- **Soar-Rust**: Soar-Lite plus reinforcement learning, working-memory activation, episodic
  memory, chunking and SVS (the `soar-rust` feature).

`version` and `stats` name the build ("Soar-Lite (Rust)" or "Soar-Rust"). `version` also says
that the build mirrors Soar 9.6.6 (C version).

The kernel follows Soar 9.6.6's C design: its Rete, working memory, slots, preference memory,
link-count garbage collection and decider. Agents run with the same decisions, rule firings and
retractions, in the same order, as Soar 9.6.6. Its speed is close to Soar's.

The [Soar-Rust Manual](docs/manual/soar-rust-manual.md) (draft) is the companion to the Soar Manual: what Soar-Rust adds,
what it corrects, and how to install it and connect it to environments and tools.
Two short guides go with it: to the [rule libraries](docs/manual/libraries.md) and to the [World Conventions](docs/manual/conventions.md).

Version 0.0.8 (downloads in [releases/](releases/README.md)). See [PLAN.md](PLAN.md) for the phases and their acceptance checks, and
[docs/sessions.md](docs/sessions.md) for the work log.

## Scope

Both builds:
- the parser;
- working memory and preferences (no working-memory activation);
- all RHS functions;
- matching with a Rete modelled on Soar's `rete.cpp`;
- the decision cycle;
- semantic memory, with its own base-level and spreading activation, held in memory or in a file
  database;
- the full user command set, with every default alias;
- an embedding API with Python bindings;
- the SML protocol used by the Soar Java Debugger.

Soar-Rust adds:
- reinforcement learning (`rl`): Q-learning, SARSA, eligibility traces, GQ(lambda),
  hierarchical RL and templates;
- working-memory activation (`wma`), with decay and forgetting;
- episodic memory (`epmem`), in memory or in a file database;
- Soar 9.6.6's explanation-based chunking (`chunk`) and its explainer (`explain`, `chunk stats`);
- SVS: scenes, SGEL, the scene graph, filters and commands; the `svs` inspection paths
  (`svs .`, `svs S1.scene.world.NODE`, `properties`, `draw`, `clear`, `filters`, `commands`,
  `help` and `dir`); `svs_query` (SML `Agent::SVSQuery`, and `SVSQuery` in Python); and the
  viewer connection (`svs connect_viewer PORT|PATH`), which sends the same lines as Soar 9.6.6.

In Soar-Lite these components' commands are accepted and print a warning, so existing agents
still load. Justifications are built as Soar builds them with learning off.

The Cargo features are `rl`, `wma`, `epmem`, `chunking` and `svs` in `soar-core`; `soar-rust`
turns on all five. Soar-Lite is all of them off.

Soar-Rust also has pilots that Soar does not, off by default: impasses for uncertain RL decisions, chunking that does not learn from a coin toss, and libraries that use them. See
[library/README.md](library/README.md) and [docs/confidence.md](docs/confidence.md). What is frozen as the stable version: [docs/stable.md](docs/stable.md).

Another setting Soar does not have is `chunk merge-justifications` (on by default, listed in
`chunk ?`). It drops repeated conditions from justifications, which can make look-ahead agents
much faster with the same behaviour. Turn it off (`chunk merge-justifications off`, or the
environment variable `KJMERGE=0`) to print justifications exactly as Soar 9.6.6 does. The
comparison tools turn it off; the benchmarks keep it on.

`chunk smem-cue-tests` (on by default) makes chunks over semantic memory test all that the retrieval depended on. As in Soar, a
retrieval backtraces to its cue. Soar leaves two things out, and its chunks are then too general:

1. Which memory a cue names, in `^retrieve <x>`, `^prohibit <x>` or a value of `^query` or `^neg-query`. The chunk now tests it
   with Soar's own link test, as in `^object { <o> @ 12 }`, or `@-` where the identifier had no memory.
2. The contents of `^math-query`, now tested as constants.

A chunk's conditions with such a test are also matched as early as they can be. What is still not tested: that memory will give the
same answer next time (it may have changed, or another memory may have become more active). Turn the setting off (or `KSMEMCUE=0`, as the comparison tools do) for
Soar 9.6.6's chunks.

`chunk allow-opaque confident` (`on` is the default, as in Soar; `off` refuses all chunks over recalls) learns chunks only over recalls that
are certain:

1. Semantic memory: a recall by link (`^retrieve`), or a query that only one memory matches. With several, activation picks one, and a
   chunk would fix that pick. For `max` and `min`, no other memory may have the same extreme value.
2. Episodic memory: a recall by number, or a query that the episode matches exactly.
3. Never certain: a recall that fails, a partial match, `^next` and `^previous`.

Where a chunk is refused the agent goes into the substate again next time; `chunk` prints how many were refused. A chunk that was certain when it
was learned can still go out of date: a memory is added that matches too, or a newer episode matches. `tools/surerecalls/ask.py` measures both.

`chunk add-ltm-links` is Soar's own setting, off there and on by default here: a chunk's actions link the identifiers it makes to
the memories they stood for (`(link-stm-to-ltm <n> 12)`). Without it, an agent that follows links from one memory to the next gets
stuck once a chunk has replaced a recall (`tools/smemcue/walk.py`). A chunk makes its link even if that memory has changed since.
`KLTMLINKS=0` turns it off, as the comparison tools do.

Eligibility traces are on by default (`eligibility-trace-decay-rate` 0.8; 0 with GQ(lambda)), with corrections to Soar's
(`rl --set eligibility-trace-mode corrected|soar`; docs/confidence.md, "Eligibility traces"). An agent with RL rules
then learns other values than in Soar 9.6.6. Set the rate to 0 (or the environment variable `KETRACE=0`) for
Soar's; the comparison tools do.

With `decay-mode exp`, `rl --set decay-mode-recency H` makes recent outcomes count for more: the step is
(H + 1) / (H + n) and not 1 / n. The default, 0, is Soar's.

Both builds also have `multi-attributes --whole-file` (`production optimize-attribute
--whole-file on|off`; with no value it prints the setting), on by default: the
`multi-attributes` declarations of a sourced file apply to all of that file's rules, including
the ones above them. Soar applies a declaration only to rules added after it, so with the setting
on, a rule above a declaration can get a different condition order than in Soar. Turn it off
(or set `KMAFIRST=0`) for Soar's order; the comparison tools do, the benchmarks keep it on.

## Install

Release builds of each product for Linux (x86-64, glibc 2.34 or later) and Windows (x86-64)
hold the same parts:
- `soar-lite` (`soar-rust` in Soar-Rust): the command line;
- `soar-sml`: the kernel the debugger connects to;
- a script that starts `soar-sml` together with the Soar 9.6.6 Java Debugger;
- on Linux, also the Python module.

Each archive has a README.txt with the steps. To build them:

```sh
tools/release/build-linux.sh OUT_DIR   # soar-lite-0.0.8-linux-x86_64.tar.gz
tools/release/build-win.sh OUT_DIR     # soar-lite-0.0.8-windows-x86_64.zip
PRODUCT=rust tools/release/build-linux.sh OUT_DIR   # soar-rust-0.0.8-linux-x86_64.tar.gz
PRODUCT=rust tools/release/build-win.sh OUT_DIR     # soar-rust-0.0.8-windows-x86_64.zip
```

The Windows build needs `rustup target add x86_64-pc-windows-gnu` and the mingw-w64 linker
(`apt-get install gcc-mingw-w64-x86-64`).

For release builds, set `SOAR_AGENTS` to Soar 9.6.6's `Agents` folder. The scripts then build
with profile-guided optimization: `tools/release/pgo.sh` trains on eight of those agents (and on
the `PGO_EXTRA` tasks, if given); Soar-Rust trains its own build with learning on. This makes runs about 5–10% faster. It needs
`rustup component add llvm-tools`.

To build from source, you need a recent stable Rust (tested with 1.97):

```sh
cargo build --release          # target/release/soar-lite and target/release/soar-sml
tools/build_py.sh              # Python module in python/soarlite

# Soar-Rust
cargo build --release --features soar-cli/soar-rust,soar-sml/soar-rust
cargo build --release -p soar-py --features soar-rust
```

## Command line

```sh
soar-lite                       # interactive, like SoarCLI ("soar % " prompt; exit to quit)
soar-lite -s agent.soar         # source a file, then interactive
soar-lite --commands cmds.txt   # run the commands in a file, then exit
```

The commands and their output follow Soar 9.6.6. Examples are `source`, `run`, `print`,
`preferences`, `matches`, `trace`, `stats`, `smem`, `production`, `soar init` and `init-soar`.
`version` prints the product, its version, build date, and the Soar version it mirrors.

## Java Debugger

Put the release's `SoarLite` folder inside the `SoarSuite_9.6.6` folder, next to
`SoarJavaDebugger.sh` (or `.bat`). Then run one of these:

```sh
SoarLite/soar-lite-debugger.sh [agent.soar]      # Linux
SoarLite\SoarLiteDebugger.bat [agent.soar]       # Windows (or drop a .soar file on it)
```

The script starts `soar-sml --port 12121 --agent soar1 [--source FILE]`. It then starts Soar's
debugger with `-remote -port 12121 -agent soar1`. Loading files, the command box,
run/step/stop and the watch levels all go to Soar-Lite.

## Python

`soarlite.sml` uses the names of Soar 9.6.6's Python SML client, so most drivers need only
their import line changed. See [python/README.md](python/README.md).

```python
import soarlite.sml as sml          # instead of: import Python_sml_ClientInterface as sml
k = sml.Kernel.CreateKernelInCurrentThread(True, 0)
agent = k.CreateAgent('soar')
agent.LoadProductions('agent.soar')
agent.RunSelf(10)
```

## Speed and memory

Soar-Lite, measured on the 36 agents in Soar 9.6.6's `Agents` folder, up to 5,000 decisions each:
- Every in-scope agent runs the same as in Soar. The five that differ use RL or episodic
  memory.
- Kernel CPU time is 1.11x Soar 9.6.6's (geometric mean over the agents that run 20 ms or
  more). Examples: fifteen-puzzle 0.97x, water-jug-look-ahead 0.84x,
  towers-of-hanoi-recursive 1.12x.
- Loading (2026-12-22, one-pass loader): blocks-world RL's 5,131 rules take about 0.14 s of CPU
  time against Soar's 0.15 s, 958 rules of a mixed file 0.03 s against 0.04 s, and 4,736 rules
  of Teach-Soar-90 0.23 s against 0.17 s.

Soar-Rust on the Soar-Lean task families (2026-12-25; seeds 1-3, merge-justifications on):
- All 126 runs with learning off and all 124 with chunking always on (2 episodes each) behave as
  in Soar 9.6.6: same decisions, firings, working-memory changes and results.
- Kernel CPU time is 0.73x Soar's with learning off (0.68x on the original families, 0.79x on
  world-lean) and 0.81x with chunking (0.75x and 0.87x). Other work ran on the machine during
  these passes, so single runs in them are noisy.
- Peak memory is level with Soar's with learning off (0.94x original, 1.06x world-lean) and 1.05x
  with chunking (1.00x and 1.11x).
- Timed again on an idle machine (medians of 5): blocks-world-hrl 0.82x original and 0.69x
  world-lean. A few short runs with chunking are still slower than Soar, mostly 1.0-1.3x
  (mac-look-ahead, mac-look-ahead-numeric, blocks-world-hierarchical-lookahead,
  water-jug-look-ahead-failure-states, whose original version is 1.6x at 0.04 s).

Memory: after `run 5000` the release agents use about as much memory as Soar or less. Loading
large rule sets costs about the same: blocks-world RL (5,131 rules) adds 9 MB to an empty
agent against Soar's 11 MB, and Teach-Soar-90's 4,736 rules 23 MB against 22 MB. Setting `MIMALLOC_PURGE_DELAY=0` returns freed memory to the system at once, saving
1–4 MB at a 10–15% time cost.

To rerun the benchmarks: `tools/bench/agentscmp.py`. For the Soar-Lean task families:
`tools/bench/families.py` (the family programs and harness are in SoarGroup/Soar-Lean-Agents,
Tasks/Families, with its Soar/soar-library beside them).

## Checks

| Check | Tool | Result |
|---|---|---|
| Parsing matches soar-lean | `tools/parsecmp.py` | 3,432/3,433 files; the other is a classified `$$` case |
| Matching | `tools/matchcmp.py`, `tools/matchfuzz.py` | all in-scope programs |
| Decision cycle and semantic memory | `tools/run_inscope.sh`, `tools/kcmp.py` | 1,695/1,695 programs |
| Scripted command sessions match Soar 9.6.6 | `tools/clicmp.py` | 674/674 commands |
| Full trace-3 sweep, with and without `init-soar` | `tools/runcmp.py` | 3,192/3,194; the other two are out of scope (RL) or an accepted smem-order case |
| SML sessions and Java Debugger | `tools/sml/smlcmp.py`, `tools/sml/dbgshot.sh` | all messages identical; debugger screenshots identical |
| Python drivers | `tools/py/pycmp.py` | Water Jug and a grid world identical |
| Soar-Rust: RL, vs Soar 9.6.6 and soar-lean | `RL=1 tools/runcmp.py`, `tools/rlleancmp.py` | 151/151 and 151/151 |
| Soar-Rust: working-memory activation | `FEAT=wma tools/runcmp.py` | 428/429; the other is an accepted `trace --wma` line order |
| Soar-Rust: episodic memory | `FEAT=epmem,wma,smem-db-file tools/runcmp.py`, `tools/epdbcmp.py` | 1,418/1,419 (the WMA line order) and 25/25 |
| Soar-Rust: chunking, trace and learned rules | `FEAT=chunk tools/runcmp.py` | 151/152; the other is a Soar harness artifact |
| Soar-Rust: `explain` and `chunk stats` | `tools/explaincmp.py` | 121/134 programs the same (7,292 commands); 10 crash Soar 9.6.6 itself and are the same until then; 3 differ in a counter or in address-dependent order |
| Soar-Rust: SVS | `FEAT=svs tools/runcmp.py`, `tools/svsenvcmp.py` | 127/131 and 7/8; the rest are ties SVS breaks by heap address |
| Soar-Rust: SVS inspection, svs_query, viewer | `tools/svscli/svsclicmp.py` | `svs` command output, query replies and the viewer stream identical |

See [tools/README.md](tools/README.md) for how to run each check. Reference inputs (Soar 9.6.6,
cmcsoar) go in `reference/`; see [docs/inputs.md](docs/inputs.md).

## Layout

| Crate | Purpose |
|---|---|
| `crates/soar-core` | Parser, the Soar-style kernel (`kernel/`), the spec port kept as the test oracle (`agent/`), semantic memory, the command set (`cli/`), the embedding API |
| `crates/soar-cli` | `soar-lite` (command line) and test dump tools |
| `crates/soar-sml` | `soar-sml`: SML wire protocol, events and XML trace for the Soar Java Debugger |
| `crates/soar-py` | Python bindings (`python/soarlite`) |

---
Built by Claude, supervised by John E. Laird.
