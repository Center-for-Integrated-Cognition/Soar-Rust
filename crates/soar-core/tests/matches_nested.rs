//! `matches` on a rule with a negated conjunction inside another one, which used to end the program.

use soar_core::embed::Agent;

#[test]
fn matches_shows_nested_negated_conjunctions() {
    let a = Agent::new();
    a.execute(
        "sp {b (state <s> ^superstate nil ^io <w>) \
         -{(<w> ^input-link <o>) -{(<w> ^b <q>) (<q> ^x <v>)} -(<o> ^c 2)} --> (<s> ^found 1)}",
    )
    .unwrap();
    a.execute("run 1").unwrap();
    let (p, r) = a.execute("matches b").unwrap();
    let t = format!("{p}{r}");
    assert!(t.contains("0 complete matches"), "{t}");
    let at = |x: &str| t.find(x).unwrap_or_else(|| panic!("{x} not in {t}"));
    assert!(at("^input-link <o>") < at("^b <q>") && at("^b <q>") < at("^x <v>"), "{t}");
}
