//! An operator's RL value looks ahead to the best operator of the next situation. One that is rejected there is not a
//! choice, so its value (0, as it is never tried) must not count (docs/confidence.md).
#![cfg(feature = "rl")]

use soar_core::embed::Agent;

const RULES: &str = r#"
sp {start (state <s> ^superstate nil) --> (<s> ^at one)}
sp {one (state <s> ^at one) --> (<s> ^operator <o> +) (<o> ^name go)}
sp {two (state <s> ^at two) --> (<s> ^operator <o> + ^operator <p> +) (<o> ^name lose) (<p> ^name never)}
sp {two*reject (state <s> ^operator <o> +) (<o> ^name never) --> (<s> ^operator <o> -)}
sp {go (state <s> ^operator.name go ^at one) --> (<s> ^at one - ^at two)}
sp {lose (state <s> ^operator.name lose ^at two) --> (<s> ^at two - ^at three)}
sp {three (state <s> ^at three ^reward-link <r>) --> (<r> ^reward.value -1) (<s> ^operator <o> +) (<o> ^name again)}
sp {again (state <s> ^operator.name again ^at three) --> (<s> ^at three - ^at one)}
sp {rl*go (state <s> ^operator <o> +) (<o> ^name go) --> (<s> ^operator <o> = 0)}
sp {rl*lose (state <s> ^operator <o> +) (<o> ^name lose) --> (<s> ^operator <o> = 0)}
sp {rl*never (state <s> ^operator <o> +) (<o> ^name never) --> (<s> ^operator <o> = 0)}
"#;

#[test]
fn a_rejected_operator_is_not_the_best_next_one() {
    let a = Agent::new();
    for c in ["trace 0", "rl --set learning on", "rl --set learning-policy q-learning", "rl --set decay-mode exp", "decide confidence impasse on"] {
        a.execute(c).unwrap();
    }
    for r in RULES.split("\nsp ").filter(|r| !r.trim().is_empty()) {
        a.execute(&format!("sp {}", r.trim())).unwrap();
    }
    a.execute("run 300").unwrap();
    let (p, r) = a.execute("print --rl").unwrap();
    let t = format!("{p}{r}");
    let value = |n: &str| -> f64 {
        t.lines().find(|l| l.starts_with(n)).unwrap_or_else(|| panic!("{t}")).split_whitespace().nth(2).unwrap().parse().unwrap()
    };
    assert!(value("rl*lose") < -0.9, "{t}");
    assert!(value("rl*go") < -0.8, "{t}");
}
