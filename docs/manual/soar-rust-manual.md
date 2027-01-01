# Soar-Rust Manual

**A companion to the Soar Manual**

Version 0.1.0, 1 January 2027

> Sections marked **[EXPERIMENTAL]** describe features that work, but are new and may change in a later release.
> They are off by default. In this version that is [section 6, Learning with uncertainty](#6-learning-with-uncertainty-experimental).

## Contents

1. [About this manual](#1-about-this-manual)
2. [Installing Soar-Rust](#2-installing-soar-rust)
3. [What is on by default and differs from Soar 9.6.6](#3-what-is-on-by-default-and-differs-from-soar-966)
4. [Extensions to existing parts of Soar](#4-extensions-to-existing-parts-of-soar)
5. [New commands](#5-new-commands)
6. [Learning with uncertainty](#6-learning-with-uncertainty-experimental)
7. [Corrections: Soar 9.6.6 defects left out](#7-corrections-soar-966-defects-left-out)
8. [What Soar-Rust does not have, and small differences](#8-what-soar-rust-does-not-have-and-small-differences)
9. [Connecting to environments and tools](#9-connecting-to-environments-and-tools)
10. [Moving an agent between Soar and Soar-Rust](#10-moving-an-agent-between-soar-and-soar-rust)

Appendices: [A. Settings and environment variables](#appendix-a-settings-and-environment-variables),
[B. How closely Soar-Rust follows Soar 9.6.6](#appendix-b-how-closely-soar-rust-follows-soar-966)

---

## 1. About this manual

### 1.1 What Soar-Rust is

Soar-Rust is a reimplementation of the Soar 9.6.6 kernel (the C version) in Rust. It was written from Soar's C source and
from a formal specification of Soar in Lean. It has all of Soar's memories and learning mechanisms: semantic memory,
episodic memory, reinforcement learning, working-memory activation, explanation-based chunking and SVS.

It runs ordinary Soar programs. Nothing in a `.soar` file has to change.

### 1.2 How to use this manual

The Soar Manual remains the reference for the language, the architecture and the commands. This manual covers only:

1. what Soar-Rust adds to Soar 9.6.6 (sections 4, 5 and 6);
2. where it departs from Soar 9.6.6 on purpose, because of a defect there (section 7);
3. what is missing or slightly different (section 8);
4. how to install it, and how to connect it to environments, debuggers and other tools (sections 2 and 9).

If a topic is not mentioned here, the Soar Manual applies. "Soar" below means Soar 9.6.6.

The `help` command prints Soar's own pages. Where a command has more or other settings here, its page ends with a section
"In Soar-Rust". `help levels`, `help rete` and `help snapshot` describe the commands that Soar does not have. `help chunk` is
changed in place, because Soar's page calls some settings disabled that work here.

### 1.3 Versions

`version` tells you what you are running:

```
Soar-Rust
version 0.1.0
Build date: Jan  1 2027 12:00:00
Mirrors Soar 9.6.6 (C version)
```

Soar-Rust is not an official Soar release.

---

## 2. Installing Soar-Rust

### 2.1 What is in a release

There is one archive for Linux and one for Windows. Each unpacks to a folder named `SoarRust`:

| Linux | Windows | What it is |
|---|---|---|
| `soar-rust` | `soar-rust.exe` | The command line, like Soar's own CLI |
| `soar-sml` | `soar-sml.exe` | A Soar kernel that debuggers and SML clients connect to over a socket |
| `soar-rust-debugger.sh` | `SoarRustDebugger.bat` | Starts `soar-sml` and Soar's Java Debugger together |
| `python/` | `python\` | The Python module |
| `jfree/` | `jfree\` | A chart library that the Java Debugger needs for its chart view |
| `library/` | `library\` | Rule libraries for learning with uncertainty (a pilot), described in [learning-library.md](learning-library.md) |
| `docs/` | `docs\` | This manual, the guide to `library/`, and two guides from Soar-Lean-Agents: to the Soar library and to the conventions |
| `README.txt` | `README.txt` | Short instructions for the platform |

### 2.2 Requirements

| | Linux | Windows |
|---|---|---|
| Processor | x86-64 | x86-64 |
| System | glibc 2.34 or later (Ubuntu 22.04, Debian 12, RHEL 9 or newer) | 64-bit Windows |
| Python module | Python 3.8 or later | 64-bit Python 3.8 or later |
| Java Debugger | SoarSuite 9.6.6 and Java | SoarSuite 9.6.6 and Java |

There is no macOS build.

### 2.3 Linux

1. Unpack the archive: `tar xzf soar-rust-VERSION-linux-x86_64.tar.gz`
2. Check it: `echo version > v.txt && SoarRust/soar-rust --commands v.txt`
3. For the Java Debugger, move the `SoarRust` folder into your `SoarSuite_9.6.6` folder, next to
   `SoarJavaDebugger.sh` (section 9.4).
4. For Python, put the `python` folder on `PYTHONPATH` (section 9.2):
   `export PYTHONPATH=/path/to/SoarRust/python`

### 2.4 Windows

1. Unzip the archive.
2. Start `SoarRust\soar-rust.exe` and type `version`. The programs are not code-signed, so Windows may warn you the
   first time.
3. For the Java Debugger, move the `SoarRust` folder into your `SoarSuite_9.6.6` folder, next to
   `SoarJavaDebugger.bat` (section 9.4).
4. For Python, put the `python` folder on `PYTHONPATH` (section 9.2):
   `set PYTHONPATH=C:\path\to\SoarRust\python`
5. The first time `soar-sml.exe` runs, Windows may ask whether it may use the network. Allow it for private networks.

### 2.5 Building from source

You need a recent stable Rust (1.97 has been used). From the repository's folder:

```sh
cargo build --release --features soar-cli/soar-rust,soar-sml/soar-rust
cargo build --release -p soar-py --features soar-rust
cp target/release/lib_soarlite.so python/soarlite/_soarlite.abi3.so    # Linux
```

1. The command line is then `target/release/soar-lite` (the release scripts rename it to `soar-rust`), and the kernel for
   debuggers is `target/release/soar-sml`.
2. Without the `soar-rust` features you get Soar-Lite: the core of Soar with semantic memory. It accepts the commands of
   the parts that are left out, and prints a warning.
3. `PRODUCT=rust tools/release/build-linux.sh OUT` and `PRODUCT=rust tools/release/build-win.sh OUT` make the release
   archives. Set `SOAR_AGENTS` to the `Agents` folder of SoarSuite 9.6.6 for a profile-guided build, which is about 5 to 10%
   faster.

### 2.6 The command line

```sh
soar-rust                       # interactive; "exit" to quit
soar-rust -s agent.soar         # source a file, then interactive
soar-rust --commands cmds.txt   # run the commands in a file, then exit
```

---

## 3. What is on by default and differs from Soar 9.6.6

These are the settings whose default differs from what Soar does. The others in this manual are off until you ask for them.

| Setting | What it changes | Can it change what an agent does? | Section |
|---|---|---|---|
| `chunk smem-cue-tests on` | Chunks over semantic memory are less general | Yes, with chunking over semantic memory | 4.1 |
| `chunk add-ltm-links on` | Chunks keep links to semantic memory | Yes, with chunking over semantic memory | 4.1 |
| `chunk merge-justifications on` | Repeated conditions are dropped from justifications | No, except for how justifications print | 4.1 |
| `rl --set eligibility-trace-decay-rate 0.8` and `eligibility-trace-mode corrected` | Reward reaches earlier operators sooner | Yes, for every agent that learns with RL | 4.4 |
| `multi-attributes --whole-file on` | A declaration applies to all rules of its file | Order only (see below) | 4.6 |
| `rete value-joins on` | Some conditions are matched in a faster order | Order only (see below) | 5.1 |
| `levels fast on` | Identifier levels are updated more cheaply | No | 5.2 |

"Order only" means that the matches are the same, but rules that fire in the same wave can fire in another order. That
can change a random choice among tied operators, or the outcome when rules in one wave make conflicting changes.

**To get Soar 9.6.6's behaviour**, put these lines at the top of the agent's first file, before any rule:

```
rete value-joins off
levels fast off
multi-attributes --whole-file off
chunk merge-justifications off
chunk smem-cue-tests off
chunk add-ltm-links off
rl --set eligibility-trace-decay-rate 0
rl --set eligibility-trace-mode soar
```

Soar itself does not know most of these commands, so keep them in a file of their own if the agent must also run there. You
can also leave the agent alone and set environment variables instead (appendix A). The corrections in section 7 have no
switch, apart from those listed here.

---

## 4. Extensions to existing parts of Soar

### 4.1 Chunking

Read with the Soar Manual's chapter on procedural knowledge learning, and `help chunk`.

#### `chunk smem-cue-tests on | off` (default on)

When a result depends on a semantic memory retrieval, the chunk should test everything the retrieval depended on. Soar
backtraces a retrieval to its cue, but leaves two things out, so its chunks can be too general. Soar-Rust adds them:

1. **Which memory the cue named**, in `^retrieve <x>`, `^prohibit <x>`, or a value of `^query` or `^neg-query`.
2. **The contents of `^math-query`**, tested as constants.

For example, take an agent that answers "what color is this object?" by retrieving the object's memory. The first object is
linked to `@1`, which is red. Soar-Rust learns:

```
sp {chunk*answer*OpNoChange*t3-1
    :chunk
    (state <s1> ^operator <o1>)
    (<o1> ^name work ^thing <t1>)
    (<t1> ^object { <o2> @ 1 })
    -->
    (<t1> ^answer red)
}
```

With the setting off, as in Soar, the last condition is `(<t1> ^object <o2>)`, and the agent then answers "red" for every
object. The test `@ 1` is Soar's own test for a link to a long-term memory. A chunk tests `@-` where the identifier in the
cue had no memory.

What a chunk still does not test is that memory will give the same answer next time. Its contents may have changed, or another
memory may have become more active. The next setting is about that.

#### `chunk allow-opaque confident` (default on, as in Soar)

`allow-opaque` controls whether chunks may rest on a recall from semantic or episodic memory. Soar has `on` and `off`.
Soar-Rust adds `confident`: chunks are learned only over recalls that are certain.

| Recall | Certain when |
|---|---|
| Semantic memory, `^retrieve` | always |
| Semantic memory, `^query` | only one memory matches; for `max` and `min`, no other memory has the same extreme value |
| Episodic memory, `^retrieve` | always |
| Episodic memory, `^query` | the episode matches the cue exactly |
| `^next`, `^previous`, a partial match, a recall that fails | never |

Where a chunk is refused, the agent goes into the substate again next time. `chunk` prints how many were refused.
A chunk that was certain when it was learned can still go out of date, if a matching memory is added or a newer episode
matches.

#### `chunk add-ltm-links on` (default on; off in Soar)

This is Soar's own setting with another default. A chunk's actions link the identifiers they create to the memories they
stood for, as in `(link-stm-to-ltm <n> 12)`. Without it, an agent that follows links from one memory to the next gets
stuck once a chunk has replaced a recall. The chunk makes its link even if that memory has changed since.

#### `chunk merge-justifications on | off` (default on)

Drops repeated conditions from justifications. This can make look-ahead agents much faster and does not change what they do. Turn it
off to print justifications exactly as Soar does.

#### `chunk allow-uncertain-operators on | off | confident` (default on)

Controls whether chunks may rest on an operator that was picked at random. `confident` belongs to section 6, which describes it.
`chunk ?` lists this setting with its value.

1. `on`: as in Soar, every such chunk is learned.
2. `off`: no chunk is learned over a random selection.
3. `confident`: no chunk is learned over a selection that reinforcement learning has not settled.

### 4.2 Semantic memory

Semantic memory behaves as in Soar. Two things differ:

1. Chunks over retrievals are less general (section 4.1).
2. A file database is in Soar-Rust's own format, not SQLite (section 8.1).

### 4.3 Episodic memory

Read with the Soar Manual's chapter on episodic memory. All of these are off or absent unless an agent uses them.

#### Parts of a cue that must match: `^require`

A query returns the best partial match, whatever that match lacks. `^require <n>`, where `<n>` is an identifier inside the
cue, limits the search to episodes that match everything under `<n>`. The rest of the cue is matched as usual.

```
(<cmd> ^query <q> ^require <act>)
(<q> ^action-taken <act> ^world <w>)
(<act> ^name open)
(<w> ^light on)
```

You can give several `^require`. If no episode qualifies, the query fails as usual.

#### Only what changed: `^changes`

With `^next` or `^previous`, `^changes` reports the differences between the episode retrieved before and the new one, so that rules do not
have to compare two whole episodes.

| On the command | Meaning |
|---|---|
| `^changes only` | Report the changes; do not build the new episode in working memory |
| `^changes update` | Report the changes, and change the retrieved episode in place |
| `^changes-root <id>` | Report only what can be reached from this identifier of the retrieved episode |
| `^changes-exclude <attr>` | Leave this attribute out; can be given several times |
| `^until <cond>` | Step on to the first episode that matches this cue, and report the changes over all the steps |
| `^max-steps <n>` | With `^until`: look at no more than this many episodes (default 100) |

The changes are on `^epmem.result.changes`, in the identifiers of the retrieved episode:

| Attribute | Contents |
|---|---|
| `^from-episode`, `^to-episode` | The numbers of the two episodes |
| `^added`, `^removed` | One for each element: `^id`, `^attribute`, `^value` |
| `^changed` | One for each element: `^id`, `^attribute`, `^old`, `^new` |

This rule has just retrieved episode 2, and asks what is different when the light goes on:

```
sp {ask*changes
   (state <s> ^operator.name compare ^epmem.command <c>)
   (<c> ^retrieve <r>)
-->
   (<c> ^retrieve <r> - ^next <n> ^changes only ^until <u> ^max-steps 10)
   (<u> ^light on)}
```

The result looks like this:

```
(R2 ^changes C3 ^memory-id 5 ^present-id 9 ^retrieved R4 ^success N1)
  (C3 ^changed C4 ^from-episode 2 ^to-episode 5)
    (C4 ^attribute light ^id R4 ^new on ^old off)
```

#### `epmem --set retrieval on | with-learning` (default with-learning)

In Soar, `epmem --set learning off` stops both storing and retrieving. With `retrieval on`, commands are answered while
learning is off, so that an agent can stop storing and go on using what it has. `epmem` does not list this setting;
`epmem --get retrieval` shows it.

#### `epmem --set append memory` (default off)

In Soar, `init-soar` empties an episodic memory that is not in a file. With `append memory` the episodes are kept, so an agent that is
restarted for each trial can learn from the last step of the trial before. `on` and `off` are as in Soar.

### 4.4 Eligibility traces

Read with the Soar Manual's chapter on reinforcement learning, and `help rl`.

**Soar-Rust has eligibility traces on by default**, with a decay rate of 0.8. In Soar the rate is 0, which is off. An agent with RL
rules therefore learns other values than in Soar, unless you turn them off.

They are also corrected. Soar's traces have two flaws:

1. With `decay-mode exp`, every update that reaches a rule through its trace counts as another use of the rule. The
   learning rate shrinks far too fast: in a chain of 4 steps, the first rule has a count of 36 after 10 tries.
2. With `temporal-extension off`, traces are not cleared when a sequence of RL operators ends, so a later try changes the
   values of the one before.

In the corrected form, one use of an operator is one outcome, and traces end with the sequence. A step that
went worse than expected is passed back only as far as no other operator would have done better there.

| Command | Default | Meaning |
|---|---|---|
| `rl --set eligibility-trace-decay-rate <x>` | 0.8 (0 with a GQ(λ) policy) | 0 turns traces off |
| `rl --set eligibility-trace-mode corrected \| soar` | corrected | `soar` gives Soar's traces, with their flaws |

**When to turn them off.** They help most where reward comes at the end of a long sequence. In 40 puzzles, RL alone reached the
goal in 53% of the tries instead of 33%. They can do harm where outcomes are a matter of chance, or
where the agent learns from a wrong model. A first try can also take
much longer now and then: in 3% of runs, the test agent `water-jug-rl` had not solved its problem after 3,000 decisions. Over 15 tries it needed
about half the decisions that it needs without traces.

### 4.5 Reinforcement learning: other settings

#### `rl --set decay-mode-recency <H>` (default 0; experimental)

With `decay-mode exp`, recent outcomes count for more: the learning rate is (H + 1) / (H + n) instead of 1 / n, where n is the number of
updates. 0 is Soar's behaviour. No clear gain has been found so far, so it may go away.

### 4.6 Multi-attributes for a whole file

`multi-attributes --whole-file on | off` (default on; also `production optimize-attribute --whole-file`)

Soar applies a `multi-attributes` declaration only to the rules loaded after it. Soar-Rust applies the declarations of
a sourced file to all of that file's rules, also those above them. With no value, the command prints the setting.

### 4.7 Statistics for each decision

`stats --track`, `--cycle` and `--cycle-csv` work as in Soar, and also show the number of live Rete tokens, a measure of
matching cost. `stats --graph tokens` sends the count to the Java Debugger's chart view (section 9.4). They cost
nothing while they are off.

### 4.8 Statistics on the matcher, memory and learning

These commands are Soar's. What they print differs in places:

| Command | Prints | Different from Soar |
|---|---|---|
| `stats --rete` (`-r`) | The nodes of the Rete by type, how many there would be without sharing, and the number of live tokens | Soar shows counts of activations in place of the tokens, and they are always 0 in its release |
| `stats --memory` (`-m`) | Bytes in use, and the items used and free in each table of the kernel | The tables are Soar-Rust's own. The texts of rules, semantic memory and episodic memory are not counted |
| `chunk stats`, `chunk --stats`, `stats --learning` | The statistics on chunking | In Soar, `chunk --stats` prints the summary of settings |

### 4.9 Rules in a Rete file

`save rete-network --save <file>` writes all rules to one binary file, and `load rete-network --load <file>` reads it
(`-s` and `-l` for short). The format is Soar's, and each program loads the other's files.

1. **What is in the file:** rules and chunks, with the values of RL rules. Settings, semantic memory and episodic memory are not in it;
   `save agent` writes settings and semantic memory.
2. **Loading replaces all rules** and starts the agent over, as `init-soar` does. Settings and semantic memory stay as they are.
   A file that cannot be read leaves the agent as it was.
3. **Before saving, use `init-soar`** if the agent has run: justifications cannot be saved, and the command is refused while there are any.
4. **More is kept than in Soar:** `:interrupt` flags, the evidence behind RL values (section 6.6), and all digits of floating-point
   numbers (Soar keeps six decimals). Soar skips these additions.
5. **It is only a little faster here than loading the text.** 20,000 generated rules took about 0.43 seconds from a Rete file and 0.48 seconds
   from a `.soar` file. In Soar the gain is larger, because Soar makes its network straight from the file. Soar-Rust builds it again rule by
   rule. Rules with function calls in their actions, templates and a few rare tests are also parsed as text, as in a `.soar` file.
6. A file whose name ends in `.Z` is not compressed.

---

## 5. New commands

### 5.1 `rete`

`rete value-joins on | off` (default on)

Speeds up rules in which a condition introduces a new identifier but its value is already known, such as
`(<r> ^argument1 <o>)` where `<o>` is bound and `<r>` is not. The condition is joined through an index on the value. It can also be
placed earlier in the rule, where a condition with a variable attribute or a declared multi-attribute of 8 or more
would otherwise come first.

When a later condition links `<r>` to something already matched, such as `(<d> ^relation <r>)` with `<d>` bound, the join
gives only the `<r>` that are linked. For each match it starts from the shorter side, the elements that have the value or
the links of `<d>`, so a value that many elements share does not make many partial matches.

1. It applies to rules loaded after the command. In a file, it applies to all the rules loaded with that file.
2. `rete` alone prints the setting.
3. It can change the order of firings within a wave (section 3).

### 5.2 `levels`

`levels fast on | off | check` (default on)

A cheaper way to update identifier levels after links are removed, used while there is only one state. `check` runs it beside Soar's method
and counts disagreements; none has been seen. `levels` alone prints the setting and the counts.

### 5.3 `snapshot`

Keeps copies of the agent during a run, so that you can go back to an earlier decision. The Soar Debugger uses it to step
back (section 9.5).

| Command | Meaning |
|---|---|
| `snapshot --on [--every N] [--keep N]` | Take a snapshot where each run starts and at the end of every Nth decision (default 1). Keep at most N (default 200), thinning out the older ones |
| `snapshot --take` | Take one now |
| `snapshot --list` | List the decisions that have a snapshot |
| `snapshot --restore D` | Return the agent to the end of decision D |
| `snapshot --clear` | Drop the snapshots |
| `snapshot --off` | Stop, and drop the snapshots |

1. A restore copies back the latest snapshot at or before D, and runs on silently to D. The random-number generator is part of the
   snapshot, so the same decisions follow.
2. Input that a client added between two snapshots is not replayed.
3. Snapshots are off by default. They use memory while they are on.

---

## 6. Learning with uncertainty **[EXPERIMENTAL]**

This is a pilot, and off by default. An agent that does not turn it on runs as if it were not there. The design, the experiments and
the limits are in `docs/confidence.md`.

### 6.1 The idea

Ordinary Soar-RL knows the value of an operator, but not how sure it is of that value. With decision confidence on, each RL rule also
keeps evidence: how often it was updated and how much the outcomes varied. Two things follow:

1. **An impasse when RL is unsure.** If the numbers do not settle a decision, the agent gets a substate in which it can think, for example by look-ahead.
   What it finds updates the RL rules, so it thinks less and less as it learns.
2. **No chunks over a coin toss.** A chunk is not learned if it rests on a pick that RL has not settled.

### 6.2 Turning it on

```
rl --set learning on
rl --set decay-mode exp
decide confidence impasse on
chunk allow-uncertain-operators confident
```

`decay-mode exp` matters: with a constant learning rate, a value never becomes certain.

### 6.3 The uncertain impasse

When a decision comes down to numeric preferences, the best operator is compared with each of the others. If it is neither clearly
better nor clearly as good, the agent gets a substate with:

```
(<s> ^impasse uncertain ^attribute operator ^choices multiple ^item <o1> <o2>)
```

The substate ends in one of three ways:

1. **The comparison is settled.** What the agent learned in the substate has made the best operator clearly better than the others, or
   clearly as good. An operator that is at work in the substate is finished first.
2. **Nothing is left to do.** The uncertain substate has no operator left to select and the rules add nothing more, which would be a state
   no-change impasse in Soar. The substate ends at the next decision, and the exploration policy picks. An operator that is selected but
   not finished is still something to do.
3. **The budget runs out.** The budget is how many decisions one uncertain impasse may last, substates included. The default is **500**. It is
   set for the whole agent with `decide confidence budget <n>`, and the count restarts at 0 for each impasse. When it runs out, the
   exploration policy picks, even if an operator is unfinished. With `budget 0`, no uncertain impasse is made.

`decide confidence` prints the budget, and how many impasses ended better, equivalent or undecided (cases 2 and 3).

While this is on, the policy never explores an operator that is clearly worse than the best one, and a
clearly better operator is taken without exploring. There is no uncertain impasse inside another one.

### 6.4 Which chunks are learned with `confident`

| The selection, or the result | What is learned |
|---|---|
| A candidate's value comes from an RL rule, and the best is not clearly better | No chunk |
| The same, but the result is a numeric preference | The chunk, as a new RL rule with its evidence |
| Only `=`, `<a> = <b>`, or numbers from rules that are not RL rules | The chunk, as in Soar: such preferences say that the choice does not matter |
| The result comes from `rand-int` or `rand-float` | No chunk, unless it is a numeric preference |

### 6.5 Settings

`decide confidence` prints the settings and counts. `decide confidence rules` prints the value, standard error and number of updates of each RL
rule.

| `decide confidence ...` | Default | Meaning |
|---|---|---|
| `impasse on \| off` | off | The uncertain impasse |
| `margin <x>` | 0.1 | Differences this small do not matter. Set it to suit the size of your rewards |
| `z <x>` | 2 | Width of the confidence interval, in standard errors to each side |
| `variance <x>` | 1 | Variance assumed before there is evidence |
| `calm <n>` | 30 | This many outcomes in a row without a surprise halve that variance; a surprise brings it back. 0: it stays |
| `budget <n>` | 500 | Decisions that one uncertain impasse may last, those in its substates included (section 6.3). 0: no uncertain impasses |
| `max-error <p>` | 0.001 | Probability of error that a chunk may carry |
| `evidence on \| off` | on | Write the evidence into printed and saved rules |
| `kinds on \| off` | on | Keep real and simulated experience apart |
| `spread on \| off` | on | In look-ahead, take the least tried of equally good operators |
| `forget on \| off \| <count>` | on (4096) | Forget template rules that were never updated, once there are this many; the template makes them again when they are needed |

`save agent` does not save these settings.

### 6.6 Evidence in rules

The evidence follows the value, separated by commas. Here the value is 0.3, from 12 outcomes with a variance of 0.04:

```
(<s> ^operator <o> = 0.30, 12, 0.04)
```

More numbers can follow; `docs/confidence.md` lists them. **Soar 9.6.6 is expected to load such a rule without an error but misread it**: it
takes the extra numbers for operators. Use `decide confidence evidence off` before you save rules for Soar.

The rule libraries that use these mechanisms have a guide of their own: [learning-library.md](learning-library.md).

### 6.7 Limits

1. A wrong model is not noticed: many simulated outcomes can outweigh a few real ones.
2. A world that changes after much experience is not noticed.

---

## 7. Corrections: Soar 9.6.6 defects left out

Soar-Rust copies Soar's behaviour closely, down to the order of firings. In these cases it does not, because Soar's behaviour is a defect.

### 7.1 Corrections that can change what an agent does

1. **Order of conditions.** When the only root of a rule is a state that is also a value, as in `(state <s> ^top-state <s>)`,
   Soar can put a negated condition before the state condition. It is then tested against every state, and the rule can miss
   matches in substates. Here the state comes first. *No switch.*
2. **Memory links in episodes.** Suppose an object linked to `@1` is replaced by one linked to `@2`, under the same attribute, between
   two episodes. Soar goes on recording `@1`. Here each episode has the link of the object that is there. An object that stays, and
   is linked or linked anew, keeps its first link in later episodes, as in Soar. *No switch.*
3. **Chunks over semantic memory that are too general** (section 4.1). *`chunk smem-cue-tests off` gives Soar's.*
4. **Eligibility traces** (section 4.4). *`rl --set eligibility-trace-mode soar` gives Soar's.*
5. **Values that lose their support when a substate ends.** When a value that goes away ends a substate, and that substate also supported another
   value of the same attribute, Soar's source does not look at that attribute again. The other value stays with nothing to support it, and with
   that order a long run hung in Soar-Rust. Here the attribute is decided again. This was found in Soar's source. It shows in one of the task families,
   towers-of-hanoi-mea with `chunk always`: one of its runs takes 109 decisions here and 110 in Soar, and 110 here too with Soar's order put back. *No switch.*

### 7.2 Corrections in commands and tools

1. `visualize`: Soar writes some files that GraphViz cannot draw. Here all of them can be drawn.
2. `load percepts --close` closes the file. In Soar it stays open, and warns in each input phase.
3. `save chunks` to a file that cannot be written is an error. Soar says that it was written.
4. `explain`: Soar crashes on some deep justifications, and when a justification is explained with learning off.
5. `wm watch`: after `init-soar`, Soar prints filters on identifiers with wrong names.
6. `production find --rhs` searches the actions. Soar searches the conditions.
7. `load library` with no arguments does not crash.
8. `load rete-network`: a file that cannot be read leaves the agent as it was. Soar empties the agent first, and can crash.
   After loading, templates know the RL rules they made before. Soar can make some of them a second time.
   So can Soar-Rust with a file that Soar saved, if those rules test the superstate.
9. `chunk --stats` prints the statistics, as `chunk stats` does. Soar prints the summary of settings.

---

## 8. What Soar-Rust does not have, and small differences

### 8.1 Database files

Semantic and episodic memory files, including those made by `smem --backup` and `epmem --backup`, are in Soar-Rust's own format.
**Soar cannot open them, and Soar-Rust cannot open Soar's SQLite files.** To move semantic knowledge, use text: `smem --export`,
or `smem --add` in a `.soar` file. There is no such way for episodes.

Files of `save rete-network` are in Soar's format, and each program loads the other's (section 4.9).

### 8.2 Not available

1. `debug allocate` and `debug internal-symbols`
2. `load library` (extensions in shared libraries) and Tcl mode
3. The libSoar library, and client libraries of its own for Java, C++ and C# (section 9.1 says what to use instead)

### 8.3 Order

These orders follow memory addresses or hash tables in Soar, so Soar-Rust does not copy them:

1. the order and the timetags of elements retrieved from semantic and episodic memory;
2. the lines of `trace --wma`;
3. which object the SVS filters `closest`, `farthest`, `largest` and `smallest` pick when there is an exact tie;
4. lists of rules and results in `explain`, which are in order of creation here.

### 8.4 Small differences

1. Rules that differ only in the order of tests inside a negated condition count as duplicates. In Soar they are different rules.
2. `stats --memory` and `stats --rete` show other numbers than in Soar (section 4.8).
3. A rule whose new identifier appears only as an argument of a function is accepted. Soar refuses it.
4. Some error messages have other words, for example for a missing folder or a malformed action.
5. Soar's warning "WME added and removed in same phase" is not printed.

---

## 9. Connecting to environments and tools

### 9.1 Which way to use

| You have | Use | Section |
|---|---|---|
| A Python environment, or a program that uses pysoarlib | The Python module, in the same process. This is the fastest | 9.2 |
| An environment in Java, C++ or C#, or one that runs elsewhere | `soar-sml`, with Soar's own client library over a socket | 9.3 |
| A Python environment, and you want a debugger attached | `soar-sml`, with Soar's own Python client | 9.3 |
| Only an agent, to be debugged | The Java Debugger or the Soar Debugger | 9.4, 9.5 |
| A Rust program | The `embed` interface of the `soar-core` crate | 9.7 |

### 9.2 Python, in the same process

The module has the names of Soar's Python interface. With the `python` folder on `PYTHONPATH`, either of these works:

```python
import soarlite.sml as sml                  # by its own name
import Python_sml_ClientInterface as sml    # by Soar's name: existing programs run unchanged
```

Take Soar's own `bin` or `lib` folder off `PYTHONPATH`, so that the two are not mixed.

Here is a complete example. The agent asks to move from `x` to `x + 1`, and the environment does it:

```
# counter.soar
sp {propose*move
   (state <s> ^superstate nil ^io.input-link.x <x>)
-->
   (<s> ^operator <o> + =)
   (<o> ^name move ^x <x>)}

sp {apply*move
   (state <s> ^operator <o> ^io.output-link <ol>)
   (<o> ^name move ^x <x>)
-->
   (<ol> ^move <m>)
   (<m> ^to (+ <x> 1))}
```

```python
# counter.py: python counter.py counter.soar
import sys
import soarlite.sml as sml

kernel = sml.Kernel.CreateKernelInCurrentThread(True, 0)
agent = kernel.CreateAgent("soar1")
agent.LoadProductions(sys.argv[1])
if not agent.GetLastCommandLineResult():
    sys.exit("the agent did not load")

x = agent.CreateIntWME(agent.GetInputLink(), "x", 1)

def on_update(event, user_data, kernel, run_flags):
    for i in range(agent.GetNumberCommands()):
        command = agent.GetCommand(i)
        if command.GetCommandName() == "move" and not command.GetParameterValue("status"):
            to = int(command.GetParameterValue("to"))
            print("move to", to)
            command.AddStatusComplete()
            agent.Update(x, to)
            if to == 4:
                agent.StopSelf()

kernel.RegisterForUpdateEvent(sml.smlEVENT_AFTER_ALL_OUTPUT_PHASES, on_update, None)
agent.RunSelf(20)
kernel.Shutdown()
```

It prints `move to 2`, `move to 3` and `move to 4`.

Things to know:

1. **Input** is changed at the agent's next input phase, in the order in which you made the changes.
2. **Check the status of a command**, as the example does. Soar's client can list a command again after you add a status to it.
   This module lists it once. With the check, the same program works with both.
3. **From a callback**, you can change input, read output and stop the agent, with `StopSelf` or the `stop` command. Other commands are
   refused while the agent runs, where Soar allows them.
4. **Threads.** The agent can run in a thread of its own, as pysoarlib does. Other threads can change input, read output and stop it. Their
   other commands wait until the run ends.
5. **Several agents** in one process share one random-number generator, as in Soar.
6. **Also there**: output handlers, `(exec ...)` functions through `AddRhsFunction`, `SendSVSInput` and `SVSQuery`.
7. **Not there**: `CreateRemoteConnection`, XML trace events, production events and `SpawnDebugger`. If you need them, use `soar-sml` (section 9.3).

pysoarlib and THOR-Soar run this way without changes.

### 9.3 Any SML client, over a socket

`soar-sml` is a kernel that waits for clients, as a Soar kernel made with `CreateKernelInNewThread` does:

```sh
soar-sml --port 12121 --agent soar1 --source agent.soar
```

`--agent` and `--source` can be repeated to make several agents. The default port is 12121.

A program that uses Soar 9.6's client library connects with `CreateRemoteConnection` instead of creating a kernel. In Python, with Soar's
own module, the example above changes in three places:

```python
import Python_sml_ClientInterface as sml      # Soar's own module, not Soar-Rust's
kernel = sml.Kernel.CreateRemoteConnection(True, "127.0.0.1", 12121)
agent = kernel.GetAgent("soar1")              # made and loaded by soar-sml
```

1. The Python client, pysoarlib and the Java Debugger have been tested this way. The Java, C++ and C# clients use the same protocol, but have not
   been tried with programs of their own.
2. The client may be on another computer. **`soar-sml` accepts connections on all network interfaces and has no password.** Use it on a
   network you trust, or behind a firewall.
3. `run` runs all the agents in the kernel, as in Soar.

### 9.4 The Soar Java Debugger

You need SoarSuite 9.6.6, with the `SoarRust` folder inside it (section 2).

```
SoarRust/soar-rust-debugger.sh agent.soar        (Linux)
SoarRust\SoarRustDebugger.bat agent.soar         (Windows; or drop a .soar file on it)
```

This starts `soar-sml`, and then the debugger connected to it. Loading files, the command box, run, step and stop, the watch levels and the
views all act on Soar-Rust. On Linux, closing the debugger also stops the kernel. On Windows the kernel has a window of its own, which you close yourself.

To start the two yourself, run Soar's `setup` script once, and then from the `SoarSuite_9.6.6` folder:

```sh
SoarRust/soar-sml --port 12121 --agent soar1 --source agent.soar
java -Djava.library.path=bin -jar bin/SoarJavaDebugger.jar -remote -port 12121 -agent soar1
```

**A chart of matching cost.** The debugger's chart view can show the number of live Rete tokens after each decision:

1. Right-click a window, choose Replace window, and then RHS Bar Chart View.
2. Right-click the chart's bar, choose Properties, and set "Name of RHS function" to `tokens`.
3. Type `stats --graph tokens`, and run. `stats --graph off` stops it.

This needs the chart library in `jfree/`, which the start script adds.

### 9.5 The Soar Debugger

This is the newer debugger, written in Rust: <https://github.com/johnlaird/Soar-Debugger>. Its releases page has installers for Windows, Linux and macOS.

1. **The easy way** (debugger 0.2.0 and later): press Start Soar-Rust. It finds the newest `soar-sml` on your computer, starts it and
   attaches to it. It looks in the folder named by the environment variable `SOAR_RUST_HOME`, on the `PATH`, and in folders with "Soar" in their names under
   your usual folders. You can also choose the folder with its Folder button.
2. **By hand**: start `soar-sml`, and give host `127.0.0.1` and port `12121` under "Attach to a running kernel".

Stepping back works through the `snapshot` command (section 5.3). The Start CSoar button is for Soar's own program; do not point it at `soar-sml`.

### 9.6 SVS

SVS is part of Soar-Rust, and is off until the agent runs `svs --enable`, as in Soar.

1. Send the scene as SGEL, with `SendSVSInput` from a client or with the `svs` command.
2. `SVSQuery` and the `svs` inspection commands work as in Soar.
3. `svs connect_viewer PORT` connects to the SVS viewer.

### 9.7 Rust

`soar_core::embed::Agent` runs an agent inside a Rust program:

```rust
use soar_core::embed::Agent;

let agent = Agent::new();
let (printed, result) = agent.execute("source agent.soar").expect("the command failed");
```

Build `soar-core` with the feature `soar-rust` to get all the memories and learning mechanisms.

---

## 10. Moving an agent between Soar and Soar-Rust

### 10.1 From Soar to Soar-Rust

1. Source the agent as it is.
2. If it uses a memory file, export semantic memory as text in Soar, and load that (section 8.1).
3. If a trace differs from Soar's, try the settings in section 3. If it still differs, look at sections 7 and 8.3.
4. If it learns with RL, expect other values, because eligibility traces are on (section 4.4).

### 10.2 From Soar-Rust to Soar

1. Take out the commands and settings of sections 3 to 6. Soar does not know most of them.
2. Use `decide confidence evidence off` before you save rules (section 6.6).
3. Chunks that test a link, as in `{ <o> @ 12 }`, are valid in Soar. They only match if semantic memory has the same numbers.
4. Rules that use `^require` or `^changes` on an episodic memory command do not work in Soar.
5. Soar loads a Rete file that Soar-Rust saved (section 4.9), but not the settings, which are not in it.

### 10.3 Reporting a problem

Send the agent, the commands that show the problem, and the output of `version`. If the same agent behaves otherwise in Soar 9.6.6, say so, and say
whether it still differs with the settings in section 3.

---

## Appendix A. Settings and environment variables

An environment variable sets the value that an agent starts with. A command in the agent still overrides it.

| Environment variable | The same as | Section |
|---|---|---|
| `KSMEMCUE=0` | `chunk smem-cue-tests off` | 4.1 |
| `KLTMLINKS=0` | `chunk add-ltm-links off` | 4.1 |
| `KJMERGE=0` | `chunk merge-justifications off` | 4.1 |
| `KHELP=0` | no command: `help` and `chunk ?` print what Soar's do | 1.2 |
| `KETRACE=0` | trace decay rate 0 and `eligibility-trace-mode soar` | 4.4 |
| `KMAFIRST=0` | `multi-attributes --whole-file off` | 4.6 |
| `SOAR_RETE_VALUE_ORDER=0` | `rete value-joins off` | 5.1 |
| `SOAR_RETE_VALUE_HASH=0` | the same, and the index is not kept either | 5.1 |
| `SOAR_FAST_LEVELS=0` | `levels fast off` | 5.2 |
| `MIMALLOC_PURGE_DELAY=0` | (no command) Returns freed memory to the system at once: 1 to 4 MB less, 10 to 15% slower | |

To run with Soar 9.6.6's behaviour without changing the agent, on Linux:

```sh
KSMEMCUE=0 KLTMLINKS=0 KJMERGE=0 KETRACE=0 KMAFIRST=0 SOAR_RETE_VALUE_ORDER=0 SOAR_FAST_LEVELS=0 soar-rust -s agent.soar
```

Settings that are off, or as in Soar, until you ask for them:

| Setting | Section |
|---|---|
| `chunk allow-opaque confident` | 4.1 |
| `chunk allow-uncertain-operators off \| confident` | 4.1, 6 |
| `epmem --set retrieval on` | 4.3 |
| `epmem --set append memory` | 4.3 |
| `rl --set decay-mode-recency <H>` | 4.5 |
| `snapshot --on` | 5.3 |
| `decide confidence impasse on` | 6 |

## Appendix B. How closely Soar-Rust follows Soar 9.6.6

These comparisons turn the settings of section 3 that change results or order back to Soar's behaviour, so that both programs should do the same.
They were run on 1 January 2027 with version 0.1.0 and Soar 9.6.6 built from its source, except where the table gives another date.

| Comparison | The same as Soar 9.6.6 |
|---|---|
| Test programs for the core and semantic memory | 3,193 of 3,194 |
| Episodic memory and working-memory activation | 1,418 of 1,419 |
| Reinforcement learning | 151 of 151 |
| Chunking | 151 of 152 |
| SVS | 131 of 131 |
| XML trace of the core programs | 3,194 of 3,194 |
| What commands print | 862 of 864 |
| `explain` after chunking | 120 of 134; Soar crashes in 11 of the others |
| Task families, learning off | 128 of 128 |
| Task families, chunking on | 125 of 126 |
| Agents made from PDDL planning problems (31 December) | 57 of 57 |
| THOR-Soar tasks, result and number of decisions (30 December) | 66 of 66 |

The differences are known:

1. **Core:** one program depends on the order in which semantic memory returns attributes (section 8.3). Run by itself, it is the same.
2. **Working-memory activation:** one program prints lines of `trace --wma` in another order (section 8.3).
3. **Chunking:** one program differs only in how an error line is indented, and only when it runs after other programs in the same Soar process.
4. **Commands:** `smem` prints its memory usage, which is not the same number in the two programs.
5. **`explain`:** three programs print a few lines differently. In the 11 where Soar crashes, the two print the same until then.
6. **Task families:** towers-of-hanoi-mea takes one decision less, because of a correction (section 7.1, item 5).

**Speed.** On the task families, kernel time was 0.78 times Soar's with learning off and 0.81 times with chunking (geometric means).

**Memory.** While running, and at the peak of loading large sets of rules, about the same as Soar's.
