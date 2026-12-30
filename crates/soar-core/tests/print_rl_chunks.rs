//! `print --rl` lists learned rules with a numeric-indifferent preference too, as Soar 9.6.6 does.
#![cfg(all(feature = "rl", feature = "chunking"))]

use soar_core::embed::Agent;

const RULES: &str = r#"
sp {propose (state <s> ^superstate nil) --> (<s> ^operator <a> + <b> +) (<a> ^name a) (<b> ^name b)}
sp {value (state <s> ^impasse tie ^superstate <ss>) (<ss> ^operator <o> +) (<o> ^name <n>) --> (<ss> ^operator <o> = 0.5)}
"#;

#[test]
fn chunks_are_listed() {
    let a = Agent::new();
    let f = std::env::temp_dir().join(format!("print_rl_chunks_{}.soar", std::process::id()));
    std::fs::write(&f, RULES).unwrap();
    for c in ["trace 0", "chunk always", &format!("source {}", f.display()), "run 3"] {
        a.execute(c).unwrap();
    }
    std::fs::remove_file(&f).unwrap();
    let (p, r) = a.execute("print --rl").unwrap();
    let t = format!("{p}{r}");
    assert!(t.lines().any(|l| l.starts_with("chunk*value*") && l.ends_with("0.500000")), "{t:?}");
}
