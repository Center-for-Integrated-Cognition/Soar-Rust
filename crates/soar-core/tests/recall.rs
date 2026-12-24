//! Past episodes in place of an action model, and model elements compiled to rules
//! (library/recall.soar and elements.soar; docs/confidence.md).
#![cfg(all(feature = "rl", feature = "chunking", feature = "epmem"))]

use soar_core::embed::Agent;
use std::sync::Mutex;

static ONE: Mutex<()> = Mutex::new(());

/// A world whose rules work only on the real state: from `a` to `b` or `c`, and on to the end,
/// which is worth something after `b`. How many rewards a lookahead saw.
fn imagined_rewards(recall: bool) -> u32 {
    small_world(recall, &[]).0
}

/// ... the rules learned, and semantic memory. `more`: commands after the task's.
fn small_world(recall: bool, more: &[&str]) -> (u32, Vec<String>, String) {
    // (agents of one process share the random numbers: one at a time, so that a run can be repeated)
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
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
    task.extend(more.iter().map(|c| c.replace("DIR", dir)));
    for c in &task {
        a.execute(c).unwrap();
    }
    a.execute("run 3000").unwrap();
    let (p, r) = a.execute("decide confidence").unwrap();
    let t = format!("{p}{r}");
    let l = t.lines().find(|l| l.starts_with("Rewards in substates: ")).unwrap();
    let n = l.split(" real, ").nth(1).unwrap().split(' ').next().unwrap().parse().unwrap();
    let (p, r) = a.execute("print --chunks -f").unwrap();
    let rules = format!("{p}{r}").split("sp {").skip(1).map(str::to_string).collect();
    let (p, r) = a.execute("print -d 1 @").unwrap();
    (n, rules, format!("{p}{r}"))
}

#[test]
fn past_episodes_stand_in_for_a_model() {
    assert_eq!(imagined_rewards(false), 0);
    assert!(imagined_rewards(true) > 10);
}

/// (this world is settled too soon for 3 confirmations)
const ELEMENTS: [&str; 4] = [
    "source DIR/library/elements.soar",
    "excise elements*elaborate*confirmations",
    "sp {confirmations (state <s> ^name recall) --> (<s> ^confirmations 1)}",
    "chunk only",
];

#[test]
fn confirmed_elements_become_rules() {
    let (n, rules, _) = small_world(true, &ELEMENTS);
    assert!(n > 10);
    // (the situation and the operator as constants, only for imagined states, and nothing of the search)
    let r = rules.iter().find(|r| r.contains("(<s1> ^at b)")).unwrap_or_else(|| panic!("{rules:?}"));
    assert!(r.contains("^at a") && r.contains("^imagined yes") && r.contains("^way left"), "{r}");
    assert!(rules.iter().all(|r| !r.contains("confirm") && !r.contains("smem") && !r.contains("epmem")), "{rules:?}");
}

#[test]
fn chance_is_not_compiled() {
    // from `a`, left leads to `b` or `c` by chance
    let mut more = ELEMENTS.to_vec();
    more.push("decide confidence margin 0.01");
    more.push("excise w*left");
    // (the coin is on a structure, which is not compared)
    more.push("sp {w*toss (state <s> ^superstate nil ^operator.name again) --> (<s> ^coin <c>) (<c> ^up (rand-int 1))}");
    more.push("sp {w*toss*first (state <s> ^superstate nil ^operator.name go -^coin) --> (<s> ^coin <c>) (<c> ^up (rand-int 1))}");
    more.push("sp {w*toss*used (state <s> ^superstate nil ^operator.name again ^coin <c>) --> (<s> ^coin <c> -)}");
    more.push("sp {w*toss*0 (state <s> ^superstate nil ^operator <o> ^at a ^coin.up 0) (<o> ^name go ^way left ^from a) --> (<s> ^at a - ^at b)}");
    more.push("sp {w*toss*1 (state <s> ^superstate nil ^operator <o> ^at a ^coin.up 1) (<o> ^name go ^way left ^from a) --> (<s> ^at a - ^at c)}");
    let (_, rules, elements) = small_world(true, &more);
    assert!(elements.contains("^status unreliable"), "{elements}");
    assert!(rules.iter().all(|r| !(r.contains("^at a") && r.contains("^way left"))), "{rules:?}");
}
