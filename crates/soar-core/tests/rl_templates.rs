//! A template's match makes its rule once; a rule that was excised is made again.
#![cfg(feature = "rl")]

use soar_core::embed::Agent;

const RULES: &str = r#"
sp {propose*a (state <s> ^superstate nil -^wait) --> (<s> ^operator <o> +) (<o> ^name a)}
sp {propose*b (state <s> ^superstate nil -^wait) --> (<s> ^operator <o> +) (<o> ^name b)}
sp {apply (state <s> ^operator.name) --> (<s> ^wait t)}
sp {resume (state <s> ^wait t) --> (<s> ^wait t -)}
sp {value :template (state <s> ^operator <o> +) (<o> ^name <n>) --> (<s> ^operator <o> = 0)}
"#;

fn made(a: &Agent) -> Vec<String> {
    let (p, r) = a.execute("print --rl").unwrap();
    format!("{p}{r}").lines().filter(|l| l.starts_with("rl*value*")).map(|l| l.split_whitespace().next().unwrap().to_string()).collect()
}

#[test]
fn a_match_met_again_makes_no_rule_unless_its_rule_is_gone() {
    let a = Agent::new();
    let f = std::env::temp_dir().join(format!("rl_templates_{}.soar", std::process::id()));
    std::fs::write(&f, RULES).unwrap();
    for c in ["trace 0", "rl --set learning on", &format!("source {}", f.display()), "run 6"] {
        a.execute(c).unwrap();
    }
    std::fs::remove_file(&f).unwrap();
    let first = made(&a);
    assert_eq!(first.len(), 2, "{first:?}");
    // (matched many times: still the same two)
    a.execute("run 20").unwrap();
    assert_eq!(made(&a), first);
    a.execute(&format!("excise {}", first[0])).unwrap();
    assert_eq!(made(&a), first[1..]);
    a.execute("run 6").unwrap();
    let after = made(&a);
    assert_eq!(after.len(), 2, "{after:?}");
    assert!(after.contains(&first[1]));
}
