//! RL rules that templates made and that were never updated are forgotten once their situation is gone, and made
//! again when it comes back (`decide confidence forget`; docs/confidence.md).
#![cfg(feature = "rl")]

use soar_core::embed::Agent;

/// An agent that walks at random over the numbers 0 to 1999, each with five operators to choose from, and gets a reward
/// now and then. What it prints, the RL rules it has (without their numbers), and what `decide confidence` says of them.
fn walk(forget: &str, start: &str) -> (String, Vec<String>, String) {
    let a = Agent::new();
    for c in ["trace 1", "decide srand 7", "rl --set learning on", "rl --set learning-policy q-learning", "rl --set decay-mode exp",
              "decide indifferent-selection --epsilon-greedy", "decide confidence impasse on"] {
        a.execute(c).unwrap();
    }
    a.execute(&format!("decide confidence forget {forget}")).unwrap();
    for r in [
        "sp {w*init (state <s> ^superstate nil) --> (<s> ^name w ^at 0)}".to_string(),
        "sp {w*go (state <s> ^name w ^at <x>) --> (<s> ^operator <a> + <b> + <c> + <d> + <e> +) (<a> ^add 1) (<b> ^add 7) (<c> ^add 41) (<d> ^add -43) (<e> ^add -6)}".into(),
        format!("sp {{w*rl :template (state <s> ^name w ^at <x> ^operator <o> +) (<o> ^add <n>) --> (<s> ^operator <o> = {start})}}"),
        "sp {w*apply (state <s> ^operator.add <n> ^at <x>) --> (<s> ^at <x> - ^at (mod (+ <x> <n> 2000) 2000))}".into(),
        "sp {w*reward (state <s> ^at {<x> < 5} ^reward-link <r>) --> (<r> ^reward.value 1.0)}".into(),
        // (what the walk does)
        "sp {w*say (state <s> ^at <x> ^operator.add <n>) --> (write | | <x> |+| <n>)}".into(),
        // (nothing to simulate with: the impasse ends at once)
        "sp {w*sub (state <s> ^impasse uncertain ^superstate <t>) (<t> ^operator <o> +) --> (<t> ^operator <o> >)}".into(),
    ] {
        a.execute(&r).unwrap();
    }
    a.take_prints();
    a.execute("run 6000").unwrap();
    let out = a.take_prints().concat();
    let rules = a.execute("print --rl").unwrap().1.lines().map(|l| l.to_string()).filter(|l| l.starts_with("rl*")).collect();
    let says = a.execute("decide confidence").unwrap().1.lines().find(|l| l.contains("forget ")).unwrap().to_string();
    (out, rules, says)
}

fn numbers(s: &str) -> Vec<usize> {
    s.split(|c: char| !c.is_ascii_digit()).filter_map(|x| x.parse().ok()).collect()
}

#[test]
fn what_is_forgotten_makes_no_difference() {
    // (with a starting value of 0, and with another, which the records of other rules need)
    for start in ["0.0", "0.5"] {
        let (out, rules, says) = walk("256", start);
        let (out2, rules2, _) = walk("off", start);
        assert!(out.matches('+').count() > 1000, "{}", &out[..out.len().min(400)]);
        assert_eq!(out, out2);
        // (some were made again, and each rule that is there is as it would have been, its number too)
        let n = numbers(&says);
        assert!(n[1] > 400 && n[2] > 100, "{says}");
        assert!(rules.len() * 2 < rules2.len(), "{} {}", rules.len(), rules2.len());
        let all: std::collections::HashSet<&String> = rules2.iter().collect();
        assert!(rules.iter().all(|r| all.contains(r)));
        // (and those that are not have never been updated)
        let have: std::collections::HashSet<&String> = rules.iter().collect();
        for r in rules2.iter().filter(|r| !have.contains(r)) {
            let v: Vec<&str> = r.split_whitespace().collect();
            assert_eq!(v[1].parse::<f64>().unwrap(), 0.0, "{r}");
            assert_eq!(v[2].parse::<f64>().unwrap(), start.parse::<f64>().unwrap(), "{r}");
        }
    }
}
