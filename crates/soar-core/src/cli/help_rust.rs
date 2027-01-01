//! What Soar-Rust adds to Soar 9.6.6's help pages (help_text.rs is generated and holds those): pages for its own
//! commands, a section at the end of the pages of commands that have more or other settings here, and the parts of the `chunk`
//! page that say something else than `chunk` does. KHELP=0 leaves all of it out, for comparisons with Soar.
//! docs/manual/soar-rust-manual.md says more; keep the two in step.

use super::help_text::DOCS;

/// Pages for commands that Soar does not have.
const PAGES: &[(&str, &str)] = &[
    ("levels", LEVELS),
    ("rete", RETE),
    ("snapshot", SNAPSHOT),
];

const LEVELS: &str = "Chooses how the levels of identifiers are updated (Soar-Rust only).

Synopsis

  levels
  levels fast [on | off | check]

Description

A cheaper way to update identifier levels after links are removed, used while
there is only one state. It does not change what an agent does.

  on       the cheaper way (default)
  off      Soar's way
  check    do both, and count disagreements (Soar's result is used)

With no arguments, the command prints the setting and the counts.
";

const RETE: &str = "Chooses how rules are joined in the matcher (Soar-Rust only).

Synopsis

  rete
  rete value-joins [on | off]

Description

Speeds up rules in which a condition introduces a new identifier but its value
is already known, such as (<r> ^argument1 <o>) where <o> is bound and <r> is
not. The condition is joined through an index on the value, and can be placed
earlier in the rule. When a later condition links <r> to something already
matched, such as (<d> ^relation <r>), only the linked <r> are joined, so a value
that many elements share costs no more than the links do. The default is on.

It applies to rules loaded after the command. In a file, it applies to all the
rules loaded with that file. The matches are the same, but rules that fire in
the same wave can fire in another order.

With no arguments, the command prints the setting.
";

const SNAPSHOT: &str = "Keeps copies of the agent during a run, to go back to an earlier decision
(Soar-Rust only).

Synopsis

  snapshot --on [--every N] [--keep N]
  snapshot --take
  snapshot --list
  snapshot --restore D
  snapshot --clear
  snapshot --off

Options

  --on         Take a snapshot where each run starts and at the end of every
               Nth decision (--every, default 1). Keep at most --keep of them
               (default 200), thinning out the older ones
  --take       Take one now
  --list       List the decisions that have a snapshot
  --restore D  Return the agent to the end of decision D
  --clear      Drop the snapshots
  --off        Stop, and drop the snapshots

Description

Snapshots are off by default, and use memory while they are on. A restore
copies back the latest snapshot at or before decision D, and runs on silently
to D. The random-number generator is part of a snapshot, so the same decisions
follow. Input that a client added between two snapshots is not replayed.
";

/// The parts of Soar's `chunk` page that are not so here (settings that it calls disabled, does not list, or gives
/// another default).
const CHUNK: &[(&str, &str)] = &[
    (
        "  add-ltm-links                          [ on | OFF ]   Recreate LTM links in results\n",
        "  automatically-create-singletons        [ ON | off ]   Singletons for string attributes\n",
    ),
    (
        "  add-osk                                [ on | OFF ]   Incorporate operator selection rules
  merge                                  [ ON | off ]   Merge redundant conditions
  lhs-repair                             [ ON | off ]   Add conds for unconnected LHS IDs
  rhs-repair                             [ ON | off ]   Add conds for unconnected RHS IDs
  user-singletons                        [ ON | off ]   Unify with domain singletons
",
        "  add-ltm-links                          [ ON | off ]   Recreate LTM links in results
  add-osk                                [ ON | off ]   Incorporate operator selection rules
  merge-justifications                   [ ON | off ]   Drop repeated conditions
  smem-cue-tests                         [ ON | off ]   Test which memory a cue names
",
    ),
    (
        "  allow-opaque*                          [ ON | off ]   ...used knowledge from a LTM recall
  allow-missing-osk*                     [ ON | off ]   ...tested operators selected through OSK
  allow-uncertain-operators*             [ ON | off ]   ...tested operators selected probabilistically
  * disabled
",
        "  allow-opaque               [ ON | off | confident ]   ...used knowledge from a LTM recall
  allow-uncertain-operators  [ ON | off | confident ]   ...tested operators selected at random
",
    ),
    (
        "The following commands are not yet enabled. Soar will currently allow all of
these situations.

allow-missing-osk

Used operator selection rules to choose operator

allow-opaque

Used knowledge from opaque knowledge retrieval

allow-uncertain-operators

Used operators selected probabilistically

allow-conflated-reasoning

Tests a WME that has multiple reasons it exists
",
        "
chunk allow-opaque

Whether chunks may rest on a recall from semantic or episodic memory. With
confident (Soar-Rust only), they may only rest on a recall that is certain:
a retrieve, a semantic query that only one memory matches, or an episodic query
that an episode matches exactly. The default is on.

chunk allow-uncertain-operators

Whether chunks may rest on an operator that was picked at random (Soar-Rust
only). The default is on, which is what Soar does.

  on          every such chunk is learned
  off         no chunk is learned over a random selection
  confident   no chunk is learned over a selection that reinforcement learning
              has not settled; see 'help decide', under confidence
",
    ),
    (
        "specific and possibly correct chunks. This feature is still experimental, so
the default is to not include operator selection knowledge.
The following commands are not yet enabled. Soar will always use the EBC
mechanisms listed below.
",
        "specific and possibly correct chunks. The default is on.

chunk add-ltm-links

A chunk's actions link the identifiers they create to the memories they stood
for. The default is on in Soar-Rust, and off in Soar.

chunk merge-justifications

Drops repeated conditions from justifications (Soar-Rust only). It does not
change what an agent does. The default is on.

chunk smem-cue-tests

A chunk over a semantic memory retrieval also tests which memory the cue named,
and the contents of a math query (Soar-Rust only). Without it, as in Soar, such
chunks can be too general. The default is on.

The following mechanisms are always used, and have no setting.
",
    ),
];

/// Sections at the end of Soar's pages. The feature that the command needs, the page, the text.
const NOTES: &[(bool, &str, &str)] = &[
    (cfg!(feature = "rl"), "decide", "decide confidence

With decision confidence, each RL rule also keeps how often it was updated and
how much its outcomes varied. Where that does not settle a decision, the agent
gets a substate with ^impasse uncertain in which it can think. This is
experimental, and off by default.

  decide confidence                    Print the settings and counts
  decide confidence rules              Print the value, error and number of
                                       updates of each RL rule
  decide confidence <setting> <value>  Change a setting

  Setting              Default   Meaning
  impasse   on | off   off       The uncertain impasse
  margin    <x>        0.1       Differences this small do not matter
  z         <x>        2         Width of the confidence interval, in standard
                                 errors to each side
  variance  <x>        1         Variance assumed before there is evidence
  calm      <n>        30        This many outcomes in a row without a surprise
                                 halve that variance (0: it stays)
  budget    <n>        500       Decisions that one uncertain impasse may last;
                                 then the exploration policy picks (0: no
                                 uncertain impasses)
  max-error <p>        0.001     Probability of error that a chunk may carry
  evidence  on | off   on        Write the evidence into printed and saved rules
  kinds     on | off   on        Keep real and simulated experience apart
  spread    on | off   on        In look-ahead, take the least tried of equally
                                 good operators
  forget    on | off | <count>   Forget template rules that were never updated,
                       4096      once there are this many

The impasse ends when the comparison is settled, when no operator is left to
select in the substate, or when the budget is used up. It needs 'rl --set
decay-mode exp': with a constant learning rate no value becomes certain.
"),
    (cfg!(feature = "epmem"), "epmem", "Settings

  epmem --set append memory           Keep the episodes of a memory that is not
                                      in a file over init-soar
  epmem --set retrieval on            Answer commands while learning is off
                                      (default: with-learning, as in Soar)

Additions to the command structure

  ^require <n>              With ^query: only episodes that match everything
                            under <n>, an identifier inside the cue
  ^changes only | update    With ^next or ^previous: report what changed since
                            the episode retrieved before, without the new
                            episode, or also changing the retrieved one in place
  ^changes-root <id>        Report only what can be reached from <id>
  ^changes-exclude <attr>   Leave this attribute out
  ^until <cue>              Step on to the first episode that matches this cue
  ^max-steps <n>            With ^until: at most this many episodes (100)

Database files are in Soar-Rust's own format, not SQLite. Soar cannot open them,
and Soar-Rust cannot open Soar's.
"),
    (cfg!(feature = "rl"), "rl", "Eligibility traces are on by default, and corrected.

  eligibility-trace-decay-rate    0.8 by default (0 with a gq-lambda policy).
                                  0 turns traces off, as in Soar
  eligibility-trace-mode          corrected (default) or soar: with corrected,
                                  one use of an operator counts as one outcome,
                                  traces end with the sequence of operators, and
                                  a loss is passed back only as far as no other
                                  operator would have done better
  decay-mode-recency <H>          With decay-mode exp, recent outcomes count for
                                  more (experimental; default 0, as in Soar)

See 'help decide' for decision confidence.
"),
    (true, "production", "production optimize-attribute --whole-file [on | off]

With on (default), the declarations in a sourced file apply to all of that
file's rules, also those above them. In Soar they apply only to the rules
loaded after them. With no value, the command prints the setting.

production find --rhs searches the actions; in Soar it searches the conditions.
"),
    (true, "smem", "Database files, including those made by --backup, are in Soar-Rust's own
format, not SQLite. Soar cannot open them, and Soar-Rust cannot open Soar's.
Use --export and --add to move knowledge.
"),
    (true, "stats", "--track, --cycle and --cycle-csv also show the number of live Rete tokens, a
measure of matching cost. 'stats --graph tokens' sends it to the Java Debugger's
chart view.

  --rete, -r       The nodes of the Rete, and the number of live tokens in place
                   of Soar's counts of activations
  --memory, -m     Bytes in use, and the tables of Soar-Rust's kernel; the texts
                   of rules, and semantic and episodic memory, are not counted
  --learning, -l   The same as 'chunk stats'
"),
    (true, "save", "save rete-network writes Soar's file format, and Soar 9.6.6 can load the file.
It holds rules only, without settings or semantic memory. Use init-soar first if
the agent has run, as justifications cannot be saved. The file also keeps
:interrupt flags, the evidence behind RL values, and all digits of numbers.
A file whose name ends in .Z is not compressed.
"),
    (true, "debug", "debug allocate and debug internal-symbols are not available. 'stats --memory'
lists the tables of Soar-Rust's kernel.
"),
    (true, "load", "load rete-network reads the files of Soar 9.6.6 too. It replaces all rules and
starts the agent over; settings and semantic memory stay. A file that cannot be
read leaves the agent as it was. It is only a little faster than loading the
same rules as text. A file whose name ends in .Z is not uncompressed.

load library is not available: Soar-Rust does not load extensions in shared
libraries.
"),
];

/// Whether the help pages say what is so in Soar-Rust (KHELP=0: Soar 9.6.6's pages as they are).
pub fn on() -> bool {
    cfg!(feature = "chunking") && std::env::var("KHELP").map_or(true, |v| v != "0")
}

/// The pages that `help` lists, by name.
pub fn names() -> Vec<&'static str> {
    let mut v: Vec<&'static str> = DOCS.iter().map(|d| d.0).collect();
    if on() {
        for (p, _) in PAGES {
            let at = v.iter().position(|n| n > p).unwrap_or(v.len());
            v.insert(at, p);
        }
    }
    v
}

/// The names of the commands that only Soar-Rust has, where they have pages.
pub fn own() -> Vec<&'static str> {
    if on() { PAGES.iter().map(|p| p.0).collect() } else { vec![] }
}

/// A help page.
pub fn page(name: &str) -> Option<String> {
    if on() {
        if let Some((_, t)) = PAGES.iter().find(|p| p.0 == name) {
            return Some(t.to_string());
        }
    }
    let mut t = DOCS.iter().find(|d| d.0 == name)?.1.to_string();
    if on() {
        if name == "chunk" {
            for (old, new) in CHUNK {
                t = t.replacen(old, new, 1);
            }
        }
        if let Some((_, _, n)) = NOTES.iter().find(|n| n.0 && n.1 == name) {
            t.push_str("\nIn Soar-Rust\n\n");
            t.push_str(n);
        }
    }
    Some(t)
}

#[cfg(all(test, feature = "chunking"))]
mod tests {
    use super::*;

    /// (what is replaced in the generated text has to be there)
    #[test]
    fn chunk_page_is_the_one_replaced() {
        let t = DOCS.iter().find(|d| d.0 == "chunk").unwrap().1;
        for (old, _) in CHUNK {
            assert_eq!(t.matches(old).count(), 1, "{old}");
        }
        for (_, n, _) in NOTES {
            assert!(DOCS.iter().any(|d| d.0 == *n), "{n}");
        }
    }

    /// (a line longer than the terminal is folded in the middle of a table)
    #[test]
    fn lines_fit() {
        for t in PAGES.iter().map(|p| p.1).chain(NOTES.iter().map(|n| n.2)) {
            for l in t.lines() {
                assert!(l.chars().count() <= 80, "{l}");
            }
        }
    }
}
