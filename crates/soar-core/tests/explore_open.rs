//! With `decide confidence impasse on` the exploration policy picks among the operators that are
//! not known to be worse.
#![cfg(feature = "rl")]
use soar_core::embed::Agent;

/// How often each of three operators was picked: two equally good, and one that is worse. The
/// policy always explores.
fn picks(impasse: &str) -> [usize; 3] {
    let a = Agent::new();
    for c in [
        "decide srand 1",
        "rl --set learning on",
        "rl --set decay-mode exp",
        "decide indifferent-selection --epsilon-greedy",
        "decide indifferent-selection --epsilon 1",
        &format!("decide confidence impasse {impasse}"),
        "sp {t*o (state <s> ^superstate nil ^type state) --> (<s> ^operator <a> + ^operator <b> + ^operator <c> +) (<a> ^name a) (<b> ^name b) (<c> ^name c)}",
        "sp {rl*a (state <s> ^operator <o> +) (<o> ^name a) --> (<s> ^operator <o> = 1.0, 100000, 0.0)}",
        "sp {rl*b (state <s> ^operator <o> +) (<o> ^name b) --> (<s> ^operator <o> = 1.0, 100000, 0.0)}",
        "sp {rl*c (state <s> ^operator <o> +) (<o> ^name c) --> (<s> ^operator <o> = 0.0, 100000, 0.0)}",
    ] {
        a.execute(c).unwrap();
    }
    let mut n = [0; 3];
    for _ in 0..60 {
        a.execute("run 1").unwrap();
        let (p, r) = a.execute("print --stack").unwrap();
        let t = format!("{p}{r}");
        for (i, x) in ["(a)", "(b)", "(c)"].iter().enumerate() {
            n[i] += t.contains(x) as usize;
        }
        a.execute("init-soar").unwrap();
    }
    n
}

#[test]
fn what_is_known_to_be_worse_is_not_explored() {
    let on = picks("on");
    assert!(on[0] > 10 && on[1] > 10 && on[2] == 0, "{on:?}");
    let off = picks("off");
    assert!(off[2] > 5, "{off:?}");
}
