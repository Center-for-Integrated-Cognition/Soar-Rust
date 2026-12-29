//! What only rules put into semantic memory is seen by `smem` and `smem --clear`, as in Soar 9.6.6.
#![cfg(feature = "soar-rust")]
use soar_core::embed::Agent;

fn out(a: &Agent, l: &str) -> String {
    let (o, r) = a.execute(l).unwrap();
    o + &r
}

#[test]
fn stored_by_a_rule() {
    let a = Agent::new();
    out(&a, "smem --set learning on");
    out(&a, "sp {store (state <s> ^superstate nil ^smem.command <c>) --> (<c> ^store <x>) (<x> ^a b)}");
    out(&a, "run 3");
    let nodes = |a: &Agent| out(a, "smem").lines().find(|l| l.starts_with("Nodes")).unwrap().split_whitespace().last().unwrap().to_string();
    assert_eq!(nodes(&a), "1");
    assert!(out(&a, "smem --clear").contains("cleared"));
    assert_eq!(nodes(&a), "0");
}
