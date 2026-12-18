//! A source after earlier sources or typed commands keeps what they made (THOR-Soar bug 2,
//! Soar-Rust 0.0.4: a rule-less first file left the next source as a "first load").
use soar_core::embed::Agent;

fn out(a: &Agent, l: &str) -> String {
    let (o, r) = a.execute(l).unwrap();
    o + &r
}

fn files() -> (std::path::PathBuf, std::path::PathBuf) {
    let d = std::env::temp_dir().join(format!("srckeep{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let s = d.join("smem1.soar");
    std::fs::write(&s, "smem --set learning on\nsmem --add {\n   (@1 ^name first)\n}\n").unwrap();
    let r = d.join("rule1.soar");
    std::fs::write(&r, "sp {rule*one (state <s> ^superstate nil) --> (<s> ^one true)}\n").unwrap();
    (s, r)
}

fn nodes(a: &Agent) -> String {
    out(a, "smem --stats").lines().find(|l| l.starts_with("Nodes:")).unwrap().split_whitespace().last().unwrap().to_string()
}

#[test]
fn second_source_keeps_smem() {
    let (s, r) = files();
    let a = Agent::new();
    out(&a, &format!("source {}", s.display()));
    assert_eq!(nodes(&a), "1");
    out(&a, &format!("source {}", r.display()));
    assert_eq!(nodes(&a), "1");
    assert!(out(&a, "smem --get learning").contains("on"));
}

#[test]
fn source_keeps_typed_state() {
    let (_, r) = files();
    let a = Agent::new();
    out(&a, "smem --add {(@1 ^name first)}");
    out(&a, "max-elaborations 50");
    out(&a, "max-goal-depth 20");
    out(&a, "waitsnc --on");
    out(&a, &format!("source {}", r.display()));
    assert_eq!(nodes(&a), "1");
    assert!(out(&a, "max-elaborations").contains("50"));
    assert!(out(&a, "max-goal-depth").contains("20"));
    assert!(out(&a, "waitsnc").contains("on"));
}
