//! In an imagined walk the least tried of equally good operators is taken, so that walks do not repeat themselves by
//! chance (`decide confidence spread`; docs/confidence.md).
#![cfg(feature = "rl")]

use soar_core::embed::Agent;

/// How often each of six operators, which lead to nothing, was taken in one long imagined walk: the most and the least.
fn most_and_least(spread: &str) -> (usize, usize) {
    let a = Agent::new();
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../library");
    for c in ["trace 0", "decide srand 1", "rl --set learning on", "rl --set learning-policy q-learning", "rl --set decay-mode exp",
              "decide indifferent-selection --epsilon-greedy", "decide confidence impasse on"] {
        a.execute(c).unwrap();
    }
    a.execute(&format!("decide confidence spread {spread}")).unwrap();
    a.execute(&format!("source {dir}/lookahead.soar")).unwrap();
    let ops = (1..=6).map(|i| format!("^operator <o{i}> +")).collect::<Vec<_>>().join(" ");
    let names = (1..=6).map(|i| format!("(<o{i}> ^name go ^way w{i} ^from <x>)")).collect::<Vec<_>>().join(" ");
    for r in [
        "sp {w*init (state <s> ^superstate nil) --> (<s> ^name w ^at a)}".to_string(),
        format!("sp {{w*go (state <s> ^name w ^at <x>) --> (<s> {ops}) {names}}}"),
        "sp {w*rl :template (state <s> ^name w ^operator <o> +) (<o> ^name go ^way <w>) --> (<s> ^operator <o> = 0.0)}".into(),
        "sp {w*a (state <s> ^operator.name go ^at a) --> (<s> ^at a - ^at b)}".into(),
        "sp {w*b (state <s> ^operator.name go ^at b) --> (<s> ^at b - ^at a)}".into(),
        "sp {w*count (state <s> ^imagined yes ^operator <o>) (<o> ^name go ^way <w>) --> (write | took-| <w> | |)}".into(),
    ] {
        a.execute(&r).unwrap();
    }
    a.take_prints();
    a.execute("run 400").unwrap();
    let t = a.take_prints().concat();
    let n: Vec<usize> = (1..=6).map(|i| t.matches(&format!("took-W{i} ")).count()).collect();
    assert!(n.iter().sum::<usize>() > 300, "{n:?}");
    (*n.iter().max().unwrap(), *n.iter().min().unwrap())
}

#[test]
fn a_walk_spreads_over_equal_operators() {
    let (most, least) = most_and_least("on");
    assert!(most - least <= 4, "{most} {least}");
    let (most, least) = most_and_least("off");
    assert!(most - least > 4, "{most} {least}");
}
