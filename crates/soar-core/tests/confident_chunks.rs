//! `chunk allow-uncertain-operators confident`: what is chunked over a random pick depends on
//! the result (docs/confidence.md).
#![cfg(all(feature = "rl", feature = "chunking"))]

use soar_core::embed::Agent;

/// The rules learned after `n` decisions of an agent in tools/confidence/agents.
fn learned(file: &str, setup: &[&str], n: u32) -> Vec<String> {
    let a = Agent::new();
    let path = format!("{}/../../tools/confidence/agents/{}", env!("CARGO_MANIFEST_DIR"), file);
    for c in ["trace 0", "chunk always", "decide srand 1", &format!("source {}", path)].iter().chain(setup) {
        a.execute(c).unwrap();
    }
    a.execute(&format!("run {}", n)).unwrap();
    let (p, r) = a.execute("print --chunks -f").unwrap();
    format!("{p}{r}").split("sp {").skip(1).map(|s| s.to_string()).collect()
}

const CONFIDENT: &str = "chunk allow-uncertain-operators confident";

fn actions(rules: &[String]) -> Vec<&str> {
    rules.iter().map(|r| r.split("-->").nth(1).unwrap()).collect()
}

#[test]
fn an_operator_application_keeps_only_what_the_pick_does_not_change() {
    let on = learned("sum.soar", &[], 2000);
    assert!(actions(&on).iter().any(|a| a.contains("^hand")));
    let c = learned("sum.soar", &[CONFIDENT], 2000);
    assert!(actions(&c).iter().any(|a| a.contains("^total")));
    assert!(!actions(&c).iter().any(|a| a.contains("^hand")));
}

#[test]
fn equal_picks_become_indifferent() {
    let c = learned("doors.soar", &[CONFIDENT], 100);
    assert_eq!(c.len(), 1);
    assert!(actions(&c)[0].contains('>') && actions(&c)[0].contains("="), "{}", c[0]);
}

#[test]
fn a_numeric_result_updates_its_chunk() {
    let rl = ["rl --set learning on", "rl --set decay-mode exp", "rl --set temporal-extension off", "rl --set discount-rate 0", "decide confidence impasse on", CONFIDENT];
    let c = learned("imagine.soar", &rl, 2000);
    // (one rule for each different pay, near the pay itself)
    assert_eq!(c.len(), 5);
    let v = |pay: &str| -> f64 {
        let r = c.iter().find(|r| r.contains(&format!(" {})", pay))).unwrap();
        r.rsplit('=').next().unwrap().split(')').next().unwrap().trim().parse().unwrap()
    };
    assert!((v("65") - 0.65).abs() < 0.1 && (v("70") - 0.7).abs() < 0.1);
}
