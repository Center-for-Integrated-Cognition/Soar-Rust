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

/// Commands before the first rules (THOR-Soar sends `smem --set database memory`) do not change
/// the order of the rules' conditions, and so of their firings: the constants Soar makes at
/// startup come first either way.
#[test]
fn commands_before_source_keep_firing_order() {
    let f = std::env::temp_dir().join(format!("srcorder{}.soar", std::process::id()));
    std::fs::write(
        &f,
        "sp {A (state <s> ^superstate nil ^flags <f>) --> (<f> ^agent-version |2|)}
sp {F (state <s> ^superstate nil) --> (<s> ^flags <f>)}
sp {P (state <s> ^superstate nil ^flags.agent-version <v>) --> (write p)}
sp {O (state <s> ^superstate nil ^flags.agent-version <v> ^io.output-link <ol>) --> (<ol> ^agent-version <v>)}
",
    )
    .unwrap();
    let run = |before: &str| {
        let a = Agent::new();
        out(&a, before);
        out(&a, &format!("source {}", f.display()));
        out(&a, "trace 5");
        out(&a, "run 1")
    };
    let plain = run("srand 1");
    assert!(plain.contains("agent-version"));
    for c in ["smem --set database memory", "waitsnc --off", "soar max-elaborations 100"] {
        assert_eq!(run(c), plain, "after {}", c);
    }
}
