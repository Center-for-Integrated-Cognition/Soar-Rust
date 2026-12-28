//! An imagined walk that comes to no end is given up at its limit, also when the task's rules make each move at once
//! (library/recall.soar; docs/confidence.md).
#![cfg(all(feature = "rl", feature = "chunking", feature = "epmem"))]

use soar_core::embed::Agent;

const RULES: [&str; 6] = [
    "sp {w*init (state <s> ^superstate nil) --> (<s> ^name w ^at a)}",
    "sp {w*go (state <s> ^name w ^at <a>) --> (<s> ^operator <o1> + ^operator <o2> +) (<o1> ^name go ^way left ^from <a>) (<o2> ^name go ^way right ^from <a>)}",
    "sp {w*rl :template (state <s> ^name w ^operator <o> +) (<o> ^name go ^way <w> ^from <a>) --> (<s> ^operator <o> = 0.0)}",
    "sp {w*a (state <s> ^operator.name go ^at a) --> (<s> ^at a - ^at b)}",
    "sp {w*b (state <s> ^operator.name go ^at b) --> (<s> ^at b - ^at a)}",
    "sp {w*count (state <s> ^operator.name simulate) --> (write (crlf) |walk|)}",
];

#[test]
fn an_endless_walk_is_given_up() {
    let a = Agent::new();
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../library");
    for c in ["trace 0", "rl --set learning on", "rl --set learning-policy q-learning", "rl --set decay-mode exp", "decide indifferent-selection --epsilon-greedy", "decide confidence impasse on"] {
        a.execute(c).unwrap();
    }
    for f in ["lookahead", "rewards", "recall"] {
        a.execute(&format!("source {dir}/{f}.soar")).unwrap();
    }
    for r in RULES {
        a.execute(r).unwrap();
    }
    a.take_prints();
    a.execute("run 400").unwrap();
    // (recall.soar: 5 moves, and 2 decisions to begin; without the limit it is one walk of 400)
    let n: usize = a.take_prints().iter().map(|t| t.matches("walk").count()).sum();
    assert!(n > 20, "{n} walks");
}
