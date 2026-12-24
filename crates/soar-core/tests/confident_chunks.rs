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

/// The counts (all, simulated) of the RL rule in a substate that is rewarded by `reward`.
fn counts(reward: &str) -> (f64, f64) {
    let a = Agent::new();
    for c in [
        "trace 0",
        "rl --set learning on",
        "decide confidence impasse on",
        "sp {top (state <s> ^superstate nil) --> (<s> ^pay 0.5 ^operator <o> +) (<o> ^name wait)}",
        "sp {top*reward (state <s> ^superstate nil ^pay <p> ^reward-link <r>) --> (<r> ^reward.value <p>)}",
        "sp {sub*mine (state <s> ^superstate.pay <p>) --> (<s> ^pay <p>)}",
        "sp {sub*start (state <s> ^superstate.operator) --> (<s> ^n 0)}",
        "sp {sub*propose (state <s> ^superstate <ss> ^n <n>) --> (<s> ^operator <o> +) (<o> ^name think ^n <n>)}",
        "sp {sub*apply (state <s> ^superstate <ss> ^operator <o> ^n <n>) (<o> ^name think) --> (<s> ^n <n> - ^n (+ <n> 1))}",
        "sp {sub*value (state <s> ^superstate <ss> ^operator <o> +) (<o> ^name think) --> (<s> ^operator <o> = 0.0)}",
        reward,
    ] {
        a.execute(c).unwrap();
    }
    a.execute("run 20").unwrap();
    let (p, r) = a.execute("decide confidence rules").unwrap();
    let t = format!("{p}{r}");
    let l = t.lines().find(|l| l.starts_with("sub*value ")).unwrap_or_else(|| panic!("{}", t));
    let n = |k: &str| l.split(k).nth(1).unwrap().split_whitespace().next().unwrap().parse().unwrap();
    (n("updates"), n("simulated"))
}

#[test]
fn a_reward_is_real_if_it_comes_from_the_top_states() {
    // (passed down from the top state's reward-link, through another element)
    let (n, sim) = counts("sp {sub*reward (state <s> ^superstate.reward-link.reward.value <v> ^reward-link <r>) --> (<s> ^felt <v>) (<r> ^reward.value <v>)}");
    assert!(n > 0.0 && sim == 0.0, "{} {}", n, sim);
    // (worked out in the substate from the same facts)
    let (n, sim) = counts("sp {sub*reward (state <s> ^superstate <ss> ^pay <v> ^reward-link <r>) --> (<r> ^reward.value <v>)}");
    assert!(n > 0.0 && sim == n, "{} {}", n, sim);
}

#[test]
fn both_kinds_of_evidence_are_written() {
    let a = Agent::new();
    a.execute("sp {r (state <s> ^superstate nil ^operator <o> +) --> (<s> ^operator <o> = 0.5, 30, 0.04, 0.0333333, 0, 20, 0.6, 0.3)}").unwrap();
    let (p, r) = a.execute("print r").unwrap();
    let t = format!("{p}{r}");
    assert!(t.contains(", 20, 0.6, 0.3)") && t.contains("simulated count, simulated value, real value"), "{}", t);
}

#[test]
fn a_value_comes_back_along_a_chain_at_once() {
    let a = Agent::new();
    for c in [
        "trace 0",
        "rl --set learning on",
        "rl --set decay-mode exp",
        "rl --set learning-policy q-learning",
        "rl --set temporal-extension off",
        "rl --set discount-rate 1",
        "decide confidence impasse on",
        "sp {init (state <s> ^superstate nil) --> (<s> ^at 0)}",
        "sp {go (state <s> ^superstate nil ^at { <p> < 5 }) --> (<s> ^operator <o> +) (<o> ^name go ^from <p>)}",
        "sp {go*apply (state <s> ^operator <o> ^at <p>) (<o> ^name go) --> (<s> ^at <p> - ^at (+ <p> 1))}",
        "sp {again (state <s> ^superstate nil ^at 5) --> (<s> ^operator <o> +) (<o> ^name again)}",
        "sp {again*apply (state <s> ^operator <o> ^at <p>) (<o> ^name again) --> (<s> ^at <p> - ^at 0)}",
        "sp {end (state <s> ^at 5 ^reward-link <r>) --> (<r> ^reward.value 1)}",
        "sp {rl*go :template (state <s> ^at <p> ^operator <o> +) (<o> ^name go) --> (<s> ^operator <o> = 0.0)}",
        "run 8",
    ] {
        a.execute(c).unwrap();
    }
    let (p, r) = a.execute("decide confidence rules").unwrap();
    let t = format!("{p}{r}");
    // (one walk of five steps: with one-step updates only the last step would have a value)
    assert_eq!(t.lines().filter(|l| l.contains("  value 1  ")).count(), 5, "{}", t);
}

#[test]
fn evidence_can_be_counted_as_one_kind() {
    let rl = ["rl --set learning on", "rl --set decay-mode exp", "rl --set temporal-extension off", "rl --set discount-rate 0", "decide confidence impasse on", CONFIDENT];
    let on = learned("imagine.soar", &rl, 500);
    assert!(on.iter().any(|r| r.contains("simulated count")));
    let off = learned("imagine.soar", &[&rl[..], &["decide confidence kinds off"]].concat(), 500);
    assert!(!off.is_empty() && !off.iter().any(|r| r.contains("simulated count")));
}

#[test]
fn a_result_is_a_starting_value_where_more_follows() {
    let rl = |discount: &'static str| ["rl --set learning on", "rl --set decay-mode exp", "rl --set temporal-extension off", discount, "decide confidence impasse on", CONFIDENT];
    // (nothing that follows counts, so what is imagined is the value, and is evidence for it)
    let whole = learned("imagine.soar", &rl("rl --set discount-rate 0"), 4);
    assert!(!whole.is_empty() && whole.iter().all(|r| r.contains("simulated count")), "{:?}", whole);
    let start = learned("imagine.soar", &rl("rl --set discount-rate 0.9"), 4);
    assert!(!start.is_empty() && !start.iter().any(|r| r.contains("count")), "{:?}", start);
}

#[test]
fn the_impasse_name_outlives_the_impasses() {
    // (no rule names the impasse, so between two of them nothing else refers to `uncertain`,
    // and unused symbols are freed now and then)
    let a = Agent::new();
    for c in [
        "trace 0",
        "decide srand 2",
        "rl --set learning on",
        "rl --set decay-mode exp",
        "rl --set temporal-extension off",
        "rl --set discount-rate 0",
        "decide confidence impasse on",
        "sp {init (state <s> ^superstate nil) --> (<s> ^trial 0)}",
        "sp {deal (state <s> ^superstate nil -^thing) --> (<s> ^operator.name deal)}",
        "sp {deal*apply (state <s> ^operator.name deal) --> (<s> ^thing.side (rand-int 1))}",
        "sp {use (state <s> ^superstate nil ^thing) --> (<s> ^operator <a> + ^operator <b> +) (<a> ^is 0) (<b> ^is 1)}",
        "sp {rl*0 (state <s> ^operator <o> +) (<o> ^is 0) --> (<s> ^operator <o> = 0.0)}",
        "sp {rl*1 (state <s> ^operator <o> +) (<o> ^is 1) --> (<s> ^operator <o> = 0.0)}",
        "sp {right (state <s> ^operator.is <x> ^thing.side <x> ^trial <t> ^reward-link <r>) --> (<r> ^reward <w>) (<w> ^value 1 ^for <t>)}",
        "sp {next (state <s> ^operator.is ^thing <i> ^trial <t>) --> (<s> ^thing <i> - ^trial <t> - ^trial (+ <t> 1))}",
        "sp {forget (state <s> ^operator.name deal ^reward-link <r>) (<r> ^reward <w>) (<w> ^for) --> (<r> ^reward <w> -)}",
        "run 6000",
    ] {
        a.execute(c).unwrap();
    }
    let (p, r) = a.execute("decide confidence").unwrap();
    let t = format!("{p}{r}");
    let n: u32 = t.split("Uncertain impasses: ").nth(1).unwrap().split(' ').next().unwrap().parse().unwrap();
    // (nothing is known in the substate, so there are ever fewer)
    assert!((2..40).contains(&n), "{t}");
}

/// Pick one of two boxes; a box whose color is 1 pays 1. (What matters is a property of what the
/// operator points to.)
fn boxes(setup: &[&str], n: u32) -> (Agent, Vec<String>) {
    let a = Agent::new();
    let lib = format!("source {}/../../library/attend.soar", env!("CARGO_MANIFEST_DIR"));
    let task = [
        "trace 0",
        "decide srand 5",
        "chunk always",
        "rl --set learning on",
        "rl --set decay-mode exp",
        "rl --set temporal-extension off",
        "rl --set discount-rate 0",
        "decide indifferent-selection --epsilon-greedy",
        CONFIDENT,
        &lib,
        "sp {b*init (state <s> ^superstate nil) --> (<s> ^name b ^stage new ^attend-limit 1)}",
        "sp {b*new (state <s> ^name b ^stage new) --> (<s> ^operator.name new)}",
        "sp {b*new*a (state <s> ^operator.name new ^stage new) --> (<s> ^stage new - ^stage one ^box <b1> ^box <b2>) (<b1> ^color (rand-int 2) ^size (rand-int 2)) (<b2> ^color (rand-int 2) ^size (rand-int 2))}",
        "sp {b*new*rm (state <s> ^operator.name new ^stage new ^{ << box score >> <a> } <x>) --> (<s> ^<a> <x> -)}",
        "sp {b*pick (state <s> ^name b ^stage one ^box <b>) --> (<s> ^operator <o> +) (<o> ^name pick ^box <b>)}",
        "sp {b*rl (state <s> ^name b ^operator <o> +) (<o> ^name pick) --> (<s> ^operator <o> = 0.0)}",
        "sp {b*pick*a (state <s> ^operator <o> ^stage one) (<o> ^name pick ^box.color <c>) --> (<s> ^stage one - ^stage new ^score <c>)}",
        "sp {b*reward (state <s> ^score 1 ^reward-link <r>) --> (<r> ^reward.value 1)}",
    ];
    for c in task.iter().chain(setup) {
        a.execute(c).unwrap();
    }
    a.execute(&format!("run {n}")).unwrap();
    let (p, r) = a.execute("print --chunks -f").unwrap();
    let rules = format!("{p}{r}").split("sp {").skip(1).map(str::to_string).collect();
    (a, rules)
}

/// Impasses after a failed expectation, and those that led to nothing new.
fn failed(a: &Agent) -> (u32, u32) {
    let (p, r) = a.execute("decide confidence").unwrap();
    let t = format!("{p}{r}");
    let l = t.lines().find(|l| l.starts_with("Failed expectations: ")).unwrap().to_string();
    let n: Vec<u32> = l.split(|c: char| !c.is_ascii_digit()).filter_map(|x| x.parse().ok()).collect();
    (n[0], n[1])
}

#[test]
fn a_failed_expectation_leads_to_rules_that_test_more() {
    let (a, rules) = boxes(&["decide confidence expectation on"], 3000);
    // (the color of the box the operator would pick, as a constant)
    for c in 0..3 {
        let test = format!("^color {c})");
        assert!(rules.iter().any(|r| r.contains(&test) && r.contains("^name pick ^box <b1>")), "{c}: {rules:?}");
    }
    // nothing of the substate, and one property each
    for r in &rules {
        assert!(!r.contains("attend-limit") && !r.contains("impasse") && !r.contains("superstate"), "{r}");
        assert!(r.matches("^color ").count() + r.matches("^size ").count() + r.matches("^stage ").count() == 1, "{r}");
    }
    // it stops: with nothing left to add there are no more impasses
    let before = failed(&a);
    a.execute("run 3000").unwrap();
    assert!(before.0 > 0 && failed(&a).0 <= before.0 + 1, "{before:?} {:?}", failed(&a));
}

#[test]
fn no_expectation_impasse_unless_turned_on() {
    let (a, rules) = boxes(&[], 1000);
    assert!(rules.is_empty() && failed(&a) == (0, 0));
}

/// A world whose rules work only on the real state: from `a` to `b` or `c`, and on to the end,
/// which is worth something after `b`. How many rewards a lookahead saw.
fn imagined_rewards(recall: bool) -> u32 {
    let a = Agent::new();
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    let mut task = vec![
        "decide srand 3".to_string(),
        "rl --set learning on".into(),
        "rl --set decay-mode exp".into(),
        "rl --set temporal-extension off".into(),
        "rl --set learning-policy q-learning".into(),
        "decide indifferent-selection --epsilon-greedy".into(),
        "decide confidence impasse on".into(),
        format!("source {dir}/tools/confidence/agents/lookahead.soar"),
        format!("source {dir}/tools/confidence/agents/rewards.soar"),
        // (the agent works out itself when it is done and what that is worth)
        "epmem --set exclusions done".into(),
        "epmem --set exclusions reward".into(),
        "sp {w*init (state <s> ^superstate nil) --> (<s> ^name w ^at a)}".into(),
        "sp {w*go (state <s> ^name w ^at { <a> << a b c >> }) --> (<s> ^operator <o1> + ^operator <o2> +) (<o1> ^name go ^way left ^from <a>) (<o2> ^name go ^way right ^from <a>)}".into(),
        "sp {w*rl :template (state <s> ^name w ^operator <o> +) (<o> ^name go ^way <w> ^from <a>) --> (<s> ^operator <o> = 0.0)}".into(),
        "sp {w*left (state <s> ^superstate nil ^operator <o> ^at a) (<o> ^name go ^way left ^from a) --> (<s> ^at a - ^at b)}".into(),
        "sp {w*right (state <s> ^superstate nil ^operator <o> ^at a) (<o> ^name go ^way right ^from a) --> (<s> ^at a - ^at c)}".into(),
        "sp {w*on*b (state <s> ^superstate nil ^operator <o> ^at b) (<o> ^name go ^from b) --> (<s> ^at b - ^at good)}".into(),
        "sp {w*on*c (state <s> ^superstate nil ^operator <o> ^at c) (<o> ^name go ^from c) --> (<s> ^at c - ^at bad)}".into(),
        "sp {w*good (state <s> ^name w ^at good) --> (<s> ^done yes ^reward 1)}".into(),
        "sp {w*bad (state <s> ^name w ^at bad) --> (<s> ^done yes ^reward 0)}".into(),
        "sp {w*again (state <s> ^superstate nil ^done yes) --> (<s> ^operator.name again)}".into(),
        "sp {w*again*a (state <s> ^superstate nil ^operator.name again ^at <x>) --> (<s> ^at <x> - ^at a)}".into(),
    ];
    if recall {
        task.push(format!("source {dir}/library/recall.soar"));
    }
    for c in &task {
        a.execute(c).unwrap();
    }
    a.execute("run 3000").unwrap();
    let (p, r) = a.execute("decide confidence").unwrap();
    let t = format!("{p}{r}");
    let l = t.lines().find(|l| l.starts_with("Rewards in substates: ")).unwrap();
    l.split(" real, ").nth(1).unwrap().split(' ').next().unwrap().parse().unwrap()
}

#[test]
fn past_episodes_stand_in_for_a_model() {
    assert_eq!(imagined_rewards(false), 0);
    assert!(imagined_rewards(true) > 10);
}
