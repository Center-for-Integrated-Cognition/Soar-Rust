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
    // (each hand has an operator of its own)
    let hands: Vec<_> = c.iter().filter(|r| r.contains("^hand left") || r.contains("^hand right")).collect();
    assert_eq!(hands.len(), 2);
    assert!(hands.iter().all(|r| r.contains("^choice ")));
}

#[test]
fn a_result_by_chance_is_not_learned() {
    let c = learned("chance.soar", &[CONFIDENT], 3000);
    assert!(!actions(&c).iter().any(|a| a.contains("^hand")));
}

#[test]
fn evidence_after_the_value_is_read_and_printed() {
    let a = Agent::new();
    let sp = |v: &str| format!("sp {{r (state <s> ^superstate nil ^operator <o> +) --> (<s> ^operator <o> = {})}}", v);
    let print = |a: &Agent| {
        let (p, r) = a.execute("print r").unwrap();
        format!("{p}{r}")
    };
    a.execute(&sp("0.30, 12, 0.04")).unwrap();
    let t = print(&a);
    assert!(t.contains("= 0.300000, 12, 0.04)") && t.contains("# value, count, variance"), "{}", t);
    let b = Agent::new();
    let f = std::env::temp_dir().join(format!("evidence-{}.soar", std::process::id()));
    std::fs::write(&f, &t).unwrap();
    b.execute(&format!("source {}", f.display())).unwrap();
    std::fs::remove_file(&f).unwrap();
    assert_eq!(print(&b), t);
    b.execute("decide confidence evidence off").unwrap();
    assert!(print(&b).contains("= 0.300000)"));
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
        r.rsplit('=').next().unwrap().split([',', ')']).next().unwrap().trim().parse().unwrap()
    };
    assert!((v("65") - 0.65).abs() < 0.1 && (v("70") - 0.7).abs() < 0.1);
}
